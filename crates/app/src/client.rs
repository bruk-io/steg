//! The connection, once startup has handed it over: a dedicated thread blocks on the
//! socket and decodes with the sdk's own `Connection`; each update reaches the foreground
//! task over a channel it `.await`s - never polled (TASK-1.117's plan §1). A second,
//! dedicated thread owns the write half (review finding 1, `Writer` below): no socket
//! write ever happens on the UI thread, for input or for declared sizes alike.

use std::collections::{HashMap, HashSet};
use std::io::{self, Read, Write as _};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use futures::channel::mpsc::UnboundedSender;
use rustix::event::{PollFd, PollFlags, poll};
use serde_json::{Map, Value};
use steg_sdk::{
    ApiError, Connection, EndReason, Incoming, Page, PaneAttached, Response, Rgb, RowId,
    ScreenUpdate, ThemeColours, TreeEvent,
};

/// What the reader thread, and now the writer thread too, hand the foreground task - one
/// shared channel, so either side reporting the connection lost reaches the window through
/// the exact same path (review finding 1: "a write error or disconnect on the writer
/// thread reaches the window the same way a reader-side disconnect does today").
#[derive(Debug)]
pub enum ClientEvent {
    /// `stream` is the connection's own multiplexing id the real frame actually arrived on
    /// (`Incoming::StreamControl { stream, .. }`) - a-window-to-work-in/26's own addition,
    /// so several panes' updates sharing one connection can be told apart; `window.rs` is
    /// what maps it to a `steg_sdk::PaneId`, this crate stays ignorant of that type
    /// (rust.md: "a session id is not a pane id").
    Update { stream: u32, update: ScreenUpdate },
    /// The pane has ended (TASK-1.129; doc-14, "The end of a pane, on its stream") - its
    /// own, final `ScreenUpdate`, decoded by `drain` into its own event rather than folded
    /// into `Update`, since the window's own reaction (keep the last screen, show why, stop
    /// sending) is not an ordinary screen update. `stream` is the same multiplexing id
    /// `Update` carries (a-window-to-work-in/26). Never followed by `Disconnected` for this
    /// same attachment: `drain` closes this connection's own side of the stream the moment
    /// it decodes this (`Connection::close_stream`).
    Ended { stream: u32, reason: EndReason },
    /// A `pane.page` request's own reply (TASK-1.115's own app-side half): `Ok` with the
    /// page the server actually found, or `Err` with the refusal it answered instead (an
    /// out-of-range `epoch`/`offset`/`rows`, among others - `crates/sdk/src/description/
    /// methods/pane.rs`'s own doc on `pane.page`). Never a stand-in for "no more rows": a
    /// non-empty page can still be shorter than asked for while more exist, and only an
    /// empty one means scrollback is exhausted there - `Scrollback::apply_page`
    /// (`crates/app/src/scrollback.rs`) is what turns that distinction into what to ask
    /// for next, not this event. `stream` is the stream whose own pane made this request -
    /// `Incoming::Reply` itself carries no stream (a-window-to-work-in/26's own finding), so
    /// this is read off [`PendingPages`]'s own value, or, for a validation failure (no id
    /// ever minted), off the command's own `stream` field directly.
    Page {
        stream: u32,
        result: Result<Page, ApiError>,
    },
    /// A named call made through [`Writer::call`] (`a-window-to-work-in` task 29): the one
    /// general path for a call with no stream consequence of its own (`tab.show`,
    /// `session.show` - `pane.attach`/`pane.detach` stay on their own path, below, since
    /// opening or closing a stream is not generic). `tag` is the caller's own correlator,
    /// chosen when the call was made and handed back unchanged - this crate never looks
    /// inside it, the same way `stream` already is one for [`ClientEvent::Page`]. `result`
    /// is `Ok` with the server's own raw `Response::Ok` value, decoded into whatever type
    /// the caller expects by the caller itself (this crate has no way to know), or `Err`
    /// with the refusal - a local validation failure (never expected in practice: the
    /// caller's own params are always well-formed) surfaces the same way, with no id ever
    /// minted, the same posture [`ClientEvent::Page`]'s own validation-failure case already
    /// has.
    ///
    /// `a-window-to-work-in` task 11 is the first real reader: its own reconciliation
    /// cycle's `tab.show` call, matched in `window.rs`'s own `handle_show_reply`.
    CallReply {
        tag: CallTag,
        result: Result<Value, ApiError>,
    },
    /// A [`Writer::attach`] made after start-up (`a-window-to-work-in` task 29): `Ok` with
    /// the server's own `PaneAttached` once this connection's own reader has *already*
    /// opened its own side of the new stream (synchronously, inside the same `drain` call
    /// that decoded this reply - never deferred to this event reaching the window, since a
    /// frame for that stream can already be queued immediately behind the reply), or `Err`
    /// with the refusal (the pane named is already gone, say - a soft case the caller
    /// decides what to do with, never fatal here). The *writer's* own connection still
    /// needs telling separately, via [`Writer::register_stream`], once the caller has acted
    /// on this event - this crate does not do that reactively, named in this task's own
    /// doc as a deliberate, not-yet-raced two-step.
    ///
    /// `a-window-to-work-in` task 11 is the first real reader: its own reconciliation
    /// cycle's run-time `pane.attach` calls, matched in `window.rs`'s own
    /// `handle_pane_attach_reply`.
    Attached {
        tag: CallTag,
        result: Result<PaneAttached, ApiError>,
    },
    /// A [`Writer::detach`] made after start-up (`a-window-to-work-in` task 29): `Ok` once
    /// the server has confirmed it, at which point this connection's own reader has
    /// *already* closed its own side of `stream` (synchronously, inside the same `drain`
    /// call that decoded this reply) - never ahead of this confirmation, since an update
    /// already in flight when the detach was requested is still legitimate and must still
    /// decode. The *writer's* own stop-writing-to-it half does not wait for this event at
    /// all: the writer disarms the stream as it sends the detach, before this reply can
    /// possibly arrive - this event is only the reader's own, later half,
    /// plus the signal to deregister the stream on the writer's own connection too
    /// ([`Writer::deregister_stream`]).
    ///
    /// `Err` leaves the *reader's* side exactly as it was - never closed on a refusal this
    /// crate cannot itself resolve, the server may still be sending updates for a pane
    /// that never actually detached. The *writer's* side does not go back to normal on its
    /// own: it stays disarmed (review round 2's own finding - left unfixed, a refused
    /// detach would silence a pane forever, able to draw but never to be typed into
    /// again). The caller is the one who re-arms it, with [`Writer::rearm`], once it has
    /// seen this `Err` - unless this same stream has ended in the meantime (an
    /// `a-window-to-work-in` task 26/29-owned decision, not this crate's own to make:
    /// whoever calls `rearm` must first check whether [`ClientEvent::Ended`] already fired
    /// for this `stream`, and skip the call if it did, since an ended stream stays
    /// disarmed forever regardless of what any later, racing detach reply says). Nothing
    /// queued for `stream` between the request and this `Err` is replayed once re-armed:
    /// disarming as the detach is sent (above) already dropped it silently, and that is the
    /// price of never writing to a stream the server may already have forgotten - a caller
    /// that needs the dropped state restored must redeclare it itself (a size, an input
    /// byte already typed), never assume this crate remembers what it silently discarded.
    Detached {
        #[cfg_attr(
            not(test),
            expect(dead_code, reason = "the window tells detaches apart by stream")
        )]
        tag: CallTag,
        stream: u32,
        result: Result<(), ApiError>,
    },
    /// One `event.watch` event (`a-window-to-work-in` task 10), decoded off this
    /// connection's own one, session-scoped subscription (`startup.rs`'s own `attach_over`),
    /// groundwork only: nothing in this crate acts on it yet, task 11 is what reconciles
    /// the window's own state from it. `drain` forwards every event this build's own
    /// `steg_sdk::description()` declares and this build's own `TreeEvent` successfully
    /// parses, never only the six task 11 will act on, because the subscription itself
    /// carries no `for` filter (this task's own departure, recorded on its pull request:
    /// `Filter::name` is one `ValueKind::Choice` value, never a list, so a single
    /// subscription cannot be narrowed to six names at once), so every one of the
    /// description's own event kinds for this session reaches here, `setting.changed`
    /// among them (`event.watch`'s own doc: broadcast to every subscriber regardless of
    /// session, the one event not scoped to this subscription's own session at all).
    /// Decoded here and acted on in `window.rs`, which reads the theme from `setting.changed`
    /// (`Phase::theme_told_by`).
    ///
    /// `a-window-to-work-in` task 11 is the first real reader: `window.rs`'s own
    /// `handle_client_event`, which decides whether a decoded event qualifies this
    /// attachment for a reconciliation cycle (`qualifies_for_reconciliation`) - the six
    /// kinds task 11's own task.md names; every other variant here still reaches that
    /// match arm and is still ignored there.
    Tree(TreeEvent),
    /// The connection ended - a clean EOF, a write that failed, this task's own writer
    /// queue filling up behind a peer that never reads (`Writer`'s own module doc), or a
    /// frame this read-only app's own design does not expect at all: a genuine protocol-
    /// level surprise, not specially recovered from. A reply to a `tab.declare-size` or
    /// `pane.page` call this app's own writer thread made (TASK-1.121, TASK-1.115) is not
    /// one of those any more, now that this connection makes calls once attached - `drain`'s
    /// own handling of `Incoming::Reply`, below, is what tells a page reply apart from a
    /// declared size's own (which still has no event of its own at all, `Writer`'s own
    /// doc: "this app acts the same way whether it succeeds or not"). Carries no stream: it
    /// is the connection going away, not any one pane's (decision-5 point 6).
    Disconnected,
}

/// A `pane.page` request id this connection has minted and is still waiting on its own
/// reply for, mapped to the stream whose own pane made it - shared between [`Writer`]'s own
/// write loop (inserts, before the frame for that request is actually written, so the id is
/// published before a reply naming it could possibly race in) and the reader thread's own
/// `drain` (checks and removes): the only way to tell a `pane.page` reply apart from
/// `tab.declare-size`'s own once both share this one connection (TASK-1.115's own review
/// finding), and, with several panes sharing the connection (a-window-to-work-in/26), the
/// only way to tell *which pane's own* `pane.page` reply a given id belongs to -
/// `Incoming::Reply` carries no method name and no stream, only the id whichever request
/// minted it.
pub(crate) type PendingPages = Arc<Mutex<HashMap<u64, u32>>>;

/// A fresh, empty [`PendingPages`] - one per connection, shared between [`Client::start`]
/// and [`Writer::new`] the same way `events` already is.
pub(crate) fn pending_pages() -> PendingPages {
    Arc::new(Mutex::new(HashMap::new()))
}

/// A caller's own correlator for a call made through [`Writer::call`], [`Writer::attach`] or
/// [`Writer::detach`] (`a-window-to-work-in` task 29) - chosen by the caller when the call is
/// made, carried through this crate untouched, and handed back on whichever [`ClientEvent`]
/// answers it. This crate never reads it for its own purposes, the same way `stream` already
/// is not read for [`ClientEvent::Page`]'s own meaning - only used as a map key, here and in
/// whatever the caller itself keeps from a tag back to what it asked for.
pub(crate) type CallTag = u64;

/// What a request id pending in [`PendingRequests`] was actually for - the one thing
/// `Incoming::Reply`'s own bare id cannot say (TASK-1.115's own review finding, generalised
/// past `pane.page` alone by this task): a general [`Writer::call`] carries only the tag the
/// reply is handed back with; an attach or a detach also carries what the reader's own side
/// of the stream lifecycle needs once the reply is in hand - the new stream to open
/// ([`Attach`](PendingKind::Attach)), or the existing one to close
/// ([`Detach`](PendingKind::Detach)).
#[derive(Debug, Clone)]
pub(crate) enum PendingKind {
    Call(CallTag),
    Attach(CallTag),
    Detach { stream: u32, tag: CallTag },
}

/// A request id minted through [`Writer::call`]/[`Writer::attach`]/[`Writer::detach`], still
/// waiting on its own reply - the same shape [`PendingPages`] already is, generalised past one
/// fixed value type (`pane.page`'s own `stream`) to [`PendingKind`], since these three calls
/// each need to carry something different back to the reader once their reply arrives.
/// Shared between [`Writer`]'s own write loop (inserts, before the frame for that request is
/// actually written, the same ordering reason [`PendingPages`]'s own doc gives) and the
/// reader thread's own `drain` (checks and removes) - kept entirely separate from
/// `PendingPages` itself, never merged into it: `pane.page` stays on its own path
/// unconditionally (this task's own departure, recorded on its pull request), so its own
/// tests are untouched by anything this type does.
pub(crate) type PendingRequests = Arc<Mutex<HashMap<u64, PendingKind>>>;

/// A fresh, empty [`PendingRequests`] - one per connection, shared between [`Client::start`]
/// and [`Writer::new`] the same way `events`/[`PendingPages`] already are.
pub(crate) fn pending_requests() -> PendingRequests {
    Arc::new(Mutex::new(HashMap::new()))
}

/// The connection's own reader thread, kept only so [`Client::stop`] can end it - the
/// channel it feeds is created by the caller and shared with [`Writer`] (module doc), so
/// either side's own `Disconnected` reaches the one place the window listens.
pub struct Client {
    shutdown_handle: UnixStream,
    reader: Option<JoinHandle<()>>,
}

impl Client {
    /// Starts the reader thread, which owns `stream` and `connection` from here on - this
    /// call never touches either again. `shutdown_handle` is a clone of the same socket,
    /// kept only so [`Client::stop`] can unblock the reader's own `read()`. `events` is
    /// the shared sender [`Writer::new`] also holds a clone of; `pending_pages` is the
    /// shared [`PendingPages`] [`Writer::new`] also holds a clone of (its own doc);
    /// `pending_requests` is the shared [`PendingRequests`] (`a-window-to-work-in` task 29)
    /// [`Writer::new`] also holds a clone of, the same role one level up.
    /// `buffered_events` is `startup::Attached::pending_tree_events` (review finding 2 on
    /// `a-window-to-work-in` task 10's own pull request): whatever `attach_over`'s own
    /// synchronous calls already saw on the wire before handing this connection over,
    /// enqueued onto `events` here, on the caller's own thread, strictly before the
    /// reader thread below is even spawned - so every one of these sends is already
    /// queued ahead of anything the reader thread could ever send, the same FIFO
    /// ordering a single channel already guarantees, not a second mechanism. Empty for
    /// every caller that was never an `attach_over`'s own `Attached` to begin with (every
    /// test in this file bar none).
    pub fn start(
        stream: UnixStream,
        connection: Connection,
        shutdown_handle: UnixStream,
        events: UnboundedSender<ClientEvent>,
        pending_pages: PendingPages,
        pending_requests: PendingRequests,
        buffered_events: Vec<ClientEvent>,
    ) -> Self {
        for event in buffered_events {
            let _ = events.unbounded_send(event);
        }
        let reader = thread::spawn(move || {
            read_loop(
                stream,
                connection,
                &events,
                &pending_pages,
                &pending_requests,
            )
        });
        Self {
            shutdown_handle,
            reader: Some(reader),
        }
    }

    /// Unblocks the reader thread's own wait (`shutdown()` on one fd of a socket ends a
    /// `poll` of another fd of the same socket; why not a `read` is [`wait_and_read`]'s doc)
    /// and joins it. Called once, on window close: no thread and no socket outlive the
    /// window (TASK-1.117's plan §1/§3). `join()` itself has no timeout - this is
    /// expected to return promptly once `read()` is unblocked, not bounded by the API;
    /// `tests::` is what actually proves promptness, with its own bounded poll.
    pub fn stop(&mut self) {
        let _ = self.shutdown_handle.shutdown(Shutdown::Both);
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }

    /// Test-only: whether `stop` has already taken - and, since `stop` blocks on
    /// `JoinHandle::join` before returning, already joined - this client's own reader
    /// thread. Added for `window.rs`'s own `end_every_attachment_tests` (review on pull
    /// request 212): the peer side of this client's own socket seeing EOF is not, on its
    /// own, a signal of *this* struct's stop - `Writer::stop` shuts down a clone of the
    /// very same socket (both doc comments explain why), so either one alone already
    /// produces that EOF. This reads `self.reader` directly rather than adding any new
    /// state, so there is nothing here for production code to depend on.
    #[cfg(test)]
    pub(crate) fn is_stopped(&self) -> bool {
        self.reader.is_none()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.stop();
    }
}

/// One thing the UI thread asked the writer thread to send, in the order it asked - a
/// single queue and a single consuming thread is what keeps input and declared sizes in
/// the order the UI issued them (review finding 1's own ordering requirement): two
/// separate queues could not promise that once either one's own write actually blocks.
enum WriterCommand {
    /// `stream` names which pane's own attachment this input is for
    /// (a-window-to-work-in/26) - `Writer::new` no longer carries one fixed stream for the
    /// life of the struct, since several panes now share the one writer thread.
    Input { stream: u32, bytes: Vec<u8> },
    /// `session.declare-keyboard`: whether the window has the keyboard, for the session shown.
    DeclareKeyboard {
        session_target: String,
        keyboard: bool,
    },
    /// `session.declare-theme-colours`: what the window draws a terminal with, for the session
    /// shown.
    DeclareThemeColours {
        session_target: String,
        colours: ThemeColours,
    },
    /// `stream` is carried even though `DeclareSize`'s own wire target is the *tab*'s, not
    /// the pane's - needed only as the key `write_loop`'s own per-stream `disarm` check
    /// reads (`Writer::disarm`'s own doc), not for the RPC call itself. `tab_target` is this
    /// command's own target, no longer one fixed value `Writer::new` was given.
    DeclareSize {
        stream: u32,
        tab_target: String,
        columns: u16,
        rows: u16,
    },
    /// `pane.declare-size` (`a-window-to-work-in` task 04/28): the per-pane mirror of
    /// `DeclareSize` above, sent for a pane's own rectangle rather than the tab's whole
    /// content area - `stream` is this call's own target pane's own attachment (unlike
    /// `DeclareSize`, where `stream` is carried only as `disarm`'s own key and is not the
    /// call's target), so it serves both roles here: the `disarm` key and `pane_target`
    /// together name the same pane.
    DeclarePaneSize {
        stream: u32,
        pane_target: String,
        columns: u16,
        rows: u16,
    },
    /// A `pane.page` request (TASK-1.115's own app-side half): `stream` names which pane's
    /// own attachment made it, `pane_target` is this call's own target (no longer one fixed
    /// value `Writer::new` was given), `first` names the starting row by its own absolute
    /// identity, `max_rows` how many to fetch from there - `write_loop`'s own job is turning
    /// this into the wire request, the same transport `Input`/`DeclareSize` already use.
    Page {
        stream: u32,
        pane_target: String,
        first: RowId,
        max_rows: u16,
    },
    /// A named call with no stream consequence of its own (`a-window-to-work-in` task 29) -
    /// `tab.show`, `session.show`, or anything else a later caller needs. Carries no
    /// `stream`: it names no pane's own attachment, so `write_loop`'s own per-stream
    /// `disarm` check (`Writer::disarm`'s own doc) does not apply to it at all, unlike every
    /// command above.
    ///
    /// `a-window-to-work-in` task 11 is the first real constructor: `Writer::call`, called
    /// from `window.rs`'s own reconciliation cycle for `tab.show`. `Detach`/`CloseStream`,
    /// below, are still unconstructed outside this module's own tests - the task that
    /// follows task 11 is what first calls `Writer::detach`/`deregister_stream`.
    Call {
        tag: CallTag,
        method: String,
        params: Map<String, Value>,
    },
    /// A `pane.attach` made after start-up (`a-window-to-work-in` task 29) - `pane_target`
    /// is this call's own target. Carries no `stream` either, for the opposite reason
    /// `Call` does not: the stream this attach will open does not exist yet, so there is
    /// nothing for `disarm` to have silenced in advance.
    Attach { tag: CallTag, pane_target: String },
    /// A `pane.detach` made after start-up (`a-window-to-work-in` task 29) - `pane_target`
    /// is this call's own target, `stream` is the attachment being detached. Unlike every
    /// other command that carries a `stream`, this one is *never* subject to `write_loop`'s
    /// own `disarm` check: `Writer::detach` already disarms `stream` itself, synchronously,
    /// before this command is even enqueued (this task's own correction on its pull
    /// request: the window stops writing to a stream the moment it asks for the detach, not
    /// once the reply confirms it) - if this command were subject to that same check, it
    /// would silence itself and strand the request forever, the one thing that must still
    /// reach the wire despite the stream already being disarmed to everything else.
    Detach {
        tag: CallTag,
        stream: u32,
        pane_target: String,
    },
    /// Registers `stream` as open on the writer's own encoding `Connection` (task 29) -
    /// sent once the window has already seen, via [`ClientEvent::Attached`], that the
    /// reader's own side is open; never raced by it, since the writer only ever learns of a
    /// new stream this way; no frame is built or sent for this command, it is pure local
    /// bookkeeping.
    OpenStream(u32),
    /// The mirror of `OpenStream`: deregisters `stream` on the writer's own connection,
    /// sent once the window has seen, via [`ClientEvent::Detached`], that the detach
    /// succeeded. The disarm (made by `write_loop` as it sends the detach)
    /// is what actually stops anything being sent to `stream` from this point on; this
    /// command only tidies the connection's own bookkeeping to match - no frame is built or
    /// sent for it either.
    CloseStream(u32),
}

/// How many commands, or groups of them sent together ([`Writer::gather`]), the writer's own
/// queue holds before a sender is told it is full
/// (review finding 1: "say what bounds the queue"). `try_send` never blocks the caller
/// regardless of this number - the bound's own job is to cap how large the backlog can
/// grow once the kernel's own much larger 8 KiB socket buffer (measured on this machine,
/// `net.local.stream.sendspace`) is *also* exhausted, not to guarantee any particular
/// detection time. Plain keystroke-at-a-time typing, even at a fast held-key autorepeat
/// rate, produces only a few bytes a command and would take minutes to exhaust the
/// kernel's own buffer first - this bound plays no part in that case. What it does bound
/// is the case review finding 1 named: a single oversized command (a large paste, several
/// kilobytes in one `WriterCommand::Input`) that by itself can exceed the kernel buffer
/// and block the writer thread's one in-flight write - after that, up to this many more
/// commands can still queue up (comfortably more than a few seconds of further typing or
/// resizing) before the connection is reported lost, while keeping the worst-case backlog
/// a small, fixed amount of memory instead of unbounded growth.
const WRITER_QUEUE_CAPACITY: usize = 64;

/// The main thread's own writer (review finding 1): owns nothing about the socket
/// directly any more - every `send_input`/`declare_size` call hands its own bytes to a
/// dedicated thread over a bounded channel and returns at once, never blocking on the
/// socket itself. That thread blocks on the channel's own `recv()` until there is
/// something to send - no polling, no timer, the same shape the reader thread's own
/// blocking `read()` already has. `try_send`'s own non-blocking contract is what makes
/// "returns at once" true even when the queue is full, not merely when it has room.
pub(crate) struct Writer {
    commands: Option<SyncSender<Vec<WriterCommand>>>,
    /// Commands kept back to be queued as one ([`Writer::gather`]).
    gathered: Option<Vec<WriterCommand>>,
    thread: Option<JoinHandle<()>>,
    /// A clone of the write handle, kept only to unblock the writer thread's own blocking
    /// `write_all` from [`Writer::stop`] - the same mechanism [`Client::stop`] already
    /// uses for the reader (`shutdown()` on one fd fails a blocked write on another fd of
    /// the same socket, the identical POSIX guarantee, not a different one).
    shutdown_handle: UnixStream,
    events: UnboundedSender<ClientEvent>,
    /// Guards `events` so `Disconnected` is reported once, the first time either a
    /// `try_send` finds the queue full or the writer thread's own write fails - shared
    /// (not merely duplicated) between this struct and the writer thread's own closure,
    /// since either side can be the one that first notices.
    reported: Arc<AtomicBool>,
    /// Streams [`Writer::disarm`] has silenced (a-window-to-work-in/26) - shared with the
    /// writer thread's own closure the same way `pending_pages` already is, and checked
    /// there, per command, immediately before a frame would be built for it. A `HashSet`,
    /// not a `bool`: several panes share this one `Writer`, so disarming one pane's own
    /// stream must never silence another's.
    ended: Arc<Mutex<HashSet<u32>>>,
}

impl Writer {
    /// `handle`/`connection` are this connection's one write half and one encoding
    /// `Connection`, shared by every pane attached through it (a-window-to-work-in/26) -
    /// no stream, tab target or pane target is fixed here any more; `send_input`/
    /// `declare_size`/`page` each name their own, per call, since more than one pane's
    /// commands now reach this one writer thread. `events` is the shared sender
    /// [`Client::start`] also holds a clone of (module doc); `pending_pages` is the shared
    /// [`PendingPages`] [`Client::start`] also holds a clone of (its own doc).
    pub(crate) fn new(
        handle: UnixStream,
        connection: Connection,
        events: UnboundedSender<ClientEvent>,
        pending_pages: PendingPages,
        pending_requests: PendingRequests,
    ) -> Self {
        let shutdown_handle = handle
            .try_clone()
            .expect("clone the write handle for Writer::stop");
        let (commands_tx, commands_rx) = sync_channel(WRITER_QUEUE_CAPACITY);
        let thread_events = events.clone();
        let reported = Arc::new(AtomicBool::new(false));
        let thread_reported = Arc::clone(&reported);
        let ended = Arc::new(Mutex::new(HashSet::new()));
        let thread_ended = Arc::clone(&ended);
        let thread = thread::spawn(move || {
            let context = WriteLoopContext {
                events: &thread_events,
                reported: &thread_reported,
                pending_pages: &pending_pages,
                pending_requests: &pending_requests,
                ended: &thread_ended,
            };
            write_loop(handle, connection, &commands_rx, context);
        });
        Self {
            commands: Some(commands_tx),
            gathered: None,
            thread: Some(thread),
            shutdown_handle,
            events,
            reported,
            ended,
        }
    }

    /// Hands `bytes` to the writer thread as input on `stream` (TASK-1.121 plan §1/§3,
    /// widened to a per-call stream by a-window-to-work-in/26) - a non-blocking enqueue,
    /// never a socket write on this thread (review finding 1). If the queue is already
    /// full (the stalled-peer case `WRITER_QUEUE_CAPACITY`'s own doc names) or the writer
    /// thread has already ended, the connection is treated as lost: reported once, the
    /// same way a reader-side disconnect already is, never silently dropped with no
    /// consequence at all.
    pub(crate) fn send_input(&mut self, stream: u32, bytes: Vec<u8>) {
        self.try_send(WriterCommand::Input { stream, bytes });
    }

    /// Hands `columns`/`rows` to the writer thread to declare for `tab_target` (TASK-1.121
    /// plan §4, widened to a per-call target by a-window-to-work-in/26) - the same
    /// non-blocking enqueue `send_input` uses, through the same single queue, which is
    /// what keeps the two in the order the UI issued them. `stream` names the pane whose
    /// own attachment this declaration is for - not this call's own wire target, but the
    /// key [`Writer::disarm`]'s own per-stream check reads.
    pub(crate) fn declare_size(
        &mut self,
        stream: u32,
        tab_target: String,
        columns: u16,
        rows: u16,
    ) {
        self.try_send(WriterCommand::DeclareSize {
            stream,
            tab_target,
            columns,
            rows,
        });
    }

    /// Says for `session_target` whether this window has the keyboard
    /// (`session.declare-keyboard`), in order with everything else the UI sends. A server that
    /// does not know the method refuses it, which is left unread as a size's reply is.
    pub(crate) fn declare_keyboard(&mut self, session_target: String, keyboard: bool) {
        self.try_send(WriterCommand::DeclareKeyboard {
            session_target,
            keyboard,
        });
    }

    /// Says for `session_target` what this window draws a terminal with
    /// (`session.declare-theme-colours`). An older server's refusal is left unread.
    pub(crate) fn declare_theme_colours(&mut self, session_target: String, colours: ThemeColours) {
        self.try_send(WriterCommand::DeclareThemeColours {
            session_target,
            colours,
        });
    }

    /// Hands `columns`/`rows` to the writer thread to declare for `pane_target`
    /// (`a-window-to-work-in` task 04/28) - the per-pane mirror of [`Writer::declare_size`]
    /// above, through the same non-blocking enqueue. `stream` is this pane's own
    /// attachment, both the call's real target and `Writer::disarm`'s own per-stream key
    /// (the same value, unlike `declare_size`'s own `stream`/`tab_target` pair).
    pub(crate) fn declare_pane_size(
        &mut self,
        stream: u32,
        pane_target: String,
        columns: u16,
        rows: u16,
    ) {
        self.try_send(WriterCommand::DeclarePaneSize {
            stream,
            pane_target,
            columns,
            rows,
        });
    }

    /// Hands a `pane.page` request to the writer thread (TASK-1.115's own app-side half,
    /// widened to a per-call target by a-window-to-work-in/26): the same non-blocking
    /// enqueue `send_input`/`declare_size` use, through the same single queue, so a page
    /// request never jumps ahead of input or a declared size the UI already issued first.
    /// `stream` names the pane whose own attachment made this request; `pane_target` is
    /// its own wire target; `first` names the starting row by its own absolute identity;
    /// `max_rows` is how many to ask for (`steg_sdk::MAX_PAGE_ROWS` is the most the server
    /// will ever accept - enforced there, not here, the same "refused, not clamped"
    /// contract its own doc states).
    pub(crate) fn page(&mut self, stream: u32, pane_target: String, first: RowId, max_rows: u16) {
        self.try_send(WriterCommand::Page {
            stream,
            pane_target,
            first,
            max_rows,
        });
    }

    /// Sends a named call with no stream consequence of its own (`a-window-to-work-in`
    /// task 29) - `tab.show`, `session.show`, or whatever a later caller needs. `tag` is
    /// the caller's own correlator, handed back unchanged on the [`ClientEvent::CallReply`]
    /// that answers it. `pane.attach`/`pane.detach` have their own methods, below, never
    /// this one - opening or closing a stream is not generic.
    ///
    /// Task 11 is the first real caller (`tab.show`, its own reconciliation cycle).
    pub(crate) fn call(&mut self, tag: CallTag, method: String, params: Map<String, Value>) {
        self.try_send(WriterCommand::Call {
            tag,
            method,
            params,
        });
    }

    /// Sends a `pane.attach` after start-up (`a-window-to-work-in` task 29) - `pane_target`
    /// is this call's own target, `tag` the caller's own correlator, handed back on the
    /// [`ClientEvent::Attached`] that answers it. The reader's own side of the new stream
    /// opens reactively, inside `drain`, the moment that reply is decoded - this call alone
    /// does not yet register anything on the *writer's* own connection; [`Writer::
    /// register_stream`] is the caller's own second step, once it has seen that event.
    ///
    /// Task 11 is the first real caller, for a leaf its own reconciliation cycle finds
    /// missing from the panes it already has.
    pub(crate) fn attach(&mut self, tag: CallTag, pane_target: String) {
        self.try_send(WriterCommand::Attach { tag, pane_target });
    }

    /// Sends a `pane.detach` after start-up (`a-window-to-work-in` task 29) - `pane_target`
    /// is this call's own target, `stream` the attachment being detached, `tag` the
    /// caller's own correlator, handed back on the [`ClientEvent::Detached`] that answers
    /// it. `write_loop` disarms `stream` when it reaches this command, so whatever was queued
    /// for the stream before it (a mouse release, typed input) is still written, and nothing
    /// queued after it is: the server forgets the stream once it takes the detach, before any
    /// reply could tell the window so. The reader's own side of the stream
    /// still waits for the reply before closing, in `drain`, since an update already in
    /// flight when this was called is still legitimate and must still decode.
    pub(crate) fn detach(&mut self, tag: CallTag, stream: u32, pane_target: String) {
        self.try_send(WriterCommand::Detach {
            tag,
            stream,
            pane_target,
        });
    }

    /// Registers `stream` as open on the writer's own connection (`a-window-to-work-in`
    /// task 29) - the caller's own second step after seeing a successful
    /// [`ClientEvent::Attached`], never raced by it (the writer only ever learns of a new
    /// stream this way, and nothing sends to a pane the window does not yet know about).
    ///
    /// Task 11 is the first real caller, once its own reconciliation cycle sees a
    /// successful [`ClientEvent::Attached`] for a pane it just attached.
    pub(crate) fn register_stream(&mut self, stream: u32) {
        self.try_send(WriterCommand::OpenStream(stream));
    }

    /// Deregisters `stream` on the writer's own connection (`a-window-to-work-in` task 29),
    /// the caller's own second step after seeing a successful [`ClientEvent::Detached`].
    /// The disarm `write_loop` made as it sent the detach
    /// ([`Writer::detach`]'s own doc) is what actually stops anything being sent to
    /// `stream`; this only tidies the connection's own bookkeeping to match.
    pub(crate) fn deregister_stream(&mut self, stream: u32) {
        self.try_send(WriterCommand::CloseStream(stream));
    }

    /// Silences `stream` alone - every later command named with that stream, but for a request
    /// for a page of its pane's history, is discarded
    /// in `write_loop`, immediately before a frame would be built for it, with no
    /// `Disconnected` either; every other stream sharing this one `Writer` is unaffected
    /// (a-window-to-work-in/26: "one pane ending must not silence every other pane's keys,
    /// scrolling, mouse reports and pastes"). The backstop `handle_client_event`'s own
    /// `Ended` arm uses (TASK-1.129), never [`Writer::stop`]: `stop` also shuts the socket
    /// down, which is the *same* socket the reader thread blocks its own `read()` on, so
    /// calling it for one ended pane would end every other pane's connection too - found by
    /// an advisor review of TASK-1.129's own plan, before any code existed, not by a test,
    /// and restated here since it is the same reason this task's own `disarm` must stay
    /// narrower than `stop`.
    ///
    /// Only inserts into `self.ended` - the command sender, the thread and every other
    /// stream's own commands are all untouched. A disarmed stream's later commands are
    /// still enqueued and still reach the writer thread; they are simply discarded there,
    /// per stream, rather than never sent at all - the thread itself ends only when
    /// [`Writer::stop`] is called (`teardown`'s own job, unchanged).
    pub(crate) fn disarm(&mut self, stream: u32) {
        self.ended
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(stream);
    }

    /// The one way back from [`Writer::disarm`] (`a-window-to-work-in` task 29, review
    /// round 2's own finding) - for exactly one case today: a [`Writer::detach`] the
    /// server refused. `Writer::detach` disarms `stream` the moment it is called, before
    /// the reply is known; a refusal means the server never actually forgot the stream, so
    /// the writer should not go on acting as though it had. The caller is the one who
    /// decides to call this, once it has seen [`ClientEvent::Detached`]'s own `Err` for
    /// `stream` - never this method itself, which has no way to tell "refused" apart from
    /// "ended since" on its own (both already left `stream` in `self.ended`): calling this
    /// on a stream that has genuinely ended, because the caller did not check first, would
    /// wrongly resume writing to a pane that is actually gone. See [`ClientEvent::
    /// Detached`]'s own doc for the caller's full obligation, including what happened to
    /// anything already queued for `stream` while it was disarmed (dropped, not replayed).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the task following task 11 is what calls this")
    )]
    pub(crate) fn rearm(&mut self, stream: u32) {
        self.ended
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&stream);
    }

    /// Keeps back every command from here until [`Writer::send_gathered`], which queues them as
    /// one entry, in order. For what one change sends for every pane of a tab: by themselves
    /// those could fill the queue, which reads as a lost connection.
    pub(crate) fn gather(&mut self) {
        self.gathered.get_or_insert_default();
    }

    pub(crate) fn send_gathered(&mut self) {
        if let Some(commands) = self.gathered.take()
            && !commands.is_empty()
        {
            self.enqueue(commands);
        }
    }

    fn try_send(&mut self, command: WriterCommand) {
        match &mut self.gathered {
            Some(gathered) => gathered.push(command),
            None => self.enqueue(vec![command]),
        }
    }

    fn enqueue(&mut self, together: Vec<WriterCommand>) {
        let Some(commands) = &self.commands else {
            return;
        };
        match commands.try_send(together) {
            Ok(()) => {}
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {
                report_disconnected(&self.events, &self.reported);
            }
        }
    }

    /// Unblocks the writer thread - whether it is idle in `commands_rx.recv()` (dropping
    /// the sender ends that wait, since no further command can ever arrive) or stuck
    /// inside its own blocking `write_all` (`shutdown_handle`'s own `shutdown()` call ends
    /// that instead, module doc) - and joins it. Called once, on window close, the same
    /// shape [`Client::stop`] already has for the reader: no thread outlives the window,
    /// and this never joins a thread that could still be running for an unbounded reason,
    /// since one of these two calls is guaranteed to end it first (review finding 1: "must
    /// not join a thread that can never finish").
    pub(crate) fn stop(&mut self) {
        self.commands = None;
        let _ = self.shutdown_handle.shutdown(Shutdown::Both);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }

    /// Test-only: whether `stop` has already taken - and, since `stop` blocks on
    /// `JoinHandle::join` before returning, already joined - this writer's own thread.
    /// Added for `window.rs`'s own `end_every_attachment_tests` (review on pull request
    /// 212), the same reason and the same shape as [`Client::is_stopped`]: the peer side
    /// of this writer's own socket seeing EOF is not, on its own, a signal of *this*
    /// struct's stop, since `Client::stop` shuts down a clone of the very same socket.
    /// This reads `self.thread` directly rather than adding any new state, so there is
    /// nothing here for production code to depend on.
    #[cfg(test)]
    pub(crate) fn is_stopped(&self) -> bool {
        self.thread.is_none()
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// What `write_loop` needs beyond the socket, the connection and the commands channel -
/// bundled into one borrow so this task's own additions (`pending_pages`, `ended`) do not
/// push the function's own argument count past clippy's `too_many_arguments` threshold, the
/// same reason `Writer`'s own fields are a struct and not several more parameters to every
/// method.
struct WriteLoopContext<'a> {
    events: &'a UnboundedSender<ClientEvent>,
    reported: &'a Arc<AtomicBool>,
    pending_pages: &'a PendingPages,
    /// `a-window-to-work-in` task 29: where `Call`/`Attach`/`Detach`'s own request ids are
    /// recorded, the same ordering reason `pending_pages` already is - inserted before the
    /// frame for that request is actually written.
    pending_requests: &'a PendingRequests,
    /// a-window-to-work-in/26: streams [`Writer::disarm`] has silenced - checked once per
    /// command, immediately before a frame would be built for it, for `Input` and
    /// for `DeclareSize` (even though that command's own wire target is the tab's, not the
    /// pane's - `stream` is its only use there). Never checked for `Page` (an ended
    /// pane's history can still be read), `Call` (no stream),
    /// `Attach` (no stream yet) or `Detach` (`a-window-to-work-in` task 29: this one must
    /// always reach the wire, and is what disarms its own stream).
    ended: &'a Arc<Mutex<HashSet<u32>>>,
}

/// The writer thread's own body: blocks on `commands.recv()` (no polling, no timer) until
/// there is something to send, builds the frame for it, and writes it - ending the moment
/// either the channel closes (nothing further can ever arrive, module doc on
/// `Writer::stop`) or a write fails (the connection is gone; reported once, the same
/// `ClientEvent::Disconnected` path the reader thread already uses, and nothing further is
/// attempted on an already-dead socket). `stream`, `tab_target` and `pane_target` no longer
/// come in as this function's own fixed parameters (a-window-to-work-in/26: several panes
/// now share this one thread) - each command names its own.
fn write_loop(
    mut handle: UnixStream,
    mut connection: Connection,
    commands: &Receiver<Vec<WriterCommand>>,
    context: WriteLoopContext<'_>,
) {
    for command in commands.iter().flatten() {
        // a-window-to-work-in/26's own `Writer::disarm` check, widened by task 29: `None`
        // for `Call` (no stream of its own), `Attach` (its own stream does not exist yet)
        // and `Detach` (must always reach the wire; it disarms its own stream below) or either of the two stream-
        // bookkeeping commands (`OpenStream`/`CloseStream`, which build no frame and so
        // have nothing for `disarm` to protect in the first place).
        let stream = match &command {
            WriterCommand::Input { stream, .. }
            | WriterCommand::DeclareSize { stream, .. }
            | WriterCommand::DeclarePaneSize { stream, .. } => Some(*stream),
            // A pane whose program has ended can still be scrolled back through its history.
            WriterCommand::Page { .. }
            | WriterCommand::DeclareKeyboard { .. }
            | WriterCommand::DeclareThemeColours { .. }
            | WriterCommand::Call { .. }
            | WriterCommand::Attach { .. }
            | WriterCommand::Detach { .. }
            | WriterCommand::OpenStream(_)
            | WriterCommand::CloseStream(_) => None,
        };
        // a-window-to-work-in/26: a disarmed stream's command is discarded here, before
        // any frame is built for it, with no further consequence (never an error, never
        // `Disconnected`) and no effect on any other stream's own commands.
        if let Some(stream) = stream
            && context
                .ended
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .contains(&stream)
        {
            continue;
        }
        let frame = match command {
            WriterCommand::Input { stream, bytes } => connection.send_data(stream, &bytes).ok(),
            WriterCommand::DeclareKeyboard {
                session_target,
                keyboard,
            } => {
                let mut params = Map::new();
                params.insert("target".to_owned(), Value::String(session_target));
                params.insert("keyboard".to_owned(), Value::Bool(keyboard));
                connection
                    .call("session.declare-keyboard", params)
                    .ok()
                    .map(|(_id, frame)| frame)
            }
            WriterCommand::DeclareThemeColours {
                session_target,
                colours,
            } => {
                let written = |Rgb { r, g, b }| Value::String(format!("#{r:02x}{g:02x}{b:02x}"));
                let mut params = Map::new();
                params.insert("target".to_owned(), Value::String(session_target));
                params.insert("text".to_owned(), written(colours.text));
                params.insert("background".to_owned(), written(colours.background));
                connection
                    .call("session.declare-theme-colours", params)
                    .ok()
                    .map(|(_id, frame)| frame)
            }
            WriterCommand::DeclareSize {
                tab_target,
                columns,
                rows,
                ..
            } => connection
                .declare_size(Some(&tab_target), columns, rows)
                .ok()
                .map(|(_id, frame)| frame),
            WriterCommand::DeclarePaneSize {
                pane_target,
                columns,
                rows,
                ..
            } => connection
                .declare_pane_size(Some(&pane_target), columns, rows)
                .ok()
                .map(|(_id, frame)| frame),
            WriterCommand::Page {
                stream,
                pane_target,
                first,
                max_rows,
            } => {
                let mut params = Map::new();
                params.insert("target".to_owned(), Value::String(pane_target));
                params.insert("epoch".to_owned(), Value::Number(first.epoch.into()));
                params.insert("offset".to_owned(), Value::Number(first.offset.into()));
                params.insert("rows".to_owned(), Value::Number(max_rows.into()));
                match connection.call("pane.page", params) {
                    Ok((id, frame)) => {
                        // Published before the frame is actually written (this module's
                        // own `PendingPages` doc): a reply racing in ahead of this insert
                        // would otherwise land on `drain` as an unrecognised id and be
                        // ignored, the same as a `tab.declare-size` reply - silently
                        // dropping the one call this task exists to make observable. The
                        // value inserted is this command's own `stream`
                        // (a-window-to-work-in/26) - the only way `drain` can later tell
                        // which pane's own reply this id belongs to.
                        context
                            .pending_pages
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .insert(id, stream);
                        Some(frame)
                    }
                    Err(error) => {
                        // Validation failed against this task's own well-formed request
                        // (never expected in practice - `pane_target`/`first`/`max_rows`
                        // are always well-formed values; the server's own out-of-range
                        // refusal is a different thing entirely, answered later as a
                        // `Response::Error` this same connection's `drain` turns into this
                        // event too) - still surfaced, never silently skipped: a `pane.
                        // page` caller must never read "nothing happened" as "no more
                        // rows" (this task's own brief). No id was ever minted
                        // (`Connection::call`'s own `validate(...)?` runs before `next_id`
                        // is touched), so `stream` is tagged straight from the command's
                        // own field, never through `pending_pages`.
                        let _ = context.events.unbounded_send(ClientEvent::Page {
                            stream,
                            result: Err(error),
                        });
                        None
                    }
                }
            }
            WriterCommand::Call {
                tag,
                method,
                params,
            } => match connection.call(&method, params) {
                Ok((id, frame)) => {
                    // Published before the frame is actually written, the same ordering
                    // `pending_pages`'s own doc already states for `pane.page`.
                    context
                        .pending_requests
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(id, PendingKind::Call(tag));
                    Some(frame)
                }
                Err(result) => {
                    // Validation failed against this task's own well-formed request (never
                    // expected in practice) - still surfaced, the same posture `pane.page`'s
                    // own validation failure already has, never silently dropped. No id was
                    // ever minted, so nothing goes into `pending_requests` for it.
                    let _ = context.events.unbounded_send(ClientEvent::CallReply {
                        tag,
                        result: Err(result),
                    });
                    None
                }
            },
            WriterCommand::Attach { tag, pane_target } => {
                match connection.attach(Some(&pane_target)) {
                    Ok((id, frame)) => {
                        context
                            .pending_requests
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .insert(id, PendingKind::Attach(tag));
                        Some(frame)
                    }
                    Err(error) => {
                        let _ = context.events.unbounded_send(ClientEvent::Attached {
                            tag,
                            result: Err(error),
                        });
                        None
                    }
                }
            }
            WriterCommand::Detach {
                tag,
                stream,
                pane_target,
            } => {
                // Here rather than in `Writer::detach`, so commands queued before it go out.
                context
                    .ended
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(stream);
                match connection.detach(Some(&pane_target)) {
                    Ok((id, frame)) => {
                        context
                            .pending_requests
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .insert(id, PendingKind::Detach { stream, tag });
                        Some(frame)
                    }
                    Err(error) => {
                        let _ = context.events.unbounded_send(ClientEvent::Detached {
                            tag,
                            stream,
                            result: Err(error),
                        });
                        None
                    }
                }
            }
            // Pure local bookkeeping (`a-window-to-work-in` task 29) - no frame is ever
            // built or sent for either; both fall straight through to the "nothing to
            // write" skip just below, every time.
            WriterCommand::OpenStream(stream) => {
                connection.open_stream(stream);
                None
            }
            WriterCommand::CloseStream(stream) => {
                connection.close_stream(stream);
                None
            }
        };
        let Some(frame) = frame else {
            // Two different reasons reach here with nothing to write, both already fully
            // handled above: a validation failure against this task's own well-formed
            // input (never expected in practice - `size::grid_size`'s own floor already
            // keeps a zero size from reaching here, and `send_data` only refuses a stream
            // this connection has not itself opened, which this one always has; `Call`/
            // `Attach`/`Detach`'s own refusal is already reported above too, before
            // reaching here), or `OpenStream`/`CloseStream` (`a-window-to-work-in` task
            // 29), which never build a frame at all by design - best-effort either way,
            // same as before this task's own writer thread existed: skip this one command,
            // keep serving the queue rather than treating either case as a dead connection.
            continue;
        };
        if handle.write_all(&frame).is_err() {
            report_disconnected(context.events, context.reported);
            return;
        }
    }
}

/// Sends `Disconnected` the first time either caller (`Writer::try_send`'s own full or
/// dead queue, or `write_loop`'s own failed write) calls this - the `swap` is what makes
/// "once" true across the two threads that can each call it, not merely documented.
fn report_disconnected(events: &UnboundedSender<ClientEvent>, reported: &Arc<AtomicBool>) {
    if !reported.swap(true, Ordering::SeqCst) {
        let _ = events.unbounded_send(ClientEvent::Disconnected);
    }
}

fn read_loop(
    mut stream: UnixStream,
    mut connection: Connection,
    sender: &UnboundedSender<ClientEvent>,
    pending_pages: &PendingPages,
    pending_requests: &PendingRequests,
) {
    let mut buf = [0_u8; 65536];
    loop {
        match wait_and_read(&mut stream, &mut buf) {
            Ok(0) => break,
            Ok(n) => connection.receive(&buf[..n]),
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
        if !drain(&mut connection, sender, pending_pages, pending_requests) {
            break;
        }
    }
    let _ = sender.unbounded_send(ClientEvent::Disconnected);
}

/// Reads what is there, waiting in `poll` until something is. On macOS a `shutdown` that comes
/// just as another thread begins a blocking `read` of a Unix socket can succeed and leave that
/// `read` asleep, until the other end closes: [`Client::stop`] would then never return. A
/// `poll` is not missed, and it returns only when `read` has something to give.
fn wait_and_read(stream: &mut UnixStream, buf: &mut [u8]) -> io::Result<usize> {
    let mut waiting = [PollFd::new(stream, PollFlags::IN)];
    poll(&mut waiting, None)?;
    stream.read(buf)
}

/// Drains every already-decoded frame before the next `read()` (TASK-1.117's plan §2: a
/// backlog collapses into however many events this batch actually needs, not one
/// `read()`/wake per frame). Returns `false` when the connection should stop - a
/// surprising frame, same as an I/O error above.
fn drain(
    connection: &mut Connection,
    sender: &UnboundedSender<ClientEvent>,
    pending_pages: &PendingPages,
    pending_requests: &PendingRequests,
) -> bool {
    while let Some(incoming) = connection.poll() {
        let (event_stream, update) = match incoming {
            Incoming::StreamControl { stream, payload } => {
                match serde_json::from_slice::<ScreenUpdate>(&payload) {
                    // TASK-1.129: the pane's own final update - its own event, not an
                    // ordinary `Update`, and not the protocol-level surprise that would
                    // stop this loop (`return false`, below): this is the stream's own
                    // last, expected frame, and `read_loop`'s own cleanup line sends
                    // `Disconnected` unconditionally once this loop breaks, which must
                    // never fire for this reason and race `main.rs`'s own handling of
                    // `Ended`. `close_stream` is this connection's own half of "closed on
                    // both sides" (decision-2 §3; doc-14, "The end of a pane, on its
                    // stream") - the server's own half already happened before this frame
                    // was ever sent. `stream` is tagged onto the event
                    // (a-window-to-work-in/26) so `window.rs` can tell which pane this is
                    // for once more than one shares the connection.
                    Ok(ScreenUpdate::Ended { reason }) => {
                        connection.close_stream(stream);
                        if sender
                            .unbounded_send(ClientEvent::Ended { stream, reason })
                            .is_err()
                        {
                            return false;
                        }
                        continue;
                    }
                    Ok(update) => (stream, update),
                    Err(_) => return false,
                }
            }
            // Two different requests' own replies land here, on the reader's own decode-
            // only `Connection`, and `Incoming::Reply` carries no method name to tell them
            // apart by (TASK-1.115's own review finding) - only the id each request's own
            // `connection.call` minted does, so `pending_pages` (this module's own doc) is
            // checked first. A `tab.declare-size` reply's id was never inserted there
            // (TASK-1.121's own writer thread still only fires and forgets it, `Writer`'s
            // own doc: "this app acts the same way whether it succeeds or not") and is
            // still ignored exactly as before; a `pane.page` reply's id was, and is now an
            // ordinary case - no longer the protocol-level surprise it would have been
            // before this task, when nothing on this connection ever called again.
            // `pending_pages` now maps the id to the stream that made it
            // (a-window-to-work-in/26), which is what `ClientEvent::Page` is tagged from.
            Incoming::Reply { id, response } => {
                if let Some(stream) = pending_pages
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&id)
                {
                    let page = match response {
                        Response::Ok(value) => match serde_json::from_value::<Page>(value) {
                            Ok(page) => Ok(page),
                            // The server's own reply to a call this task's own
                            // `pending_pages` tracked did not decode as a `Page` at all - a
                            // genuine protocol-level surprise (a version skew or a server
                            // bug), not the ordinary refusal `Response::Error` already
                            // carries below, so this is treated the same as any other frame
                            // this connection's own design does not expect: `drain` stops,
                            // `read_loop`'s own cleanup line reports `Disconnected`.
                            Err(_) => return false,
                        },
                        Response::Error(error) => Err(error),
                    };
                    if sender
                        .unbounded_send(ClientEvent::Page {
                            stream,
                            result: page,
                        })
                        .is_err()
                    {
                        return false;
                    }
                    continue;
                }
                // `a-window-to-work-in` task 29: `Call`/`Attach`/`Detach`'s own replies,
                // kept entirely separate from `pending_pages` above (`pane.page` stays on
                // its own path unconditionally, this task's own departure) - checked only
                // once a `pane.page` id is ruled out, the same "no id minted twice" reason
                // either map alone already relies on.
                let Some(pending) = pending_requests
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&id)
                else {
                    // Truly unrecognised - a `tab.declare-size` reply's id, never tracked
                    // anywhere (`Writer`'s own doc: "this app acts the same way whether it
                    // succeeds or not"), unchanged by this task.
                    continue;
                };
                match pending {
                    PendingKind::Call(tag) => {
                        let result = match response {
                            Response::Ok(value) => Ok(value),
                            Response::Error(error) => Err(error),
                        };
                        if sender
                            .unbounded_send(ClientEvent::CallReply { tag, result })
                            .is_err()
                        {
                            return false;
                        }
                    }
                    PendingKind::Attach(tag) => {
                        let result = match response {
                            Response::Ok(value) => {
                                match serde_json::from_value::<PaneAttached>(value) {
                                    // The reader's own side of the new stream opens *here*,
                                    // synchronously, inside this same `drain` call that decoded
                                    // the reply - never deferred to this event reaching the
                                    // window, since a frame for this stream can already be
                                    // queued immediately behind the reply, in the very same
                                    // `read()` (`startup.rs`'s own order, reply first then
                                    // `open_stream`, given to the reader thread for a pane
                                    // attached after start-up too - `a-window-to-work-in`
                                    // task 29's own reason for keeping this path separate from
                                    // the general one above).
                                    Ok(attached) => {
                                        connection.open_stream(attached.stream);
                                        Ok(attached)
                                    }
                                    // A genuine protocol-level surprise, the same posture
                                    // `pane.page`'s own decode failure above already has.
                                    Err(_) => return false,
                                }
                            }
                            Response::Error(error) => Err(error),
                        };
                        if sender
                            .unbounded_send(ClientEvent::Attached { tag, result })
                            .is_err()
                        {
                            return false;
                        }
                    }
                    PendingKind::Detach { stream, tag } => {
                        let result = match response {
                            // The reader's own side closes *here*, synchronously, only now
                            // that the reply actually confirms it - an update already in
                            // flight when the detach was requested is still legitimate and
                            // must still decode, which is why this side (unlike the
                            // writer's own `disarm`, already called at request time) waits
                            // for this reply rather than acting the moment the request was
                            // made.
                            Response::Ok(_) => {
                                connection.close_stream(stream);
                                Ok(())
                            }
                            // Left exactly as it was: never closed on a refusal this reader
                            // cannot itself resolve.
                            Response::Error(error) => Err(error),
                        };
                        if sender
                            .unbounded_send(ClientEvent::Detached {
                                tag,
                                stream,
                                result,
                            })
                            .is_err()
                        {
                            return false;
                        }
                    }
                }
                continue;
            }
            // `a-window-to-work-in` task 10: the one subscription `startup.rs`'s own
            // `attach_over` opens (no `for` filter - `ClientEvent::Tree`'s own doc on why)
            // delivers every one of this build's own described events for the shown
            // session here, `event.watch`'s own reply itself already consumed by
            // `attach_over` before this connection was ever handed to `Client`/`Writer`
            // (so no id for it is ever outstanding here, the same reason a `tab.declare-
            // size` reply is never looked for). `name` is already known to be one this
            // build's own compiled `Description` declares (`Connection::poll`'s own gate,
            // `wire/connection.rs`) - what is not known is whether *this* build's own
            // `TreeEvent` enum still agrees with that `Description` field for field (the
            // version-skew this task's own amendment names for `PaneRecord::name`, the same
            // risk one level up): a decode failure here is that disagreement, never a
            // reason to end the connection - skipped, the same tolerance `UnknownEvent`
            // gets just below, and the only one of the two that can actually happen while
            // this crate's own compiled sdk is internally consistent
            // (`tree_event.rs`'s own `every_variant_matches_the_fields_its_own_event_
            // declares` test).
            Incoming::Event { name, body } => {
                if let Ok(event) = TreeEvent::parse(&name, body)
                    && sender.unbounded_send(ClientEvent::Tree(event)).is_err()
                {
                    return false;
                }
                continue;
            }
            // An event by a name this build's own compiled `Description` does not declare
            // at all (an older client reading a newer server, doc-2 §7's own "a client may
            // know of methods this server does not have" - the same direction for an event
            // name as for a method) - R38's own list only ever grows, never shrinks, so
            // this is a newer-server/older-client skew, not a bug. Skipped, never fatal
            // (this task's own brief: "an event kind the app does not know must be skipped,
            // never fatal").
            Incoming::UnknownEvent { .. } => continue,
            // Still a protocol-level surprise this app's own design does not produce or
            // expect: no second attachment, no handshake replay, and a frame for a stream
            // this connection never opened stays exactly the hazard it always was (this
            // task's own brief) - only `Event`/`UnknownEvent`, above, are tolerated now.
            Incoming::Hello(_)
            | Incoming::Request { .. }
            | Incoming::Data { .. }
            | Incoming::UnknownStream { .. }
            | Incoming::Malformed(_) => return false,
        };
        if sender
            .unbounded_send(ClientEvent::Update {
                stream: event_stream,
                update,
            })
            .is_err()
        {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use futures::channel::mpsc::UnboundedReceiver;
    use serde_json::{Value, json};
    use steg_sdk::{
        Connection, Description, ErrorCode, Frame, Request, Response, ScreenUpdate, WireRole,
        encode_frame,
    };

    use super::*;

    fn description_with_no_methods() -> Description {
        Description {
            api_version: steg_sdk::Version { major: 1, minor: 0 },
            methods: Vec::new(),
            events: Vec::new(),
            errors: Vec::new(),
        }
    }

    fn encode_update(stream: u32, update: &ScreenUpdate) -> Vec<u8> {
        let payload = serde_json::to_vec(update).expect("ScreenUpdate always serialises");
        encode_frame(&Frame::control(stream, payload)).expect("fits the frame cap")
    }

    fn sample_update() -> ScreenUpdate {
        ScreenUpdate::Unchanged
    }

    /// A real, local, in-process socket pair, not a double (testing-rust.md: a real
    /// socket in one is cheap and is not a double) - one half stands in for the server.
    fn start_client() -> (UnixStream, Client, UnboundedReceiver<ClientEvent>) {
        let (server_side, app_side) = UnixStream::pair().expect("a socket pair");
        let shutdown_handle = app_side.try_clone().expect("clone the socket");
        let mut connection = Connection::new(WireRole::Client, description_with_no_methods());
        connection.open_stream(7);
        let (events, receiver) = futures::channel::mpsc::unbounded();
        let client = Client::start(
            app_side,
            connection,
            shutdown_handle,
            events,
            pending_pages(),
            pending_requests(),
            Vec::new(),
        );
        (server_side, client, receiver)
    }

    /// `JoinHandle::join` has no timeout, and neither does `.await`ing an `mpsc` receiver
    /// with nothing ever sent - so every test below that could hang if this task's own
    /// mechanism were broken instead runs the blocking call on its own thread and waits on
    /// a plain, timeout-capable `std::sync::mpsc` channel from the test's own thread: a
    /// broken mechanism fails the assertion, not the test process.
    fn bounded<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
        bounded_within(Duration::from_secs(2), f)
    }

    fn bounded_within<T: Send + 'static>(
        timeout: Duration,
        f: impl FnOnce() -> T + Send + 'static,
    ) -> T {
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let _ = sender.send(f());
        });
        receiver
            .recv_timeout(timeout)
            .expect("did not finish within the test's own bound")
    }

    #[test]
    fn a_control_frame_on_the_open_stream_arrives_as_an_update() {
        let (mut server_side, _client, mut receiver) = start_client();
        server_side
            .write_all(&encode_update(7, &sample_update()))
            .expect("write to the server side");

        let event =
            bounded(move || futures::executor::block_on(futures::StreamExt::next(&mut receiver)));
        assert!(matches!(
            event,
            Some(ClientEvent::Update {
                stream: 7,
                update: ScreenUpdate::Unchanged
            })
        ));
    }

    #[test]
    fn a_frame_on_a_stream_never_opened_ends_the_connection() {
        let (mut server_side, _client, mut receiver) = start_client();
        server_side
            .write_all(&encode_update(9, &sample_update()))
            .expect("write to the server side");

        let event =
            bounded(move || futures::executor::block_on(futures::StreamExt::next(&mut receiver)));
        assert!(matches!(event, Some(ClientEvent::Disconnected)));
    }

    // --- `a-window-to-work-in` task 10: event.watch's own events, decoded or skipped,
    // never fatal --------------------------------------------------------------------

    /// Like [`start_client`], but with this build's own full, real `Description`
    /// (`steg_sdk::description()`), rather than the event-less fixture `start_client`
    /// uses - needed by every test below, since `Connection::poll`'s own known/unknown
    /// split (`wire/connection.rs`) decides `Incoming::Event` vs `Incoming::UnknownEvent`
    /// by looking a name up in exactly this `Description`.
    fn start_client_with_full_description() -> (UnixStream, Client, UnboundedReceiver<ClientEvent>)
    {
        let (server_side, app_side) = UnixStream::pair().expect("a socket pair");
        let shutdown_handle = app_side.try_clone().expect("clone the socket");
        let connection = Connection::new(WireRole::Client, steg_sdk::description());
        let (events, receiver) = futures::channel::mpsc::unbounded();
        let client = Client::start(
            app_side,
            connection,
            shutdown_handle,
            events,
            pending_pages(),
            pending_requests(),
            Vec::new(),
        );
        (server_side, client, receiver)
    }

    fn encode_event(name: &str, body: Value) -> Vec<u8> {
        Connection::emit_event(name, body)
    }

    /// The task's own first criterion: a valid `TreeEvent` reaches `ClientEvent::Tree`,
    /// not the fatal "protocol-level surprise" path `Incoming::Event` used to share with
    /// `Hello`/`Request`/`UnknownStream`/`Malformed`.
    ///
    /// Negative control (posted on the pull request, not reproduced here - a real
    /// negative control changes the code under test): reverting `drain`'s own `Incoming::
    /// Event`/`Incoming::UnknownEvent` arms back into that one fatal group makes this
    /// test, and the one below it, both fail - the whole original grouping, not only
    /// `Event` alone, since a scratch edit that left `UnknownEvent` tolerant would still
    /// pass the test below for the wrong reason.
    #[test]
    fn a_known_event_reaches_client_event_tree_not_the_fatal_path() {
        let (mut server_side, _client, mut receiver) = start_client_with_full_description();
        let event = TreeEvent::PaneClosed {
            id: steg_sdk::PaneId::from_raw(1),
        };
        let (name, body) = event.to_wire();
        server_side
            .write_all(&encode_event(&name, body))
            .expect("write the event");

        let received =
            bounded(move || futures::executor::block_on(futures::StreamExt::next(&mut receiver)));
        assert!(
            matches!(received, Some(ClientEvent::Tree(ref got)) if *got == event),
            "expected ClientEvent::Tree carrying the same event, got {received:?}"
        );
    }

    /// The task's own second criterion: an event by a name this build's own `Description`
    /// does not declare is ignored, never fatal - proven by what follows it: a known event
    /// written right after still arrives as `ClientEvent::Tree`, rather than the
    /// connection having already ended on the made-up one.
    #[test]
    fn an_unrecognised_event_name_is_ignored_and_a_known_event_after_it_still_arrives() {
        let (mut server_side, _client, mut receiver) = start_client_with_full_description();
        server_side
            .write_all(&encode_event("made.up", json!({})))
            .expect("write the unrecognised event");
        let event = TreeEvent::PaneBell {
            pane: steg_sdk::PaneId::from_raw(1),
        };
        let (name, body) = event.to_wire();
        server_side
            .write_all(&encode_event(&name, body))
            .expect("write the known event");

        let received =
            bounded(move || futures::executor::block_on(futures::StreamExt::next(&mut receiver)));
        assert!(
            matches!(received, Some(ClientEvent::Tree(ref got)) if *got == event),
            "the unrecognised event must be skipped, not fatal - expected the known event \
             that followed it, got {received:?}"
        );
    }

    /// The one case neither the task's text nor the plan names directly: `Incoming::
    /// Event` only ever carries a name this build's own `Description` declares
    /// (`Connection::poll`'s own gate), so the only way `TreeEvent::parse` can still fail
    /// on it is a body that does not match that name's declared shape - a version skew
    /// between this build's own `Description` and its own `TreeEvent` enum (the same risk
    /// one level up from `PaneRecord::name`'s). Skipped the same way, never fatal, proven
    /// the same way as the unrecognised-name case above: a known-good event right after
    /// still arrives.
    #[test]
    fn a_known_events_malformed_body_is_skipped_and_a_known_event_after_it_still_arrives() {
        let (mut server_side, _client, mut receiver) = start_client_with_full_description();
        // `pane.closed`'s own declared shape always carries `id` - this body has none.
        server_side
            .write_all(&encode_event("pane.closed", json!({})))
            .expect("write the malformed event");
        let event = TreeEvent::PaneBell {
            pane: steg_sdk::PaneId::from_raw(1),
        };
        let (name, body) = event.to_wire();
        server_side
            .write_all(&encode_event(&name, body))
            .expect("write the known event");

        let received =
            bounded(move || futures::executor::block_on(futures::StreamExt::next(&mut receiver)));
        assert!(
            matches!(received, Some(ClientEvent::Tree(ref got)) if *got == event),
            "a known event's own malformed body must be skipped, not fatal - expected the \
             known event that followed it, got {received:?}"
        );
    }

    /// Review finding 2 on this task's own pull request (`startup.rs`'s own doc on
    /// `Client::start`'s `buffered_events` parameter): whatever `attach_over` already
    /// saw on the wire before handing the connection over is delivered first, in order,
    /// before anything the reader thread itself ever sends - proven here by starting the
    /// client with one buffered event already queued, then writing a second, distinct
    /// event onto the real socket only after `Client::start` has already returned, so
    /// the reader thread's own first send (if it raced ahead at all) could only ever come
    /// after the buffer was already enqueued.
    #[test]
    fn buffered_events_from_startup_arrive_before_anything_the_reader_sends() {
        let (mut server_side, app_side) = UnixStream::pair().expect("a socket pair");
        let shutdown_handle = app_side.try_clone().expect("clone the socket");
        let connection = Connection::new(WireRole::Client, steg_sdk::description());
        let (events, mut receiver) = futures::channel::mpsc::unbounded();
        let buffered = TreeEvent::PaneBell {
            pane: steg_sdk::PaneId::from_raw(1),
        };
        let _client = Client::start(
            app_side,
            connection,
            shutdown_handle,
            events,
            pending_pages(),
            pending_requests(),
            vec![ClientEvent::Tree(buffered.clone())],
        );

        let live = TreeEvent::PaneClosed {
            id: steg_sdk::PaneId::from_raw(2),
        };
        let (name, body) = live.to_wire();
        server_side
            .write_all(&encode_event(&name, body))
            .expect("write the live event, after Client::start already returned");

        let received = bounded(move || {
            futures::executor::block_on(async {
                let first = futures::StreamExt::next(&mut receiver).await;
                let second = futures::StreamExt::next(&mut receiver).await;
                (first, second)
            })
        });
        assert!(
            matches!(&received.0, Some(ClientEvent::Tree(event)) if *event == buffered),
            "expected the buffered event first, got {:?}",
            received.0
        );
        assert!(
            matches!(&received.1, Some(ClientEvent::Tree(event)) if *event == live),
            "expected the live event second, got {:?}",
            received.1
        );
    }

    // --- TASK-1.129: the pane ending, as its own client event ------------------------

    fn sample_ended(reason: EndReason) -> ScreenUpdate {
        ScreenUpdate::Ended { reason }
    }

    #[test]
    fn an_ended_update_arrives_as_its_own_client_event_not_update_or_disconnected() {
        let (mut server_side, _client, mut receiver) = start_client();
        server_side
            .write_all(&encode_update(
                7,
                &sample_ended(EndReason::ProgramExited { exit_code: 3 }),
            ))
            .expect("write to the server side");

        let event =
            bounded(move || futures::executor::block_on(futures::StreamExt::next(&mut receiver)));
        assert!(
            matches!(
                event,
                Some(ClientEvent::Ended {
                    stream: 7,
                    reason: EndReason::ProgramExited { exit_code: 3 }
                })
            ),
            "expected Ended, not Update or Disconnected: {event:?}"
        );
    }

    /// `drain`'s own `connection.close_stream(stream)` call (TASK-1.129; AC #2's "the
    /// client closes its own side of the stream") - proven here in isolation, at the
    /// `Connection`/`drain` level, by what happens if one more frame ever arrived on the
    /// same stream afterward: it decodes as a protocol surprise, not an ordinary update.
    /// In the real, wired-up app this is never actually reached - `main.rs`'s own `Ended`
    /// handler stops the receive task for good the moment it sees this event, so nothing
    /// is left to read a frame that follows it - this test exercises the lower-level
    /// mechanism on its own, not a path the running app ever takes.
    #[test]
    fn ended_closes_this_connections_own_side_so_a_later_frame_on_the_same_stream_is_unknown() {
        let (mut server_side, _client, mut receiver) = start_client();
        server_side
            .write_all(&encode_update(7, &sample_ended(EndReason::Closed)))
            .expect("write the Ended frame");
        server_side
            .write_all(&encode_update(7, &sample_update()))
            .expect("write a frame on the same stream, afterward");

        let (first, second) = bounded(move || {
            futures::executor::block_on(async {
                let first = futures::StreamExt::next(&mut receiver).await;
                let second = futures::StreamExt::next(&mut receiver).await;
                (first, second)
            })
        });
        assert!(
            matches!(
                first,
                Some(ClientEvent::Ended {
                    stream: 7,
                    reason: EndReason::Closed
                })
            ),
            "expected Ended first: {first:?}"
        );
        assert!(
            matches!(second, Some(ClientEvent::Disconnected)),
            "a frame on a stream this connection already closed its own side of must \
             decode as a protocol surprise, not an ordinary update: {second:?}"
        );
    }

    #[test]
    fn stop_unblocks_and_joins_the_reader_thread_within_the_tests_own_bound() {
        let (_server_side, mut client, _receiver) = start_client();
        // `Client::stop` itself calls `JoinHandle::join`, which has no timeout - `bounded`
        // is what keeps this test from hanging if `shutdown()` ever stopped unblocking
        // the reader's own `read()` (the mechanism this proves).
        bounded(move || client.stop());
    }

    /// Stopped at about the moment the reader begins to read, which is when macOS can lose the
    /// wake-up ([`wait_and_read`]). Before the reader waited in `poll`, a few in a hundred of
    /// these never ended. The bound is on each one, not on all of them: a busy machine takes
    /// longer over 2000 threads, and one that never ends is what this is about.
    #[test]
    fn stop_ends_a_reader_that_is_only_just_beginning_to_read() {
        const TURNS: usize = 2000;
        let (stopped, each_stopped) = mpsc::channel();
        thread::spawn(move || {
            for turn in 0..TURNS {
                let (_server_side, mut client, _receiver) = start_client();
                for _ in 0..turn % 200 * 20 {
                    std::hint::spin_loop();
                }
                client.stop();
                let _ = stopped.send(());
            }
        });
        for turn in 0..TURNS {
            each_stopped
                .recv_timeout(Duration::from_secs(2))
                .unwrap_or_else(|_| panic!("reader {turn} did not end when it was stopped"));
        }
    }

    // --- Writer (TASK-1.121 plan §6: "a real socket, no server, no window") -------------

    /// `server_side`'s own `Connection` must `open_stream` the same id too, mirroring what
    /// a real server's own per-connection bookkeeping does - `Connection::poll`'s own
    /// `open_streams` check is symmetric on both sides of the wire (`wire/connection.rs`),
    /// not something only a client needs.
    fn start_writer(
        stream: u32,
    ) -> (
        UnixStream,
        Connection,
        Writer,
        UnboundedReceiver<ClientEvent>,
    ) {
        let (server_side, app_side) = UnixStream::pair().expect("a socket pair");
        server_side
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set a read timeout");
        let mut writer_connection = Connection::new(WireRole::Client, steg_sdk::description());
        writer_connection.open_stream(stream);
        let (events, receiver) = futures::channel::mpsc::unbounded();
        let writer = Writer::new(
            app_side,
            writer_connection,
            events,
            pending_pages(),
            pending_requests(),
        );
        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(stream);
        (server_side, server_connection, writer, receiver)
    }

    fn read_one(server_side: &mut UnixStream, server_connection: &mut Connection) -> Incoming {
        loop {
            if let Some(incoming) = server_connection.poll() {
                return incoming;
            }
            let mut buf = [0_u8; 65536];
            let n = server_side
                .read(&mut buf)
                .expect("read what the writer wrote");
            assert_ne!(n, 0, "the writer's own handle closed with nothing to read");
            server_connection.receive(&buf[..n]);
        }
    }

    #[test]
    fn declare_size_writes_a_tab_declare_size_request_naming_the_tab_and_the_size() {
        let (mut server_side, mut server_connection, mut writer, _events) = start_writer(7);
        writer.declare_size(7, "sess/tab-1".to_owned(), 80, 24);

        let Incoming::Request { request, .. } = read_one(&mut server_side, &mut server_connection)
        else {
            panic!("expected a request, not something else decoded off the same bytes");
        };
        assert_eq!(request.method, "tab.declare-size");
        assert_eq!(
            request.params.get("target").and_then(Value::as_str),
            Some("sess/tab-1"),
        );
        assert_eq!(
            request.params.get("columns").and_then(Value::as_i64),
            Some(80)
        );
        assert_eq!(request.params.get("rows").and_then(Value::as_i64), Some(24));
    }

    #[test]
    fn send_input_writes_a_data_frame_on_the_attachments_own_stream_not_stream_0() {
        let (mut server_side, mut server_connection, mut writer, _events) = start_writer(7);
        writer.send_input(7, b"hello".to_vec());

        let Incoming::Data { stream, bytes } = read_one(&mut server_side, &mut server_connection)
        else {
            panic!("expected a data frame, not something else decoded off the same bytes");
        };
        assert_eq!(stream, 7);
        assert_eq!(bytes, b"hello");
    }

    #[test]
    fn input_and_declared_sizes_arrive_on_the_wire_in_the_order_the_ui_issued_them() {
        let (mut server_side, mut server_connection, mut writer, _events) = start_writer(7);
        writer.send_input(7, b"a".to_vec());
        writer.declare_size(7, "sess/tab-1".to_owned(), 80, 24);
        writer.send_input(7, b"b".to_vec());

        let first = read_one(&mut server_side, &mut server_connection);
        let second = read_one(&mut server_side, &mut server_connection);
        let third = read_one(&mut server_side, &mut server_connection);

        assert!(
            matches!(&first, Incoming::Data { bytes, .. } if bytes == b"a"),
            "expected the first input, got {first:?}"
        );
        assert!(
            matches!(&second, Incoming::Request { request, .. } if request.method == "tab.declare-size"),
            "expected the declared size between the two inputs, got {second:?}"
        );
        assert!(
            matches!(&third, Incoming::Data { bytes, .. } if bytes == b"b"),
            "expected the second input, got {third:?}"
        );
    }

    /// `Writer::disarm` (TASK-1.129, widened per-stream by a-window-to-work-in/26): the
    /// backstop `handle_client_event`'s own `Ended` arm uses instead of `Writer::stop`
    /// (that method's own doc has the full reasoning for why). Proves both halves of "a
    /// silent no-op" for the disarmed stream: nothing reaches the wire, and no
    /// `Disconnected` fires either (unlike a full queue or a dead socket, which both
    /// report the connection lost - `disarm` is not that). Unlike before
    /// a-window-to-work-in/26, the sender is not dropped and the writer thread does not
    /// quietly have nothing left to do - it stays alive, since another stream sharing this
    /// `Writer` may still have commands of its own; this one stream's commands are instead
    /// discarded in `write_loop`, after reaching the thread, which is why nothing still
    /// reaches the wire for it.
    #[test]
    fn writer_disarm_makes_every_later_send_a_silent_no_op_with_no_disconnected_either() {
        let (mut server_side, _server_connection, mut writer, mut events) = start_writer(7);
        server_side
            .set_read_timeout(Some(Duration::from_millis(200)))
            .expect("set a short read timeout");

        writer.disarm(7);
        writer.send_input(7, b"after disarm".to_vec());
        writer.declare_size(7, "sess/tab-1".to_owned(), 80, 24);

        let mut buf = [0_u8; 64];
        let read = server_side.read(&mut buf);
        assert!(
            matches!(
                read.as_ref(),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut
            ),
            "nothing should reach the wire after disarm: {read:?}"
        );

        // Polled, not checked once: the writer thread still needs a moment to notice its
        // own sender is gone and end - this gives it a real, bounded window to report
        // `Disconnected` if it ever wrongly did, rather than checking before it could.
        let deadline = Instant::now() + Duration::from_millis(200);
        let mut saw_event = None;
        while Instant::now() < deadline {
            if let Ok(event) = events.try_recv() {
                saw_event = Some(event);
                break;
            }
        }
        assert!(
            saw_event.is_none(),
            "no event, Disconnected included, should ever fire after disarm: {saw_event:?}"
        );
    }

    // --- a reply is actually observable on the connection (or isn't, silently) -----------
    //
    // What found TASK-1.117's own stop_startup bug (a connection shut down right after a
    // successful attach, before this task's own writer or reader ever touch it again) was
    // never that a request's own bytes were shaped wrong - they weren't; `declare_size`'s
    // own request above is correct either way. It was that nothing this task's own two
    // tests above check would ever have noticed the connection was already dead. These two
    // tests are what closes that gap at this level: one proves a reply really is
    // observable over the same real socket when the connection is alive (what the real
    // reader thread would eventually decode); the other proves the exact shape of the real
    // bug - once the connection is already shut down, declaring a size neither panics nor
    // reports a reply, and instead reaches the window as `ClientEvent::Disconnected`
    // (review finding 1's own requirement, superseding the plain "fire and forget, nothing
    // observable" shape these two tests were first written to prove).

    /// Like `start_writer`, but also returns a *separate* read handle on the same socket -
    /// standing in for the real reader thread's own handle (`Client::start`'s own `stream`
    /// parameter), which is who actually decodes a `tab.declare-size` reply in production.
    fn start_writer_with_reader_handle(
        stream: u32,
    ) -> (
        UnixStream,
        Connection,
        Writer,
        UnixStream,
        UnboundedReceiver<ClientEvent>,
    ) {
        let (server_side, app_side) = UnixStream::pair().expect("a socket pair");
        server_side
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set a read timeout");
        let app_read_side = app_side
            .try_clone()
            .expect("clone the app's own socket handle");
        app_read_side
            .set_read_timeout(Some(Duration::from_millis(500)))
            .expect("set a read timeout");
        let mut writer_connection = Connection::new(WireRole::Client, steg_sdk::description());
        writer_connection.open_stream(stream);
        let (events, receiver) = futures::channel::mpsc::unbounded();
        let writer = Writer::new(
            app_side,
            writer_connection,
            events,
            pending_pages(),
            pending_requests(),
        );
        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(stream);
        (
            server_side,
            server_connection,
            writer,
            app_read_side,
            receiver,
        )
    }

    /// Reads from `read_side` for up to half a second total, decoding with `connection` -
    /// `None` if nothing arrives in that bound (a dead connection, or a slow one; this
    /// test's own control only ever produces the former). A bounded, non-panicking read,
    /// unlike this file's other tests' own `.expect()` on every read - deliberately, since
    /// "nothing ever arrives" is this test's own passing case for the control below, not a
    /// broken test harness.
    fn try_read_reply(read_side: &mut UnixStream, connection: &mut Connection) -> Option<Incoming> {
        let deadline = Instant::now() + Duration::from_millis(500);
        loop {
            if let Some(incoming) = connection.poll() {
                return Some(incoming);
            }
            if Instant::now() >= deadline {
                return None;
            }
            let mut buf = [0_u8; 65536];
            match read_side.read(&mut buf) {
                Ok(0) | Err(_) => return None,
                Ok(n) => connection.receive(&buf[..n]),
            }
        }
    }

    #[test]
    fn declare_sizes_own_reply_is_observable_over_the_connection_when_it_is_alive() {
        let (mut server_side, mut server_connection, mut writer, mut app_read_side, _events) =
            start_writer_with_reader_handle(7);
        writer.declare_size(7, "sess/tab-1".to_owned(), 80, 24);

        let Incoming::Request { id, .. } = read_one(&mut server_side, &mut server_connection)
        else {
            panic!("expected a request, not something else decoded off the same bytes");
        };
        let reply_bytes = Connection::reply(id, Response::Ok(serde_json::Value::Null));
        server_side
            .write_all(&reply_bytes)
            .expect("write the reply");

        let mut reader_connection = Connection::new(WireRole::Client, steg_sdk::description());
        let reply = try_read_reply(&mut app_read_side, &mut reader_connection);
        assert!(
            matches!(reply, Some(Incoming::Reply { .. })),
            "a reply should be observable on a live connection, got {reply:?}",
        );
    }

    #[test]
    fn once_the_connection_is_already_shut_down_declare_size_reports_disconnected_and_no_reply_is_ever_seen()
     {
        let (_server_side, _server_connection, mut writer, mut app_read_side, mut events) =
            start_writer_with_reader_handle(7);
        // The exact shape of TASK-1.117's own bug: the connection is shut down (by
        // something upstream of this task's own code) before this task's own writer is
        // ever asked to do anything with it.
        app_read_side
            .shutdown(std::net::Shutdown::Both)
            .expect("shut the connection down, simulating the real bug");

        writer.declare_size(7, "sess/tab-1".to_owned(), 80, 24);

        // The writer thread's own write fails on the now-dead socket, which it reports as
        // `Disconnected` - review finding 1's own requirement, where this used to be
        // silent (the plain "fire and forget" shape the original two tests here proved).
        let event =
            bounded(move || futures::executor::block_on(futures::StreamExt::next(&mut events)));
        assert!(
            matches!(event, Some(ClientEvent::Disconnected)),
            "a write failure must be reported the same way a reader-side disconnect is, got {event:?}",
        );

        let mut reader_connection = Connection::new(WireRole::Client, steg_sdk::description());
        let reply = try_read_reply(&mut app_read_side, &mut reader_connection);
        assert!(
            reply.is_none(),
            "no reply should ever be observed on an already-shut-down connection, got {reply:?}",
        );
    }

    // --- review finding 1: no socket write on the UI thread ------------------------------

    /// A peer that holds the socket open but never reads from it again - the exact
    /// condition review finding 1 named. Returns the still-open peer handle too, since
    /// dropping it would make every further write fail with a plain broken-pipe error
    /// instead of genuinely filling the kernel's own socket buffer, which is what this
    /// test (and its own control) actually needs to exercise.
    fn writer_against_a_peer_that_never_reads(
        stream: u32,
    ) -> (UnixStream, Writer, UnboundedReceiver<ClientEvent>) {
        let (server_side, app_side) = UnixStream::pair().expect("a socket pair");
        let mut writer_connection = Connection::new(WireRole::Client, steg_sdk::description());
        writer_connection.open_stream(stream);
        let (events, receiver) = futures::channel::mpsc::unbounded();
        let writer = Writer::new(
            app_side,
            writer_connection,
            events,
            pending_pages(),
            pending_requests(),
        );
        (server_side, writer, receiver)
    }

    /// Comfortably past both the kernel's own 8 KiB default socket buffer (measured on
    /// this machine, `net.local.stream.sendspace`/`recvspace`, not assumed) and this
    /// task's own `WRITER_QUEUE_CAPACITY` - enough calls that the old, direct-write
    /// implementation is guaranteed to block on this exact test, not merely "probably".
    const PROMPT_RETURN_CALLS: usize = 8192 / 64 + WRITER_QUEUE_CAPACITY + 32;

    #[test]
    fn send_input_returns_promptly_even_when_the_peer_never_reads() {
        let (_server_side, mut writer, _events) = writer_against_a_peer_that_never_reads(7);
        let bytes = vec![b'x'; 64];

        let elapsed = bounded_within(Duration::from_secs(5), move || {
            let started = Instant::now();
            for _ in 0..PROMPT_RETURN_CALLS {
                writer.send_input(7, bytes.clone());
            }
            started.elapsed()
        });

        assert!(
            elapsed < Duration::from_millis(500),
            "send_input must never block on the socket itself, however many calls \
             the queue behind it has already dropped",
        );
    }

    #[test]
    fn once_the_queue_is_full_behind_a_stalled_peer_the_connection_is_treated_as_lost() {
        let (_server_side, mut writer, mut events) = writer_against_a_peer_that_never_reads(7);
        let bytes = vec![b'x'; 64];
        for _ in 0..PROMPT_RETURN_CALLS {
            writer.send_input(7, bytes.clone());
        }

        let event =
            bounded(move || futures::executor::block_on(futures::StreamExt::next(&mut events)));
        assert!(
            matches!(event, Some(ClientEvent::Disconnected)),
            "a queue that never drains must be reported the same way a dead connection \
             is, not silently dropped with no consequence at all, got {event:?}",
        );
    }

    #[test]
    fn a_full_queue_reports_disconnected_exactly_once_even_across_many_further_calls() {
        let (_server_side, mut writer, mut events) = writer_against_a_peer_that_never_reads(7);
        let bytes = vec![b'x'; 64];
        // Several times past the bound, so `try_send` fails on many further calls, not
        // just the one that first crosses it - the shape under test is "every failed
        // `try_send` reports", not merely "the first one does".
        for _ in 0..(PROMPT_RETURN_CALLS * 4) {
            writer.send_input(7, bytes.clone());
        }

        let count = bounded(move || {
            let mut count = 0;
            let deadline = Instant::now() + Duration::from_millis(500);
            while Instant::now() < deadline {
                if let Ok(ClientEvent::Disconnected) = events.try_recv() {
                    count += 1;
                }
            }
            count
        });
        assert_eq!(
            count, 1,
            "a full queue must report the connection lost exactly once, not once per \
             failed try_send",
        );
    }

    /// The same calls that lose the connection one by one
    /// (`a_full_queue_reports_disconnected_exactly_once_even_across_many_further_calls`).
    #[test]
    fn commands_gathered_together_take_one_place_in_the_queue_however_many_they_are() {
        let (_server_side, mut writer, mut events) = writer_against_a_peer_that_never_reads(7);
        writer.gather();
        for _ in 0..(PROMPT_RETURN_CALLS * 4) {
            writer.send_input(7, vec![b'x'; 64]);
        }
        writer.send_gathered();
        // The queue has room for every place but the one or two the gathered ones took.
        for _ in 0..(WRITER_QUEUE_CAPACITY - 2) {
            writer.send_input(7, vec![b'y']);
        }
        // `report_disconnected` runs in the call that finds the queue full.
        assert!(events.try_recv().is_err());
    }

    #[test]
    fn stop_joins_the_writer_within_its_bound_even_while_it_is_blocked_in_a_write() {
        let (_server_side, mut writer, _events) = writer_against_a_peer_that_never_reads(7);
        let bytes = vec![b'x'; 64];
        // Enough to guarantee the writer thread's own `write_all` is genuinely stuck
        // inside the kernel's own full socket buffer, not merely queued behind it -
        // `stop`'s own job is to unblock exactly this, not only an idle `recv()`.
        for _ in 0..PROMPT_RETURN_CALLS {
            writer.send_input(7, bytes.clone());
        }
        // `Writer::stop` itself calls `JoinHandle::join`, which has no timeout - `bounded`
        // is what keeps this test from hanging if `shutdown()` ever stopped unblocking a
        // writer thread stuck in its own `write_all` (the mechanism this proves).
        bounded(move || writer.stop());
    }

    // --- TASK-1.115: `pane.page`'s own reply, as its own `ClientEvent`, not a protocol-
    // level surprise, and not confused with `tab.declare-size`'s own (this task's own
    // review finding: `Incoming::Reply` carries no method name, only the id its own
    // request minted) ---------------------------------------------------------------------

    /// Like [`start_writer`], but with a *real* reader thread ([`Client::start`]) behind
    /// it too, sharing the one [`PendingPages`] `Writer::new` and `Client::start` each take
    /// a clone of - what a `pane.page` reply actually has to travel through to become a
    /// [`ClientEvent::Page`], not merely a raw frame [`try_read_reply`] decodes by hand:
    /// the ambiguity with `tab.declare-size`'s own reply only exists once both go through
    /// this same, real `drain`.
    fn start_writer_and_client(
        stream: u32,
    ) -> (
        UnixStream,
        Connection,
        Client,
        Writer,
        UnboundedReceiver<ClientEvent>,
    ) {
        let (server_side, app_side) = UnixStream::pair().expect("a socket pair");
        server_side
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set a read timeout");
        let reader_handle = app_side.try_clone().expect("clone for the reader");
        let shutdown_handle = app_side.try_clone().expect("clone for shutdown");

        let mut reader_connection = Connection::new(WireRole::Client, steg_sdk::description());
        reader_connection.open_stream(stream);
        let mut writer_connection = Connection::new(WireRole::Client, steg_sdk::description());
        writer_connection.open_stream(stream);

        let (events, receiver) = futures::channel::mpsc::unbounded();
        let pages = pending_pages();
        let requests = pending_requests();
        let client = Client::start(
            reader_handle,
            reader_connection,
            shutdown_handle,
            events.clone(),
            pages.clone(),
            requests.clone(),
            Vec::new(),
        );
        let writer = Writer::new(app_side, writer_connection, events, pages, requests);

        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(stream);
        (server_side, server_connection, client, writer, receiver)
    }

    /// Reads from `server_side` until a request decodes, the same bounded, non-panicking-
    /// on-a-transient-timeout shape `crates/server/tests/pane_page.rs`'s own `call_and_
    /// read_reply` uses - never a sleep, only a short read timeout re-tried against one
    /// overall deadline.
    fn read_request(
        server_side: &mut UnixStream,
        server_connection: &mut Connection,
        timeout: Duration,
    ) -> (u64, Request) {
        server_side
            .set_read_timeout(Some(Duration::from_millis(50)))
            .expect("set a short read timeout");
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(Incoming::Request { id, request }) = server_connection.poll() {
                return (id, request);
            }
            assert!(
                Instant::now() < deadline,
                "no request arrived within the bound"
            );
            let mut buf = [0_u8; 65536];
            match server_side.read(&mut buf) {
                Ok(0) => panic!("the writer's own handle closed with nothing to read"),
                Ok(n) => server_connection.receive(&buf[..n]),
                Err(err)
                    if err.kind() == std::io::ErrorKind::WouldBlock
                        || err.kind() == std::io::ErrorKind::TimedOut => {}
                Err(err) => panic!("read failed: {err}"),
            }
        }
    }

    /// Polls `events` for the next one, bounded - `UnboundedReceiver::try_recv` is
    /// synchronous (no executor needed), so this waits on the event itself, in a tight
    /// loop with no sleep, the same shape this file's own other `try_recv` polls already
    /// use (`a_full_queue_reports_disconnected_exactly_once_even_across_many_further_calls`,
    /// above).
    fn wait_for_event(
        events: &mut UnboundedReceiver<ClientEvent>,
        timeout: Duration,
    ) -> ClientEvent {
        let deadline = Instant::now() + timeout;
        loop {
            if let Ok(event) = events.try_recv() {
                return event;
            }
            assert!(
                Instant::now() < deadline,
                "no event arrived within the bound"
            );
        }
    }

    fn sample_page(rows: Vec<(RowId, steg_sdk::Row)>) -> Page {
        Page {
            wraps: Vec::new(),
            rows,
        }
    }

    fn sample_row(text: &str) -> steg_sdk::Row {
        vec![steg_sdk::Run {
            text: text.to_owned(),
            style: steg_sdk::CellStyle {
                fg: None,
                bg: None,
                bold: false,
                italic: false,
                faint: false,
                blink: false,
                inverse: false,
                invisible: false,
                strikethrough: false,
                overline: false,
                underline: steg_sdk::Underline::None,
                underline_colour: None,
                wide: steg_sdk::Wide::Narrow,
                link: false,
                fg_ansi: None,
                bg_ansi: None,
                underline_ansi: None,
            },
        }]
    }

    #[test]
    fn a_pane_page_replys_ok_value_decodes_into_a_successful_page_event() {
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_writer_and_client(7);

        writer.page(
            7,
            "sess/tab-1/pane-1".to_owned(),
            RowId {
                epoch: 0,
                offset: 0,
            },
            10,
        );

        let (id, request) = read_request(
            &mut server_side,
            &mut server_connection,
            Duration::from_secs(2),
        );
        assert_eq!(request.method, "pane.page");

        let reply_page = sample_page(vec![(
            RowId {
                epoch: 0,
                offset: 0,
            },
            sample_row("hello"),
        )]);
        let reply_bytes = Connection::reply(
            id,
            Response::Ok(serde_json::to_value(&reply_page).expect("Page always serialises")),
        );
        server_side
            .write_all(&reply_bytes)
            .expect("write the reply");

        let event = wait_for_event(&mut events, Duration::from_secs(2));
        let ClientEvent::Page {
            stream: 7,
            result: Ok(page),
        } = event
        else {
            panic!("expected a successful Page event on stream 7, got {event:?}");
        };
        assert_eq!(page, reply_page);
    }

    #[test]
    fn a_pane_page_calls_own_refusal_lands_as_a_page_event_carrying_the_error_never_a_panic_or_silence()
     {
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_writer_and_client(7);

        writer.page(
            7,
            "sess/tab-1/pane-1".to_owned(),
            RowId {
                epoch: 0,
                offset: 0,
            },
            steg_sdk::MAX_PAGE_ROWS + 1,
        );

        let (id, request) = read_request(
            &mut server_side,
            &mut server_connection,
            Duration::from_secs(2),
        );
        assert_eq!(request.method, "pane.page");

        let refusal = ApiError::new(ErrorCode::BadRequest, "rows must be between 1 and 128");
        let reply_bytes = Connection::reply(id, Response::Error(refusal.clone()));
        server_side
            .write_all(&reply_bytes)
            .expect("write the reply");

        let event = wait_for_event(&mut events, Duration::from_secs(2));
        let ClientEvent::Page {
            stream: 7,
            result: Err(error),
        } = event
        else {
            panic!(
                "expected a refused Page event on stream 7, not a panic and not silence: {event:?}"
            );
        };
        assert_eq!(error, refusal);
    }

    /// TASK-1.115's own review finding, proven directly: once a `pane.page` reply can
    /// legitimately arrive on this connection, a `tab.declare-size` reply sharing the same
    /// connection must still be told apart from it, by id (`PendingPages`'s own doc) - not
    /// surfaced as a spurious `ClientEvent::Page`, which every window resize (`window.rs`'s
    /// own `on_resize`) would otherwise produce the moment this task landed.
    #[test]
    fn a_tab_declare_sizes_reply_is_still_ignored_once_pane_page_shares_this_connection() {
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_writer_and_client(7);

        writer.declare_size(7, "sess/tab-1".to_owned(), 80, 24);

        let (id, request) = read_request(
            &mut server_side,
            &mut server_connection,
            Duration::from_secs(2),
        );
        assert_eq!(request.method, "tab.declare-size");
        let reply_bytes = Connection::reply(id, Response::Ok(serde_json::Value::Null));
        server_side
            .write_all(&reply_bytes)
            .expect("write the reply");

        // Polled, not checked once (the same shape `writer_disarm`'s own test above uses):
        // a real, bounded window for a wrongly-emitted event to show up in, rather than
        // checking before the reader thread could possibly have decoded the reply at all.
        let deadline = Instant::now() + Duration::from_millis(500);
        let mut saw_event = None;
        while Instant::now() < deadline {
            if let Ok(event) = events.try_recv() {
                saw_event = Some(event);
                break;
            }
        }
        assert!(
            saw_event.is_none(),
            "a tab.declare-size reply must still be silently ignored, never surfaced as a \
             ClientEvent of any kind, got {saw_event:?}",
        );
    }

    // --- a-window-to-work-in/26: one connection, safely shared by several streams --------

    /// Like [`start_writer_and_client`], opened on every stream in `streams` at once - what
    /// this task's own routing proof needs: a real `Writer` sharing one `PendingPages` with
    /// a real `Client`, so a `pane.page` reply's own stream tag actually comes from a real
    /// insert, not a raw frame built by hand.
    fn start_writer_and_client_on(
        streams: &[u32],
    ) -> (
        UnixStream,
        Connection,
        Client,
        Writer,
        UnboundedReceiver<ClientEvent>,
    ) {
        let (server_side, app_side) = UnixStream::pair().expect("a socket pair");
        server_side
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set a read timeout");
        let reader_handle = app_side.try_clone().expect("clone for the reader");
        let shutdown_handle = app_side.try_clone().expect("clone for shutdown");

        let mut reader_connection = Connection::new(WireRole::Client, steg_sdk::description());
        let mut writer_connection = Connection::new(WireRole::Client, steg_sdk::description());
        for &stream in streams {
            reader_connection.open_stream(stream);
            writer_connection.open_stream(stream);
        }

        let (events, receiver) = futures::channel::mpsc::unbounded();
        let pages = pending_pages();
        let requests = pending_requests();
        let client = Client::start(
            reader_handle,
            reader_connection,
            shutdown_handle,
            events.clone(),
            pages.clone(),
            requests.clone(),
            Vec::new(),
        );
        let writer = Writer::new(app_side, writer_connection, events, pages, requests);

        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        for &stream in streams {
            server_connection.open_stream(stream);
        }
        (server_side, server_connection, client, writer, receiver)
    }

    /// Collects exactly `count` events, bounded the same way this file's own `bounded`
    /// helper already is - a broken mechanism (one event never arriving) fails the
    /// assertion below, not the test process.
    fn collect_events(
        receiver: &mut UnboundedReceiver<ClientEvent>,
        count: usize,
    ) -> Vec<ClientEvent> {
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut collected = Vec::new();
        while collected.len() < count {
            if let Ok(event) = receiver.try_recv() {
                collected.push(event);
                continue;
            }
            assert!(
                Instant::now() < deadline,
                "only {} of {count} events arrived within the bound",
                collected.len()
            );
        }
        collected
    }

    /// task.md's own proof: three streams on one connection, a fake server sending
    /// deliberately out-of-order frames and replies - each received `ClientEvent` must
    /// carry the stream the real frame or reply was actually for, not the order it
    /// arrived in.
    #[test]
    fn clientevent_carries_the_stream_the_real_frame_or_reply_was_actually_for() {
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_writer_and_client_on(&[7, 8, 9]);

        // The real request whose id `PendingPages` records against stream 9, made first so
        // its own reply can be the first thing the fake server writes back - before either
        // `Update`, out of the order the three streams were opened in.
        writer.page(
            9,
            "sess/tab-1/pane-3".to_owned(),
            RowId {
                epoch: 0,
                offset: 0,
            },
            10,
        );
        let (id, request) = read_request(
            &mut server_side,
            &mut server_connection,
            Duration::from_secs(2),
        );
        assert_eq!(request.method, "pane.page");
        let reply_page = sample_page(vec![(
            RowId {
                epoch: 0,
                offset: 0,
            },
            sample_row("nine"),
        )]);
        let reply_bytes = Connection::reply(
            id,
            Response::Ok(serde_json::to_value(&reply_page).expect("Page always serialises")),
        );
        server_side
            .write_all(&reply_bytes)
            .expect("write the page reply");
        // Then an Update on 8, an Update on 7, and only then Ended on 7 - deliberately out
        // of order against both arrival and stream-number order, so a routing scheme that
        // read either of those instead of the event's own `stream` field would misroute.
        server_side
            .write_all(&encode_update(8, &sample_update()))
            .expect("write the update on stream 8");
        server_side
            .write_all(&encode_update(7, &sample_update()))
            .expect("write the update on stream 7");
        server_side
            .write_all(&encode_update(7, &sample_ended(EndReason::Closed)))
            .expect("write the ended frame on stream 7");

        let received = collect_events(&mut events, 4);

        assert!(
            matches!(
                &received[0],
                ClientEvent::Page {
                    stream: 9,
                    result: Ok(page)
                } if page == &reply_page
            ),
            "expected the page reply, tagged stream 9, first: {:?}",
            received[0]
        );
        assert!(
            matches!(&received[1], ClientEvent::Update { stream: 8, .. }),
            "expected the update tagged stream 8 second: {:?}",
            received[1]
        );
        assert!(
            matches!(&received[2], ClientEvent::Update { stream: 7, .. }),
            "expected the update tagged stream 7 third: {:?}",
            received[2]
        );
        assert!(
            matches!(&received[3], ClientEvent::Ended { stream: 7, .. }),
            "expected Ended tagged stream 7 last: {:?}",
            received[3]
        );

        // Negative control (task.md: "routes by arrival order instead of by the event's
        // own stream field"): the naive guess a routing scheme with no stream field to read
        // would have to make - the three streams in the ascending order they were opened,
        // 7 then 8 then 9 - is wrong for the very first event, which this sequence
        // deliberately answers with stream 9's own reply, not stream 7's. Deterministic:
        // about which field decided the routing, not timing.
        let naive_guess_for_the_first_event = 7_u32;
        let actual_stream_of_the_first_event = match &received[0] {
            ClientEvent::Page { stream, .. } => *stream,
            other @ (ClientEvent::Update { .. }
            | ClientEvent::Ended { .. }
            | ClientEvent::Tree(_)
            | ClientEvent::CallReply { .. }
            | ClientEvent::Attached { .. }
            | ClientEvent::Detached { .. }
            | ClientEvent::Disconnected) => {
                panic!("expected the page reply first, got {other:?}")
            }
        };
        assert_ne!(
            actual_stream_of_the_first_event, naive_guess_for_the_first_event,
            "routing by arrival/open order instead of by ClientEvent's own stream field \
             would wrongly assign the first event to stream 7 here - the real stream it \
             carries is 9, proving the field, not position, is what must decide routing",
        );
    }

    /// task.md's own proof: with commands queued for three panes, `disarm` one of the
    /// three - the fake server sees frames for the two that were not disarmed and nothing
    /// for the one that was, and no `Disconnected` fires for any of them (a disarmed
    /// stream's commands are discarded in `write_loop`, never treated as a dead
    /// connection).
    #[test]
    fn disarm_silences_only_its_own_stream_not_the_other_two_sharing_the_writer() {
        // No existing helper opens three streams on one `Writer` at once
        // (`writer_against_a_peer_that_never_reads` only opens the one this test's own
        // name says it needs), so this test builds its own.
        let (server_side, app_side) = UnixStream::pair().expect("a socket pair");
        let mut writer_connection = Connection::new(WireRole::Client, steg_sdk::description());
        for stream in [7_u32, 8, 9] {
            writer_connection.open_stream(stream);
        }
        let (events_sender, mut events) = futures::channel::mpsc::unbounded();
        let mut writer = Writer::new(
            app_side,
            writer_connection,
            events_sender,
            pending_pages(),
            pending_requests(),
        );
        let mut server_side = server_side;
        server_side
            .set_read_timeout(Some(Duration::from_millis(50)))
            .expect("set a short read timeout");

        writer.disarm(8);
        writer.send_input(7, b"seven".to_vec());
        writer.send_input(8, b"eight".to_vec());
        writer.send_input(9, b"nine".to_vec());

        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        for stream in [7_u32, 8, 9] {
            server_connection.open_stream(stream);
        }
        let deadline = Instant::now() + Duration::from_millis(500);
        let mut seen: HashMap<u32, Vec<u8>> = HashMap::new();
        while Instant::now() < deadline {
            if let Some(Incoming::Data { stream, bytes }) = server_connection.poll() {
                seen.insert(stream, bytes);
                continue;
            }
            let mut buf = [0_u8; 65536];
            match server_side.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => server_connection.receive(&buf[..n]),
                Err(ref err)
                    if matches!(
                        err.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) => {}
                Err(_) => break,
            }
        }

        assert_eq!(seen.get(&7), Some(&b"seven".to_vec()));
        assert_eq!(seen.get(&9), Some(&b"nine".to_vec()));
        assert!(
            !seen.contains_key(&8),
            "stream 8 was disarmed - its own input must never reach the wire, got {seen:?}"
        );

        let saw_disconnected = {
            let deadline = Instant::now() + Duration::from_millis(200);
            let mut saw = false;
            while Instant::now() < deadline {
                if let Ok(ClientEvent::Disconnected) = events.try_recv() {
                    saw = true;
                    break;
                }
            }
            saw
        };
        assert!(
            !saw_disconnected,
            "disarming one stream must never report the whole connection lost"
        );
    }

    /// task.md's own main write-side proof: three streams on one real `Writer`, shared
    /// across three real OS threads (through `Arc<Mutex<Writer>>` - each thread holds the
    /// lock only for the duration of one non-blocking `send_input` call, so this exercises
    /// genuine concurrent *enqueueing*, never three sequential calls happening to run from
    /// different threads one after another), each sending one frame sized past a single
    /// `write()` syscall. Asserts the fake server decodes exactly three whole,
    /// well-formed frames, each matching one sender's own bytes exactly, with no
    /// interleaving - the one writer thread `Writer::new` already starts, and the one
    /// encoding `Connection` it owns, are what make this sound regardless of how the lock
    /// happens to be contended.
    #[test]
    fn concurrent_writers_on_one_shared_writer_produce_three_whole_frames_with_no_interleaving() {
        const OVERSIZED_LEN: usize = 200_000;
        let (server_side, app_side) = UnixStream::pair().expect("a socket pair");
        let mut writer_connection = Connection::new(WireRole::Client, steg_sdk::description());
        for stream in [7_u32, 8, 9] {
            writer_connection.open_stream(stream);
        }
        let (events, _receiver) = futures::channel::mpsc::unbounded();
        let writer = Arc::new(Mutex::new(Writer::new(
            app_side,
            writer_connection,
            events,
            pending_pages(),
            pending_requests(),
        )));

        let payload_for = |stream: u32| vec![u8::try_from(stream).unwrap_or(0); OVERSIZED_LEN];

        let threads: Vec<_> = [7_u32, 8, 9]
            .into_iter()
            .map(|stream| {
                let writer = Arc::clone(&writer);
                let bytes = payload_for(stream);
                thread::spawn(move || {
                    writer
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .send_input(stream, bytes);
                })
            })
            .collect();
        for thread in threads {
            thread.join().expect("writer thread panicked");
        }

        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        for stream in [7_u32, 8, 9] {
            server_connection.open_stream(stream);
        }
        let mut server_side = server_side;
        server_side
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("set a read timeout");
        let mut by_stream: HashMap<u32, Vec<u8>> = HashMap::new();
        while by_stream.len() < 3 {
            if let Some(Incoming::Data { stream, bytes }) = server_connection.poll() {
                by_stream.insert(stream, bytes);
                continue;
            }
            let mut buf = [0_u8; 65536];
            let n = server_side
                .read(&mut buf)
                .expect("read what a writer wrote");
            assert_ne!(
                n, 0,
                "a writer's own handle closed with nothing left to read"
            );
            server_connection.receive(&buf[..n]);
        }

        for stream in [7_u32, 8, 9] {
            assert_eq!(
                by_stream.get(&stream),
                Some(&payload_for(stream)),
                "stream {stream}'s own frame must decode whole and byte-for-byte, with no \
                 interleaving from the other two",
            );
        }
    }

    /// task.md's own write-side finding, checked directly rather than assumed: several
    /// `Writer`s, each owning its own encoding `Connection` (the alternative design the
    /// task's own "Write side" section rejects), mint colliding `pane.page` request ids -
    /// every `Connection::next_id` starts at `1` (`wire/connection.rs:89,100`) with no
    /// coordination across instances, so this collides on each one's very first call,
    /// deterministically, not under contention or timing.
    #[test]
    fn three_independent_connections_each_mint_the_same_first_pane_page_request_id() {
        let mut connections = [
            Connection::new(WireRole::Client, steg_sdk::description()),
            Connection::new(WireRole::Client, steg_sdk::description()),
            Connection::new(WireRole::Client, steg_sdk::description()),
        ];
        let ids: Vec<u64> = connections
            .iter_mut()
            .enumerate()
            .map(|(i, connection)| {
                let stream = 7 + u32::try_from(i).expect("three streams, well under u32::MAX");
                connection.open_stream(stream);
                let mut params = Map::new();
                params.insert(
                    "target".to_owned(),
                    Value::String(format!("sess/tab-1/pane-{stream}")),
                );
                params.insert("epoch".to_owned(), Value::Number(0.into()));
                params.insert("offset".to_owned(), Value::Number(0.into()));
                params.insert("rows".to_owned(), Value::Number(10.into()));
                let (id, _frame) = connection
                    .call("pane.page", params)
                    .expect("a well-formed pane.page call always validates");
                id
            })
            .collect();

        assert_eq!(
            ids,
            vec![1, 1, 1],
            "three independent Connections, each minting its own pane.page request id with \
             no coordination, collide on the very first call each makes - proving several \
             Writers, each owning its own encoding Connection, is unsound by construction, \
             not merely risky under contention: {ids:?}",
        );
    }

    /// The other half of the same finding: `write_all` of a frame past the socket's buffer
    /// takes more than one `write()`, so writers with no shared thread or lock can have
    /// their pieces interleaved. The interleaving is made here by hand: left to real
    /// threads it happens only sometimes, and the control then fails for nothing.
    #[test]
    fn three_independent_connections_interleaved_writes_corrupt_the_wire() {
        const OVERSIZED_LEN: usize = 200_000;
        const PIECE: usize = 4096;
        let frames: Vec<Vec<u8>> = [7_u32, 8, 9]
            .into_iter()
            .map(|stream| {
                let mut connection = Connection::new(WireRole::Client, steg_sdk::description());
                connection.open_stream(stream);
                let bytes = vec![u8::try_from(stream).unwrap_or(0); OVERSIZED_LEN];
                connection
                    .send_data(stream, &bytes)
                    .expect("a data frame for an open stream")
            })
            .collect();

        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        for stream in [7_u32, 8, 9] {
            server_connection.open_stream(stream);
        }
        let mut pieces: Vec<_> = frames.iter().map(|frame| frame.chunks(PIECE)).collect();
        loop {
            let round: Vec<&[u8]> = pieces.iter_mut().filter_map(Iterator::next).collect();
            if round.is_empty() {
                break;
            }
            for piece in round {
                server_connection.receive(piece);
            }
        }

        let mut clean_frames: HashMap<u32, Vec<u8>> = HashMap::new();
        let mut malformed = false;
        while let Some(incoming) = server_connection.poll() {
            if let Incoming::Data { stream, bytes } = incoming {
                clean_frames.insert(stream, bytes);
            } else if matches!(incoming, Incoming::Malformed(_)) {
                malformed = true;
                break;
            }
        }

        let three_clean_frames_decoded = !malformed
            && [7_u32, 8, 9].into_iter().all(|stream| {
                clean_frames.get(&stream)
                    == Some(&vec![u8::try_from(stream).unwrap_or(0); OVERSIZED_LEN])
            });
        assert!(
            !three_clean_frames_decoded,
            "interleaved pieces of three frames must not decode as three clean frames",
        );
    }

    // --- `a-window-to-work-in` task 29: a general call, and a stream opened or closed at
    // run time - every test below is real frames through a real `Writer`/`Client` pair
    // over a real socket (`start_writer_and_client`, already this file's own pattern),
    // never a model of the wire, and every wait is bounded (`wait_for_event`/`read_request`
    // already are; a plain `server_side.read` below sets its own short timeout the same
    // way `read_request` does) -----------------------------------------------------------

    #[test]
    fn a_named_call_reaches_the_server_and_its_reply_carries_the_tag_back() {
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_writer_and_client(7);

        let mut params = Map::new();
        params.insert("target".to_owned(), json!("sess:1"));
        writer.call(42, "tab.show".to_owned(), params);

        let (id, request) = read_request(
            &mut server_side,
            &mut server_connection,
            Duration::from_secs(2),
        );
        assert_eq!(request.method, "tab.show");
        assert_eq!(request.params.get("target"), Some(&json!("sess:1")));

        let reply_value = json!({"id": "1", "current_pane": "00000001"});
        let reply_bytes = Connection::reply(id, Response::Ok(reply_value.clone()));
        server_side
            .write_all(&reply_bytes)
            .expect("write the reply");

        let event = wait_for_event(&mut events, Duration::from_secs(2));
        let ClientEvent::CallReply { tag, result } = event else {
            panic!("expected CallReply, got {event:?}");
        };
        assert_eq!(tag, 42, "expected the same tag the call was sent with");
        assert_eq!(result, Ok(reply_value));
    }

    #[test]
    fn a_pane_attach_made_after_start_up_opens_its_own_stream_on_both_connections() {
        // Stream 7 is the harness's own baseline, pre-opened on every connection
        // already - stream 9 is the one this test proves is opened by `Writer::attach`
        // alone, never pre-opened by anything.
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_writer_and_client(7);

        writer.attach(11, "sess:1.9".to_owned());

        let (id, request) = read_request(
            &mut server_side,
            &mut server_connection,
            Duration::from_secs(2),
        );
        assert_eq!(request.method, "pane.attach");

        let attached = PaneAttached {
            stream: 9,
            run: None,
            snapshot: steg_sdk::Screen {
                wraps: Vec::new(),
                rows: Vec::new(),
                cursor: steg_sdk::Cursor {
                    x: 0,
                    y: 0,
                    visible: true,
                    blinking: false,
                    blink_request: steg_sdk::BlinkRequest::NoRequest,
                    shape: steg_sdk::CursorShape::Block,
                },
                size: steg_sdk::Size::new(80, 24),
                mouse: None,
                bracketed_paste: false,
                application_cursor_keys: false,
                disambiguate_keys: false,
                alternate_screen: false,
                top_row: steg_sdk::RowId {
                    epoch: 0,
                    offset: 0,
                },
                oldest_row: steg_sdk::RowId {
                    epoch: 0,
                    offset: 0,
                },
            },
        };
        let reply_bytes = Connection::reply(
            id,
            Response::Ok(serde_json::to_value(&attached).expect("PaneAttached always serialises")),
        );
        server_side
            .write_all(&reply_bytes)
            .expect("write the reply");
        // The fake server's own half of a real attach: a real server already has the new
        // stream registered on its own accepting connection the moment it replies with
        // it - this harness's own `server_connection` needs the same, or decoding
        // anything the client later sends on stream 9 would fail on this test's own fake
        // server, never the production code this test is actually proving.
        server_connection.open_stream(9);

        let event = wait_for_event(&mut events, Duration::from_secs(2));
        let ClientEvent::Attached { tag, result } = event else {
            panic!("expected Attached, got {event:?}");
        };
        assert_eq!(tag, 11);
        let attached = result.expect("the attach succeeded");
        assert_eq!(attached.stream, 9);

        // The reader's own side: a real update frame for stream 9, sent only now that the
        // reply naming it has already been read - must decode as an ordinary `Update`,
        // never `UnknownStream` (which would report `Disconnected` instead, the exact
        // hazard this task's own text names).
        server_side
            .write_all(&encode_update(9, &sample_update()))
            .expect("write an update on the newly attached stream");
        let event = wait_for_event(&mut events, Duration::from_secs(2));
        assert!(
            matches!(event, ClientEvent::Update { stream: 9, .. }),
            "expected an ordinary Update on stream 9, got {event:?}"
        );

        // The writer's own side: `send_input` for stream 9 reaches the wire only once
        // `register_stream` has told the writer's own connection about it - proving the
        // two-step round trip this task's own text describes, not a reactive shortcut.
        writer.send_input(9, b"before registering".to_vec());
        server_side
            .set_read_timeout(Some(Duration::from_millis(200)))
            .expect("set a short read timeout");
        let mut buf = [0_u8; 64];
        let read_before = server_side.read(&mut buf);
        assert!(
            matches!(
                read_before.as_ref(),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut
            ),
            "nothing should reach the wire for stream 9 before it is registered on the \
             writer's own connection: {read_before:?}"
        );

        writer.register_stream(9);
        writer.send_input(9, b"after registering".to_vec());
        server_side
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set a read timeout");
        let mut buf = [0_u8; 65536];
        loop {
            if let Some(incoming) = server_connection.poll() {
                assert!(
                    matches!(&incoming, Incoming::Data { stream: 9, bytes } if bytes == b"after registering"),
                    "expected the registered stream's own input, got {incoming:?}"
                );
                break;
            }
            let n = server_side.read(&mut buf).expect("read the input");
            assert_ne!(n, 0, "the writer's own handle closed with nothing to read");
            server_connection.receive(&buf[..n]);
        }

        // `Writer::deregister_stream`'s own effect, independent of `disarm` (stream 9 was
        // never disarmed here - only detaching does that): once deregistered, the
        // writer's own `connection.send_data` refuses it locally (the stream is no
        // longer in that connection's own `open_streams`), so `write_loop` has no frame
        // to send at all - silently skipped, the same as any other local validation
        // failure, never reaching the wire.
        writer.deregister_stream(9);
        writer.send_input(9, b"after deregistering".to_vec());
        server_side
            .set_read_timeout(Some(Duration::from_millis(200)))
            .expect("set a short read timeout");
        let mut buf = [0_u8; 64];
        let read_after = server_side.read(&mut buf);
        assert!(
            matches!(
                read_after.as_ref(),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut
            ),
            "nothing should reach the wire for stream 9 once it is deregistered on the \
             writer's own connection: {read_after:?}"
        );
    }

    /// Negative control, same shape `a-window-to-work-in` task 26's own review already
    /// asked for at start-up: a stream never attached this way stays exactly the hazard
    /// it always was - proving this task does not quietly make every stream acceptable.
    #[test]
    fn a_stream_never_attached_this_way_still_decodes_as_unknown_stream() {
        let (mut server_side, _server_connection, _client, _writer, mut events) =
            start_writer_and_client(7);

        server_side
            .write_all(&encode_update(99, &sample_update()))
            .expect("write an update for a stream never opened");

        let event = wait_for_event(&mut events, Duration::from_secs(2));
        assert!(
            matches!(event, ClientEvent::Disconnected),
            "a frame for a stream this connection never opened must still end the \
             connection, got {event:?}"
        );
    }

    #[test]
    fn a_pane_detach_closes_its_own_stream_on_both_connections_once_its_reply_confirms() {
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_writer_and_client(7);

        writer.detach(21, 7, "sess:1.7".to_owned());

        let (id, request) = read_request(
            &mut server_side,
            &mut server_connection,
            Duration::from_secs(2),
        );
        assert_eq!(request.method, "pane.detach");

        let reply_bytes = Connection::reply(id, Response::Ok(Value::Null));
        server_side
            .write_all(&reply_bytes)
            .expect("write the reply");

        let event = wait_for_event(&mut events, Duration::from_secs(2));
        let ClientEvent::Detached {
            tag,
            stream: 7,
            result,
        } = event
        else {
            panic!("expected Detached, got {event:?}");
        };
        assert_eq!(tag, 21);
        result.expect("the detach succeeded");

        // The reader's own side has already closed, inside the same `drain` call that
        // decoded the reply above: a further frame for stream 7 now decodes as
        // `UnknownStream`, reported as `Disconnected` - proving `close_stream` really ran,
        // not merely that the event was emitted.
        server_side
            .write_all(&encode_update(7, &sample_update()))
            .expect("write an update on the just-detached stream");
        let event = wait_for_event(&mut events, Duration::from_secs(2));
        assert!(
            matches!(event, ClientEvent::Disconnected),
            "a frame on the stream just detached must decode as UnknownStream now, got \
             {event:?}"
        );
    }

    /// The earlier half of "nothing is written to a stream... after it is closing"
    /// (`a-window-to-work-in` task 29): the window stops writing once the detach is sent, not
    /// once the reply confirms it. Input and a declared size queued for the same stream, before the detach's own
    /// reply ever arrives, must reach neither the wire - only the detach request itself
    /// does.
    ///
    /// Negative control (posted on the pull request): removing the disarm from `write_loop`'s
    /// `Detach` arm makes this test fail, with the queued input reaching the wire.
    #[test]
    fn writes_queued_after_a_detach_never_reach_the_wire() {
        let (mut server_side, mut server_connection, _client, mut writer, _events) =
            start_writer_and_client(7);

        writer.detach(31, 7, "sess:1.7".to_owned());
        // Queued immediately after, deliberately before any reply could possibly have
        // arrived - the real race this test is named for.
        writer.send_input(7, b"too late".to_vec());
        writer.declare_pane_size(7, "sess:1.7".to_owned(), 80, 24);

        let (_id, request) = read_request(
            &mut server_side,
            &mut server_connection,
            Duration::from_secs(2),
        );
        assert_eq!(
            request.method, "pane.detach",
            "the detach request itself must still reach the wire"
        );

        // Nothing else ever does: a bounded read that finds nothing is this test's own
        // passing case, not a broken harness.
        server_side
            .set_read_timeout(Some(Duration::from_millis(300)))
            .expect("set a short read timeout");
        let mut buf = [0_u8; 65536];
        match server_side.read(&mut buf) {
            Ok(0) => {}
            Ok(n) => {
                server_connection.receive(&buf[..n]);
                let decoded = server_connection.poll();
                panic!(
                    "expected nothing further after the detach request, got {n} bytes \
                     decoding to {decoded:?}"
                );
            }
            Err(err) => assert!(
                err.kind() == std::io::ErrorKind::WouldBlock
                    || err.kind() == std::io::ErrorKind::TimedOut,
                "expected a plain timeout, got {err:?}"
            ),
        }
    }

    /// Runs `write_loop` itself over a queue filled beforehand, so the order is certain: what
    /// was queued before the detach is written, what was queued after it is not.
    #[test]
    fn what_was_queued_before_a_detach_is_written_and_what_came_after_is_not() {
        let (mut server_side, app_side) = UnixStream::pair().expect("a socket pair");
        let mut connection = Connection::new(WireRole::Client, steg_sdk::description());
        connection.open_stream(7);
        let (commands, queued) = std::sync::mpsc::sync_channel(8);
        for command in [
            WriterCommand::Input {
                stream: 7,
                bytes: b"before".to_vec(),
            },
            WriterCommand::Detach {
                tag: 1,
                stream: 7,
                pane_target: "sess:1.7".to_owned(),
            },
            WriterCommand::Input {
                stream: 7,
                bytes: b"after".to_vec(),
            },
        ] {
            commands.send(vec![command]).expect("room in the queue");
        }
        drop(commands);
        let (events, _events) = futures::channel::mpsc::unbounded();
        write_loop(
            app_side,
            connection,
            &queued,
            WriteLoopContext {
                events: &events,
                reported: &Arc::new(AtomicBool::new(false)),
                pending_pages: &pending_pages(),
                pending_requests: &pending_requests(),
                ended: &Arc::new(Mutex::new(HashSet::new())),
            },
        );

        let mut server = Connection::new(WireRole::Server, steg_sdk::description());
        server.open_stream(7);
        let mut bytes = Vec::new();
        server_side
            .read_to_end(&mut bytes)
            .expect("read all that was written");
        server.receive(&bytes);
        let mut seen = Vec::new();
        while let Some(incoming) = server.poll() {
            seen.push(match incoming {
                Incoming::Data { bytes, .. } => String::from_utf8_lossy(&bytes).into_owned(),
                Incoming::Request { request, .. } => request.method,
                other @ (Incoming::Hello(_)
                | Incoming::Reply { .. }
                | Incoming::Event { .. }
                | Incoming::UnknownEvent { .. }
                | Incoming::StreamControl { .. }
                | Incoming::UnknownStream { .. }
                | Incoming::Malformed(_)) => format!("{other:?}"),
            });
        }
        assert_eq!(seen, ["before", "pane.detach"]);
    }

    /// Review round 2's own finding on this task's pull request: a refused detach must not
    /// leave the two sides of the connection disagreeing forever. The reader's own side
    /// stays open (already correct, proven by the `Update` still decoding below); this is
    /// the writer's own half - [`Writer::rearm`] is the way back once the caller (not this
    /// crate) has seen the refusal and decided the stream is still live.
    #[test]
    fn a_detach_refused_with_an_error_lets_the_caller_rearm_the_writer_and_resume() {
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_writer_and_client(7);

        writer.detach(42, 7, "sess:1.7".to_owned());
        let (id, request) = read_request(
            &mut server_side,
            &mut server_connection,
            Duration::from_secs(2),
        );
        assert_eq!(request.method, "pane.detach");

        let refusal = ApiError::new(ErrorCode::BadRequest, "the pane is still attached");
        let reply_bytes = Connection::reply(id, Response::Error(refusal.clone()));
        server_side
            .write_all(&reply_bytes)
            .expect("write the refusal");

        let event = wait_for_event(&mut events, Duration::from_secs(2));
        let ClientEvent::Detached {
            tag,
            stream: 7,
            result: Err(error),
        } = event
        else {
            panic!("expected a refused Detached event on stream 7, got {event:?}");
        };
        assert_eq!(tag, 42);
        assert_eq!(error, refusal);

        // The reader's own side: unchanged by the refusal, exactly as `ClientEvent::
        // Detached`'s own doc says - an ordinary `Update` on stream 7 still decodes as one,
        // never `UnknownStream`.
        server_side
            .write_all(&encode_update(7, &sample_update()))
            .expect("write an update on the still-attached stream");
        let event = wait_for_event(&mut events, Duration::from_secs(2));
        assert!(
            matches!(event, ClientEvent::Update { stream: 7, .. }),
            "the reader's own side must still be open after a refused detach, got {event:?}"
        );

        // Control: before `rearm`, the writer is still disarmed from the original
        // request - input for stream 7 must not reach the wire yet.
        writer.send_input(7, b"before rearm".to_vec());
        server_side
            .set_read_timeout(Some(Duration::from_millis(200)))
            .expect("set a short read timeout");
        let mut buf = [0_u8; 64];
        assert!(
            matches!(
                server_side.read(&mut buf),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut
            ),
            "the writer must still be disarmed before rearm is called"
        );

        // The writer's own half: once the caller calls `rearm` (simulating what the
        // window does on seeing this `Err`), the same stream's own input reaches the wire
        // again.
        writer.rearm(7);
        writer.send_input(7, b"after rearm".to_vec());
        server_side
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set a read timeout");
        let mut buf = [0_u8; 65536];
        loop {
            if let Some(incoming) = server_connection.poll() {
                assert!(
                    matches!(&incoming, Incoming::Data { stream: 7, bytes } if bytes == b"after rearm"),
                    "expected the rearmed stream's own input, got {incoming:?}"
                );
                break;
            }
            let n = server_side.read(&mut buf).expect("read the input");
            assert_ne!(n, 0, "the writer's own handle closed with nothing to read");
            server_connection.receive(&buf[..n]);
        }
    }

    /// The other half of the same finding: a stream that has genuinely ended must stay
    /// disarmed even if a detach for it is refused afterwards - the caller's own
    /// obligation ([`ClientEvent::Detached`]'s own doc), proven here by never calling
    /// `rearm` at all once `Ended` has already fired, the same choice a correct caller
    /// makes.
    #[test]
    fn a_detach_refused_after_the_stream_has_ended_stays_disarmed() {
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_writer_and_client(7);

        writer.detach(77, 7, "sess:1.7".to_owned());
        let (id, request) = read_request(
            &mut server_side,
            &mut server_connection,
            Duration::from_secs(2),
        );
        assert_eq!(request.method, "pane.detach");

        // The stream ends for real while the detach is still outstanding - the race this
        // test is named for. A correct caller (window.rs) would disarm reactively on this
        // event the same way it already does for any other `Ended` (`a-window-to-work-in`
        // task 26); simulated directly here, since this test has no window.
        server_side
            .write_all(&encode_update(7, &sample_ended(EndReason::Closed)))
            .expect("write the ended frame on stream 7");
        let event = wait_for_event(&mut events, Duration::from_secs(2));
        assert!(
            matches!(event, ClientEvent::Ended { stream: 7, .. }),
            "expected Ended on stream 7, got {event:?}"
        );
        writer.disarm(7);

        // The detach's own refusal now arrives, racing behind the natural end.
        let reply_bytes = Connection::reply(
            id,
            Response::Error(ApiError::new(ErrorCode::BadRequest, "already gone")),
        );
        server_side
            .write_all(&reply_bytes)
            .expect("write the refusal");
        let event = wait_for_event(&mut events, Duration::from_secs(2));
        assert!(
            matches!(
                event,
                ClientEvent::Detached {
                    stream: 7,
                    result: Err(_),
                    ..
                }
            ),
            "expected a refused Detached event on stream 7, got {event:?}"
        );

        // A correct caller never calls `rearm` here - `stream` is no longer live, the
        // same fact an attachment's own book-keeping (`resolve_ended_stream` having
        // already removed it) would have told it. Nothing reaches the wire for stream 7,
        // ended or not refused or not.
        writer.send_input(7, b"never sent".to_vec());
        server_side
            .set_read_timeout(Some(Duration::from_millis(200)))
            .expect("set a short read timeout");
        let mut buf = [0_u8; 64];
        assert!(
            matches!(
                server_side.read(&mut buf),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut
            ),
            "an ended stream must stay disarmed regardless of a later detach refusal"
        );
    }

    /// Review round 2's own other finding: the attach refusal path was untested. Nothing
    /// opens on either side, the window is told - the symmetric case to the stream-never-
    /// attached negative control above, proven here directly from a refusal rather than
    /// from no attach at all.
    #[test]
    fn a_pane_attach_refused_opens_nothing_on_either_side() {
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_writer_and_client(7);

        writer.attach(9, "sess:1.9".to_owned());
        let (id, request) = read_request(
            &mut server_side,
            &mut server_connection,
            Duration::from_secs(2),
        );
        assert_eq!(request.method, "pane.attach");

        let refusal = ApiError::new(ErrorCode::NoSuchTarget, "no such pane");
        let reply_bytes = Connection::reply(id, Response::Error(refusal.clone()));
        server_side
            .write_all(&reply_bytes)
            .expect("write the refusal");

        let event = wait_for_event(&mut events, Duration::from_secs(2));
        let ClientEvent::Attached {
            tag,
            result: Err(error),
        } = event
        else {
            panic!("expected a refused Attached event, got {event:?}");
        };
        assert_eq!(tag, 9);
        assert_eq!(error, refusal);

        // Neither side ever opened anything for this attach - an arbitrary stream id this
        // attach would have been free to pick, never opened, still decodes as
        // `UnknownStream`/`Disconnected` on the reader's own side.
        server_side
            .write_all(&encode_update(50, &sample_update()))
            .expect("write an update on a stream this attach never opened");
        let event = wait_for_event(&mut events, Duration::from_secs(2));
        assert!(
            matches!(event, ClientEvent::Disconnected),
            "a refused attach must open nothing on the reader's own side, got {event:?}"
        );
    }
}
