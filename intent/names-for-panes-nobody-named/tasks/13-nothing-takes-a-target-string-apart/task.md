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
- an exact id match needs no tree), and parse what is left as the raw hex id - but only when
the part is certainly an identifier (Amended 2026-12-21, point 1): see below for exactly which
parts that excludes, in both grammars alike.

A bare name (kind 2), a position (kind 3), or a short, unmarked, hex-looking part (Amended
2026-12-21, point 3) genuinely cannot be resolved here: none can be told apart from each other
without the tree, and the tree no longer has this pane to ask. This is a real, stated
limitation, not something this task fixes - name it on the pull request, alongside the cases
that now work (a marked id of any length, or an unmarked full id, in old or new grammar).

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

## Amended 2026-12-21 (orchestrator, before this task is built)

**(1) The fallback's guard is narrower than "parse what is left as the raw hex id."** Review of
pull request 240 found that an unmarked pane part which merely happened to parse as hex was
accepted outright, with no check that it was actually marked or long enough to be a genuine
identifier. `steg_kernel::Ids` (`crates/kernel/src/ids.rs`) mints every session, tab, pane and
client id from one shared, sequential counter starting at 0 (`next_raw`), so a short hex-looking
part such as `"c"` collides with a real, low-valued, currently-attached pane's raw id almost
immediately in ordinary use - accepting it releases that unrelated pane's attachment instead of
failing.

Fix: once a pane part is in hand, from either grammar, yield a `PaneId` only when it is
certainly an identifier - marked (the `@` just stripped; any length of hex after it, leading
zeros optional, same as today - `FromStr`'s own parse already rejects anything non-hex or
empty) or, unmarked, a full identifier by the kernel's own rule,
`crate::label::looks_like_a_full_identifier` (eight or more hex digits) - the same test
`target.rs`'s own R6 eligibility check and `label::validate` already use for this exact shape.
Anything else, a short unmarked part included, yields nothing, without attempting the parse at
all. Apply this once, after the pane part is taken from whichever grammar matched: the old
form's own `rsplit('/')` last segment is covered exactly like the new form's, so this also
closes the identical, pre-existing collision `rsplit('/')`-only code on `origin/main` already
has today for a short unmarked trailing segment of a `/`-joined target - not only the new,
cross-session shape this task's own diff widened.

`looks_like_a_full_identifier` is `pub(crate)` in `crates/kernel/src/label.rs`, not reachable
from the server crate as it stands. Give it a thin `pub` wrapper, the same way `target.rs::
pane_part_new` already crosses this exact boundary - mirror that function's own doc comment
(crossing the kernel/server boundary the way `Tree`'s own public resolvers do, rather than
making the private rule itself part of the kernel's public surface) - re-exported from `lib.rs`
beside it. The server calls the wrapper; it holds no copy of the rule.

Checked: no test in `crates/server/tests` sends a short unmarked part to `pane.detach`'s
fallback relying on it being accepted. Every target this directory builds for `pane.detach`
(`attach.rs`, `pane_detach_new_grammar_target.rs`) is a real id the server itself returned, and
every id's own `Display` (`crates/sdk/src/ids.rs::format_raw`, `{raw:08x}`) is always at least
eight hex digits wide - a full identifier, never a short one. The only short literal targets in
that directory (`"1"`, `"2"` and similar, in `runtime.rs`/`dispatch/pane.rs`) - themselves valid
hex, so this is not a "positions never reach it" argument - are sent to `pane.show`,
`pane.close` or `pane.focus`, never `pane.detach`; `parse_target_pane_id` is only ever reached
from `connection.rs`'s own `"pane.detach"` arm, and only after `resolve_pane_target` has already
failed, so none of those call sites can reach this fallback at all.

**(2) Bug procedure, for two shapes, not one.** Per the testing skill's "Bugs" procedure
(`.claude/skills/testing/SKILL.md`): reproduce as a failing test in a new file before changing
any code, confirm it fails for the right reason, commit it alone, then fix without editing that
test or any other existing one. Reproduce both shapes the review found, in one new file (not
`pane_detach_new_grammar_target.rs`, the previous bug's own reproducing file, confirmed
byte-identical and left alone; not `attach.rs`), committed together on their own commit:

- The fully scoped case: a target naming a different, live session and tab, with a short
  unmarked trailing pane part that collides with some other, unrelated live pane's raw id (the
  review's own `othersession:othertab.c` shape) - wrongly detaches that unrelated pane.
- The unscoped case: a bare short unmarked part naming nothing (no label, not all-digit) that
  collides with a live pane's raw id the same way - wrongly detaches it.

Fix `parse_target_pane_id` (and the old grammar's own one-line split, wherever the guard above
actually lands) without editing either new test, `detaching_a_pane_that_already_closed_still_
releases_the_stream`, or `pane_detach_new_grammar_target.rs`'s own test. Add tests proving the
shapes that must keep working still do: a marked short id (`"@c"`) and an unmarked full id, in
whichever grammar does not already cover each. Negative control as usual: both new reproducing
tests fail against a scratch revert of the fix, then pass once the worktree is restored clean -
both runs posted.

**(3) The limitation now has a third member, with its cost.** "A bare name or a position cannot
be resolved here" (above) gains a third case: a short, unmarked, hex-looking part, which used
to resolve by coincidence and now correctly does not. Restate the limitation once, naming all
three. Once unresolvable, the fallback yields `None`, the original tree error reaches the
client, and this connection's own `pane_streams` entry for the already-closed pane is never
removed - the same cost the bare-name/position cases already pay, not a new one. The review's
own assessment, checked against the code: "memory-only and bounded by the connection's own
lifetime (`forget_attachment` runs for every still-held entry, leaked or not, when the
connection finally closes); stream numbers are never reused regardless" - confirmed by
`ConnectionCleanup::drop` (`crates/server/src/connection.rs`), which sweeps every entry still in
`pane_streams` unconditionally when the connection ends. Closing this properly means the
connection remembering, per stream, the original target it was attached with (neither
`pane_streams` nor `stream_panes` keeps anything but the resolved `PaneId` today), so a later
detach never has to parse anything at all - a real design change, not this size-3 task's scope.
Recorded here as a follow-up for the orchestrator, not built in this task.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The two reproducing tests (Amended 2026-12-21, point 2: the fully scoped and the unscoped
  short-unmarked-part shapes) are committed together, on their own, in one new test file, and
  their failing runs - before any fix - are posted on the pull request, per the testing skill's
  "Recording the evidence".
- `parse_target_pane_id` is fixed without editing those two tests,
  `detaching_a_pane_that_already_closed_still_releases_the_stream`, or
  `pane_detach_new_grammar_target.rs`'s own test; all pass at the final commit, posted on the
  pull request. Tests confirm a marked short id and an unmarked full id still release correctly
  (Amended 2026-12-21, point 2).
- A negative control is posted at the final commit: both new reproducing tests fail against a
  scratch edit that reverts the fix, then pass once the worktree is restored clean - both runs
  posted, per the testing skill.
- The fallback yields a pane id only from a part that is certainly an identifier - marked, or
  unmarked and a full identifier by the kernel's own rule, exposed by a thin `pub` wrapper the
  same narrow way `pane_part_new` is, so the server holds no copy of the rule - applied
  identically to both grammars' pane part, the old form's last segment included (Amended
  2026-12-21, point 1); confirmed by reading the diff, not assumed. No existing test in
  `crates/server/tests` relies on a short unmarked part being accepted (checked; same point).
- `crates/kernel/src/target.rs::split_pane_new` has a `pub` wrapper the server calls;
  `parse_target_pane_id` calls it (new grammar) and the old form's own one-line split (old
  grammar) instead of hand-rolling a second splitter - confirmed by reading the diff, not
  assumed. `connection.rs`'s own `new_pane_path` test helper is untouched (named exception,
  above): it derives an id from a target this same test already built, not a second parse of
  anything a caller sent in.
- The bare-name, position, and short-unmarked-hex-looking-part limitation (Amended 2026-12-21,
  point 3) is stated on the pull request, with the reason (no tree to resolve any of them
  against, once the pane is already gone), the review's cost assessment for the leak the last
  one now causes, and the per-stream-original-target follow-up recorded for the orchestrator,
  not built here.
- `crates/server/tests/attach.rs`'s `new_pane_path`/`tab_path_of` are migrated to `:`/`.`, and
  `detaching_a_pane_that_already_closed_still_releases_the_stream` still passes, unedited.
- No image owed: nothing drawn changes.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
