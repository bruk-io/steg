---
kind: task
step: 2
delivers: [R13, R14]
depends: [02-watch-clients-connect-and-leave]
size: 3
---
# Task: event watch shows clients starting and stopping viewing a session

## What to build

Step 2 of `intent/bring-work-in-front-of-the-person/plan.md`, second of two pieces: R14, the viewing events. The connect and leave events come from task `02-watch-clients-connect-and-leave`; this task's `delivers` is the whole step's.

- `crates/sdk/src/tree_event.rs` and `description/methods/event.rs` gain `client.started_viewing` and `client.stopped_viewing`, each with `client` and `session`. Raise the count in `description/methods/tests.rs` by two (to 21 as of the plan).
- `crates/server/src/runtime/viewing.rs` (new) takes a snapshot of which sessions each client views (`Tree::sessions_viewed` in `crates/kernel/src/tree.rs`) before a change and broadcasts the difference after it, scoped to each session, the way `runtime/arrangement.rs` does for layout.
- Use it everywhere viewing can change: attach and detach (`runtime/attach.rs`), closing (`runtime/close.rs`), `pane.move` (`runtime/moving.rs`), a program's own exit (`apply_event_locked` in `runtime/events.rs`) and `disconnect_client` (`runtime/lifecycle.rs`), where `stopped_viewing` goes out before `disconnected`.
- In `crates/app`, the new variants join the matches in `window.rs` and `caption.rs` and do nothing.
- The app attaches a new tab's panes before it detaches the old, so a tab change sends nothing. Closing every pane a client views sends `stopped_viewing` and then `started_viewing`, which R14 allows. Re-attaching a single ended pane detaches first and would send the same pair: test it and say what it does.

## Done when

- Attach, detach, a second pane, closing, `pane.move`, a program's exit and a disconnect each send the right event or none (`crates/server/tests/events.rs`).
- A tab change within one session sends neither event.
- On disconnect, `client.stopped_viewing` arrives before `client.disconnected`.
- The events reach the watches of that session and no watch of only another session.
- Re-attaching a single ended pane is covered by a test.
- `just check` passes.
