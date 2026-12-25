---
kind: task
step: 4
delivers: [R7, R8, R9, R10, R11, R12, R13, R14, R15, R16]
depends: [01-doc-2-describes-the-new-pane-send]
size: 2
---
# Task: Move the paste function into the sdk

## What to build

The first part of step 4 of `intent/send-a-prompt-or-interrupt-to-a-pane/plan.md`: the move only, with no change in behaviour. The switches `--paste` and `--submit`, and the requirements listed in this task's frontmatter as a whole, are met by task `05-paste-and-submit`. Of them, this task covers the byte rules of R8 and R9.

- `crates/sdk/src/paste.rs` (new, no I/O), exported from `lib.rs`: move `strip_bracketed_paste_end_marker`, `wrap_bracketed_paste` and `pasted_bytes` from `crates/app/src/window.rs`, and `normalize_line_endings` from `crates/app/src/ime.rs`, with their pure tests.
- `window.rs` (`send_pasted_text_for_model` stays in the app and calls the moved functions) and `ime.rs` call them.
- The app sends the same bytes as before.

## Done when

- The four functions are defined only in `crates/sdk/src/paste.rs`, and the app calls them.
- `paste.rs` unit tests cover removal of every ESC `[201~`, the nested case included (R8), and CR LF, LF and a trailing line ending (R9).
- The app's existing paste tests pass with their expected bytes unchanged.
- `just check` passes.
