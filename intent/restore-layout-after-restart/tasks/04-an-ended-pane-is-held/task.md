---
kind: task
step: 3
delivers: [R4, R5]
depends: [03-the-layout-is-saved-after-each-change]
size: 5
---
# Task: A pane whose program ended stays in the saved layout for 5 seconds

## What to build

Step 3 of `intent/restore-layout-after-restart/plan.md` (R4, R5; spec "Why a stop needs care" and C6).

A shell pane whose program ends is closed (`closes_on_exit` in `crates/kernel/src/pane.rs`, `PaneEvent::Exited` in `runtime/events.rs`). Saved as it happens, a shutdown that ends shells before the server would lose them.

- `crates/kernel/src/held.rs` (new), pure, times passed in: a pane closed by its program ending is held for 5 seconds with the arrangement of its tab as it was. A merge puts held panes back into the live arrangement: beside the surviving sibling with the same side and ratio, else by splitting the tab's first pane; a tab or session that went with it is put back at its position. A tab or session closed by a request drops its holds.
- `crates/server/src/saver.rs` also wakes when a hold ends, and a stop writes the arrangement with its holds.

It is five because the merge is the hardest logic in the plan: wrong, it loses or brings back panes. Test it with every order of exits, splits, moves and closes.

A person can try: type `exit` in a pane and read the file before and after 5 seconds.

## Done when

- After a shell's `exit` the file still has the pane until 5 s have passed, and then does not.
- Shells killed and then the server stopped at once, and the server sent `SIGKILL` within 5 s, both leave a file with the panes (`crates/server/tests/saved_layout.rs`).
- With holds turned off, that test fails.
- A close asked for by a request is out of the file within 2 s, held or not.
- `held.rs` unit tests cover the orders of exits, splits, moves and closes with given times.
- `just check` passes.
