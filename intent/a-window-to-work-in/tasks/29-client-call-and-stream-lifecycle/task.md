---
kind: task
step: 9
delivers: []
size: 5
---
# Task: The client gains a general call, and a stream it can open and close at run time

Cut from a pre-check (2026-12-22) that read task 11 and the code on `main`, including
`origin/task/a-window-to-work-in/05-pane-focus-fill`, before any of task 11 was built - its own
findings are not repeated here, only what follows from them.

## What to build

Before writing any code, check this task's own text against `main` as it stands, and report any
prescription the code has made wrong, or any proof that cannot fail, rather than building around
it.

Plan step 9. Groundwork for the task after this one (within-tab reconciliation) and the task
after that (following the session's own current tab): the live window cannot make a call and
get its own reply back, except for `pane.page` (`crates/app/src/client.rs`: `Writer::page` →
`WriterCommand::Page` → the writer's own encoding `Connection::call`, its request id recorded in
`PendingPages`; the reader's own `drain` matches a reply's id against it and emits
`ClientEvent::Page`). Reconciliation needs `tab.show`, `session.show`, `pane.attach` and
`pane.detach` too - not three more hand-copied paths, one general one. `pane.page` may stay on
its own path or move onto the general one - the builder's own call, stated plainly with the risk
either way; do not move it unless every one of its own existing tests passes unedited.

Two different needs, not one mechanism:

- **A named call with no stream consequence** (`tab.show`, `session.show`, and whatever a later
  task needs): `Writer` gains a way to send any described method's own call with its own params,
  through the same validated `connection.call(method, params)` every call here already uses. The
  reply reaches the window as one new `ClientEvent` carrying the id and the raw `Response` -
  decoded into whatever type the caller expects, by the caller itself, which also keeps its own
  map from the id it was handed back to what it asked for (the same shape `PendingPages` already
  is, generalised).

- **A stream opened or closed at run time** (`pane.attach`, `pane.detach`): stays its own path,
  for one reason the path above cannot give. The reader has to register a newly attached pane's
  stream *synchronously*, inside the same `drain` call that decodes the matching `pane.attach`
  reply - never by a round trip out to the window and back, since a frame for that stream can
  already be queued immediately behind the reply, in the very same `read()`. `startup.rs`'s own
  order (`attach_over`: decode the reply, *then* `connection.open_stream`) is exactly this, done
  once already on a single thread; this task gives the reader thread the same two-step,
  reactively, for a pane attached after start-up. `pane.detach`'s own reply is the mirror: once
  it confirms success, the reader closes its own side of the stream, the same way it already
  does reactively for a natural `Ended` (TASK-1.129) - decision-2's addendum's own rule, "nothing
  written to a stream before it is open or after it is closed," applies to both directions.

  **The writer's own half of "nothing written... after it is closed" starts earlier than the
  reader's.** The reader waits for the detach's own reply before closing its side, because an
  update already in flight when the request was sent is still legitimate and must still decode.
  The *writer* cannot wait that long: between the window asking for a detach and that reply
  arriving, the server has already forgotten the stream (its own half of ending the attachment,
  not deferred to the reply) - a key, a resize or a declared size the window queues for it in
  that gap would reach the server for a stream it no longer knows, which is this same hazard from
  the server's own side, not only the client's. So the window stops writing to a stream the
  moment it *asks* for the detach, not once the reply confirms it - the same way it already stops,
  today, the moment a pane's own `Ended` arrives. This is `Writer::disarm` (TASK-1.129), already
  built: every later command named with a disarmed stream is discarded before a frame is built
  for it, with no error. This task's own addition is calling it at detach's own request time, not
  only reactively on `Ended` - the writer's own `open_streams` deregistration (the actual
  bookkeeping update) can still follow the ordinary round trip described below; `disarm`'s own
  discard is what closes the gap before that round trip ever completes.

  The *writer's* own connection needs its `open_streams` kept in step too (for attaching, not
  detaching - `disarm` already covers detaching, above): nothing sends input to a newly attached
  pane the window does not yet know about, and the window only learns of one from the very event
  this task adds - so the writer's own registration, for an attach, can follow an ordinary round
  trip (a new, small command telling it to add one stream id), sent once the window has already
  acted on the reader's own event, never raced by it.

Named here, not decided here: whether `Client` gains a second small channel into the reader
thread for this (mirroring `Writer`'s own command channel), or the reader drives its own
registration entirely from what it already decodes with no new channel at all. Either way,
`Client`'s own public surface (`start`/`stop`/`is_stopped` today) necessarily grows.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A window-less test proves a named call sent through the new general path reaches the server
  with its own method and params, and its reply reaches the window as the new `ClientEvent`,
  carrying the id the call was sent with.
- A window-less test proves a `pane.attach` made after start-up (not only at construction) opens
  its own stream on both the reader's and the writer's connection, matched by the exact shape
  `a-window-to-work-in` task 26's own review already asked for at start-up: a frame for that
  stream decodes as `Incoming::StreamControl`, never `Incoming::UnknownStream`. Negative control:
  a stream never attached this way still decodes as `UnknownStream`.
- A window-less test proves a `pane.detach` made after start-up closes its own stream on both
  connections once its reply confirms, and that nothing is sent to it afterwards.
- A window-less test proves the earlier half of that: a detach is requested, and then input and
  a declared size for that same stream are queued before the detach's own reply ever arrives -
  neither reaches the wire. Negative control: disarm only once the detach's own reply confirms
  (instead of at the request), and confirm this test now fails, with the queued input or the
  declared size reaching the wire ahead of the confirmation.
- If `pane.page` is moved onto the general path, its own existing tests pass unedited; if it
  stays on its own path, the pull request says so and why.
- `just test` passes (it selects the affected crates itself; this change must select
  `steg-app`), posted on the pull request.
