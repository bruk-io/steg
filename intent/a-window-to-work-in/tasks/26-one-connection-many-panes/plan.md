---
kind: plan
---
# Plan: One connection, shared safely among several panes' own clients and writers

This task's own `task.md` already settles the shapes (`ClientEvent`, `PendingPages`,
`WriterCommand`, `Attachment`) and names every call site; this plan is the order those
shapes are actually built and tested in, within this one task, and the evidence each step
adds. `delivers: []` in this task's frontmatter - it delivers no spec requirement of its
own - so no step below carries a `- delivers:` line; each is groundwork for this task's own
"Done when" list, cited by name where it applies.

**Confirmed, not assumed: no clean cut into two tasks exists.** Checked directly against the
code, the same question task.md's own "Why this is not split further" answers and this plan
re-verifies rather than takes on faith:

- `client.rs`'s `PendingPages` (`:63`, today `Arc<Mutex<HashSet<u64>>>`) has exactly two call
  sites: `write_loop`'s `Page` arm inserts into it (`:386-390`, before the frame is written)
  and `drain`'s `Incoming::Reply` arm removes from it (`:499-503`). Changing its value type to
  `HashMap<u64, u32>` (the read side's own need: `ClientEvent::Page` must carry a `stream`)
  only compiles once both call sites agree on the new value - one is in the write half, the
  other in the read half, of the same file. There is no commit where one changes and not the
  other that leaves `client.rs` itself compiling.
- `window.rs`'s `apply_startup_result` constructs the one `Client` (`:304-310`) and the one
  `Writer` (`:320-331`) from the same `Attached` value, in the same function, a few lines
  apart. `AttachedState` losing `client`/`writer`/`_receive_task` (read side of this task's
  own ownership move) is the same edit as `Attachment` gaining them (write side) - one
  struct's fields move to another in one change, not two.
- Every call site `task.md` lists (`on_resize`, `send_bytes`, the paste path, both `on_scroll`
  arms, all three mouse handlers, `drive_fetch`/`Scrollback::request_page`, `Render::render`'s
  force-release check) calls `state.writer.*` today; each one changes to call
  `Phase::attached_and_writer_mut` instead, at the same moment `Writer`'s own methods gain
  their per-call `stream` parameter (Step 2, below) - a caller cannot compile against both the
  old, fixed-parameter `Writer` and the new, per-call one at once, so every call site this task
  names moves together with `Writer`'s own signature change.

This confirms task.md's own finding: the work below is one task, ordered into build steps for
a single builder to follow in sequence, not a set of independently landable or independently
reviewable pieces. **No step before the last leaves `crates/app` compiling as a whole, and
this is said once, here, rather than claimed falsely at every step below that `just test`
passes.** `client.rs` alone compiles and its own tests run from Step 2 onward (nothing in it
depends on `window.rs` or `scrollback.rs`); `window.rs` and `scrollback.rs` do not compile
again until every step through Step 7 has landed, because both call into `client.rs`'s new,
incompatible shapes from Step 1 onward. The pull request's own description says this plainly
too, so a reviewer reading the commits in order is not left guessing why an intermediate one
does not build.

**Updated 2026-12-21, after pull request 224 merged task.md's own amendment: Step 5 is no
longer blocked, and now covers more than this plan's first draft knew to ask for.** The
amendment (task.md's own "Amended 2026-12-21" section) found, while drafting pull request
222, that stopping the one shared receive task is not the only single-pane assumption left
in `handle_client_event`: removing that stop uncovers a second one - a later, genuine
`Disconnected` would overwrite a single pane's own "ended" banner with "disconnected,"
which today's unconditional stop accidentally prevents - and states precisely what a late
frame for an already-ended stream actually hits (`client.rs`'s own `Connection::
close_stream`/`Incoming::UnknownStream`, a layer below this task's own files, confirmed
unreachable today by the server's own ordering guarantee, and not fixed here). Step 5,
below, is rewritten to the amended design in full, including the `Disconnected` guard and
the plain-function split the amendment requires (`crates/app/CLAUDE.md`: no window in a test
run). Steps 1-4, 6 and 7 are unaffected by the amendment and are built in parallel with
reading it.

## Files that change

- crates/app/src/client.rs
- crates/app/src/window.rs
- crates/app/src/scrollback.rs

Read, not changed:
- crates/sdk/src/wire/connection.rs (`Connection::open_stream`/`close_stream`/`call`/
  `call_unvalidated`/`attach`, `Role`, `Incoming` - confirms `next_id` is a field of one
  `Connection`, minted after `validate(...)?` runs, never coordinated across instances; confirms
  `Incoming::Reply` carries an id but no `stream`)
- intent/a-window-to-work-in/spec.md (R4; the "Per-pane state already structured to
  generalise" section; the Files section's note on `Writer` being "parameterised per call")
- intent/a-window-to-work-in/plan.md (Step 2's and Step 9's own account of `Writer`'s fixed
  targets, read for continuity, not altered)
- docs/decisions/decision-5 (point 2: a client is one connection to one server)

## Order of work

### Step 1: `client.rs` - the read side and the write side change together
- no delivers (groundwork)

One edit, for the reason given above (`PendingPages`'s value is written by the write half and
read by the read half of this same change):

- `ClientEvent` (`:25-54`) becomes:
  ```rust
  pub enum ClientEvent {
      Update { stream: u32, update: ScreenUpdate },
      Ended { stream: u32, reason: EndReason },
      Page { stream: u32, result: Result<Page, ApiError> },
      Disconnected,
  }
  ```
  `drain`'s `Incoming::StreamControl` arm (`:466-488`) already has `stream` in scope for both
  the `Ok(ScreenUpdate::Ended { reason })` branch and the ordinary `Ok(update)` branch - each
  now tags it onto `ClientEvent::Ended`/`Update` instead of discarding it. `Disconnected` is
  unchanged (bare).
- `PendingPages` (`:63`) becomes `Arc<Mutex<HashMap<u64, u32>>>` (request id -> the stream
  that made the request); `pending_pages()` (`:67-69`) becomes
  `Arc::new(Mutex::new(HashMap::new()))`. `write_loop`'s `Page` arm (`:373-406`) inserts
  `(id, stream)` instead of `id` alone, before the frame is written (unchanged ordering,
  `:386-390`'s own comment still applies, only the value changes) - the command's own
  `stream` field (added below) is what is inserted; its own validation-failure branch
  (`:393-404`) tags `ClientEvent::Page` straight from that same `stream`, never from
  `pending_pages` (no id was ever minted there, confirmed: `Connection::call`'s
  `validate(...)?` at `wire/connection.rs:256` runs before `next_id` is touched at `:257-258`).
  `drain`'s `Incoming::Reply` arm (`:499-525`) changes `.remove(&id)` from a `bool` membership
  check to `Option<u32>`, tagging `ClientEvent::Page { stream, result }` from the stream it
  returns; the `is_page_reply` local becomes `let Some(stream) = pending_pages.lock()...
  .remove(&id) else { continue };`, so a `tab.declare-size` reply (never inserted) is still
  silently ignored exactly as today.
- `WriterCommand` (`:136-150`) gains the per-call target each variant now needs, since
  `Writer::new` stops taking one fixed `stream`/`tab_target`/`pane_target`:
  ```rust
  enum WriterCommand {
      Input { stream: u32, bytes: Vec<u8> },
      DeclareSize { stream: u32, tab_target: String, columns: u16, rows: u16 },
      Page { stream: u32, pane_target: String, first: RowId, max_rows: u16 },
  }
  ```
- `Writer`'s three public methods (`:249-269`) gain the matching parameters:
  `send_input(&mut self, stream: u32, bytes: Vec<u8>)`,
  `declare_size(&mut self, stream: u32, tab_target: String, columns: u16, rows: u16)`,
  `page(&mut self, stream: u32, pane_target: String, first: RowId, max_rows: u16)` - each
  builds the matching `WriterCommand` and calls `try_send`, unchanged otherwise.
  `Writer::new` (`:202-241`) drops its `stream`/`tab_target`/`pane_target` parameters (keeps
  `handle`, `connection`, `events`, `pending_pages`) and gains `ended: Arc<Mutex<HashSet<u32>>>`
  (new field on `Writer` itself, `Arc<Mutex<_>>` matching `pending_pages`'s/`reported`'s own
  shape), constructed empty and cloned into the writer thread's closure the same way
  `pending_pages` already is.
- `write_loop` (`:357-423`) drops its own `stream`/`tab_target`/`pane_target` parameters and
  reads them off each command instead: `connection.send_data(stream, &bytes)`,
  `connection.declare_size(Some(&tab_target), columns, rows)`, and the `pane.page` params'
  `"target"` entry built from the command's own `pane_target`. `WriteLoopContext` (`:345-349`)
  gains `ended: &'a Arc<Mutex<HashSet<u32>>>` alongside `events`/`reported`/`pending_pages`.
  Before building a frame for `Input`/`Page`/`DeclareSize`, `write_loop` checks
  `context.ended.lock()....contains(&stream)` (the command's own `stream` field in every case,
  including `DeclareSize`, whose wire target is the tab's - `disarm`'s own doc explains why)
  and, if set, skips the command with no frame built and no error - the same "discard, no
  consequence" shape disarm already has, just checked per stream now.
- `Writer::disarm` (`:288-290`) becomes `disarm(&mut self, stream: u32)`, inserting `stream`
  into `self.ended` instead of dropping `self.commands` - the thread and the sender are no
  longer touched by this call at all; only `Writer::stop` (unchanged, `:312-318`) ever ends
  either. Its doc comment (`:272-287`) is rewritten for this narrower effect, including that a
  disarmed stream's *later* commands are still enqueued and still reach the writer thread -
  they are simply discarded there, per-stream, rather than never sent at all.

This step alone does not make `crates/app` compile (`window.rs`/`scrollback.rs` still call the
old signatures) - expected, per this plan's own opening section.

### Step 2: `client.rs`'s own test module - updated, then extended
- no delivers (groundwork)

Builds on Step 1. First, every existing test's call site that constructs a `Client`/`Writer`
or matches a `ClientEvent` variant (`start_client`, `start_writer`, `start_writer_with_reader_
handle`, `start_writer_and_client`, and every `#[test]` that destructures `ClientEvent::
Update(...)`/`Ended(...)`/`Page(...)`) is updated to the new signatures - no assertion's own
meaning changes, only the shape it is written against (for example
`ClientEvent::Update(ScreenUpdate::Unchanged)` becomes `ClientEvent::Update { stream: 7, update:
ScreenUpdate::Unchanged }`). This is the point `client.rs` itself becomes internally
consistent, though the crate as a whole still does not compile.

Then, the new tests task.md's own "Proof" section asks for, each over a real `UnixStream::
pair()` (testing-rust.md: no mock):

- **Routing by stream, not by arrival order.** Needs a real `Writer` sharing the same
  `PendingPages` as the reader, not only a reader (the `pane.page` reply leg only exists once
  an id is actually inserted, keyed to the stream that minted it) - the harness is `start_
  writer_and_client` (`:1131-1174`), generalised to open streams 7, 8 and 9 on both the reader's
  and the writer's own `Connection` (each via `open_stream`, matching what the fake server's own
  `Connection` opens too), not `start_client`. `writer.page(9, ..., first, max_rows)` makes the
  real request whose id `PendingPages` records against stream 9; the fake server answers it,
  and separately writes raw `Update` frames on streams 7 and 8 and an `Ended` frame on stream 7,
  in one deliberately out-of-order sequence (the page reply before the second `Update`, the
  `Ended` last) - and asserts each received `ClientEvent` carries the `stream` the real frame or
  reply was actually for. **Negative control**, in the same test file: a variant that assigns
  the four events to slots by the order they arrived instead of reading `event`'s own `stream`
  field (or the map value `PendingPages` returns), shown to put the wrong event in the wrong
  slot for this sequence - deterministic (about which field decided the routing, not timing), so
  no retry or timing tolerance is needed to make it fail reliably.
- **Concurrent writers, one wire, no interleaving, unique ids.** The encoding `Connection`
  `Writer::new` is given must have `open_stream(7)`, `open_stream(8)` and `open_stream(9)`
  called on it first - `connection.send_data`/`.call` refuse (or, for `send_data`, the frame is
  never built at all) an unregistered stream (`wire/connection.rs:685`'s own test), and `write_
  loop`'s `let Some(frame) = frame else { continue };` (`:408-417`) swallows that refusal
  silently - without this, the test fails as "nothing arrived" and is easily misread as proving
  interleaving when it is actually proving nothing. The one `Writer` is shared across three real
  OS threads through `Arc<Mutex<Writer>>` - each thread locks it only for the duration of one
  `send_input`/`page` call (itself a non-blocking `try_send` under the lock, so no thread blocks
  on the socket while holding it) - sending input on all three streams concurrently, one frame
  sized past a single `write()` syscall (the `PROMPT_RETURN_CALLS`-style sizing `client.rs`
  already uses at `:1037`, scaled to this test's own fake server's read buffer). Asserts the
  fake server (a `Connection` with `Role::Server`, reading and polling in a loop) decodes
  exactly three whole, well-formed frames, each matching one sender's own bytes exactly, in some
  order, with no interleaving - the mechanism under test is that one thread (the writer thread
  `Writer::new` already starts) owns the write half and one `Connection` mints every id, which
  serialising the *enqueue* through a mutex does not undermine: the proof is in what reaches the
  wire and what ids get minted, not in how the three threads happen to be scheduled. **Negative
  control**, in the same test file: three independent `Connection`s (`Role::Client`), each with
  its own cloned write handle and no shared thread or lock, each asked to encode and write the
  same oversized frame concurrently from its own thread - shown to either mint colliding
  `pane.page` request ids (two of the three `next_id`s starting from `1` independently) or hand
  the fake server bytes it cannot decode cleanly as three frames (`Input`'s own case) - proving
  the control is a real failure this mechanism's test would actually catch, not a strawman.
- **`disarm(stream)` silences only that stream.** Queues commands for three streams on one
  `Writer`, calls `writer.disarm(8)`, then sends input on all three - asserts the fake server
  sees frames for streams 7 and 9 and nothing for stream 8 within a bound (the same
  `nothing_arrives_within_bound`-style poll `writer_disarm_makes_every_later_send_a_silent_no_
  op_with_no_disconnected_either` already uses), and that no `Disconnected` fires either (a
  disarmed stream is discarded, not a dead connection). That existing test's own assertions
  stay true under Step 1's new mechanism (the sender is no longer dropped; the writer thread
  stays alive and discards per-stream in `write_loop` instead) and are not changed by this
  task, but its doc comment ("the writer thread just quietly has nothing left to do") becomes
  false and is rewritten - named here so a reviewer reads that line as a comment fix, not an
  assertion change.

### Step 3: `window.rs` - the `Attachment` struct and the two accessors it needs
- no delivers (groundwork)

Builds on Step 1 (the new `Writer`/`ClientEvent` shapes this struct's own fields and new
accessors are written against). `Phase::Attached` (`:91-95`) wraps a new struct instead of a
bare map:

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

`AttachedState` (`:42-81`) loses `client`, `_receive_task` and `writer`, and gains
`stream: u32` and `pane_target: String` (both read, from here on, off the pane's own entry
rather than off a struct-level `Writer`). `Phase::attached`/`attached_mut` (`:104-117`) change
by the one hop task.md names: `Self::Attached(attachment) => the_one_entry(&attachment.panes)`
(and the `_mut` twin). Two new methods on `Phase`:

- `attached_and_writer_mut(&mut self) -> Option<(&mut AttachedState, &mut Writer)>` - matches
  `Self::Attached(attachment)`, then returns `Some((the_one_entry_mut(&mut attachment.panes)?,
  &mut attachment.writer))`, an ordinary disjoint-field borrow (`attachment.panes` and
  `attachment.writer` are different fields of the same struct, so borrowing both `&mut` at once
  needs no `RefCell` or unsafe code).
- `tab_target(&self) -> Option<&str>` - `Self::Attached(attachment) =>
  Some(&attachment.tab_target)`, for `declare_size`'s own call (Step 6).

**A borrow-checker consequence of having two accessors, stated here so Step 6 does not
rediscover it while writing `on_resize`:** `attached_and_writer_mut` takes `&mut self.phase`
for as long as its returned `(&mut AttachedState, &mut Writer)` is alive, so a call to `self.
phase.tab_target()` - a second, overlapping borrow of `self.phase` - cannot sit inside that
same scope. Any call site needing both reads `tab_target()` (an immutable borrow, `.to_owned()`d
at once, so it does not outlive the call) *before* calling `attached_and_writer_mut`, never
after or interleaved with it - `on_resize` (Step 6) is the one call site that actually needs
both.

No test of its own beyond `cargo check` succeeding for this struct's shape in isolation -
nothing calls these two new methods, or constructs an `Attachment`, until Steps 4-6.

### Step 4: `window.rs` - construction, stream routing and the "no entry" policy
- no delivers (groundwork)

Builds on Steps 1 and 3.

- `apply_startup_result` (`:261-405`) builds the one `Attachment` instead of a bare
  one-entry map: `streams: HashMap::from([(attached.stream_id, pane_id)])`,
  `panes: HashMap::from([(pane_id, AttachedState { stream: attached.stream_id, pane_target:
  attached.pane_target.clone(), ... })])` (pane_target cloned before `Writer::new` no longer
  consumes it - `Writer::new` itself drops that parameter per Step 1), `tab_target:
  attached.tab_target.clone()`, plus `client`, `writer`, `_receive_task` moved onto `Attachment`
  rather than `AttachedState`.
- `handle_client_event` (`:414-511`) resolves the pane before reaching any per-pane field. A
  new, pure, generic helper - the same technique `the_one_entry<K, V>` (`:127-129`) already
  uses "so this has a test with neither a window nor a real `AttachedState`" (that function's
  own doc) - makes the routing itself window-less and testable with a toy value type:
  ```rust
  fn resolve_stream<'a, V>(
      streams: &HashMap<u32, steg_sdk::PaneId>,
      panes: &'a mut HashMap<steg_sdk::PaneId, V>,
      stream: u32,
  ) -> Option<&'a mut V> {
      panes.get_mut(streams.get(&stream)?)
  }
  ```
  `handle_client_event`'s three stream-borne arms (`Update`, `Ended`, `Page`) each start by
  matching `Phase::Attached(attachment)` and calling `resolve_stream(&attachment.streams, &mut
  attachment.panes, stream)`; on `None`, `eprintln!` names the stream and the event kind (the
  existing idiom at `terminal_element.rs:373`) and the arm returns `false` with no further
  effect - never a panic, never touching another pane's entry, never moving the window out of
  `Phase::Attached`. The `Update` arm's own `drive_fetch(state)` call becomes `drive_fetch(state,
  &mut attachment.writer)` (Step 6 below changes `drive_fetch`'s own signature); the `Page` arm
  resolves the same way.

  **The `Ended` and `Disconnected` arms' own resolved-case behaviour is built in Step 5, not
  here** (task.md's own "Amended 2026-12-21" section, pull request 224, merged): `Ended` never
  itself stops the receive task, and `Disconnected` is guarded so a single already-ended pane's
  own banner is never overwritten. This step touches only the `Update` and `Page` arms' own
  routing through `resolve_stream` - the "no entry" policy's own `eprintln!`-and-discard, for
  both.
- **Proof, window-less:** a unit test beside `the_one_entry_tests` (or its own module)
  constructs two small `HashMap`s - `streams` mapping stream `7` to pane `A` and stream `8` to
  pane `B`, `panes` mapping `A`/`B` to a toy value (a `String`, or a `Cell<u32>`) - and asserts:
  `resolve_stream(&streams, &mut panes, 7)` returns the entry for `A`, mutating it through the
  returned `&mut` changes only `panes[&A]`, never `panes[&B]`; `resolve_stream(&streams, &mut
  panes, 99)` (unregistered) returns `None`, and `panes` is unchanged afterward (both entries
  read back identical to before the call) - proving the three clauses task.md's own policy
  states (resolved correctly, discarded harmlessly, every other pane's state left alone) at
  the level this file already tests routing at, without needing a real `AttachedState` (which,
  unchanged by this task, still cannot be constructed in a test - confirmed: nothing in this
  file ever has).

### Step 5: `window.rs` - `Ended` ends routing for its own stream only; `Disconnected` is guarded
- no delivers (groundwork)

**Rewritten 2026-12-21 to task.md's own "Amended 2026-12-21" section, after pull request 224
merged it - wider than this step's own first draft, which covered only the `Ended`-stops-the-
task half.** Decided by the orchestrator: this belongs to this task, not task 03, since this
task's own purpose is a connection safe to share. Builds on Step 4 (the `streams` map and
`resolve_stream`'s own "no entry" policy).

**Two plain functions, not a `Context<Self>` method - the amendment's own requirement, for the
same reason `end_every_attachment` was one (task 25): `AttachedState` owns a `Task<()>` and a
`Subscription`, neither constructible in a test, so the decision has to be testable on data
alone.**

```rust
/// `Ended`'s own routing: removes `stream`'s entry from `streams` (so every later event for
/// it falls through to the "no entry" policy, Step 4) and resolves the pane it was for - but
/// never says to stop; only `disconnected_outcome` (below) ever does, per the amendment.
fn resolve_ended_stream<'a, V>(
    streams: &mut HashMap<u32, steg_sdk::PaneId>,
    panes: &'a mut HashMap<steg_sdk::PaneId, V>,
    stream: u32,
) -> Option<&'a mut V> {
    let pane_id = streams.remove(&stream)?;
    panes.get_mut(&pane_id)
}

/// `Disconnected`'s own guard: whether the window's own phase should actually be replaced -
/// `false` only once every attached pane already shows its own "ended" state (nothing left
/// to protect, by `is_ended`'s own answer for each), so a single already-ended pane's banner
/// is never overwritten by a later, genuine disconnect. An empty `panes` answers `true`
/// (nothing attached to protect - today's own unconditional-replace behaviour, unaffected).
fn should_replace_phase_on_disconnect<V>(
    panes: &HashMap<steg_sdk::PaneId, V>,
    is_ended: impl Fn(&V) -> bool,
) -> bool {
    panes.is_empty() || !panes.values().all(is_ended)
}
```

`handle_client_event`'s `Ended` arm (`:454-481`) becomes: match `Phase::Attached(attachment)`,
call `resolve_ended_stream(&mut attachment.streams, &mut attachment.panes, stream)`; on `Some
(state)`, `state.ended = Some(reason)`, `state.pointer_capture.clear()`, `attachment.writer.
disarm(stream)` (unchanged lines, now reached through this resolver) - and the arm returns
`false`, not `true`, whether or not the stream resolved. The `Disconnected` arm (`:482-486`)
becomes: `let should_replace = match &self.phase { Phase::Attached(attachment) =>
should_replace_phase_on_disconnect(&attachment.panes, |state| state.ended.is_some()), Phase::
Connecting | Phase::Disconnected(_) => true, };` then `if should_replace { self.phase = Phase::
Disconnected("the server closed the connection".into()); }`, `cx.notify()`, and returns `true`
unconditionally either way - the receive task's only two stop conditions are now this arm and
the window closing (`teardown`), never `Ended` alone, exactly as the amendment states.

**The late-frame finding, read and not acted on - this task's own text says so, this step does
not change it.** Confirmed directly against `client.rs`/`wire/connection.rs`, per the
amendment: a further frame for a stream `drain` already `close_stream`d (on `Ended`, before
`window.rs` ever sees the event) never reaches `handle_client_event`'s "no entry" policy at
all - `Connection::poll` (`wire/connection.rs:168-173`) answers `Incoming::UnknownStream` for
it, which `client.rs`'s own `drain` groups with every frame "this app's own design does not
produce or expect" (`return false`), ending the whole connection via `read_loop`'s own
unconditional `Disconnected`. Unreachable today - the server's own ordering guarantee means
nothing is ever sent on a stream it has already closed its own half of - and not fixed here:
the fix would be in `client.rs`/`wire/connection.rs`'s own per-stream handling, outside this
step's and this task's own file list. This pull request states this plainly, per the
amendment's own "Done when" line, rather than leaving a reviewer to assume the "no entry"
policy above already covers it.

**Proof, window-less, both required by the amendment:**

- **The three-stream routing-continues test.** Drives three streams (7→A, 8→B, 9→C) through a
  sequence matching `handle_client_event`'s own call pattern: an ordinary event on 7 (`resolve_
  stream`, routed to `A`), one on 8 (routed to `B`), `resolve_ended_stream` on 7 (routed to `A`,
  and `streams` now has no entry for 7), then ordinary events on 8 and 9 again (`resolve_
  stream`) - asserting each of the *later* events for `B` and `C` still routes correctly,
  proving the sequence is never cut short by `A`'s own end. **Negative control**, in the same
  test file: a variant that, on `resolve_ended_stream` returning `Some`, stops processing the
  rest of the sequence outright (the old, unconditional-stop shape) - shown to never route the
  later events for `B` and `C` at all, the exact defect this step fixes.
- **The one-pane `Disconnected`-after-`Ended` test.** One pane, `ended` initially `None`:
  `should_replace_phase_on_disconnect` (with `is_ended` reading that field) answers `true` -
  today's ordinary case, a live pane, a disconnect should show "disconnected." Mark that same
  pane `ended = Some(reason)` (what `resolve_ended_stream` already does in production) and call
  it again: answers `false` - the one case this step exists for, a single already-ended pane's
  banner must not be overwritten. Both halves in one test, over the same toy value and its own
  mutable `ended` field, so the only variable between the two assertions is that one change.

Together, these also prove the amendment's own "what a person and a test can observe for one
pane is unchanged" claim: with one pane, `resolve_ended_stream` behaves exactly as `resolve_
stream` would (nothing else is ever routed to it again, since nothing else is attached), and
`should_replace_phase_on_disconnect` answers `false` for it once ended - reproducing today's
"the banner stays forever" outcome by construction, not by coincidence.

### Step 6: `window.rs`/`scrollback.rs` - every other writer-touching call site
- no delivers (groundwork)

Builds on Steps 1, 3 and 4. Every site task.md names, switched from `state.writer.*` to
`Phase::attached_and_writer_mut`/`Phase::tab_target` plus that pane's own `stream`/
`pane_target`:

- `on_resize` (`:601-641`): reads `tab_target` first, per Step 3's own borrow-ordering note -
  `let Some(tab_target) = self.phase.tab_target().map(str::to_owned) else { return; };` - then
  `let Some((state, writer)) = self.phase.attached_and_writer_mut() else { return; };`, so
  `declare_size`'s call becomes `writer.declare_size(state.stream, tab_target, next.columns,
  next.rows)`. The existing early returns (`state.ended.is_some()`) move to read off `state`
  from the second call, unchanged in effect.
- `send_bytes` (`:650-661`): `writer.send_input(state.stream, bytes)`.
- The paste path (`send_pasted_text_for_model`, called from `on_key_down`, `:700-704`): the
  function's own signature (`:1351`-ish) gains a `stream: u32` parameter, threaded from
  `state.stream` at its one call site.
- `on_scroll`'s `Decision::Report` arm (`:786`) and its `Decision::ArrowKeys` arm via `send_
  wheel_arrow_keys` (`:1112`): both functions (`wheel_report_bytes`'s caller and `send_wheel_
  arrow_keys` itself, `:1104-1114`) gain a `stream: u32` parameter from `state.stream`.
- `on_mouse_down` (`:869`), `on_mouse_up` (`:922`), `on_mouse_move` (`:973`): each already has
  `state` in scope via `let Some(state) = self.phase.attached_mut() else { return; };`; that
  line becomes `let Some((state, writer)) = self.phase.attached_and_writer_mut() else {
  return; };`, and each `state.writer.send_input(bytes)` becomes `writer.send_input(state.
  stream, bytes)`.
- `drive_fetch` (`:999-1016`): gains a `writer: &mut Writer` parameter alongside `state: &mut
  AttachedState`; its own `Scrollback::request_page(&mut state.writer, first, max_rows)` call
  becomes `Scrollback::request_page(writer, state.stream, &state.pane_target, first, max_rows)`.
  Its three callers (`handle_client_event`'s `Update` and `Page` arms, Step 4; `scroll_the_
  view`, `:1067-1093`) each obtain `(state, writer)` via `attached_and_writer_mut` first.
- `scrollback.rs`'s `Scrollback::request_page` (`:365-367`) gains the matching parameters:
  `pub(crate) fn request_page(writer: &mut Writer, stream: u32, pane_target: &str, first:
  RowId, max_rows: u16) { writer.page(stream, pane_target.to_owned(), first, max_rows); }`.
  That file's own `start_harness` (`:893-936`) and every test calling `Scrollback::request_
  page` directly (`:1028`, `:1067`, `:1089`) pass a literal stream (`7`, matching the harness's
  own `open_stream(7)`) and `"sess/tab-1/pane-1"` the same way `start_writer`/`writer_and_
  server` already construct `Writer`.
- `Render::render`'s force-release check (`:1577-1582`): `Phase::Attached(map) => ...` at
  `:1596` is already changing in Step 3; this specific `if let Some(state) = self.phase.
  attached_mut() && ... { state.writer.send_input(bytes) }` becomes `if let Some((state,
  writer)) = self.phase.attached_and_writer_mut() && ... { writer.send_input(state.stream,
  bytes) }` - found by reading `Render::render` directly (task.md's own note: not in the
  original call-site list, reached through `attached_mut` rather than any named site).
- `window.rs`'s own `writer_and_server()` test helper (`:1996-2019`) drops its fixed `7`/
  `"sess/tab-1"`/`"sess/tab-1/pane-1"` arguments to `Writer::new` (which no longer takes them)
  and every caller that used to rely on `Writer::new`'s fixed stream now passes it explicitly
  to `send_input`/`declare_size`/`page` at the call site instead - `text_with_crlf_and_bare_
  lf_arrives_normalised_as_one_send` and the other tests in that module call `send_pasted_
  text`/`send_pasted_text_for_model` unchanged (neither touches `Writer` directly), but `send_
  pasted_text_for_model_reads_the_models_own_bracketed_paste` and any other direct `writer.
  send_input(...)` call in that module gains the literal stream `7` its own `writer_and_
  server()` already opens.

No new test here - every one of these is a signature/call-site change with no new behaviour
(task.md's own "No behaviour change with one pane"), proven by Step 8's existing-test and
capture-scenario comparison, not by a new unit test per site.

### Step 7: `window.rs` - teardown's single-pair simplification
- no delivers (groundwork)

Builds on Step 3 (there is now exactly one `(Client, Writer)` pair per `Attachment`, never a
map of them). `end_every_attachment` (`:148-153`) is replaced by:

```rust
fn end_attachment(client: &mut Client, writer: &mut Writer) {
    client.stop();
    writer.stop();
}
```

`teardown` (`:585-594`) changes its `if let Phase::Attached(map) = &mut self.phase { end_every_
attachment(map.values_mut().map(...)) }` to `if let Phase::Attached(attachment) = &mut self.
phase { end_attachment(&mut attachment.client, &mut attachment.writer); }`.

`end_every_attachment_tests` (`:2490-2704`) is replaced by one test module proving the same
guarantee for the one-pair shape: `start_pair` (`:2520-2552`, unchanged - it already builds one
real socket pair with a real `Client`/`Writer`) is reused; a single test,
`ends_the_one_pairs_reader_writer_and_socket`, calls `end_attachment(&mut client, &mut
writer)`, then asserts `client.is_stopped()`, `writer.is_stopped()`, and `peer_sees_shutdown_
within(&mut peer)` - the three-independent-pairs scenario and its own "only one of three
stopped" negative control are dropped, since (task.md's own words) "this app will never have"
more than one pair to end, and a test proving `end_attachment` was called selectively against
one of several pairs would now be proving something about a shape this app cannot produce.

### Step 8: Build, run, and compare
- no delivers (groundwork - this step's own output is this task's evidence)

The first point since Step 1 that `crates/app` compiles as a whole and `just test` can run at
all. In order:

1. `just test` (selects at least `steg-app`/`steg-sdk` per task.md's own "Done when"; `just
   test-all` if selection is in doubt) - every existing test in `client.rs`, `window.rs` and
   `scrollback.rs` passes with its own assertions unchanged (Steps 2's rewritten call sites and
   Step 6's signature-only changes), alongside the new tests Steps 2, 4 and 5 added.
2. Per the amendment's own "Done when" line: confirm, by reading each of the eight scenarios'
   own `program` line directly, that none ends a pane during capture (each `exec`s into a
   reader that outlives the capture - `cat`, `hexdump`, or a `bash`/`perl` loop) - named on the
   pull request so Step 5's two window-less tests, not the scenario re-capture, are read as the
   proof that a single pane's behaviour after its program ends is unchanged.
3. All eight scenarios under `crates/app/scenarios/` (`cursor-dissolve.toml`, `echoed-
   keys.toml`, `focus-change-dissolve.toml`, `mouse-alt-screen-arrow-keys.toml`, `mouse-alt-
   screen-arrow-keys-decckm.toml`, `mouse-release-outside-grid.toml`, `mouse-report.toml`,
   `scrollback.toml`) are captured at this task's own final commit, then compared byte-
   identical, for every deterministic file, against the same eight captured from `origin/main`
   in a second, detached checkout (the same proof shape task 02's and task 25's own reviews
   used) - the detached checkout is removed once the comparison is recorded.
4. `asdlc document check`/`asdlc branch check` (standing brief's own step), then the evidence
   is posted on this task's pull request per `.claude/skills/testing/SKILL.md`.

## Risks

- **The single largest risk is Step 1 itself, by the same reasoning the "no clean cut" section
  above gives: it is one combined edit to `ClientEvent`, `PendingPages`, `WriterCommand`, and
  every `Writer` method, and nothing in `crates/app` compiles again until Step 8.** A mistake
  here (for example, inserting the wrong stream into `PendingPages`, or checking `ended` in
  `try_send` instead of `write_loop` - task.md's own point that checking twice would be a pure
  optimisation, not a correctness requirement, so doing it in the wrong place is a behaviour
  change, not merely a style one) is invisible to the compiler until every later step is also
  done, and visible only in the new tests Step 2 adds or the scenario comparison in Step 8.
- **Step 5 was rewritten after pull request 224 merged task.md's own amendment, widening what
  this step covers (the `Disconnected` guard, the late-frame finding, the plain-function
  split) beyond this plan's first draft.** Named here so a reader of this plan's own history
  (or its earlier, now-superseded draft) is not left thinking the amendment changed only the
  `Ended`-stops-the-task half.
- **The `Disconnected` guard's own edge case - every attached pane already ended, `panes`
  otherwise empty - is not reachable with one pane and is not exercised by any capture
  scenario** (Step 8's own point 2: none of the eight ends a pane during capture at all). Its
  only proof is Step 5's own window-less test; a reviewer relying on the scenario comparison
  alone would not see this path exercised.
- **Pull request 218 (open, in review as of this writing) touches three one-line test fixtures
  in files this task also edits:** `crates/app/src/window.rs:1878` and `:1943` (inside `key_
  bytes_for_model_tests`/`send_pasted_text_tests`, each adding `blink_request: BlinkRequest::
  NoRequest,` to a literal `Cursor`) and `crates/app/src/startup.rs:880` (the same, one line).
  Step 6 edits `send_pasted_text_tests`' own module (the `writer_and_server()` helper and its
  callers); whichever of the two pull requests merges second rebases a trivial, one-line
  conflict in that module, not a design conflict - named here so it is not mistaken for one
  when it appears. The owner's own standing instruction is to take pull request 218 by a plain
  merge of `origin/main` into this branch if it lands first, not by rebasing this branch onto
  it.
- **The concurrent-writers test (Step 2) depends on three streams being opened on the writer's
  own encoding `Connection` before `Writer::new`, or the test fails as "nothing arrived" and
  is easily misread as proving interleaving when it proves nothing** (named explicitly in
  Step 2, after `wire/connection.rs:685`'s own refusal of an unregistered stream was checked
  directly). A reviewer should confirm the built test actually opens all three.
- **The scenario comparison (Step 8) needs a second, detached checkout of `origin/main`,
  removed afterward** - per the standing brief's own rule against leaving extra worktrees or
  branches behind, and against ever running `steg`/launching the app outside `just capture-
  scenario`.

## Proof

Each of task.md's own "Done when" bullets, by the step and test that shows it:

- **`ClientEvent::Update`/`Ended`/`Page` carry `stream`; `Disconnected` stays bare.** Step 1's
  shape change; proven by Step 2's updated existing tests (each now matches the new variant
  shape) and the routing test's own assertions.
- **`PendingPages` maps a request id to its own stream; `ClientEvent::Page` is tagged from
  that map.** Step 1; proven by Step 2's `a_pane_page_replys_ok_value_decodes_into_a_
  successful_page_event`-style tests (updated to assert the tagged stream) and the routing
  test.
- **`streams: HashMap<u32, PaneId>` on `Attachment`, filled as each pane's attach reply
  arrives; `handle_client_event` resolves every stream-borne event through it.** Step 3 (the
  field) and Step 4 (`apply_startup_result`'s one-entry population; `resolve_stream`'s use in
  every stream-borne arm).
- **An event for an unregistered stream is reported and discarded, never routed to another
  pane, never a panic, never ending the connection for every other pane.** Step 4's own
  `resolve_stream` unit test (the generic, window-less proof, mirroring `the_one_entry`'s own
  technique).
- **`ClientEvent::Ended`'s arm removes only its own stream's entry from `streams` and returns
  `false`, not `true`.** Step 5's own `resolve_ended_stream` function and its three-stream
  unit test, with its negative control (the old, unconditional-stop shape, shown to starve
  the other two streams).
- **`ClientEvent::Disconnected`'s arm replaces `self.phase` only when at least one attached
  pane has not yet ended, still returning `true` unconditionally either way.** Step 5's own
  `should_replace_phase_on_disconnect` function and its one-pane `Disconnected`-after-`Ended`
  unit test (both halves: a live pane answers `true`, the same pane once ended answers
  `false`).
- **The `Ended`/`Disconnected` routing and stop decision is a plain function over
  `Attachment`'s own data, not a `Context<Self>` method.** Step 5's own two functions, neither
  taking `self`/`cx`, each tested window-less with a toy value type.
- **The pull request states what a late frame for an already-ended stream actually hits, and
  that it is unreachable today, not fixed by this task.** Step 5's own written paragraph,
  checked directly against `client.rs`/`wire/connection.rs`.
- **`AttachedState` no longer owns a `Client`/`Writer`/`_receive_task`; exactly one of each
  exists per connection, on `Attachment`.** Step 3's struct shapes; proven by `cargo check`
  succeeding at Step 8 with every call site updated (Steps 4-7) and by every existing test that
  touches `Phase::Attached` (Step 2, Step 6's module updates) still passing.
- **`end_every_attachment`'s single-pair successor ends the one connection; `teardown` calls
  it once, not iterated.** Step 7; proven by `ends_the_one_pairs_reader_writer_and_socket`.
- **`Writer::send_input`/`declare_size`/`page` each take their own stream (and target); one
  writer thread, one write half, one encoding `Connection` serve every pane.** Step 1 (the
  signatures); proven by Step 2's concurrent-writers test and its negative control.
- **`Writer::disarm` silences only the named stream; every call site reaches the shared writer
  with its own pane's stream/target, `Render::render`'s force-release check and the two direct
  `Phase::Attached` destructures included.** Step 1 (the mechanism) and Step 6 (every call
  site, named individually above); proven by Step 2's per-stream disarm test and, for the call
  sites, by every existing test exercising them (Step 2's module updates) still passing with no
  assertion changed.
- **`Scrollback::request_page` takes the per-call target; its own test module and `window.rs`'s
  `writer_and_server()` are updated to match.** Step 6.
- **The interleaving and request-id proofs (window-less, real sockets, positive and negative)
  are posted on the pull request.** Step 2's two tests and their negative controls, run and
  posted at Step 8.
- **The pull request names which of the eight scenarios, if any, end a pane during capture
  (none), and relies on Step 5's two window-less tests, not the scenario re-capture, as the
  proof that a single pane's behaviour after its program ends is unchanged.** Step 8's own
  point 2.
- **All eight capture scenarios are byte-identical to `origin/main`; no existing test's own
  assertions changed; `just test` passes, selecting at least `steg-app`/`steg-sdk`.** Step 8,
  in full.
