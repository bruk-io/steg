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
`.map_err(map_kernel_error)?`.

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
- `crates/server/src/dispatch/pane.rs`'s `set`/`unset` label arms call `tree.set_pane_label`
  instead of `pane_mut(...).set_label(...)`.
- `crates/server/src/dispatch/kernel_error.rs` maps `Error::LabelCollidesWithPaneName` to
  `ApiError::new(ErrorCode::BadRequest, ...)`, proven by a test.
- A functional test in `crates/server/tests/dispatch/pane.rs` proves `pane.set --label` reaches
  the wire as `BadRequest` on a collision.
- `docs/spec/doc-2 - Spec-CLI.md` section 4's label-ban bullet names the new bans (the narrow
  edit only - the wholesale reword of section 4 belongs to a later task).
- Negative control, posted on the pull request: with `Tree::set_pane_label`'s collision check
  disabled by a scratch edit, the refusal test for a colliding label fails; restored to the
  final commit, it passes.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
