---
kind: task
step: 3
delivers: [R17, R18, R19]
depends: [01-doc-2-describes-the-new-pane-send]
size: 5
---
# Task: A send that was not taken, or may not have been, fails

## What to build

Step 3 of `intent/send-a-prompt-or-interrupt-to-a-pane/plan.md` (R17, R18, R19 in `intent/send-a-prompt-or-interrupt-to-a-pane/spec.md`). Today `pane.send` answers ok even when the input is dropped. It is a 5 because `pane.send` now waits on the pane's thread, which adds ordering between requests and a new failure with a time limit. It is not split: the reply from the pane's thread, the new code and the wait are no use apart.

- `crates/server/src/program_input.rs`: `ProgramInput::write` returns whether the piece was taken, telling "too much unread" from "the writer thread has gone". An empty piece counts as taken. The attached-input path ignores the answer, as now.
- `crates/server/src/pane.rs`: a new `PaneCommand::Send` carrying what to send and a reply channel, and a sender for it beside `CaptureSender`. What to send is either text or a list of key names (one name for now), never finished key bytes: the pane's thread turns names into bytes with `steg_sdk::named_key_bytes` and writes them as one piece. It answers not running (no current run, or the writer gone), not taken (limit reached) or taken. `PaneCommand::Input` stays for attached clients.
- `crates/server/src/runtime/input.rs`: `send_and_dispatch` queues the command while it holds the state lock, so requests keep their order, releases the lock, then waits with a limit equal to `CAPTURE_TIMEOUT`, as `capture_and_dispatch` does. Not running is `ProgramNotRunning`. Not taken is a new code, `InputNotTaken`. A timeout or a dropped reply fails with a message that the input may still arrive (`TimedOut` for a timeout), not with `map_pane_error`'s `EngineFailed`.
- `crates/sdk/src/description/shapes.rs` and `methods/errors.rs`: `ErrorCode::InputNotTaken`, exit status 1. `methods/pane.rs` lists it and `TimedOut` for `pane.send`, and its `details` says that ok means the input is queued, not read, and that it waits behind unread input, Ctrl-C included.

The order of input is not changed: Ctrl-C does not overtake unread input. Typing and pasting in the window are still dropped silently. Waiting with the state lock held would stall every client, so it must be released first.

## Done when

- Tests in `pane.rs` with a writer that never reads, filled past the limit, answer not taken; with no current run, `ProgramNotRunning` (R17).
- A test through `send_and_dispatch` or the socket, with a program that never reads and its input filled past the limit, gets `InputNotTaken` with a message saying the input was not taken, never ok; a program that has gone gives `ProgramNotRunning`. A test shows `InputNotTaken` maps to CLI exit status 1 (R17).
- Unit tests in `program_input.rs` cover what `write` returns.
- A test in `pane.rs` or `runtime/input.rs` with a held worker (`crates/server/tests/support/held_pane.rs`) and a short limit sees the "may still arrive" message (R18).
- The state lock is not held while `send_and_dispatch` waits.
- `steg pane send --help` says both that ok means queued, not read, and that input waits behind unread input, Ctrl-C included (R19).
- The existing tests of `pane_send.rs` and `crates/steg/tests/cli_send_and_watch.rs` pass unchanged.
- `just check` passes.
