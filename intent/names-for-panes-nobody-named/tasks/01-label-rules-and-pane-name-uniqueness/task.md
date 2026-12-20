---
kind: task
step: 1
delivers: [R7]
size: 3
---
# Task: kernel: widen label bans and refuse a label that collides with any pane's current name

## What to build

This is plan step 1. Read the plan's own step-1 text in full before starting; the summary
below names the files and functions, not every line of reasoning behind them.

`crates/kernel/src/label.rs::validate` widens the refusal from "contains `/`, or is made only
of digits" to also refuse: contains `:` or `.` (reserved now for the tmux-style separators a
later task makes real); begins with `@` (reserved for the marked-id sigil a later task makes
real); or is eight or more characters of nothing but hexadecimal digits (so a label can never
be misread as a full identifier). Join all six checks in one `if`. Update `validate`'s own doc
comment, and its `#[cfg(test)]` module: one new test per added ban, plus one regression test
proving an all-digit label under eight characters is still refused by the existing rule (so the
new eight-or-more-hex-digit guard is proven not to have replaced it).

`crates/kernel/src/error.rs` gains a new variant, `LabelCollidesWithPaneName { label: String,
holder: PaneId }` - new information, not a reuse of `InvalidLabel`, which is about shape, not
collision. Give it a `Display` arm (naming `holder`, quoting `label`) and a `source()` arm
returning `None`, the same as every other data-only variant.

`crates/kernel/src/tree.rs` gains a new method, `Tree::set_pane_label(&mut self, pane: PaneId,
label: Option<String>) -> Result<(), Error>`. When `label` is `Some`, check it first against
every pane's current `label()` in the tree - there is no `Pane::name()` yet, that is the next
task's own addition, which will change this same check to read `name()` instead once it exists
(so a collision against a *generated* name is not caught until then; the next task's body
restates this) - and if any other pane's label already equals it, return
`Error::LabelCollidesWithPaneName` naming that pane, before calling `label::validate` and before
touching `pane_mut`, so a refused call changes nothing. When `label` is `None` (clearing), skip
the check and clear as today. Add a private iterator helper, `fn all_panes(&self) -> impl
Iterator<Item = &Pane>` (`self.sessions().iter().flat_map(Session::tabs).flat_map(Tab::panes)`),
the same "search the whole tree" shape `session_owning_tab_mut`/`tab_owning_pane_mut` already
give this file.

`crates/server/src/dispatch/pane.rs` - the `set`/`unset` label arms change from `pane_mut(tree,
id)?.set_label(Some(label.to_string()))`/`pane_mut(tree, id)?.set_label(None)` to
`tree.set_pane_label(id, Some(label.to_string()))`/`tree.set_pane_label(id, None)`, each still
`.map_err(map_kernel_error)?`. `split`'s own label arm changes the same way:
`pane_mut(tree, new_pane).and_then(|pane| pane.set_label(Some(label.to_string())).map_err(map_kernel_error))`
becomes `tree.set_pane_label(new_pane, Some(label.to_string())).map_err(map_kernel_error)` - the
same function every other path now calls, so a label given at split time is checked against
every pane's current name exactly as `pane.set --label` is. `split`'s existing rollback (closing
the half-made pane, restoring the tab's previous current pane on any `Err`) is unchanged and
still runs on this refusal.

`crates/kernel/src/pane.rs::set_label` narrows from `pub` to `pub(crate)` once this lands: after
`set`/`unset`/`split` all go through `Tree::set_pane_label`, nothing outside `steg-kernel` calls
`Pane::set_label` directly any more (no caller in `crates/sdk`, `crates/steg` or `crates/app`),
so the compiler - not a convention - is what stops a future path from skipping the collision
check (rust.md: "reach for `pub(crate)` before `pub`").

`crates/server/src/dispatch/kernel_error.rs` gains a new arm, `Error::LabelCollidesWithPaneName
{ .. } => ApiError::new(ErrorCode::BadRequest, error.to_string())` - this file's own bucket for
"doesn't fit the described shape given what's known," the same reasoning `InvalidLabel`/
`InvalidTargetPath` already rest on; no new wire error code, no protocol version bump. One new
test proving the mapping.

`docs/spec/doc-2 - Spec-CLI.md` section 4's label-ban bullet ("A label may not contain `/`, and
may not be all digits") is widened in this task to name the new bans too - a narrow, one-bullet
edit, ahead of section 4's wholesale reword in a later task (the one that lands the tmux-style
grammar in-repo), since this task's own behaviour is exactly what that bullet states.

This task changes command behaviour (a new label refusal reaches the wire) and reads its spec
passage in the same pull request, per the above.

No app change, no app rebuild needed to observe this: it is a server/CLI-only behaviour change.
**Needs a server restart** to take effect: an already-running server process keeps running its
old binary's code until it is stopped and a new one started. The app is unaffected.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `label::validate` refuses a label containing `:` or `.`, a label beginning with `@`, and a
  label of eight or more hexadecimal-only characters, joining these with the two existing bans
  (`/`, all-digit) in one `if`, each new ban proven by its own test.
- A regression test proves an all-digit label under eight characters is still refused by the
  existing ban (the new eight-or-more-hex-digit guard has not replaced it).
- `Tree::set_pane_label` refuses a label that equals another pane's current `label()`, naming
  the holder via `Error::LabelCollidesWithPaneName`, before `label::validate` runs and before any
  mutation; clearing a label (`None`) skips the check entirely; setting a fresh, non-colliding
  label still succeeds. Each proven by its own unit test.
- `crates/server/src/dispatch/pane.rs`'s `set`/`unset`/`split` label arms all call
  `tree.set_pane_label` instead of `pane_mut(...).set_label(...)`; `crates/kernel/src/pane.rs::
  set_label` is `pub(crate)`, so no path outside the kernel can reach it any other way.
- `crates/server/src/dispatch/kernel_error.rs` maps `Error::LabelCollidesWithPaneName` to
  `ApiError::new(ErrorCode::BadRequest, ...)`, proven by a test.
- A functional test in `crates/server/tests/dispatch/pane.rs` proves `pane.set --label` reaches
  the wire as `BadRequest` on a collision.
- A functional test in `crates/server/tests/dispatch/pane.rs` proves `pane split --label`
  colliding with an existing pane's current name comes back `BadRequest`, and that the split is
  rolled back exactly as it already is for today's shape-only refusal (the new pane is gone, the
  tab's current pane is restored).
- `docs/spec/doc-2 - Spec-CLI.md` section 4's label-ban bullet names the new bans (the narrow
  edit only - the wholesale reword of section 4 belongs to a later task).
- Negative control, posted on the pull request: with `Tree::set_pane_label`'s collision check
  disabled by a scratch edit, the refusal test for a colliding label fails; restored to the
  final commit, it passes.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.

## Amended 2026-12-20

`pane split --label` was left out: `dispatch::pane::split` set the new pane's label by
calling `Pane::set_label` directly - the same call this task's own text replaced for
`set`/`unset` - so a split could still create a pane whose label collided with another
pane's current name. PR 176's builder found this independently and posted it as a
reviewer finding, not fixed, since the task's own text scoped it to `set`/`unset`.

`names-for-panes-nobody-named.R7` already says "a new label is refused ... if it equals
any pane's current name ... anywhere on the server," with no carve-out for which command
set it, and the spec's own Design section says the uniqueness check is "a second check,
called from wherever a pane's label is actually set." `split`'s own call to
`Pane::set_label` is one of those places. This brings the task back in line with R7
already in force, not a widening of what R7 asks for.

The "What to build" paragraph for `crates/server/src/dispatch/pane.rs` now covers
`split`'s label arm alongside `set`/`unset`, routed through the same
`Tree::set_pane_label`, with `Pane::set_label` narrowed to `pub(crate)` so the collision
check cannot be skipped by a future path either. The "Done when" line naming those arms
is reworded to all three, and a new line asks for a functional test proving a colliding
`pane split --label` is refused with the split's existing rollback intact.

A second finding on the same pull request - that the six character-ban refusals share
one message, so a person cannot tell which rule their label broke - is not made part of
this task. R7 asks only that the bans widen and that a collision name the pane holding
the name; R9 is about an unresolved target's own candidates, a different error entirely.
Neither, as written, already asks for the message to say which ban fired, so it is
carried as a separate item needing its own requirement, not folded into this task.

The orchestrator decided this, standing in for the owner, on 2026-12-20. Being built in
pull request 176 (bruk-io/steg), open at the time of this amendment.
