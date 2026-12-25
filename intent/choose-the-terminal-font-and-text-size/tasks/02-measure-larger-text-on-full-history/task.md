---
kind: task
step: 2
delivers: []
size: 2
---
# Task: Measure what larger text does to a full history

## What to build

Step 2 of `intent/choose-the-terminal-font-and-text-size/plan.md`: groundwork for the spec's area of concern C3. Larger text gives a pane fewer columns, wrapped lines take more rows, and history is limited by rows (doc-9 R15, 10,000 lines).

Add a test to `crates/kernel/src/terminal.rs`: a `Terminal::new(80, 24, 10_000)` given more than 10,000 rows of 79-character lines, resized to 40 columns and back to 80, comparing the oldest line still held before and after. Do the same with short lines.

The test records what the engine does today; it changes no behaviour. The pull request states the counts. If lines are lost, say so to Bruk in the pull request: whether that is acceptable is his to decide, and no other task of this intent waits for the answer (spec R9 lets a font change do only what a window resize does).

## Done when

- A test in `crates/kernel/src/terminal.rs` covers the 79-character case and the short-line case, and asserts the oldest line held after each resize.
- The pull request states the counts before and after, and says plainly whether lines are lost.
- No code outside tests changes.
- `just check` passes.
