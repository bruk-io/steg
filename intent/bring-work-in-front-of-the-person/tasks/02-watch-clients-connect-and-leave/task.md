---
kind: task
step: 2
delivers: [R13, R14]
size: 3
---
# Task: event watch shows clients connecting and leaving

## What to build

Step 2 of `intent/bring-work-in-front-of-the-person/plan.md`, first of two pieces: R13, the connect and leave events. The viewing events (R14) are task `03-watch-clients-view-sessions`; this task's `delivers` is the whole step's.

- `crates/sdk/src/tree_event.rs` and `crates/sdk/src/description/methods/event.rs` gain `client.connected` and `client.disconnected`, each with `client` and `kind`. Raise the event count in `description/methods/tests.rs` by two (17 to 19 as of the plan), and add them to the table test in `tree_event.rs`.
- `crates/server/src/runtime/lifecycle.rs` sends them with `broadcast_to_every_subscriber` (`runtime/events.rs`), inside the lock that makes the change. Every way a connection ends already passes through `Runtime::disconnect_client`. They reach every watch, whatever session it watches, unless its `--for` excludes them.
- In `crates/app`, the new variants join the exhaustive matches in `window.rs` (`note_rerun`, and `qualifies_for_reconciliation` as `false`) and `caption.rs`, and do nothing.
- Each `steg` command is a client, so every watch now receives two more events per command. Tests that read events in a fixed order, or assert that nothing arrives, must skip them: `crates/server/tests/events.rs`, `crates/server/tests/runtime.rs`, `crates/steg/tests/cli_send_and_watch.rs`. A watch that falls 256 frames behind is disconnected and now gets there sooner.

To try: `steg event watch --all`, then open and close the app.

## Done when

- A watch of one session hears a client connect and leave, both by a clean close and by a dropped socket (`crates/server/tests/events.rs`).
- A watch with `--for pane.bell` does not receive either event.
- Each event carries the client's identifier and kind.
- Existing tests are changed only to skip the new events, not to assert less about other events.
- `just check` passes.
