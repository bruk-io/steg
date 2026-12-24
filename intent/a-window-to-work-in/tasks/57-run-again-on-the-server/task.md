---
kind: task
step: 38
delivers: [R50, R52]
size: 5
---
# Task: The server runs an ended pane's command again

## What to build

Groundwork for Return in an ended pane: any client can ask the server to run an ended pane's command again, and `steg pane start` does it from the command line.

Plan Step 38, all of it: read it first, with R50 to R52 in the spec. Three points of the step are settled here:

- **"Present size" is the size of the pane's own terminal.** `PaneHandle` remembers the size it was last given, at its start or by `resize`, which also reaches the terminal of an ended pane. Do not copy `start_and_dispatch`'s sum: with no window attached it falls back to `DEFAULT_PANE_SIZE`, and the new program would be told a size its terminal does not have.
- **If `Resume` cannot be sent**, the worker is gone. The relay is released all the same and the new process is ended and reaped, so neither a thread nor a program is left behind. The call answers `ProgramFailed` and the tree is untouched.
- **The test that holds `Resume` back has a time limit**, as has the one that runs `true` fifty times. A relay that is never released fails them and does not hang the run.

It is a 5 because the order between the relay, the worker and the tree is easy to get wrong and rarely shows. It is not split: the method is not safe to offer without that order.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- Every test in the step's proof passes, each that waits with a time limit.
- The test that holds `Resume` back fails without the relay's wait, and the pull request shows that failure.
- A test that a pane given a size other than the default, whose window has since gone, is run again by `steg pane start` with no window attached: `stty size` in the new run prints the terminal's own size.
- A test that when `Resume` cannot be sent the new process is gone, the relay thread has finished, and the pane is still ended in the tree.
- doc-2's section 8 has the `pane start` row.
- `just check` passes at the final commit.
