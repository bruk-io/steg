---
kind: task
step: 5
delivers: [R11, R13]
size: 3
---
# Task: pane send to a restored pane needs --force

## What to build

Step 5 of `intent/restore-layout-after-restart/plan.md` (R11, R13; spec C3). It comes before restoring, so that no server restores a pane without the refusal. Nothing marks a pane restored until the restore task (`08`); the tests here mark one themselves.

- `crates/kernel/src/pane.rs`: a pane can be marked restored. `PaneRecord` (`crates/sdk/src/record.rs`) gains `restored`, optional and defaulted; the description's pane fields follow.
- `note_input_locked` (`runtime/events.rs`) and a successful `pane send` clear the mark.
- `pane.send` gains the switch `force` (`crates/sdk/src/description/methods/pane.rs`). `dispatch/pane.rs::send` refuses a restored pane without it, with a new `ErrorCode::PaneRestored` (`methods/errors.rs`), exit status 1, saying the pane was restored and `--force` sends anyway. `api call` gets the same refusal. The window's keystrokes go on the attachment (`send_input`), not `pane.send`, and are never refused.
- This replaces `closing-an-idle-pane` R5 for restored panes only: an ordinary idle shell still takes `pane send`.

## Done when

- In tests in `dispatch/pane.rs` and `runtime/input.rs`, `pane send` and `api call pane.send` to a marked pane fail with status 1, say it was restored and name `--force`, and nothing arrives.
- `--force` sends and clears the mark; a later `pane send` without it succeeds.
- Typing on an attachment clears the mark.
- A pane's record shows `restored` while marked.
- An ordinary idle shell still takes `pane send`.
- `just check` passes.
