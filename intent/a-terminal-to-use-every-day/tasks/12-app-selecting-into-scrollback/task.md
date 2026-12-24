---
kind: task
step: 12
delivers: [R7]
depends: [08-app-scroll-view, 11-app-selection-and-copy]
size: 1
---
# Task: Selecting into scrollback: pointer to task 11 (no code in this task)

## What to build

Nothing here. Task 11 anchors a selection to `RowId`s, which name a row whether it is live or in scrollback, so it builds this too, with the test this task asked for.

## Done when

- Task 11 is merged, with a test that a selection dragged into scrollback reads its text from the rows already fetched.
