---
kind: task
step: 7
delivers: [R1]
depends: [06-migrate-every-in-repo-target]
size: 3
---
# Task: kernel and server: remove the / form outright

## What to build

This is plan step 7, the last of the three grammar tasks, landing immediately after the
migration task with nothing else merged between them *as far as this intent's own grammar work
goes* - "Amended 2026-12-21" below qualifies this for two more tasks this task must also wait
on. Depends on that task: nothing in the repository may still depend on `/` working when this
task deletes the path that makes it work.

`crates/kernel/src/target.rs` - delete the `_old` module/functions wholesale (`split_path`,
`resolve`'s kind 4 and the rest of it, `resolve_tab_path`/`resolve_pane_path`'s old bodies)
along with their own tests: the three suffix-kind tests
(`resolve_matches_an_identifier_suffix_of_four_or_more_characters`,
`resolve_reports_ambiguous_when_the_suffix_kind_matches_more_than_one`,
`resolve_never_tries_a_suffix_shorter_than_four_characters`) are *retired*, not edited to pass -
the behaviour they proved no longer exists. `Tree::resolve_session`/`resolve_client`/
`resolve_tab_path`/`resolve_pane_path` drop their `if part.contains('/') { ... }` branch
entirely, replaced by: a part containing `/` is refused outright, `Error::InvalidTargetPath`,
with a message naming what to type instead - use exactly this shape: `"{part:?} is not a valid
target: use ':' between a session and what follows it, '.' between a tab and a pane, never
'/'"`.

`crates/server/src/dispatch/lookup.rs` - the same `if ... contains('/') { <old> }` branches
removed, calling the kernel's now-single parser directly.

`crates/server/src/connection.rs::parse_target_pane_id` - task 13 gives this function an
old-form branch (its own `rsplit('/')`) beside the new one, for the span while both grammars
are still live. Once this task refuses `/` everywhere else, that branch is not merely unused -
left in, it would still parse a `/`-containing target and let `pane.detach`'s fallback succeed
on one, even though the tree itself now refuses that same target outright (`Err(error)`'s own
new `InvalidTargetPath` is what reaches this fallback in the first place, same as any other
resolution failure): a `/`-joined target would keep working through this one path after R1
says it no longer does anywhere. Delete the old-form branch along with the rest of the old path,
leaving only the new-grammar wrapper task 13 added.

`docs/spec/doc-15 - Spec-domain.md` R10 loses its suffix clause here, gains the marked-id and
position-guard wording (the length bound, kind 1/kind 2-only path for eight-or-more characters)
- this is the point at which doc-15's own text finally matches what the server actually does.

Tests: the regression tests the first of the three tasks wrote (every `/`-shaped target still
resolves) are now rewritten into refusal tests - each of those same strings now expected to fail
with `InvalidTargetPath` and the exact message above, not to resolve.

**Negative control, required by the testing skill for a removal proof**: run the new refusal
test against the code from *before* this task's own removal (that is, with the migration task's
work done but the first task's `_old` path still present) and confirm it fails - proving the
test actually exercises the removal, not merely asserting a string. Post both runs as comments
on this task's pull request, at the same final commit, per the testing skill's own recording
rules.

**Build-mismatch note:** none beyond what the migration task already states. The app already
emits only the new form; this task only takes away a safety net (the old server's silent
`/`-acceptance) that nothing in the repository has relied on since the migration task landed -
except `parse_target_pane_id`'s own old-form branch (above), which does still rely on it, and
which this task removes for exactly that reason.

## Amended 2026-12-21 (orchestrator, before this task is built)

**This task must not start until both `13-nothing-takes-a-target-string-apart` and
`a-window-to-work-in`'s task `03-attach-and-draw-every-pane` are `done`.** This supersedes the
"back to back, nothing else merged between them" sentence above (and the matching sentence in
task 06 and in the plan's own Step 5/6/7 text) for the span between this task and the migration
task alone - that sentence was written assuming nothing could still depend on the `/` form once
the migration task landed; pull request 226 (the migration task's own) found two sites that
still do (`crates/app/src/window.rs::pane_id_from_target` and
`crates/server/src/connection.rs::parse_target_pane_id`), each with its own owner named in task
06's "Amended 2026-12-21" point (6). A longer transition window between Step 6 and Step 7 costs
nothing: the old `/` form keeps resolving, unchanged, for exactly as long as this task waits -
the same reasoning Step 5's own plan text already gives for the span between Step 5 and Step 7
generally. `asdlc` has no way to record a dependency on an already-cut task in another intent
(`depends` is set only at `task new` time, and `a-window-to-work-in` is a different intent), so
this is stated here, in prose, rather than in this task's frontmatter - the builder checks both
with `asdlc task list` before starting, the same way task 03's own "Added 2026-12-21" already
checks its own dependency on task 26 this way.

**"Done when" gains the widened consumption-side search below, over and above the narrower one
task 06 already ran, because by the time this task starts, task 13 has migrated
`parse_target_pane_id`'s own fixture off `/` onto `:`/`.` - a `/`-only search would read as
clean while that fixture (and its siblings in `pane_page.rs`/`pane_send.rs`, already on `.`
since task 06) still split a target string by hand:**

```
rg -nE "rsplit\('[/:.]'\)|split\('[/:.]'\)|splitn\([^)]*'[/:.]'|rsplitn\([^)]*'[/:.]'|split_once\('[/:.]'\)|rsplit_once\('[/:.]'\)|strip_prefix\('[/:.]'\)|strip_suffix\('[/:.]'\)" -g '*.rs' crates/
```

Checked directly against pull request 226's own final commit (`21bc58f4`) - not `origin/main`,
which lacks that pull request's own migration and so cannot show what this task will actually
face - re-running this now finds 14 lines, not six, grouped into five kinds:

- Three lines are the kernel's own new-grammar parser, `crates/kernel/src/target.rs`'s
  `split_tab_new`/`split_pane_new` (splitting on `:` and `.`) - legitimate, the one parser
  everything else is meant to call.
- Two lines are the old grammar's own structural code, already named in task 06's own point
  (6): `crates/kernel/src/target.rs`'s `split_path_old` and `crates/server/src/dispatch/
  lookup.rs`'s matching branch. Both are deleted by this task's own "What to build," above -
  gone by the time this task's own Done when is checked.
- Two lines are the real de-parsers task 06's own point (6) named and gave an owner: `crates/
  app/src/window.rs::pane_id_from_target` (owner: window task 03) and `crates/server/src/
  connection.rs::parse_target_pane_id` (owner: task 13, and now also this task's own "What to
  build," above, for its old-form branch specifically).
- Four lines are test-fixture conveniences that derive one target or id from another target
  *this same test already built and already knows is valid*, not a second parse of anything a
  caller sent in: `crates/server/tests/attach.rs`, `pane_page.rs` and `pane_send.rs`'s own
  `tab_path_of`, and `crates/server/src/connection.rs`'s own `new_pane_path` test helper. Task
  06's own plan text already names this exact shape, for this exact function, as a deliberate
  exception (`attach.rs`: "`tab_path_of`... stays `/`-shaped too... it only ever consumes this
  function's own return value") - task 13 migrates `attach.rs`'s copy off `/` but does not
  change what kind of thing it is, and does not touch the other three.
- Three lines are unrelated noise, where `/`, `:` or `.` is a separator for something that is
  not a target at all: `crates/kernel/src/terminal.rs`'s `steg://`-style URI host/path split
  (already named in task 06's point (6)); `crates/server/src/dispatch/mod.rs::dispatch_raw`'s
  `request.method.split_once('.')` (a dispatched method's own `{noun}.{verb}` name, such as
  `pane.attach`, not a target); and `crates/server/tests/openpty_race.rs::parse_line`'s
  `rest.split(':')` (a worker fixture's own `"done:<total>:<failures>"` protocol line).

Once task 13 and window task 03 both land, re-run this same search: it must return nothing
outside the kernel's own new-grammar parser (`split_tab_new`/`split_pane_new`, now the *only*
parser, old and new both, once this task's own removal lands below), the four named test-fixture
conveniences just above, and the three named non-target noise lines. `window.rs::
pane_id_from_target` is gone (window task 03); `connection.rs::parse_target_pane_id` calls the
kernel's own parser rather than hand-splitting (task 13); nothing else outside those exceptions
remains. Post this search's output on the pull request, so a reviewer can check it directly
rather than take this task's word for it.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `crates/kernel/src/target.rs`'s `_old` module/functions and their own three suffix-kind tests
  are deleted wholesale, not edited to pass.
- `Tree::resolve_session`/`resolve_client`/`resolve_tab_path`/`resolve_pane_path` refuse a part
  containing `/` with `Error::InvalidTargetPath` and the message `"{part:?} is not a valid
  target: use ':' between a session and what follows it, '.' between a tab and a pane, never
  '/'"`, proven by a refusal test using that exact message.
- `crates/server/src/dispatch/lookup.rs`'s old-vs-new branches are removed, calling the kernel's
  single parser directly.
- `crates/server/src/connection.rs::parse_target_pane_id`'s old-form branch (task 13's own
  `rsplit('/')` path) is removed; only the new-grammar wrapper remains, confirmed by reading the
  diff, not assumed.
- `docs/spec/doc-15 - Spec-domain.md` R10 is reworded: the suffix clause is gone, the marked-id
  and position-guard wording is in.
- The negative control is posted on the pull request: the new refusal test fails against the
  pre-removal code (migration done, `_old` path still present), then passes once restored to
  the final commit - both at the same commit, per the testing skill.
- `asdlc task list` shows `13-nothing-takes-a-target-string-apart` and `a-window-to-work-in`'s
  `03-attach-and-draw-every-pane` both `done` before this task starts, confirmed on the pull
  request (Amended 2026-12-21).
- The widened consumption-side search in "Amended 2026-12-21" above is re-run at the final
  commit and posted on the pull request, returning nothing outside: the kernel's own
  `split_tab_new`/`split_pane_new`; the four named test-fixture conveniences (`attach.rs`,
  `pane_page.rs`, `pane_send.rs`'s own `tab_path_of`, and `connection.rs`'s own `new_pane_path`
  test helper); and the three named non-target noise lines (`dispatch/mod.rs`'s method-name
  split, `openpty_race.rs`'s worker-protocol split, `terminal.rs`'s `steg://` split).
- No image owed: nothing drawn changes.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
