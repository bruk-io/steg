//! The server's one owning structure: the kernel's tree and every pane's
//! real runtime, and the one entry point a connection's request reaches
//! both through (TASK-1.76 §1; doc-16 R1, "the server is where I/O meets
//! the kernel").
//!
//! [`crate::dispatch::dispatch`] stays exactly as it already is - a plain
//! function over `&mut Tree`, no I/O in its signature - for every method
//! except `session.new`/`tab.new`/`pane.split`/`pane.start`, the only four
//! that need a real process started. Those four are intercepted here, *before*
//! falling through to the pure `dispatch`, because starting a program
//! needs the launcher and the pane handles `dispatch` never sees.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use steg_kernel::{Holds, Moment, RandomIndex, Settings, Tree};
use steg_sdk::{ClientId, Description, PaneId, Request, Response, ThemeColours};

use crate::connection::ConnectionEvent;
use crate::dispatch::{self, Context, Filter, Outcome};
use crate::id_mark::IdMark;
use crate::outbound::Outbound;
use crate::pane::{PaneEvent, PaneHandle};
use crate::pty::ProgramLauncher;
use crate::saved::LayoutFile;
use crate::saver::Saver;
use crate::themes::KeptThemes;

mod arrangement;
mod attach;
mod close;
mod events;
mod input;
mod lifecycle;
mod login;
mod moving;
mod restore;
mod start;
#[cfg(test)]
mod testing;
mod tree;
mod wait;
mod window_facts;

use arrangement::Arrangement;
use events::{
    apply_event_locked, broadcast, emit_focus_event, emit_pane_event, emit_pane_status_changed,
    emit_setting_changed_event, pane_in,
};
use input::{apply_size_changed_locked, reapply_every_sized_tab};

pub(crate) use attach::Attaching;
pub use login::{LoginShell, build_login_shell};
pub(crate) use wait::Waiting;

/// The kernel's tree, and every pane's real runtime, held together under
/// one lock (TASK-1.76 §1): many operations need both atomically (a
/// forced close, once built, removes a `PaneHandle` and closes the tree's
/// own pane in the same step), so one lock avoids a two-lock ordering
/// hazard rather than trading it for one.
struct State {
    tree: Tree,
    panes: HashMap<PaneId, PaneHandle>,
    /// What each pane's worker was last told of the keyboard ([`window_facts`]).
    told_keyboard: HashMap<PaneId, bool>,
    /// The same, for the colours each answers with.
    told_theme_colours: HashMap<PaneId, ThemeColours>,
    // TASK-1.48 merged into `origin/main` while this task was being
    // built (named in the plan's own Risks as something to adapt to,
    // not guessed at): `dispatch` and `api::call` both now take a
    // `&mut Settings`. This task reads no setting, so an empty store,
    // threaded through unchanged, is all `Runtime` needs for now.
    settings: Settings,
    /// The colours of the file themes `settings` names, as read when chosen.
    themes: KeptThemes,
    // TASK-1.41 merged into `origin/main` while this task was being
    // fixed up (same Risks entry): `Tree::record_exit` now takes a
    // `steg_kernel::Moment`, the clock-free point in time doc-11's own
    // richer status needs. `clock_origin` is this `Runtime`'s own
    // construction time - `Moment::new`'s own doc says the origin never
    // matters as long as it is picked once and reused, and a `Runtime`'s
    // own start is as good a pick as any (the server's real clock,
    // converted at the one place `apply_event_locked` calls
    // `record_exit`, never read by the kernel itself).
    clock_origin: Instant,
    /// Every connection that can receive a broadcast event (TASK-1.46 §7):
    /// registered the moment a connection is usable at all (`register_
    /// subscriber`, called right after the handshake, before any request
    /// can arrive), deregistered on every exit path (`deregister_
    /// subscriber`). A registered connection with `filter: None` has
    /// never called `event.watch` - it receives nothing, never
    /// unfiltered (`broadcast` only ever matches a `Some` filter).
    subscribers: HashMap<ClientId, Subscriber>,
    /// Told once, by `listen::run`, only when idle-checking is on
    /// (TASK-1.86) - every cascade that closes a session (R94), whether
    /// driven by a pane's own exit or by a request (`pane.close`/`tab.
    /// close`/`session.close`/`pane.move`, TASK-1.46), sends on this
    /// afterward, so the idle checker, blocked with no timeout while a
    /// session exists, learns the instant that stops being true - even
    /// when the connection that caused it is still around (a session
    /// closed by a request is also covered by that connection's own
    /// events, but the idle checker reads this channel, not a
    /// subscriber's broadcast, so the notify still has to fire). `None`
    /// until `listen::run` calls `Runtime::set_idle_notifier`; always
    /// `None` for an explicit start, which has no idle checker to tell.
    notify_session_count_changed: Option<Sender<ConnectionEvent>>,
    /// Lets a `server.stop` request (TASK-1.88, `connection.rs`'s own
    /// interception) reach the one existing way to end `listen::run`'s
    /// accept loop - `Stopper::stop()`, the same mechanism the idle
    /// checker (TASK-1.86) already drives. `None` only in a test
    /// `Runtime` nothing has wired one into; every real server, explicit
    /// or on-demand, has one set by `listen::run` itself, unconditionally,
    /// before it can accept a connection at all - see `set_stopper`'s own
    /// doc (`lifecycle.rs`).
    stopper: Option<crate::listen::Stopper>,
    /// The address this server's own socket is reachable at (TASK-1.146,
    /// doc-2 section 4's `STEG_SERVER`) - set once, by `listen::run`
    /// itself, before it can accept a connection at all (`Runtime::
    /// bind_server_address`, `lifecycle.rs`), the same "told once,
    /// unconditionally, for every server" shape `stopper` just above
    /// already has. `None` only in a test `Runtime` nothing has wired one
    /// into - `start.rs::launch_spec`'s own caller degrades that to `""`,
    /// which `steg_sdk::paths::socket_path` already treats as absent
    /// (TASK-1.147), not as a real override.
    server_address: Option<String>,
    /// Every pane's own outstanding `pane.wait` calls (TASK-1.140), kept
    /// here for the same reason `panes`/`subscribers` are: every site that
    /// can resolve one already holds this lock when it needs to (a real
    /// exit, a close, a client disconnecting) - see `wait.rs`'s own module
    /// doc.
    pending_waits: wait::PendingWaits,
    /// Sent the layout after each change. `None` for a server that keeps
    /// nothing on disk, and once the server is stopping, so that the programs
    /// it ends change nothing in the file.
    saver: Option<Saver>,
    /// What became of the layout file found at start.
    found: restore::Found,
    /// The panes their programs closed a moment ago, which the saved layout
    /// still has.
    holds: Holds,
    /// How many `PaneEvent::CommandOutputStarted`/`CommandEnded` events
    /// `apply_event_locked` has applied for each pane (TASK-1.84 review):
    /// test-only, since nothing outside a test needs it. A mark the
    /// kernel correctly ignores has no other outside effect by design,
    /// so a test proving that has nothing else to wait on - this is the
    /// one fact that is true exactly when this pane's own marks have
    /// been applied, whatever the kernel then did with them, read under
    /// the same lock `apply_event_locked` updates it under, never
    /// inferred from a sleep or from a different pane's own marks.
    #[cfg(test)]
    applied_marks: HashMap<PaneId, u64>,
}

/// One registered connection's own broadcast handle and subscription
/// filter (TASK-1.46 §7).
struct Subscriber {
    outbound: Arc<Outbound>,
    /// `None` until `event.watch` runs on this connection.
    filter: Option<Filter>,
    /// A clone of this connection's own socket, held only to shut it down
    /// from `broadcast` (AC #3: a slow subscriber is closed, not
    /// resynced). `Outbound::close()` alone stops the writer thread but
    /// does not touch the socket, and this connection's own reader is
    /// blocked in a plain `read()` with no idle timeout (TASK-1.45 §4) -
    /// nothing else can make that read return from another thread.
    shutdown: std::os::unix::net::UnixStream,
}

/// Sends the saver the layout, held panes included, which it writes if it has
/// changed. Under the
/// lock, so that the arrangements arrive in the order they were true; the
/// write itself is the saver's own thread's. Returns the time whose holds it
/// sent.
fn save_if_changed(state: &mut State) -> Moment {
    let now = Moment::new(Instant::now().duration_since(state.clock_origin));
    if let Some(saver) = &mut state.saver {
        saver.send(state.holds.merged(&state.tree, now));
    }
    now
}

/// Owns the kernel's tree and every pane's real runtime, and is the one
/// place a connection's request reaches both. Construct one per server
/// process (TASK-1.44/1.45 will do this once a socket exists; today only
/// this crate's own tests construct one).
pub struct Runtime {
    state: Arc<Mutex<State>>,
    launcher: Arc<dyn ProgramLauncher>,
    login: LoginShell,
    // `Option`-wrapped so `stop` (review finding 3) can `take()` each one
    // exactly once - idempotent, since a second call finds `None` and
    // does nothing further, which is what lets both an explicit call and
    // `Drop` share the one implementation safely.
    events: Option<Sender<PaneEvent>>,
    drain: Option<JoinHandle<()>>,
    // TASK-1.78 §3: a named, injected value, the same pattern `login`
    // already uses - production reads `FORCE_GRACE_DEFAULT`; this crate's
    // own tests pass a tiny value, so the suite's own total time does not
    // grow by the production grace on every test that exercises forcing.
    force_grace: Duration,
    // TASK-1.47: how often an attached pane's worker thread computes and
    // fans out a screen update - threaded to every `pane::start` call
    // below, the same injected-not-read shape `force_grace` already uses.
    attach_tick: Duration,
    // `None` for a server that keeps nothing on disk. Its own lock, so that
    // nothing about the mark is done under the state lock.
    id_mark: Option<Mutex<IdMark>>,
}

/// The production default for [`Runtime::new`]'s own `force_grace`
/// parameter (TASK-1.78 §3) - two seconds: long enough that a program
/// doing real cleanup on the polite signal (flushing a file, a graceful
/// shutdown handler) has a realistic chance, short enough that a person
/// who asked to force-close is not left waiting much longer than they
/// would be for an ordinary close. Read by `listen::run`'s own `Runtime::
/// new` call (TASK-1.45 §1), the real call site this was named for
/// before that socket existed to call it.
pub const FORCE_GRACE_DEFAULT: Duration = Duration::from_secs(2);

/// How long [`force_end`] waits to join each worker thread once its own
/// run has been confirmed ended (TASK-1.78 §2) - the same reasoning as
/// `pane`'s own `RELAY_JOIN_TIMEOUT`: by that point the worker has already
/// broken its loop (`PaneCommand::AwaitExit`'s own fix, TASK-1.78 §1) and
/// is on its way out, so this is a hard guarantee, not a real wait.
const FORCE_JOIN_TIMEOUT: Duration = Duration::from_secs(2);

impl Runtime {
    /// Builds an empty `Runtime` (no sessions yet) and starts its one
    /// drain thread, which applies every [`PaneEvent`] a pane's real
    /// program reports - most importantly, a natural exit - to the tree
    /// (§1). `force_grace` is the grace period `force_end` gives a forced
    /// pane's own polite signal before escalating (§3) - injected, not
    /// read from anywhere, so a caller choosing to construct a `Runtime`
    /// decides it explicitly (`FORCE_GRACE_DEFAULT` for production).
    /// `random` is where a generated pane name's entropy comes from
    /// (doc-15 R4/R128): built into `State.tree` through
    /// [`Tree::new_with_random`] rather than `Tree::new`'s own
    /// deterministic default, so this `Runtime`'s own tree actually
    /// varies in production (`ServerConfig`'s own `random` field defaults
    /// to `crate::random::RealRandom`).
    ///
    /// # Panics
    ///
    /// Never in practice: the only failure `thread::Builder::spawn` has
    /// is the OS refusing a new thread (out of resources), which this
    /// treats as fatal to the whole server rather than returning a
    /// `Runtime` that silently never drains any event.
    #[must_use]
    pub fn new(
        launcher: Arc<dyn ProgramLauncher>,
        login: LoginShell,
        force_grace: Duration,
        attach_tick: Duration,
        random: Arc<dyn RandomIndex>,
    ) -> Self {
        let mut tree = Tree::new_with_random(random);
        if let Some(name) = login.shell_name() {
            tree.set_shell_name(name);
        }
        let (events_tx, events_rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(State {
            tree,
            panes: HashMap::new(),
            told_keyboard: HashMap::new(),
            told_theme_colours: HashMap::new(),
            settings: Settings::new(),
            themes: KeptThemes::default(),
            clock_origin: Instant::now(),
            subscribers: HashMap::new(),
            notify_session_count_changed: None,
            stopper: None,
            server_address: None,
            pending_waits: HashMap::new(),
            saver: None,
            found: restore::Found::default(),
            holds: Holds::default(),
            #[cfg(test)]
            applied_marks: HashMap::new(),
        }));

        let drain_state = Arc::clone(&state);
        let drain = thread::Builder::new()
            .name("steg-runtime-drain".to_string())
            .spawn(move || {
                // How long until time alone changes something: a status that
                // ends, or a held pane that leaves the saved layout.
                let mut next_expiry = None;
                loop {
                    let event = match next_expiry {
                        None => match events_rx.recv() {
                            Ok(event) => Some(event),
                            Err(_) => return,
                        },
                        Some(wait) => match events_rx.recv_timeout(wait) {
                            Ok(event) => Some(event),
                            Err(RecvTimeoutError::Timeout) => None,
                            Err(RecvTimeoutError::Disconnected) => return,
                        },
                    };
                    let mut state = drain_state.lock().unwrap_or_else(|poisoned| {
                        // A pane's own worker thread panicking must not
                        // make the drain thread itself unable to make
                        // progress on every other pane - recovering the
                        // guard is the standard, narrow escape for a
                        // poisoned `Mutex` when the data itself is still
                        // structurally fine (R94's own invariants are
                        // upheld by the kernel's own code, not by this
                        // lock), not a panic-propagation path this thread
                        // should take.
                        poisoned.into_inner()
                    });
                    let saved_at = match event {
                        Some(event) => apply_event_locked(&mut state, event),
                        None => save_if_changed(&mut state),
                    };
                    let now = Moment::new(Instant::now().duration_since(state.clock_origin));
                    let status = events::expire_statuses_locked(&mut state, now);
                    let hold = state
                        .holds
                        // From the save, not from `now`: a hold that ends
                        // between the two has not been saved as ended.
                        .next_end(saved_at)
                        .map(|end| end.since_origin().saturating_sub(now.since_origin()));
                    next_expiry = status.into_iter().chain(hold).min();
                }
            })
            .expect("spawning the one drain thread at construction");

        // `events_tx` is the `Sender` half every real pane start/restart
        // clones (`pane::start`'s own signature); nothing in `Runtime`
        // keeps the original beyond that, but the field below is what
        // every later call reads.
        Self {
            state,
            launcher,
            login,
            events: Some(events_tx),
            drain: Some(drain),
            force_grace,
            attach_tick,
            id_mark: None,
        }
    }

    /// Has identifiers minted from `first` on, and `mark`, if the server
    /// could make one, kept ahead of them. Called before any is minted.
    pub(crate) fn start_ids_at(&mut self, first: u64, mark: Option<IdMark>) {
        self.lock().tree.set_first_id(first);
        self.id_mark = mark.map(Mutex::new);
    }

    /// Waits, for a bounded time, for a write of the mark still under way,
    /// and writes no more.
    pub(crate) fn finish_id_mark(&mut self) {
        self.id_mark = None;
    }

    /// Has the layout written to `file` after each change to it, and when
    /// this `Runtime` stops.
    pub(crate) fn save_layout_to(&mut self, file: LayoutFile) {
        self.save_layout_with(move |arrangement| {
            file.save(arrangement).map_err(|error| error.to_string())
        });
    }

    /// [`Runtime::save_layout_to`], with the write itself given.
    pub(crate) fn save_layout_with<W>(&mut self, write: W)
    where
        W: Fn(&steg_kernel::Arrangement) -> Result<(), String> + Send + 'static,
    {
        self.lock().saver = Some(Saver::start(write));
    }

    /// Run after everything that can mint an identifier: a request and a
    /// new client.
    fn keep_id_mark_ahead(&self) {
        if let Some(mark) = &self.id_mark {
            let next = self.lock().tree.next_id();
            mark.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .keep_ahead(next);
        }
    }

    /// The one entry point a connection's request reaches (TASK-1.44/1.45
    /// will call this once a socket exists). For every method except the
    /// four that start a real program, this delegates straight to the
    /// existing, unchanged [`dispatch::dispatch`] - `dispatch` itself
    /// never touches the launcher or a `PaneHandle`.
    #[must_use]
    pub fn handle(
        &self,
        description: &Description,
        context: &Context,
        request: &Request,
    ) -> Response {
        // Review finding 1: `api.call` must reach the same start-wrapper
        // a direct call does, or a program minted this way is left
        // forever unstarted. Resolved *first*, before anything else -
        // the same ordering `dispatch::dispatch` itself already uses for
        // `api.call` - through `dispatch::resolve_api_call`, the one
        // implementation `dispatch::api::call` also uses, so the
        // selector's own key name (read inside that function, never
        // here) can change (TASK-1.81) with nothing in this file to
        // update. From here on, `resolved` is what every match below
        // reads - never the original `request` - since `request.method`
        // is `"api.call"` itself whenever this branch ran at all.
        let resolved = if request.method == "api.call" {
            match dispatch::resolve_api_call(description, request) {
                Ok(inner) => inner,
                Err(error) => return Response::Error(error),
            }
        } else {
            request.clone()
        };

        let response = self.answer(description, context, &resolved);
        // Here for every method, so that none that changes the layout can be
        // missed.
        {
            let mut state = self.lock();
            window_facts::tell_panes(&mut state);
            save_if_changed(&mut state);
        }
        self.keep_id_mark_ahead();
        // decision-1: a method's `errors` are the codes it can answer with.
        if let Response::Error(error) = &response {
            debug_assert!(
                description.declares_error(&resolved.method, error.code),
                "{} answered {:?}, which it does not declare",
                resolved.method,
                error.code
            );
        }
        response
    }

    /// Answers a request that is not `api.call`, by the method it names.
    fn answer(&self, description: &Description, context: &Context, resolved: &Request) -> Response {
        match resolved.method.as_str() {
            "session.new" | "tab.new" | "pane.split" => {
                self.start_and_dispatch(description, context, resolved)
            }
            "pane.close" | "tab.close" | "session.close" => {
                self.close_and_dispatch(description, context, resolved)
            }
            "pane.start" => self.run_again(description, context, resolved),
            "pane.list" | "pane.show" => self.read_panes(description, context, resolved),
            "server.show" => self.show_server(description, context, resolved),
            "pane.move" => self.move_and_dispatch(description, context, resolved),
            "pane.send" => self.send_and_dispatch(description, context, resolved),
            "pane.capture" => self.capture_and_dispatch(description, context, resolved),
            "pane.page" => self.page_and_dispatch(description, context, resolved),
            "pane.find" => self.find_and_dispatch(description, context, resolved),
            "theme.list" | "theme.show" => self.read_themes(description, resolved),
            _ => {
                // A theme being chosen is read first, with the lock not held.
                let folder = self.themes_folder();
                let chosen = match dispatch::chosen_theme(description, resolved, folder.as_deref())
                {
                    Ok(chosen) => chosen,
                    Err(error) => return Response::Error(error),
                };
                let mut guard = self.lock();
                // One explicit deref first: `&mut guard.tree`/`&mut
                // guard.settings` in the same call would each need their
                // own `DerefMut::deref_mut(&mut guard)`, which the borrow
                // checker cannot prove don't alias even though they
                // project to disjoint fields afterward - deref'ing once
                // up front turns this into plain struct field access,
                // which it can split-borrow normally.
                let state: &mut State = &mut guard;
                let now = Moment::new(Instant::now().duration_since(state.clock_origin));
                let status = events::status_to_be_unset(state, context, resolved, now);
                let before = Arrangement::of(&state.tree);
                let clipboard = events::program_clipboard(state);
                let response = dispatch::dispatch(
                    &mut state.tree,
                    &mut state.settings,
                    description,
                    context,
                    resolved,
                    now,
                );
                if matches!(response, Response::Ok(_)) {
                    reapply_every_sized_tab(state);
                    if matches!(resolved.method.as_str(), "tab.focus" | "pane.focus") {
                        // A focus can end a fill, which the focus event does not tell of.
                        let now = Arrangement::of(&state.tree);
                        arrangement::emit_layout_changes(state, &before, &now);
                        emit_focus_event(state, context, resolved);
                    } else {
                        arrangement::emit_changes(state, &before);
                    }
                    // Before the event, so that who hears it reads the new colours.
                    if let Some(chosen) = chosen {
                        state.themes.keep(chosen.name, chosen.colours);
                    }
                    state.themes.drop_unnamed(&state.settings);
                    // Before the reply is queued, so no copy is sent after it (R4).
                    events::program_clipboard_changed(state, &clipboard);
                    apply_scrollback_limit_locked(state);
                    emit_setting_changed_event(state, resolved);
                    if let Some((pane, before)) = status {
                        events::emit_status_unless(state, pane, before, now);
                    }
                }
                response
            }
        }
    }

    /// `theme.list` and `theme.show`: the folder is read with the state lock not
    /// held, so that a slow one stalls nobody else's typing. `theme.show` takes
    /// the lock first, and briefly, for the colours kept of a chosen theme.
    fn read_themes(&self, description: &Description, request: &Request) -> Response {
        let kept = (request.method == "theme.show")
            .then(|| request.params.get("target")?.as_str())
            .flatten()
            .and_then(|name| self.lock().themes.record(name));
        dispatch::answer_theme(description, request, self.themes_folder().as_deref(), kept)
    }

    fn themes_folder(&self) -> Option<PathBuf> {
        crate::paths::config_dir(&self.login.base_env, &self.login.home)
            .map(|config| config.join("themes"))
    }

    /// `server.show`: the tree's own answer, with what became of the layout
    /// found at start and whether saving it is failing, which the tree does
    /// not know.
    fn show_server(
        &self,
        description: &Description,
        context: &Context,
        request: &Request,
    ) -> Response {
        let mut guard = self.lock();
        let state: &mut State = &mut guard;
        let now = Moment::new(Instant::now().duration_since(state.clock_origin));
        match dispatch::dispatch_raw(
            &mut state.tree,
            &mut state.settings,
            description,
            context,
            request,
            now,
        ) {
            Ok(mut outcome) => {
                if let Outcome::ServerRecord(record) = &mut outcome {
                    state.found.report(record);
                    if let Some(failure) = state.saver.as_ref().and_then(Saver::failure) {
                        record.save_error = failure;
                    }
                    // A server that saves, and is not failing to, is one a restart brings the
                    // layout back from.
                    record.restores = state.saver.is_some() && record.save_error.is_empty();
                }
                Response::Ok(outcome.into_value())
            }
            Err(error) => Response::Error(error),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Applies the limit the `scrollback-lines` setting has: panes made from now on keep it, and
/// each pane that keeps less is raised to it. The one place a new value reaches panes.
fn apply_scrollback_limit_locked(state: &mut State) {
    let lines = state
        .settings
        .value_of("scrollback-lines")
        .ok()
        .and_then(|value| value.parse().ok());
    if let Some(lines) = lines {
        for pane in state.tree.apply_scrollback_limit(lines) {
            if let Some(handle) = state.panes.get(&pane) {
                handle.raise_scrollback_limit(lines);
            }
        }
    }
}

/// Dropping a `Runtime` stops it (review finding 3) - the safer of the
/// two choices named in the review (stop automatically, or refuse to
/// drop while something is still running): a caller that forgets the
/// explicit call, or drops a `Runtime` on an error path, still ends every
/// running program and joins every thread rather than leaking them
/// silently. `stop`'s own `Option`-wrapped fields make this safe to run
/// twice - an explicit `stop()` followed by this `drop` finds nothing
/// left to do.
impl Drop for Runtime {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::Runtime;
    use super::testing::{TEST_GRACE, TEST_TICK, login, test_random};
    use crate::id_mark::{self, BLOCK};
    use crate::pty::RealLauncher;
    use crate::test_support::{ScopedTempDir, run_bounded};
    use std::time::Duration;

    /// What a panic inside one connection's call to `Runtime::handle`
    /// (TASK-1.45 §5) actually rests on: `Runtime::lock`'s own existing
    /// `unwrap_or_else(PoisonError::into_inner)`. Proved directly, one
    /// layer down from a real connection (which this task adds no
    /// deliberate panic-injection hook to simulate end-to-end, the same
    /// reasoning TASK-1.44's review gave for rejecting a shipped
    /// test-only hook): poison the lock for real, on another thread, then
    /// confirm a subsequent call through the public `Runtime::handle`
    /// still succeeds rather than hanging or propagating the poison.
    #[test]
    fn a_panic_while_holding_the_lock_does_not_poison_a_later_call() {
        let runtime = Runtime::new(
            std::sync::Arc::new(RealLauncher::default()),
            login(),
            TEST_GRACE,
            TEST_TICK,
            test_random(),
        );

        let state_handle = std::sync::Arc::clone(&runtime.state);
        // Bounded (TASK-1.137): the join's own `Result` is what the
        // assertion below inspects (the thread really did panic), so
        // this needs `run_bounded`'s own return value rather than a
        // plain `.expect()` inside the closure.
        let panicked = run_bounded(
            "the spawned thread to end after panicking",
            std::time::Duration::from_secs(5),
            move || {
                std::thread::spawn(move || {
                    let _guard = state_handle.lock().unwrap();
                    panic!("a bug inside a request handler, simulated for this test");
                })
                .join()
            },
        );
        assert!(
            panicked.is_err(),
            "the spawned thread really did panic while holding the lock"
        );

        let description = steg_sdk::description();
        let context = crate::dispatch::Context::none();
        let response = runtime.handle(
            &description,
            &context,
            &steg_sdk::Request {
                method: "session.list".to_string(),
                params: serde_json::Map::new(),
            },
        );
        match response {
            steg_sdk::Response::Ok(value) => assert_eq!(value, serde_json::json!([])),
            steg_sdk::Response::Error(error) => {
                panic!("expected Ok after recovering from the poison, got {error:?}")
            }
        }
    }

    #[test]
    fn the_themes_folder_is_read_without_the_state_lock() {
        let runtime = Runtime::new(
            std::sync::Arc::new(RealLauncher::default()),
            login(),
            TEST_GRACE,
            TEST_TICK,
            test_random(),
        );
        let state_handle = std::sync::Arc::clone(&runtime.state);
        let held = state_handle.lock().unwrap();
        // The runtime is handed back, since dropping it takes the lock.
        let (response, _runtime) = run_bounded(
            "theme.list while the state lock is held",
            Duration::from_secs(5),
            move || {
                let request = steg_sdk::Request {
                    method: "theme.list".to_string(),
                    params: serde_json::Map::new(),
                };
                let response = runtime.read_themes(&steg_sdk::description(), &request);
                (response, runtime)
            },
        );
        drop(held);
        assert!(
            matches!(response, steg_sdk::Response::Ok(_)),
            "{response:?}"
        );
    }

    /// A runtime whose identifiers have used half of the block its mark
    /// reserves, with that mark's file and the first identifier reserved.
    fn with_half_a_block_used(temp: &ScopedTempDir) -> (Runtime, std::path::PathBuf, u64) {
        let mut runtime = Runtime::new(
            std::sync::Arc::new(RealLauncher::default()),
            login(),
            TEST_GRACE,
            TEST_TICK,
            test_random(),
        );
        let folder = temp.path().join("steg");
        let (first, mark) = id_mark::reserve(Some(&folder), "ids", Duration::from_secs(1));
        runtime.start_ids_at(first, mark);
        runtime.lock().tree.set_first_id(first + BLOCK / 2);
        (runtime, folder.join("ids"), first)
    }

    #[test]
    fn a_request_keeps_the_identifier_mark_ahead() {
        let temp = ScopedTempDir::new("mark-after-request");
        let (mut runtime, file, first) = with_half_a_block_used(&temp);

        let _ = runtime.handle(
            &steg_sdk::description(),
            &crate::dispatch::Context::none(),
            &steg_sdk::Request {
                method: "session.list".to_string(),
                params: serde_json::Map::new(),
            },
        );
        runtime.finish_id_mark(); // waits for the write

        assert_eq!(
            std::fs::read_to_string(file).unwrap(),
            (first + BLOCK / 2 + BLOCK).to_string()
        );
    }

    #[test]
    fn a_new_client_keeps_the_identifier_mark_ahead() {
        let temp = ScopedTempDir::new("mark-after-client");
        let (mut runtime, file, first) = with_half_a_block_used(&temp);

        let _ = runtime.connect_client(steg_sdk::ClientKind::Cli, None);
        runtime.finish_id_mark(); // waits for the write

        // The client took one identifier before the mark was looked at.
        assert_eq!(
            std::fs::read_to_string(file).unwrap(),
            (first + BLOCK / 2 + 1 + BLOCK).to_string()
        );
    }

    #[test]
    fn runtime_new_does_not_panic_and_starts_empty() {
        let runtime = Runtime::new(
            std::sync::Arc::new(RealLauncher::default()),
            login(),
            TEST_GRACE,
            TEST_TICK,
            test_random(),
        );
        let description = steg_sdk::description();
        let context = crate::dispatch::Context::none();
        let response = runtime.handle(
            &description,
            &context,
            &steg_sdk::Request {
                method: "session.list".to_string(),
                params: serde_json::Map::new(),
            },
        );
        match response {
            steg_sdk::Response::Ok(value) => assert_eq!(value, serde_json::json!([])),
            steg_sdk::Response::Error(error) => panic!("expected Ok, got {error:?}"),
        }
    }
}
