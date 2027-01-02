//! Connects to a server, finds or makes the labelled session, attaches to its first tab's
//! first pane, and hands the result back (TASK-1.117's plan §1/§3). Blocking, start to
//! finish - run on its own dedicated thread (`spawn`), never on gpui's own background
//! executor, whose own dispatcher backs a small, fixed pool (`BackgroundExecutor::num_cpus`)
//! this task's own real, multi-second `connect()` retry loop would otherwise occupy.
//!
//! **What is actually guaranteed (three review rounds on this one mechanism settled this;
//! read it before changing any of the three pieces below).**
//!
//! 1. Closing the window never blocks the main thread on this thread, in any phase.
//!    `AppWindow::teardown` never calls `.join()` on a startup thread that has not already
//!    sent its result - a thread this side cannot be sure of unblocking must not be joined
//!    on the main thread. It marks the thread cancelled (`interrupt`, below) and lets go of
//!    the `JoinHandle` without joining it; `apply_startup_result` is the only place that
//!    joins, and only once the startup thread's own oneshot has already resolved - at that
//!    point `sender.send(result)` has already run and the thread's closure has nothing left
//!    to do, so the join is bounded and effectively instant.
//! 2. The startup thread always ends on its own within a stated bound, whether or not the
//!    main thread is still watching. While still inside `connect()`'s own retry loop (sdk-
//!    owned, not this crate's), that bound is `ConnectOptions::connect_timeout`
//!    ([`CONNECT_TIMEOUT`]) - the one phase nothing here can shorten, since no socket exists
//!    yet to act on. From the moment `connect()` returns a socket, every blocking read
//!    carries [`READ_TIMEOUT`] (a timeout on a blocking read is a bound, not polling) -
//!    cleared again the moment a successful attach is claimed, since the reader thread this
//!    socket moves to next (`client.rs`) blocks without limit by design. A `teardown`'s own
//!    `interrupt` call may still end a blocked thread sooner, by shutting down the socket it
//!    finds published - but this is an acceleration only; correctness never depends on its
//!    timing, only the read timeout does.
//! 3. A successful attach never has its socket shut down, and never carries the startup read
//!    timeout onward. [`Slot`] is the sticky state a racing `interrupt` and `attach_over`'s
//!    own last step share one lock over, so this is decided atomically rather than by a
//!    single check that might be looking at the wrong moment - see `attach_over`'s own final
//!    claim for the exact race and which side wins it.
//!
//! The one place a precise, strict guarantee still matters (rather than "ends within a
//! bound") is requirement 3: a connection already handed over as attached must never be
//! undone by a `teardown` that merely arrived late. [`Slot`]'s claim-on-success exists for
//! exactly that; everything else - the two bounds above - tolerates an imprecise race, since
//! nothing worse than "takes up to the stated bound" can follow from it.

use std::env;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use futures::channel::oneshot;
use serde_json::{Map, Value, json};
use steg_sdk::{
    ClientKind, ConnectError, ConnectOptions, Connection, ErrorCode, Incoming, PaneAttached,
    PaneId, Response, SessionId, SessionRecord, SettingRecord, TabId, TabRecord, TreeEvent,
    WaitError, WireRole, connect, description, parse_server_hello, wait_for,
};

use crate::bar_setting::{self, BarPosition};
use crate::client::ClientEvent;
use crate::clipboard_setting::{self, ClipboardSetting};
use crate::font_setting::TerminalFont;
use crate::last_session;
use crate::option_key::{self, OptionKey};
use crate::scrollback_setting;
use crate::theme_colours::{self, TerminalThemes};
use crate::theme_setting::{self, ThemeSetting};
use crate::window::{CURSOR_ANIMATION, resolved_cursor_animation_enabled};

/// The label every session this app makes or finds carries (TASK-1.117's plan §"For the
/// engineer" point 5): plain, and distinguishable from anything a person or script makes
/// by hand. One label, one session, ever - `fix_up_session` is what keeps that true.
pub const SESSION_LABEL: &str = "steg-app";

/// Why [`run`] could not hand back a connected, attached session.
#[derive(Debug)]
pub enum StartupError {
    /// The binary to autostart could not be resolved at all (neither `STEG_BINARY` nor
    /// this process's own directory had one) - named here rather than guessed, since the
    /// sdk is explicit that a client supplies this (`crates/sdk/src/local_socket.rs`'s own
    /// doc on `ConnectOptions::binary`).
    NoBinary,
    /// Connecting to, or starting, the server failed.
    Connect(ConnectError),
    /// The handshake, or a call the startup sequence made, did not answer as this bare
    /// app's own design expects - a message for the "disconnected" placeholder, not a
    /// shell's own screen or any environment detail (never put either in a note - this
    /// message is shown in the window only).
    Protocol(String),
}

impl std::fmt::Display for StartupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoBinary => write!(
                f,
                "could not find the steg binary to start a server with (set STEG_BINARY)"
            ),
            Self::Connect(err) => write!(f, "{err}"),
            Self::Protocol(message) => write!(f, "{message}"),
        }
    }
}

/// What a successful startup hands the main thread: a connected stream, a `Connection`
/// past the handshake with every attached pane's own stream already open on it
/// (decision-2 §3's ordering rule; `a-window-to-work-in` task 26's own "one connection,
/// shared by every pane" shape, task 03's own job being the loop that fills it with more
/// than one), and the per-leaf results ([`PaneAttachment`]) that connection's attachments
/// began at.
pub struct Attached {
    pub stream: UnixStream,
    pub connection: Connection,
    pub shutdown_handle: UnixStream,
    /// A clone of the connected socket, for the writer's own `Connection` to write
    /// through directly - the same socket, a second handle (TASK-1.117's plan §1: "two
    /// `Connection` instances... writing directly over its own cloned handle").
    pub write_handle: UnixStream,
    /// `{session}:{tab}` - `tab.declare-size`'s own target (TASK-1.114 §2: declaring a
    /// size targets a tab, not any one pane in it), shared by every pane this attachment
    /// covers. `:`-joined, not `/` (`names-for-panes-nobody-named` R1, task 07: the
    /// slash form no longer exists at all).
    pub tab_target: String,
    /// The server's sessions, in its order, as they were before this window made one of its own.
    pub sessions: Vec<steg_sdk::SessionRecord>,
    /// The session this window shows: what it asks for the current tab and the list of tabs,
    /// and what a new tab's targets are built from.
    pub session_id: SessionId,
    /// The tab's own identifier, typed (`a-window-to-work-in` task 11) - `tab_target` is
    /// this same value already formatted for the wire, but a `TreeEvent`'s own fields
    /// (`TabFocused`/`PaneFocused`'s own `tab: TabId`) carry the typed id, never the
    /// string; reconciliation compares against this directly rather than parsing
    /// `tab_target` back apart (rust.md: "wrap ids in their own types").
    pub tab_id: TabId,
    /// The tab's own `current_pane` as of this attach (doc-14's tab row: `tab
    /// current_pane`) - `a-window-to-work-in` task 03's own "known interim state": which
    /// pane keyboard, mouse and IME input reach, read once here and never updated again
    /// until the reconciliation tasks (10-11) land (`task.md`'s own "Added 2026-12-21"
    /// paragraph).
    pub current_pane: PaneId,
    /// The tab's own layout tree as of this attach (R2, this intent's own spec) - what
    /// `window.rs`'s `layout::pane_rectangles` draws every pane's own rectangle from, and
    /// what orders them (`Layout::leaves`, doc-15 R112). Read once here, never updated
    /// again until the reconciliation tasks (10-11) land, the same interim limit
    /// `current_pane` states above.
    pub layout: steg_sdk::Layout,
    /// The pane the tab's record says fills it.
    pub zoomed: Option<PaneId>,
    /// One entry per leaf of the tab's layout, in [`steg_sdk::Layout::leaves`]'s own
    /// order (doc-15 R112) - never empty (doc-15 R94: a tab always has at least one
    /// pane).
    pub panes: Vec<PaneAttachment>,
    /// Whether `event.watch`'s own subscription is actually live on this connection
    /// (review finding 1 on this task's own pull request): `true` once a `Response::Ok`
    /// reply decoded as a `TreeSnapshot`, `false` if the server refused the subscription
    /// or its reply did not decode - either way best-effort, never fatal to the whole
    /// attach (this field is what records the outcome for the next task to read, since
    /// this one acts on no event regardless of which it is). A transport failure making
    /// the subscription itself is a different thing entirely and stays fatal, the same
    /// as every other call here - this field is only ever read once that already
    /// succeeded.
    pub watching: bool,
    /// Every pane of every session as that reply described it, for the captions of the first
    /// frame. Empty when `watching` is false.
    pub pane_records: Vec<steg_sdk::PaneRecord>,
    /// The server's `appearance` setting as it was after `event.watch`: a later change is among
    /// the events.
    pub theme_setting: ThemeSetting,
    /// The server's `bar-position` setting, read as `theme_setting` is. `None` from a server
    /// that does not have it.
    pub bar_position: Option<BarPosition>,
    /// The server's `cursor-animation` setting, read as `theme_setting` is.
    pub cursor_animation_enabled: bool,
    /// The server's `program-clipboard` setting. `None` when it did not say
    /// (`turn-off-programs-copying-to-the-clipboard` R7).
    pub program_clipboard: Option<ClipboardSetting>,
    /// The server's `option-key` setting, read as `theme_setting` is.
    pub option_key: OptionKey,
    /// The server's `scrollback-lines` setting. `None` when it did not say.
    pub scrollback_lines: Option<usize>,
    /// The server's font settings, read as `theme_setting` is. The first size declared is
    /// measured with them.
    pub terminal_font: TerminalFont,
    /// The two terminal themes the settings name, with the colours of any from a file, so that
    /// the first frame with a pane is drawn in them.
    pub(crate) terminal_themes: TerminalThemes,
    /// Every tree event this connection actually received while `attach_over`'s own
    /// remaining synchronous calls (`tab.list`, `pane.list`, `tab.show`, each
    /// `pane.attach`) were still running (review finding 2): decoded or skipped by the
    /// same rule `client.rs`'s own `drain` uses, in arrival order, never discarded -
    /// `Client::start` drains this, in order, before the reader thread's own first send,
    /// so nothing broadcast in this window is lost between subscribing and the reader
    /// taking over.
    pub pending_tree_events: Vec<ClientEvent>,
}

/// One leaf's own `pane.attach` result, typed from the start: `pane_id` is read directly
/// off [`steg_sdk::Layout::leaves`], never reconstructed by parsing a target string back
/// apart the way `window.rs`'s now-removed `pane_id_from_target` used to
/// (`a-window-to-work-in` task 03's own "Amended 2026-12-21 - the pane id").
pub struct PaneAttachment {
    pub pane_id: PaneId,
    /// The attachment's own stream id (`PaneAttached.stream`) - what the shared writer's
    /// own `Connection::send_data`/`Connection::open_stream` need for this pane
    /// (TASK-1.121 plan §3, widened to one-per-pane by task 26).
    pub stream_id: u32,
    pub snapshot: steg_sdk::Screen,
    /// Which run of its program that is ([`PaneAttached::run`]).
    pub run: Option<u64>,
    /// `{session}:{tab}.{pane}` - this pane's own target, and `pane.page`'s own
    /// (TASK-1.115's own app-side half): unlike `tab.declare-size`, `pane.page` has no
    /// per-connection default to fall back on here (`Context::from_hello` only ever
    /// fills one in for a client whose own hello carried `STEG_SESSION`/`TAB`/`PANE`,
    /// which this app's own hello never does, `Connection::send_hello`'s own call
    /// above). The target has to be named explicitly, carried forward from the same
    /// string this function already built to call `pane.attach` itself. `:`/`.`-joined,
    /// not `/` (`names-for-panes-nobody-named` R1, task 07).
    pub pane_target: String,
}

/// Resolves the binary `ConnectOptions::binary` autostarts (TASK-1.117's plan
/// §"For the engineer" point 2): `STEG_BINARY` first, then this process's own directory
/// joined with `steg` (the CLI/server's own binary name, `crates/steg/Cargo.toml`'s
/// package name) - both a dev build (`cargo run -p steg-app` lands beside `steg` in the
/// same `target/<profile>/`) and, later, a bundle's own layout can set the override.
fn resolve_binary() -> Result<PathBuf, StartupError> {
    if let Some(path) = env::var_os("STEG_BINARY") {
        return Ok(PathBuf::from(path));
    }
    let exe = env::current_exe().map_err(|_| StartupError::NoBinary)?;
    let candidate = exe
        .parent()
        .ok_or(StartupError::NoBinary)?
        .join(if cfg!(windows) { "steg.exe" } else { "steg" });
    if candidate.exists() {
        Ok(candidate)
    } else {
        Err(StartupError::NoBinary)
    }
}

/// The sticky state a racing `teardown` and [`attach_over`] share one lock over - see the
/// module doc for why a plain `Option<UnixStream>`, checked once, missed two races a single
/// check cannot tell apart.
pub(crate) enum Slot {
    /// Not yet connected, or connected but not yet published - `interrupt` finds this when
    /// it races in too early; replaced with [`Slot::Cancelled`] either way (module doc).
    Pending,
    /// Interruptible right now: a `try_clone()`'d handle of the live socket, published the
    /// moment `connect()` succeeds, before any blocking read follows it.
    Connected(UnixStream),
    /// Terminal: either `interrupt` has already run (and already shut down whatever
    /// `Connected` handle it found, if any), or `attach_over`'s own final claim already
    /// took the handle to report success. Nothing further to do either way.
    Cancelled,
}

/// What a concurrent `teardown` locks to interrupt a still-running [`run`] - see the
/// module doc.
pub type ShutdownSlot = Arc<Mutex<Slot>>;

/// What a racing `teardown` calls: the one lock-and-replace both races in the module doc
/// are decided by. Always leaves [`Slot::Cancelled`] behind, and shuts down whatever
/// handle it displaces if it was actually [`Slot::Connected`] - a no-op, otherwise, that
/// still leaves the sticky mark `attach_over`'s own checks rely on finding later.
pub fn interrupt(slot: &ShutdownSlot) {
    let mut guard = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if let Slot::Connected(handle) = std::mem::replace(&mut *guard, Slot::Cancelled) {
        let _ = handle.shutdown(std::net::Shutdown::Both);
    }
}

/// What a window opens onto.
pub struct Opening {
    /// The pane program a scenario chooses (R4) - empty is the login shell.
    pub program: Vec<String>,
    /// The record of the session shown last, read at the start and written as sessions are
    /// shown. `None` reads and writes none: a scenario and a test give that or a folder of
    /// their own, never the person's.
    pub last_session: Option<PathBuf>,
}

/// Starts the whole blocking sequence on its own dedicated thread and hands the result
/// back over a oneshot the caller `.await`s - never gpui's own background executor
/// (module doc). The third value is the [`ShutdownSlot`] a concurrent `teardown` locks to
/// interrupt a still-running startup (module doc). `program` is the pane program a
/// scenario chooses (R4, this intent's own spec) - empty keeps today's behaviour, the
/// login shell, unchanged (`find_or_make_session`'s own doc).
pub fn spawn(
    program: Vec<String>,
    last_session: Option<PathBuf>,
) -> (
    JoinHandle<()>,
    oneshot::Receiver<Result<Attached, StartupError>>,
    ShutdownSlot,
) {
    let shutdown_slot: ShutdownSlot = Arc::new(Mutex::new(Slot::Pending));
    let (sender, receiver) = oneshot::channel();
    let slot = Arc::clone(&shutdown_slot);
    let handle = thread::spawn(move || {
        let _ = sender.send(run(&slot, program, last_session.as_deref()));
    });
    (handle, receiver, shutdown_slot)
}

/// How long `connect()`'s own retry loop (sdk-owned, not this crate's) may run before
/// giving up - the one phase a closing window cannot shorten (module doc).
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// The bound every blocking read during [`attach_over`] carries, cleared again the moment
/// a successful attach is claimed (module doc, requirement 3: a success never carries a
/// timeout onward) - the real guarantee behind "the startup thread always ends on its own",
/// independent of whether a racing `interrupt` ever manages to shut the socket down sooner.
const READ_TIMEOUT: Duration = Duration::from_secs(10);

fn run(
    shutdown_slot: &ShutdownSlot,
    program: Vec<String>,
    record: Option<&Path>,
) -> Result<Attached, StartupError> {
    let binary = resolve_binary()?;
    let options = ConnectOptions {
        binary,
        socket_path: None,
        autostart: true,
        connect_timeout: CONNECT_TIMEOUT,
    };
    let stream = connect(&options).map_err(StartupError::Connect)?;
    let remembered = record.and_then(last_session::read);
    attach_over(stream, shutdown_slot, READ_TIMEOUT, &program, remembered)
}

/// Everything after `connect()` has a socket in hand: the handshake, finding or making the
/// session, resolving the pane, and attaching to it - split out from [`run`] so a test can
/// drive it directly over a real socket pair, with no real `connect()`/autostart involved
/// (module doc's own second finding: this is also where the slot-clearing race is decided).
/// `read_timeout` is a parameter (not always [`READ_TIMEOUT`]) so a test can use a short one
/// and stay fast rather than waiting out a production-sized bound. `program` is threaded
/// straight through to [`find_or_make_session`]'s own `session.new` call. `remembered` is the
/// lasting key of the session a window showed last (R17), which is taken when it is listed.
fn attach_over(
    stream: UnixStream,
    shutdown_slot: &ShutdownSlot,
    read_timeout: Duration,
    program: &[String],
    remembered: Option<u64>,
) -> Result<Attached, StartupError> {
    stream.set_read_timeout(Some(read_timeout)).map_err(|err| {
        StartupError::Protocol(format!("could not set the socket's read timeout: {err}"))
    })?;
    let shutdown_handle = stream
        .try_clone()
        .map_err(|err| StartupError::Protocol(format!("could not clone the socket: {err}")))?;
    // Published *before* the first blocking read that follows (module doc) - a `teardown`
    // racing this thread sees either `Pending` (still inside `connect()`, its own bounded
    // wait, or in the tiny gap before this very publish) or `Connected` (every read from
    // here on can be interrupted). Finding `Cancelled` here means `interrupt` already ran
    // too early for a handle to have existed yet to shut down - the module doc's "too
    // early" race - so this socket, which `interrupt` never got the chance to touch, must
    // be shut down here instead, and startup reported as failed rather than continuing
    // into reads nothing could interrupt a second time.
    let interrupt_handle = shutdown_handle
        .try_clone()
        .map_err(|err| StartupError::Protocol(format!("could not clone the socket: {err}")))?;
    let already_cancelled = {
        let mut guard = shutdown_slot.lock().unwrap_or_else(PoisonError::into_inner);
        match *guard {
            Slot::Cancelled => true,
            Slot::Pending | Slot::Connected(_) => {
                *guard = Slot::Connected(interrupt_handle);
                false
            }
        }
    };
    if already_cancelled {
        let _ = shutdown_handle.shutdown(std::net::Shutdown::Both);
        return Err(StartupError::Protocol(
            "the window closed while this connection was being set up".into(),
        ));
    }
    let mut stream = stream;
    // Review finding 2 on this task's own pull request: every tree event this connection
    // actually receives while the synchronous calls below are still running, collected
    // here in arrival order and handed to `Client::start` once this function returns
    // (`Attached::pending_tree_events`'s own doc) - threaded through every `block_until`/
    // `call` from here on, including the ones before any subscription exists (`hello`,
    // `session.list`, `find_or_make_session`), which can never actually push anything
    // into it, so the same signature is uniform across every call site in this function
    // rather than two different ones split at the one call that happens to subscribe.
    let mut pending_tree_events: Vec<ClientEvent> = Vec::new();

    let hello = Connection::send_hello("steg-app", ClientKind::App, None);
    write_all(&mut stream, &hello)?;
    let mut connection = Connection::new(WireRole::Client, description());
    let hello_reply = block_until(
        &mut stream,
        &mut connection,
        &mut pending_tree_events,
        Incoming::into_hello,
    )?;
    parse_server_hello(&hello_reply)
        .map_err(|err| StartupError::Protocol(format!("hello: {err}")))?;

    let mut sessions = ok_value(call(
        &mut stream,
        &mut connection,
        &mut pending_tree_events,
        "session.list",
        Map::new(),
    )?)?;
    // Unreadable, no session is taken for the one shown last.
    let listed: Vec<SessionRecord> = serde_json::from_value(sessions.clone()).unwrap_or_default();
    let last_shown = last_session::pick(remembered, &listed).map(|session| session.id.to_string());
    let mut session_id = match &last_shown {
        Some(id) => id.clone(),
        None => find_or_make_session(
            &mut stream,
            &mut connection,
            &mut pending_tree_events,
            &sessions,
            program,
        )?,
    };

    // `a-window-to-work-in` task 10: the one subscription this app ever opens, alongside
    // the other control requests above and below, before this connection is ever handed
    // to `Client`/`Writer` (`client.rs`'s own doc). Request ids still discriminate this
    // subscription's own reply from every other call's exactly (each mints its own id,
    // `call`/`block_until` match on it precisely) - but, corrected after review finding 2
    // on this task's own pull request, an earlier version of this comment overstated that
    // as "no event of this subscription's own can race either thread's own start": a tree
    // event broadcast while any call below is still running is not lost either way, not
    // because nothing can arrive here, but because `pending_tree_events` (this function's
    // own local, threaded through every `block_until`/`call` from here on) buffers
    // whatever does, in arrival order, for `Client::start` to drain before the reader
    // thread's own first send.
    //
    // **Departure from the task's own literal text, recorded on the pull request:**
    // subscribing with `--for` cannot narrow to the six event names task 11 will act on.
    // `Filter::name` (`crates/server/src/dispatch/event.rs`) is one `ValueKind::Choice`
    // value, never a list; the CLI only ever reads one with `get_one::<String>`
    // (`crates/steg/src/cli/params.rs:69`), and `validate` checks a `Choice` parameter
    // against exactly one string (`crates/sdk/src/description/request.rs:72`) - an array
    // would be refused before it ever reached the wire. So this subscribes with no `for`
    // at all, and with `all`, since the window's bar shows every session: every one of this
    // build's own described events reaches this connection (`Filter::matches`'s own `name_ok`, vacuously true when `self.name`
    // is `None`), a superset of the six, including `setting.changed` (broadcast to every
    // subscriber regardless of session, `event.watch`'s own doc) - `client.rs`'s own
    // `ClientEvent::Tree` doc has the consequences of that.
    //
    // **Best-effort, per review finding 1 on this task's own pull request:** before this
    // task the app never called `event.watch` at all, so a server too old for it, or any
    // reply shape this build's own `TreeSnapshot` cannot parse, could never have affected
    // startup. Failing the whole attach over either now - for a reply this function
    // immediately discards, and that nothing yet reads - would turn a session that used
    // to work into one that doesn't. Decided here: a refused subscription or an
    // undecodable reply leaves `watching` `false` and this function carries on exactly as
    // it would have attached before this task existed, without events; building the
    // request and writing it over the wire stay fatal on failure, same as every other
    // call here - a transport failure (the connection itself gone) is not what this
    // decision is about.
    let (watch_id, watch_bytes) = connection
        .watch(None, None, true)
        .map_err(|err| StartupError::Protocol(format!("event.watch: {err:?}")))?;
    write_all(&mut stream, &watch_bytes)?;
    let watch_response = block_until(
        &mut stream,
        &mut connection,
        &mut pending_tree_events,
        |incoming| incoming.into_reply_to(watch_id),
    )?;
    let snapshot = match watch_response {
        // Refused (an old server, or any future error): best-effort, not fatal.
        Response::Error(_) => None,
        // Only its panes are kept: the tabs are reconciled through `tab.list`. A decode failure here (a reply shape this build's own `TreeSnapshot` cannot
        // parse, not covered by `PaneRecord::name`'s own `#[serde(default)]` alone) is
        // the same best-effort outcome as a refusal, never a reason to fail the attach.
        Response::Ok(value) => serde_json::from_value::<steg_sdk::TreeSnapshot>(value).ok(),
    };
    let watching = snapshot.is_some();
    let pane_records = snapshot
        .into_iter()
        .flat_map(|tree| tree.sessions)
        .flat_map(|session| session.tabs)
        .flat_map(|tab| tab.panes)
        .collect();

    // The only read of settings at start: each is taken from this one reply by name, and one
    // that is not in it, or a refused call, counts as that setting's default.
    let settings = setting_records(&mut stream, &mut connection, &mut pending_tree_events)?;
    let value_of = |name: &str| {
        settings
            .iter()
            .find(|record| record.name == name)
            .map(|record| record.value.as_str())
    };
    let theme_setting = value_of(theme_setting::NAME)
        .map(ThemeSetting::from_wire)
        .unwrap_or_default();
    // No default: a server that does not say has no side bar to move to.
    let bar_position = value_of(bar_setting::NAME).map(BarPosition::from_wire);
    // A server that does not say is one that animates, as this app always has.
    let cursor_animation_enabled = value_of(CURSOR_ANIMATION)
        .and_then(|value| resolved_cursor_animation_enabled(CURSOR_ANIMATION, value))
        .unwrap_or(true);
    // No default: the window says "off" only when the server has.
    let program_clipboard = value_of(clipboard_setting::NAME).and_then(ClipboardSetting::from_wire);
    let option_key = value_of(option_key::NAME)
        .map(OptionKey::from_wire)
        .unwrap_or_default();
    // No default: the palette says a number only when the server has.
    let scrollback_lines =
        value_of(scrollback_setting::NAME).and_then(scrollback_setting::from_wire);
    let terminal_font = TerminalFont::from_records(&settings);
    let terminal_themes = TerminalThemes::at_start(
        value_of(theme_colours::LIGHT_NAME),
        value_of(theme_colours::DARK_NAME),
        |name| {
            let response = call(
                &mut stream,
                &mut connection,
                &mut pending_tree_events,
                "theme.show",
                params(&[("target", json!(name))]),
            )?;
            Ok::<_, StartupError>(match response {
                Response::Ok(value) => Ok(value),
                Response::Error(error) => Err(error),
            })
        },
    )?;

    let mut tabs = call(
        &mut stream,
        &mut connection,
        &mut pending_tree_events,
        "tab.list",
        params(&[("target", json!(session_id))]),
    )?;
    // The one shown last has ended since it was listed.
    if last_shown.is_some() && is_gone(&tabs) {
        if let Some(records) = sessions.as_array_mut() {
            records.retain(|record| {
                record.get("id").and_then(Value::as_str) != Some(session_id.as_str())
            });
        }
        session_id = find_or_make_session(
            &mut stream,
            &mut connection,
            &mut pending_tree_events,
            &sessions,
            program,
        )?;
        tabs = call(
            &mut stream,
            &mut connection,
            &mut pending_tree_events,
            "tab.list",
            params(&[("target", json!(session_id))]),
        )?;
    }
    let tabs = ok_value(tabs)?;
    let typed_session_id: SessionId = session_id
        .parse()
        .map_err(|err| StartupError::Protocol(format!("session id {session_id}: {err}")))?;
    let tab_id = choose_tab(&tabs, current_tab_of(&sessions, &session_id))?;

    let (tab_id, tab_record) = resolve_tab(
        &mut stream,
        &mut connection,
        &mut pending_tree_events,
        &session_id,
        tab_id,
    )?;
    // `:`-joined, not `/` (`names-for-panes-nobody-named` R1, task 07:
    // the slash form no longer exists at all).
    let tab_target = format!("{session_id}:{tab_id}");
    // The typed id `Attached::tab_id` carries (`a-window-to-work-in` task 11) - `tab_id`
    // itself is this function's own wire-text form (hex, already folded into
    // `tab_target` above), never the typed value a `TreeEvent`'s own fields carry;
    // `tab_record.id` is the one place this function already has the real type.
    let tab_record_id = tab_record.id;
    let current_pane = tab_record.current_pane;
    let layout = tab_record.layout;
    let zoomed = tab_record.zoomed;

    // `a-window-to-work-in` task 03's own "What to build": one `pane.attach` call per
    // leaf, in `Layout::leaves()`'s own order (doc-15 R112), over the one connection
    // `tab.list`'s own `Reply` above already decoded with - task 26's own "one
    // connection, many panes" shape is what makes opening more than one stream on it
    // here safe at all.
    let mut panes = Vec::new();
    for pane_id in layout.leaves() {
        let attach_target = format!("{tab_target}.{pane_id}");
        let (id, bytes) = connection
            .attach(Some(&attach_target))
            .map_err(|err| StartupError::Protocol(format!("pane.attach: {err:?}")))?;
        write_all(&mut stream, &bytes)?;
        let response = block_until(
            &mut stream,
            &mut connection,
            &mut pending_tree_events,
            |incoming| incoming.into_reply_to(id),
        )?;
        let attached_value = ok_value(response)?;
        let attached: PaneAttached = serde_json::from_value(attached_value)
            .map_err(|err| StartupError::Protocol(format!("pane.attach: {err}")))?;
        connection.open_stream(attached.stream);
        panes.push(PaneAttachment {
            pane_id,
            stream_id: attached.stream,
            snapshot: attached.snapshot,
            run: attached.run,
            pane_target: attach_target,
        });
    }
    let write_handle = stream
        .try_clone()
        .map_err(|err| StartupError::Protocol(format!("could not clone the socket: {err}")))?;

    // The "too late" decision point from the module doc: this is the last step before
    // declaring success, and the same lock `interrupt` uses to shut the connection down
    // guards it. Taking `Connected` back means this thread got here first - no concurrent
    // `teardown` has touched (or will touch) the socket, so the handle taken is simply
    // dropped, never shut down, and success is safe to report. Finding `Cancelled` instead
    // means `interrupt` already ran, under the same lock - its own `shutdown()` call has
    // therefore already completed by the time this side observes it - so this reports
    // failure instead of handing over a connection already known to be dead. `Pending`
    // cannot happen here: this function is the only writer, and it already moved the slot
    // to `Connected` (or returned early on `Cancelled`) before any of the reads above ran.
    let claimed = {
        let mut guard = shutdown_slot.lock().unwrap_or_else(PoisonError::into_inner);
        match std::mem::replace(&mut *guard, Slot::Cancelled) {
            Slot::Connected(handle) => {
                drop(handle);
                true
            }
            Slot::Pending | Slot::Cancelled => false,
        }
    };
    if !claimed {
        return Err(StartupError::Protocol(
            "the window closed while this connection was being set up".into(),
        ));
    }

    // Requirement 3's second half: a success never carries the startup read timeout
    // onward - the reader thread this socket moves to next (`client.rs`) blocks without
    // limit by design, and shares the same underlying socket (both are `try_clone()`'d
    // from it), so clearing it on either clears it for both; cleared on both anyway, not
    // relying on that alone.
    stream.set_read_timeout(None).map_err(|err| {
        StartupError::Protocol(format!("could not clear the socket's read timeout: {err}"))
    })?;
    shutdown_handle.set_read_timeout(None).map_err(|err| {
        StartupError::Protocol(format!("could not clear the socket's read timeout: {err}"))
    })?;

    Ok(Attached {
        stream,
        connection,
        shutdown_handle,
        write_handle,
        tab_target,
        // Unreadable, they are read again by the window's first re-read.
        sessions: serde_json::from_value(sessions).unwrap_or_default(),
        session_id: typed_session_id,
        tab_id: tab_record_id,
        current_pane,
        layout,
        zoomed,
        panes,
        watching,
        pane_records,
        theme_setting,
        bar_position,
        cursor_animation_enabled,
        program_clipboard,
        option_key,
        scrollback_lines,
        terminal_font,
        terminal_themes,
        pending_tree_events,
    })
}

/// Every setting the server remembers, or none from a server that refuses or answers otherwise.
fn setting_records(
    stream: &mut UnixStream,
    connection: &mut Connection,
    pending_tree_events: &mut Vec<ClientEvent>,
) -> Result<Vec<SettingRecord>, StartupError> {
    let response = call(
        stream,
        connection,
        pending_tree_events,
        "setting.list",
        Map::new(),
    )?;
    Ok(match response {
        Response::Ok(value) => serde_json::from_value(value).unwrap_or_default(),
        Response::Error(_) => Vec::new(),
    })
}

/// Whether the call's target is no longer there.
fn is_gone(response: &Response) -> bool {
    matches!(response, Response::Error(error) if error.code == ErrorCode::NoSuchTarget)
}

/// Finds a session labelled [`SESSION_LABEL`] (the server's own order, R6 - "take the
/// first" is as far as this bare app arbitrates), or makes one. `program` is a scenario's
/// own pane program (R4, this intent's own spec), as a plain argv - included in
/// `session.new`'s own `program` parameter only when non-empty, never as a present-but-
/// empty array: an empty array is itself a deliberate `Program::Command` with no arguments,
/// not "absent" (`crates/server/src/program_param.rs`'s own doc and tests), so leaving the
/// key out entirely is what keeps an empty `program` the login shell, unchanged.
fn find_or_make_session(
    stream: &mut UnixStream,
    connection: &mut Connection,
    pending_tree_events: &mut Vec<ClientEvent>,
    sessions: &Value,
    program: &[String],
) -> Result<String, StartupError> {
    let records = sessions
        .as_array()
        .ok_or_else(|| StartupError::Protocol("session.list: not an array".into()))?;
    let labelled = records
        .iter()
        .find(|record| record.get("label").and_then(Value::as_str) == Some(SESSION_LABEL));
    if let Some(record) = labelled {
        return record
            .get("id")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .ok_or_else(|| StartupError::Protocol("session.list: a record with no id".into()));
    }
    let mut new_session_params = params(&[("label", json!(SESSION_LABEL))]);
    if !program.is_empty() {
        new_session_params.insert("program".to_owned(), json!(program));
    }
    let created = ok_value(call(
        stream,
        connection,
        pending_tree_events,
        "session.new",
        new_session_params,
    )?)?;
    created
        .get("id")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| StartupError::Protocol("session.new: not {\"id\": ...}".into()))
}

/// Resolves the tab to attach to, within `session_id`'s own `tab_id`: that tab, whole, if
/// any of its panes is still running, or a fresh tab in the *same* session if every one of
/// its panes has already ended (TASK-1.117's plan §3 and §6, generalised from one pane to
/// several by `a-window-to-work-in` task 03).
///
/// **The ended-pane fallback, decided by the orchestrator standing in for the owner
/// (2026-12-21), accepted as this task's own proposal:** before this task, this function
/// (then `resolve_pane`) decided the *whole tab's* fate from `pane.list`'s own first
/// record alone - the one pane that could exist. `pane.list`'s own reply, targeted at a
/// tab, already carries every pane of that tab ("The panes of a tab",
/// `crates/sdk/src/description/methods/pane.rs:61`), not only the first; now that a tab
/// can hold several (this task attaches every leaf, not only one), the rule generalises to
/// "any leaf still running keeps the tab, attaching every leaf (an ended one draws its
/// frozen screen and its own end description, `AttachedState.ended`/`describe_end` -
/// already built, no new code needed for that part); every leaf ended falls back" - read
/// every record, not `first_record`'s own single entry, which is the one change from
/// before this task. This is the same rule as today's, generalised from one pane to many,
/// not a new one: "the tab's only program has ended" becomes "every one of the tab's
/// programs has ended."
///
/// Alternatives considered and rejected: deciding by the first leaf's own status alone
/// (order-dependent - a tab with its second and third panes still alive would be abandoned
/// solely because its first happened to exit first, and "first" is not even a stable
/// notion once a split can reorder); never falling back once a tab holds more than one
/// pane (an inconsistent special case with no basis in the intent - a tab every one of
/// whose panes has died is "nothing worth attaching to" regardless of how many it has);
/// abandoning the whole session rather than the one tab (bigger than what today's code
/// does, and `a-window-to-work-in.R23` - a session survives restart - is out of scope for
/// this task per the spec's own lineage table).
///
/// doc-15 R94 ("a tab has at least one pane... closing a tab's last pane closes the tab")
/// means `pane.list` targeted at a tab that still exists can never answer with zero
/// records - an empty reply here means the tab itself is gone (closed in the gap between
/// `tab.list` and this call), never "keep it, there is nothing to attach": reported as a
/// protocol error, the same way any other vanished target already is (`ok_value`'s own
/// `Response::Error` path, which `apply_startup_result` turns into `Phase::Disconnected`),
/// rather than silently falling back or silently attaching nothing.
fn resolve_tab(
    stream: &mut UnixStream,
    connection: &mut Connection,
    pending_tree_events: &mut Vec<ClientEvent>,
    session_id: &str,
    tab_id: String,
) -> Result<(String, TabRecord), StartupError> {
    // `:`-joined, not `/` (`names-for-panes-nobody-named` R1, task 07).
    let tab_target = format!("{session_id}:{tab_id}");
    let panes = ok_value(call(
        stream,
        connection,
        pending_tree_events,
        "pane.list",
        params(&[("target", json!(tab_target))]),
    )?)?;
    let records = panes
        .as_array()
        .ok_or_else(|| StartupError::Protocol("pane.list: not an array".into()))?;
    if records.is_empty() {
        return Err(StartupError::Protocol(
            "pane.list: no records at all for a tab that should always hold at least one \
             (doc-15 R94) - the tab is most likely gone"
                .into(),
        ));
    }
    let any_running = records
        .iter()
        .any(|pane| pane.get("program_status").and_then(Value::as_str) == Some("running"));

    let tab_id = if any_running {
        tab_id
    } else {
        // Every pane this tab holds has nothing live behind it (TASK-1.117's plan §3,
        // generalised above): a fresh tab in the *same* session, never a second session
        // under the same label.
        let new_tab = ok_value(call(
            stream,
            connection,
            pending_tree_events,
            "tab.new",
            params(&[("target", json!(session_id))]),
        )?)?;
        new_tab
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| StartupError::Protocol("tab.new: not {\"id\": ...}".into()))?
            .to_owned()
    };

    let tab_record_value = ok_value(call(
        stream,
        connection,
        pending_tree_events,
        "tab.show",
        params(&[("target", json!(format!("{session_id}:{tab_id}")))]),
    )?)?;
    let tab_record: TabRecord = serde_json::from_value(tab_record_value)
        .map_err(|err| StartupError::Protocol(format!("tab.show: {err}")))?;
    Ok((tab_id, tab_record))
}

/// The current tab `session.list` gave for `session_id`: none for a session made just now.
fn current_tab_of<'a>(sessions: &'a Value, session_id: &str) -> Option<&'a str> {
    sessions
        .as_array()?
        .iter()
        .find(|record| record.get("id").and_then(Value::as_str) == Some(session_id))?
        .get("current_tab")?
        .as_str()
}

/// The tab to attach to: the current one if `tabs` still lists it, else the first (a new
/// session, or a tab closed since `session.list` answered).
fn choose_tab(tabs: &Value, current: Option<&str>) -> Result<String, StartupError> {
    let listed = current.filter(|current| {
        tabs.as_array().is_some_and(|tabs| {
            tabs.iter()
                .any(|tab| tab.get("id").and_then(Value::as_str) == Some(*current))
        })
    });
    match listed {
        Some(id) => Ok(id.to_owned()),
        None => first_id(tabs, "tab.list"),
    }
}

fn first_id(records: &Value, method: &'static str) -> Result<String, StartupError> {
    first_record(records, method)?
        .get("id")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| StartupError::Protocol(format!("{method}: a record with no id")))
}

fn first_record<'a>(records: &'a Value, method: &'static str) -> Result<&'a Value, StartupError> {
    records
        .as_array()
        .and_then(|array| array.first())
        .ok_or_else(|| StartupError::Protocol(format!("{method}: no records at all")))
}

fn params(entries: &[(&str, Value)]) -> Map<String, Value> {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()))
        .collect()
}

fn ok_value(response: Response) -> Result<Value, StartupError> {
    match response {
        Response::Ok(value) => Ok(value),
        Response::Error(error) => Err(StartupError::Protocol(error.message)),
    }
}

fn write_all(stream: &mut UnixStream, bytes: &[u8]) -> Result<(), StartupError> {
    stream
        .write_all(bytes)
        .map_err(|err| StartupError::Protocol(format!("writing to the server: {err}")))
}

/// Validates and sends one call, then blocks until its own matching reply (by id) arrives.
/// Every other frame read along the way is handed to [`Connection::poll`] and otherwise
/// ignored, the same shape `crates/server/tests/attach.rs`'s own `call_and_read_reply`
/// already uses.
fn call(
    stream: &mut UnixStream,
    connection: &mut Connection,
    pending_tree_events: &mut Vec<ClientEvent>,
    method: &str,
    params: Map<String, Value>,
) -> Result<Response, StartupError> {
    let (id, bytes) = connection
        .call(method, params)
        .map_err(|err| StartupError::Protocol(format!("{method}: {err:?}")))?;
    write_all(stream, &bytes)?;
    block_until(stream, connection, pending_tree_events, |incoming| {
        incoming.into_reply_to(id)
    })
}

/// [`wait_for`] over `stream`, for the one call at a time this bare startup sequence
/// makes, with one exception, review finding 2 on `a-window-to-work-in` task 10's own
/// pull request: a tree event (`Incoming::Event`/`Incoming::UnknownEvent`) is never handed
/// to `want` at all, but either decoded into `pending_tree_events` (the same decode-or-skip
/// rule `client.rs`'s own `drain` applies to the exact same two variants, kept in step
/// with it by hand, not by sharing code: this module has no dependency on `client`'s own
/// `drain` and shouldn't gain one just to reuse four lines) or skipped.
fn block_until<T>(
    stream: &mut UnixStream,
    connection: &mut Connection,
    pending_tree_events: &mut Vec<ClientEvent>,
    mut want: impl FnMut(Incoming) -> Option<T>,
) -> Result<T, StartupError> {
    wait_for(
        |buf| stream.read(buf),
        connection,
        |incoming| match incoming {
            Incoming::Event { name, body } => {
                if let Ok(event) = TreeEvent::parse(&name, body) {
                    pending_tree_events.push(ClientEvent::Tree(event));
                }
                None
            }
            Incoming::UnknownEvent { .. } => None,
            other @ (Incoming::Hello(_)
            | Incoming::Request { .. }
            | Incoming::Reply { .. }
            | Incoming::StreamControl { .. }
            | Incoming::Data { .. }
            | Incoming::UnknownStream { .. }
            | Incoming::Malformed(_)) => want(other),
        },
    )
    .map_err(|err| {
        StartupError::Protocol(match err {
            WaitError::Malformed(message) => format!("malformed frame: {message}"),
            WaitError::Io(err) => format!("reading from the server: {err}"),
            WaitError::Closed => "the server closed the connection during startup".into(),
        })
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::DirBuilderExt;
    use std::process::{Child, Command, Stdio};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::time::Instant;

    use steg_ui::foundations::Appearance;

    use super::*;
    use crate::rename::Field;

    /// Short enough that every test using it stays fast, and long enough to leave a clear
    /// margin between "ended quickly, via the accelerator" and "waited the bound out".
    const TEST_READ_TIMEOUT: Duration = Duration::from_millis(300);

    /// `JoinHandle::join` has no timeout - every test below that could hang if this
    /// task's own mechanism were broken instead runs the blocking call on its own thread
    /// and waits on a plain, timeout-capable `std::sync::mpsc` channel from the test's own
    /// thread: a broken mechanism fails the assertion, not the test process (the same
    /// shape `client.rs`'s own tests already use).
    fn bounded<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let _ = sender.send(f());
        });
        receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("did not finish within the test's own bound")
    }

    /// The same bound as [`bounded`], for a thread already spawned (joining it is itself
    /// the blocking call with no timeout here).
    fn bounded_join<T: Send + 'static>(handle: JoinHandle<T>) -> T {
        bounded(move || handle.join().expect("the worker thread should not panic"))
    }

    /// A real `UnixStream::pair()` (testing-rust.md: a real socket in one is cheap and is
    /// not a double) with a read timeout on each half - `bounded`/`bounded_join` only
    /// bound the worker thread a test spawns; the test's own main thread, playing the
    /// server synchronously via [`answer_one`], has no such wrapper, so a future
    /// regression that makes the client send fewer or different requests than a test
    /// expects must not leave that thread blocked in `read()` forever instead.
    fn bounded_pair() -> (UnixStream, UnixStream) {
        let (a, b) = UnixStream::pair().expect("a socket pair");
        a.set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set a read timeout");
        b.set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set a read timeout");
        (a, b)
    }

    /// Reads one request off `server_side`, asserts its method, and replies with `value` -
    /// the fake-server half of a real `UnixStream::pair()` (testing-rust.md: a real socket
    /// in one is cheap and is not a double), the same shape `client.rs`'s own tests and
    /// `crates/server/tests/attach.rs` already use.
    fn answer_one(
        server_side: &mut UnixStream,
        server_connection: &mut Connection,
        method: &str,
        value: Value,
    ) {
        loop {
            match server_connection.poll() {
                Some(Incoming::Request { id, request }) => {
                    assert_eq!(request.method, method, "an unexpected method was called");
                    let bytes = Connection::reply(id, Response::Ok(value));
                    server_side.write_all(&bytes).expect("write the reply");
                    return;
                }
                Some(_) => continue,
                None => {
                    let mut buf = [0_u8; 65536];
                    let n = server_side.read(&mut buf).expect("read the request");
                    assert_ne!(
                        n, 0,
                        "the client side closed before sending the expected request"
                    );
                    server_connection.receive(&buf[..n]);
                }
            }
        }
    }

    /// The server's answer about its settings, which follows every `event.watch`.
    fn answer_setting(server_side: &mut UnixStream, server_connection: &mut Connection) {
        let records = setting_list(&[
            ("appearance", "system"),
            ("cursor-animation", "on"),
            ("program-clipboard", "on"),
            ("scrollback-lines", "10000"),
        ]);
        answer_one(server_side, server_connection, "setting.list", records);
    }

    fn setting_list(values: &[(&str, &str)]) -> Value {
        values
            .iter()
            .map(|(name, value)| json!({"name": name, "value": value, "default": value}))
            .collect()
    }

    /// The hello handshake's own server half - not a `Control` frame, so `answer_one`
    /// doesn't cover it. `Connection::accept_or_refuse` is the sdk's own server-side
    /// handshake logic (`wire/connection.rs`), the same one `crates/server` itself calls.
    fn answer_hello(server_side: &mut UnixStream, server_connection: &mut Connection) {
        loop {
            match server_connection.poll() {
                Some(Incoming::Hello(payload)) => {
                    let (_, bytes) = Connection::accept_or_refuse(
                        &payload,
                        "steg-test",
                        "1.0",
                        steg_sdk::ClientId::from_raw(1),
                        None,
                    );
                    server_side
                        .write_all(&bytes)
                        .expect("write the hello reply");
                    return;
                }
                Some(_) => continue,
                None => {
                    let mut buf = [0_u8; 65536];
                    let n = server_side.read(&mut buf).expect("read the hello");
                    assert_ne!(n, 0, "the client side closed before sending hello");
                    server_connection.receive(&buf[..n]);
                }
            }
        }
    }

    // --- find_or_make_session ------------------------------------------------------------

    #[test]
    fn a_labelled_session_is_returned_with_no_session_new_call() {
        let (client_side, _server_side) = UnixStream::pair().expect("a socket pair");
        let sessions = json!([{"id": "abc", "label": SESSION_LABEL}]);
        let result = bounded(move || {
            let mut stream = client_side;
            let mut connection = Connection::new(WireRole::Client, description());
            find_or_make_session(
                &mut stream,
                &mut connection,
                &mut Vec::new(),
                &sessions,
                &[],
            )
        });
        // `_server_side` was never written to or read from - the only way this bound is
        // met at all is if this path never made a call (dropped alongside `client_side`'s
        // own half, which would otherwise surface as a read/write error here instead).
        assert_eq!(result.expect("a labelled session is found"), "abc");
    }

    #[test]
    fn no_labelled_session_calls_session_new() {
        let (client_side, mut server_side) = bounded_pair();
        let sessions = json!([]);
        let worker = thread::spawn(move || {
            let mut stream = client_side;
            let mut connection = Connection::new(WireRole::Client, description());
            find_or_make_session(
                &mut stream,
                &mut connection,
                &mut Vec::new(),
                &sessions,
                &[],
            )
        });
        let mut server_connection = Connection::new(WireRole::Server, description());
        answer_one(
            &mut server_side,
            &mut server_connection,
            "session.new",
            json!({"id": "new-session"}),
        );
        let result = bounded_join(worker);
        assert_eq!(
            result.expect("session.new's own id is returned"),
            "new-session"
        );
    }

    /// Reads one request off `server_side`, asserts its method, and returns its own
    /// `params` without replying - `answer_one`'s own first half, duplicated here because
    /// this test needs the request's params, not only its method, before it answers.
    fn read_one_request(
        server_side: &mut UnixStream,
        server_connection: &mut Connection,
        method: &str,
    ) -> (u64, Map<String, Value>) {
        loop {
            match server_connection.poll() {
                Some(Incoming::Request { id, request }) => {
                    assert_eq!(request.method, method, "an unexpected method was called");
                    return (id, request.params);
                }
                Some(_) => continue,
                None => {
                    let mut buf = [0_u8; 65536];
                    let n = server_side.read(&mut buf).expect("read the request");
                    assert_ne!(
                        n, 0,
                        "the client side closed before sending the expected request"
                    );
                    server_connection.receive(&buf[..n]);
                }
            }
        }
    }

    /// R4 (this intent's own spec): a non-empty `program` reaches `session.new` as its own
    /// `program` argv parameter, the same shape `crates/server/src/program_param.rs`'s own
    /// `program_from_request` reads (present names `Program::Command`, never `$SHELL`).
    #[test]
    fn a_non_empty_program_reaches_session_new_as_its_own_argv() {
        let (client_side, mut server_side) = bounded_pair();
        let sessions = json!([]);
        let program = vec!["sh".to_owned(), "-c".to_owned(), "echo hi".to_owned()];
        let worker = thread::spawn(move || {
            let mut stream = client_side;
            let mut connection = Connection::new(WireRole::Client, description());
            find_or_make_session(
                &mut stream,
                &mut connection,
                &mut Vec::new(),
                &sessions,
                &program,
            )
        });
        let mut server_connection = Connection::new(WireRole::Server, description());
        let (id, params) =
            read_one_request(&mut server_side, &mut server_connection, "session.new");
        assert_eq!(
            params.get("program"),
            Some(&json!(["sh", "-c", "echo hi"])),
            "a non-empty program must reach session.new as its own argv, unchanged"
        );
        let bytes = Connection::reply(id, Response::Ok(json!({"id": "new-session"})));
        server_side.write_all(&bytes).expect("write the reply");
        let result = bounded_join(worker);
        assert_eq!(
            result.expect("session.new's own id is returned"),
            "new-session"
        );
    }

    /// The other half of R4: an *empty* `program` must never reach `session.new` as a
    /// present-but-empty `program` key - `program_param.rs`'s own tests prove an empty
    /// array is read as a deliberate `Program::Command` with no arguments, not "absent",
    /// so a present empty array here would silently stop using the login shell.
    #[test]
    fn an_empty_program_reaches_session_new_with_no_program_key_at_all() {
        let (client_side, mut server_side) = bounded_pair();
        let sessions = json!([]);
        let worker = thread::spawn(move || {
            let mut stream = client_side;
            let mut connection = Connection::new(WireRole::Client, description());
            find_or_make_session(
                &mut stream,
                &mut connection,
                &mut Vec::new(),
                &sessions,
                &[],
            )
        });
        let mut server_connection = Connection::new(WireRole::Server, description());
        let (id, params) =
            read_one_request(&mut server_side, &mut server_connection, "session.new");
        assert_eq!(
            params.get("program"),
            None,
            "an empty program must leave the program key out entirely, not send an empty array"
        );
        let bytes = Connection::reply(id, Response::Ok(json!({"id": "new-session"})));
        server_side.write_all(&bytes).expect("write the reply");
        let result = bounded_join(worker);
        assert_eq!(
            result.expect("session.new's own id is returned"),
            "new-session"
        );
    }

    // --- resolve_tab (generalised, by the orchestrator's own accepted proposal, from
    // "the tab's one pane is running" to "any of the tab's leaves is running"; review
    // finding behind the original pair: the stale-pane/tab.new branch had no test) -------

    fn pane(raw: u64) -> PaneId {
        PaneId::from_raw(raw)
    }

    /// A `tab.show` reply's own JSON, built through the real `TabRecord` (never hand-
    /// written) so a field this test does not care about can never silently drift from
    /// what `tab.show` actually declares.
    fn sample_tab_record(current_pane: PaneId, layout: steg_sdk::Layout) -> Value {
        serde_json::to_value(TabRecord {
            id: "1".parse().expect("a valid hex tab id"),
            label: None,
            title: None,
            position: 1,
            current_pane,
            layout,
            shown_status: None,
            zoomed: None,
        })
        .expect("TabRecord always serialises")
    }

    /// `event.watch`'s own reply: an empty `TreeSnapshot` - every full `attach_over`
    /// sequence below answers one, this task's own addition, between `session.list` and
    /// `tab.list`. Built through the real `steg_sdk::TreeSnapshot`, the same reason
    /// [`sample_tab_record`] builds through `TabRecord`.
    fn sample_tree_snapshot_value() -> Value {
        serde_json::to_value(steg_sdk::TreeSnapshot {
            sessions: Vec::new(),
        })
        .expect("TreeSnapshot always serialises")
    }

    /// `event.watch`'s own reply when the server predates `names-for-panes-nobody-named`
    /// task 08 (this task's own "Amended 2026-12-21" paragraph): the same shape as
    /// [`sample_tree_snapshot_value`], one session/tab/pane deep, but with the one pane
    /// record's own `name` key removed entirely - built through the real `steg_sdk` types
    /// first (so every other field matches what a real server would send), then the one
    /// key this fixture is actually about is stripped from the resulting JSON, the only
    /// part of this fixture hand-edited.
    fn sample_tree_snapshot_with_a_pane_missing_name_value() -> Value {
        let session_id: steg_sdk::SessionId = "1".parse().expect("a valid hex session id");
        let tab_id: steg_sdk::TabId = "1".parse().expect("a valid hex tab id");
        let pane_id = pane(1);
        let snapshot = steg_sdk::TreeSnapshot {
            sessions: vec![steg_sdk::SessionTree {
                session: steg_sdk::SessionRecord {
                    id: session_id,
                    label: None,
                    position: 1,
                    colour: steg_sdk::Colour::Violet,
                    current_tab: tab_id,
                    key: None,
                },
                tabs: vec![steg_sdk::TabTree {
                    tab: TabRecord {
                        id: tab_id,
                        label: None,
                        title: None,
                        position: 1,
                        current_pane: pane_id,
                        layout: steg_sdk::Layout::Pane(pane_id),
                        shown_status: None,
                        zoomed: None,
                    },
                    panes: vec![steg_sdk::PaneRecord {
                        id: pane_id,
                        label: None,
                        title: None,
                        kind: steg_sdk::PaneKind::Terminal,
                        cwd: "/tmp".to_owned(),
                        program: "shell".to_owned(),
                        exit_code: None,
                        program_status: Some("running".to_owned()),
                        status: None,
                        size: None,
                        // Stripped below - this fixture's whole point. Any non-empty
                        // placeholder here just makes the removal below visible in a diff.
                        name: "will-be-removed".to_owned(),
                        blocks_close: None,
                        restored: None,
                        scrollback_limit: None,
                    }],
                }],
            }],
        };
        let mut value = serde_json::to_value(snapshot).expect("TreeSnapshot always serialises");
        value["sessions"][0]["tabs"][0]["panes"][0]
            .as_object_mut()
            .expect("a pane record serialises as a JSON object")
            .remove("name");
        value
    }

    /// The case today's own rule gets wrong (`resolve_tab`'s own doc on the decided
    /// fallback, accepted by the orchestrator standing in for the owner): a tab whose
    /// first leaf has ended but whose second is still running is kept, not abandoned.
    /// Also proves no `tab.new` call happens on this path: the fake server here only
    /// ever answers `pane.list` then `tab.show`; if `resolve_tab` fell back instead, the
    /// worker thread would block waiting for a `tab.new` reply nothing ever sends, and
    /// `bounded_join` would time this test out rather than let it pass silently.
    ///
    /// Negative control (posted on the pull request, not reproduced here - a real
    /// negative control changes the code under test, which a unit test cannot do to
    /// itself): a scratch edit restoring today's own rule (deciding from `records.
    /// first()` alone, rather than `records.iter().any(...)`) makes this exact test fail,
    /// because `resolve_tab` would then call `tab.new` where this test's own fake server
    /// expects `tab.show` next - `answer_one`'s own method assertion turns that into a
    /// panic, not a silent pass.
    #[test]
    fn a_tab_whose_first_leaf_has_ended_and_second_is_running_is_kept() {
        let (client_side, mut server_side) = bounded_pair();
        let worker = thread::spawn(move || {
            let mut stream = client_side;
            let mut connection = Connection::new(WireRole::Client, description());
            resolve_tab(
                &mut stream,
                &mut connection,
                &mut Vec::new(),
                "sess",
                "1".to_owned(),
            )
        });
        let mut server_connection = Connection::new(WireRole::Server, description());
        answer_one(
            &mut server_side,
            &mut server_connection,
            "pane.list",
            json!([
                {"id": "00000001", "program_status": "ended"},
                {"id": "00000002", "program_status": "running"},
            ]),
        );
        let layout = steg_sdk::Layout::Split {
            orientation: steg_sdk::Orientation::Horizontal,
            ratio: steg_sdk::Ratio::new(500).expect("a valid ratio"),
            first: Box::new(steg_sdk::Layout::Pane(pane(1))),
            second: Box::new(steg_sdk::Layout::Pane(pane(2))),
        };
        answer_one(
            &mut server_side,
            &mut server_connection,
            "tab.show",
            sample_tab_record(pane(2), layout.clone()),
        );
        let (tab_id, tab_record) = bounded_join(worker).expect("the tab is kept, not abandoned");
        assert_eq!(
            tab_id, "1",
            "the original tab id, not a fresh one from tab.new"
        );
        assert_eq!(tab_record.layout, layout);
        assert_eq!(tab_record.current_pane, pane(2));
    }

    /// Every leaf ended: the fallback kept from today's own rule, generalised - a fresh
    /// tab in the same session, exactly as a tab with its one pane ended already did
    /// before this task.
    ///
    /// Negative control (posted on the pull request, not reproduced here, same reason as
    /// the test above): a scratch edit hardcoding `any_running` to `true` makes this
    /// exact test fail, because `resolve_tab` would then call `tab.show` on the *original*
    /// tab id where this test's own fake server expects `tab.new` next -
    /// `answer_one`'s own method assertion turns that into a panic too.
    #[test]
    fn a_tab_whose_every_leaf_has_ended_falls_back_to_a_fresh_tab() {
        let (client_side, mut server_side) = bounded_pair();
        let worker = thread::spawn(move || {
            let mut stream = client_side;
            let mut connection = Connection::new(WireRole::Client, description());
            resolve_tab(
                &mut stream,
                &mut connection,
                &mut Vec::new(),
                "sess",
                "1".to_owned(),
            )
        });
        let mut server_connection = Connection::new(WireRole::Server, description());
        answer_one(
            &mut server_side,
            &mut server_connection,
            "pane.list",
            json!([
                {"id": "00000001", "program_status": "ended"},
                {"id": "00000002", "program_status": "ended"},
            ]),
        );
        answer_one(
            &mut server_side,
            &mut server_connection,
            "tab.new",
            json!({"id": "2"}),
        );
        answer_one(
            &mut server_side,
            &mut server_connection,
            "tab.show",
            sample_tab_record(pane(3), steg_sdk::Layout::Pane(pane(3))),
        );
        let (tab_id, tab_record) = bounded_join(worker).expect("a fresh tab is returned");
        assert_eq!(
            tab_id, "2",
            "the fresh tab's own id, from tab.new's own reply"
        );
        assert_eq!(tab_record.current_pane, pane(3));
    }

    /// doc-15 R94 ("a tab has at least one pane... closing a tab's last pane closes the
    /// tab"): a `pane.list` reply with no records at all, for a tab target, can only mean
    /// the tab itself is gone (closed in the gap between `tab.list` and this call) - never
    /// "keep it, there is nothing to attach," and never a silent fallback either.
    ///
    /// **Rewritten (review finding): the first version of this test passed for the wrong
    /// reason.** It asserted only `matches!(result, Err(StartupError::Protocol(_)))`, with
    /// no check on the message or on whether a further call was ever made - and its own doc
    /// comment claimed "a further call would make `answer_one` panic on an unexpected
    /// method," which was never true: the fake server below only ever calls `answer_one`
    /// once, for `pane.list`, and simply stops interacting with the socket afterward,
    /// nothing panics on a further request. Confirmed directly, as a scratch edit: deleting
    /// `resolve_tab`'s own `if records.is_empty() { return Err(...) }` check still made this
    /// test pass - not because the check is unnecessary, but because the fallback branch's
    /// own `tab.new` call then blocks waiting for a reply this fake server never sends, and
    /// the resulting *read timeout* also decodes as `Err(StartupError::Protocol(_))`, which
    /// is all the old assertion ever looked for. Fixed two ways, not one, each its own
    /// independent assertion, in the order below: a read on the server's own side of the
    /// socket, right after, proves no further request (a `tab.new` the disabled check
    /// would have let through) ever reached it - the same "no further call was attempted"
    /// claim the original doc comment made but never actually checked; and the error
    /// message itself is asserted to contain the words this check's own message actually
    /// has ("doc-15 R94"), which a generic "reading from the server: ..." timeout message
    /// never would. Posted on the pull request as one control, not two: a panic stops a
    /// test at its first failing assertion, so removing the real check as a scratch edit
    /// exercises only whichever of these two runs first (the socket read, placed first on
    /// purpose, being the more fundamental of the pair) - that one control is what is
    /// posted, honestly described as exercising that one assertion, not both at once.
    #[test]
    fn an_empty_pane_list_reply_is_a_protocol_error_not_a_silent_keep_or_fallback() {
        let (client_side, mut server_side) = bounded_pair();
        let worker = thread::spawn(move || {
            let mut stream = client_side;
            let mut connection = Connection::new(WireRole::Client, description());
            resolve_tab(
                &mut stream,
                &mut connection,
                &mut Vec::new(),
                "sess",
                "1".to_owned(),
            )
        });
        let mut server_connection = Connection::new(WireRole::Server, description());
        answer_one(
            &mut server_side,
            &mut server_connection,
            "pane.list",
            json!([]),
        );
        let result = bounded_join(worker);

        // Checked first, deliberately: this is the more fundamental of the two checks this
        // rewrite adds, and matters most to run before the error-message assertion below,
        // since Rust panics stop the test at whichever assertion fails first - the scratch
        // negative control below only ever exercises the first one it reaches. Proves no
        // further request (the `tab.new` call the disabled check would have let through)
        // ever reached the server, rather than inferring it from the error message alone.
        // Non-blocking, not a shortened read timeout (`set_read_timeout` on this socket
        // pair, mid-test, was found to fail with `EINVAL` on this machine for reasons
        // unrelated to this test's own claim) - by the time `bounded_join` above has
        // already returned, a `tab.new` request the disabled check would have sent is long
        // since written and sitting in the kernel's own socket buffer, so this never has to
        // wait for it to arrive.
        server_side
            .set_nonblocking(true)
            .expect("set the socket non-blocking");
        let mut buf = [0_u8; 64];
        let read = server_side.read(&mut buf);
        let nothing_further_arrived = matches!(read, Ok(0))
            || matches!(
                &read,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock
            );
        assert!(
            nothing_further_arrived,
            "no further request should ever reach the server once resolve_tab's own \
             empty-reply check has refused - got {read:?}"
        );

        // The second, independent check: not just that the error is `Protocol(_)` (the
        // discriminant the first version of this test checked, and the only thing a
        // read-timeout from the fallback branch's own `tab.new` call would also produce),
        // but that resolve_tab's own explicit empty-reply check is what actually produced
        // it - its own message cites doc-15 R94, which a generic "reading from the server:
        // ..." timeout message never would.
        let message = match result {
            Err(StartupError::Protocol(message)) => message,
            other => panic!("expected a protocol error, got {other:?}"),
        };
        assert!(
            message.contains("doc-15 R94"),
            "expected resolve_tab's own explicit empty-reply check (its own message cites \
             doc-15 R94) to be what actually failed this call - not a generic failure (a \
             read timeout from falling through to tab.new/tab.show instead, for instance) \
             that merely happens to decode as the same error variant - got: {message:?}"
        );
    }

    // --- second review finding: a successful attach must not be torn down by a racing
    // --- teardown that finds nothing left to interrupt (this task's own live-run bug) ---

    fn sample_pane_attached() -> PaneAttached {
        PaneAttached {
            stream: 7,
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
                // TASK-1.114: `Screen` now carries its own `size`, unused
                // by this module's own attach/interrupt-race tests - an
                // arbitrary valid size keeps this fixture compiling.
                size: steg_sdk::Size::new(80, 24),
                // R4's four input-mode facts: unused by this module's own
                // attach/interrupt-race tests, same reason `size` above
                // is arbitrary - off keeps this fixture compiling.
                mouse: None,
                bracketed_paste: false,
                application_cursor_keys: false,
                disambiguate_keys: false,
                alternate_screen: false,
                // This task ("a-terminal-to-use-every-day/15-top-row-identity"): unused by
                // this module's own attach/interrupt-race tests, same reason `size` above
                // is arbitrary - an arbitrary but valid value keeps this fixture compiling.
                top_row: steg_sdk::RowId {
                    epoch: 0,
                    offset: 0,
                },
                oldest_row: steg_sdk::RowId {
                    epoch: 0,
                    offset: 0,
                },
            },
        }
    }

    // --- `a-window-to-work-in` task 10: event.watch, the subscription this task adds ---

    /// The subscription asks for every session's events, which the bar needs, so it names no
    /// target; and `for` is not present - the departure this task's own pull
    /// request records (`attach_over`'s own doc on why `--for` cannot narrow to six names
    /// at once). Proven on the request itself: no other test in this file watches from a
    /// second session.
    #[test]
    fn event_watch_subscribes_to_every_session_with_no_name_filter() {
        let (client_side, mut server_side) = bounded_pair();
        let slot: ShutdownSlot = Arc::new(Mutex::new(Slot::Pending));
        let slot_for_worker = Arc::clone(&slot);
        let worker = thread::spawn(move || {
            attach_over(client_side, &slot_for_worker, TEST_READ_TIMEOUT, &[], None)
        });

        let mut server_connection = Connection::new(WireRole::Server, description());
        answer_hello(&mut server_side, &mut server_connection);
        answer_one(
            &mut server_side,
            &mut server_connection,
            "session.list",
            json!([{"id": "0000000a", "label": SESSION_LABEL}]),
        );
        let (id, params) =
            read_one_request(&mut server_side, &mut server_connection, "event.watch");
        assert_eq!(
            params.get("target"),
            None,
            "a target would leave the other sessions out"
        );
        assert_eq!(
            params.get("for"),
            None,
            "no name filter - Filter::name is one Choice value, never six at once"
        );
        assert_eq!(
            params.get("all"),
            Some(&json!(true)),
            "the bar shows every session"
        );
        let bytes = Connection::reply(id, Response::Ok(sample_tree_snapshot_value()));
        server_side.write_all(&bytes).expect("write the reply");

        // The worker is left blocked on `tab.list` after this - dropping `server_side`
        // ends the socket, which is enough to let `attach_over` fail and `thread::spawn`'s
        // own closure return, with nothing left in this test needing that result.
        drop(server_side);
        let _ = bounded_join(worker);
    }

    /// Which tab `attach_over` asks for its panes, given these replies.
    fn tab_asked_for(current_tab: &str) -> Value {
        let (client_side, mut server_side) = bounded_pair();
        let slot: ShutdownSlot = Arc::new(Mutex::new(Slot::Pending));
        let slot_for_worker = Arc::clone(&slot);
        let worker = thread::spawn(move || {
            attach_over(client_side, &slot_for_worker, TEST_READ_TIMEOUT, &[], None)
        });

        let mut server_connection = Connection::new(WireRole::Server, description());
        answer_hello(&mut server_side, &mut server_connection);
        answer_one(
            &mut server_side,
            &mut server_connection,
            "session.list",
            json!([{"id": "0000000a", "label": SESSION_LABEL, "current_tab": current_tab}]),
        );
        answer_one(
            &mut server_side,
            &mut server_connection,
            "event.watch",
            sample_tree_snapshot_value(),
        );
        answer_setting(&mut server_side, &mut server_connection);
        answer_one(
            &mut server_side,
            &mut server_connection,
            "tab.list",
            json!([{"id": "00000001"}, {"id": "00000002"}]),
        );
        let (_id, params) = read_one_request(&mut server_side, &mut server_connection, "pane.list");
        drop(server_side);
        let _ = bounded_join(worker);
        params.get("target").cloned().unwrap_or(Value::Null)
    }

    #[test]
    fn start_up_attaches_the_sessions_current_tab_not_the_first() {
        assert_eq!(tab_asked_for("00000002"), json!("0000000a:00000002"));
    }

    #[test]
    fn a_current_tab_that_is_no_longer_listed_falls_back_to_the_first() {
        assert_eq!(tab_asked_for("00000009"), json!("0000000a:00000001"));
    }

    /// Drives `attach_over` through a full, successful attach after answering
    /// `event.watch`'s own reply - shared by every test below that cares about
    /// `watching` rather than the attach sequence itself, so each one only has to say how
    /// `event.watch` was answered. Mirrors `a_successful_attach_survives_interrupt_
    /// called_right_after`'s own sequence exactly, parameterised on the one call that
    /// differs between this group's own tests.
    fn attach_fully_with_event_watch_answered_by(
        answer_event_watch: impl FnOnce(&mut UnixStream, &mut Connection, u64),
    ) -> Result<Attached, StartupError> {
        attach_fully(answer_event_watch, answer_setting)
    }

    fn attach_fully(
        answer_event_watch: impl FnOnce(&mut UnixStream, &mut Connection, u64),
        answer_setting: impl FnOnce(&mut UnixStream, &mut Connection),
    ) -> Result<Attached, StartupError> {
        let (client_side, mut server_side) = bounded_pair();
        let slot: ShutdownSlot = Arc::new(Mutex::new(Slot::Pending));
        let slot_for_worker = Arc::clone(&slot);
        let worker = thread::spawn(move || {
            attach_over(client_side, &slot_for_worker, TEST_READ_TIMEOUT, &[], None)
        });

        let mut server_connection = Connection::new(WireRole::Server, description());
        answer_hello(&mut server_side, &mut server_connection);
        answer_one(
            &mut server_side,
            &mut server_connection,
            "session.list",
            json!([{"id": "0000000a", "label": SESSION_LABEL}]),
        );
        let (id, _params) =
            read_one_request(&mut server_side, &mut server_connection, "event.watch");
        answer_event_watch(&mut server_side, &mut server_connection, id);
        answer_setting(&mut server_side, &mut server_connection);
        answer_one(
            &mut server_side,
            &mut server_connection,
            "tab.list",
            json!([{"id": "tab-1"}]),
        );
        answer_one(
            &mut server_side,
            &mut server_connection,
            "pane.list",
            json!([{"id": "00000001", "program_status": "running"}]),
        );
        answer_one(
            &mut server_side,
            &mut server_connection,
            "tab.show",
            sample_tab_record(pane(1), steg_sdk::Layout::Pane(pane(1))),
        );
        let attached_value =
            serde_json::to_value(sample_pane_attached()).expect("PaneAttached serialises");
        answer_one(
            &mut server_side,
            &mut server_connection,
            "pane.attach",
            attached_value,
        );
        bounded_join(worker)
    }

    fn assert_attached_with_watching(result: Result<Attached, StartupError>, expected: bool) {
        // `Attached` carries a `Connection`, which has no `Debug` impl (`crates/sdk`'s own
        // file, not this task's) - matched explicitly, rather than `assert!(matches!(...),
        // "...{result:?}")`, so the `Ok` branch is never formatted at all.
        match result {
            Ok(attached) => assert_eq!(
                attached.watching, expected,
                "attached, but watching did not read as expected"
            ),
            Err(err) => panic!(
                "review finding 1 (a-window-to-work-in task 10's own pull request): a \
                 refused or undecodable event.watch reply must still let the window \
                 attach, not fail the whole sequence - got {err}"
            ),
        }
    }

    /// Review finding 1, first half: a server that refuses `event.watch` outright (an old
    /// server, or any future error) must not stop the window from attaching - best-effort,
    /// `watching` left `false`, exactly as if this app had never called `event.watch` at
    /// all.
    ///
    /// Negative control (posted on the pull request): a scratch edit restoring the old
    /// `ok_value(watch_response)?` (propagating `Response::Error` as a fatal
    /// `StartupError`) makes this test fail.
    #[test]
    fn a_refused_event_watch_still_attaches_with_watching_false() {
        let result = attach_fully_with_event_watch_answered_by(|server_side, _connection, id| {
            let bytes = Connection::reply(
                id,
                Response::Error(steg_sdk::ApiError {
                    code: steg_sdk::ErrorCode::NoSuchTarget,
                    message: "no such session".to_owned(),
                    candidates: Vec::new(),
                }),
            );
            server_side
                .write_all(&bytes)
                .expect("write the error reply");
        });
        assert_attached_with_watching(result, false);
    }

    /// Review finding 1, second half: a `Response::Ok` reply that does not decode as a
    /// `TreeSnapshot` at all (a shape mismatch the `#[serde(default)]` fix does not
    /// cover, not only a missing `name`) must not stop the window from attaching either -
    /// the same best-effort outcome as a refusal, `watching` left `false`.
    ///
    /// Negative control (posted on the pull request): the same scratch edit as the
    /// refusal test's own (`serde_json::from_value::<TreeSnapshot>(...)?` instead of
    /// `.is_ok()`) makes this test fail too.
    #[test]
    fn an_undecodable_event_watch_reply_still_attaches_with_watching_false() {
        let result = attach_fully_with_event_watch_answered_by(|server_side, _connection, id| {
            // Valid JSON, a valid `Response::Ok`, simply not a `TreeSnapshot` - a string
            // where the type expects `{"sessions": [...]}`.
            let bytes = Connection::reply(id, Response::Ok(json!("not a tree snapshot")));
            server_side.write_all(&bytes).expect("write the reply");
        });
        assert_attached_with_watching(result, false);
    }

    /// Review finding 1's own third case, the ordinary one: a subscription that actually
    /// succeeds leaves `watching` `true`.
    #[test]
    fn a_successful_event_watch_leaves_watching_true() {
        let result = attach_fully_with_event_watch_answered_by(|server_side, _connection, id| {
            let bytes = Connection::reply(id, Response::Ok(sample_tree_snapshot_value()));
            server_side.write_all(&bytes).expect("write the reply");
        });
        assert_attached_with_watching(result, true);
    }

    /// Opens with a working subscription and this answer to `setting.list`.
    fn attach_with_setting(answer: Response) -> Attached {
        let attached = attach_fully(
            |server_side, _connection, id| {
                let bytes = Connection::reply(id, Response::Ok(sample_tree_snapshot_value()));
                server_side.write_all(&bytes).expect("write the reply");
            },
            |server_side, connection| {
                let (id, _params) = read_one_request(server_side, connection, "setting.list");
                // Somebody changes it before the answer is read.
                let changed = TreeEvent::SettingChanged {
                    name: "appearance".to_owned(),
                    value: "light".to_owned(),
                };
                let (name, body) = changed.to_wire();
                server_side
                    .write_all(&Connection::emit_event(&name, body))
                    .expect("write the event");
                server_side
                    .write_all(&Connection::reply(id, answer))
                    .expect("write the reply");
            },
        );
        attached.expect("the window opens")
    }

    #[test]
    fn the_theme_setting_is_read_and_a_server_that_refuses_it_counts_as_following_macos() {
        let shown = |value: &str| Response::Ok(setting_list(&[("appearance", value)]));
        let refused = |code| Response::Error(steg_sdk::ApiError::new(code, "refused"));
        for (answer, expected) in [
            (shown("dark"), ThemeSetting::Dark),
            (shown("system"), ThemeSetting::FollowsMacos),
            (shown("sepia"), ThemeSetting::FollowsMacos),
            (Response::Ok(json!("dark")), ThemeSetting::FollowsMacos),
            (
                refused(steg_sdk::ErrorCode::BadRequest),
                ThemeSetting::FollowsMacos,
            ),
            (
                refused(steg_sdk::ErrorCode::NoSuchTarget),
                ThemeSetting::FollowsMacos,
            ),
        ] {
            let attached = attach_with_setting(answer);
            assert_eq!(attached.theme_setting, expected);
            // Kept for the window, which applies it after that.
            let kept = &attached.pending_tree_events;
            assert!(
                matches!(&kept[..], [ClientEvent::Tree(event)]
                    if ThemeSetting::told_by(event) == Some(ThemeSetting::Light)),
                "{kept:?}"
            );
        }
    }

    /// Opens with these settings, and answers each `theme.show` for the name beside it.
    fn attach_with_themes(settings: &[(&str, &str)], shows: &[(&str, Response)]) -> Attached {
        let records = setting_list(settings);
        let shows = shows.to_vec();
        let attached = attach_fully(
            |server_side, _connection, id| {
                let bytes = Connection::reply(id, Response::Ok(sample_tree_snapshot_value()));
                server_side.write_all(&bytes).expect("write the reply");
            },
            move |server_side, connection| {
                answer_one(server_side, connection, "setting.list", records);
                for (name, answer) in shows {
                    let (id, params) = read_one_request(server_side, connection, "theme.show");
                    assert_eq!(params["target"], json!(name));
                    server_side
                        .write_all(&Connection::reply(id, answer))
                        .expect("write the reply");
                }
            },
        );
        attached.expect("the window opens")
    }

    /// `choose-the-terminal-colour-themes` R8: both themes are read before a pane is drawn, and
    /// a refusal is steg's own.
    #[test]
    fn a_chosen_files_colours_are_read_at_the_opening_and_a_refusal_is_stegs_own() {
        let record = json!({
            "name": "night", "source": "file", "usable": true, "reason": null,
            "background": "#102030", "foreground": "#eeeeee",
            "selection_background": "#444444", "palette": vec!["#777777"; 16],
        });
        let refused = Response::Error(steg_sdk::ApiError::new(
            steg_sdk::ErrorCode::NoSuchTarget,
            "no",
        ));
        let attached = attach_with_themes(
            &[
                ("terminal-theme-light", "gone"),
                ("terminal-theme-dark", "night"),
            ],
            &[("gone", refused), ("night", Response::Ok(record))],
        );
        let ground = |appearance| {
            attached
                .terminal_themes
                .drawn(appearance, gpui::Hsla::default())
                .ground
        };
        assert_eq!(ground(Appearance::Light), None);
        assert_eq!(ground(Appearance::Dark), Some(gpui::rgb(0x10_2030).into()));

        // Steg's own names are not asked for.
        let attached = attach_with_themes(&[("terminal-theme-dark", "steg light")], &[]);
        let drawn = attached
            .terminal_themes
            .drawn(Appearance::Dark, gpui::Hsla::default());
        assert!(drawn.ground.is_some());
    }

    #[test]
    fn the_cursor_setting_is_read_and_a_server_that_does_not_say_counts_as_on() {
        let shown = |value: &str| Response::Ok(setting_list(&[("cursor-animation", value)]));
        let refused = Response::Error(steg_sdk::ApiError::new(
            steg_sdk::ErrorCode::NoSuchTarget,
            "no",
        ));
        for (answer, expected) in [
            (shown("off"), false),
            (shown("on"), true),
            (shown("sepia"), true),
            (refused, true),
        ] {
            assert_eq!(
                attach_with_setting(answer).cursor_animation_enabled,
                expected
            );
        }
    }

    /// `put-the-bar-on-the-side` R2 and R6.
    #[test]
    fn the_bar_position_is_read_and_a_server_that_does_not_have_it_gives_none() {
        let shown = |value: &str| Response::Ok(setting_list(&[("bar-position", value)]));
        let refused = Response::Error(steg_sdk::ApiError::new(
            steg_sdk::ErrorCode::BadRequest,
            "refused",
        ));
        for (answer, expected) in [
            (shown("side"), Some(BarPosition::Side)),
            (shown("top"), Some(BarPosition::Top)),
            (Response::Ok(setting_list(&[("appearance", "dark")])), None),
            (refused, None),
        ] {
            assert_eq!(attach_with_setting(answer).bar_position, expected);
        }
    }

    /// `turn-off-programs-copying-to-the-clipboard` R7: never the setting's default.
    #[test]
    fn the_clipboard_setting_is_read_and_a_reply_without_it_gives_none() {
        let shown = |value: &str| Response::Ok(setting_list(&[("program-clipboard", value)]));
        for (answer, expected) in [
            (shown("on"), Some(ClipboardSetting::On)),
            (shown("off"), Some(ClipboardSetting::Off)),
            (shown("ask"), None),
            (Response::Ok(setting_list(&[("appearance", "dark")])), None),
        ] {
            assert_eq!(attach_with_setting(answer).program_clipboard, expected);
        }
    }

    #[test]
    fn a_refused_setting_list_gives_no_clipboard_setting() {
        let refused = Response::Error(steg_sdk::ApiError::new(
            steg_sdk::ErrorCode::BadRequest,
            "refused",
        ));
        assert_eq!(attach_with_setting(refused).program_clipboard, None);
    }

    /// `keep-more-scrollback` R7: never the setting's default.
    #[test]
    fn the_scrollback_setting_is_read_and_a_reply_without_it_gives_none() {
        let shown = |value: &str| Response::Ok(setting_list(&[("scrollback-lines", value)]));
        let refused = Response::Error(steg_sdk::ApiError::new(
            steg_sdk::ErrorCode::BadRequest,
            "refused",
        ));
        for (answer, expected) in [
            (shown("25000"), Some(25_000)),
            (shown("0"), Some(0)),
            (shown("many"), None),
            (Response::Ok(setting_list(&[("appearance", "dark")])), None),
            (refused, None),
        ] {
            assert_eq!(attach_with_setting(answer).scrollback_lines, expected);
        }
    }

    /// `type-as-in-any-mac-terminal` R6.
    #[test]
    fn one_setting_list_gives_every_setting_and_a_name_not_in_it_counts_as_its_default() {
        let both = attach_with_setting(Response::Ok(setting_list(&[
            ("appearance", "dark"),
            ("option-key", "alt"),
        ])));
        assert_eq!(both.theme_setting, ThemeSetting::Dark);
        assert_eq!(both.option_key, OptionKey::Alt);

        for answer in [
            Response::Ok(setting_list(&[("appearance", "dark")])),
            Response::Ok(setting_list(&[("option-key", "meta")])),
            Response::Error(steg_sdk::ApiError::new(
                steg_sdk::ErrorCode::BadRequest,
                "refused",
            )),
        ] {
            assert_eq!(
                attach_with_setting(answer).option_key,
                OptionKey::Characters
            );
        }
    }

    /// Review finding 2: a tree event broadcast while `attach_over`'s own remaining calls
    /// are still running is buffered, in arrival order, decoded or skipped by the same
    /// rule `client.rs`'s own `drain` applies to the reader's own events - never lost.
    /// Three frames are interleaved with the ordinary attach sequence's own replies: a
    /// known event between `event.watch`'s reply and `tab.list`'s, an unrecognised one
    /// between `tab.list`'s and `pane.list`'s, and a second known event between
    /// `pane.list`'s and `tab.show`'s - proving order survives across more than one call
    /// (not grouped by which call happened to be waiting), and that the unrecognised one
    /// is skipped without disturbing the other two or their own order.
    ///
    /// Negative control (posted on the pull request): a scratch edit reverting
    /// `block_until`'s own interception of `Incoming::Event`/`Incoming::UnknownEvent`
    /// (letting them fall through to `want`, as before this task's own fix) makes this
    /// test fail - `pending_tree_events` comes back empty, the frames discarded with
    /// nowhere to go, exactly today's own bug.
    #[test]
    fn tree_events_broadcast_during_the_remaining_calls_are_buffered_in_order() {
        let (client_side, mut server_side) = bounded_pair();
        let slot: ShutdownSlot = Arc::new(Mutex::new(Slot::Pending));
        let slot_for_worker = Arc::clone(&slot);
        let worker = thread::spawn(move || {
            attach_over(client_side, &slot_for_worker, TEST_READ_TIMEOUT, &[], None)
        });

        let mut server_connection = Connection::new(WireRole::Server, description());
        answer_hello(&mut server_side, &mut server_connection);
        answer_one(
            &mut server_side,
            &mut server_connection,
            "session.list",
            json!([{"id": "0000000a", "label": SESSION_LABEL}]),
        );
        answer_one(
            &mut server_side,
            &mut server_connection,
            "event.watch",
            sample_tree_snapshot_value(),
        );
        answer_setting(&mut server_side, &mut server_connection);

        let first_event = TreeEvent::PaneBell { pane: pane(1) };
        let (name, body) = first_event.to_wire();
        server_side
            .write_all(&Connection::emit_event(&name, body))
            .expect("write the first event, between event.watch's reply and tab.list's");

        answer_one(
            &mut server_side,
            &mut server_connection,
            "tab.list",
            json!([{"id": "tab-1"}]),
        );

        server_side
            .write_all(&Connection::emit_event("made.up", json!({})))
            .expect("write an unrecognised event, between tab.list's reply and pane.list's");

        answer_one(
            &mut server_side,
            &mut server_connection,
            "pane.list",
            json!([{"id": "00000001", "program_status": "running"}]),
        );

        let second_event = TreeEvent::PaneClosed { id: pane(2) };
        let (name, body) = second_event.to_wire();
        server_side
            .write_all(&Connection::emit_event(&name, body))
            .expect("write the second event, between pane.list's reply and tab.show's");

        answer_one(
            &mut server_side,
            &mut server_connection,
            "tab.show",
            sample_tab_record(pane(1), steg_sdk::Layout::Pane(pane(1))),
        );
        let attached_value =
            serde_json::to_value(sample_pane_attached()).expect("PaneAttached serialises");
        answer_one(
            &mut server_side,
            &mut server_connection,
            "pane.attach",
            attached_value,
        );

        let attached = bounded_join(worker).expect("attach_over succeeds");
        assert_eq!(
            attached.pending_tree_events.len(),
            2,
            "expected exactly the two known events, the unrecognised one skipped: {:?}",
            attached.pending_tree_events
        );
        assert!(
            matches!(&attached.pending_tree_events[0], ClientEvent::Tree(event) if *event == first_event),
            "expected the first known event first, in the order it actually arrived: {:?}",
            attached.pending_tree_events
        );
        assert!(
            matches!(&attached.pending_tree_events[1], ClientEvent::Tree(event) if *event == second_event),
            "expected the second known event second: {:?}",
            attached.pending_tree_events
        );
    }

    /// The version-skew finding (this task's own "Amended 2026-12-21" paragraph), proven
    /// end to end through the real decode call `attach_over` now makes, not only through
    /// the sdk's own type: `event.watch`'s own reply carries one pane record with its
    /// `name` key removed entirely - what a server built before `names-for-panes-nobody-
    /// named` task 08 would send - and `attach_over` must still succeed, `name` decoding
    /// as `""` (`PaneRecord::name`'s own `#[serde(default)]`, already on `main`) rather
    /// than failing the whole startup sequence with "missing field name".
    #[test]
    fn a_pane_records_missing_name_field_still_lets_attach_over_succeed() {
        let (client_side, mut server_side) = bounded_pair();
        let slot: ShutdownSlot = Arc::new(Mutex::new(Slot::Pending));
        let slot_for_worker = Arc::clone(&slot);
        let worker = thread::spawn(move || {
            attach_over(client_side, &slot_for_worker, TEST_READ_TIMEOUT, &[], None)
        });

        let mut server_connection = Connection::new(WireRole::Server, description());
        answer_hello(&mut server_side, &mut server_connection);
        answer_one(
            &mut server_side,
            &mut server_connection,
            "session.list",
            json!([{"id": "0000000a", "label": SESSION_LABEL}]),
        );
        answer_one(
            &mut server_side,
            &mut server_connection,
            "event.watch",
            sample_tree_snapshot_with_a_pane_missing_name_value(),
        );
        answer_setting(&mut server_side, &mut server_connection);
        answer_one(
            &mut server_side,
            &mut server_connection,
            "tab.list",
            json!([{"id": "tab-1"}]),
        );
        answer_one(
            &mut server_side,
            &mut server_connection,
            "pane.list",
            json!([{"id": "00000001", "program_status": "running"}]),
        );
        answer_one(
            &mut server_side,
            &mut server_connection,
            "tab.show",
            sample_tab_record(pane(1), steg_sdk::Layout::Pane(pane(1))),
        );
        let attached_value =
            serde_json::to_value(sample_pane_attached()).expect("PaneAttached serialises");
        answer_one(
            &mut server_side,
            &mut server_connection,
            "pane.attach",
            attached_value,
        );

        let result = bounded_join(worker);
        // `Attached` carries a `Connection`, which has no `Debug` impl (`crates/sdk`'s own
        // file, not this task's), matched explicitly rather than `assert!(result.is_ok(),
        // ...)`, which would reach for `Result`'s own blanket `Debug` impl on both sides.
        match result {
            Ok(attached) => assert!(
                attached.watching,
                "a pane record missing its own `name` key still decodes, via \
                 #[serde(default)] - the snapshot as a whole should decode too, so the \
                 subscription should be live, not merely non-fatal"
            ),
            Err(err) => panic!(
                "a pane record missing its own name key must still decode, via \
                 #[serde(default)], not fail the whole startup sequence: {err}"
            ),
        }
    }

    /// Drives `attach_over` to a real success over a fake server, then calls the real
    /// `interrupt` - exactly what a racing `teardown` could still do right after success -
    /// and proves the connection `attach_over` handed back is still usable afterwards: one
    /// more request, one more reply, over the same stream and the same `Connection`, and
    /// its read timeout cleared (requirement 3's two halves). Proves the "too late" race
    /// from the module doc is closed: a `teardown` that only ever lands *after* a
    /// successful attach must find nothing left to interrupt.
    ///
    /// Recorded failing against the code before this fix (the slot was never cleared on
    /// success): the verification call's own reply never arrived, because `interrupt`,
    /// called unconditionally after every result, shut the connection down first.
    #[test]
    fn a_successful_attach_survives_interrupt_called_right_after() {
        let (client_side, mut server_side) = bounded_pair();
        let slot: ShutdownSlot = Arc::new(Mutex::new(Slot::Pending));
        let slot_for_worker = Arc::clone(&slot);
        let worker = thread::spawn(move || {
            attach_over(client_side, &slot_for_worker, TEST_READ_TIMEOUT, &[], None)
        });

        let mut server_connection = Connection::new(WireRole::Server, description());
        answer_hello(&mut server_side, &mut server_connection);
        answer_one(
            &mut server_side,
            &mut server_connection,
            "session.list",
            json!([{"id": "0000000a", "label": SESSION_LABEL}]),
        );
        answer_one(
            &mut server_side,
            &mut server_connection,
            "event.watch",
            sample_tree_snapshot_value(),
        );
        answer_setting(&mut server_side, &mut server_connection);
        answer_one(
            &mut server_side,
            &mut server_connection,
            "tab.list",
            json!([{"id": "tab-1"}]),
        );
        answer_one(
            &mut server_side,
            &mut server_connection,
            "pane.list",
            json!([{"id": "00000001", "program_status": "running"}]),
        );
        answer_one(
            &mut server_side,
            &mut server_connection,
            "tab.show",
            sample_tab_record(pane(1), steg_sdk::Layout::Pane(pane(1))),
        );
        let attached_value =
            serde_json::to_value(sample_pane_attached()).expect("PaneAttached serialises");
        answer_one(
            &mut server_side,
            &mut server_connection,
            "pane.attach",
            attached_value,
        );

        let attached = bounded_join(worker).expect("attach_over succeeds");
        assert_eq!(
            attached
                .stream
                .read_timeout()
                .expect("read_timeout() succeeds"),
            None,
            "a successful attach must not carry its startup read timeout onward"
        );
        assert_eq!(
            attached
                .shutdown_handle
                .read_timeout()
                .expect("read_timeout() succeeds"),
            None,
            "a successful attach must not carry its startup read timeout onward on any clone"
        );
        let mut attached = attached;

        // The real function `AppWindow::teardown` calls, racing in right after success -
        // this must find the slot already `Cancelled` from `attach_over`'s own final claim,
        // and do nothing to the socket.
        interrupt(&slot);

        // Prove the handed-back connection is still usable: one more request, one more
        // reply, over the same stream and the same `Connection` `attach_over` returned.
        let (id, bytes) = attached
            .connection
            .call("server.show", Map::new())
            .expect("a valid call");
        attached
            .stream
            .write_all(&bytes)
            .expect("write the verification request");
        answer_one(
            &mut server_side,
            &mut server_connection,
            "server.show",
            json!({"version": "test", "uptime": 0, "sessions": 0, "clients": 0}),
        );
        let response = bounded(move || {
            block_until(
                &mut attached.stream,
                &mut attached.connection,
                &mut Vec::new(),
                |incoming| match incoming {
                    Incoming::Reply {
                        id: reply_id,
                        response,
                    } if reply_id == id => Some(response),
                    Incoming::Reply { .. }
                    | Incoming::Hello(_)
                    | Incoming::Request { .. }
                    | Incoming::Event { .. }
                    | Incoming::UnknownEvent { .. }
                    | Incoming::StreamControl { .. }
                    | Incoming::Data { .. }
                    | Incoming::UnknownStream { .. }
                    | Incoming::Malformed(_) => None,
                },
            )
        });
        assert!(
            matches!(response, Ok(Response::Ok(_))),
            "the connection a successful attach_over returns must still be usable"
        );
    }

    /// Review comment #6's finding #1 (test c, "teardown before connect has returned"): a
    /// `teardown` landing before `attach_over` ever reaches its own publish point must not
    /// be lost. `connect()` itself is sdk-owned and not something this crate can fake a
    /// mid-retry state for without inventing scope the module doc already says is out of
    /// this crate's hands (bounded by `CONNECT_TIMEOUT` instead) - this test simulates the
    /// same ordering the real race produces without depending on a timing window actually
    /// landing: `interrupt` runs before `attach_over` is even entered, exactly as it would
    /// if `connect()` had not yet returned when the window closed.
    ///
    /// Recorded failing against the code before this fix (a plain `Option<UnixStream>`
    /// slot, checked once by `stop_startup`): finding `None` so early, it shut nothing down
    /// and fell straight into an unconditional `join()` that then waited on every
    /// subsequent read, each with no timeout of its own.
    #[test]
    fn a_teardown_that_races_in_before_the_slot_is_published_is_not_lost() {
        let (client_side, mut server_side) = bounded_pair();
        let slot: ShutdownSlot = Arc::new(Mutex::new(Slot::Pending));

        let before_interrupt = Instant::now();
        interrupt(&slot);
        assert!(
            before_interrupt.elapsed() < Duration::from_millis(50),
            "interrupt must never block the calling thread"
        );

        let started = Instant::now();
        let result = attach_over(client_side, &slot, TEST_READ_TIMEOUT, &[], None);
        assert!(
            started.elapsed() < TEST_READ_TIMEOUT / 2,
            "a startup that finds the slot already cancelled before it could publish must \
             bail immediately, not wait out any part of the read timeout"
        );
        assert!(
            matches!(result, Err(StartupError::Protocol(_))),
            "a startup that finds the slot already cancelled before it could publish must \
             fail, not continue into reads nothing could interrupt a second time"
        );

        // Not just reported as failed - the socket itself must actually be shut down.
        let mut buf = [0_u8; 1];
        let read = server_side.read(&mut buf);
        assert!(
            matches!(read, Ok(0) | Err(_)),
            "a startup cancelled before publishing must still shut the socket down"
        );
    }

    /// Review comment #6's finding #1 (test b, "teardown while the server is silent
    /// mid-handshake"): once the thread is blocked waiting for the hello reply the fake
    /// server deliberately never sends, `interrupt` must still end it quickly - by shutting
    /// down the socket it finds published and unblocking the stuck read - rather than
    /// leaving it to wait out the full read timeout. Waits for the fake server to actually
    /// receive at least one byte of the client's hello before calling `interrupt`, so the
    /// ordering is real rather than a timing guess.
    ///
    /// Recorded failing against the code with `interrupt`'s own shutdown-if-`Connected`
    /// branch removed (the slot still gets marked cancelled, but nothing wakes the blocked
    /// read): the thread no longer ends "quickly" - it waits out the whole read timeout
    /// instead, bounded but no longer accelerated, exactly the gap this test exists to
    /// catch (team-lead: "check that yourself before recording").
    #[test]
    fn teardown_while_the_server_is_silent_mid_handshake_ends_quickly() {
        let (client_side, mut server_side) = bounded_pair();
        let slot: ShutdownSlot = Arc::new(Mutex::new(Slot::Pending));
        let slot_for_worker = Arc::clone(&slot);
        let started = Instant::now();
        let worker = thread::spawn(move || {
            attach_over(client_side, &slot_for_worker, TEST_READ_TIMEOUT, &[], None)
        });

        // Confirms the worker reached its first blocked read (waiting for a hello reply
        // the fake server never sends) before this test interrupts it - deterministic,
        // not a sleep-based guess.
        let mut buf = [0_u8; 1];
        let read = server_side
            .read(&mut buf)
            .expect("read at least one byte of the client's hello");
        assert_ne!(
            read, 0,
            "the client should not close before this test interrupts it"
        );

        let before_interrupt = Instant::now();
        interrupt(&slot);
        assert!(
            before_interrupt.elapsed() < Duration::from_millis(50),
            "interrupt must never block the calling thread"
        );

        let result = bounded_join(worker);
        assert!(
            result.is_err(),
            "an interrupted mid-handshake read must surface as an error"
        );
        assert!(
            started.elapsed() < TEST_READ_TIMEOUT / 2,
            "a teardown landing mid-read should end the thread quickly via the early \
             shutdown, well inside the read timeout, not by waiting the timeout out"
        );
    }

    // --- R4 (this intent's own spec): `Connection::open_stream` is called once per
    // attached pane, with that pane's own `PaneAttached` reply's own stream id, never a
    // second pane reusing the first's --------------------------------------------------

    /// Drives `attach_over` over a two-leaf layout (`tab.show`'s own reply), answering two
    /// `pane.attach` calls with two *distinct* stream ids - then proves both are actually
    /// registered open on the one connection `attach_over` hands back, not only the first:
    /// feeding a `StreamControl` frame for the *second* pane's own stream id through
    /// `attached.connection` decodes as `Incoming::StreamControl`, never `Incoming::
    /// UnknownStream` - the only way that can happen is if `open_stream` was actually
    /// called for it, since an unopened stream id is exactly what `UnknownStream` means
    /// (`crates/sdk/src/wire/connection.rs`'s own `open_streams` check).
    #[test]
    fn open_stream_is_called_once_per_attached_pane_never_one_reusing_the_others_stream() {
        let (client_side, mut server_side) = bounded_pair();
        let slot: ShutdownSlot = Arc::new(Mutex::new(Slot::Pending));
        let slot_for_worker = Arc::clone(&slot);
        let worker = thread::spawn(move || {
            attach_over(client_side, &slot_for_worker, TEST_READ_TIMEOUT, &[], None)
        });

        let mut server_connection = Connection::new(WireRole::Server, description());
        answer_hello(&mut server_side, &mut server_connection);
        answer_one(
            &mut server_side,
            &mut server_connection,
            "session.list",
            json!([{"id": "0000000a", "label": SESSION_LABEL}]),
        );
        answer_one(
            &mut server_side,
            &mut server_connection,
            "event.watch",
            sample_tree_snapshot_value(),
        );
        answer_setting(&mut server_side, &mut server_connection);
        answer_one(
            &mut server_side,
            &mut server_connection,
            "tab.list",
            json!([{"id": "1"}]),
        );
        answer_one(
            &mut server_side,
            &mut server_connection,
            "pane.list",
            json!([
                {"id": "00000001", "program_status": "running"},
                {"id": "00000002", "program_status": "running"},
            ]),
        );
        let layout = steg_sdk::Layout::Split {
            orientation: steg_sdk::Orientation::Horizontal,
            ratio: steg_sdk::Ratio::new(500).expect("a valid ratio"),
            first: Box::new(steg_sdk::Layout::Pane(pane(1))),
            second: Box::new(steg_sdk::Layout::Pane(pane(2))),
        };
        answer_one(
            &mut server_side,
            &mut server_connection,
            "tab.show",
            sample_tab_record(pane(1), layout),
        );
        // Two `pane.attach` replies, each its own, distinct stream id - never the same one
        // twice, which is exactly the bug this test exists to catch if it ever recurred.
        answer_one(
            &mut server_side,
            &mut server_connection,
            "pane.attach",
            serde_json::to_value(PaneAttached {
                stream: 7,
                ..sample_pane_attached()
            })
            .expect("PaneAttached serialises"),
        );
        answer_one(
            &mut server_side,
            &mut server_connection,
            "pane.attach",
            serde_json::to_value(PaneAttached {
                stream: 8,
                ..sample_pane_attached()
            })
            .expect("PaneAttached serialises"),
        );

        let mut attached = bounded_join(worker).expect("attach_over succeeds");
        assert_eq!(attached.panes.len(), 2, "one PaneAttachment per leaf");
        let stream_ids: Vec<u32> = attached.panes.iter().map(|p| p.stream_id).collect();
        assert_eq!(
            stream_ids,
            vec![7, 8],
            "each leaf's own PaneAttached.stream, in Layout::leaves() order - never one \
             pane's stream id reused for the other"
        );
        assert_eq!(attached.panes[0].pane_id, pane(1));
        assert_eq!(attached.panes[1].pane_id, pane(2));

        // Proves `open_stream(8)` (the *second* pane's own stream) was really called on
        // this returned connection, not only `open_stream(7)` (the first) - a stream id
        // `open_stream` was never called for decodes as `Incoming::UnknownStream`
        // instead, confirmed by the negative half of this same check, below.
        let frame = steg_sdk::encode_frame(&steg_sdk::Frame::control(8, b"{}".to_vec()))
            .expect("fits the frame cap");
        attached.connection.receive(&frame);
        assert!(
            matches!(
                attached.connection.poll(),
                Some(Incoming::StreamControl { stream: 8, .. })
            ),
            "stream 8 (the second pane's own) must already be open on the returned \
             connection"
        );

        // Negative control, same connection, same shape: a stream id never named by any
        // `PaneAttached` reply in this test (9) must still be unknown - proving the check
        // above is real (it would not fail this way if `poll()` accepted every stream
        // regardless of `open_stream`).
        let unopened = steg_sdk::encode_frame(&steg_sdk::Frame::control(9, b"{}".to_vec()))
            .expect("fits the cap");
        attached.connection.receive(&unopened);
        assert!(
            matches!(
                attached.connection.poll(),
                Some(Incoming::UnknownStream { stream: 9, .. })
            ),
            "a stream id no attach reply ever carried must stay unknown - proving open_\
             stream is only called for a pane actually attached, never blanket-opened"
        );
    }

    // --- a quit and a reopen, against one real server ------------------------------------

    /// The `steg` binary, built by cargo here: testing this package alone builds no other
    /// package's binary, and this one may not depend on the server to run it in process.
    fn built_steg() -> PathBuf {
        let output = Command::new(env!("CARGO"))
            .args(["build", "-p", "steg", "--message-format=json"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .stderr(Stdio::null())
            .output()
            .expect("run cargo");
        assert!(output.status.success(), "could not build steg");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|message| message["target"]["name"] == "steg")
            .find_map(|message| message["executable"].as_str().map(PathBuf::from))
            .expect("cargo named no steg executable")
    }

    /// A server of this test's own, on its own socket and home, ended on drop.
    struct RealServer {
        child: Child,
        binary: PathBuf,
        dir: PathBuf,
    }

    impl RealServer {
        fn start() -> Self {
            static STARTED: AtomicUsize = AtomicUsize::new(0);
            let number = STARTED.fetch_add(1, Ordering::Relaxed);
            let name = format!("steg-app-{}-{number}", std::process::id());
            let dir = env::temp_dir().join(name);
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(&dir)
                .expect("make the server's directory");
            let binary = built_steg();
            let child = Self::spawn(&binary, &dir);
            Self { child, binary, dir }
        }

        /// A `steg` that sees this server's own folder and socket, and nothing of the
        /// person's.
        fn command(binary: &Path, dir: &Path) -> Command {
            let mut command = Command::new(binary);
            command
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .env("HOME", dir)
                .env("STEG_SERVER", dir.join("s"))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            command
        }

        fn spawn(binary: &Path, dir: &Path) -> Child {
            Self::command(binary, dir)
                .args(["server", "start"])
                .spawn()
                .expect("start the server")
        }

        /// Stops the server as a person does, which saves the layout, and starts another.
        fn restart(&mut self) {
            let stopped = Self::command(&self.binary, &self.dir)
                .args(["server", "stop", "--force"])
                .status()
                .expect("stop the server");
            assert!(stopped.success(), "the server did not stop");
            self.child.wait().expect("the server ends");
            self.child = Self::spawn(&self.binary, &self.dir);
        }

        /// What [`run`] does, with this server's socket in place of the person's.
        fn open_the_app(&self) -> Attached {
            self.open_the_app_remembering(None)
        }

        /// The same, for a window that showed the session with `remembered` as its key.
        fn open_the_app_remembering(&self, remembered: Option<u64>) -> Attached {
            let options = ConnectOptions {
                binary: PathBuf::new(),
                socket_path: Some(self.dir.join("s")),
                autostart: false,
                connect_timeout: CONNECT_TIMEOUT,
            };
            let deadline = Instant::now() + CONNECT_TIMEOUT;
            let stream = loop {
                match connect(&options) {
                    Ok(stream) => break stream,
                    Err(err) => assert!(Instant::now() < deadline, "no server: {err}"),
                }
                thread::sleep(Duration::from_millis(5));
            };
            let slot: ShutdownSlot = Arc::new(Mutex::new(Slot::Pending));
            // A program that stays running, and is not the person's shell.
            let program = ["/bin/cat".to_owned()];
            attach_over(stream, &slot, READ_TIMEOUT, &program, remembered)
                .expect("the app's startup should attach")
        }
    }

    impl Drop for RealServer {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// `a-window-to-work-in` R23.
    #[test]
    fn reopening_the_app_finds_the_same_session_tab_and_pane() {
        let server = RealServer::start();
        let shown = |attached: &Attached| {
            let panes: Vec<PaneId> = attached.panes.iter().map(|pane| pane.pane_id).collect();
            (
                attached.session_id,
                attached.tab_id,
                attached.current_pane,
                panes,
            )
        };
        // Dropping what the first run attached closes its connection: the quit.
        let first = shown(&server.open_the_app());
        let reopened = server.open_the_app();
        assert_eq!(shown(&reopened), first);
        assert_eq!(reopened.sessions.len(), 1, "a second session was made");
    }

    /// `rename-tabs-and-sessions-in-the-window` R11.
    #[test]
    fn a_tab_renamed_as_the_window_does_it_reads_back_from_the_server() {
        let server = RealServer::start();
        let mut attached = server.open_the_app();
        let target = json!(attached.tab_target);
        let mut send = |method: &str, entries: &[(&str, Value)]| {
            let reply = call(
                &mut attached.stream,
                &mut attached.connection,
                &mut Vec::new(),
                method,
                params(entries),
            )
            .expect("a reply");
            ok_value(reply).expect("the server takes it")
        };
        let session = json!(attached.session_id.to_string());
        let shown = attached.tab_id.to_string();
        // Typed over what the field opened with, and then emptied, on a labelled tab.
        let cases = [(None, "  logs ", Some("logs")), (Some("logs"), "", None)];
        for (label, typed, kept) in cases {
            let mut field = Field::new(label.unwrap_or("cat"));
            field.replace(None, typed);
            let (verb, value) = field.save(label).request().expect("something to send");
            send(
                &format!("tab.{verb}"),
                &[("target", target.clone()), ("label", value)],
            );
            let tabs = send("tab.list", &[("target", session.clone())]);
            let tabs: Vec<steg_sdk::TabRecord> = serde_json::from_value(tabs).expect("tabs");
            let tab = tabs.iter().find(|tab| tab.id.to_string() == shown);
            assert_eq!(tab.expect("the tab").label.as_deref(), kept);
        }
    }

    /// `rename-tabs-and-sessions-in-the-window` R11 and R14.
    #[test]
    fn a_renamed_session_reads_back_and_is_the_one_reopened_also_after_a_restart() {
        let mut server = RealServer::start();
        let mut first = server.open_the_app();
        let sessions = ask(&mut first, "session.list", &[]);
        let sessions: Vec<SessionRecord> = serde_json::from_value(sessions).expect("sessions");
        assert_eq!(sessions[0].label.as_deref(), Some(SESSION_LABEL));
        let key = sessions[0].key;
        assert!(key.is_some(), "the server sends no key");
        let target = json!(first.session_id.to_string());
        // Given a name, emptied, and given the one it keeps.
        let cases = [
            (SESSION_LABEL, "  work ", Some("work")),
            ("work", "", None),
            ("1", "logs", Some("logs")),
        ];
        let mut label = Some(SESSION_LABEL.to_owned());
        for (shown, typed, kept) in cases {
            let mut field = Field::new(shown);
            field.replace(None, typed);
            let (verb, value) = field
                .save(label.as_deref())
                .request()
                .expect("something to send");
            ask(
                &mut first,
                &format!("session.{verb}"),
                &[("target", target.clone()), ("label", value)],
            );
            let sessions = ask(&mut first, "session.list", &[]);
            let sessions: Vec<SessionRecord> = serde_json::from_value(sessions).expect("sessions");
            label = sessions[0].label.clone();
            assert_eq!(label.as_deref(), kept);
        }
        drop(first);

        for restarts in 0..2 {
            if restarts > 0 {
                server.restart();
            }
            let reopened = server.open_the_app_remembering(key);
            let sessions = &reopened.sessions;
            assert_eq!(sessions.len(), 1, "a session was made");
            assert_eq!(sessions[0].id, reopened.session_id);
            assert_eq!(sessions[0].label.as_deref(), Some("logs"));
            assert_eq!(sessions[0].key, key);
        }
    }

    /// One call on what a window attached, as a script would make it.
    fn ask(attached: &mut Attached, method: &str, entries: &[(&str, Value)]) -> Value {
        let reply = call(
            &mut attached.stream,
            &mut attached.connection,
            &mut Vec::new(),
            method,
            params(entries),
        )
        .expect("a reply");
        ok_value(reply).expect("the server takes it")
    }

    /// What is shown, by what a restart keeps: the session's label and key, and where the tab
    /// and pane are among their own.
    fn places(attached: &mut Attached) -> (Option<String>, Option<u64>, usize, usize) {
        let sessions = ask(attached, "session.list", &[]);
        let sessions: Vec<SessionRecord> = serde_json::from_value(sessions).expect("sessions");
        let shown = sessions.iter().find(|one| one.id == attached.session_id);
        let shown = shown.expect("the session shown");
        let target = json!(attached.session_id.to_string());
        let tabs = ask(attached, "tab.list", &[("target", target)]);
        let tabs: Vec<TabRecord> = serde_json::from_value(tabs).expect("tabs");
        let tab = tabs.iter().position(|tab| tab.id == attached.tab_id);
        let leaves = attached.layout.leaves();
        let pane = leaves.iter().position(|id| *id == attached.current_pane);
        (
            shown.label.clone(),
            shown.key,
            tab.expect("the tab shown"),
            pane.expect("the current pane"),
        )
    }

    /// `restore-layout-after-restart` R17.
    #[test]
    fn reopening_opens_the_session_shown_last_also_after_two_restarts() {
        let mut server = RealServer::start();
        let mut first = server.open_the_app();
        let made = ask(&mut first, "session.new", &[("label", json!("work"))]);
        let work = json!(made["id"].as_str().expect("a new session's id"));
        // A second tab with two panes, so the current ones are not the first.
        ask(&mut first, "tab.new", &[("target", work.clone())]);
        let tabs = ask(&mut first, "tab.list", &[("target", work.clone())]);
        let tabs: Vec<TabRecord> = serde_json::from_value(tabs).expect("tabs");
        let pane = format!(
            "{}:{}.{}",
            made["id"].as_str().expect("an id"),
            tabs[1].id,
            tabs[1].current_pane
        );
        ask(
            &mut first,
            "pane.split",
            &[("target", json!(pane)), ("direction", json!("right"))],
        );
        let sessions = ask(&mut first, "session.list", &[]);
        let sessions: Vec<SessionRecord> = serde_json::from_value(sessions).expect("sessions");
        let key = sessions
            .iter()
            .find(|one| one.label.as_deref() == Some("work"))
            .and_then(|one| one.key);
        assert!(key.is_some(), "the server sends no key");
        drop(first);

        let mut reopened = server.open_the_app_remembering(key);
        let shown = places(&mut reopened);
        assert_eq!(shown, (Some("work".to_owned()), key, 1, 1));
        drop(reopened);

        server.restart();
        drop(server.open_the_app_remembering(key));
        server.restart();
        let mut restarted = server.open_the_app_remembering(key);
        assert_eq!(places(&mut restarted), shown);
        let listed = restarted.sessions.len();
        assert_eq!(listed, 2, "a session was made");
    }

    /// `restore-layout-after-restart` R17: no record and a record in another form both come to
    /// no key (`last_session.rs`).
    #[test]
    fn an_unknown_key_no_record_and_an_ended_session_give_the_apps_own() {
        let server = RealServer::start();
        let mut first = server.open_the_app();
        let own = first.session_id;
        let made = ask(&mut first, "session.new", &[("label", json!("work"))]);
        let sessions = ask(&mut first, "session.list", &[]);
        let sessions: Vec<SessionRecord> = serde_json::from_value(sessions).expect("sessions");
        let key = sessions[1].key.expect("a key");
        ask(
            &mut first,
            "session.close",
            &[
                ("target", json!(made["id"].as_str())),
                ("force", json!(true)),
            ],
        );
        for remembered in [None, Some(key), Some(key.wrapping_add(1))] {
            let attached = server.open_the_app_remembering(remembered);
            assert_eq!(attached.session_id, own, "{remembered:?}");
        }
    }

    /// A record of the session with this id and key, labelled `label`.
    fn listed_session(id: u64, label: &str, key: Option<u64>) -> Value {
        serde_json::to_value(SessionRecord {
            id: SessionId::from_raw(id),
            label: Some(label.to_owned()),
            position: 1,
            colour: steg_sdk::Colour::Violet,
            current_tab: TabId::from_raw(1),
            key,
        })
        .expect("a record")
    }

    #[test]
    fn the_remembered_session_ending_before_its_tabs_are_read_opens_the_apps_own() {
        let (client_side, mut server_side) = bounded_pair();
        let slot: ShutdownSlot = Arc::new(Mutex::new(Slot::Pending));
        let worker =
            thread::spawn(move || attach_over(client_side, &slot, TEST_READ_TIMEOUT, &[], Some(7)));
        let mut connection = Connection::new(WireRole::Server, description());
        answer_hello(&mut server_side, &mut connection);
        let listed = json!([
            listed_session(1, SESSION_LABEL, Some(5)),
            listed_session(2, "work", Some(7)),
        ]);
        answer_one(&mut server_side, &mut connection, "session.list", listed);
        let watched = sample_tree_snapshot_value();
        answer_one(&mut server_side, &mut connection, "event.watch", watched);
        answer_setting(&mut server_side, &mut connection);

        let target = |id| Some(json!(SessionId::from_raw(id).to_string()));
        let (call_id, params) = read_one_request(&mut server_side, &mut connection, "tab.list");
        assert_eq!(params.get("target").cloned(), target(2));
        let gone = steg_sdk::ApiError::new(ErrorCode::NoSuchTarget, "it has ended");
        let bytes = Connection::reply(call_id, Response::Error(gone));
        server_side.write_all(&bytes).expect("write the reply");
        let (_, params) = read_one_request(&mut server_side, &mut connection, "tab.list");
        assert_eq!(params.get("target").cloned(), target(1));

        drop(server_side);
        let _ = bounded_join(worker);
    }
}
