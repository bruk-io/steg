---
kind: task
step: 2
delivers: [R15, R16, R22, R24, R25]
depends: [02-the-layout-is-written-at-stop]
size: 5
---
# Task: The layout is saved after each change, and server show says when saving fails

## What to build

The second of two tasks for step 2 of `intent/restore-layout-after-restart/plan.md`: save after each change, and say when saving fails. It builds on the arrangement and `saved.rs` from `02`. This is the riskiest part of the plan: a change path that is missed loses that change silently.

- `crates/server/src/saver.rs` (new): a thread that writes the newest arrangement it has been sent. `Runtime::handle` (`runtime/mod.rs`) and `apply_event_locked` (`runtime/events.rs`) build the arrangement under the state lock after a change and send it if it differs. Nothing is written under the lock (R24).
- A failed write keeps the old file, is retried at the next change, and is recorded so that `server show` says saving is failing (`ServerRecord` in `crates/sdk/src/record.rs`, `server_fields()` in the description, `dispatch/server.rs`, `dispatch/outcome.rs`).
- A stop: `Runtime::stop` (`lifecycle.rs`) writes the arrangement and stops the saver for good, before `force_end`. The join of the saver is bounded.

It is five because every change to the tree has to reach the saver and the writer must never hold up the server. Drive each tree method through `Runtime::handle` in the server test and read the file (`crates/server/tests/saved_layout.rs`, new).

## Done when

- Each kind of change (create, close, split, move, resize, rename, recolour, current tab and pane, fill) is in the file within 2 s.
- A change followed at once by `steg server stop` is in the file.
- After `pane close`, `tab close` and `session close` the file is without them within 2 s.
- With a read-only state folder the server goes on and `steg server show` says saving is failing; the old file is unchanged.
- With a writer that never returns, `pane send`, output and `session list` answer as usual and `server stop` ends.
- `just check` passes.
