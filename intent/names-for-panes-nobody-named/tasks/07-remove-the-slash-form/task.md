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
migration task with nothing else merged between them. Depends on that task: nothing in the
repository may still depend on `/` working when this task deletes the path that makes it work.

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
`/`-acceptance) that nothing in the repository has relied on since the migration task landed.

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
- `docs/spec/doc-15 - Spec-domain.md` R10 is reworded: the suffix clause is gone, the marked-id
  and position-guard wording is in.
- The negative control is posted on the pull request: the new refusal test fails against the
  pre-removal code (migration done, `_old` path still present), then passes once restored to
  the final commit - both at the same commit, per the testing skill.
- No image owed: nothing drawn changes.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
