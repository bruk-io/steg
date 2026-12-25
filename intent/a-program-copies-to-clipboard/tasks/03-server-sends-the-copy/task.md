---
kind: task
step: 2
delivers: [R3, R4, R8, R10, R11]
depends: [01-kernel-keeps-the-copy, 02-guards-for-a-waiting-copy]
size: 5
---
# Task: The server sends a copy to the clients viewing the session

## What to build

This is the rest of step 2 of `intent/a-program-copies-to-clipboard/plan.md`; the design is in "The sdk" and "The server" of its `spec.md`. It builds on `take_copy` (task 01) and on `try_emit_event` and `Outbound::set_copy` (task 02). It is a 5 because it crosses the sdk, the pane worker and the event thread, and adds the first event that only some subscribers are sent. The event, its sender and its routing are not split further, because none of them can be proved without the others. This work starts once the current conformance fixes are merged.

**The sdk.** `pane.copied`, with `pane` and `text`, joins the description (`crates/sdk/src/description/methods/event.rs`) and `TreeEvent` (`crates/sdk/src/tree_event.rs`, as `PaneCopied`), with the lists of events tested in both (`description/methods/tests.rs` and the table test in `tree_event.rs`). Its summary says that only a client viewing the pane's session is sent it. The protocol version does not change. No method asks for the text or sends a clipboard to the server. In the app, the matches in `crates/app/src/window.rs` (`note_rerun` and the one that decides whether to follow a tab) and in `crates/app/src/caption.rs` gain the variant and do nothing with it.

**The pane's worker** (`crates/server/src/pane.rs`). After `terminal.write` in the `PaneCommand::PtyBytes` arm, `take_copy` goes into a slot the worker shares with the event thread, one for each pane, and a `PaneEvent::Copied` carrying the pane and the slot is sent only when the slot was empty. A program that copies without stopping so puts at most one event, and one text, for each pane on the unbounded channel. The slot's `Debug` prints no text, and two are equal when they are the same slot, which keeps `PaneEvent`'s derives.

**Who is sent it** (`crates/server/src/runtime/events.rs`). `apply_event_locked` empties the slot and calls one new function, `send_copy`. A client is sent the copy when `Tree::clients_viewing` for the pane's session names it and its subscriber's filter matches. It encodes once with `try_emit_event`, hands the frame to `Outbound::set_copy`, and drops the text otherwise. `send_copy` is the only place that decides who receives a copy; later intents change it. Remove the dead-code allowance task 02 left. Do not log the event: `TreeEvent` derives `Debug`.

While the app switches sessions it views both for a moment, so a copy from either can arrive then. That is expected.

**Tests.** Unit tests in `runtime/events.rs`: a viewer, a subscriber that views nothing, one viewing another session, a filtered one; and that the slot's `Debug` contains no text. Socket tests in a new `crates/server/tests/program_copy.rs`, where the test program waits for a line of input before it copies, so that the client is attached first:

- a copy from a pane that is not current, and from a pane in another tab, reaches a client viewing the session; one from another session does not;
- a copy made with no client attached reaches no client that attaches afterwards;
- 1 MiB of control characters arrives byte for byte; an event too large for a frame is not sent, the server keeps running and the client stays connected;
- a program copies thousands of times while the client does not read, then the client is still connected, the last copy it receives is the last made, and input typed into the pane is echoed;
- a client reads all through such a flood, types while it runs, and receives the echo within a bound;
- a client with `event.watch` and nothing attached is sent no `pane.copied`.

## Done when

- A client viewing the session and subscribed is sent `pane.copied` with the exact text, from any pane of that session, current tab or not.
- A client that views nothing or another session, one whose filter excludes it, and one attaching after the copy are sent nothing.
- 1 MiB of control characters arrives byte for byte, and an event too large for a frame changes nothing: the server runs on and the client stays connected.
- Under a flood of copies, read or unread, the client stays connected, gets the last copy made, and still receives the echo of typed input.
- `send_copy` is the only place that chooses who receives a copy, and the text is in no log, reply or error message; the `Debug` of the slot contains none of it.
- The diff adds no method and no field that carries a clipboard to the server, and the protocol version is unchanged.
- `just check` passes.
