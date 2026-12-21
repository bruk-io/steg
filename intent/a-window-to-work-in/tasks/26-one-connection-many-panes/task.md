---
kind: task
step: 3
delivers: []
depends: [25-end-every-attached-pane]
size: 8
---
# Task: One connection, shared safely among several panes' own clients and writers

Task 01 merged as pull request 193; the function is `crate::layout::pane_rectangles`. Task 02
merged as pull request 206. Task 25 merged as pull request 212.

Cut by the orchestrator, standing in for the owner (an architecture decision, 2026-12-21), from
task 03's own review: task 03 was started and its builder correctly stopped before writing any
code, on a contradiction between that task's own text and the code. Verified directly, before any
of this is built:

- `client.rs`'s `drain` (`:459-541`) decodes `Incoming::StreamControl { stream, payload }` and
  discards `stream` the moment the payload is decoded - `ClientEvent::Update`/`Ended` (`:25-54`)
  carry no stream id at all. With more than one pane's stream open on the one connection, nothing
  says which pane an event is for.
- Task 03's own amendment ("Added 2026-12-21") claimed `ClientEvent` needs no pane id, since "each
  pane already has its own channel" - this assumes one `Client` per pane. Checked directly:
  `Client::start` (`:85-97`) takes one `UnixStream` and spawns one thread that blocks on that
  stream's own `read()` in a loop (`read_loop`, `:434-453`); `startup.rs`'s `attach_over`
  (`:233-235`, `:325-327`) and `window.rs`'s `apply_startup_result` (`:304-310`) both
  `try_clone()` the *one* connected socket, for the shutdown handle and the write handle
  respectively - the window holds one connection per server (decision-5 points 2-3: "a client is
  one connection to one server... a window holds one client for each server it uses"), confirmed
  again by `spec.md`'s own R4 design note: "`Phase::Disconnected`... already covers the one
  connection this window keeps, whether it carries one pane's stream or several." Several
  `Client`s, each started over a `try_clone()` of the same socket, would be several threads each
  independently calling blocking `read()` against clones of the same file descriptor - whichever
  thread's call the kernel's next batch of bytes happens to satisfy gets handed however many
  bytes are currently available, with no regard for where a frame boundary falls, let alone which
  stream it is for. This is not a tuning problem; it corrupts the byte stream itself.
- The sdk needs no app-side fix on the read side: `Connection::open_stream`/`close_stream`
  (`wire/connection.rs:122-128`) and `poll` already tag every demuxed frame with its own `stream`
  field (`Incoming::StreamControl { stream, .. }`/`Data { stream, .. }`), each confirmed one
  stream at a time by that module's own tests (`:638`, `:655`, `:670`) - the gap is only that
  `client.rs`'s `drain` throws the tag away before handing `ClientEvent` to the window.
- On the write side, `Writer::new` (`:202-241`) takes one `stream: u32`, one `tab_target: String`
  and one `pane_target: String`, fixed for the life of the struct, and owns the one encoding
  `Connection` and the one cloned write handle its own thread writes through (`write_loop`,
  `:357-423`). Two findings here, both checked directly against `wire/connection.rs`, not assumed:
  - **Interleaving.** `write_loop`'s own `handle.write_all(&frame)` (`:418`) is the only place
    bytes reach the wire; one thread, one handle, one frame written in full before the next
    command is even looked at - sound, as long as there is only one such thread per connection.
    Several `Writer`s, each with its own cloned write handle, writing concurrently from separate
    threads, could interleave two frames' own bytes the moment either write spans more than one
    `write()` syscall - exactly the condition `client.rs`'s own `PROMPT_RETURN_CALLS` tests
    (`:1037`) already prove is reachable on this platform. A decoder on the other end would see a
    corrupted stream, not two valid frames.
  - **Request ids.** `Connection::next_id` (`wire/connection.rs:89`, initialised to `1` at
    `:100`) is a field of the `Connection` instance itself, not of the socket or the method -
    `call` (`:247-263`, the id minted at `:257-258`, *after* `validate(&self.description,
    &request)?` at `:256`) and `call_unvalidated` (`:292-301`, the same shape at `:297-298`) each
    read and increment it in place, with no coordination across instances. Several `Writer`s, each
    owning its own encoding `Connection`, would each start minting ids from `1` independently - a
    `pane.page` request from one pane's writer and one from another's can genuinely carry the same
    id. `client.rs`'s own `PendingPages` (`:56-69`) is a `HashSet<u64>` today, checked only by
    membership (`drain`'s `Incoming::Reply` arm, `:499-525`) - it cannot already tell two colliding
    ids apart, because nothing before this task ever had two id-minting `Connection`s on one socket
    to collide in the first place.
  - A third thing checked, not named in the review that prompted this task: `Incoming::Reply`
    carries no `stream` field at all, only the id its own request minted - a `pane.page` reply is a
    control-stream frame, not a stream-tagged one. Adding `stream` to `ClientEvent::Update`/`Ended`
    (the read-side fix, below) is therefore not enough on its own to let `ClientEvent::Page` say
    which pane it is for; `PendingPages` has to carry that association itself.

Decided here, built before task 03 (which must not resume until this is `done` - see that task's
own amendment): one connection, one `Client`, one `Writer`, shared by every pane attached through
it - built now, against today's one-pane shape, with no behaviour change, so task 03 has something
safe to attach a second pane to.

## What to build

**Read side: every stream-borne event says which stream it is for.** `ClientEvent` (`:25-54`)
becomes:

```rust
pub enum ClientEvent {
    Update { stream: u32, update: ScreenUpdate },
    Ended { stream: u32, reason: EndReason },
    Page { stream: u32, result: Result<Page, ApiError> },
    Disconnected,
}
```

`stream`, not `steg_sdk::PaneId`: `client.rs` has no reference to `PaneId` today and should gain
none (rust.md: a session id is not a pane id, and the layering that keeps `client.rs` ignorant of
the app's own pane-id type is worth keeping) - `stream` is the sdk's own multiplexing identifier,
already what `Incoming` itself carries. `Disconnected` stays bare: it is the connection going
away, not any one pane's (decision-5 point 6; `spec.md`'s own words, above: "there is no per-pane
notion of 'the server is gone,' only 'the connection is'").

`drain`'s `Incoming::StreamControl` arm (`:466-488`) already has `stream` in scope - it is tagged
onto `ClientEvent::Update`/`Ended` instead of being thrown away. The harder half is
`Incoming::Reply` (`:499-525`): it carries no stream of its own, so `PendingPages` (`:56-69`)
changes from `Arc<Mutex<HashSet<u64>>>` to `Arc<Mutex<HashMap<u64, u32>>>` (request id → the
stream that made the request) - `Writer`'s own `Page` arm (`write_loop`, `:373-406`) already knows
the stream when it inserts, before the frame is written (the existing ordering reasoning in
`PendingPages`'s own doc, `:56-62`, is unaffected, only the value inserted changes). `drain`'s
`Incoming::Reply` arm changes its `pending_pages.lock()....remove(&id)` from a `bool` membership
check to removing and keeping the `u32` it maps to, carrying it onto `ClientEvent::Page { stream,
result }`. The `Page` command's own validation-failure branch (`:393-404` - no id was ever minted,
since `Connection::call`'s own `validate(...)?` runs before `next_id` is touched, confirmed above)
tags its `ClientEvent::Page` from the command's own `stream` field directly, never from
`pending_pages`.

`window.rs` keeps one new map, `streams: HashMap<u32, steg_sdk::PaneId>` (see "Ownership," below,
for where it lives), filled once per pane as that pane's own attach reply is read - today, that is
once, inside `apply_startup_result`, entirely before the window's one receive task is ever spawned
(`:358-369`), since `startup.rs`'s whole attach sequence runs to completion, one blocking call at a
time, before handing `Attached` back to the window at all (`startup.rs`'s own module doc, points
1-3). `handle_client_event` (`:414-511`) resolves the pane first, by `event`'s own `stream` against
this map, then reaches that pane's own `AttachedState` by `steg_sdk::PaneId` - never "the one
entry," for `Update`/`Ended`/`Page`.

**An event for a stream with no entry in `streams` - stated, not left to be found by the next
crash.** Two ways this can happen, named and checked, not assumed:

- *Not yet registered.* Cannot happen today or through task 03: every pane this window ever
  attaches to is attached by `startup.rs`'s own blocking sequence, which inserts every `(stream,
  PaneId)` pair into the map before the one receive task is ever started (above) - there is no
  moment the receive task is running against a stream whose entry has not landed yet. This becomes
  a live question only once a reconciliation task (plan step 9, R10; today cut as tasks
  10-event-subscription-decoding and 11-tab-reconciliation-and-focus-belief) can attach a pane
  *after* the window is already running - whoever builds that must insert the new stream's own
  entry into `streams` synchronously, on the window's own single-threaded executor, before
  yielding control back to it, the same ordering guarantee `decision-2`'s own "queue the attach
  result first, register the attachment's queue second" already states for the *server*'s side of
  exactly this problem. Named here for that task, not solved here (see also the dated note added
  to task 11, below).
- *Detached.* No code removes an entry from `streams` before a reconciliation task exists - task
  25's own finding, for the analogous case of the per-pane state map itself, still holds here: "no
  code path removes one entry... today or in any task before task 11." Becomes reachable only once
  one does, for the reason task 25 named: the server and this client do not instantaneously agree
  that a stream is closed, so a frame already in flight for it can still arrive after this side has
  forgotten it.

Both are therefore unreachable with the one pane this task builds against, but the policy is
written now, not left for whoever reaches it first under a deadline: `handle_client_event` reports
the surprise with `eprintln!` (the existing idiom for "unexpected, not fatal" -
`terminal_element.rs:373`) naming the stream and the event kind, and otherwise discards that one
event - never panics (rust.md: no `unwrap` outside tests), never routes it to an arbitrary pane,
and never tears the whole connection down for it (every *other* pane's own state is untouched -
the finding above is that there is no per-pane notion of "the server is gone," and a stray or late
frame for one stream is not that either). A unit test (see "Proof," below) proves this directly.

**Ownership: `Client`/`Writer` move from each pane to the one connection.** `AttachedState`
(`:42-81`) loses `client: Client`, `writer: Writer` and `_receive_task: Task<()>` - none of the
three is a property of one pane once the connection is shared. `Phase::Attached` (`:91-95`) stops
wrapping a bare `HashMap<PaneId, AttachedState>` and wraps a new `Attachment`:

```rust
struct Attachment {
    client: Client,
    writer: Writer,
    _receive_task: Task<()>,
    tab_target: String,
    streams: HashMap<u32, steg_sdk::PaneId>,
    panes: HashMap<steg_sdk::PaneId, AttachedState>,
}
```

`Phase::attached`/`attached_mut` (`:104-117`) change by exactly one hop
(`the_one_entry(&attachment.panes)` in place of `the_one_entry(map)`) - every existing call site
that reaches them and never touches `.writer`/`.client` (the model, the scrollback, the row cache,
the pointer capture outside the force-release check below, `last_applied_seq`, `pixel_for_cell`,
and so on) is unaffected by this task, confirmed by reading each one directly rather than assumed
safe. Two call sites destructure `Phase::Attached` directly, bypassing those two accessors, and
need the same one-hop fix: `teardown` (`:588`, `if let Phase::Attached(map) = &mut self.phase`) and
`Render::render`'s own match (`:1596`, `Phase::Attached(map) => match the_one_entry(map)`) - the
second of these was not named by anything before this task; found by grepping `Phase::Attached(`
directly rather than trusting the accessor list to be exhaustive. `AttachedState` gains two fields
the per-pane write calls below need: `stream: u32` (that pane's own, from `attached.stream_id`) and
`pane_target: String` (from `attached.pane_target`, no longer consumed once into `Writer::new` and
dropped).

A new accessor, `Phase::attached_and_writer_mut(&mut self) -> Option<(&mut AttachedState, &mut
Writer)>`, splits `Attachment`'s own `panes` and `writer` fields inside one function body (an
ordinary disjoint-field borrow, not a second notion of "current") for every call site that needs
both at once; `Phase::tab_target(&self) -> Option<&str>` reads `Attachment::tab_target` for
`declare_size`'s own call. Every production call site that read `state.writer` or `state.client`
directly changes to use one of these and pass the pane's own `stream`/`pane_target` into the call -
checked directly against the file as it stands on `origin/main`, not assumed from the task 03
review that first raised this: `handle_client_event`'s `Ended` arm (`disarm`, `:467`), `on_resize`
(`declare_size`, `:629`), `send_bytes` (`:659`), the paste path (`send_pasted_text_for_model`,
`:701`), `on_scroll`'s `Report` arm (`:786`) and its `ArrowKeys` arm via `send_wheel_arrow_keys`
(`:1112`), `on_mouse_down` (`:869`), `on_mouse_up` (`:922`), `on_mouse_move` (`:973`),
`drive_fetch` (`Scrollback::request_page`, `:1014` - gains a `writer: &mut Writer` parameter
alongside its existing `state: &mut AttachedState`, and its three callers - `handle_client_event`'s
`Update` and `Page` arms and `scroll_the_view` - obtain both through `attached_and_writer_mut`
first), and `Render::render`'s own force-release check (`:1577-1582`, `if let Some(state) =
self.phase.attached_mut() && ... { state.writer.send_input(bytes) }`) - found by reading
`Render::render` directly, not named in the brief that cut this task, since it reaches `.writer`
through `attached_mut` rather than through any of the named call sites above.

One more call site this task's own check of `crates/app/src/scrollback.rs` found that neither the
brief nor the original review named: `Scrollback::request_page` (`scrollback.rs:365`) itself
forwards straight into `Writer::page`, so its own signature gains the `stream`/`pane_target`
parameters `Writer::page` now needs, and that file's own `Writer`-touching test section
(`scrollback.rs:888-1136`-ish) is updated the same way `client.rs`'s own test helpers are, below.
`window.rs`'s own test module has one more: `writer_and_server()` (`:1996-2019`, used by the
bracketed-paste wiring test) constructs a `Writer` directly and needs the same signature update.

Task 03's own later amendment ("every call site of 'the one entry'") is about *which pane* several
of these same call sites resolve to - `current_pane`, a hit test, or an all-panes iteration, none
of which exists yet. This task changes none of that: `attached_and_writer_mut` still answers "the
one entry" exactly as `attached_mut` does today, only now paired with the one shared writer instead
of a per-pane one. Task 03 is expected to change what `attached_and_writer_mut` (or whatever it is
renamed to, once it is resolving "which pane" rather than "the one entry") looks the pane up *by*,
not to re-discover that the writer is reached this way at all.

**Teardown.** `end_every_attachment` (`:148-153`) and its own test module
(`end_every_attachment_tests`, `:2490-2704`) were built, by task 25, to end *every* entry a map of
independent `(Client, Writer)` pairs might hold - a correct generalisation under the belief, stated
in task 03's own text at the time, that each pane would get its own connection. This task's own
finding is that belief was never going to hold: every pane of one tab shares the one connection
decision-5 already describes, so there is never more than one `(Client, Writer)` pair to end,
regardless of how many panes are attached. `end_every_attachment` is simplified to take the one
pair directly - `fn end_attachment(client: &mut Client, writer: &mut Writer)` - and `teardown`
(`:585-594`) calls it once, against `attachment.client`/`attachment.writer`, not iterated over a
map. `end_every_attachment_tests`' own three-independent-pairs scenario (`start_pair` opening a
fresh `UnixStream::pair()` per pair, `:2520-2552`) modelled "several independent connections,"
which this app will never have - its two tests (`ends_every_pair_handed_in_not_only_the_first`,
`calling_it_against_only_one_pair_leaves_the_others_running`) are replaced by one test for the
one-pair shape, proving `end_attachment` ends that one pair's reader and writer thread and socket.
Task 25's own three findings about every other path that drops attached state (the server going
away, a pane ending, a pane leaving the layout) are unaffected by this and are not re-litigated
here.

**Write side: one writer thread, one write half, one encoding `Connection`, per connection -
commands name their own target.** Decided over the alternative (several `Writer`s, each with its
own encoding `Connection`, sharing one write half behind a lock held for the whole frame): that
alternative does not merely risk interleaving under contention, it is unsound outright, by the
request-id finding above - two independent `Connection`s each minting ids from `1` can mint the
same id for two different panes' own `pane.page` calls no matter how carefully the one shared write
half is locked, since the lock would protect the *bytes*, not the *id allocator* each `Connection`
owns entirely on its own. One writer thread owning the one encoding `Connection` - what already
exists today, for the one pane - is both sufficient and the only one of the two that keeps ids
unique by construction, the same way they already are unique today with one pane: this task does
not change how ids are minted, only how many panes' commands reach the one thread that mints them.

`WriterCommand` (`:136-150`) gains the per-call target each variant's own command now needs, since
`Writer::new` (`:202-241`) no longer takes a fixed `stream`/`tab_target`/`pane_target` - every
pane's command names its own:

```rust
enum WriterCommand {
    Input { stream: u32, bytes: Vec<u8> },
    DeclareSize { stream: u32, tab_target: String, columns: u16, rows: u16 },
    Page { stream: u32, pane_target: String, first: RowId, max_rows: u16 },
}
```

`write_loop` (`:357-423`) reads `stream`/`tab_target`/`pane_target` off each command instead of its
own now-removed fixed parameters - `connection.send_data(stream, &bytes)`,
`connection.declare_size(Some(&tab_target), columns, rows)` and the `pane.page` params' own
`"target"` entry already take these as values, not as `write_loop`'s own closed-over state, so this
is narrower than it looks: the frame-building code is unchanged, only where each value comes from.
`Writer`'s three public methods gain the matching parameter: `send_input(&mut self, stream: u32,
bytes: Vec<u8>)`, `declare_size(&mut self, stream: u32, tab_target: String, columns: u16, rows:
u16)`, `page(&mut self, stream: u32, pane_target: String, first: RowId, max_rows: u16)`.
`DeclareSize` carries `stream` even though its own wire target is the *tab*'s, not the pane's -
needed as the key for the next finding, not for the RPC call itself.

**`disarm` must become per-stream, or sharing one `Writer` silences every pane the moment any one
of them ends.** Checked directly, not assumed, because the obvious reading - "`disarm` is a
backstop; every real caller already checks `state.ended.is_none()` first, so it is redundant" - is
false for at least one call site: `on_scroll`'s `Decision::Report` and `Decision::ArrowKeys` arms
(`:769-794`, via `wheel_report_bytes`/`send_wheel_arrow_keys`) call `state.writer.send_input(...)`
with **no** `state.ended` check anywhere in either path - `disarm`'s own silent no-op is the *only*
thing stopping a wheel gesture over an ended pane from sending bytes today. `Writer::disarm`
(`:288-290`) today drops `self.commands` entirely, ending every later send for the whole `Writer` -
correct while one `Writer` serves one pane, wrong the moment it serves several: one pane ending
must not silence every other pane's keys, scrolling, mouse reports and pastes.

`disarm` becomes per-stream: `Writer` gains `ended: Arc<Mutex<HashSet<u32>>>` (the same
`Arc<Mutex<_>>` shape `pending_pages`/`reported` already use), `disarm(&mut self, stream: u32)`
inserts into it instead of dropping `commands`, and `write_loop` checks membership once,
immediately before building a frame, for `Input`/`Page` *and* for `DeclareSize` (checked against
its own `stream` field, even though that command's wire target is the tab's - this is the only use
that field has) - matching what `on_resize`'s own existing guard already assumes happens (`:609`,
"`Writer::disarm` already makes the wire call itself a no-op once `ended` is set"). The check lives
in `write_loop` alone, not also in `try_send`: `try_send`'s own job is only "does this reach the
thread," and every command `write_loop` would discard this way was going to be discarded exactly
once either way - checking twice would be a pure optimisation (never enqueue what will be thrown
away), not a correctness requirement, and this task does not add it. `Writer`'s own doc comment on
`disarm` (`:272-287`), which today describes dropping the sender and the writer thread ending on
its own once it does, is rewritten for the new, narrower effect: the thread and the sender are
untouched by `disarm`; `Writer::stop` (teardown's own job, unchanged) is the only thing that ever
ends either.

## No behaviour change with one pane

Every one of the eight scenarios under `crates/app/scenarios/` - `cursor-dissolve.toml`,
`echoed-keys.toml`, `focus-change-dissolve.toml`, `mouse-alt-screen-arrow-keys.toml`,
`mouse-alt-screen-arrow-keys-decckm.toml`, `mouse-release-outside-grid.toml`, `mouse-report.toml`,
`scrollback.toml` - is re-captured and compared byte-identical to the same still captured from
`origin/main`, for every file deterministic there (the same proof shape task 02's and task 25's own
reviews already used). No existing test's own assertions change - only call sites and signatures,
never a behaviour a passing test already checks. `just test` passes, selecting at least `steg-app`
and `steg-sdk`.

## Proof

- A window-less test (`client.rs`, the same real-socket-pair construction its own tests already
  use - `UnixStream::pair()`, `Client::start`, `Writer::new`, no double) opens three streams on one
  connection, has a fake server send interleaved frames for all three (an `Update` on stream 7, a
  `pane.page` reply for a request stream 9 made, an `Update` on stream 8, an `Ended` on stream 7,
  in that order), and asserts each `ClientEvent` carries the stream the real frame or reply was
  actually for. Negative control: a variant of the same test that routes by arrival order instead
  of by the event's own `stream` field, shown to assign the wrong stream to the wrong slot for this
  deliberately out-of-order sequence - deterministic, since it is about which field decided the
  routing, not timing.
- A unit test proves the "no entry" policy directly: an event for a registered stream and one for
  an unregistered stream are both handed to `handle_client_event`; the registered one's pane state
  changes, the unregistered one changes nothing and does not panic, and every other registered
  pane's own state is untouched by it.
- A window-less test opens three streams on one `Writer`, sends input on all three concurrently
  (from several threads, so the test cannot pass merely because `send_input` happens to be called
  in a safe order) including one frame large enough to force more than one `write()` syscall (the
  same sizing technique `client.rs`'s own `PROMPT_RETURN_CALLS` already uses, scaled to this test's
  own fake server's read buffer), and asserts the fake server decodes three whole, well-formed
  frames, each matching one sender's own bytes exactly, with no interleaving. Negative control:
  three independent encoding `Connection`s, each with its own cloned write handle and no shared
  thread or lock, each asked to write the same oversized frame concurrently from its own thread -
  shown to either mint colliding request ids for two of the three (`pane.page`) or produce a frame
  the fake server cannot decode cleanly (`Input`), proving the control is a real failure mode this
  mechanism's own test would catch, not a strawman.
- A test proves `disarm(stream)` silences only that stream: with commands queued for three panes,
  `disarm` one of the three, then send input on all three - the fake server sees frames for the two
  that were not disarmed and nothing for the one that was.
- `end_attachment`'s own rewritten test proves `teardown` ends the one connection's reader thread,
  writer thread and socket - the single-pair successor to task 25's own `end_every_attachment_tests`.
- All of the above over real sockets and real threads, never a mock (testing-rust.md).

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `ClientEvent::Update`/`Ended`/`Page` each carry the `stream` the server's own frame or reply was
  for; `Disconnected` stays bare.
- `PendingPages` maps a `pane.page` request's own id to the stream that made it, and
  `ClientEvent::Page` is tagged from that map, not merely matched by id.
- `window.rs` keeps a `streams: HashMap<u32, steg_sdk::PaneId>` on the one shared `Attachment`,
  filled as each pane's own attach reply arrives, and `handle_client_event` resolves every
  stream-borne event through it before reaching that pane's own state.
- An event for a stream `streams` has no entry for is reported (`eprintln!`, naming the stream and
  the event kind) and otherwise discarded - never routed to another pane's state, never a panic,
  never ending the connection for every other pane too; proven by the unit test above.
- `AttachedState` no longer owns a `Client`, a `Writer` or a `_receive_task`; exactly one of each
  exists per connection, on the new `Attachment` `Phase::Attached` wraps, regardless of how many
  panes it holds.
- `end_every_attachment`'s single-pair successor ends the one connection's client and writer;
  `teardown` calls it once, not iterated over a map; the rewritten test module proves it.
- `Writer::send_input`/`declare_size`/`page` each take the stream (and, for `declare_size`/`page`,
  the tab or pane target string) they are for, per call - `Writer::new` takes none of the three
  fixed; one writer thread, one write half and one encoding `Connection` serve every pane sharing
  the connection.
- `Writer::disarm` silences only the one stream named, not every pane sharing the connection; every
  call site named above - including `Render::render`'s own force-release check and the two places
  that destructure `Phase::Attached` directly - is updated to reach the shared writer with its own
  pane's `stream`/`pane_target`, confirmed by reading the diff, not assumed.
- `Scrollback::request_page` (`scrollback.rs`) is updated for the same per-call target, and its own
  test module's `Writer`-touching section, and `window.rs`'s own `writer_and_server()` test helper,
  are updated to match.
- The interleaving and request-id proofs above (window-less, real sockets, both positive and
  negative) are posted on the pull request.
- No existing test's own assertions change; all eight scenarios listed above are re-captured and
  shown byte-identical to the same capture from `origin/main`.
- `just test` passes (it selects the affected crates itself; this change must select at least
  `steg-app` and `steg-sdk`), posted on the pull request.

## Why this is not split further

Read and write cannot be reviewed as two separate changes without leaving `client.rs` in a state
that does not compile, let alone one anyone could review meaningfully: `PendingPages`'s own value
type is written by the writer thread's own `Page` insert (`write_loop`, before the frame is sent)
and read by the reader thread's own `drain` (after a reply arrives) - the same change has to move
both sides of that one shared type together. `apply_startup_result` constructs the one `Client` and
the one `Writer` from the same `Attached` value in the same few lines, and `AttachedState` losing
`client`/`writer` is not separable from `Attachment` gaining them - there is no intermediate commit
where one is true and not the other that leaves `window.rs` compiling. The size is accepted as 8,
the top of the scale, for exactly this reason: not because any one piece - the `ClientEvent` shape,
the id-collision finding, the per-stream `disarm` fix, the ownership move, the teardown
simplification - is itself large, but because all of them have to land, and be provable, in the one
change that makes them consistent with each other.
