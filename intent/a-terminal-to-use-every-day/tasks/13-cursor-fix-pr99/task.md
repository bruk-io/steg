---
kind: task
step: 13
delivers: [R8]
size: 1
---
# Task: R8: pointer to pull request 99 (no code in this task)

## What to build

No code in this task. Pull request 99 (`task-1.153-kernel-a-cursor-move-with-no-cell-change`)
is the whole of R8: an arrow key or a non-erasing backspace redraws the cursor in the same
frame it moves, already built in `crates/app/src/model.rs` and `crates/kernel/src/terminal.rs`,
waiting only on Bruk's own live run before it merges to `main`.

This task exists only so `asdlc document check` sees R8 delivered somewhere, and so Task 03
(kernel mode facts) has a named, checkable fact to point at for the collision its own
`changes_since` edit has with pull request 99's `last_reported_cursor` mechanism, in the same
function and the same match arm.

Do not write a second copy of pull request 99's fix. Do not merge pull request 99 - that is
Bruk's own call, after his live run.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- R8 is recorded as delivered by pull request 99, not rebuilt by this task.
- Task 03's own task says plainly what it does depending on whether pull request 99 has merged
  by the time it starts.
