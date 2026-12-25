---
kind: task
step: 1
delivers: [R10]
size: 5
---
# Task: Closing and quitting send what was already typed

## What to build

Step 1 of `intent/open-more-than-one-window/plan.md`, delivering R10 of its spec. Closing a window or quitting sends every byte the window has accepted for a pane before its connection ends. Today `Writer::stop` (`crates/app/src/client.rs`) shuts the socket at once, and the quit path does not run `teardown`.

It is a 5 because it changes how every window closes, with threads, ordering between writer and reader, and a quit that must neither lose input nor hang. It is not split: the writer's finish, the drain and the quit observer are of no use apart.

- `crates/app/src/client.rs`: `Writer` gains a way to finish as well as to stop. Finishing queues anything gathered, drops the sender, and lets `write_loop` write what is left and then `shutdown(Write)` the socket only. `write_loop` writes in pieces and counts them, so a waiter can tell a slow server from a stopped one. `Client` reports when its reader reaches end of file.
- `crates/app/src/drain.rs` (new, declared in `crates/app/src/lib.rs`): takes a `Client` and a `Writer` and, on a thread of its own, waits for the writer to finish and the server to close, then stops both. The reader must go on reading meanwhile: stopping it first shuts the shared socket, and a server whose write fails may discard what it has not read. When nothing has been written or read for 2 seconds it stops both anyway, and that input is lost without a word (the spec's C2). It keeps a list of the drains still running.
- `crates/app/src/window.rs`: `teardown` hands the pair to `drain` in place of `end_attachment`, returns at once, and also runs when the window entity is released. Held text (`Hold`) is dropped as now.
- `crates/app/src/application.rs`: an `on_app_quit` observer drains every open window at once and blocks there for all drains, under the same 2 second rule. It blocks inside the callback, not in the future it returns, which GPUI gives only 200 ms (`SHUTDOWN_TIMEOUT`).

Tests:

- `AppWindow` gains a `pub(crate)` constructor that takes `ConnectOptions`.
- `RealServer` moves from the tests in `crates/app/src/startup.rs` to `crates/app/src/test_server.rs` (new).
- `crates/app/src/window/attachment_tests/two_windows.rs` (new) starts here with one window on a real server: paste more than the socket holds, close at once and compare what the program read, and the same with a quit.
- `drain.rs` has its test against a peer that reads nothing.

To try it by hand: paste a few thousand lines into `cat > file`, press Cmd-Q at once, reopen and count the lines.

## Done when

- A paste larger than the socket holds, followed at once by closing the window, is read whole by the program.
- The same holds when the app is quit instead.
- Against a peer that reads nothing, the drain ends after 2 seconds without progress, and neither the main thread nor another window is held by it.
- Text held for a session not yet drawn is discarded and sent to no pane.
- The tests listed above exist and `just check` passes.
