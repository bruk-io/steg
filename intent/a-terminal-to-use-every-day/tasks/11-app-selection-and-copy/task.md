---
kind: task
step: 11
delivers: [R7]
depends: [10-app-mouse-events]
size: 5
---
# Task: app: selection and copy

## What to build

This task is sized 5, not split: building the bounds, painting the highlight, click-count word/
line selection and the copy keystroke all act on the one selection state this task introduces -
splitting them would mean one piece of this task reviewed with no state for it to act on yet.

**Before writing any window-touching code**, check the root `Cargo.toml`'s `gpui` pin, the same
check Tasks 08-10 make. Stop and report if it still reads `gpui = { version = "=0.2.2" }`.

New `crates/app/src/selection.rs`: a pair of `(row, column)` bounds, kept beside `Model` (a
sibling `Rc<RefCell<...>>` field on `AttachedState`, `main.rs`, not inside `Model` itself - a
selection is a pair of bounds the app keeps alongside the model, not inside it). A pure function
building the plain text a selection covers from `Model`'s own rows (trimming trailing blank
cells per line, joining with `\n` - no soft-wrap handling, an explicit non-goal). A double-
click/triple-click reads gpui's own click-count off the mouse-down event (the same event Task
10's listener already receives) to select a word or a line instead of starting a drag. Paint the
highlight in `terminal_element.rs`, alongside `paint_grid`/`paint_cursor`. Copy on Cmd-C: a new
case in `on_key_down` (`main.rs`) beside the existing Cmd-V handling (`is_paste_keystroke`'s own
shape, lines 392-401), calling `cx.write_to_clipboard` with the selection's own text. Drop the
selection the moment the screen changes under it: `Model::apply` (or a thin wrapper `AppWindow`
already calls on every update) clears it on any `Delta`/`Full`.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The root `Cargo.toml`'s `gpui` pin was checked before any window code was written, and the
  outcome is reported on this task's own pull request.
- `selection.rs`'s own tests cover word selection, line selection, drag selection, trailing-
  whitespace trimming, join-by-newline, and the drop-on-screen-change rule.
- Copy is proved by the text handed to `cx.write_to_clipboard` in a test, never by reading the
  real clipboard - this task never touches the real clipboard.
- `just check` passes on this task's own branch, built on top of Task 10 and the sibling
  intent's GPUI move.
