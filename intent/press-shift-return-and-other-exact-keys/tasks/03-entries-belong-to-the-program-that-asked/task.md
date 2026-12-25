---
kind: task
step: 2
delivers: [R2, R9]
depends: [02-kernel-keeps-what-programs-asked]
size: 5
---
# Task: A request counts only while the program that made it is in front

## What to build

Read `intent/press-shift-return-and-other-exact-keys/spec.md` and `plan.md` first. "The protocol" is the kitty keyboard protocol as <https://sw.kovidgoyal.net/kitty/keyboard-protocol/> gives it, "level 1" is its flag 1, and `CSI` is `ESC [`.

The rest of plan step 2 (R2, R9): each entry belongs to the process group that asked. It builds on the stacks of `02-kernel-keeps-what-programs-asked`. Nothing reads the answer yet, so there is nothing to try by hand. The proof with a real shell is in `05-screen-says-the-protocol-is-in-force`, where the answer can first be seen.

- `crates/kernel/src/terminal.rs`: `write` takes a group source, a closure that answers the group in front and the pane's own, and asks it at the moment it applies a push or a set, so the first request is already noted against a known group (as `Front::output` takes a closure for what it may not need). A terminal built with no source still works, so a terminal in a test needs none. New plain-value methods take the group in front, the pane's own group and the groups that are gone, and list the noted groups. Gone groups lose their entries, also from under the top of a stack. A command-ended mark (`OSC 133;D`), with or without an exit code, drops the entries noted against the pane's own group and no other.
- `crates/server/src/signal.rs`: whether a group still has a process (`killpg` with no signal; only "no such process" means gone, a stopped group counts as there).
- `crates/server/src/pane.rs`: in the `PtyBytes` arm, pass `terminal.write` that source over `gate.groups()`, and before it hand over the gone groups. Do the same after `look_in_front`, and arm a tick when whether the protocol is in force changed, so a program brought back by `fg` is not missed. When nothing has been asked and the piece holds no request, do no extra system call.

The kernel does no I/O: it is given plain values.

This is a 5: a wrong stack or a wrong group leaves a shell where Ctrl-C does not interrupt, and it depends on how the system reports process groups. It is not split further because the group source, the gone groups and the mark's rule are one test of who an entry belongs to.

## Done when

- A kernel test shows the first push into a new terminal with a group source is noted against the group in front, and that its entry goes when that group is gone.
- A kernel test shows a gone group under the top of the stack loses its entry.
- Kernel tests show a command-ended mark, with and without a code, drops the pane's own group's entries and no other group's.
- A test shows a stopped group counts as still there and a finished one as gone.
- With nothing asked and no request in the piece, the server makes no added system call.
- `just check` passes.
