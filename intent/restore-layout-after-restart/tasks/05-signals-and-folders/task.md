---
kind: task
step: 4
delivers: [R6]
depends: [03-the-layout-is-saved-after-each-change]
size: 3
---
# Task: Signals stop the server cleanly, and each pane's folder is saved

## What to build

Step 4 of `intent/restore-layout-after-restart/plan.md` (R6, R9's saving half; spec "Folders").

- The pane's folder: `Front::look` (`crates/server/src/front.rs`) also reads `process::folder` of the pane's own process at every look, whatever the program reported, and sends it as a new `PaneEvent`. `Pane` (`crates/kernel/src/pane.rs`) keeps it apart from `cwd`. `crates/kernel/src/restore.rs` takes the saved folder from that alone, and `Runtime::stop` (`runtime/lifecycle.rs`) reads each live pane's once more before it writes.
- `crates/server/src/signals.rs` (new): blocks `SIGTERM`, `SIGINT` and `SIGHUP` before any thread is started and waits for them with `sigwait` on a thread that calls `Stopper::stop()` (`listen.rs`). `run_server_start` (`crates/steg/src/main.rs`) calls it; `listen::run` does not, so tests keep their own signals. `portable-pty` 0.9 clears the signal mask in the child (`unix.rs`), so panes are not affected.

A person can try: `cd` in a pane, send the server `SIGTERM`, then read the file.

## Done when

- After `cd` in a pane, the saved folder is the new one within 2 s and after a stop.
- A folder sent by an escape sequence is not in the file.
- A change followed at once by `SIGTERM`, `SIGINT` or `SIGHUP` is in the file, and the server ends as it does for `server stop`.
- A program in a pane still receives those signals as before.
- `just check` passes.
