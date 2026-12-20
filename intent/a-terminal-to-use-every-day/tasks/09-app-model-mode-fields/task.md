---
kind: task
step: 9
delivers: [R10, R11]
depends: [03-kernel-mode-facts, 06-app-key-mouse-paste-encoders]
size: 3
---
# Task: app: R4's fields on the model, wiring Step 6's placeholders

## What to build

**Before writing any code**, check the root `Cargo.toml` for the git-pinned `gpui` dependency,
the same check Task 08 makes. If it still reads `gpui = { version = "=0.2.2" }`, the sibling
intent `record-the-app-without-a-window`'s own GPUI-pin-move task is not yet on `main`. Stop
and report that back rather than building this task's window-adjacent code against the version
pinned today.

Add the four R4 fields to `Model` (`crates/app/src/model.rs`): set from `Screen`'s own fields in
`from_snapshot` (lines 61-67); updated in `apply`'s `Delta` arm (lines 93-100, the same place
`cursor` already is) and replaced wholesale in the `Full` arm (lines 101-105, beside `size`).
Add accessors (`application_cursor_keys()`, `bracketed_paste()`, `mouse()`, `alternate_screen()`
- `cursor()`'s own shape, lines 82-84). Replace Task 06's two placeholders: `on_key_down`'s call
to `key_to_bytes` (`main.rs`) now passes `state.model.borrow().application_cursor_keys()`;
`send_pasted_text`'s call passes `state.model.borrow().bracketed_paste()`. Extend `model.rs`'s
own tests for the four new fields' `from_snapshot`/`Delta`/`Full` behaviour, the same shape the
existing row/cursor/size tests already use.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The root `Cargo.toml`'s `gpui` pin was checked before any code was written, and the outcome is
  reported on this task's own pull request.
- `Model`'s four new accessors exist, each tested for `from_snapshot`/`Delta`/`Full` behaviour.
- Both of Task 06's placeholders (`application_cursor_keys`, `bracketed_paste`) are replaced
  with the real values read from `Model`.
- `just check` passes on this task's own branch, built on top of Tasks 03 and 06, and the
  sibling intent's GPUI move.
