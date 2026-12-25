---
kind: task
step: 2
delivers: [R1, R3, R4, R5, R6, R15, R16, R17, R19]
depends: [01-escaper-and-file-checks]
size: 3
---
# Task: The launcher that feeds less through a pipe

## What to build

Plan step 2, first of two pieces: the launcher and the feed. Nothing shows a file to a person yet; the task `03-show-a-text-file` wires it to `pane split --file`. The step is split because it is larger than one task, and this piece can be proven on its own.

Why a launcher: macOS `/usr/bin/less` (668), tried on 2026-12-25, never sees the end of a named pipe it opens itself, but works with an anonymous pipe on standard input, taking keys from the terminal. `portable-pty` always gives a program the terminal as standard input.

- In `crates/server/src/viewer.rs`: `pub fn exec(fifo)` starts `/bin/cat <fifo>` with its output piped, in a process group of its own (so ctrl-C in `less` does not cut the feed), then replaces itself with `/usr/bin/less`, that pipe as standard input. No shell. `less` is then the pane's process.
- In `crates/steg/src/main.rs`: when the first argument is `__viewer`, call it before the command tree is built. It is not a command: it is in no help, completion or description (the intent forbids a new verb). A binary replaced by an upgrade while the server runs must still understand it.
- In `viewer.rs`: make a mode-0700 folder under the temporary folder holding one named pipe per run, and a writer thread. The thread opens the pipe without blocking until `cat` has it or the run ends, removes the name and the folder, then copies in chunks, through the escaper of task 01 from the already open file handle. Nothing opens or writes under the server's lock.

## Done when

- A test runs `steg __viewer <fifo>` with the writer feeding a file holding control characters and receives the escaped text.
- A test shows the named pipe and its folder are mode-0700-protected and gone once the reader has the pipe.
- A test shows a run that ends before anything opens the pipe leaves no thread waiting and no pipe or folder behind.
- `__viewer` appears in no help, completion or description; `crates/steg/tests/cli_drift.rs` still passes.
- `just check` passes.
