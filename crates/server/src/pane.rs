//! A pane's program: the thread that owns its terminal and runs its
//! program, for the pane's whole life (TASK-1.40).
//!
//! One OS thread per pane, created once (by [`start`]) and alive until
//! [`PaneHandle::shutdown`] - not one thread per program run, because the
//! kernel's `Terminal` is created on it, must never move
//! (decision-3 section 7: every engine handle is `!Send + !Sync`), and
//! must outlive a restart (R97: "keeps what it printed"). While a program
//! is running, one more short-lived relay thread is spawned for that run
//! alone: it blocks reading the pseudo-terminal, forwards bytes to the
//! pane's own thread as they arrive, and - on end-of-file - waits for the
//! exit code and forwards that too, then ends (the same shape
//! `spikes/task-1.2-wire-protocol/probe-server/src/pty.rs` already uses).
//! Another writes what the program is sent (`crate::program_input`).
//!
//! Opening the pseudo-terminal and spawning the process both happen
//! synchronously, on whichever thread calls [`start`] or
//! [`PaneHandle::restart`] - never inside a spawned thread - so a bad
//! command is a plain `Result` to that caller, not something that has to
//! escape a thread it can't join synchronously.
//!
//! `Tree` (the kernel) lives on the server's own control thread, a
//! different thread entirely: the two sides talk only over
//! [`PaneHandle`]'s commands and the [`PaneEvent`]s this module sends out,
//! both `Send`, so the `!Send` engine never has to cross a boundary.
//!
//! **Ending a running program** (TASK-1.78, closing the gap TASK-1.40/1.76
//! left named): [`PaneHandle::signal_hangup`]/[`signal_kill`][PaneHandle::signal_kill]
//! send a real `SIGHUP`/`SIGKILL` to the run's whole process group,
//! straight to the OS (`crate::signal::send`) via the pid [`start`]/
//! [`PaneHandle::restart`] read off the child before it moved into
//! [`spawn_relay`] - not through this module's own command queue, and not
//! through `portable_pty::ChildKiller` (its own clone sends `SIGHUP` by
//! pid alone, with no escalation and no group - confirmed from
//! `portable-pty` 0.9.0's `lib.rs`, correcting both TASK-1.40's and
//! TASK-1.76's notes, which cited `unix.rs`). [`PaneHandle::await_exit`]
//! is the other half: it waits for the run's own real exit (whether it
//! came from one of those signals or the program ending on its own) -
//! `Runtime::force_end` orchestrates both across however many panes are
//! in a forced close's scope, with one shared grace window, not one per
//! pane - then [`PaneHandle::settle_worker`]/[`join_worker`][PaneHandle::join_worker]
//! end the worker thread itself.
//!
//! **[`RunGate`]** (TASK-1.78's review, finding 1) is what makes the
//! signal and the wait exact, not approximate: the relay thread is the
//! only thread that ever reaps a run's process, and it only ever does so
//! while holding `RunGate`'s own lock - so a signal, or a wait, that also
//! takes that lock before reading the pid can never race the reap. See
//! `RunGate`'s own doc for why, and `spawn_relay`'s for how the reap
//! itself is done without ever blocking inside that lock.

use std::convert::Infallible;
use std::io::{Read, Write};
use std::os::unix::process::ExitStatusExt as _;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use nix::sys::signal::Signal;
use steg_kernel::{CommandMark, Terminal};
use steg_sdk::{
    Connection, EndReason, FindPosition, Found, KeyModifiers, MAX_PAYLOAD, Page, PaneId, RowId,
    Screen, ScreenUpdate, Size, ThemeColours,
};

use crate::error::Error;
use crate::fit;
use crate::front::{Front, Groups};
use crate::outbound::{EnqueueDataError, Outbound};
use crate::process;
use crate::program_input::{Intake, ProgramInput};
use crate::pty::{LaunchSpec, ProgramLauncher, SpawnedProgram};
use crate::signal;

/// A new pane's size when nothing has ever declared one for its tab
/// (TASK-1.76 AC #3) - no client has reported a real size yet (no
/// `client` dispatch method exists), so this is a stated literal, not a
/// computed guess.
pub const DEFAULT_PANE_SIZE: (u16, u16) = (80, 24);

/// How long the worker waits to join a run's relay thread once its own
/// `Exited` has arrived - short, because by that point the relay thread
/// is already on its way out (`Exited` is the last thing it sends before
/// returning): this is a hard guarantee, not a real wait for anything to
/// happen.
const RELAY_JOIN_TIMEOUT: Duration = Duration::from_secs(2);

/// How long [`CaptureSender::capture`] waits for the pane's worker thread
/// to answer a `pane.capture` request (TASK-1.139, AC #2) - bounded, so
/// a stuck worker never blocks its caller for good, but generous: a
/// timeout here has no good fallback (there is no stale value to answer
/// with), so this only ever has to be long enough that a
/// busy-but-not-stuck worker still answers within it. The read itself is
/// a small part of it: [`Terminal::text`] of 9,500 rows, each 1,000
/// columns of text, takes under 0.1 s in a debug build. The rest is for a
/// worker busy with something ahead of the `Capture` command in its own
/// queue (a program printing a lot).
/// `pub(crate)`, not private like its siblings here: `Runtime::
/// capture_and_dispatch` (`crates/server/src/runtime/input.rs`) is the
/// caller, in a different module.
pub(crate) const CAPTURE_TIMEOUT: Duration = Duration::from_secs(5);

/// How long [`PageSender::page`] waits for the pane's worker thread to
/// answer a `pane.page` request (this intent's own task 04) - the same
/// reasoning [`CAPTURE_TIMEOUT`] gives, for one `Terminal::page` call, so
/// this reuses that value rather than inventing a second one. `pub(crate)`, not private like its
/// siblings here: `Runtime::page_and_dispatch`
/// (`crates/server/src/runtime/input.rs`) is the caller, in a different
/// module.
pub(crate) const PAGE_TIMEOUT: Duration = CAPTURE_TIMEOUT;

/// How long [`FindSender::find`] waits for the pane's worker thread. One part takes
/// milliseconds; the rest is for a worker busy with something ahead of it, as with
/// [`CAPTURE_TIMEOUT`].
pub(crate) const FIND_TIMEOUT: Duration = CAPTURE_TIMEOUT;

/// How often [`spawn_relay`] polls `portable_pty::Child::try_wait` while
/// waiting to reap a run that the pty's own end-of-file has not yet
/// proven exited (TASK-1.78's review, finding 1 - see `spawn_relay`'s own
/// comment for why `try_wait`, not a blocking `wait`, is what closes the
/// signal race). Short, because in the overwhelming common case the
/// *first* call, right after that end-of-file, already finds the process
/// a zombie - the kernel has almost always finished tearing it down well
/// before or by the moment its pty slave side closes - so this interval
/// is rarely slept even once in practice.
const REAP_POLL_INITIAL_INTERVAL: Duration = Duration::from_millis(5);

/// Where [`REAP_POLL_INITIAL_INTERVAL`]'s own doubling (TASK-1.78's
/// review, a nit of the engineer's own) stops: a program that detaches
/// from its terminal while it keeps running (closes its own pty slave
/// side, which is what produces the end-of-file `spawn_relay` reacts to,
/// without the process itself ever exiting - a daemonising script is the
/// ordinary example) would otherwise be polled at `REAP_POLL_INITIAL_
/// INTERVAL`'s own cadence for as long as it lives, one thread per pane.
/// Doubling from 5ms up to this cap costs five extra polls (5, 10, 20,
/// 40, 80ms - about 155ms total) over the overwhelmingly common case
/// where the first poll already finds a zombie, then settles here: at
/// most 100ms added before such a pane's own eventual, real exit is
/// noticed, once the ramp is past - the residual this backoff leaves
/// deliberately, not removed, since reaping at all still only needs to
/// happen once, however late.
const REAP_POLL_MAX_INTERVAL: Duration = Duration::from_millis(100);

/// The doubling itself, pulled out as a pure function so it has its own
/// test independent of a real sleeping thread: `current`'s next interval,
/// doubled and capped at [`REAP_POLL_MAX_INTERVAL`].
fn next_reap_poll_interval(current: Duration) -> Duration {
    (current * 2).min(REAP_POLL_MAX_INTERVAL)
}

/// The run-ending synchronisation TASK-1.78's review (finding 1) asked
/// for, closing a real race rather than narrowing it: a signal sent to a
/// pid the OS has already reaped-and-reused, and `force_end`'s own wait
/// (`PaneHandle::await_exit`) timing a pane out as a "straggler" purely
/// because its real `Exited` is stuck behind a flooding run's own
/// backlog of `PtyBytes` on the worker's command queue - not because the
/// program is actually still alive.
///
/// The relay thread is the only thread that ever reaps a run's child
/// (`spawn_relay`'s own `try_wait` loop, never a blocking `wait`), and it
/// only ever does so *while holding this lock* - so [`PaneHandle::
/// signal_hangup`]/[`signal_kill`], which also take this same lock before
/// reading the pid and keep it held across the signal call itself, can
/// never observe a pid the relay thread is concurrently reaping, nor one
/// it already has: either the signal is sent first, to a pid that is at
/// least still unreaped (and so not yet eligible for the OS to reuse) at
/// that exact instant, or the reap is recorded first and no signal is
/// sent to that pid again. `generation` is bumped on every `start`/
/// `restart`, never on an exit, so a relay thread for an old run - not
/// reachable today by any path this crate builds, see `PaneHandle::
/// restart`'s own doc for why, but checked rather than assumed - can
/// never clobber a newer run's own live pid: it only marks dead if its
/// own generation is still the current one. [`PaneHandle::await_exit`]
/// waits on `changed`, so it too never goes through the worker's own
/// command queue - the exact mechanism finding 1's "misclassified
/// straggler" was about.
struct RunGate {
    state: Mutex<GateState>,
    changed: Condvar,
}

struct GateState {
    generation: u64,
    pid: Option<u32>,
    // `closing-an-idle-pane/01`: the current run's own pty-level
    // foreground-process-group reader (`pty::SpawnedProgram::
    // foreground_pgid`), read synchronously under this same lock by
    // [`RunGate::has_foreground_job`] - never through the worker's
    // command queue, the same reason `pid` above already is.
    foreground_pgid: Option<Box<dyn Fn() -> Option<i32> + Send>>,
}

impl RunGate {
    fn new() -> Self {
        Self {
            state: Mutex::new(GateState {
                generation: 0,
                pid: None,
                foreground_pgid: None,
            }),
            changed: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, GateState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts a new run: bumps the generation and records its pid (if
    /// the OS gave one) and its own foreground-process-group reader,
    /// returning the new generation for the relay thread this run's own
    /// spawn is about to start with ([`spawn_relay`]'s own `generation`
    /// parameter). `foreground_pgid` is always given, even for a command
    /// pane that never restarts (`PaneHandle::restart`'s own doc) -
    /// this is the one call every pane's spawn goes through.
    fn begin_run(
        &self,
        pid: Option<u32>,
        foreground_pgid: Box<dyn Fn() -> Option<i32> + Send>,
    ) -> u64 {
        let mut state = self.lock();
        state.generation += 1;
        state.pid = pid;
        state.foreground_pgid = Some(foreground_pgid);
        state.generation
    }

    /// Whether the current run still has a foreground job
    /// (`closing-an-idle-pane/01`, area of concern C2): `false` only
    /// when a run is recorded, its own foreground-process-group reader
    /// is recorded too, and the reader's current answer is still that
    /// run's own pid (a shell pane back at its own prompt, which owns
    /// the pty's foreground process group itself). `true` for
    /// everything else, including no current run and an unreadable
    /// foreground group (`None` either way): the conservative read, so
    /// an unreadable foreground group is treated as "something is
    /// running," never as idle.
    ///
    /// [`RunGate::signal_if_alive`]'s own shape: lock, read, done. But,
    /// unlike that one, calling `foreground_pgid()` here does do I/O
    /// under this lock (a `tcgetpgrp` through `pty::RealLauncher`'s own
    /// `Mutex`-guarded `master`), cheap and never blocking on anything
    /// else this lock could ever be held across. Lock order is always
    /// this `RunGate`'s own `state` first, then `master`'s; the only
    /// other taker of `master`'s lock is `resize`, which never takes
    /// any lock of its own in turn, so there is no cycle.
    /// `close_and_dispatch` (`closing-an-idle-pane/02`) calls this
    /// while already holding `Runtime`'s own state lock, so the chain
    /// is always `Runtime`'s lock, then this one, then `master`'s,
    /// each acquired and dropped in turn, never nested the other way.
    fn has_foreground_job(&self) -> bool {
        let state = self.lock();
        let (Some(pid), Some(foreground_pgid)) = (state.pid, &state.foreground_pgid) else {
            return true;
        };
        foreground_pgid() != Some(pid as i32)
    }

    /// The folder the current run's own process is in. Read under the lock, so that the pid
    /// cannot have been reaped and reused.
    fn process_folder(&self) -> Option<String> {
        let state = self.lock();
        process::folder(i32::try_from(state.pid?).ok()?)
    }

    /// The current run's own process group and the one in the foreground, if both can be read.
    /// The pane's program leads its own group, so its pid names it.
    fn groups(&self) -> Option<Groups> {
        let state = self.lock();
        let own = i32::try_from(state.pid?).ok()?;
        let front = state.foreground_pgid.as_ref()?()?;
        Some(Groups { own, front })
    }

    /// Signals `sig` to the current run's own pid, if `generation` is
    /// irrelevant here (any live pid is this call's target, whichever
    /// generation it belongs to - there is at most one live run at a
    /// time) and one is actually recorded right now. The send itself
    /// happens *while still holding the lock*, which is what makes this
    /// safe: the relay thread's own reap-and-clear (`spawn_relay`) is
    /// mutually exclusive with this whole check-and-send, not only with
    /// the check.
    fn signal_if_alive(&self, sig: Signal) {
        let state = self.lock();
        if let Some(pid) = state.pid {
            crate::signal::send(pid, sig);
        }
    }

    /// Waits up to `timeout` for the current run to be dead - `true` if
    /// it already was, or became so within the bound; `false` on a real
    /// timeout with it still alive.
    fn await_dead(&self, timeout: Duration) -> bool {
        let guard = self.lock();
        let (guard, _) = self
            .changed
            .wait_timeout_while(guard, timeout, |state| state.pid.is_some())
            .unwrap_or_else(PoisonError::into_inner);
        guard.pid.is_none()
    }
}

impl GateState {
    /// Clears the live pid, but only if `generation` is still the
    /// current one - a no-op otherwise, which is what stops a stale
    /// run's own relay thread (TASK-1.78's review, finding 1's own nit)
    /// from ever clobbering a newer run's live pid. A free method on the
    /// already-locked state, not on `RunGate` itself, because
    /// [`spawn_relay`]'s own reap loop needs to call this from *inside*
    /// a critical section it is already holding for `child.try_wait()`,
    /// not acquire a second one.
    ///
    /// Also clears `foreground_pgid` (`closing-an-idle-pane/01`, review
    /// finding): this run's own `Arc` clone of `master` lives inside
    /// that closure, and on `main` today `master` was owned solely by
    /// the `resize` closure inside `Running`, dropped the moment
    /// `current.take()` runs on `PaneCommand::Exited` - i.e. at program
    /// exit, not at pane close. Leaving `foreground_pgid` set here would
    /// keep that `Arc` (and the pty master, and its `Mutex`) alive past
    /// that point, outliving a run it used to die with, until the next
    /// `begin_run` overwrites it or the whole `PaneHandle` drops.
    fn clear_if_current(&mut self, generation: u64) {
        if self.generation == generation {
            self.pid = None;
            self.foreground_pgid = None;
        }
    }
}

/// Joins `handle` with a bound, rather than waiting on it forever -
/// `thread::JoinHandle` has no built-in timeout, so a watchdog thread does
/// the blocking join and this blocks on a bounded `recv_timeout` for it
/// instead, never a sleep loop. Production code (not test-only): both
/// [`PaneHandle::stop`] and the worker's own handling of
/// [`PaneCommand::Exited`] need a bounded join, for the same reason this
/// module's own tests already did before either existed.
pub(crate) fn join_with_bound(handle: thread::JoinHandle<()>, timeout: Duration) -> bool {
    let (done_tx, done_rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = handle.join();
        let _ = done_tx.send(());
    });
    done_rx.recv_timeout(timeout).is_ok()
}

/// Identifies one attachment, minted by the pane's own worker the moment
/// it registers one (TASK-1.114) - never the connection-supplied `stream`
/// number, which is only unique *within* the connection that minted it:
/// two different connections attached to this same pane can (and, proven
/// by TASK-1.114's own two-client test, did) both mint `stream == 1` for
/// their own first attachment, and `PaneCommand::Arm`/`Detach` matching
/// on the bare `stream` number alone found whichever entry happened to
/// come first in `attachments`, regardless of which connection the
/// message actually came from - silently arming (or detaching) the wrong
/// one. A worker-local counter, starting at 0 and bumped on every
/// `PaneCommand::Attach` for this pane's whole life, is unique across
/// every connection that has ever attached here, which `stream` alone
/// never promised.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct AttachmentId(u64);

/// One client's attachment to this pane's screen (TASK-1.47): its own
/// worker-local [`AttachmentId`], the stream id the frames it is sent are
/// tagged with (connection-local; only ever read back by the connection
/// that minted it), the connection's own outbound queue once it is armed,
/// and whether it holds every row the terminal has reported so far or
/// needs a fresh, full resync before it can resume taking deltas
/// (decision-2 section 6).
///
/// `outbound` starts `None` and is filled in by [`PaneCommand::Arm`],
/// deliberately a later, separate step from [`PaneCommand::Attach`] - see
/// that command's own doc for why, and [`run_tick`]'s own doc for what an
/// unarmed attachment costs (nothing: it is skipped until armed).
struct Attachment {
    id: AttachmentId,
    stream: u32,
    outbound: Option<Arc<Outbound>>,
    caught_up_to: AttachState,
    /// The terminal's size as of this attachment's own last-sent `Screen`
    /// (TASK-1.114; doc-14/R91: "an update... reports the terminal's size
    /// when it changes") - set once, at registration (`PaneCommand::
    /// Attach`'s own screen read, always correct for that moment), and
    /// again whenever this attachment is sent a fresh `Full` (never from
    /// a shared `Delta`, which carries no size of its own - see `Screen`'s
    /// own doc in `steg_sdk::screen` for why). [`run_tick`] treats a stale
    /// value here exactly like [`AttachState::NeedsResync`]: this
    /// attachment's own next payload is a fresh, independent `Full`,
    /// which already carries the current size by construction, rather
    /// than the content-only shared `Delta` every caught-up attachment
    /// would otherwise share.
    last_told_size: Size,
}

/// Whether an attachment is caught up to the terminal's own tracked point
/// (`CaughtUp`, holding the point it was last sent, or registered with),
/// or needs a whole fresh screen before it can resume taking deltas
/// (`NeedsResync` - decision-2 section 6: a full queue, or a stream not
/// yet armed at the moment a tick ran). A `CaughtUp` value that no longer
/// equals the worker's own current tracked point (an attachment that was
/// armed after one or more ticks it took no part in) is treated exactly
/// like `NeedsResync` by [`run_tick`] - the two are not told apart there,
/// since "caught up to a stale point" and "needs a resync" call for the
/// identical fresh-screen response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AttachState {
    CaughtUp(u64),
    NeedsResync,
    /// The attach reply had no room for every row (`crate::fit`), so what this attachment holds
    /// is wrong until the rest is sent, even if nothing on the screen changes. [`run_tick`]
    /// sends it on the first tick after arming, without waiting for a change.
    HoldsPart,
}

/// The most bytes of screen an attach reply carries. The rest of the frame is for what the reply
/// wraps it in (`Control::Reply` around `PaneAttached`), which is far smaller.
const ATTACH_SCREEN_LIMIT: usize = MAX_PAYLOAD - 1024;

/// Encodes `update` as the frames that carry it on `stream`, in order.
fn update_frames(stream: u32, update: &ScreenUpdate, knows_size: bool) -> Vec<Vec<u8>> {
    frames_of(stream, fit::payloads(update, knows_size, MAX_PAYLOAD))
}

fn frames_of(stream: u32, payloads: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    payloads
        .into_iter()
        .map(|payload| {
            Connection::stream_control(stream, payload)
                .expect("fit::payloads keeps every payload within MAX_PAYLOAD")
        })
        .collect()
}

/// What happened to a pane's program, reported out of its worker thread.
/// TASK-1.41 reads this to compute richer status; TASK-1.46 forwards it as
/// an event to clients.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneEvent {
    /// The program running in `pane` ended with `exit_code`.
    Exited {
        /// The pane whose program ended.
        pane: PaneId,
        /// The exit code the program ended with.
        exit_code: i32,
    },
    /// A typed command started producing output in `pane` (OSC 133 `C`;
    /// [`CommandMark::OutputStarted`]; TASK-1.84).
    CommandOutputStarted {
        /// The pane whose terminal reported the mark.
        pane: PaneId,
    },
    /// A typed command ended in `pane` (OSC 133 `D`; `CommandMark::Ended`;
    /// TASK-1.84), with `exit_code` exactly as the mark carried it (`None`
    /// for a bare `D`, or one the engine's own parser could not read).
    CommandEnded {
        /// The pane whose terminal reported the mark.
        pane: PaneId,
        /// The command's exit code, if the shell reported one.
        exit_code: Option<i32>,
    },
    /// What is in front in `pane` changed ([`crate::front`]).
    TitleChanged {
        /// The pane.
        pane: PaneId,
        /// Its new title: `None` when its own program is in front and has set none.
        title: Option<String>,
    },
    /// The folder `pane` is in changed ([`crate::front`]).
    CwdChanged {
        /// The pane.
        pane: PaneId,
        /// The new folder.
        cwd: String,
    },
    /// The folder the operating system says `pane`'s own process is in changed, whatever any
    /// program reported ([`crate::front`]).
    ProcessFolderChanged {
        /// The pane.
        pane: PaneId,
        /// The folder.
        folder: String,
    },
    /// The program in `pane` asked to have text copied (OSC 52). The text is in `slot`, not
    /// here, and a newer copy replaces it there until it is taken.
    Copied {
        /// The pane whose terminal was asked.
        pane: PaneId,
        /// The pane's one waiting copy.
        slot: CopySlot,
    },
    /// `pane`'s pseudo-terminal did not open on the first try, but did
    /// succeed after `attempts` attempts in total (TASK-1.112) - a retry
    /// is never silent. Not sent at all when `attempts` would be `1`
    /// (no retry needed).
    OpenRetried {
        /// The pane whose pseudo-terminal needed more than one attempt to
        /// open.
        pane: PaneId,
        /// How many attempts the open took in total, including the one
        /// that finally succeeded - always greater than `1`.
        attempts: u32,
    },
}

/// The one copy a pane has waiting to be sent, shared between its worker and whoever applies
/// its events. One is waiting at most, so a program that copies without stopping cannot pile
/// texts up. Two are equal when they are the same slot, and `Debug` shows no text.
#[derive(Clone, Default)]
pub struct CopySlot(Arc<Mutex<Option<String>>>);

impl CopySlot {
    /// Leaves `text` to be taken, replacing any still waiting. `true` if none was, so whoever
    /// takes it has yet to be told.
    pub(crate) fn put(&self, text: String) -> bool {
        self.lock().replace(text).is_none()
    }

    /// Takes the waiting copy, if there is one.
    pub(crate) fn take(&self) -> Option<String> {
        self.lock().take()
    }

    /// Nothing is done under this lock that can leave the value half written.
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl std::fmt::Debug for CopySlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CopySlot")
    }
}

impl PartialEq for CopySlot {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for CopySlot {}

/// What `pane.send` sends. Never finished key bytes: the pane's thread turns names into bytes,
/// because they depend on what the program asked for.
pub(crate) enum SendInput {
    /// Text, sent as given.
    Text(String),
    /// Keys by name (each one of [`steg_sdk::key_names`]), written as one piece.
    Keys(Vec<String>),
}

/// The bytes of `input` for the program in `terminal`. A name no key has sends nothing at all.
fn input_bytes(input: SendInput, terminal: &mut Terminal) -> Vec<u8> {
    match input {
        SendInput::Text(text) => text.into_bytes(),
        SendInput::Keys(names) => {
            let application = terminal.application_cursor_keys().unwrap_or(false);
            let disambiguate = terminal.disambiguates_keys();
            names
                .iter()
                .map(|name| key_bytes(name, application, disambiguate))
                .collect::<Option<Vec<_>>>()
                .unwrap_or_default()
                .concat()
        }
    }
}

/// The bytes of the key `name`, as a person's keyboard would send them to a program that has
/// asked for these, or `None` for a name [`steg_sdk::key_names`] does not list.
fn key_bytes(name: &str, application_cursor_keys: bool, disambiguate: bool) -> Option<Vec<u8>> {
    // Only a listed name is a key: the encoder takes any key with any modifiers.
    steg_sdk::named_key_bytes(name, false)?;
    let none = KeyModifiers::default();
    let (key, modifiers) = match name.split_once('+') {
        Some(("ctrl", key)) => (
            key,
            KeyModifiers {
                control: true,
                ..none
            },
        ),
        Some(("shift", key)) => (
            key,
            KeyModifiers {
                shift: true,
                ..none
            },
        ),
        _ => (name, none),
    };
    steg_sdk::encode_key(key, modifiers, application_cursor_keys, disambiguate)
}

/// The answer to a [`PaneCommand::Send`] that is already queued.
pub(crate) struct PendingSend(mpsc::Receiver<Intake>);

impl PendingSend {
    /// # Errors
    ///
    /// Returns [`Error::Timeout`] if the pane's thread did not answer within `timeout`, or
    /// [`Error::PaneGone`] if it went without answering. Either way the input may still arrive.
    pub(crate) fn wait(self, timeout: Duration) -> Result<Intake, Error> {
        self.0.recv_timeout(timeout).map_err(|error| match error {
            RecvTimeoutError::Timeout => Error::Timeout,
            RecvTimeoutError::Disconnected => Error::PaneGone,
        })
    }
}

/// A command sent to a pane's worker thread. Private: [`PaneHandle`] is
/// the only public surface this module offers.
enum PaneCommand {
    /// Whether the pane has the keyboard, for `Terminal::set_keyboard`.
    SetKeyboard(bool),
    /// What a colour question is answered with, for `Terminal::set_theme_colours`.
    SetThemeColours(ThemeColours),
    /// A higher limit of history, for `Terminal::raise_scrollback_limit`.
    RaiseScrollbackLimit(usize),
    /// Bytes for the program's standard input.
    Input(Vec<u8>),
    /// Input from `pane.send`, which is answered with what became of it.
    Send {
        /// What to send.
        input: SendInput,
        /// Where the answer goes.
        reply: Sender<Intake>,
    },
    /// A new size for the terminal and, if a program is running, the
    /// pseudo-terminal underneath it.
    Resize(u16, u16),
    /// Read the terminal's current screen back through this reply
    /// channel.
    Snapshot(Sender<Result<Screen, Error>>),
    /// Reads the terminal's screen, and its scrollback when `scrollback`
    /// is `true`, rendered to plain text, back through this reply channel
    /// (TASK-1.139, `pane.capture`). Handled unconditionally, the same as
    /// [`PaneCommand::Snapshot`] - works whether a program is currently
    /// running, has already ended (doc-2 section 6: a pane's screen and
    /// scrollback stay readable after its program ends), or never ran at
    /// all. Read-only: never arms [`maybe_arm_tick`]'s own periodic
    /// wake-up.
    Capture {
        /// Whether to include scrollback ahead of the screen.
        scrollback: bool,
        /// Whether a line that wrapped is one line.
        unwrap: bool,
        /// Where the rendered text (or an engine failure) is sent back.
        reply: Sender<Result<String, Error>>,
    },
    /// Reads a page of rows by absolute identity, back through this reply
    /// channel (this intent's own task 04, `pane.page`) - the same shape
    /// as [`PaneCommand::Capture`], but answered with `Terminal::page`'s
    /// own typed result directly, rather than rendered to text: handled
    /// unconditionally, the same as [`PaneCommand::Capture`] and for the
    /// same reason (doc-2 section 6: a pane's screen and scrollback stay
    /// readable after its program ends). Read-only: never arms
    /// [`maybe_arm_tick`]'s own periodic wake-up.
    Page {
        /// The first row wanted, by its own absolute identity.
        first: RowId,
        /// How many rows to fetch from there.
        max_rows: u16,
        /// Where the page (or an engine failure) is sent back.
        reply: Sender<Result<Page, Error>>,
    },
    /// Searches one part of the terminal for a text and answers through this channel
    /// (`pane.find`). Read-only and answered whether or not a program runs, as
    /// [`PaneCommand::Page`] is.
    Find {
        /// What to find.
        text: String,
        /// Where to search before, or from the newest row.
        before: Option<FindPosition>,
        /// Where what was found (or an engine failure) is sent back.
        reply: Sender<Result<Found, Error>>,
    },
    /// Resume with a freshly spawned program (a restart): the pieces
    /// [`SpawnedProgram`] splits apart, already spawned on the caller's
    /// thread by [`PaneHandle::restart`] - which also starts the new run
    /// on the shared [`RunGate`] itself, synchronously, before this is
    /// ever sent (see [`PaneHandle::restart`]'s own doc for why a pid is
    /// not carried here too).
    Resume {
        /// Writes to the new program's standard input.
        writer: Box<dyn Write + Send>,
        /// Resizes the new pseudo-terminal.
        resize: Box<dyn Fn(u16, u16) -> Result<(), Error> + Send>,
        /// The new run's relay thread, joined once its own `Exited`
        /// arrives.
        relay_handle: thread::JoinHandle<()>,
        /// How many attempts opening the new run's pseudo-terminal took
        /// (TASK-1.112) - carried here, not read back out of
        /// `SpawnedProgram` a second time, because `PaneHandle::restart`
        /// has already split `SpawnedProgram` apart by the time this is
        /// built. The worker thread sends [`PaneEvent::OpenRetried`] for
        /// this when it is greater than `1`, the same as [`start`] does
        /// for a pane's first run.
        open_attempts: u32,
        /// Where the new run starts.
        folder: String,
        /// The size its pseudo-terminal was opened at.
        size: (u16, u16),
    },
    /// End the worker thread, without touching whatever is running
    /// (`PaneHandle::shutdown`'s own long-named gap: this alone does not
    /// reliably end a still-running program).
    Shutdown,
    /// This pane is being closed (TASK-1.128): no payload, no reply, the
    /// same fire-and-forget shape `PaneHandle::signal_hangup`'s own
    /// command-queue siblings use. Sent by `Runtime::force_end`'s own new
    /// first pass, *before* it signals anything - strictly ordered ahead
    /// of the matching `Exited` this run's eventual death produces, by
    /// construction: the relay thread cannot observe that death and send
    /// `Exited` before the signal that causes it is sent, and the signal
    /// is not sent until this pass's own loop (one send per handle) has
    /// already returned. The worker sets `ended = Some(EndReason::Closed)`
    /// only if nothing has already given it a more specific reason (see
    /// the `Exited` arm's own doc) - never overwrites one.
    MarkClosing,
    /// Replies once the current run has actually ended - immediately,
    /// **and ends the worker thread too**, if nothing is running right
    /// now (TASK-1.78 §1: the immediate-reply branch must still break the
    /// loop, not only the branch that waits for `Exited`, or a run that
    /// ends on its own before this is even read leaves the worker thread
    /// never told to stop). Sends no signal of its own: `PaneHandle::
    /// signal_hangup`/`signal_kill` are separate, so a caller forcing
    /// several panes at once can signal all of them before waiting on
    /// any (`Runtime::force_end`).
    AwaitExit(Sender<()>),
    /// Bytes read from the current run's pseudo-terminal (internal: sent
    /// by this run's relay thread, never by a caller).
    PtyBytes(Vec<u8>),
    /// The current run's program ended with this exit code (internal:
    /// sent by this run's relay thread, never by a caller).
    Exited(i32),
    /// Registers a new attachment to this pane's screen (TASK-1.47): reads
    /// the terminal's current screen for the reply, and registers the
    /// attachment in the worker's own fan-out list, caught up to the
    /// terminal's own tracked point as of this exact read (decision-2
    /// section 3: the stream resumes at this point plus one) - but *not*
    /// yet handed anything to send to. `outbound` starts `None`:
    /// decision-2's own ordering rule ("queue the attach result first,
    /// register the attachment's queue second") is honoured by the caller
    /// sending [`PaneCommand::Arm`] only once it has actually queued the
    /// reply this sends back and opened the stream with the writer - this
    /// command never blocks on that; it answers at once either way.
    Attach {
        /// The new attachment's stream id, already minted by the caller
        /// (a connection concern, not this module's) - connection-local
        /// only; never used by this module to *identify* the attachment
        /// again later (see [`AttachmentId`]'s own doc for why).
        stream: u32,
        /// Where the pane's current screen is sent back, alongside the
        /// [`AttachmentId`] this worker itself mints for it - the caller's
        /// own handle on this attachment for every later `Arm`/`Detach` - and
        /// the number of the run that screen is of.
        reply: Sender<Result<(AttachmentId, Screen, u64), Error>>,
    },
    /// Hands an already-registered attachment the `Outbound` it sends
    /// updates to, once the caller has queued the attach reply and opened
    /// the stream with the writer (decision-2 section 3's ordering rule;
    /// see [`PaneCommand::Attach`]'s own doc). A no-op if `id` is not
    /// currently registered (it was detached before this arrived, or the
    /// `Attach` it answers never reached this worker - `Error::PaneGone`
    /// already covers that case for the caller).
    Arm {
        /// The attachment to arm.
        id: AttachmentId,
        /// The connection's own outbound queue.
        outbound: Arc<Outbound>,
    },
    /// Ends an attachment: no further update is computed or sent for it.
    /// A no-op if `id` is not currently registered.
    Detach {
        /// The attachment to end.
        id: AttachmentId,
    },
    /// How many attachments this pane's own fan-out list currently holds,
    /// read back through this reply channel (TASK-1.47 review): test-only,
    /// since nothing outside a test needs it - the one fact that is true
    /// exactly when a `Detach`, or the sweep `ConnectionCleanup::Drop`
    /// sends in its place, has actually been applied by this worker, not
    /// merely sent.
    #[cfg(test)]
    AttachmentCount(Sender<usize>),
}

/// The standard input, resize handle and relay thread of whichever program is
/// currently running in a pane, if any - no killer here, and no pid
/// either: TASK-1.78 replaces `portable_pty::ChildKiller` (its own clone
/// sends `SIGHUP` by pid alone, with no escalation and no group) with
/// [`RunGate`], shared with the relay thread, never reached through this
/// struct or the command queue (see the module doc and `RunGate`'s own).
/// `relay_handle` is that run's relay thread, joined (bounded,
/// [`join_with_bound`]) once its own [`PaneCommand::Exited`] arrives -
/// not discarded, so a caller can know every thread this run started has
/// actually ended, not merely that a message arrived.
struct Running {
    input: ProgramInput,
    resize: Box<dyn Fn(u16, u16) -> Result<(), Error> + Send>,
    relay_handle: thread::JoinHandle<()>,
}

/// A handle to a pane's worker thread: the pane's whole program-lifecycle
/// surface for later tasks. `send_input`/`snapshot` are what an attached
/// stream calls (TASK-1.47); `resize` is the one call that keeps the
/// kernel `Terminal` and the pseudo-terminal in step (TASK-1.42). `worker`
/// is the worker thread's own handle, joined by [`PaneHandle::join_worker`],
/// not by [`PaneHandle::shutdown`], which stays fire-and-forget exactly
/// as it already was. `gate` is shared with the relay thread
/// ([`RunGate`]'s own doc has the full reasoning) - read (and, for a
/// signal, written-through) directly by [`PaneHandle::signal_hangup`]/
/// [`signal_kill`][PaneHandle::signal_kill]/[`await_exit`][PaneHandle::await_exit],
/// never through `commands`, so none of the three can be delayed behind
/// a flooding run's own backlog of `PtyBytes` on that same queue
/// (TASK-1.78 §1).
pub struct PaneHandle {
    commands: Sender<PaneCommand>,
    launcher: Arc<dyn ProgramLauncher>,
    worker: thread::JoinHandle<()>,
    gate: Arc<RunGate>,
    /// The size the terminal was last given, whether or not a program was running in it.
    size: Mutex<(u16, u16)>,
    /// The worker's waiting copy, to discard it when who may copy changes.
    copies: CopySlot,
}

/// A new run whose program has been spawned, and whose relay waits for `hold` to go.
struct StartedRun {
    resume: PaneCommand,
    hold: Sender<Infallible>,
}

impl PaneHandle {
    /// Drops the copy waiting to be taken, if there is one.
    pub(crate) fn discard_copy(&self) {
        drop(self.copies.take());
    }

    /// The pane's waiting copy, for a test to leave text in.
    #[cfg(test)]
    pub(crate) fn copy_slot(&self) -> CopySlot {
        self.copies.clone()
    }

    /// The folder this pane's own process is in now, `None` when none is running.
    pub(crate) fn process_folder(&self) -> Option<String> {
        self.gate.process_folder()
    }

    /// Sends bytes to the program's standard input, without waiting for
    /// it to read them. A no-op, not an error, if no program is currently
    /// running (between an exit and a restart), or if too much sent
    /// before is still unread ([`crate::program_input`]).
    ///
    /// # Errors
    ///
    /// Returns [`Error::PaneGone`] if the pane's worker thread is no
    /// longer there.
    pub fn send_input(&self, bytes: Vec<u8>) -> Result<(), Error> {
        self.commands
            .send(PaneCommand::Input(bytes))
            .map_err(|_| Error::PaneGone)
    }

    /// Queues `pane.send`'s input behind what was sent before and does not wait, so a caller
    /// can queue under a lock and [`PendingSend::wait`] without it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::PaneGone`], with nothing queued, if the pane's worker thread is no
    /// longer there.
    pub(crate) fn queue_send(&self, input: SendInput) -> Result<PendingSend, Error> {
        let (reply, answer) = mpsc::channel();
        self.commands
            .send(PaneCommand::Send { input, reply })
            .map_err(|_| Error::PaneGone)?;
        Ok(PendingSend(answer))
    }

    /// Says whether the pane has the keyboard. A pane whose worker has gone is nobody to tell.
    pub(crate) fn set_keyboard(&self, has: bool) {
        let _ = self.commands.send(PaneCommand::SetKeyboard(has));
    }

    /// Says what colours a program that asks is told.
    pub(crate) fn set_theme_colours(&self, colours: ThemeColours) {
        let _ = self.commands.send(PaneCommand::SetThemeColours(colours));
    }

    /// Has the pane keep `lines` of history from the output queued after this. A pane whose
    /// worker has gone keeps nothing to raise.
    pub(crate) fn raise_scrollback_limit(&self, lines: usize) {
        let _ = self.commands.send(PaneCommand::RaiseScrollbackLimit(lines));
    }

    /// Resizes the pane's terminal and, if a program is running, the
    /// pseudo-terminal underneath it, together (TASK-1.42).
    ///
    /// # Errors
    ///
    /// Returns [`Error::PaneGone`] if the pane's worker thread is no
    /// longer there.
    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), Error> {
        self.commands
            .send(PaneCommand::Resize(cols, rows))
            .map_err(|_| Error::PaneGone)?;
        *self.size.lock().unwrap_or_else(PoisonError::into_inner) = (cols, rows);
        Ok(())
    }

    /// The size of the pane's own terminal, which is the size to run a program in it at.
    pub(crate) fn size(&self) -> (u16, u16) {
        *self.size.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads the pane's current screen (TASK-1.47 attaches here).
    ///
    /// # Errors
    ///
    /// Returns [`Error::PaneGone`] if the pane's worker thread is no
    /// longer there, or whatever the terminal itself failed with.
    pub fn snapshot(&self) -> Result<Screen, Error> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.commands
            .send(PaneCommand::Snapshot(reply_tx))
            .map_err(|_| Error::PaneGone)?;
        reply_rx.recv().map_err(|_| Error::PaneGone)?
    }

    /// A cheap, cloneable handle onto just this pane's own command
    /// channel, for registering a new attachment to this pane's screen
    /// (TASK-1.47; AC #1, #7) *without* holding anything else while its
    /// own reply is awaited - most importantly, `Runtime`'s state lock,
    /// which a caller reaching this pane through a locked `state.panes.
    /// get(...)` would otherwise still be holding (TASK-1.47 review: a
    /// pane whose worker is busy must never stall every other request on
    /// the server behind the same lock). Cloning `Sender<PaneCommand>` is
    /// cheap (an `Arc` bump inside `std::sync::mpsc`), and pins the
    /// caller to *this* worker's own channel - even if the pane's own id
    /// is later reused by a new pane after the lock is released, a stale
    /// clone still only ever reaches the original worker (or finds it
    /// gone, `Error::PaneGone`), never a different one that happens to
    /// share the same id.
    ///
    /// [`AttachSender::attach`]'s own `AttachmentId`, not `stream`
    /// (a connection concern - the frame tag, connection-local), is what
    /// [`PaneHandle::arm`]/[`PaneHandle::detach`] must be called with
    /// (TASK-1.114: `stream` alone is not unique across different
    /// connections attached to the same pane - see [`AttachmentId`]'s
    /// own doc). Call `arm` once that reply is queued and the stream is
    /// opened with the writer - decision-2 section 3's ordering rule;
    /// see [`PaneCommand::Attach`]'s own doc for why attach and arm are
    /// two separate steps.
    pub(crate) fn attach_sender(&self) -> AttachSender {
        AttachSender(self.commands.clone())
    }

    /// A cheap, cloneable handle onto just this pane's own command
    /// channel, for `pane.capture` (TASK-1.139; AC #2) - the same reason
    /// [`PaneHandle::attach_sender`] exists, and the same shape: a caller
    /// clones this out from under `Runtime`'s state lock, drops the lock,
    /// then calls [`CaptureSender::capture`] unlocked, so a pane whose
    /// worker is busy delays only its own capture, never every other
    /// request on the server.
    pub(crate) fn capture_sender(&self) -> CaptureSender {
        CaptureSender(self.commands.clone())
    }

    /// A cheap, cloneable handle onto just this pane's own command
    /// channel, for `pane.page` (this intent's own task 04) - the same
    /// reason and shape [`PaneHandle::capture_sender`] exists: a caller
    /// clones this out from under `Runtime`'s state lock, drops the lock,
    /// then calls [`PageSender::page`] unlocked, so a pane whose worker is
    /// busy delays only its own page request, never every other request
    /// on the server.
    pub(crate) fn page_sender(&self) -> PageSender {
        PageSender(self.commands.clone())
    }

    /// A handle onto just this pane's command channel, for `pane.find`, cloned under
    /// `Runtime`'s lock and used without it, as [`PaneHandle::page_sender`]'s is.
    pub(crate) fn find_sender(&self) -> FindSender {
        FindSender(self.commands.clone())
    }

    /// Hands an already-registered attachment the `Outbound` it sends
    /// updates to (TASK-1.47) - see [`PaneCommand::Arm`]'s own doc for the
    /// ordering rule this is the second half of. `pub(crate)`, not `pub`:
    /// `Outbound` itself is `pub(crate)` (a server-internal type), so this
    /// is only ever called from this crate's own connection-handling code,
    /// never meaningfully reachable from outside it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::PaneGone`] if the pane's worker thread is no
    /// longer there.
    pub(crate) fn arm(&self, id: AttachmentId, outbound: Arc<Outbound>) -> Result<(), Error> {
        self.commands
            .send(PaneCommand::Arm { id, outbound })
            .map_err(|_| Error::PaneGone)
    }

    /// Ends an attachment (TASK-1.47): no further update is computed or
    /// sent for it. Not an error if it is already gone - detaching twice,
    /// or detaching an id the worker never armed, both leave the pane
    /// exactly as the caller wanted it: nothing more sent there.
    ///
    /// # Errors
    ///
    /// Returns [`Error::PaneGone`] if the pane's worker thread is no
    /// longer there.
    pub(crate) fn detach(&self, id: AttachmentId) -> Result<(), Error> {
        self.commands
            .send(PaneCommand::Detach { id })
            .map_err(|_| Error::PaneGone)
    }

    /// How many attachments this pane's own fan-out list currently holds
    /// (TASK-1.47 review) - test-only; see [`PaneCommand::AttachmentCount`]'s
    /// own doc. `0` if the worker is already gone: nothing is left
    /// attached to a pane with no worker, whatever this call's own reply
    /// channel says.
    #[cfg(test)]
    pub(crate) fn attachment_count(&self) -> usize {
        let (reply_tx, reply_rx) = mpsc::channel();
        if self
            .commands
            .send(PaneCommand::AttachmentCount(reply_tx))
            .is_err()
        {
            return 0;
        }
        reply_rx.recv().unwrap_or(0)
    }

    /// Runs the pane's program again (R97): a new pseudo-terminal and a
    /// new process, spawned synchronously on this call - a bad command is
    /// a plain `Err` right here - but the *same* `Terminal`, which keeps
    /// what it already printed and is otherwise as new ([`Terminal::
    /// start_again`]). This is only the server's half: the caller has seen
    /// that the pane has ended, and tells the kernel
    /// (`steg_kernel::Tree::restart_program`) once this has worked.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Pty`] if the new pseudo-terminal could not be
    /// opened or the program could not be spawned, or [`Error::PaneGone`]
    /// if the pane's worker thread is no longer there, in which case the new
    /// program has been ended again.
    pub fn restart(&self, spec: LaunchSpec) -> Result<(), Error> {
        let run = self.start_run(spec)?;
        self.resume(run)
    }

    /// Spawns the new run's program and its relay, which reads nothing yet.
    fn start_run(&self, spec: LaunchSpec) -> Result<StartedRun, Error> {
        let spawned = self.launcher.spawn(&spec)?;
        // Starts the new run on the shared `RunGate` *before* `Resume` is
        // even sent - synchronously, on this caller's own thread, the
        // same as `start` (below) does for the first run. A signal sent
        // in the brief window before the worker itself processes `Resume`
        // still reaches a real, already-spawned process, so this ordering
        // is never observably wrong, only ever slightly ahead of the
        // worker's own bookkeeping - and `begin_run`'s own new generation
        // is what stops a *stale* run's relay thread from ever clobbering
        // this new one (`RunGate`'s own doc; TASK-1.78's review, finding
        // 1's own nit).
        let generation = self
            .gate
            .begin_run(spawned.child.process_id(), spawned.foreground_pgid);
        let (hold, held) = mpsc::channel();
        let relay_handle = spawn_relay(
            spawned.reader,
            spawned.child,
            self.commands.clone(),
            Arc::clone(&self.gate),
            generation,
            held,
        );
        Ok(StartedRun {
            resume: PaneCommand::Resume {
                writer: spawned.writer,
                resize: spawned.resize,
                relay_handle,
                open_attempts: spawned.open_attempts,
                folder: spec.cwd,
                size: spec.size,
            },
            hold,
        })
    }

    /// Tells the worker of the new run, and only then lets its relay go. A quick program's exit
    /// must reach the worker after `Resume`, which would otherwise mark a dead program as
    /// running for good.
    fn resume(&self, run: StartedRun) -> Result<(), Error> {
        let StartedRun { resume, hold } = run;
        let sent = self.commands.send(resume);
        drop(hold);
        let Err(mpsc::SendError(resume)) = sent else {
            return Ok(());
        };
        // The worker is gone, so nothing would ever read this program or end it.
        self.gate.signal_if_alive(Signal::SIGKILL);
        if let PaneCommand::Resume { relay_handle, .. } = resume {
            let _ = join_with_bound(relay_handle, RELAY_JOIN_TIMEOUT);
        }
        Err(Error::PaneGone)
    }

    /// Ends the pane's worker thread. Whatever is currently running loses
    /// its standard input and resize handle when this is dropped, but
    /// that alone does not reliably end a still-running program on this
    /// platform (see `spawn_relay`'s own comment) - a program that has
    /// already ended on its own is reaped cleanly; one that has not keeps
    /// running, with its relay thread blocked for as long as it does.
    /// Ending it outright is [`PaneHandle::signal_hangup`]/`signal_kill`'s
    /// job (TASK-1.78).
    pub fn shutdown(self) {
        let _ = self.commands.send(PaneCommand::Shutdown);
    }

    /// Tells the worker this pane is being closed (TASK-1.128), over the
    /// command queue, not `RunGate` - `Runtime::force_end`'s own new pass
    /// 0, sent before anything else (that pass's own doc on the
    /// `MarkClosing` variant has the full ordering argument). Fire-and
    /// -forget, the same shape as [`PaneHandle::signal_hangup`]: nothing
    /// here waits for an acknowledgement.
    pub(crate) fn mark_closing(&self) {
        let _ = self.commands.send(PaneCommand::MarkClosing);
    }

    /// Signals the run's own process group (if one is running right now)
    /// with the polite signal, `SIGHUP` - straight to the OS
    /// (`crate::signal::send`), through [`RunGate::signal_if_alive`],
    /// never through `commands`, so a backlog of `PtyBytes` the worker
    /// has not drained yet (a flooding program) cannot delay this (module
    /// doc, TASK-1.78 §1), and the signal race the review's finding 1
    /// found cannot happen either (`RunGate`'s own doc). Fire-and-forget:
    /// use [`PaneHandle::await_exit`] to learn whether it worked.
    pub(crate) fn signal_hangup(&self) {
        self.gate.signal_if_alive(Signal::SIGHUP);
    }

    /// Same, `SIGKILL` - the escalation, after a grace period, for a run
    /// that ignored [`PaneHandle::signal_hangup`] (TASK-1.78 §2).
    pub(crate) fn signal_kill(&self) {
        self.gate.signal_if_alive(Signal::SIGKILL);
    }

    /// Waits up to `timeout` for the current run to actually end - `true`
    /// if it did within that bound (including "nothing was running at
    /// all", which answers at once), `false` on a real timeout. Through
    /// [`RunGate::await_dead`], never through `commands`, for the same
    /// reason as [`PaneHandle::signal_hangup`] - a wait that went through
    /// the worker's own queue could time this out purely because a real
    /// `Exited` was still stuck behind a flooding run's own `PtyBytes`
    /// backlog, misclassifying a program that had already ended as a
    /// straggler (the review's finding 1).
    pub(crate) fn await_exit(&self, timeout: Duration) -> bool {
        self.gate.await_dead(timeout)
    }

    /// Whether this pane's current run still has a foreground job
    /// (`closing-an-idle-pane/01`): through [`RunGate::has_foreground_job`],
    /// never through `commands`, for the same reason
    /// [`PaneHandle::signal_hangup`] is - a pane whose worker is busy
    /// (a flooding run's own `PtyBytes` backlog) must never stall this,
    /// or anything else, behind it. Its one production caller is
    /// `Runtime::close_and_dispatch` (`closing-an-idle-pane/02`), which
    /// reads it, per shell pane in a close's own scope, under the same
    /// state lock that already gives it `state.panes` - no new
    /// `PaneCommand`, no round trip through this pane's own worker
    /// thread.
    pub(crate) fn has_foreground_job(&self) -> bool {
        self.gate.has_foreground_job()
    }

    /// Tells the worker thread its current run has ended and waits for
    /// it to acknowledge, bounded - the worker's own `AwaitExit` handling
    /// needs no change for this (TASK-1.78 §1's own fix already made its
    /// "nothing running" branch break the loop). Meaningful only once
    /// [`PaneHandle::await_exit`] has confirmed this via `RunGate` - the
    /// worker's own queue may still be draining a backlog at that point,
    /// which is fine, since nothing here depends on *when* the real exit
    /// was recorded, only that it already was.
    ///
    /// Kept separate from [`PaneHandle::join_worker`] (rather than
    /// folded into it) so a caller settling several panes at once
    /// (`Runtime::force_end`) can do this for every one of them in
    /// parallel, against one shared bound, instead of paying this bound
    /// again for each pane it then joins in turn.
    pub(crate) fn settle_worker(&self, timeout: Duration) -> bool {
        let (reply_tx, reply_rx) = mpsc::channel();
        if self
            .commands
            .send(PaneCommand::AwaitExit(reply_tx))
            .is_err()
        {
            return true;
        }
        reply_rx.recv_timeout(timeout).is_ok()
    }

    /// Consumes the handle: joins its worker thread, bounded. Only
    /// meaningful once [`PaneHandle::settle_worker`] has confirmed the
    /// worker has already been told to stop - calling this first can
    /// time out on a worker still legitimately serving other commands,
    /// which is not a bug in this method itself.
    pub(crate) fn join_worker(self, timeout: Duration) -> bool {
        join_with_bound(self.worker, timeout)
    }
}

/// Sends `PaneCommand::Attach` on `commands` and waits for its reply -
/// shared by [`PaneHandle::attach`] (over its own `&self.commands`) and
/// [`AttachSender::attach`] (over a clone taken out from under whatever
/// lock found the handle), so the two have one definition between them,
/// never two copies that could drift.
fn send_attach(
    commands: &Sender<PaneCommand>,
    stream: u32,
) -> Result<(AttachmentId, Screen, u64), Error> {
    let (reply_tx, reply_rx) = mpsc::channel();
    commands
        .send(PaneCommand::Attach {
            stream,
            reply: reply_tx,
        })
        .map_err(|_| Error::PaneGone)?;
    reply_rx.recv().map_err(|_| Error::PaneGone)?
}

/// A cheap, cloneable handle onto one pane's own command channel
/// (TASK-1.47 review) - see [`PaneHandle::attach_sender`]'s own doc for
/// why this exists: `Runtime::attach_pane` clones one out from under its
/// state lock, drops the lock, then calls [`AttachSender::attach`]
/// unlocked, so a pane whose worker is busy never holds every other
/// request on the server hostage behind the same lock.
#[derive(Clone)]
pub(crate) struct AttachSender(Sender<PaneCommand>);

impl AttachSender {
    /// # Errors
    ///
    /// Returns [`Error::PaneGone`] if the pane's worker thread is no
    /// longer there, or whatever the terminal itself failed with - the
    /// same errors [`PaneHandle::attach`] gives, since this sends the
    /// identical command to the identical channel.
    pub(crate) fn attach(&self, stream: u32) -> Result<(AttachmentId, Screen, u64), Error> {
        send_attach(&self.0, stream)
    }
}

/// A cheap, cloneable handle onto one pane's own command channel
/// (TASK-1.139) - see [`PaneHandle::capture_sender`]'s own doc for why
/// this exists. Unlike [`AttachSender::attach`]'s own deliberately
/// unbounded wait (it must answer with the pane's real screen, with no
/// stale value and no stream to recover on afterward), [`CaptureSender::
/// capture`] is bounded: `pane.capture` has no such constraint, and AC #2
/// asks for a bound by name, so a worker that stays busy past
/// [`CAPTURE_TIMEOUT`] answers [`Error::Timeout`] rather than stalling the
/// caller forever.
#[derive(Clone)]
pub(crate) struct CaptureSender(Sender<PaneCommand>);

impl CaptureSender {
    /// # Errors
    ///
    /// Returns [`Error::PaneGone`] if the pane's worker thread is no
    /// longer there, [`Error::Timeout`] if it did not answer within
    /// `timeout`, or whatever the terminal itself failed with.
    pub(crate) fn capture(
        &self,
        scrollback: bool,
        unwrap: bool,
        timeout: Duration,
    ) -> Result<String, Error> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.0
            .send(PaneCommand::Capture {
                scrollback,
                unwrap,
                reply: reply_tx,
            })
            .map_err(|_| Error::PaneGone)?;
        reply_rx
            .recv_timeout(timeout)
            .map_err(|error| match error {
                // A real timeout: the worker is there, just busy with
                // something ahead of this command in its own queue - the
                // exact busy-vs-gone distinction `Error::Timeout` exists to
                // keep separate from `PaneGone` (review finding 2).
                RecvTimeoutError::Timeout => Error::Timeout,
                // The worker's own reply sender was dropped without ever
                // answering - it panicked or was torn down after this
                // command was already sent, so it really is gone, not busy.
                RecvTimeoutError::Disconnected => Error::PaneGone,
            })?
    }
}

/// A cheap, cloneable handle onto one pane's own command channel (this
/// intent's own task 04) - see [`PaneHandle::page_sender`]'s own doc for
/// why this exists. Bounded the same way [`CaptureSender::capture`] is: a
/// worker that stays busy past [`PAGE_TIMEOUT`] answers [`Error::Timeout`]
/// rather than stalling the caller forever.
#[derive(Clone)]
pub(crate) struct PageSender(Sender<PaneCommand>);

impl PageSender {
    /// # Errors
    ///
    /// Returns [`Error::PaneGone`] if the pane's worker thread is no
    /// longer there, [`Error::Timeout`] if it did not answer within
    /// `timeout`, or whatever the terminal itself failed with.
    pub(crate) fn page(
        &self,
        first: RowId,
        max_rows: u16,
        timeout: Duration,
    ) -> Result<Page, Error> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.0
            .send(PaneCommand::Page {
                first,
                max_rows,
                reply: reply_tx,
            })
            .map_err(|_| Error::PaneGone)?;
        reply_rx
            .recv_timeout(timeout)
            .map_err(|error| match error {
                // Same busy-vs-gone distinction `CaptureSender::capture`'s
                // own identical match gives.
                RecvTimeoutError::Timeout => Error::Timeout,
                RecvTimeoutError::Disconnected => Error::PaneGone,
            })?
    }
}

/// A handle onto one pane's command channel, for `pane.find`
/// ([`PaneHandle::find_sender`]).
#[derive(Clone)]
pub(crate) struct FindSender(Sender<PaneCommand>);

impl FindSender {
    /// # Errors
    ///
    /// Returns [`Error::PaneGone`] if the pane's worker thread is no
    /// longer there, [`Error::Timeout`] if it did not answer within
    /// `timeout`, or whatever the terminal itself failed with.
    pub(crate) fn find(
        &self,
        text: String,
        before: Option<FindPosition>,
        timeout: Duration,
    ) -> Result<Found, Error> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.0
            .send(PaneCommand::Find {
                text,
                before,
                reply: reply_tx,
            })
            .map_err(|_| Error::PaneGone)?;
        reply_rx
            .recv_timeout(timeout)
            .map_err(|error| match error {
                RecvTimeoutError::Timeout => Error::Timeout,
                RecvTimeoutError::Disconnected => Error::PaneGone,
            })?
    }
}

/// Renders a pane's terminal to plain text (TASK-1.139, `pane.capture`): the current screen
/// alone, or - with `scrollback` - everything the terminal is keeping ([`Terminal::text`]),
/// in one read, so there is no seam between scrollback and screen to get wrong. With
/// `unwrap`, the kernel's joining form of each, which knows the width of every cell.
fn render_capture(
    terminal: &mut Terminal,
    scrollback: bool,
    unwrap: bool,
) -> Result<String, Error> {
    match (scrollback, unwrap) {
        (true, false) => Ok(terminal.text()?),
        (true, true) => Ok(terminal.joined_text()?),
        (false, false) => Ok(render_rows(terminal.screen()?.rows)),
        (false, true) => Ok(terminal.joined_screen_text()?),
    }
}

/// One row per line, each row's runs concatenated and trailing whitespace
/// trimmed (TASK-1.139's own choice: doc-2 names no convention for this,
/// and no other reader of a [`Row`] in this codebase needs one), joined
/// by a single `\n` - never a trailing one, so a caller sees exactly as
/// many lines as rows, no more.
fn render_rows(rows: impl IntoIterator<Item = steg_sdk::Row>) -> String {
    rows.into_iter()
        .map(|row| {
            let line: String = row.iter().map(|run| run.text.as_str()).collect();
            line.trim_end().to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Starts a pane's program (doc-9 R13): opens its pseudo-terminal and
/// spawns the process on the calling thread, then creates the pane's own
/// worker thread, which creates the `Terminal`, keeping `scrollback_limit` lines of
/// history, and owns it from here on.
///
/// # Errors
///
/// Returns [`Error::Pty`] if the pseudo-terminal could not be opened or
/// the program could not be spawned, or [`Error::Io`] if the pane's own
/// worker thread could not be created.
pub fn start(
    spec: LaunchSpec,
    pane: PaneId,
    launcher: Arc<dyn ProgramLauncher>,
    events: Sender<PaneEvent>,
    attach_tick: Duration,
    scrollback_limit: usize,
) -> Result<PaneHandle, Error> {
    let spawned = launcher.spawn(&spec)?;
    start_spawned(
        spec,
        spawned,
        pane,
        launcher,
        events,
        attach_tick,
        scrollback_limit,
    )
}

/// [`start`] for a pane whose program could not be started: it prints `why` and
/// ends with status 127, and `launcher` is what a later run of it uses.
pub(crate) fn start_unstartable(
    spec: LaunchSpec,
    why: &str,
    pane: PaneId,
    launcher: Arc<dyn ProgramLauncher>,
    events: Sender<PaneEvent>,
    attach_tick: Duration,
    scrollback_limit: usize,
) -> Result<PaneHandle, Error> {
    let why: String = why
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let said = format!("steg could not start a shell here: {why}\r\n");
    let spawned = SpawnedProgram {
        writer: Box::new(std::io::sink()),
        reader: Box::new(std::io::Cursor::new(said.into_bytes())),
        resize: Box::new(|_, _| Ok(())),
        foreground_pgid: Box::new(|| None),
        child: Box::new(NeverStarted),
        open_attempts: 1,
    };
    start_spawned(
        spec,
        spawned,
        pane,
        launcher,
        events,
        attach_tick,
        scrollback_limit,
    )
}

/// The child of a run with no process.
#[derive(Debug)]
struct NeverStarted;

impl portable_pty::ChildKiller for NeverStarted {
    fn kill(&mut self) -> std::io::Result<()> {
        Ok(())
    }

    fn clone_killer(&self) -> Box<dyn portable_pty::ChildKiller + Send + Sync> {
        Box::new(NeverStarted)
    }
}

impl portable_pty::Child for NeverStarted {
    fn try_wait(&mut self) -> std::io::Result<Option<portable_pty::ExitStatus>> {
        self.wait().map(Some)
    }

    fn wait(&mut self) -> std::io::Result<portable_pty::ExitStatus> {
        Ok(portable_pty::ExitStatus::with_exit_code(127))
    }

    fn process_id(&self) -> Option<u32> {
        None
    }
}

fn start_spawned(
    spec: LaunchSpec,
    spawned: SpawnedProgram,
    pane: PaneId,
    launcher: Arc<dyn ProgramLauncher>,
    events: Sender<PaneEvent>,
    attach_tick: Duration,
    scrollback_limit: usize,
) -> Result<PaneHandle, Error> {
    let (cols, rows) = spec.size;
    // A retry is never silent (TASK-1.112): sent right away, before
    // anything else below - the first thing that could observe this
    // pane at all is this same caller, synchronously, so there is no
    // earlier point to send it from.
    if spawned.open_attempts > 1 {
        let _ = events.send(PaneEvent::OpenRetried {
            pane,
            attempts: spawned.open_attempts,
        });
    }

    let (commands_tx, commands_rx) = mpsc::channel::<PaneCommand>();
    // The gate's own run starts *before* `child` moves into `spawn_relay`,
    // the same ordering `clone_killer` used to need and for the same
    // reason: once `child` is inside the relay thread, nothing outside
    // that thread can reach it through `child` itself. Started right
    // away, on this thread, before the worker thread (which shares the
    // same `Arc`) even exists - TASK-1.78 §1, and `RunGate`'s own doc for
    // the review fix this and `spawn_relay`'s own reaping loop are.
    let gate = Arc::new(RunGate::new());
    let generation = gate.begin_run(spawned.child.process_id(), spawned.foreground_pgid);
    let relay_handle = spawn_relay(
        spawned.reader,
        spawned.child,
        commands_tx.clone(),
        Arc::clone(&gate),
        generation,
        // The worker starts out knowing of this run, so there is nothing to wait for.
        mpsc::channel().1,
    );

    let initial = Running {
        input: ProgramInput::new(spawned.writer),
        resize: spawned.resize,
        relay_handle,
    };

    let front = Front::new(spec.cwd);
    let worker_gate = Arc::clone(&gate);
    // The text a program last asked to copy, until the event thread takes it.
    let copies = CopySlot::default();
    let worker_copies = copies.clone();
    let worker = thread::Builder::new()
        .name(format!("steg-pane-{pane}"))
        .spawn(move || {
            worker_loop(
                commands_rx,
                cols,
                rows,
                Some(initial),
                pane,
                events,
                attach_tick,
                scrollback_limit,
                &worker_gate,
                front,
                &worker_copies,
            );
        })
        .map_err(Error::Io)?;

    Ok(PaneHandle {
        commands: commands_tx,
        launcher,
        worker,
        gate,
        size: Mutex::new((cols, rows)),
        copies,
    })
}

/// How long a program has to write nothing before what it wrote is sent. It has to outlast the
/// gaps inside one redraw, which the pseudo-terminal hands over 1024 bytes at a time, and it is
/// what a key's echo waits (doc-9 R19).
const OUTPUT_PAUSE: Duration = Duration::from_millis(1);

/// The longest a program's synchronised output holds its pane's screen back before what it has
/// written is shown anyway; what Ghostty uses.
const HOLD_LIMIT: Duration = Duration::from_secs(1);

/// The pane's own thread: creates the `Terminal` once, then serves
/// commands until [`PaneCommand::Shutdown`].
///
/// If the `Terminal` cannot be created (only `ghostty-vt` construction
/// failing - no observed case in practice, see `crates/kernel/src/
/// terminal.rs`'s own tests), this returns immediately without serving
/// anything: `commands_rx` is dropped, so the very next call through the
/// `PaneHandle` this pane was given fails with [`Error::PaneGone`] rather
/// than hanging - no panic, and no silent half-working pane.
///
/// **The tick (TASK-1.47): armed only while there is real work for it,
/// never on a fixed cadence.** `next_tick` is `None` whenever nothing
/// attached has output it has not yet seen - which includes every pane
/// with no attachment at all - and the receive below blocks with no
/// timeout in that state, exactly as it always did before this task. A
/// command that could change the screen (`PtyBytes`, `Resize`) arms one
/// deadline, *only* if an armed attachment exists. A resize, like a newly
/// armed attachment, waits `attach_tick` (`maybe_arm_tick`). Output waits
/// only until the program pauses ([`output_deadline`]), and never longer
/// than `attach_tick`. A timeout clears `next_tick` and runs [`run_tick`];
/// nothing re-arms it until the next dirtying command does. This is the
/// whole of "no periodic wake-up": an idle or unattached pane calls
/// `recv()` and nothing else, for ever, until a real command arrives. A
/// look at what is in front ([`crate::front`]) is a second deadline of the
/// same kind, set by output and never by its own passing for long.
#[expect(
    clippy::too_many_arguments,
    reason = "a thread's whole starting state, handed over once by its one caller"
)]
fn worker_loop(
    commands_rx: mpsc::Receiver<PaneCommand>,
    cols: u16,
    rows: u16,
    initial: Option<Running>,
    pane: PaneId,
    events: Sender<PaneEvent>,
    attach_tick: Duration,
    scrollback_limit: usize,
    gate: &RunGate,
    mut front: Front,
    copies: &CopySlot,
) {
    let Ok(mut terminal) = Terminal::new(cols, rows, scrollback_limit) else {
        return;
    };
    let mut current = initial;
    // Which run `current` is, or was the last: counted from 1, as the kernel counts them.
    let mut run: u64 = 1;
    // Set only while an `AwaitExit` is waiting for the current run to
    // actually end (TASK-1.78 §1) - `None` the rest of the time,
    // including whenever nothing is running at all.
    let mut awaiting_exit: Option<Sender<()>> = None;
    // TASK-1.47: every live attachment to this pane's screen, and the
    // terminal's own tracked point as of the last tick this worker ran
    // (`0` - a value `Terminal::changes_since` never hands out itself -
    // meaning "no tick has run yet", the same convention the terminal's
    // own `seq` already uses, read back by `run_tick` below).
    let mut attachments: Vec<Attachment> = Vec::new();
    let mut tracked_seq: u64 = 0;
    // TASK-1.114: this pane's own counter for minting `AttachmentId`s,
    // unique for this pane's whole life - see `AttachmentId`'s own doc
    // for why the connection-supplied `stream` number cannot serve this
    // role on its own.
    let mut next_attachment_id: u64 = 0;
    // `None` until a dirtying command arms it; see this function's own
    // doc for why this, not an unconditional `recv_timeout`, is what
    // makes an idle or unattached pane cost nothing.
    let mut next_tick: Option<Instant> = None;
    // When the output that armed `next_tick` began: `None` when nothing is armed, or a resize
    // or an attachment armed it.
    let mut unsent_since: Option<Instant> = None;
    let mut last_tick: Option<Instant> = None;
    // `None` until this pane has ended for the first time (TASK-1.128) -
    // never reset back to `None` except by `PaneCommand::Resume` (a
    // restart), since a pane does not spontaneously un-end. Read by
    // `PaneCommand::Arm` to answer a late attachment directly, and set
    // either by `PaneCommand::MarkClosing` (before the fact, never
    // overwriting a more specific reason already known) or by the
    // `Exited` arm itself (after the fact, from the real exit code, only
    // if nothing already set it).
    let mut ended: Option<EndReason> = None;

    // The frame a program is holding back, and when it has held it long enough.
    let mut hold: Option<Hold> = None;

    loop {
        // Checked before every command, not only on a timeout: a program that never stops
        // printing leaves no gap for one.
        if front.look_at().is_some_and(|at| at <= Instant::now()) {
            look_in_front(&mut front, gate, pane, &events);
            let was = terminal.disambiguates_keys();
            refresh_keyboard(&mut terminal, || gate.groups(), signal::group_exists);
            if terminal.disambiguates_keys() != was {
                maybe_arm_tick(&mut next_tick, attach_tick, &attachments);
            }
        }
        let now = Instant::now();
        hold = time_hold(hold, terminal.held_frame(), now);
        if hold.is_some_and(|held| held.until <= now) {
            terminal.end_hold();
            hold = None;
            maybe_arm_tick(&mut next_tick, attach_tick, &attachments);
        }
        let hold_ends = hold.map(|held| held.until);
        let deadline = [next_tick, front.look_at(), hold_ends]
            .into_iter()
            .flatten()
            .min();
        let command = match deadline {
            Some(deadline) => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                match commands_rx.recv_timeout(remaining) {
                    Ok(command) => command,
                    Err(RecvTimeoutError::Timeout) => {
                        if next_tick == Some(deadline) {
                            next_tick = None;
                            unsent_since = None;
                            last_tick = Some(Instant::now());
                            run_tick(&mut terminal, &mut tracked_seq, &mut attachments);
                        }
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
            None => match commands_rx.recv() {
                Ok(command) => command,
                Err(_) => break,
            },
        };

        match command {
            PaneCommand::Input(bytes) => {
                if let Some(running) = &current {
                    running.input.write(bytes);
                }
            }
            PaneCommand::Send { input, reply } => {
                // Who is in front may have changed since the program last wrote.
                let was = terminal.disambiguates_keys();
                refresh_keyboard(&mut terminal, || gate.groups(), signal::group_exists);
                if terminal.disambiguates_keys() != was {
                    maybe_arm_tick(&mut next_tick, attach_tick, &attachments);
                }
                let intake = current.as_ref().map_or(Intake::Gone, |running| {
                    running.input.write(input_bytes(input, &mut terminal))
                });
                // Nobody is left to hear it if the caller has stopped waiting.
                let _ = reply.send(intake);
            }
            PaneCommand::SetKeyboard(has) => {
                terminal.set_keyboard(has);
                send_replies(&mut terminal, current.as_ref());
            }
            PaneCommand::SetThemeColours(colours) => terminal.set_theme_colours(colours),
            PaneCommand::RaiseScrollbackLimit(lines) => {
                let _ = terminal.raise_scrollback_limit(lines);
            }
            PaneCommand::Resize(cols, rows) => {
                let _ = terminal.resize(cols, rows);
                if let Some(running) = &current {
                    let _ = (running.resize)(cols, rows);
                }
                send_replies(&mut terminal, current.as_ref());
                maybe_arm_tick(&mut next_tick, attach_tick, &attachments);
            }
            PaneCommand::Snapshot(reply) => {
                let _ = reply.send(terminal.screen().map_err(Error::from));
            }
            PaneCommand::Capture {
                scrollback,
                unwrap,
                reply,
            } => {
                let _ = reply.send(render_capture(&mut terminal, scrollback, unwrap));
            }
            PaneCommand::Page {
                first,
                max_rows,
                reply,
            } => {
                let _ = reply.send(terminal.page(first, max_rows).map_err(Error::from));
            }
            PaneCommand::Find {
                text,
                before,
                reply,
            } => {
                let _ = reply.send(terminal.find(&text, before).map_err(Error::from));
            }
            PaneCommand::Resume {
                writer,
                resize,
                relay_handle,
                open_attempts,
                folder,
                size: (cols, rows),
            } => {
                // The shared `RunGate` was already started by
                // `PaneHandle::restart`, synchronously, before this was
                // even sent - nothing to do with it here.
                current = Some(Running {
                    input: ProgramInput::new(writer),
                    resize,
                    relay_handle,
                });
                run += 1;
                terminal.start_again(cols, rows);
                front = Front::new(folder);
                // A pane does not spontaneously un-end, but a restart
                // (TASK-1.128) does: without this, `ended` would permanently
                // poison every future `Attach`/`Arm` on this pane, even
                // after a real, successful new run.
                ended = None;
                // A retry is never silent (TASK-1.112): sent only when
                // more than one attempt was actually needed.
                if open_attempts > 1 {
                    let _ = events.send(PaneEvent::OpenRetried {
                        pane,
                        attempts: open_attempts,
                    });
                }
            }
            PaneCommand::PtyBytes(bytes) => {
                refresh_keyboard(&mut terminal, || gate.groups(), signal::group_exists);
                terminal.write_from(&bytes, || gate.groups());
                send_replies(&mut terminal, current.as_ref());
                drain_command_marks(&mut terminal, pane, &events, &mut front);
                if let Some(text) = terminal.take_copy()
                    && copies.put(text)
                {
                    let slot = copies.clone();
                    let _ = events.send(PaneEvent::Copied { pane, slot });
                }
                front.output(Instant::now(), &mut terminal, || gate.groups());
                if attachments.iter().any(|a| a.outbound.is_some()) {
                    let now = Instant::now();
                    if next_tick.is_none() {
                        unsent_since = Some(now);
                    }
                    if let Some(since) = unsent_since {
                        next_tick = Some(output_deadline(now, since, last_tick, attach_tick));
                    }
                }
            }
            PaneCommand::Exited(exit_code) => {
                front.ended();
                if let Some(running) = current.take() {
                    // Bounded, not a bare `join`: by the time this run's
                    // own relay thread sent this message, it is already
                    // on its way out (this is the very last thing
                    // `spawn_relay`'s closure does before returning) -
                    // this just makes that a hard guarantee rather than
                    // a timing assumption, for every exit, not only
                    // while something is awaiting it.
                    let _ = join_with_bound(running.relay_handle, RELAY_JOIN_TIMEOUT);
                }
                // The shared `RunGate` is *already* marked dead by this
                // run's own relay thread by the time this is read - see
                // `spawn_relay`'s own comment - never here: this arm no
                // longer touches it at all (TASK-1.78's review, finding
                // 1 and its own nit).
                let _ = events.send(PaneEvent::Exited { pane, exit_code });
                // TASK-1.128: if `MarkClosing` already set `ended` (this
                // exit is the result of a close in progress -
                // `MarkClosing`'s own doc has the ordering argument for
                // why it is guaranteed to have already run by this
                // point, if it was ever going to run at all for this
                // exit), that more specific reason is kept; otherwise
                // this is a spontaneous exit, with nothing waiting for
                // it, and the real exit code is the reason.
                let reason = ended.unwrap_or(EndReason::ProgramExited { exit_code });
                ended = Some(reason);
                next_tick = None;
                unsent_since = None;
                // A program that ended mid-frame will never finish it.
                terminal.end_hold();
                flush_ended(&mut terminal, &mut tracked_seq, &mut attachments, reason);
                if let Some(reply) = awaiting_exit.take() {
                    let _ = reply.send(());
                    break;
                }
            }
            PaneCommand::Shutdown => {
                // Not dead code, unlike an equivalent call on `AwaitExit`'s
                // own immediate-reply branch below would be: this can be
                // reached while a program is still running and attachments
                // are still armed (`PaneHandle::shutdown`'s own doc - no
                // production caller does this today, but this file's own
                // unit tests do, and the worker thread really is about to
                // end either way).
                flush_ended(
                    &mut terminal,
                    &mut tracked_seq,
                    &mut attachments,
                    ended.unwrap_or(EndReason::Closed),
                );
                break;
            }
            PaneCommand::MarkClosing => {
                if ended.is_none() {
                    ended = Some(EndReason::Closed);
                }
            }
            PaneCommand::AwaitExit(reply) => {
                if current.is_some() {
                    awaiting_exit = Some(reply);
                } else {
                    // Nothing running right now: reply at once, *and*
                    // break the loop - the fix TASK-1.78 §1 is specifically
                    // about. Without this, a run that ended on its own
                    // before this command was even read leaves the worker
                    // thread with nothing left to tell it to stop, and a
                    // caller's own `PaneHandle::join_worker` would time
                    // out on a thread that is never coming back.
                    let _ = reply.send(());
                    break;
                }
            }
            PaneCommand::Attach { stream, reply } => {
                let screen = terminal.screen().map_err(Error::from);
                let reply_value = match screen {
                    Ok(screen) => {
                        // Registered as caught up to the worker's own
                        // currently-tracked point, in this exact step -
                        // not "caught up starting next tick": decision-2
                        // section 3's stream resumption ("snapshot.seq +
                        // 1") depends on it. `outbound` stays `None`
                        // until `Arm` arrives; nothing reads it before
                        // then. `id` is this worker's own (TASK-1.114;
                        // `AttachmentId`'s own doc) - `stream` alone is
                        // not a safe key once a second connection can
                        // attach the same pane. `last_told_size` is this
                        // same `screen`'s own size (TASK-1.114): this
                        // reply is what the caller sends back as the
                        // attach snapshot, so the attachment is never
                        // stale on size at the moment it is registered,
                        // only ever later, after a real resize.
                        let id = AttachmentId(next_attachment_id);
                        next_attachment_id += 1;
                        let (screen, incomplete) = fit::screen_within(screen, ATTACH_SCREEN_LIMIT);
                        attachments.push(Attachment {
                            id,
                            stream,
                            outbound: None,
                            caught_up_to: if incomplete {
                                AttachState::HoldsPart
                            } else {
                                AttachState::CaughtUp(tracked_seq)
                            },
                            last_told_size: screen.size,
                        });
                        Ok((id, screen, run))
                    }
                    Err(error) => Err(error),
                };
                let _ = reply.send(reply_value);
            }
            PaneCommand::Arm { id, outbound } => {
                if let Some(reason) = ended {
                    // TASK-1.128: attaching to a pane that already ended
                    // is not a race, it is the ordinary way of looking at
                    // one (R97 keeps a pane and its scrollback around
                    // after its program ends) - `flush_ended` leaves
                    // exactly this attachment in place, unarmed, for this
                    // arm to find (see its own doc). Delivered directly,
                    // never registered for ticking: nothing will ever tick
                    // for this pane again on account of this attachment.
                    if let Some(position) = attachments.iter().position(|a| a.id == id) {
                        let attachment = attachments.remove(position);
                        // A real race this task's own socket-level tests
                        // found: `Attach`'s own reply snapshot (on stream
                        // 0, not this attachment's own stream) can be
                        // stale by the time this arrives - the pane can
                        // end in the gap between a caller's `attach` and
                        // its own, separate `arm` call, same as decision-2
                        // section 3's ordering rule already treats those
                        // two steps as a real window, not an instant.
                        // AC #1's "after any screen update still owed" is
                        // owed on *this* stream regardless, so a fresh
                        // `Full` goes out first - best-effort, like every
                        // other send on this stream; if it is dropped,
                        // `Ended` below still goes out.
                        if let Ok(screen) = terminal.screen() {
                            // `tracked_seq` can still be `0`, its own
                            // "no tick has ever run for this pane"
                            // sentinel, if this is the very first time
                            // anything is sent for it at all (no
                            // attachment's own `run_tick` ever had real
                            // work to do before this pane ended) -
                            // reviewed and confirmed safe, not merely
                            // assumed: `seq` exists so a caller can hand
                            // a point back on its *next* call
                            // (`ScreenUpdate`'s own doc), and there is no
                            // next call here - `Ended`, right below,
                            // closes this stream for good. No production
                            // reader (`crates/app/src/model.rs`'s own
                            // `Model::apply`, nor either test harness's
                            // `apply_update`) ever reads a `Full`'s own
                            // `seq` at all. `terminal.screen()` itself
                            // also has no seq of its own to report
                            // correctly instead - it is a raw read, not
                            // `changes_since`'s own tracked point - so
                            // there is no more meaningful value to put
                            // here than the one already in scope.
                            let knows_size = screen.size == attachment.last_told_size;
                            let full = ScreenUpdate::Full {
                                screen,
                                seq: tracked_seq,
                            };
                            let frames = update_frames(attachment.stream, &full, knows_size);
                            let _ = outbound.enqueue_data_parts(attachment.stream, frames);
                        }
                        let bytes = Connection::stream_ended(attachment.stream, reason);
                        let _ = outbound.end_stream(attachment.stream, bytes);
                    }
                } else if let Some(attachment) = attachments.iter_mut().find(|a| a.id == id) {
                    attachment.outbound = Some(outbound);
                }
                maybe_arm_tick(&mut next_tick, attach_tick, &attachments);
            }
            PaneCommand::Detach { id } => {
                attachments.retain(|a| a.id != id);
            }
            #[cfg(test)]
            PaneCommand::AttachmentCount(reply) => {
                let _ = reply.send(attachments.len());
            }
        }
    }
}

/// A frame a program is holding back (`trust-full-screen-programs` R9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Hold {
    /// [`Terminal::held_frame`]'s number for it.
    frame: u64,
    /// When it has been held long enough.
    until: Instant,
}

/// What to time now that `held` is the frame held back: a new one is given [`HOLD_LIMIT`]
/// from `now`, and one already being timed keeps its time.
fn time_hold(timed: Option<Hold>, held: Option<u64>, now: Instant) -> Option<Hold> {
    held.map(|frame| {
        timed.filter(|timed| timed.frame == frame).unwrap_or(Hold {
            frame,
            until: now + HOLD_LIMIT,
        })
    })
}

/// Arms `next_tick`, `attach_tick` from now, if it is not already armed
/// and at least one attachment is actually armed (has an `Outbound` to
/// send to) - called after anything that could make `run_tick` have real
/// work to do. A no-op otherwise: an unattached or not-yet-armed pane
/// stays on a plain, timeout-free `recv()` (this function's own
/// non-effect *is* "no periodic wake-up", not a separate mechanism that
/// enforces it).
fn maybe_arm_tick(
    next_tick: &mut Option<Instant>,
    attach_tick: Duration,
    attachments: &[Attachment],
) {
    if next_tick.is_some() {
        return;
    }
    if attachments.iter().any(|a| a.outbound.is_some()) {
        *next_tick = Some(Instant::now() + attach_tick);
    }
}

/// When to send what a program has written: once it has paused for [`OUTPUT_PAUSE`], and no
/// later than `tick` after `since`, its first output not yet sent. A redraw written in pieces
/// so goes out whole, and the echo of one key does not wait out a tick. Never less than `tick`
/// after `last_tick`, which bounds how often a program that keeps writing costs an update.
fn output_deadline(
    now: Instant,
    since: Instant,
    last_tick: Option<Instant>,
    tick: Duration,
) -> Instant {
    let paused = (now + OUTPUT_PAUSE).min(since + tick);
    last_tick.map_or(paused, |last| paused.max(last + tick))
}

/// Computes this pane's one screen update for this tick and fans it out
/// to every armed attachment (decision-2 section 3: "call this once per
/// tick and fan the one result out"; AC #1, #3) - and, independently of
/// content, catches up any attachment whose own `last_told_size` is stale
/// against the terminal's current size (TASK-1.114, AC #2/R91).
///
/// An attachment with no `Outbound` yet (not armed - see [`Attachment`]'s
/// own doc) is skipped entirely: nothing is computed or sent for it, and
/// its own `caught_up_to`/`last_told_size` are left exactly as they were,
/// which is what lets [`PaneCommand::Arm`] hand it off cleanly whenever it
/// does arrive - the next tick after that treats a stale `CaughtUp` or a
/// stale `last_told_size` exactly like `NeedsResync` (`AttachState`'s own
/// doc), with no special case needed here for "just armed".
///
/// **Why a size catch-up cannot share `changes_since`'s own `Dirty` check,
/// or its `Delta`'s payload, the way content does (found by this task's
/// own proof, not assumed):** whether a *given attachment* has already
/// been told the current size is per-attachment state this function
/// alone holds - `Terminal::changes_since` has no notion of attachments at
/// all, and the engine's content-dirty tracking says nothing about
/// whether the size changed (a resize that only grows blank rows can
/// leave `Dirty::Clean`). Treating "size changed" as one pane-wide flag,
/// consumed by whichever tick happens to run first, silently starves any
/// attachment that was not yet armed at that exact tick (confirmed by a
/// real two-client test with this exact timing: the second client's own
/// `Arm` had not yet reached this worker when the first size-bearing tick
/// ran, and a global, once-only flag left it stale forever). This
/// function instead decides, per attachment, every tick: does *this one*
/// still need a size catch-up, regardless of what any other attachment
/// has already been sent. An attachment that does gets a fresh,
/// independent `Full` (`Screen` always carries the current size), not the
/// shared `Delta` - the same shape `NeedsResync` already uses, extended
/// to a second reason to need it.
///
/// **Why this actively forces extra ticks for a stale size but a merely
/// content-behind attachment (one `NeedsResync`, or freshly armed, with
/// nothing new since) still just waits for the next real dirty tick, with
/// no equivalent forcing:** a content-behind attachment's own, already-
/// held screen is still *correct* - nothing has happened since to make it
/// wrong, so there is nothing urgent to push. A size-stale attachment's
/// own held screen is actively *wrong* the moment the resize happens and
/// stays wrong until something tells it otherwise; without `any_work`
/// treating `needs_size_catch_up` as its own, independent reason to run a
/// tick, such an attachment would never self-correct if the pane's
/// program never prints again. The two cases are not the same kind of
/// staleness, so they are not handled the same way on purpose.
///
/// Back-pressure (decision-2 section 6, AC #3's second half): an
/// attachment whose `enqueue_data` returns `Full` or `NotOpen` moves to
/// `NeedsResync` and is simply left there for this tick - the very next
/// tick tries a fresh, scrollback-free screen for it again, never a
/// delta, until one actually queues. This never blocks: `enqueue_data`
/// itself never blocks (`crate::outbound`'s own design), so neither does
/// this function.
fn run_tick(terminal: &mut Terminal, tracked_seq: &mut u64, attachments: &mut [Attachment]) {
    let previous = *tracked_seq;
    let seen = (previous != 0).then_some(previous);
    let Ok(outcome) = terminal.changes_since(seen) else {
        // The engine failed to report. Nothing to send this tick; try
        // again next tick rather than treating this as fatal to the pane.
        return;
    };
    let content_changed = !matches!(outcome, ScreenUpdate::Unchanged);
    let new_seq = match &outcome {
        ScreenUpdate::Unchanged => previous,
        ScreenUpdate::Delta { seq, .. } | ScreenUpdate::Full { seq, .. } => *seq,
        // The kernel's own `changes_since` never produces this variant -
        // only `flush_ended` injects it, and only after this tick has
        // already run - but `ScreenUpdate` is shared with the wire layer,
        // so this match must still name it.
        ScreenUpdate::Ended { .. } => {
            unreachable!("the kernel's own changes_since never produces Ended")
        }
    };

    // `None` only if the engine's own `cols`/`rows` failed - tolerated the
    // same way the rest of this function tolerates an engine hiccup:
    // every attachment is simply treated as not stale on size *this*
    // tick, and tried again on the next one.
    let current_size = match (terminal.cols(), terminal.rows()) {
        (Ok(columns), Ok(rows)) => Some(Size::new(columns, rows)),
        _ => None,
    };
    let size_stale = |attachment: &Attachment| {
        current_size.is_some_and(|size| size != attachment.last_told_size)
    };

    let any_work = attachments.iter().any(|a| {
        a.outbound.is_some()
            && (content_changed || size_stale(a) || a.caught_up_to == AttachState::HoldsPart)
    });
    if !any_work {
        return;
    }
    *tracked_seq = new_seq;

    // The JSON payloads for an attachment that is caught up on *both*
    // content and size - built once, shared by every such attachment,
    // not recomputed per attachment (decision-2 section 3's own point:
    // one update per tick, fanned out). Framed separately per attachment
    // below, since the stream id is part of the frame, not the payload.
    let mut ready_payloads: Option<Vec<Vec<u8>>> = None;

    for attachment in attachments.iter_mut() {
        let Some(outbound) = attachment.outbound.clone() else {
            continue; // not yet armed - nothing to send to
        };
        let content_ready =
            matches!(attachment.caught_up_to, AttachState::CaughtUp(seq) if seq == previous);
        let needs_size_catch_up = size_stale(attachment);

        let holds_part = attachment.caught_up_to == AttachState::HoldsPart;

        if !content_changed && !needs_size_catch_up && !holds_part {
            continue; // nothing new for this attachment specifically
        }

        let frames = if content_changed && content_ready && !needs_size_catch_up {
            let payloads = ready_payloads
                .get_or_insert_with(|| fit::payloads(&outcome, true, MAX_PAYLOAD))
                .clone();
            frames_of(attachment.stream, payloads)
        } else {
            // Needs a fresh, independent, scrollback-free screen - never
            // the tick's own `outcome` (which may be a `Delta` this
            // attachment cannot apply, or carries no size at all), and
            // never what any other attachment is sent (decision-2 section
            // 6: "a client that falls behind gets one fresh screen-sized
            // snapshot, without scrollback" - extended here to cover a
            // size catch-up the same way).
            let Ok(screen) = terminal.screen() else {
                continue; // try again next tick
            };
            let full = ScreenUpdate::Full {
                screen,
                seq: new_seq,
            };
            update_frames(attachment.stream, &full, !needs_size_catch_up)
        };

        match outbound.enqueue_data_parts(attachment.stream, frames) {
            Ok(()) => {
                attachment.caught_up_to = AttachState::CaughtUp(new_seq);
                if let Some(size) = current_size {
                    attachment.last_told_size = size;
                }
            }
            Err(EnqueueDataError::Full | EnqueueDataError::NotOpen) => {
                if !holds_part {
                    attachment.caught_up_to = AttachState::NeedsResync;
                }
                // `last_told_size` is left exactly as it was: this
                // attachment did not actually receive anything, so it is
                // no more caught up on size than it was before this tick
                // - the next tick's own `size_stale` check must still see
                // it as stale if it still is.
            }
            Err(EnqueueDataError::Closed) => {
                // The connection is tearing down; nothing more to do -
                // `PaneCommand::Detach` will arrive, or this attachment
                // simply never gets another successful send.
            }
        }
    }
}

/// This pane has ended: tells every attachment that can be told right
/// now, and removes it (TASK-1.128; doc-14, "The end of a pane, on its
/// stream"). Called from the worker's own `Exited`/`Shutdown` arms, with
/// `reason` already decided by the caller (see those arms' own docs for
/// how).
///
/// Runs one last [`run_tick`] first - AC #1's "after any screen update
/// still owed" is not automatic: a dirtying command only *arms* a future
/// tick deadline (`maybe_arm_tick`), it never runs one itself, and
/// nothing will ever tick for this pane's own attachments again once this
/// function returns, so whatever content the terminal holds that no tick
/// has sent yet must be flushed here or it is lost. (Harmless if nothing
/// is actually owed: `run_tick` itself already treats "nothing changed
/// and nothing is size-stale" as a no-op.)
///
/// Every attachment that already has an `Outbound` to send to
/// (`outbound.is_some()`) gets `Ended`'s own frame, via [`Outbound::
/// end_stream`] (never a bare `enqueue_data`+`close_stream` pair - see
/// that method's own doc for why), and is removed from `attachments`.
/// **Every attachment that does not yet have one is left exactly as it
/// is, not removed** - attaching to a pane that already ended is not a
/// race, it is the ordinary way of looking at one (R97 keeps a pane and
/// its scrollback around after its program ends), and the `Arm` that
/// eventually arrives for it (the second, separate step of its own
/// `pane.attach`) needs this entry's own `stream` still there to answer
/// directly - see the worker's own `Arm` arm for the other half of this.
fn flush_ended(
    terminal: &mut Terminal,
    tracked_seq: &mut u64,
    attachments: &mut Vec<Attachment>,
    reason: EndReason,
) {
    run_tick(terminal, tracked_seq, attachments);

    attachments.retain(|attachment| {
        let Some(outbound) = attachment.outbound.clone() else {
            return true; // not yet armed - leave it for `Arm` to find
        };
        let bytes = Connection::stream_ended(attachment.stream, reason);
        let _ = outbound.end_stream(attachment.stream, bytes);
        false // delivered - nothing more to do for this one
    });
}

/// Looks at what is in front in `pane` and reports what changed, on the same channel as every
/// other [`PaneEvent`] and so in order with them.
fn look_in_front(front: &mut Front, gate: &RunGate, pane: PaneId, events: &Sender<PaneEvent>) {
    let changes = front.look(
        Instant::now(),
        gate.groups(),
        process::group_name,
        process::folder,
    );
    if let Some(title) = changes.title {
        let _ = events.send(PaneEvent::TitleChanged { pane, title });
    }
    if let Some(cwd) = changes.folder {
        let _ = events.send(PaneEvent::CwdChanged { pane, cwd });
    }
    if let Some(folder) = front.take_process_folder() {
        let _ = events.send(PaneEvent::ProcessFolderChanged { pane, folder });
    }
}

/// Tells `terminal` which of the groups that asked something of the keyboard protocol are
/// gone, and which is in front (`press-shift-return-and-other-exact-keys` R9). Where nothing
/// has been asked it asks the system nothing.
fn refresh_keyboard(
    terminal: &mut Terminal,
    groups: impl FnOnce() -> Option<Groups>,
    exists: impl Fn(i32) -> bool,
) {
    let mut gone = terminal.noted_groups();
    if gone.is_empty() {
        return;
    }
    gone.retain(|&group| !exists(group));
    terminal.drop_groups(&gone);
    terminal.set_groups(groups());
}

/// Sends the running program what its terminal has to tell it (doc-9 R14).
fn send_replies(terminal: &mut Terminal, running: Option<&Running>) {
    let replies = terminal.take_replies();
    if let Some(running) = running {
        running.input.reply(replies);
    }
}

/// Turns every [`CommandMark`] [`Terminal::take_command_marks`] has queued
/// since the last drain into a [`PaneEvent`], sent on the same `events`
/// channel [`PaneEvent::Exited`] already uses (TASK-1.84 §1) - not a new
/// command `Runtime` would have to poll for (the shape
/// [`PaneCommand::Snapshot`] uses), which would give a mark no ordering
/// relationship to this pane's own eventual `Exited` at all. Because this
/// pane's one worker thread is the sole sender of every `PaneEvent` it
/// ever produces, and [`spawn_relay`] only ever sends `Exited` after its
/// own `PtyBytes` forwarding has ended, mpsc's per-sender FIFO order means
/// a mark drained here can never reach the other end of the channel after
/// that pane's own exit.
///
/// Called only from the `PtyBytes` arm, after [`Terminal::write`] - never
/// after [`Terminal::resize`], even though `resize` also calls the
/// engine's own event drain internally: `resize` only ever queues
/// `Event::PtyWrite` (an in-band size report), never `Event::
/// SemanticPrompt`, which only ever comes from parsing a program's
/// *written* bytes. So a resize can never produce a `CommandMark`, and
/// any mark a preceding `write` produced is already drained by the very
/// next call here regardless of whether a resize runs in between.
fn drain_command_marks(
    terminal: &mut Terminal,
    pane: PaneId,
    events: &Sender<PaneEvent>,
    front: &mut Front,
) {
    for mark in terminal.take_command_marks() {
        front.command(mark == CommandMark::OutputStarted);
        let event = match mark {
            CommandMark::OutputStarted => PaneEvent::CommandOutputStarted { pane },
            CommandMark::Ended { exit_code } => PaneEvent::CommandEnded { pane, exit_code },
        };
        let _ = events.send(event);
    }
}

/// The exit code of `child` once it has ended, as [`portable_pty::Child::try_wait`]
/// gives it, but 128 plus the signal's number for one a signal ended (doc-9
/// R16). `portable_pty`'s own status keeps only that signal's name and calls
/// every one of them exit code 1, so the process under it is asked instead. A
/// child that is not a process has no signal to lose.
fn try_exit_code(child: &mut dyn portable_pty::Child) -> std::io::Result<Option<i32>> {
    if let Some(process) = child.downcast_mut::<std::process::Child>() {
        return Ok(process.try_wait()?.map(|status| {
            status
                .code()
                .or_else(|| status.signal().map(|signal| 128 + signal))
                .unwrap_or(i32::MAX)
        }));
    }
    let status = child.try_wait()?;
    Ok(status.map(|status| i32::try_from(status.exit_code()).unwrap_or(i32::MAX)))
}

/// Spawns the short-lived relay thread for one program run: blocks
/// reading `reader` and forwards each chunk as [`PaneCommand::PtyBytes`]
/// until end-of-file, then reaps `child` and forwards the exit code as
/// [`PaneCommand::Exited`]. Mirrors
/// `spikes/task-1.2-wire-protocol/probe-server/src/pty.rs`'s own reader
/// thread, except for the reap itself (below) - `generation` is the value
/// [`RunGate::begin_run`] gave this run's own spawn, carried here so this
/// thread can mark it dead once it is sure, never a stale run's own. It does
/// nothing until the other end of `held` has gone ([`PaneHandle::resume`]).
fn spawn_relay(
    mut reader: Box<dyn Read + Send>,
    mut child: Box<dyn portable_pty::Child + Send + Sync>,
    commands: Sender<PaneCommand>,
    gate: Arc<RunGate>,
    generation: u64,
    held: Receiver<Infallible>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        // Nothing is ever sent: this returns once the other end has gone.
        let _ = held.recv();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(read) => {
                    if commands
                        .send(PaneCommand::PtyBytes(buf[..read].to_vec()))
                        .is_err()
                    {
                        // The pane's worker thread is gone - most often
                        // `PaneHandle::shutdown` while this run's program
                        // was still producing output. Stop forwarding:
                        // nothing is listening. But still fall through to
                        // the reap below - a dropped receiver must never
                        // skip reaping the child, or it is left a zombie
                        // (this is what the early `return` this comment
                        // replaces got wrong).
                        break;
                    }
                }
                Err(_) => break,
            }
        }

        // Reached by a normal end-of-file, or by the send failure above -
        // a dropped receiver (the pane's worker thread is gone) must stop
        // forwarding, never skip reaping the child it's still attached
        // to. That much holds regardless of why the receiver is gone, but
        // reaching this line at all still depends on the program ending
        // on its own - which is why ending a still-running program is not
        // this function's own job. Probed directly, not assumed (TASK-
        // 1.40/1.76): dropping the worker thread's `Running` (its writer
        // and the resize closure's `MasterPty`, which is what `PaneHandle::
        // shutdown` does) does not reliably hang this platform's pty up,
        // whether the program writes nothing at all or was about to
        // finish within a second anyway - the relay's own cloned reader
        // (a genuinely separate descriptor from `MasterPty::
        // try_clone_reader`) keeps the pty's master side from ever being
        // fully closed, which is what a real hang-up needs. TASK-1.78's
        // own ending of a running program does not depend on this at all
        // - `PaneHandle::signal_hangup`/`signal_kill` (`crate::signal::
        // send`) signal the process directly, by the pid `start`/
        // `restart` read off `child` before it ever reached this
        // function, so nothing here has to change for that to reach a
        // program still blocked in the `read` above.
        //
        // The reap itself, though, *is* this task's own (review finding
        // 1): `child.try_wait()`, polled while holding `RunGate`'s own
        // lock, never a blocking `child.wait()` called outside it. The
        // obvious-looking alternative - call the old blocking `wait()`
        // first, then take the lock afterward to mark the run dead - was
        // rejected: that still leaves a real window, between the reap
        // actually happening (inside `wait()`) and this thread getting
        // around to taking the lock, during which a concurrent signaller
        // could read a pid the OS has already reaped and, in principle,
        // already reused for an unrelated process. Polling `try_wait`
        // *inside* the lock closes that window instead of narrowing it:
        // `try_wait`'s own `Ok(None)` reaps nothing, so a concurrent
        // signaller reading the still-`Some` pid under the same lock is
        // always reading a pid that has not been reaped yet, and the
        // reap and the pid's own clearing to `None` happen in the exact
        // same critical section (`Ok(Some(_))`, below) - no signaller can
        // ever observe a pid between those two. `WaitPidFlag::WNOWAIT`
        // (observe without reaping at all, the most direct way to say
        // this) was the first thing tried instead, and does not need
        // `unsafe`, but `nix` 0.28.0 only exposes the `waitid` call that
        // flag needs on Android/FreeBSD/Haiku/Linux (`sys/wait.rs`'s own
        // `#[cfg(any(target_os = "android", target_os = "freebsd",
        // target_os = "haiku", all(target_os = "linux", ...)))]` on
        // `pub fn waitid`) - not on this project's own macOS target
        // (decision-4, R4) at all, so it was not an option here.
        let mut poll_interval = REAP_POLL_INITIAL_INTERVAL;
        let exit_code = loop {
            let mut state = gate.lock();
            match try_exit_code(child.as_mut()) {
                Ok(Some(exit_code)) => {
                    state.clear_if_current(generation);
                    drop(state);
                    gate.changed.notify_all();
                    break Some(exit_code);
                }
                Ok(None) => {
                    drop(state);
                    thread::sleep(poll_interval);
                    poll_interval = next_reap_poll_interval(poll_interval);
                }
                // Deliberately silent, not a bug: this can only happen if
                // the OS has nothing left to report (the process was
                // already reaped by something outside this program's own
                // model, or a transient OS error) - there is no real exit
                // code to report either way, and `PaneEvent` has no
                // variant for "unknown" that isn't itself a guessed code,
                // so the pane is left in whatever state it was. Still
                // marks the run dead on `RunGate` first - whatever the OS
                // meant by this, it does not mean "still signallable".
                Err(_) => {
                    state.clear_if_current(generation);
                    drop(state);
                    gate.changed.notify_all();
                    break None;
                }
            }
        };
        if let Some(exit_code) = exit_code {
            let _ = commands.send(PaneCommand::Exited(exit_code));
        }
    })
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use crate::pty::{LaunchSpec, ProgramLauncher, RealLauncher};

    use super::{PaneCommand, next_reap_poll_interval, spawn_relay};

    fn real_spec(argv: Vec<&str>) -> LaunchSpec {
        LaunchSpec {
            argv: argv.into_iter().map(str::to_string).collect(),
            cwd: std::env::temp_dir().to_str().unwrap().to_string(),
            // A working `PATH` is required (TASK-1.87):
            // `RealLauncher::spawn`'s own `.env_clear()` means an empty
            // `env` cannot resolve a relative program name like `"sh"` -
            // this test's own ambient `PATH` is fine to read here (a
            // test, not production code).
            env: vec![(
                std::ffi::OsString::from("PATH"),
                std::env::var_os("PATH").unwrap_or_default(),
            )],
            size: (80, 24),
        }
    }

    /// Joins `handle` with a bound, rather than waiting on it forever -
    /// `thread::JoinHandle` has no built-in timeout, so a watchdog thread
    /// does the blocking join and this blocks on a bounded `recv_timeout`
    /// for it instead, never a sleep loop.
    fn join_within(handle: thread::JoinHandle<()>, timeout: Duration) -> bool {
        let (done_tx, done_rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = handle.join();
            let _ = done_tx.send(());
        });
        done_rx.recv_timeout(timeout).is_ok()
    }

    /// Whether a process with this id still exists, reaped or not -
    /// `kill -0` (a real subprocess, not a double, and no new dependency:
    /// std's own `Command` is enough to probe this) delivers no signal
    /// and only reports whether the pid could be signalled at all. A
    /// zombie - reaped or not - behaves identically to this probe only
    /// while unreaped; once `child.wait()` runs, the pid stops existing
    /// at all and this reports `false`.
    fn process_exists(pid: u32) -> bool {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .status()
            .expect("kill(1) is on PATH on every platform this runs on")
            .success()
    }

    #[test]
    fn a_forward_failing_once_the_worker_is_gone_still_reaps_a_program_that_ends_on_its_own() {
        // Reproduces the review's first scenario directly: the pane's
        // worker is "gone" (its receiver dropped, which is all this
        // simulates - not `PaneHandle::shutdown`'s own fd-dropping,
        // which this module's doc comment covers separately and which
        // this test does not exercise) while `sh -c 'sleep 1; echo
        // done'` is still running - the exact condition under which
        // `spawn_relay`'s send used to fail and return early, skipping
        // `child.wait()` and leaving a zombie. This program ends on its
        // own a second later either way, which is what lets this assert
        // cleanly.
        let spawned = RealLauncher::default()
            .spawn(&real_spec(vec!["sh", "-c", "sleep 1; echo done"]))
            .unwrap();
        let pid = spawned.child.process_id().unwrap();
        let (tx, rx) = mpsc::channel::<PaneCommand>();
        let gate = std::sync::Arc::new(super::RunGate::new());
        let generation = gate.begin_run(spawned.child.process_id(), spawned.foreground_pgid);

        let relay = spawn_relay(
            spawned.reader,
            spawned.child,
            tx,
            gate,
            generation,
            mpsc::channel().1,
        );
        drop(rx); // the pane's worker is "gone" before the program ends

        assert!(
            join_within(relay, Duration::from_secs(10)),
            "the relay thread never ended"
        );
        assert!(
            !process_exists(pid),
            "pid {pid} still exists: child.wait() was skipped, leaving a zombie"
        );
    }

    // What this probed, directly, rather than assumed: whether dropping
    // the handles a real shutdown drops - the writer and the resize
    // closure's `MasterPty` - delivers the pseudo-terminal's hang-up to
    // a program with *nothing else to read*, the way the review asked
    // for. It does not, on this platform, and the reason is specific
    // enough to write down rather than re-discover: dropping only those
    // two still leaves a third master-side reference open - the relay
    // thread's own cloned reader (`MasterPty::try_clone_reader`, a
    // genuinely separate file descriptor) - and the kernel's hang-up
    // condition is "every master-side descriptor closed", not "the
    // writer and the original master". Isolated scratch probes (not
    // committed; reproducible by spawning a real pty, a real `sleep
    // 1000`, and dropping only the writer and the original master while
    // a cloned reader stays open elsewhere) show exactly two effects of
    // that drop: `UnixMasterWriter::drop` writes `\n` plus the line
    // discipline's EOF character into the pty, which a canonical-mode,
    // echoing terminal echoes straight back as a few bytes with no
    // bearing on the child at all (`sleep` never reads its stdin); and
    // nothing else. The child does not receive `SIGHUP`, because the
    // relay's own reader clone is still open. A probe that drops *every*
    // master-side descriptor, including that clone, does see `SIGHUP`
    // reliably and reaps cleanly - but the relay thread cannot drop its
    // own clone before `read` returns, which is exactly the thread this
    // gap is about.
    //
    // So: the mid-run case above is fixed (a failed send no longer skips
    // `child.wait()`), but a pane shut down while its program has
    // produced nothing at all, ever, stays exactly as the review found
    // it on its own - its relay thread blocked in `read` for as long as
    // the program lives, holding the pty's last master-side descriptor
    // open - *through this path*. `PaneHandle::shutdown` alone still does
    // not end a running program. TASK-1.78 ends one a different way
    // entirely, bypassing this problem rather than solving it: `signal_
    // hangup`/`signal_kill` (`crate::signal::send`) signal the process
    // directly by pid, independent of every pty descriptor, so the relay
    // thread's own open reader clone - the exact thing that defeats the
    // natural hang-up above - never matters to it. No fd-ownership rework
    // of `RealLauncher` was needed after all, and no `unsafe`.

    /// `RunGate`'s own generation guard, exercised directly rather than
    /// through an end-to-end restart (TASK-1.78's review, finding 1's own
    /// nit; DRAFT-1: an end-to-end "restart, then force" test - also
    /// added, in `ending_tests` - would pass with or without this guard,
    /// since nothing on that path can currently make a stale run's relay
    /// thread still be executing once a restart has happened; see
    /// `PaneHandle::restart`'s own doc for why). This constructs the
    /// exact race directly: a stale generation's own "mark dead" attempt,
    /// arriving after a newer run has already started, must never touch
    /// that newer run's own live pid.
    #[test]
    fn a_stale_generations_own_mark_dead_never_clobbers_a_newer_run() {
        let gate = super::RunGate::new();
        let old_generation = gate.begin_run(Some(100), Box::new(|| None));
        let new_generation = gate.begin_run(Some(200), Box::new(|| None));
        assert_ne!(old_generation, new_generation);

        // The exact shared method `spawn_relay`'s own reap loop calls,
        // for the *old* generation specifically - simulating a stale
        // relay thread that only now gets around to it, well after a
        // restart already happened. Calling the real, shared method
        // (not a hand-copied duplicate of its logic) is what makes this
        // a genuine test of production code, not just of this test's
        // own assumptions about what that code does.
        gate.lock().clear_if_current(old_generation);

        assert_eq!(
            gate.lock().pid,
            Some(200),
            "a stale generation's own mark-dead must never clobber a \
             newer run's live pid"
        );
    }

    /// `clear_if_current` clears `foreground_pgid` alongside `pid`
    /// (`closing-an-idle-pane/01` review finding): this run's own `Arc`
    /// clone of `master` lives inside that closure, and must not
    /// outlive the run it belongs to any more than `pid` does - on
    /// `main` before this fix, `master` was owned solely by the
    /// `resize` closure inside `Running`, dropped at the same moment
    /// `pid` is cleared here (program exit); leaving `foreground_pgid`
    /// set would keep that `Arc` (and the pty master) alive past that
    /// point instead.
    #[test]
    fn clear_if_current_also_drops_the_runs_own_foreground_pgid_reader() {
        let gate = super::RunGate::new();
        let generation = gate.begin_run(Some(100), Box::new(|| Some(100)));
        assert!(
            gate.lock().foreground_pgid.is_some(),
            "begin_run must record the closure before this test clears it"
        );

        gate.lock().clear_if_current(generation);

        assert!(
            gate.lock().pid.is_none(),
            "pid must be cleared, the existing behaviour this test does \
             not change"
        );
        assert!(
            gate.lock().foreground_pgid.is_none(),
            "the run's own foreground_pgid reader - and the Arc clone of \
             master it holds - must be dropped at the same moment pid is, \
             not kept alive until the next begin_run or the pane's own drop"
        );
    }

    /// TASK-1.78's review (a nit of the engineer's own): the reap poll's
    /// own backoff, proven as the pure doubling-and-cap it actually is,
    /// not only by trusting `spawn_relay`'s own real-process tests above
    /// to happen to exercise enough iterations.
    #[test]
    fn the_reap_poll_interval_doubles_then_holds_at_its_cap() {
        let mut interval = super::REAP_POLL_INITIAL_INTERVAL;
        let mut seen = vec![interval];
        for _ in 0..8 {
            interval = next_reap_poll_interval(interval);
            seen.push(interval);
        }

        assert_eq!(
            seen,
            vec![
                Duration::from_millis(5),
                Duration::from_millis(10),
                Duration::from_millis(20),
                Duration::from_millis(40),
                Duration::from_millis(80),
                super::REAP_POLL_MAX_INTERVAL,
                super::REAP_POLL_MAX_INTERVAL,
                super::REAP_POLL_MAX_INTERVAL,
                super::REAP_POLL_MAX_INTERVAL,
            ],
            "the interval must double each time until it reaches the cap, \
             then hold there - never exceed it, never reset"
        );
    }
}

/// `PaneHandle`'s own ending surface (TASK-1.78): `signal_hangup`/
/// `signal_kill`/`await_exit`/`join_worker`, through the real public API,
/// with real processes - `pane::tests` above covers `spawn_relay` directly
/// (a focused check beneath `PaneHandle`); this covers the handle itself,
/// the layer `Runtime::force_end` actually calls.
#[cfg(test)]
mod ending_tests {
    use std::sync::Arc;
    use std::sync::mpsc;
    use std::time::Duration;

    use super::PaneHandle;

    use super::start;
    use crate::pty::{LaunchSpec, RealLauncher};

    /// Bounded, never a bare wait - the same reasoning every other real-
    /// process wait in this crate gives.
    const EVENT_TIMEOUT: Duration = Duration::from_secs(10);

    /// A tiny `attach_tick` for every `start` in this module - none of
    /// these tests attach to a pane.
    const TEST_TICK: Duration = Duration::from_millis(1);

    fn real_spec(argv: Vec<&str>) -> LaunchSpec {
        LaunchSpec {
            argv: argv.into_iter().map(str::to_string).collect(),
            cwd: std::env::temp_dir().to_str().unwrap().to_string(),
            // A working `PATH` is required (TASK-1.87):
            // `RealLauncher::spawn`'s own `.env_clear()` means an empty
            // `env` cannot resolve a relative program name like `"sh"` -
            // this test's own ambient `PATH` is fine to read here (a
            // test, not production code).
            env: vec![(
                std::ffi::OsString::from("PATH"),
                std::env::var_os("PATH").unwrap_or_default(),
            )],
            size: (80, 24),
        }
    }

    /// The fix TASK-1.78 §1 is specifically about: a run that ends on its
    /// own, with nothing yet asking `await_exit` about it, must still
    /// leave the worker thread able to end once something does -
    /// `AwaitExit`'s own "nothing is running, reply at once" branch has to
    /// break the loop too, not only the branch that was already waiting.
    /// Proven the strong way: not just that `await_exit` returns `true`,
    /// but that the worker thread *actually ends* (`join_worker` succeeds,
    /// bounded) - a weaker test asserting only the reply would have missed
    /// exactly the bug this is named for, which left a leaked worker
    /// thread behind a successful-looking reply.
    ///
    /// Negative control, run by hand against this exact test (not
    /// committed as a toggle): removing the `break` from `AwaitExit`'s
    /// immediate-reply arm in `worker_loop` makes `join_worker` below time
    /// out (`false`) instead of succeeding - recorded on the task.
    #[test]
    fn await_exit_after_the_program_already_ended_still_ends_the_worker_thread() {
        let (events_tx, events_rx) = mpsc::channel();
        let handle = start(
            real_spec(vec!["sh", "-c", "exit 0"]),
            steg_sdk::PaneId::from_raw(1),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();

        // Wait for the real, natural exit first - by the time this
        // arrives, the worker has already processed `Exited` and set
        // `current` back to `None`, which is the exact precondition
        // `AwaitExit`'s immediate-reply branch needs to be exercised by
        // the call below, rather than its "something is running" branch.
        events_rx
            .recv_timeout(EVENT_TIMEOUT)
            .expect("the real shell's own exit, within the bound");

        assert!(
            handle.await_exit(EVENT_TIMEOUT),
            "await_exit must reply once nothing is running, not time out"
        );
        assert!(handle.settle_worker(EVENT_TIMEOUT));
        assert!(
            handle.join_worker(EVENT_TIMEOUT),
            "the worker thread must actually end, not just reply - the bug \
             this test is named for left a worker thread running forever \
             behind a reply that looked correct on its own"
        );
    }

    /// `signal_hangup` ends a real, non-trapping program on its own -
    /// TASK-1.78 §0's own silent/continuous-output experiments, through
    /// `PaneHandle`'s real public surface rather than a scratch script.
    #[test]
    fn signal_hangup_ends_a_real_program_through_the_public_handle() {
        let (events_tx, events_rx) = mpsc::channel();
        let handle = start(
            real_spec(vec!["sh", "-c", "exec sleep 1000"]),
            steg_sdk::PaneId::from_raw(2),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();

        handle.signal_hangup();

        events_rx
            .recv_timeout(EVENT_TIMEOUT)
            .expect("SIGHUP must end a plain sleep");
        assert!(handle.await_exit(EVENT_TIMEOUT));
        assert!(handle.settle_worker(EVENT_TIMEOUT));
        assert!(handle.join_worker(EVENT_TIMEOUT));
    }

    /// `signal_hangup` alone does not end a program that traps it, but
    /// `signal_kill` does - TASK-1.78 §0's own trapping-program
    /// experiment, reproduced here through the public handle. Proves the
    /// escalation is real, not merely documented.
    ///
    /// Waits for a real marker file the shell writes *after* installing
    /// its own trap, before sending anything - found necessary by probing,
    /// not assumed: without it, this test raced `signal_hangup` against
    /// the newly forked shell's own first few instructions and, under
    /// heavy CPU contention (confirmed by running it in a tight loop, not
    /// just once), the signal could arrive *before* the shell had reached
    /// its own `trap` builtin at all - hitting the inherited default
    /// disposition (terminate) instead of the trap this test means to
    /// exercise. A real, timing-sensitive race in the test's own fixture,
    /// not in `signal_hangup`/`signal_kill` themselves.
    #[test]
    fn signal_kill_ends_a_program_that_traps_the_polite_signal() {
        let marker = std::env::temp_dir().join(format!(
            "steg-signal-trap-ready-{}-{}.marker",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_file(&marker);
        let (events_tx, events_rx) = mpsc::channel();
        let handle = start(
            real_spec(vec![
                "sh",
                "-c",
                &format!("trap '' HUP; touch {}; exec sleep 1000", marker.display()),
            ]),
            steg_sdk::PaneId::from_raw(3),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();

        let start_wait = std::time::Instant::now();
        while !marker.exists() {
            assert!(
                start_wait.elapsed() < Duration::from_secs(10),
                "the shell never reached its own trap+marker"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = std::fs::remove_file(&marker);

        handle.signal_hangup();
        assert!(
            !handle.await_exit(Duration::from_millis(500)),
            "a program trapping SIGHUP must not end on that signal alone"
        );

        handle.signal_kill();
        events_rx
            .recv_timeout(EVENT_TIMEOUT)
            .expect("SIGKILL cannot be trapped");
        assert!(handle.await_exit(EVENT_TIMEOUT));
        assert!(handle.settle_worker(EVENT_TIMEOUT));
        assert!(handle.join_worker(EVENT_TIMEOUT));
    }

    /// `signal_hangup` reaches the whole process group, not only the pane's
    /// own direct child - TASK-1.78 §0's own grandchild experiment, through
    /// the public handle: a backgrounded child of a non-interactive shell
    /// shares its pgid (nothing here calls `setpgid`), so the one signal
    /// this sends to the pane's own pid (which `portable-pty`'s own
    /// `setsid()` in `pre_exec` makes equal to that pgid) ends it too.
    #[test]
    fn signal_hangup_reaches_a_backgrounded_grandchild_too() {
        let marker = std::env::temp_dir().join(format!(
            "steg-signal-grandchild-{}-{}.marker",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_file(&marker);
        let (events_tx, events_rx) = mpsc::channel();
        let handle = start(
            real_spec(vec![
                "sh",
                "-c",
                &format!("(sleep 1000; touch {}) & exec sleep 1000", marker.display()),
            ]),
            steg_sdk::PaneId::from_raw(4),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();

        handle.signal_hangup();

        events_rx
            .recv_timeout(EVENT_TIMEOUT)
            .expect("the main process must end");
        assert!(handle.await_exit(EVENT_TIMEOUT));
        assert!(handle.settle_worker(EVENT_TIMEOUT));
        assert!(handle.join_worker(EVENT_TIMEOUT));

        // Not a race against the `touch`: the backgrounded job is itself
        // `sleep 1000`, so if it survived the group signal, it would not
        // reach its own `touch` for another ~1000s regardless of how
        // long this waits - a killed job never reaches it, at all, not
        // "not yet". This short, bounded sleep is only to let the OS
        // finish actually delivering/acting on the signal before the
        // check below reads the filesystem, the same margin `runtime/lifecycle.rs`'s
        // own `stop_is_a_no_op_for_a_pane_whose_program_has_already_ended`
        // test gives for the same reason.
        std::thread::sleep(Duration::from_millis(300));
        assert!(
            !marker.exists(),
            "the backgrounded grandchild must have been signalled too, \
             never reaching its own touch"
        );
        let _ = std::fs::remove_file(&marker);
    }

    /// The reviewer's own ask (TASK-1.78's review, finding 1's nit):
    /// restart a command pane, then force it - the *new* program must be
    /// the one that ends. A plain regression test, named for exactly
    /// that outcome and no more - the review's second round confirmed
    /// it is not a proof of the generation guard, and a reviewer who
    /// disabled the guard entirely found it still passes here, because
    /// nothing on this path can currently make the *old* run's relay
    /// thread still be executing (and so still able to call `clear_if_
    /// current` for a stale generation) once `restart` has returned (see
    /// `PaneHandle::restart`'s own doc) - this test's own synchronisation
    /// point (waiting for the first run's real exit event before
    /// restarting) is downstream of that relay thread's own mark-dead
    /// call, by construction, so there is no ordering left for a test at
    /// this level to race against. A seam that could hold that call back
    /// deliberately would need production code built only to make a test
    /// possible, with no other use - not attempted. The guard itself is
    /// exercised directly, by constructing the out-of-order race by
    /// hand, in `tests::a_stale_generations_own_mark_dead_never_clobbers_
    /// a_newer_run` - *that* is this guard's actual proof, with its own
    /// recorded negative control; this test is not.
    #[test]
    fn restarting_then_forcing_ends_the_new_program_as_a_plain_regression() {
        let (events_tx, events_rx) = mpsc::channel();
        let handle = start(
            real_spec(vec!["sh", "-c", "exit 0"]),
            steg_sdk::PaneId::from_raw(5),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();
        // The first run already exits on its own - R97's own restart
        // precondition (`Tree::restart_program` only allows it once
        // `Ended`), proven here the same way: wait for the real event
        // before restarting, not assumed.
        events_rx
            .recv_timeout(EVENT_TIMEOUT)
            .expect("the first run's own exit");

        handle
            .restart(crate::pty::LaunchSpec {
                argv: vec!["sh".to_string(), "-c".to_string(), "sleep 1000".to_string()],
                cwd: std::env::temp_dir().to_str().unwrap().to_string(),
                // A working `PATH` is required (TASK-1.87): see
                // `real_spec`'s own comment in this module, above.
                env: vec![(
                    std::ffi::OsString::from("PATH"),
                    std::env::var_os("PATH").unwrap_or_default(),
                )],
                size: (80, 24),
            })
            .unwrap();

        handle.signal_hangup();
        events_rx
            .recv_timeout(EVENT_TIMEOUT)
            .expect("the new run's own exit, not the old one's (already consumed above)");
        assert!(handle.await_exit(EVENT_TIMEOUT));
        assert!(handle.settle_worker(EVENT_TIMEOUT));
        assert!(handle.join_worker(EVENT_TIMEOUT));
    }

    /// A program that has ended before the worker hears of its run: its exit must still come
    /// after `Resume`, or the pane is taken to be running for good (`a-window-to-work-in`
    /// R50). Here the new run's `Resume` is held back until its program is long gone.
    #[test]
    fn an_exit_is_never_heard_of_before_the_run_it_ends() {
        let (events_tx, events_rx) = mpsc::channel();
        let handle = start(
            real_spec(vec!["true"]),
            steg_sdk::PaneId::from_raw(6),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();
        events_rx.recv_timeout(EVENT_TIMEOUT).unwrap();

        let run = handle.start_run(real_spec(vec!["true"])).unwrap();
        // With nothing holding the relay, the exit is recorded and queued within this.
        assert!(
            !handle.await_exit(Duration::from_millis(500)),
            "the relay did not wait for `Resume`"
        );
        assert!(
            events_rx.try_recv().is_err(),
            "the worker heard of an exit before the run"
        );
        handle.resume(run).unwrap();

        events_rx
            .recv_timeout(EVENT_TIMEOUT)
            .expect("the second run's own exit");
        // Answered at once by a worker that knows nothing is running, and otherwise never.
        assert!(
            handle.settle_worker(EVENT_TIMEOUT),
            "the worker takes a dead program to be running"
        );
        assert!(handle.join_worker(EVENT_TIMEOUT));
    }

    /// `await_exit` (`RunGate`-based) is not delayed by a backlog on the
    /// worker's own command queue; `settle_worker` (still queue-based,
    /// deliberately - its own doc explains why) is. TASK-1.78's review,
    /// finding 1's own point, demonstrated directly and deterministically
    /// rather than by flooding a real program's output through a real
    /// pty: a real end-to-end attempt at that (`tests/runtime.rs`'s own
    /// `a_flooding_program_that_exits_by_itself_mid_grace_completes_
    /// promptly_as_a_regression`, renamed for exactly that in TASK-1.78's
    /// review's second round) could not be made to show a measurable
    /// difference between the fixed and the reverted mechanism in this
    /// environment, because the pty's own kernel buffer throttles the
    /// writing program well before the backlog this bug needs can build
    /// up - a real limit on that test's own power to discriminate, named
    /// rather than hidden (and that test is kept only as an end-to-end
    /// regression now, not as this mechanism's proof). Flooding the
    /// *handle's* own queue directly, with real `send_input` calls (not
    /// relying on any OS buffering at all), has no such limit.
    #[test]
    fn await_exit_is_not_delayed_by_a_backlog_on_the_workers_own_queue() {
        // Two separate handles, each flooded the same way, each measured
        // alone - not one handle asked both ways in sequence: whichever
        // of the two drains a *shared* backlog first would leave nothing
        // for the other to wait on, which would make even the broken,
        // queue-based `await_exit` this is a negative control for look
        // fast, for the wrong reason (confirmed by hand: an earlier
        // version of this test, calling both on one handle, passed its
        // own "is it fast" assertion for the reverted mechanism too,
        // because the first call always drained the queue for the
        // second one regardless of which mechanism either used).
        const BACKLOG: usize = 1_000_000;

        fn flooded_handle(pane: u64) -> PaneHandle {
            let (events_tx, events_rx) = mpsc::channel();
            let handle = start(
                real_spec(vec!["sh", "-c", "exit 0"]),
                steg_sdk::PaneId::from_raw(pane),
                Arc::new(RealLauncher::default()),
                events_tx,
                TEST_TICK,
                steg_sdk::DEFAULT_SCROLLBACK_LINES,
            )
            .unwrap();
            events_rx
                .recv_timeout(EVENT_TIMEOUT)
                .expect("the real shell's own exit, within the bound");
            for _ in 0..BACKLOG {
                handle.send_input(vec![0u8; 16]).unwrap();
            }
            handle
        }

        let await_exit_handle = flooded_handle(6);
        let start = std::time::Instant::now();
        assert!(await_exit_handle.await_exit(EVENT_TIMEOUT));
        let await_exit_elapsed = start.elapsed();
        assert!(await_exit_handle.settle_worker(EVENT_TIMEOUT));
        assert!(await_exit_handle.join_worker(EVENT_TIMEOUT));

        let settle_worker_handle = flooded_handle(7);
        let start = std::time::Instant::now();
        assert!(settle_worker_handle.settle_worker(EVENT_TIMEOUT));
        let settle_worker_elapsed = start.elapsed();
        assert!(settle_worker_handle.join_worker(EVENT_TIMEOUT));

        assert!(
            await_exit_elapsed < Duration::from_millis(50),
            "await_exit took {await_exit_elapsed:?} behind a {BACKLOG}-deep \
             backlog on its own, separate handle - it must bypass the \
             queue entirely, not merely be faster than settle_worker"
        );
        assert!(
            settle_worker_elapsed > await_exit_elapsed * 10,
            "settle_worker ({settle_worker_elapsed:?}) must actually be \
             slowed by the same backlog await_exit ({await_exit_elapsed:?}) \
             was unaffected by - otherwise this test is not proving the \
             two mechanisms differ at all"
        );
    }
}

/// `PaneHandle::has_foreground_job` (`closing-an-idle-pane/01`), through a
/// real `/bin/zsh` - never this crate's shared `/bin/sh` test helpers,
/// whose behaviour here (whether a non-interactive `sh` even turns job
/// control on) is exactly what the spec's design left unconfirmed; `zsh`
/// bare-invoked into a fresh pty is the shell the spec's own design
/// confirmed has job control on. This task wires no production caller of
/// `has_foreground_job` yet - these tests prove the mechanism in
/// isolation, through `PaneHandle`'s real public method, the same
/// "through the public handle" shape `ending_tests` already uses.
#[cfg(test)]
mod foreground_job_tests {
    use std::sync::Arc;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::{PaneEvent, start};
    use crate::pty::{LaunchSpec, RealLauncher};

    /// Bounded, never a bare wait - the same reasoning every other real-
    /// process wait in this crate gives. An interactive zsh runs the
    /// machine's own `/etc/zshrc` first, which alone can take over ten
    /// seconds on a loaded one.
    const EVENT_TIMEOUT: Duration = Duration::from_secs(60);

    /// A tiny `attach_tick` for every `start` in this module - none of
    /// these tests attach to a pane.
    const TEST_TICK: Duration = Duration::from_millis(1);

    fn real_zsh_spec() -> LaunchSpec {
        LaunchSpec {
            // Bare-invoked, no `-i`/`-l` (exactly as `Runtime::launch_spec`
            // starts a shell pane today: `argv: vec![self.login.argv0.
            // clone()]`) - the spec's own confirmation that job control is
            // on the moment a shell starts (`setsid()` then `TIOCSCTTY` in
            // `portable-pty`'s own `spawn_command`) was run against exactly
            // this invocation shape, never an interactive or login one.
            argv: vec!["/bin/zsh".to_string()],
            cwd: std::env::temp_dir().to_str().unwrap().to_string(),
            // A working `PATH` is required (TASK-1.87): `RealLauncher::
            // spawn`'s own `.env_clear()` means an empty `env` cannot
            // resolve anything `sleep` needs either - this test's own
            // ambient `PATH` is fine to read here (a test, not production
            // code).
            env: vec![(
                std::ffi::OsString::from("PATH"),
                std::env::var_os("PATH").unwrap_or_default(),
            )],
            size: (80, 24),
        }
    }

    /// Polls `screen_text` until it contains `needle`. This only bounds
    /// "the bytes `send_input` wrote have reached the pty" - confirmed
    /// directly, by a probe run and discarded: the line it matches is
    /// the tty's own line discipline echo of the *input*, which lands
    /// before the shell has actually run anything at all. Waiting out
    /// the real transition is `wait_for_foreground_job`'s own bounded
    /// poll, below, not this one.
    fn wait_for_screen_text(handle: &super::PaneHandle, needle: &str, what: &str) {
        let deadline = Instant::now() + EVENT_TIMEOUT;
        loop {
            let screen = handle.snapshot().expect("the worker thread is still there");
            if super::render_rows(screen.rows).contains(needle) {
                return;
            }
            assert!(Instant::now() < deadline, "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Polls `handle.has_foreground_job()` until it answers `expected` -
    /// the same bounded-poll shape `signal_kill_ends_a_program_that_traps_
    /// the_polite_signal` (`ending_tests`) already uses for a real
    /// process's own state, rather than asserting once against whatever
    /// the very first read happens to catch.
    fn wait_for_foreground_job(handle: &super::PaneHandle, expected: bool, what: &str) {
        let deadline = Instant::now() + EVENT_TIMEOUT;
        loop {
            if handle.has_foreground_job() == expected {
                return;
            }
            assert!(Instant::now() < deadline, "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// An idle shell, freshly started, has no foreground job: the shell
    /// itself owns the pty's foreground process group the moment it
    /// starts (the spec's own confirmation of `portable-pty`'s
    /// `setsid()`+`TIOCSCTTY`), so this never needs to wait out a real
    /// race - but still polls, not asserts once, against the one race
    /// the design itself names (area of concern C2): a read right at
    /// spawn, before `process_group_leader` can answer at all yet.
    #[test]
    fn an_idle_shell_has_no_foreground_job() {
        let (events_tx, _events_rx) = mpsc::channel();
        let handle = start(
            real_zsh_spec(),
            steg_sdk::PaneId::from_raw(100),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();

        wait_for_foreground_job(
            &handle,
            false,
            "a freshly started, idle shell never reported having no foreground job",
        );

        handle.signal_kill();
        handle.shutdown();
    }

    /// A shell sent `sleep 10\n` (no `&`) through the handle's own input
    /// path answers `true` once the command has actually started.
    /// `sleep 10`, not the design's own `sleep 100`: long enough that
    /// this machine being busy with other work cannot make the sleep
    /// finish on its own before the bounded poll below ever reads
    /// `true` (the one real flake risk here), short enough that a job
    /// this call cannot actually end (below) is not left running for
    /// long. `PaneHandle::signal_kill` signals the *shell's own*
    /// process group, which an interactive `zsh`'s own job control
    /// gives this job a *different* one - confirmed directly, by a
    /// probe run and discarded, not assumed - so this cannot reliably
    /// end the sleep itself, only the shell; the short duration is
    /// this test's only real cleanup.
    #[test]
    fn a_foreground_job_reports_true() {
        let (events_tx, _events_rx) = mpsc::channel();
        let handle = start(
            real_zsh_spec(),
            steg_sdk::PaneId::from_raw(101),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();
        wait_for_foreground_job(
            &handle,
            false,
            "the shell never settled idle before this test's own input",
        );

        handle.send_input(b"sleep 10\n".to_vec()).unwrap();
        wait_for_screen_text(
            &handle,
            "sleep 10",
            "the shell never echoed the submitted line",
        );

        wait_for_foreground_job(
            &handle,
            true,
            "a foreground sleep was never reported as a foreground job",
        );

        handle.signal_kill();
        handle.shutdown();
    }

    /// The same shape, but the shell's own foreground `sleep` is let run
    /// to its own natural end rather than signalled - R1's "a job
    /// ended" case, and a genuine `true`-then-`false` transition on one
    /// handle, not a `false` read that was never preceded by a `true`
    /// one. `sleep 2`, short on purpose: this is the one test in this
    /// module that actually waits out a real process ending, so nothing
    /// is gained by a longer one.
    #[test]
    fn a_foreground_job_that_ends_naturally_returns_to_no_foreground_job() {
        let (events_tx, _events_rx) = mpsc::channel();
        let handle = start(
            real_zsh_spec(),
            steg_sdk::PaneId::from_raw(102),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();

        handle.send_input(b"sleep 2\n".to_vec()).unwrap();
        wait_for_screen_text(
            &handle,
            "sleep 2",
            "the shell never echoed the submitted line",
        );

        wait_for_foreground_job(
            &handle,
            true,
            "the foreground sleep was never reported as a foreground job",
        );
        wait_for_foreground_job(
            &handle,
            false,
            "the shell never regained the pty's foreground process group \
             once its own sleep ended",
        );

        handle.shutdown();
    }

    /// Once the pane's own program has actually exited - the shell
    /// itself, not merely a job inside it ending - `has_foreground_job`
    /// answers `true`, the conservative read (area of concern C2):
    /// `GateState::clear_if_current` clears both `pid` and
    /// `foreground_pgid` on exit (the review finding this task's own
    /// pull request fixed), so neither is `Some`, and `None` either way
    /// counts as "something is running." Doc-15 R97 already closes a
    /// shell pane the instant its own shell exits, before any `pane
    /// close` could ever reach this method on a dead run - this test
    /// is about `has_foreground_job`'s own correctness in isolation,
    /// not a path anything in this crate's own dispatch takes today.
    #[test]
    fn a_shell_that_has_exited_answers_true_the_conservative_read() {
        let (events_tx, events_rx) = mpsc::channel();
        let handle = start(
            real_zsh_spec(),
            steg_sdk::PaneId::from_raw(103),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();

        handle.send_input(b"exit\n".to_vec()).unwrap();

        // Not a bare `recv_timeout`: a fresh run can also send a
        // `PaneEvent::OpenRetried` (an open that took more than one
        // attempt) ahead of its eventual `Exited`, and this test's own
        // point is the state *after* the real exit, so it has to wait
        // for that event specifically, never whichever one happens to
        // arrive first (a review of `closing-an-idle-pane/01` found this
        // test could be handed `OpenRetried` instead, and fail for the
        // wrong reason).
        let deadline = Instant::now() + EVENT_TIMEOUT;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let event = events_rx
                .recv_timeout(remaining)
                .expect("the shell's own exit, within the bound");
            if matches!(event, PaneEvent::Exited { .. }) {
                break;
            }
        }

        assert!(
            handle.has_foreground_job(),
            "an ended run must answer true, the conservative read - never \
             false, which would wrongly suggest nothing is running when \
             in fact the whole pane's program has gone"
        );

        handle.shutdown();
    }
}

/// `CaptureSender::capture` (TASK-1.139), through the real public handle
/// and a real worker thread - proves the worker plumbing (the
/// `PaneCommand::Capture` arm, `render_capture`/`render_rows`) before any
/// socket or dispatch wiring exists, the same "prove the primitive first"
/// order TASK-1.90's own send/capture split used. The socket-level tests
/// in `tests/pane_capture.rs` cover the dispatch/`Runtime` layer on top of
/// this.
#[cfg(test)]
mod capture_tests {
    use std::sync::Arc;
    use std::sync::mpsc;
    use std::time::Duration;

    use super::start;
    use crate::pty::{LaunchSpec, RealLauncher};

    const EVENT_TIMEOUT: Duration = Duration::from_secs(10);
    const TEST_TICK: Duration = Duration::from_millis(1);

    fn real_spec(argv: Vec<&str>) -> LaunchSpec {
        LaunchSpec {
            argv: argv.into_iter().map(str::to_string).collect(),
            cwd: std::env::temp_dir().to_str().unwrap().to_string(),
            env: vec![(
                std::ffi::OsString::from("PATH"),
                std::env::var_os("PATH").unwrap_or_default(),
            )],
            size: (80, 24),
        }
    }

    /// Writes known text, with real trailing spaces `cat` actually
    /// echoes back (not merely a short line with nothing after it -
    /// review finding 1: an *unwritten* cell past a row's own content
    /// renders as an empty run, never a padded one, on this engine, so a
    /// row with nothing explicitly written after it cannot tell
    /// `render_rows`'s own `trim_end` apart from its absence at all; only
    /// a row whose own program really wrote trailing space characters
    /// can), through the real `send_input`/pty path, waits (via
    /// `recv_timeout` on the capture call itself - a real pty write is
    /// fast enough that a single bounded capture, not a poll, is enough
    /// once the program has echoed) and confirms `CaptureSender::
    /// capture(false, ...)` returns it trimmed, the way `render_rows`
    /// promises.
    ///
    /// Negative control, run by hand against this exact test (not
    /// committed as a toggle): with `render_rows`'s own `trim_end` call
    /// removed, this assertion fails - the captured line reads `"hello
    /// capture   "` (the three real trailing spaces `cat` echoed), not
    /// `"hello capture"` - recorded on the task; reverted before this
    /// test was committed.
    #[test]
    fn capture_returns_the_screen_a_real_program_actually_wrote() {
        let (events_tx, _events_rx) = mpsc::channel();
        let handle = start(
            real_spec(vec!["cat"]),
            steg_sdk::PaneId::from_raw(1),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();

        handle.send_input(b"hello capture   \n".to_vec()).unwrap();

        let deadline = std::time::Instant::now() + EVENT_TIMEOUT;
        let text = loop {
            let text = handle
                .capture_sender()
                .capture(false, false, EVENT_TIMEOUT)
                .unwrap();
            if text.contains("hello capture") {
                break text;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "never saw the echoed text; last capture: {text:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        };

        assert!(
            text.lines().any(|line| line == "hello capture"),
            "expected a line reading exactly \"hello capture\" (the real, \
             written trailing spaces trimmed), got: {text:?}"
        );
    }

    /// AC #3/doc-2 section 6: a pane whose program has already ended
    /// still answers `pane.capture` with its real last screen - proven
    /// here at the worker level directly (the socket-level test in
    /// `tests/pane_capture.rs` proves the same through the real
    /// dispatch/`Runtime` path, including the refusal this task must
    /// *not* add).
    #[test]
    fn capture_still_answers_once_the_program_has_ended() {
        let (events_tx, events_rx) = mpsc::channel();
        let handle = start(
            real_spec(vec!["sh", "-c", "printf 'before exit'; exit 0"]),
            steg_sdk::PaneId::from_raw(2),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();

        events_rx
            .recv_timeout(EVENT_TIMEOUT)
            .expect("the real shell's own exit, within the bound");

        let text = handle
            .capture_sender()
            .capture(false, false, EVENT_TIMEOUT)
            .expect("capture must still answer after the program has ended (doc-2 section 6)");
        assert!(
            text.contains("before exit"),
            "expected the last screen's real content, got: {text:?}"
        );
    }

    /// AC #2's other half: a worker that does not answer within the bound
    /// it was given answers `Error::Timeout`, not a hang. Proven at the
    /// channel level directly, with no real pty and nothing to clean up
    /// at all: a `PaneCommand` sent with nobody ever reading the other
    /// end of the channel is indistinguishable, from `CaptureSender::
    /// capture`'s own point of view, from a worker that is genuinely busy
    /// with something ahead of this command in its queue (the real,
    /// end-to-end proof of *that*, with a pane's worker really held, is
    /// `runtime::input::tests::capture_and_dispatch_on_a_busy_panes_own_worker_does_not_stall_an_
    /// unrelated_requests_lock`, through the real `Runtime`; this test
    /// only needs to prove the bounded-wait mechanism itself). `super::
    /// CaptureSender`'s own field is private to `pane` and its
    /// submodules - constructible here directly, since `capture_tests`
    /// is one.
    #[test]
    fn capture_times_out_rather_than_hanging_when_nothing_ever_answers() {
        let (tx, _rx) = mpsc::channel();
        let sender = super::CaptureSender(tx);
        // `_rx` is kept alive (bound, not `_`) so `send` below still
        // succeeds - this is "nobody is reading", not "the worker is
        // gone", the exact distinction `Error::Timeout` exists for.

        let began = std::time::Instant::now();
        let result = sender.capture(false, false, Duration::from_millis(100));
        let elapsed = began.elapsed();

        assert!(
            matches!(result, Err(super::Error::Timeout)),
            "expected Error::Timeout when nothing ever answers, got: {result:?}"
        );
        assert!(
            elapsed < Duration::from_secs(1),
            "capture must return close to its own given bound, not hang past it: took {elapsed:?}"
        );
    }

    /// AC #2/review finding 2: a worker that received the command but is
    /// genuinely gone - its own reply sender dropped without ever
    /// answering, the way a panicked or torn-down worker thread would
    /// leave it - answers `Error::PaneGone`, not `Error::Timeout`: the
    /// busy-vs-gone distinction `Error::Timeout` exists to keep, checked
    /// from its other side.
    #[test]
    fn capture_answers_pane_gone_when_the_reply_sender_is_dropped_without_answering() {
        let (tx, rx) = mpsc::channel();
        let sender = super::CaptureSender(tx);

        // Receives the one `PaneCommand::Capture` this `capture` call
        // below sends, then drops its own `reply` sender immediately,
        // without ever calling `.send(...)` on it - simulating a worker
        // that read the command but died before answering, not one that
        // never read it at all (which `send` itself, not `recv_timeout`,
        // would already catch as `PaneGone`).
        std::thread::spawn(move || {
            // Bounded (TASK-1.137): a plain `recv()` here had no bound -
            // this thread is never joined, so a bug that starved it
            // would otherwise leak a thread silently rather than fail
            // loudly.
            let super::PaneCommand::Capture { reply, .. } = rx
                .recv_timeout(Duration::from_secs(5))
                .expect("the one Capture command this test sends")
            else {
                panic!("expected a Capture command")
            };
            drop(reply);
        });

        let began = std::time::Instant::now();
        let result = sender.capture(false, false, Duration::from_secs(10));
        let elapsed = began.elapsed();

        assert!(
            matches!(result, Err(super::Error::PaneGone)),
            "expected Error::PaneGone when the reply sender is dropped without answering, got: \
             {result:?}"
        );
        assert!(
            elapsed < Duration::from_secs(2),
            "a dropped reply sender must answer promptly, not wait out the full timeout: took \
             {elapsed:?}"
        );
    }
}

/// `pane.send`'s half on the pane's own thread: what it answers for input it is given.
#[cfg(test)]
mod send_tests {
    use std::io::Write;
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use steg_sdk::PaneId;

    use super::{Error, Intake, PaneEvent, PaneHandle, SendInput, start};
    use crate::pty::{LaunchSpec, ProgramLauncher, RealLauncher, SpawnedProgram};

    /// The bound `program_input` puts on unread input.
    const LIMIT: usize = 64 * 1024 * 1024;

    struct Stuck(mpsc::Receiver<()>);

    impl Write for Stuck {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            // Ends only when the test drops the sender.
            let _ = self.0.recv();
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// Runs one real program, whose input is not read until the sender of this is dropped.
    struct NeverReads(Mutex<Option<mpsc::Receiver<()>>>);

    impl ProgramLauncher for NeverReads {
        fn spawn(&self, spec: &LaunchSpec) -> Result<SpawnedProgram, Error> {
            let spawned = RealLauncher::default().spawn(spec)?;
            let held = self.0.lock().unwrap().take().expect("one program");
            Ok(SpawnedProgram {
                writer: Box::new(Stuck(held)),
                ..spawned
            })
        }
    }

    fn pane(script: &str) -> (PaneHandle, mpsc::Sender<()>, mpsc::Receiver<PaneEvent>) {
        let (let_go, held) = mpsc::channel();
        let (events, told) = mpsc::channel();
        let spec = LaunchSpec {
            argv: ["sh", "-c", script].map(str::to_string).to_vec(),
            cwd: std::env::temp_dir().to_str().unwrap().to_string(),
            env: vec![(
                std::ffi::OsString::from("PATH"),
                std::env::var_os("PATH").unwrap_or_default(),
            )],
            size: (80, 24),
        };
        let launcher = NeverReads(Mutex::new(Some(held)));
        let handle = start(
            spec,
            PaneId::from_raw(1),
            Arc::new(launcher),
            events,
            Duration::from_secs(60),
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();
        (handle, let_go, told)
    }

    fn send(handle: &PaneHandle, input: SendInput) -> Intake {
        handle
            .queue_send(input)
            .unwrap()
            .wait(Duration::from_secs(30))
            .unwrap()
    }

    #[test]
    fn a_send_to_a_program_with_too_much_unread_is_answered_not_taken() {
        let (handle, _let_go, _told) = pane("exec sleep 100");

        assert_eq!(
            send(&handle, SendInput::Text("t".repeat(LIMIT))),
            Intake::Taken
        );
        assert_eq!(
            send(&handle, SendInput::Text("more".into())),
            Intake::TooMuchUnread
        );
        assert_eq!(
            send(&handle, SendInput::Keys(vec!["enter".into()])),
            Intake::TooMuchUnread
        );

        handle.signal_kill();
        handle.shutdown();
    }

    #[test]
    fn a_send_with_no_current_run_is_answered_gone() {
        let (handle, _let_go, told) = pane("exit 0");
        while !matches!(
            told.recv_timeout(Duration::from_secs(30))
                .expect("the program ends"),
            PaneEvent::Exited { .. }
        ) {}

        assert_eq!(send(&handle, SendInput::Text("x".into())), Intake::Gone);

        handle.shutdown();
    }
}

/// TASK-1.47: attaching to a pane's screen, the tick, the fan-out and its
/// back-pressure. `maybe_arm_tick` and `run_tick` are proven directly, as
/// pure(-ish) functions - the same reasoning `testing-rust.md` gives for a
/// terminal's own behaviour ("feeding bytes in and reading the screen back,
/// not... the emulator's internals") applies here: these two functions
/// *are* the mechanism, not internals behind it, and calling them directly
/// needs no thread at all for most of what they decide. The full
/// `start`/`PaneHandle` surface is exercised by the handful of tests that
/// need a real worker thread and a real pty.
#[cfg(test)]
mod attach_tests {
    use std::io::Read;
    use std::os::unix::net::UnixStream;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use steg_sdk::{Decoder, EndReason, Frame, PaneId, ScreenUpdate, Size, encode_frame};

    use crate::outbound::{Outbound, run_writer};
    use crate::pty::{LaunchSpec, RealLauncher};
    use crate::test_support::run_bounded;

    use super::{
        AttachState, Attachment, AttachmentId, OUTPUT_PAUSE, PaneEvent, Terminal, flush_ended,
        maybe_arm_tick, output_deadline, run_tick, start,
    };

    const TEST_TICK: Duration = Duration::from_millis(1);

    fn real_spec(argv: Vec<&str>) -> LaunchSpec {
        LaunchSpec {
            argv: argv.into_iter().map(str::to_string).collect(),
            cwd: std::env::temp_dir().to_str().unwrap().to_string(),
            env: vec![(
                std::ffi::OsString::from("PATH"),
                std::env::var_os("PATH").unwrap_or_default(),
            )],
            size: (80, 24),
        }
    }

    /// A real `Outbound`, writing onto a real `UnixStream::pair()` - the
    /// returned stream is this test's own read side; `outbound` is what
    /// `run_tick`/`PaneHandle::arm` enqueue onto. The writer thread is
    /// joined by `finish`, not dropped: every thread this helper starts is
    /// accounted for on every test's own exit path.
    struct FramePair {
        outbound: Arc<Outbound>,
        client: UnixStream,
        writer: std::thread::JoinHandle<()>,
        decoder: Decoder,
    }

    impl FramePair {
        fn new() -> Self {
            let outbound = Arc::new(Outbound::new());
            let (client, server) = UnixStream::pair().unwrap();
            let writer = {
                let outbound = Arc::clone(&outbound);
                std::thread::spawn(move || run_writer(&outbound, server))
            };
            Self {
                outbound,
                client,
                writer,
                decoder: Decoder::new(),
            }
        }

        /// Reads one frame's payload, decoded as a [`ScreenUpdate`] -
        /// bounded, via a real read with a timeout, never a sleep-poll:
        /// the event this waits on is the frame itself arriving.
        fn next_update(&mut self, timeout: Duration) -> (u32, ScreenUpdate) {
            let deadline = Instant::now() + timeout;
            loop {
                if let Ok(Some(frame)) = self.decoder.next_frame() {
                    let update = serde_json::from_slice(&frame.payload)
                        .expect("ScreenUpdate always deserialises from what run_tick sent");
                    return (frame.stream, update);
                }
                let remaining = deadline.saturating_duration_since(Instant::now());
                assert!(!remaining.is_zero(), "no update arrived within {timeout:?}");
                self.client.set_read_timeout(Some(remaining)).unwrap();
                let mut buf = [0_u8; 65536];
                match self.client.read(&mut buf) {
                    Ok(0) => panic!("the writer closed before an update arrived"),
                    Ok(n) => self.decoder.push(&buf[..n]),
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            || e.kind() == std::io::ErrorKind::TimedOut =>
                    {
                        panic!("no update arrived within {timeout:?}")
                    }
                    Err(e) => panic!("read failed: {e}"),
                }
            }
        }

        /// Asserts nothing arrives within `window` - used to prove an
        /// unarmed or detached attachment gets nothing, not inferred from
        /// a successful read elsewhere.
        fn assert_nothing_arrives(&mut self, window: Duration) {
            self.client.set_read_timeout(Some(window)).unwrap();
            let mut buf = [0_u8; 1];
            match self.client.read(&mut buf) {
                Ok(0) => {}
                Ok(_) => panic!("a byte arrived when nothing should have been sent"),
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(e) => panic!("read failed: {e}"),
            }
        }

        fn finish(self) {
            self.outbound.close();
            let writer = self.writer;
            run_bounded(
                "the writer thread to end",
                Duration::from_secs(5),
                move || {
                    let _ = writer.join();
                },
            );
        }
    }

    // --- `maybe_arm_tick`: the arming rule, pure, no thread at all ---------

    #[test]
    fn no_attachments_never_arms() {
        let mut next_tick = None;
        maybe_arm_tick(&mut next_tick, TEST_TICK, &[]);
        assert_eq!(next_tick, None);
    }

    #[test]
    fn an_unarmed_attachment_never_arms() {
        let mut next_tick = None;
        let attachments = [Attachment {
            id: AttachmentId(0),
            stream: 1,
            outbound: None,
            caught_up_to: AttachState::CaughtUp(0),
            last_told_size: Size::new(10, 2),
        }];
        maybe_arm_tick(&mut next_tick, TEST_TICK, &attachments);
        assert_eq!(
            next_tick, None,
            "an attachment with no Outbound yet must never arm a tick - \
             this is the whole of \"no wake-up for an idle or unattached \
             pane\""
        );
    }

    #[test]
    fn one_armed_attachment_arms_a_deadline_roughly_one_tick_away() {
        let mut next_tick = None;
        let attachments = [Attachment {
            id: AttachmentId(0),
            stream: 1,
            outbound: Some(Arc::new(Outbound::new())),
            caught_up_to: AttachState::CaughtUp(0),
            last_told_size: Size::new(10, 2),
        }];
        let before = Instant::now();
        maybe_arm_tick(&mut next_tick, TEST_TICK, &attachments);
        let deadline = next_tick.expect("an armed attachment must arm a deadline");
        assert!(deadline >= before + TEST_TICK);
        assert!(deadline <= Instant::now() + TEST_TICK);
    }

    #[test]
    fn an_already_armed_deadline_is_never_extended() {
        let attachments = [Attachment {
            id: AttachmentId(0),
            stream: 1,
            outbound: Some(Arc::new(Outbound::new())),
            caught_up_to: AttachState::CaughtUp(0),
            last_told_size: Size::new(10, 2),
        }];
        let already = Instant::now() + Duration::from_secs(1);
        let mut next_tick = Some(already);
        maybe_arm_tick(&mut next_tick, TEST_TICK, &attachments);
        assert_eq!(
            next_tick,
            Some(already),
            "maybe_arm_tick must not reset or extend a deadline that is \
             already armed - one arm per dirty window, not one per call"
        );
    }

    // --- `output_deadline`: when output is sent, pure ----------------------

    const TICK: Duration = Duration::from_millis(8);

    #[test]
    fn output_after_a_quiet_spell_is_sent_once_the_program_pauses() {
        let now = Instant::now();
        assert_eq!(output_deadline(now, now, None, TICK), now + OUTPUT_PAUSE);
        assert_eq!(
            output_deadline(now, now, Some(now - TICK * 10), TICK),
            now + OUTPUT_PAUSE
        );
    }

    #[test]
    fn output_that_never_pauses_is_sent_a_tick_after_it_began() {
        let since = Instant::now();
        let now = since + TICK - OUTPUT_PAUSE / 2;
        assert_eq!(output_deadline(now, since, None, TICK), since + TICK);
    }

    #[test]
    fn updates_from_output_are_at_least_a_tick_apart() {
        let last = Instant::now();
        let now = last + TICK / 4;
        assert_eq!(output_deadline(now, now, Some(last), TICK), last + TICK);
    }

    // --- When the worker sends output, on a real pane ----------------------

    /// A pane whose program writes nothing, so that its output is only what a test hands the
    /// worker, with one attachment that has had its first update.
    fn quiet_pane(tick: Duration) -> (super::PaneHandle, FramePair) {
        let (events_tx, _) = mpsc::channel();
        let handle = start(
            real_spec(vec!["sh", "-c", "exec cat"]),
            PaneId::from_raw(1),
            Arc::new(RealLauncher::default()),
            events_tx,
            tick,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();
        let stream = 7;
        let (attachment, _, _) = handle.attach_sender().attach(stream).unwrap();
        let mut frames = FramePair::new();
        frames.outbound.open_stream(stream);
        handle
            .arm(attachment, Arc::clone(&frames.outbound))
            .unwrap();
        frames.next_update(Duration::from_secs(10));
        (handle, frames)
    }

    fn write_output(commands: &mpsc::Sender<super::PaneCommand>) {
        commands
            .send(super::PaneCommand::PtyBytes(b"x".to_vec()))
            .unwrap();
    }

    #[test]
    fn a_program_that_never_pauses_is_still_sent_while_it_writes() {
        let tick = Duration::from_millis(50);
        let (handle, mut frames) = quiet_pane(tick);
        let writing = Arc::new(AtomicBool::new(true));
        // Two writers, so that one of them being preempted does not read as a pause.
        let writers: Vec<_> = (0..2)
            .map(|_| {
                let (commands, writing) = (handle.commands.clone(), Arc::clone(&writing));
                std::thread::spawn(move || {
                    while writing.load(Ordering::Relaxed) {
                        write_output(&commands);
                        let written = Instant::now();
                        while written.elapsed() < OUTPUT_PAUSE / 5 {
                            std::hint::spin_loop();
                        }
                    }
                })
            })
            .collect();

        // Many, so that the odd stall of both writers, which does read as one, cannot make them up.
        let updates = 30;
        let started = Instant::now();
        for _ in 0..updates {
            frames.next_update(tick * 20);
        }
        let took = started.elapsed();

        writing.store(false, Ordering::Relaxed);
        for writer in writers {
            writer.join().unwrap();
        }
        assert!(took < tick * updates * 2, "{updates} updates took {took:?}");
        frames.finish();
        handle.shutdown();
    }

    #[test]
    fn output_sent_just_before_holds_the_next_update_back_a_tick() {
        let tick = Duration::from_millis(500);
        let (handle, mut frames) = quiet_pane(tick);

        let started = Instant::now();
        write_output(&handle.commands);
        frames.next_update(Duration::from_secs(10));
        write_output(&handle.commands);
        frames.next_update(Duration::from_secs(10));

        let took = started.elapsed();
        assert!(took >= tick, "two updates only {took:?} apart");
        frames.finish();
        handle.shutdown();
    }

    #[test]
    fn output_after_a_quiet_spell_does_not_wait_out_a_tick() {
        let tick = Duration::from_secs(2);
        let (handle, mut frames) = quiet_pane(tick);
        // The quiet spell itself, not a wait for anything.
        std::thread::sleep(tick);

        write_output(&handle.commands);

        frames.next_update(tick / 2);
        frames.finish();
        handle.shutdown();
    }

    // --- `run_tick`: the fan-out and back-pressure algorithm ---------------

    #[test]
    fn a_new_attachments_first_tick_is_a_full_screen_not_a_delta() {
        // The engine's own `seq` starts at 0 too (never handed out), so
        // the very first `changes_since` call of this terminal's whole
        // life always answers `Full`, regardless of what the attachment's
        // own `caught_up_to` already is - this is the terminal's own
        // documented behaviour, proven here at the level this task's own
        // code actually depends on it.
        let mut terminal = Terminal::new(10, 2, 100).unwrap();
        terminal.write(b"hi");
        let mut tracked_seq = 0_u64;
        let mut frames = FramePair::new();
        frames.outbound.open_stream(7);
        let mut attachments = [Attachment {
            id: AttachmentId(0),
            stream: 7,
            outbound: Some(Arc::clone(&frames.outbound)),
            caught_up_to: AttachState::CaughtUp(0),
            last_told_size: Size::new(10, 2),
        }];

        run_tick(&mut terminal, &mut tracked_seq, &mut attachments);

        let (stream, update) = frames.next_update(Duration::from_secs(2));
        assert_eq!(stream, 7);
        match update {
            ScreenUpdate::Full { seq, .. } => assert_eq!(seq, 1),
            unexpected @ (ScreenUpdate::Unchanged
            | ScreenUpdate::Delta { .. }
            | ScreenUpdate::Ended { .. }) => {
                panic!("expected Full, got {unexpected:?}")
            }
        }
        assert_eq!(attachments[0].caught_up_to, AttachState::CaughtUp(1));
        frames.finish();
    }

    #[test]
    fn a_caught_up_attachment_gets_a_delta_on_the_next_real_change() {
        let mut terminal = Terminal::new(10, 2, 100).unwrap();
        terminal.write(b"first");
        let mut tracked_seq = 0_u64;
        let mut frames = FramePair::new();
        frames.outbound.open_stream(7);
        let mut attachments = [Attachment {
            id: AttachmentId(0),
            stream: 7,
            outbound: Some(Arc::clone(&frames.outbound)),
            caught_up_to: AttachState::CaughtUp(0),
            last_told_size: Size::new(10, 2),
        }];
        run_tick(&mut terminal, &mut tracked_seq, &mut attachments);
        let (_, first) = frames.next_update(Duration::from_secs(2));
        assert!(matches!(first, ScreenUpdate::Full { .. }));

        terminal.write(b"second");
        run_tick(&mut terminal, &mut tracked_seq, &mut attachments);

        let (_, second) = frames.next_update(Duration::from_secs(2));
        match second {
            ScreenUpdate::Delta { seq, .. } => assert_eq!(seq, tracked_seq),
            unexpected @ (ScreenUpdate::Unchanged
            | ScreenUpdate::Full { .. }
            | ScreenUpdate::Ended { .. }) => panic!(
                "a caught-up attachment's second real change must be a \
                 Delta, not a redundant Full: got {unexpected:?}"
            ),
        }
        frames.finish();
    }

    #[test]
    fn an_attachment_marked_needs_resync_gets_a_fresh_screen_not_the_ticks_own_delta() {
        let mut terminal = Terminal::new(10, 2, 100).unwrap();
        terminal.write(b"first");
        let mut tracked_seq = 0_u64;
        let mut frames = FramePair::new();
        frames.outbound.open_stream(7);
        let mut attachments = [Attachment {
            id: AttachmentId(0),
            stream: 7,
            outbound: Some(Arc::clone(&frames.outbound)),
            caught_up_to: AttachState::CaughtUp(0),
            last_told_size: Size::new(10, 2),
        }];
        run_tick(&mut terminal, &mut tracked_seq, &mut attachments);
        let _ = frames.next_update(Duration::from_secs(2));

        // Force the attachment behind, the same way a full queue would
        // (decision-2 section 6) - never by hand-picking a stale seq, so
        // this exercises the exact state `run_tick` itself sets.
        attachments[0].caught_up_to = AttachState::NeedsResync;
        terminal.write(b"second");
        run_tick(&mut terminal, &mut tracked_seq, &mut attachments);

        let (_, update) = frames.next_update(Duration::from_secs(2));
        match update {
            ScreenUpdate::Full { seq, .. } => assert_eq!(seq, tracked_seq),
            unexpected @ (ScreenUpdate::Unchanged
            | ScreenUpdate::Delta { .. }
            | ScreenUpdate::Ended { .. }) => panic!(
                "NeedsResync must get a fresh Full screen, never a Delta: \
                 got {unexpected:?}"
            ),
        }
        assert_eq!(
            attachments[0].caught_up_to,
            AttachState::CaughtUp(tracked_seq)
        );
        frames.finish();
    }

    /// TASK-1.114 (AC #2; doc-14/R91): an attachment whose own recorded
    /// `last_told_size` is stale gets a fresh `Full` - carrying the
    /// terminal's current size - even on a tick with no content change
    /// at all (`Dirty::Clean`), which `run_tick`'s own top-level check
    /// would otherwise report as `Unchanged` and nothing would ever be
    /// sent. The precondition (stale `last_told_size`, clean content) is
    /// set directly here, not produced by a real resize: every resize
    /// this task tried against the real engine (growing or shrinking
    /// rows alone, no column change) came back `Dirty::Full` or
    /// `Partial`, never `Clean` - `crates/server/tests/attach.rs`'s own
    /// integration test names this and points here for the one thing a
    /// real resize does not exercise.
    ///
    /// Control: reverting `run_tick`'s own `needs_size_catch_up` to a
    /// bare `false` (ignoring `size_stale` entirely) makes this test fail
    /// - recorded as a pair of pull request comments, both ways.
    #[test]
    fn a_stale_recorded_size_gets_a_fresh_screen_even_with_nothing_else_to_report() {
        let mut terminal = Terminal::new(10, 2, 100).unwrap();
        terminal.write(b"hi");
        let mut tracked_seq = 0_u64;
        let mut frames = FramePair::new();
        frames.outbound.open_stream(7);
        let mut attachments = [Attachment {
            id: AttachmentId(0),
            stream: 7,
            outbound: Some(Arc::clone(&frames.outbound)),
            caught_up_to: AttachState::CaughtUp(0),
            last_told_size: Size::new(10, 2),
        }];

        // First tick: catches the one real write up, same as every other
        // test in this module - `caught_up_to` and `last_told_size` both
        // now agree with the terminal's own real state (10x2, unchanged).
        run_tick(&mut terminal, &mut tracked_seq, &mut attachments);
        let _ = frames.next_update(Duration::from_secs(2));

        // Nothing dirties the terminal from here - no `write`, no real
        // `resize` - only this attachment's own recorded size is made
        // stale directly, the one precondition this test is about.
        attachments[0].last_told_size = Size::new(99, 99);

        run_tick(&mut terminal, &mut tracked_seq, &mut attachments);

        let (stream, update) = frames.next_update(Duration::from_secs(2));
        assert_eq!(stream, 7);
        match update {
            ScreenUpdate::Full { screen, seq } => {
                assert_eq!(
                    screen.size,
                    Size::new(10, 2),
                    "the real, current terminal size"
                );
                assert_eq!(seq, tracked_seq);
            }
            unexpected @ (ScreenUpdate::Unchanged
            | ScreenUpdate::Delta { .. }
            | ScreenUpdate::Ended { .. }) => panic!(
                "a stale recorded size with nothing else to report must still get a fresh \
                 Full, never Unchanged or a Delta: got {unexpected:?}"
            ),
        }
        assert_eq!(attachments[0].last_told_size, Size::new(10, 2));
        frames.finish();
    }

    /// decision-2 section 6's own back-pressure policy, proven against a
    /// real, bounded `Outbound` queue - not asserted from the type, run.
    /// Negative control (recorded on the task, not a toggle kept in the
    /// tree): reverting `run_tick`'s `Err(EnqueueDataError::Full |
    /// EnqueueDataError::NotOpen)` arm to `Err(_) => {}` (ignore the
    /// error, leave the attachment's own state as `CaughtUp`) makes this
    /// test fail: the attachment is never marked `NeedsResync`, so the
    /// next real change after the queue drains is wrongly sent as a
    /// `Delta` an already-behind client cannot apply.
    #[test]
    fn a_full_queue_marks_the_attachment_for_resync_without_blocking() {
        let mut terminal = Terminal::new(10, 2, 100).unwrap();
        let mut tracked_seq = 0_u64;
        let outbound = Arc::new(Outbound::new());
        outbound.open_stream(7); // never drained: no writer thread at all
        let mut attachments = [Attachment {
            id: AttachmentId(0),
            stream: 7,
            outbound: Some(Arc::clone(&outbound)),
            caught_up_to: AttachState::CaughtUp(0),
            last_told_size: Size::new(10, 2),
        }];

        // Fills the queue directly (decision-2's own measured `DATA_CAP`,
        // `crate::outbound`'s own constant - not duplicated here, just
        // driven past): same effect as many real ticks' worth of output
        // with nobody reading, without needing that many real writes.
        for i in 0.. {
            terminal.write(format!("line {i}\r\n").as_bytes());
            let before = attachments[0].caught_up_to;
            let started = Instant::now();
            run_tick(&mut terminal, &mut tracked_seq, &mut attachments);
            assert!(
                started.elapsed() < Duration::from_secs(2),
                "run_tick must never block on a full queue"
            );
            if attachments[0].caught_up_to == AttachState::NeedsResync {
                assert_ne!(
                    before,
                    AttachState::NeedsResync,
                    "the attachment should not have started this iteration \
                     already needing a resync"
                );
                break;
            }
            assert!(
                i < 1000,
                "the queue never filled - test is not exercising DATA_CAP"
            );
        }

        outbound.close();
    }

    // --- The real thing: `start`/`PaneHandle::attach`/`arm`/`detach` -------

    /// A row's own text, trimmed trailing blanks stripped by the caller if
    /// it wants that - kept raw here since this helper is only ever used
    /// to search for a known substring, never compared whole.
    fn row_text(row: &steg_sdk::Row) -> String {
        row.iter().map(|run| run.text.as_str()).collect()
    }

    /// Applies one [`ScreenUpdate`] onto a client's own held copy, the way
    /// a real attached client does (decision-2 section 3): `Delta`
    /// replaces only the rows it names, by position; `Full` replaces the
    /// whole thing; `Unchanged` does nothing. `Ended` is not applied here
    /// at all - a caller that cares about it checks for it before
    /// deciding whether there is still a screen update to apply.
    fn apply_update(held: &mut steg_sdk::Screen, update: ScreenUpdate) {
        match update {
            ScreenUpdate::Unchanged | ScreenUpdate::Ended { .. } => {}
            ScreenUpdate::Full { screen, .. } => *held = screen,
            ScreenUpdate::Delta { rows, cursor, .. } => {
                for (position, row) in rows {
                    if let Some(slot) = held.rows.get_mut(usize::from(position)) {
                        *slot = row;
                    }
                }
                held.cursor = cursor;
            }
        }
    }

    fn screen_text(screen: &steg_sdk::Screen) -> String {
        screen
            .rows
            .iter()
            .map(row_text)
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn attaching_returns_the_panes_current_screen_and_updates_follow_it() {
        let (events_tx, _events_rx) = mpsc::channel();
        // `cat`: reflects exactly what this test sends it, on its own -
        // no race with a shell starting up or a prompt rendering, since
        // nothing is written to this pty until this test does so itself.
        let handle = start(
            real_spec(vec!["sh", "-c", "exec cat"]),
            PaneId::from_raw(1),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();

        // Nothing has been sent yet - deterministically blank, no race to
        // synchronise with.
        let stream = 7;
        let (attachment_id, attached_screen, _) = handle.attach_sender().attach(stream).unwrap();
        assert!(
            screen_text(&attached_screen).trim().is_empty(),
            "nothing was written yet: {:?}",
            screen_text(&attached_screen)
        );

        let mut frames = FramePair::new();
        frames.outbound.open_stream(stream);
        handle
            .arm(attachment_id, Arc::clone(&frames.outbound))
            .unwrap();

        // The pty's own line discipline echoes this, and `cat` then writes
        // it back: two lines, in one update or several, applied here as a
        // real client would onto its own held copy. Both have to land
        // before the detach below. `cat`'s copy, left unread, is an update
        // sent while still attached, which the quiet check after the
        // detach would take for one sent after it.
        handle.send_input(b"hello\n".to_vec()).unwrap();

        let mut held = attached_screen;
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let (frame_stream, update) = frames.next_update(
                deadline
                    .saturating_duration_since(Instant::now())
                    .max(Duration::from_millis(1)),
            );
            assert_eq!(frame_stream, stream);
            apply_update(&mut held, update);
            // Both lines and the cursor under them: nothing is left to come.
            if screen_text(&held).matches("hello").count() == 2 && held.cursor.y == 2 {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "never saw both copies of the input land, holding: {:?}",
                screen_text(&held)
            );
        }

        handle.detach(attachment_id).unwrap();
        handle.send_input(b"more\r\n".to_vec()).unwrap();
        frames.assert_nothing_arrives(Duration::from_millis(200));

        frames.finish();
        handle.shutdown();
    }

    /// decision-2 section 3's own ordering rule, the half this layer can
    /// prove without a connection: an attachment never receives anything
    /// before [`super::PaneHandle::arm`] hands it the `Outbound` it sends
    /// to - even when real output happens in between. `connection.rs`'s
    /// own half (queuing the attach reply before calling `Outbound::
    /// open_stream`) is TASK-1.47's step 4, blocked on TASK-1.46's
    /// description vocabulary - named, not silently skipped.
    #[test]
    fn an_attachment_gets_nothing_before_it_is_armed_even_if_output_happens_first() {
        let (events_tx, _events_rx) = mpsc::channel();
        let handle = start(
            real_spec(vec!["sh", "-c", "exec sleep 1000"]),
            PaneId::from_raw(2),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();

        let stream = 3;
        let (attachment_id, _, _) = handle.attach_sender().attach(stream).unwrap();

        handle.send_input(b"before arm\n".to_vec()).unwrap();
        // Lets the worker's own tick (1ms) run several times over with
        // real output pending, unarmed - a real wait, not a sleep this
        // test treats as proof of anything: the actual proof is the read
        // below finding nothing.
        std::thread::sleep(Duration::from_millis(50));

        let mut frames = FramePair::new();
        frames.outbound.open_stream(stream);
        // Still nothing: arming happens on the next line, after this.
        frames.assert_nothing_arrives(Duration::from_millis(50));

        handle
            .arm(attachment_id, Arc::clone(&frames.outbound))
            .unwrap();
        handle.send_input(b"after arm\n".to_vec()).unwrap();
        let _ = frames.next_update(Duration::from_secs(2));

        frames.finish();
        handle.shutdown();
    }

    /// The lead's own named risk: a worker blocked in `recv_timeout`
    /// (a deadline armed) must still notice `Shutdown` promptly, not only
    /// a worker blocked in a plain `recv()`.
    #[test]
    fn shutdown_ends_the_worker_even_while_a_tick_is_armed() {
        let (events_tx, _events_rx) = mpsc::channel();
        let handle = start(
            real_spec(vec!["sh", "-c", "exec sleep 1000"]),
            PaneId::from_raw(4),
            Arc::new(RealLauncher::default()),
            events_tx,
            Duration::from_secs(60), // a deadline far in the future if armed,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();
        let stream = 9;
        let (attachment_id, _, _) = handle.attach_sender().attach(stream).unwrap();
        let frames = FramePair::new();
        handle
            .arm(attachment_id, Arc::clone(&frames.outbound))
            .unwrap();
        handle.send_input(b"x".to_vec()).unwrap(); // arms the far-future deadline

        handle.shutdown();
        frames.finish();
        // No direct join handle from `shutdown` (fire-and-forget, by
        // design - see its own doc); this test's own proof is that the
        // process does not hang waiting for anything further, which the
        // test harness's own timeout already enforces for the whole test.
    }

    // --- TASK-1.128: the pane ending, on an attachment's own stream -------

    #[test]
    fn a_program_that_exits_on_its_own_sends_ended_with_its_real_exit_code_after_its_last_content()
    {
        let (events_tx, _events_rx) = mpsc::channel();
        let handle = start(
            real_spec(vec!["sh", "-c", "echo done; exit 3"]),
            PaneId::from_raw(10),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();

        let stream = 13;
        let (attachment_id, attached_screen, _) = handle.attach_sender().attach(stream).unwrap();
        let mut frames = FramePair::new();
        frames.outbound.open_stream(stream);
        handle
            .arm(attachment_id, Arc::clone(&frames.outbound))
            .unwrap();

        let mut held = attached_screen;
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut saw_content_before_ended = false;
        loop {
            let (frame_stream, update) = frames.next_update(
                deadline
                    .saturating_duration_since(Instant::now())
                    .max(Duration::from_millis(1)),
            );
            assert_eq!(frame_stream, stream);
            if let ScreenUpdate::Ended { reason } = update {
                assert_eq!(reason, EndReason::ProgramExited { exit_code: 3 });
                assert!(
                    saw_content_before_ended,
                    "Ended must arrive after any screen update still owed, never before it"
                );
                break;
            }
            apply_update(&mut held, update);
            if screen_text(&held).contains("done") {
                saw_content_before_ended = true;
            }
            assert!(
                Instant::now() < deadline,
                "never saw Ended, holding: {:?}",
                screen_text(&held)
            );
        }

        // No frame arrives on this stream afterward (AC #1's own letter) -
        // this connection's own `Outbound` was torn down for this stream
        // by `end_stream`, not merely quiet.
        frames.assert_nothing_arrives(Duration::from_millis(200));
        assert_eq!(
            frames.outbound.enqueue_data(stream, b"too-late".to_vec()),
            Err(crate::outbound::EnqueueDataError::NotOpen),
            "the stream must be torn down, not merely idle, once Ended has gone out"
        );

        frames.finish();
        handle.shutdown();
    }

    /// Proves the worker's own flag-precedence logic directly (`if ended.
    /// is_none()`): `MarkClosing`, sent well before the program's own real
    /// exit, is what the eventual `Ended` reports - not the exit code the
    /// program really did end with. The real *ordering* guarantee
    /// (`force_end`'s own pass 0 before its signal) is a socket-level
    /// property proven in `crates/server/tests/attach.rs`'s own forced
    /// -close test, not here; this test only pins down what the worker
    /// does once it has already been told.
    #[test]
    fn mark_closing_sent_before_a_programs_own_exit_is_the_reason_ended_reports() {
        let (events_tx, _events_rx) = mpsc::channel();
        let handle = start(
            real_spec(vec!["sh", "-c", "sleep 0.2; exit 9"]),
            PaneId::from_raw(11),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();

        let stream = 17;
        let (attachment_id, _, _) = handle.attach_sender().attach(stream).unwrap();
        let mut frames = FramePair::new();
        frames.outbound.open_stream(stream);
        handle
            .arm(attachment_id, Arc::clone(&frames.outbound))
            .unwrap();

        // Well before the program's own `sleep 0.2` elapses.
        handle.mark_closing();

        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let (_, update) = frames.next_update(
                deadline
                    .saturating_duration_since(Instant::now())
                    .max(Duration::from_millis(1)),
            );
            if let ScreenUpdate::Ended { reason } = update {
                assert_eq!(
                    reason,
                    EndReason::Closed,
                    "MarkClosing's own reason must win over the real exit code \
                     (9) once it has already been told, not be overwritten by it"
                );
                break;
            }
            assert!(Instant::now() < deadline, "never saw Ended");
        }

        frames.finish();
        handle.shutdown();
    }

    /// Attaching to a pane that already ended is not a race, it is the
    /// ordinary way of looking at one (R97 keeps a pane and its scrollback
    /// around after its program ends) - this waits for the real exit to be
    /// fully processed (`PaneEvent::Exited`, sent from inside the same
    /// `Exited` arm that runs `flush_ended`) before ever calling `attach`/
    /// `arm`, so there is no race to synchronise with: the pane is already,
    /// unambiguously ended by the time this test's own attach happens.
    ///
    /// A fresh `Full` arrives first, then `Ended` - never bare `Ended` -
    /// found by this task's own first draft asserting the opposite and a
    /// *different* test in this same file (a real `echo`'d program,
    /// attached and armed right away, with no deliberate wait for the
    /// exit the way this test's own helper above does) occasionally
    /// failing against it under heavy machine load: `Attach`'s own reply
    /// snapshot (on stream 0, taken at attach time) is not "on this
    /// stream," and a client can race it closing ahead of its own,
    /// separate `arm` call - AC #1's "after any screen update still
    /// owed" is owed on this attachment's own stream regardless of how
    /// it got here.
    #[test]
    fn attaching_to_a_pane_that_already_ended_gets_a_final_full_then_ended() {
        let (events_tx, events_rx) = mpsc::channel();
        let handle = start(
            real_spec(vec!["sh", "-c", "exit 0"]),
            PaneId::from_raw(12),
            Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();

        let event = events_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the program exits almost immediately");
        assert!(matches!(event, PaneEvent::Exited { exit_code: 0, .. }));

        let stream = 19;
        let (attachment_id, _snapshot, _) = handle.attach_sender().attach(stream).unwrap();
        let mut frames = FramePair::new();
        frames.outbound.open_stream(stream);
        handle
            .arm(attachment_id, Arc::clone(&frames.outbound))
            .unwrap();

        let (full_stream, full) = frames.next_update(Duration::from_secs(2));
        assert_eq!(full_stream, stream);
        assert!(
            matches!(full, ScreenUpdate::Full { .. }),
            "a fresh Full must arrive first: got {full:?}"
        );

        let (ended_stream, ended) = frames.next_update(Duration::from_secs(2));
        assert_eq!(ended_stream, stream);
        assert_eq!(
            ended,
            ScreenUpdate::Ended {
                reason: EndReason::ProgramExited { exit_code: 0 }
            },
            "Ended must follow the catch-up Full"
        );
        frames.assert_nothing_arrives(Duration::from_millis(100));

        frames.finish();
        handle.shutdown();
    }

    /// `end_stream`'s own full-queue guarantee (`crate::outbound`'s own
    /// unit tests), exercised through `flush_ended` itself rather than
    /// `Outbound` directly: a backlogged attachment still gets `Ended`.
    ///
    /// Fills the queue with no writer thread running yet (the same shape
    /// `crate::outbound`'s own `a_full_data_queue_drops_the_new_frame_
    /// rather_than_growing_or_blocking` uses) - `FramePair` spawns its
    /// writer at construction, which would race this fill loop against a
    /// concurrently-draining OS socket buffer and make "full" depend on
    /// that buffer's own size rather than on `DATA_CAP`; the writer is
    /// spawned here only once the queue is deterministically at capacity.
    #[test]
    fn flush_ended_still_delivers_its_frame_when_the_attachments_own_queue_is_already_full() {
        let mut terminal = Terminal::new(10, 2, 100).unwrap();
        let mut tracked_seq = 0_u64;
        let outbound = Arc::new(Outbound::new());
        outbound.open_stream(7);
        // Real, decodable filler frames (a real client's own `Decoder`
        // expects valid `ScreenUpdate` JSON on every frame) - `Unchanged`
        // is the cheapest honest stand-in for "some already-queued, now
        // -stale content".
        let filler = encode_frame(&Frame::control(
            7,
            serde_json::to_vec(&ScreenUpdate::Unchanged).unwrap(),
        ))
        .unwrap();
        let mut queued = 0_usize;
        while outbound.enqueue_data(7, filler.clone()).is_ok() {
            queued += 1;
        }
        assert!(
            queued > 0,
            "this test needs a real, non-empty backlog first"
        );

        let mut attachments = vec![Attachment {
            id: AttachmentId(0),
            stream: 7,
            outbound: Some(Arc::clone(&outbound)),
            caught_up_to: AttachState::CaughtUp(0),
            last_told_size: Size::new(10, 2),
        }];

        flush_ended(
            &mut terminal,
            &mut tracked_seq,
            &mut attachments,
            EndReason::Closed,
        );
        assert!(
            attachments.is_empty(),
            "a delivered attachment must be removed"
        );

        outbound.close();
        let (mut client, server) = UnixStream::pair().unwrap();
        // Set once, before the writer thread (and so its own eventual
        // `server` side closing) can possibly exist yet - found by this
        // test actually flaking on calling this *again*, later, once the
        // writer had already finished and dropped `server`: on this
        // platform, `setsockopt(SO_RCVTIMEO)` on a Unix socket whose own
        // peer has already closed answers `EINVAL`, not success, even
        // though reading from it still works fine (immediate EOF) - a
        // real, reproducible platform quirk, not a value-rounding issue
        // (confirmed with a minimal, unrelated repro: `set_read_timeout`
        // on a freshly-paired, never-touched socket never fails, but the
        // identical call fails every time once its own peer has already
        // been dropped). A read timeout, once set, stays set for the
        // socket's whole life - nothing below ever needs to set it again.
        client
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        let writer = std::thread::spawn(move || run_writer(&outbound, server));

        // Loops until `Ended` is actually found, or panics (either via
        // the deadline below, or a closed/broken read) - there is no
        // other way out, so reaching past this loop at all is itself the
        // proof `Ended` arrived, with no separate flag-and-assert needed.
        let mut decoder = Decoder::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match decoder.next_frame() {
                Ok(Some(frame)) => {
                    let update: ScreenUpdate = serde_json::from_slice(&frame.payload)
                        .expect("every frame here is a real ScreenUpdate");
                    if matches!(
                        update,
                        ScreenUpdate::Ended {
                            reason: EndReason::Closed
                        }
                    ) {
                        break;
                    }
                }
                Ok(None) => {
                    assert!(Instant::now() < deadline, "Ended never arrived");
                    let mut buf = [0_u8; 65536];
                    match client.read(&mut buf) {
                        Ok(0) => panic!("the writer closed before Ended arrived"),
                        Ok(n) => decoder.push(&buf[..n]),
                        Err(e)
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                || e.kind() == std::io::ErrorKind::TimedOut => {}
                        Err(e) => panic!("read failed: {e}"),
                    }
                }
                Err(e) => panic!("decode failed: {e}"),
            }
        }
        run_bounded(
            "the writer thread to end",
            Duration::from_secs(5),
            move || {
                writer.join().unwrap();
            },
        );
    }
}

#[cfg(test)]
mod keyboard_refresh_tests {
    use steg_kernel::Terminal;

    use super::{Groups, refresh_keyboard};

    const JOB: Groups = Groups { own: 1, front: 2 };
    const SHELL: Groups = Groups { own: 1, front: 1 };

    #[test]
    fn with_nothing_asked_the_system_is_asked_nothing() {
        let mut terminal = Terminal::new(20, 5, 100).unwrap();
        terminal.write_from(b"text\r\n\x1b[31mmore", || panic!("no request"));
        refresh_keyboard(
            &mut terminal,
            || panic!("no group to read"),
            |_| panic!("no group to look for"),
        );
    }

    #[test]
    fn a_gone_group_loses_its_entry_and_the_front_group_is_taken() {
        let mut terminal = Terminal::new(20, 5, 100).unwrap();
        terminal.write_from(b"\x1b[>1u", || Some(JOB));

        refresh_keyboard(&mut terminal, || Some(SHELL), |_| true);
        assert!(!terminal.disambiguates_keys());
        assert_eq!(terminal.noted_groups(), [2]);
        refresh_keyboard(&mut terminal, || Some(JOB), |_| true);
        assert!(terminal.disambiguates_keys());

        refresh_keyboard(&mut terminal, || Some(SHELL), |_| false);
        assert!(terminal.noted_groups().is_empty());
    }
}
