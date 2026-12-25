---
kind: task
step: 9
delivers: [R12]
depends: [07-wait-for-a-typed-command]
size: 3
---
# Task: A command wait that times out says what the shell was last doing

## What to build

Plan step 9. Spec R12: a command wait that times out says which of three things the shell was last known to be doing.

Also waits for `move-through-scrollback-from-the-keyboard`'s prompt mark on `main`: `133;P` in `PS1`, with the engine's erase on resize and scroll on clear turned off. That intent owns the mark; this task adds only `;k=<token>` to it, and there is never a second prompt report. `PS1` is kept unexported while it holds the token.

The parser (`crates/kernel/src/cursor_blink_request.rs`) reports the prompt mark and `command_log.rs` consumes it; `crates/kernel/src/pane.rs` keeps whether one has been seen. `timeout_wait_locked` (`crates/server/src/runtime/wait.rs`), and `--timeout 0`, choose the message from that state: no prompt reported (still starting, or its setup removed steg's hooks), at a prompt with no new command, or the command still running.

If `read-reference-docs-for-the-cli-and-api` is on `main` when this is built, run `just generate-reference` and include what it writes.

## Done when

- `command_wait.rs` gets each of the three messages, the first with a `.zshrc` that resets `precmd_functions`; each is status 1.
- `--timeout 0` gives the same messages.
- There is one prompt mark, it carries the token, and the token is not in any child's environment.
- Jumping between prompts and the pane's statuses still pass their tests.
- `just check` passes.
