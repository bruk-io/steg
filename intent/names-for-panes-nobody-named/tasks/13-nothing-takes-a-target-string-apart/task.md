---
kind: task
step: 6
delivers: []
depends: [05-new-parser-beside-the-old]
size: 3
---
# Task: fix the detach fallback that still hand-parses a target, then migrate its last fixture

Cut from task `06-migrate-every-in-repo-target`'s own pull request (226), which found this
defect while building that task and reported it rather than decide alone (see that task's own
"Amended 2026-12-21" point (6), and its own file list's `attach.rs` entry, for where this was
first named).

## What to build

**The bug, established directly, not assumed.** `crates/server/src/connection.rs`'s
`"pane.detach"` arm (around line 715) first resolves the target through the real tree
(`runtime.resolve_pane_target`). Only when that fails - which happens once the pane has already
closed, so the tree no longer knows it - does it fall back to `parse_target_pane_id` (line 566):

```rust
fn parse_target_pane_id(context: &Context, request: &Request) -> Option<PaneId> {
    match param_str(request, "target") {
        Some(target) => target.rsplit('/').next()?.parse().ok(),
        None => context.default_pane,
    }
}
```

`rsplit('/').next()` on a target with no `/` in it at all (every new-grammar target: an
unmarked chain like `"sess:tab.pane"`, a marked id like `"@pane"`, or a bare name) yields the
*whole string* unchanged, since there is nothing to split on. `PaneId::from_str`
(`crates/sdk/src/ids.rs`) is `u64::from_str_radix(s, 16)` - it rejects `:`, `.`, `@` and any
non-hex letter, so parsing the whole string fails and this returns `None` for all three shapes.
`None` falls through to `Err(error)` - the original tree-resolution error, typically
`NoSuchTarget` - and the success block that follows (`pane_streams.remove`,
`runtime.detach_pane`, `outbound.close_stream`, `connection.close_stream`,
`stream_panes.remove`) never runs. The reply the client gets is an error, and this
connection's own bookkeeping for that stream is never released - exactly the leak
`crates/server/tests/attach.rs::detaching_a_pane_that_already_closed_still_releases_the_stream`
exists to catch, for the one shape (an old, `/`-joined, unmarked target) that still happens to
work today, because its last segment alone still parses as plain hex. The fallback has never
actually read a sigil or a name; this task's migration only extends the same long-standing gap
to the id case that used to work.

This is reachable now, not merely after a future task: `05-new-parser-beside-the-old` already
made the server accept a `:`/`.`-joined target everywhere, so any client that attaches with one
today and later detaches a pane that has already closed hits this. `context.default_pane`
(an implicit target) is unaffected - only an explicit target of this shape is.

**Fix it as a bug, per the testing skill's own procedure (`.claude/skills/testing/SKILL.md`,
"Bugs"):**

1. Reproduce it first, as a failing test in a new file, through a real attach: start a server,
   attach a pane, close it, detach with an explicit `:`/`.`-joined target, and assert the
   stream is actually released (not merely that the reply is `Ok`) - the same shape
   `detaching_a_pane_that_already_closed_still_releases_the_stream` already asserts, for the
   new grammar instead of the old. Confirm it fails for the right reason (the stream still
   held, or the error reply), not a typo. Commit it alone.
2. Fix `parse_target_pane_id` without editing that test or
   `detaching_a_pane_that_already_closed_still_releases_the_stream`.

**What the fix does, decided here rather than left to guess:** `crates/kernel/src/target.rs`'s
`split_pane_new` (private today) already does the grammar-only split this needs - no tree
lookup, just `[session:][tab.]pane` taken apart - for the new form; the function already has
its own equivalent one-line split for the old form inline. Give `split_pane_new` a `pub`
wrapper the server can call (crossing the kernel/server boundary the same way `Tree`'s own
public methods already do - confirmed against `boundaries.toml` by `just check`), and have
`parse_target_pane_id` pick between the old form's own `rsplit('/')` and the new wrapper the
same way `Tree::resolve_pane_path` already picks between the two (`path.contains('/')`, today's
line 426) - rather than hand-rolling a second, independent splitter here. Whichever grammar
matches, take the resulting pane part, strip one leading `@` if present (kind 1, marked or not
- an exact id match needs no tree), and parse what is left as the raw hex id, exactly as today.

A bare name (kind 2) or a position (kind 3) genuinely cannot be resolved here: both need the
tree to say what they mean, and the tree no longer has this pane to ask. This is a real,
stated limitation, not something this task fixes - name it on the pull request, alongside the
cases that now work (a full id, marked or not, in old or new grammar).

**Then migrate the one fixture left slash-shaped for this reason:**
`crates/server/tests/attach.rs`'s `new_pane_path` and the `tab_path_of` that consumes it move
to `:`/`.`, the same mechanical edit task 06 made everywhere else, now safe because the fallback
above reads the new grammar too. Re-run
`detaching_a_pane_that_already_closed_still_releases_the_stream` (unedited) to confirm it still
passes against the now-`:`/`.`-joined fixture.

`crates/server/tests/pane_page.rs` and `pane_send.rs`'s own `tab_path_of` (already `.`-joined,
since their own producers were on task 06's list) and `crates/server/src/connection.rs`'s own
`new_pane_path` test helper are not touched here: each derives one target or id from another
target this same test already built and already knows is valid, not a second parse of anything
a caller sent in - the same shape task 06's own plan text already treats as a deliberate
exception for this exact function in `attach.rs`, before this task's migration removes the one
reason that copy differed.

**Delivers nothing, checked against the spec's own words, not assumed.** R1's prose
(`intent/names-for-panes-nobody-named/spec.md`) is about the grammar a target is written in and
`crates/kernel/src/target.rs`'s own parser; it says nothing about this per-connection fallback,
which does not call the kernel's resolver at all. R2 is the per-part kind order and the
eight-character bound, again the resolver's own concern. Neither requirement's text turns on
whether a pane that has already closed can still be detached cleanly by every target shape -
that is this bug's own consequence, not a requirement either names. `asdlc task new` copies
`delivers` from the plan step (`--step 6`, itself `delivers: []` - groundwork), which settles
this the same way mechanically.

**Size: 3**, the same as task 06 and task 07 - bounded and mechanical: one production function
changed behind a new, narrow kernel-boundary wrapper; one bug reproduced, fixed and
negative-controlled; one test fixture migrated. No new type, no cross-crate design, no product
decision left open (the name/position limitation is stated, not designed around).

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The reproducing test (step 1 above) is committed on its own, and its failing run - before any
  fix - is posted on the pull request, per the testing skill's "Recording the evidence".
- `parse_target_pane_id` is fixed without editing that test or
  `detaching_a_pane_that_already_closed_still_releases_the_stream`; both pass at the final
  commit, posted on the pull request.
- A negative control is posted at the final commit: the reproducing test fails against a scratch
  edit that reverts the fix, then passes once the worktree is restored clean - both runs posted,
  per the testing skill.
- `crates/kernel/src/target.rs::split_pane_new` has a `pub` wrapper the server calls;
  `parse_target_pane_id` calls it (new grammar) and the old form's own one-line split (old
  grammar) instead of hand-rolling a second splitter - confirmed by reading the diff, not
  assumed. `connection.rs`'s own `new_pane_path` test helper is untouched (named exception,
  above): it derives an id from a target this same test already built, not a second parse of
  anything a caller sent in.
- The bare-name and position limitation is stated on the pull request, with the reason (no tree
  to resolve either against, once the pane is already gone).
- `crates/server/tests/attach.rs`'s `new_pane_path`/`tab_path_of` are migrated to `:`/`.`, and
  `detaching_a_pane_that_already_closed_still_releases_the_stream` still passes, unedited.
- No image owed: nothing drawn changes.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
