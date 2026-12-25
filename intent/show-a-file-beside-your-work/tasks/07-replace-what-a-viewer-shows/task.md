---
kind: task
step: 5
delivers: [R9, R10]
depends: [06-reuse-the-pane-showing-a-file]
size: 5
---
# Task: pane set --file replaces what a viewer pane shows

## What to build

Plan step 5. `steg pane set --file <path>` replaces what a viewer pane shows (R9, R10). Add `file` to `pane.set`, handled in `crates/server/src/runtime/mod.rs` as a method that starts a program, not by the plain `dispatch` arm; the CLI makes the path absolute in `show_file.rs`. In this order:

1. Check the file (R5) and that the pane has `viewing`; otherwise refuse with status 1, before any other property (label, zoomed) is applied.
2. Take a new `replacing` lock of the runtime, always taken before the state lock, so two replacements and a reuse restart (task 06, which must take it too) cannot interleave. `pane start` on a viewing pane (and so Return in an ended viewer, task 04) takes it too, before the state lock, in both halves of that restart, and releases it between them: the file is still checked under neither lock. Otherwise a `pane start` arriving while step 3 waits would restart the old file, and step 4 would fail on a running pane after the person's viewer had been ended.
3. If the viewer is running, signal it as a close does (hang up, then kill after the grace), without the state lock, and wait until the tree shows the pane ended. Waiting only for the process (`PaneHandle::await_exit`) is not enough: the old run's exit may still be queued behind the new run's `Resume` and would mark the new viewer ended.
4. Under the state lock, check the pane still exists, set `viewing` and the program (`Tree` in `crates/kernel/src/tree.rs` gains a method for this, allowed only on a viewing pane that has ended), restart through `PaneHandle::restart`, then apply the other properties.

`pane.wait` on the old viewer ends with its exit code, and `pane.exited` is emitted, as for any ended run.

It is a 5, and the riskiest step: a stale exit of the replaced run, or a close arriving while the lock is dropped, would leave a live viewer marked ended or a process with no pane. It is not split because a replacement without the ordering would ship that race.

## Done when

- `cli_show_file.rs`: a running and an ended viewer are replaced, keeping identifier and place, and shown from the start; the same file after a change shows the new text (R9).
- `cli_show_file.rs`: each R5 refusal, with `--label` given, leaves the pane and its label as they were.
- `cli_show_file.rs`: after a replacement, showing the new file in that tab reuses the pane.
- `cli_show_file.rs`: many replacements in a row and at once, and a close during a replacement, leave no `less` or `cat` behind, and a surviving pane says running.
- `cli_show_file.rs`: `pane set --file` on a shell with a foreground job and on a command pane is refused with status 1 and each is still running (R10).
- A test sends `pane start` during a replacement and finds the new file shown, one viewer process and the pane running.
- `just check` passes.
