---
kind: task
step: 1
delivers: [R12]
size: 3
---
# Task: client list says when each client was last active

## What to build

Step 1 of `intent/bring-work-in-front-of-the-person/plan.md`; R12 of its spec. Needs nothing first.

- `crates/kernel/src/client.rs`: `Client` gains `last_active: Option<Duration>`, the time since the Unix epoch.
- `crates/kernel/src/tree.rs`: add `Tree::note_active(client, at)`, which keeps the later of the two times. The kernel reads no clock. The activity tick that decides which client's size is in force does not change.
- In the server, one helper reads the wall clock and calls `note_active`. Call it at four places: when a client connects (`Runtime::connect_client` in `crates/server/src/runtime/lifecycle.rs`, under the same lock); when input arrives on an attachment (`Runtime::send_input` in `runtime/input.rs`); when `declare_size` or `declare_pane_size` succeeds (`runtime/input.rs`); and after a successful `pane.send`, in `crates/server/src/connection.rs`, where the client is known. Keep it one function: later intents use it.
- `crates/server/src/dispatch/client.rs` and `dispatch/outcome.rs` write it as `YYYY-MM-DDTHH:MM:SSZ`. No crate the server may use formats dates (`boundaries.toml`), so write the civil-from-days conversion by hand in `dispatch/client.rs`.
- Update the doc comments that say the field is always empty.

To try: `steg client list` with the app open.

## Done when

- `client list` and `client show` give a time as `YYYY-MM-DDTHH:MM:SSZ` in UTC, never empty for a connected client (`crates/server/tests/dispatch/client.rs`).
- Kernel tests show `note_active` keeps the later time.
- Server tests show the time is set on connect and moves on input, on a declared size and on `pane.send`.
- The date conversion is tested on a leap day and a year end.
- Which client's size is in force is unchanged.
- `just check` passes.
