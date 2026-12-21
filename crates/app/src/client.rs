//! The connection, once startup has handed it over: a dedicated thread blocks on the
//! socket and decodes with the sdk's own `Connection`; each update reaches the foreground
//! task over a channel it `.await`s - never polled (TASK-1.117's plan §1). A second,
//! dedicated thread owns the write half (review finding 1, `Writer` below): no socket
//! write ever happens on the UI thread, for input or for declared sizes alike.

use std::collections::HashSet;
use std::io::{self, Read, Write as _};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use futures::channel::mpsc::UnboundedSender;
use serde_json::{Map, Value};
use steg_sdk::{ApiError, Connection, EndReason, Incoming, Page, Response, RowId, ScreenUpdate};

/// What the reader thread, and now the writer thread too, hand the foreground task - one
/// shared channel, so either side reporting the connection lost reaches the window through
/// the exact same path (review finding 1: "a write error or disconnect on the writer
/// thread reaches the window the same way a reader-side disconnect does today").
#[derive(Debug)]
pub enum ClientEvent {
    Update(ScreenUpdate),
    /// The pane has ended (TASK-1.129; doc-14, "The end of a pane, on its stream") - its
    /// own, final `ScreenUpdate`, decoded by `drain` into its own event rather than folded
    /// into `Update`, since the window's own reaction (keep the last screen, show why, stop
    /// sending) is not an ordinary screen update. Never followed by `Disconnected` for this
    /// same attachment: `drain` closes this connection's own side of the stream the moment
    /// it decodes this (`Connection::close_stream`), and `crates/app/src/main.rs`'s own
    /// handler stops reading further events once it has this one.
    Ended(EndReason),
    /// A `pane.page` request's own reply (TASK-1.115's own app-side half): `Ok` with the
    /// page the server actually found, or `Err` with the refusal it answered instead (an
    /// out-of-range `epoch`/`offset`/`rows`, among others - `crates/sdk/src/description/
    /// methods/pane.rs`'s own doc on `pane.page`). Never a stand-in for "no more rows": a
    /// non-empty page can still be shorter than asked for while more exist, and only an
    /// empty one means scrollback is exhausted there - `Scrollback::apply_page`
    /// (`crates/app/src/scrollback.rs`) is what turns that distinction into what to ask
    /// for next, not this event.
    Page(Result<Page, ApiError>),
    /// The connection ended - a clean EOF, a write that failed, this task's own writer
    /// queue filling up behind a peer that never reads (`Writer`'s own module doc), or a
    /// frame this read-only app's own design does not expect at all: a genuine protocol-
    /// level surprise, not specially recovered from. A reply to a `tab.declare-size` or
    /// `pane.page` call this app's own writer thread made (TASK-1.121, TASK-1.115) is not
    /// one of those any more, now that this connection makes calls once attached - `drain`'s
    /// own handling of `Incoming::Reply`, below, is what tells a page reply apart from a
    /// declared size's own (which still has no event of its own at all, `Writer`'s own
    /// doc: "this app acts the same way whether it succeeds or not").
    Disconnected,
}

/// Ids a `pane.page` request has minted and is still waiting on its own reply for - shared
/// between [`Writer`]'s own write loop (inserts, before the frame for that request is
/// actually written, so the id is published before a reply naming it could possibly race
/// in) and the reader thread's own `drain` (checks and removes): the only way to tell a
/// `pane.page` reply apart from `tab.declare-size`'s own once both share this one
/// connection (this task's own review finding) - `Incoming::Reply` carries no method name,
/// only the id whichever request minted it.
pub(crate) type PendingPages = Arc<Mutex<HashSet<u64>>>;

/// A fresh, empty [`PendingPages`] - one per attachment, shared between [`Client::start`]
/// and [`Writer::new`] the same way `events` already is.
pub(crate) fn pending_pages() -> PendingPages {
    Arc::new(Mutex::new(HashSet::new()))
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
    /// shared [`PendingPages`] [`Writer::new`] also holds a clone of (its own doc).
    pub fn start(
        stream: UnixStream,
        connection: Connection,
        shutdown_handle: UnixStream,
        events: UnboundedSender<ClientEvent>,
        pending_pages: PendingPages,
    ) -> Self {
        let reader = thread::spawn(move || read_loop(stream, connection, &events, &pending_pages));
        Self {
            shutdown_handle,
            reader: Some(reader),
        }
    }

    /// Unblocks the reader thread's own `read()` (`shutdown()` on one fd of a socket ends
    /// a blocking `read()` on another fd of the same socket - standard POSIX behaviour)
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
    Input(Vec<u8>),
    DeclareSize {
        columns: u16,
        rows: u16,
    },
    /// A `pane.page` request (TASK-1.115's own app-side half): `first` names the starting
    /// row by its own absolute identity, `max_rows` how many to fetch from there -
    /// `write_loop`'s own job is turning this into the wire request, the same transport
    /// `Input`/`DeclareSize` already use.
    Page {
        first: RowId,
        max_rows: u16,
    },
}

/// How many commands the writer's own queue holds before a sender is told it is full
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
    commands: Option<SyncSender<WriterCommand>>,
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
}

impl Writer {
    /// `connection` must already have `stream` open (`Connection::open_stream`), mirroring
    /// what the reader's own `Connection` did with the same id - two independent sdk state
    /// objects representing the one logical attachment, seeded the same way. `tab_target`
    /// is `declare_size`'s own target; `pane_target` is `page`'s own (TASK-1.115's own
    /// app-side half: `pane.page` has no per-connection default to fall back on, unlike
    /// a CLI run inside a pane - `startup.rs`'s own `Attached::pane_target` doc has the
    /// full reasoning), so both are carried in rather than one standing in for the other.
    /// `events` is the shared sender [`Client::start`] also holds a clone of (module doc);
    /// `pending_pages` is the shared [`PendingPages`] [`Client::start`] also holds a clone
    /// of (its own doc).
    pub(crate) fn new(
        handle: UnixStream,
        connection: Connection,
        stream: u32,
        tab_target: String,
        pane_target: String,
        events: UnboundedSender<ClientEvent>,
        pending_pages: PendingPages,
    ) -> Self {
        let shutdown_handle = handle
            .try_clone()
            .expect("clone the write handle for Writer::stop");
        let (commands_tx, commands_rx) = sync_channel(WRITER_QUEUE_CAPACITY);
        let thread_events = events.clone();
        let reported = Arc::new(AtomicBool::new(false));
        let thread_reported = Arc::clone(&reported);
        let thread = thread::spawn(move || {
            let context = WriteLoopContext {
                events: &thread_events,
                reported: &thread_reported,
                pending_pages: &pending_pages,
            };
            write_loop(
                handle,
                connection,
                stream,
                tab_target,
                pane_target,
                &commands_rx,
                context,
            );
        });
        Self {
            commands: Some(commands_tx),
            thread: Some(thread),
            shutdown_handle,
            events,
            reported,
        }
    }

    /// Hands `bytes` to the writer thread as input on the attachment's own stream
    /// (TASK-1.121 plan §1/§3) - a non-blocking enqueue, never a socket write on this
    /// thread (review finding 1). If the queue is already full (the stalled-peer case
    /// `WRITER_QUEUE_CAPACITY`'s own doc names) or the writer thread has already ended,
    /// the connection is treated as lost: reported once, the same way a reader-side
    /// disconnect already is, never silently dropped with no consequence at all.
    pub(crate) fn send_input(&mut self, bytes: Vec<u8>) {
        self.try_send(WriterCommand::Input(bytes));
    }

    /// Hands `columns`/`rows` to the writer thread to declare for this attachment's own
    /// tab (TASK-1.121 plan §4) - the same non-blocking enqueue `send_input` uses, through
    /// the same single queue, which is what keeps the two in the order the UI issued them.
    pub(crate) fn declare_size(&mut self, columns: u16, rows: u16) {
        self.try_send(WriterCommand::DeclareSize { columns, rows });
    }

    /// Hands a `pane.page` request to the writer thread (TASK-1.115's own app-side half):
    /// the same non-blocking enqueue `send_input`/`declare_size` use, through the same
    /// single queue, so a page request never jumps ahead of input or a declared size the
    /// UI already issued first. `first` names the starting row by its own absolute
    /// identity; `max_rows` is how many to ask for (`steg_sdk::MAX_PAGE_ROWS` is the most
    /// the server will ever accept - enforced there, not here, the same "refused, not
    /// clamped" contract its own doc states).
    pub(crate) fn page(&mut self, first: RowId, max_rows: u16) {
        self.try_send(WriterCommand::Page { first, max_rows });
    }

    /// Makes every later `send_input`/`declare_size` call a silent no-op, with no
    /// `Disconnected` either - the backstop `crates/app/src/main.rs`'s own `Ended`
    /// handler uses (TASK-1.129), never [`Writer::stop`]. `stop` also shuts the socket
    /// down, "the identical POSIX guarantee" [`Client::stop`]'s own doc already states
    /// for the reader - and that socket is the *same* one the reader thread blocks its
    /// own `read()` on (`crates/app/src/startup.rs`'s own `Attached::write_handle`: "a
    /// clone of the connected socket"). Calling `stop` once a pane has ended would
    /// therefore also end the reader's own read with `Ok(0)`, producing a `Disconnected`
    /// right behind `Ended` that overwrites the window's own last screen and message with
    /// "disconnected" - found by an advisor review of this task's own plan, before any
    /// code existed, not by a test.
    ///
    /// Only drops the command sender - no `shutdown()`, no `join()`. `try_send`'s own
    /// `None` branch, just below, already makes every later send harmless; the writer
    /// thread itself ends on its own, the next time `write_loop`'s own `commands.recv()`
    /// sees the sender gone, and [`Writer::stop`] (called later, by `teardown`, on window
    /// close) still joins it then, same as always.
    pub(crate) fn disarm(&mut self) {
        self.commands = None;
    }

    fn try_send(&mut self, command: WriterCommand) {
        let Some(commands) = &self.commands else {
            return;
        };
        match commands.try_send(command) {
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

/// What `write_loop` needs beyond the socket, the connection and the two string targets
/// it already takes by value - bundled into one borrow so this task's own addition
/// (`pending_pages`) does not push the function's own argument count past clippy's
/// `too_many_arguments` threshold, the same reason `Writer`'s own fields are a struct and
/// not five more parameters to every method.
struct WriteLoopContext<'a> {
    events: &'a UnboundedSender<ClientEvent>,
    reported: &'a Arc<AtomicBool>,
    pending_pages: &'a PendingPages,
}

/// The writer thread's own body: blocks on `commands.recv()` (no polling, no timer) until
/// there is something to send, builds the frame for it, and writes it - ending the moment
/// either the channel closes (nothing further can ever arrive, module doc on
/// `Writer::stop`) or a write fails (the connection is gone; reported once, the same
/// `ClientEvent::Disconnected` path the reader thread already uses, and nothing further is
/// attempted on an already-dead socket).
fn write_loop(
    mut handle: UnixStream,
    mut connection: Connection,
    stream: u32,
    tab_target: String,
    pane_target: String,
    commands: &Receiver<WriterCommand>,
    context: WriteLoopContext<'_>,
) {
    while let Ok(command) = commands.recv() {
        let frame = match command {
            WriterCommand::Input(bytes) => connection.send_data(stream, &bytes).ok(),
            WriterCommand::DeclareSize { columns, rows } => connection
                .declare_size(Some(&tab_target), columns, rows)
                .ok()
                .map(|(_id, frame)| frame),
            WriterCommand::Page { first, max_rows } => {
                let mut params = Map::new();
                params.insert("target".to_owned(), Value::String(pane_target.clone()));
                params.insert("epoch".to_owned(), Value::Number(first.epoch.into()));
                params.insert("offset".to_owned(), Value::Number(first.offset.into()));
                params.insert("rows".to_owned(), Value::Number(max_rows.into()));
                match connection.call("pane.page", params) {
                    Ok((id, frame)) => {
                        // Published before the frame is actually written (this module's
                        // own `PendingPages` doc): a reply racing in ahead of this insert
                        // would otherwise land on `drain` as an unrecognised id and be
                        // ignored, the same as a `tab.declare-size` reply - silently
                        // dropping the one call this task exists to make observable.
                        context
                            .pending_pages
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .insert(id);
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
                        // rows" (this task's own brief).
                        let _ = context.events.unbounded_send(ClientEvent::Page(Err(error)));
                        None
                    }
                }
            }
        };
        let Some(frame) = frame else {
            // Validation failed against this task's own well-formed input (never expected
            // in practice - `size::grid_size`'s own floor already keeps a zero size from
            // reaching here, and `send_data` only refuses a stream this connection has not
            // itself opened, which this one always has) - best-effort, same as before this
            // task's own writer thread existed: skip this one command, keep serving the
            // queue rather than treating a validation bug as a dead connection. A `Page`
            // command's own refusal was already reported above, before reaching here.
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
) {
    let mut buf = [0_u8; 65536];
    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => connection.receive(&buf[..n]),
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
        if !drain(&mut connection, sender, pending_pages) {
            break;
        }
    }
    let _ = sender.unbounded_send(ClientEvent::Disconnected);
}

/// Drains every already-decoded frame before the next `read()` (TASK-1.117's plan §2: a
/// backlog collapses into however many events this batch actually needs, not one
/// `read()`/wake per frame). Returns `false` when the connection should stop - a
/// surprising frame, same as an I/O error above.
fn drain(
    connection: &mut Connection,
    sender: &UnboundedSender<ClientEvent>,
    pending_pages: &PendingPages,
) -> bool {
    while let Some(incoming) = connection.poll() {
        let update = match incoming {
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
                    // was ever sent.
                    Ok(ScreenUpdate::Ended { reason }) => {
                        connection.close_stream(stream);
                        if sender.unbounded_send(ClientEvent::Ended(reason)).is_err() {
                            return false;
                        }
                        continue;
                    }
                    Ok(update) => update,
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
            Incoming::Reply { id, response } => {
                let is_page_reply = pending_pages
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&id);
                if !is_page_reply {
                    continue;
                }
                let page = match response {
                    Response::Ok(value) => match serde_json::from_value::<Page>(value) {
                        Ok(page) => Ok(page),
                        // The server's own reply to a call this task's own `pending_pages`
                        // tracked did not decode as a `Page` at all - a genuine protocol-
                        // level surprise (a version skew or a server bug), not the ordinary
                        // refusal `Response::Error` already carries below, so this is
                        // treated the same as any other frame this connection's own design
                        // does not expect: `drain` stops, `read_loop`'s own cleanup line
                        // reports `Disconnected`.
                        Err(_) => return false,
                    },
                    Response::Error(error) => Err(error),
                };
                if sender.unbounded_send(ClientEvent::Page(page)).is_err() {
                    return false;
                }
                continue;
            }
            // Still a protocol-level surprise this app's own design does not produce or
            // expect: no event subscription, no second attachment, no handshake replay.
            Incoming::Hello(_)
            | Incoming::Request { .. }
            | Incoming::Event { .. }
            | Incoming::UnknownEvent { .. }
            | Incoming::Data { .. }
            | Incoming::UnknownStream { .. }
            | Incoming::Malformed(_) => return false,
        };
        if sender.unbounded_send(ClientEvent::Update(update)).is_err() {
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
    use serde_json::Value;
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
            Some(ClientEvent::Update(ScreenUpdate::Unchanged))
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
                Some(ClientEvent::Ended(EndReason::ProgramExited {
                    exit_code: 3
                }))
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
            matches!(first, Some(ClientEvent::Ended(EndReason::Closed))),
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
            stream,
            "sess/tab-1".to_owned(),
            "sess/tab-1/pane-1".to_owned(),
            events,
            pending_pages(),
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
        writer.declare_size(80, 24);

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
        writer.send_input(b"hello".to_vec());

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
        writer.send_input(b"a".to_vec());
        writer.declare_size(80, 24);
        writer.send_input(b"b".to_vec());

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

    /// `Writer::disarm` (TASK-1.129): the backstop `main.rs`'s own `Ended` handler uses
    /// instead of `Writer::stop` (that method's own doc has the full reasoning for why).
    /// Proves both halves of "a silent no-op": nothing reaches the wire, and no
    /// `Disconnected` fires either (unlike a full queue or a dead socket, which both
    /// report the connection lost - `disarm` is not that; the writer thread just quietly
    /// has nothing left to do).
    #[test]
    fn writer_disarm_makes_every_later_send_a_silent_no_op_with_no_disconnected_either() {
        let (mut server_side, _server_connection, mut writer, mut events) = start_writer(7);
        server_side
            .set_read_timeout(Some(Duration::from_millis(200)))
            .expect("set a short read timeout");

        writer.disarm();
        writer.send_input(b"after disarm".to_vec());
        writer.declare_size(80, 24);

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
            stream,
            "sess/tab-1".to_owned(),
            "sess/tab-1/pane-1".to_owned(),
            events,
            pending_pages(),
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
        writer.declare_size(80, 24);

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

        writer.declare_size(80, 24);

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
            stream,
            "sess/tab-1".to_owned(),
            "sess/tab-1/pane-1".to_owned(),
            events,
            pending_pages(),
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
                writer.send_input(bytes.clone());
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
            writer.send_input(bytes.clone());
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
            writer.send_input(bytes.clone());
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

    #[test]
    fn stop_joins_the_writer_within_its_bound_even_while_it_is_blocked_in_a_write() {
        let (_server_side, mut writer, _events) = writer_against_a_peer_that_never_reads(7);
        let bytes = vec![b'x'; 64];
        // Enough to guarantee the writer thread's own `write_all` is genuinely stuck
        // inside the kernel's own full socket buffer, not merely queued behind it -
        // `stop`'s own job is to unblock exactly this, not only an idle `recv()`.
        for _ in 0..PROMPT_RETURN_CALLS {
            writer.send_input(bytes.clone());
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
        let client = Client::start(
            reader_handle,
            reader_connection,
            shutdown_handle,
            events.clone(),
            pages.clone(),
        );
        let writer = Writer::new(
            app_side,
            writer_connection,
            stream,
            "sess/tab-1".to_owned(),
            "sess/tab-1/pane-1".to_owned(),
            events,
            pages,
        );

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
        Page { rows }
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
            },
        }]
    }

    #[test]
    fn a_pane_page_replys_ok_value_decodes_into_a_successful_page_event() {
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_writer_and_client(7);

        writer.page(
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
        let ClientEvent::Page(Ok(page)) = event else {
            panic!("expected a successful Page event, got {event:?}");
        };
        assert_eq!(page, reply_page);
    }

    #[test]
    fn a_pane_page_calls_own_refusal_lands_as_a_page_event_carrying_the_error_never_a_panic_or_silence()
     {
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_writer_and_client(7);

        writer.page(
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
        let ClientEvent::Page(Err(error)) = event else {
            panic!("expected a refused Page event, not a panic and not silence: {event:?}");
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

        writer.declare_size(80, 24);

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
}
