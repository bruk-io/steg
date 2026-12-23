//! The bounded wait itself (R6): blocks on the harness's own second `steg_sdk::Connection` -
//! attached to the same pane `AppWindow` is - for its next real frame, over a genuine
//! blocking socket read with its own fixed bound, never a fixed sleep and never a loop that
//! polls.
//!
//! Task 05's own resolved question (this intent's spec, Design, "One scenario or two") is why
//! this module's own connection needs no accessor on `AppWindow` at all:
//! `crates/server/tests/attach.rs`'s own
//! `two_connections_attached_to_one_pane_each_get_their_own_updates_and_a_detach_does_not_
//! touch_the_other` already proves the server permits a second, independent attachment to
//! one pane, each getting its own updates. This module's connection is exactly that second
//! attachment - opened and owned by `main.rs`, reading the pane's real output directly, with
//! no dependence on what `AppWindow`'s own, separate connection sees or when its own reader
//! thread gets to it. What *does* need one - a later finding, not this module's own design -
//! is confirming the other side of that: whether `AppWindow`'s own connection has applied an
//! update this module already saw the server send. `AppWindow::last_applied_seq` is that
//! disclosed, read-only departure from R11 (`sampler.rs`'s own `wait_for_model_seq`, this
//! task's own pull request) - this module's own job stays exactly what task 05 settled: prove
//! only that the *server* sent something, never read or apply it.
//!
//! **Why "the next frame" is not enough on its own, found while building this task:** the
//! pane's own worker tick keeps producing real, decodable `StreamControl` frames on a
//! schedule of its own even with no key ever sent (observed directly - several `Delta`
//! frames with a moving cursor arrived on this connection during the *attach* wait, before
//! the scripted timeline's first key). Waiting only for "any next frame" can therefore
//! resolve on one of those, before the key just dispatched has actually reached the model -
//! caught exactly this way, as a frame that silently failed to reflect its own key, byte
//! for byte identical to the frame before it, and reproducibly so (not a timing fluke - the
//! same two-run comparison this scenario's own evidence runs). The real discriminator this
//! module uses instead: the pane-wide sequence number itself (`seq`,
//! `crates/kernel/src/terminal.rs`'s own `tracked_seq`), compared against what it was the
//! last time this module looked (`last_seq`) - a frame whose own `seq` has not moved past
//! that is exactly as uninformative as no frame at all, whatever else it carries. `seq` is
//! pane-wide, not per-attachment (`tracked_seq`'s own doc, confirmed by reading `pane.rs`'s
//! own `run_tick`), so a value this module sees on its own, independent connection is the
//! same value `AppWindow`'s own, separate connection will eventually see too - what lets
//! `sampler.rs`'s own `wait_for_model_seq` wait on that model for this exact number, rather
//! than merely "some update, at some point" (this task's own pull request).

use std::io::{Read, Write as _};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use serde_json::{Map, Value};
use steg_sdk::{Connection, Incoming, Response, ScreenUpdate};

/// A stuck wait fails the scenario loudly within this bound (R3), rather than hanging -
/// generous enough for a real attach, a real pane and a real server on a loaded machine
/// (this repository's own tests give themselves the same kind of margin against
/// concurrent CPU contention, e.g. `crates/server/tests/attach.rs`'s own `stop_server`),
/// not for a person to wait out by hand.
pub const WAIT_BOUND: Duration = Duration::from_secs(20);

/// The `seq` a decoded update itself carries, if it carries one at all - `Unchanged` and
/// `Ended` carry none (`steg_sdk::screen::ScreenUpdate`'s own doc), so they are never
/// informative here either way.
fn seq_of(update: &ScreenUpdate) -> Option<u64> {
    match update {
        ScreenUpdate::Full { seq, .. } | ScreenUpdate::Delta { seq, .. } => Some(*seq),
        ScreenUpdate::Unchanged | ScreenUpdate::Ended { .. } => None,
    }
}

/// How long this must see *nothing* arrive before it trusts that the backlog is really
/// drained - longer than one read's own short timeout, deliberately: a single quiet read is
/// not enough to tell "nothing more is coming" apart from "the next already-in-flight frame
/// just has not reached this socket yet" (found exactly this way: a single-millisecond quiet
/// read let this function return early, mid-backlog, leaving `last_cursor` stale for the
/// wait right after it to wrongly resolve on).
const QUIET_WINDOW: Duration = Duration::from_millis(50);

/// Discards every frame for `wanted_stream` arriving over a quiet window of real time
/// ([`QUIET_WINDOW`]), updating `last_seq` from whichever of them carries one - called right
/// before dispatching a key, so the *next* call to [`wait_for_pane_output`] compares against
/// the `seq` this pane was already at, not a stale value from several steps ago, or from a
/// backlog this call quit draining too early.
///
/// Bounded for the same reason every wait in this module is (R3): a pane producing output
/// faster than this drains it would otherwise loop here without end; one second is generous
/// for draining a short backlog, nowhere near a person's own patience.
pub fn drain_pending(
    stream: &mut UnixStream,
    connection: &mut Connection,
    wanted_stream: u32,
    last_seq: &mut u64,
) {
    let overall_deadline = Instant::now() + Duration::from_secs(1);
    let mut quiet_since = Instant::now();
    loop {
        // Checked first, every pass, never only once the `None` arm below is reached (the
        // same re-review finding `wait_for_pane_output` above now guards against): a run
        // of `Some(_)` matches in a row must not let this loop outrun its own one-second
        // bound before the overall deadline is ever consulted.
        let overall_remaining = overall_deadline.saturating_duration_since(Instant::now());
        if overall_remaining.is_zero() {
            return;
        }
        match connection.poll() {
            Some(Incoming::StreamControl {
                stream: frame_stream,
                payload,
            }) if frame_stream == wanted_stream => {
                let update: ScreenUpdate = serde_json::from_slice(&payload)
                    .expect("a screen update always deserialises (decision-2 section 3)");
                if let Some(seq) = seq_of(&update) {
                    *last_seq = seq;
                }
                quiet_since = Instant::now();
                continue;
            }
            Some(_) => {
                quiet_since = Instant::now();
                continue;
            }
            None => {}
        }
        if quiet_since.elapsed() >= QUIET_WINDOW {
            return;
        }
        stream
            .set_read_timeout(Some(overall_remaining.min(Duration::from_millis(5))))
            .expect("set a read timeout");
        let mut buf = [0_u8; 65536];
        match stream.read(&mut buf) {
            Ok(0) => return,
            Ok(n) => {
                connection.receive(&buf[..n]);
                quiet_since = Instant::now();
            }
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(error) => panic!("reading from the server while draining pending output: {error}"),
        }
    }
}

/// Sends `bytes` straight to the pane through this harness's own second connection -
/// never through the real window's own `Writer` (this task's own addition, confirmed
/// necessary while building the `scrollback.toml` fixture, not assumed: any input through
/// the real window's own `AppWindow::send_bytes` resets `Scrollback`'s own anchor, R3's
/// own "a key... returns the view to the live screen first" - exactly the one thing a
/// "new output arrives while scrolled back, and the view does not move" step must *not*
/// trigger, and a pane's own program has no way to produce new output entirely on its own
/// that this harness could wait on deterministically otherwise). `steg_sdk::Connection::
/// send_data` only encodes the frame (the sdk does no I/O of its own, R102/R110); this is
/// the one place in this module that actually writes bytes to the socket, the same shape
/// every setup call in `main.rs` already is. `crates/server/tests/attach.rs`'s own `two_
/// connections_attached_to_one_pane_each_get_their_own_updates_...` (this module's own doc)
/// already establishes that a second attachment can act on the same pane independently of
/// the first - this is that, used for input instead of only ever reading.
///
/// # Panics
/// If encoding or sending the frame fails.
pub fn send_pane_input(
    stream: &mut UnixStream,
    connection: &Connection,
    wanted_stream: u32,
    bytes: &[u8],
) {
    let frame = connection
        .send_data(wanted_stream, bytes)
        .expect("encode a data frame for the harness's own second connection");
    stream
        .write_all(&frame)
        .expect("send pane input over the harness's own second connection");
}

/// Sends one API call over the harness's own second connection and blocks (bounded,
/// [`WAIT_BOUND`]) for its own matching reply - `a-window-to-work-in` task 09's own addition,
/// for a mid-scenario `Step::Call`/`Step::ExpectPaneCount`. The same shape `main.rs`'s own
/// `call()` helper is for the control connection, with one real difference this function
/// exists to make: every `StreamControl` frame for `wanted_stream` seen while waiting for the
/// reply is folded into `last_seq` here (exactly as [`drain_pending`] already does), never
/// silently dropped the way `main.rs`'s own `block_until` drops everything its own `want`
/// closure does not recognise. Found while building this task, not assumed: a mid-scenario
/// mutation (which produces no pane output of its own) can still be followed by a step that
/// *does* wait on one (a key, `pane_input`, ...) - dropping a real frame here would leave
/// `last_seq` stale, so that next wait would block for a `seq` already past, silently timing
/// out at its own bound for a frame that had already arrived.
///
/// # Panics
/// If no reply arrives within [`WAIT_BOUND`], or the connection closes first.
pub fn call(
    stream: &mut UnixStream,
    connection: &mut Connection,
    wanted_stream: u32,
    last_seq: &mut u64,
    method: &str,
    params: Map<String, Value>,
) -> Response {
    let (id, bytes) = connection
        .call(method, params)
        .unwrap_or_else(|error| panic!("{method}: {error:?}"));
    stream
        .write_all(&bytes)
        .unwrap_or_else(|error| panic!("sending {method}: {error}"));
    let deadline = Instant::now() + WAIT_BOUND;
    loop {
        match connection.poll() {
            Some(Incoming::Reply {
                id: reply_id,
                response,
            }) if reply_id == id => return response,
            Some(Incoming::StreamControl {
                stream: frame_stream,
                payload,
            }) if frame_stream == wanted_stream => {
                let update: ScreenUpdate = serde_json::from_slice(&payload)
                    .expect("a screen update always deserialises (decision-2 section 3)");
                if let Some(seq) = seq_of(&update) {
                    *last_seq = seq;
                }
            }
            Some(_) => {} // some other frame - fine, keep waiting for this call's own reply
            None => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                assert!(
                    !remaining.is_zero(),
                    "{method}: no reply arrived within {WAIT_BOUND:?} (R3, R6)"
                );
                stream
                    .set_read_timeout(Some(remaining.min(Duration::from_millis(500))))
                    .expect("set a read timeout");
                let mut buf = [0_u8; 65536];
                match stream.read(&mut buf) {
                    Ok(0) => panic!(
                        "{method}: the server closed this run's own harness connection while \
                         waiting for a reply"
                    ),
                    Ok(n) => connection.receive(&buf[..n]),
                    Err(error)
                        if matches!(
                            error.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) => {}
                    Err(error) => {
                        panic!(
                            "{method}: reading from the server while waiting for a reply: {error}"
                        )
                    }
                }
            }
        }
    }
}

/// Blocks until a real, *new* frame for `wanted_stream` is decoded off `stream` - one whose
/// own `seq` is past `last_seq` (starting at `0`, the attach wait's own case: nothing yet to
/// compare against, so any real frame with a `seq` at all confirms the window attached,
/// `seq`'s own "`0` is never handed out" convention, `crates/kernel/src/terminal.rs`'s own
/// doc). Updates `last_seq` to what it finds, and returns that same value, so the caller can
/// both compare its *next* wait against it and hand it to `sampler.rs`'s own
/// `wait_for_model_seq` - the harness's own proof that the *server* sent this, never proof
/// that `AppWindow`'s own model has applied it (module doc).
///
/// Calls `on_tick` once for every `interval` of real time spent waiting with nothing yet
/// decoded - the sampler's own hook to advance the scenario's clock and capture a frame
/// while this wait is still open (R5: "sampled... across every wait", not only once at the
/// end). `on_tick` is never called after this function returns: the caller still owes one
/// more sample once the real event itself has landed, so this function's own job ends at
/// the event, never the following frame.
///
/// This is still a genuine blocking read with its own bound each time, the same shape
/// `crates/server/tests/attach.rs`'s own `next_update` already uses - `interval` only
/// shortens *this* read's own timeout so `on_tick` gets a turn between reads, it never turns
/// this into a sleep-and-check loop: every wake here is either real data arriving or this
/// read's own timeout elapsing, nothing manufactured.
///
/// # Panics
/// If no new frame for `wanted_stream` arrives within [`WAIT_BOUND`] of real time, or the
/// connection closes first.
pub fn wait_for_pane_output(
    stream: &mut UnixStream,
    connection: &mut Connection,
    wanted_stream: u32,
    interval: Duration,
    last_seq: &mut u64,
    mut on_tick: impl FnMut(),
) -> u64 {
    let deadline = Instant::now() + WAIT_BOUND;
    loop {
        // Checked first, every pass, never only on the `None` arm below (a re-review
        // finding on this task's own pull request): a real pane produces other,
        // uninformative traffic of its own (the module doc's own finding, right above),
        // so a run of `Some(_)` matches in a row must not let this loop outrun
        // `WAIT_BOUND` before ever reaching the arm that used to be the only place this
        // was checked.
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(
            !remaining.is_zero(),
            "no new pane output arrived on stream {wanted_stream} within \
             {WAIT_BOUND:?} - the scenario is stuck (R3, R6)"
        );
        match connection.poll() {
            Some(Incoming::StreamControl {
                stream: frame_stream,
                payload,
            }) if frame_stream == wanted_stream => {
                let update: ScreenUpdate = serde_json::from_slice(&payload)
                    .expect("a screen update always deserialises (decision-2 section 3)");
                if let Some(seq) = seq_of(&update)
                    && seq > *last_seq
                {
                    *last_seq = seq;
                    return seq;
                }
                // Either carries no `seq` at all (`Unchanged`/`Ended`), or one already seen
                // - the pane's own worker tick producing real, decodable traffic for a
                // reason unrelated to the key this wait is about (the module doc's own
                // finding). Either way, equally uninformative: keep waiting for a frame
                // whose own `seq` actually moves past `last_seq`.
            }
            Some(_) => {} // some other frame - fine, keep waiting for `wanted_stream`
            None => {
                let read_timeout = interval.min(remaining);
                stream
                    .set_read_timeout(Some(read_timeout))
                    .expect("set a read timeout");
                let mut buf = [0_u8; 65536];
                match stream.read(&mut buf) {
                    Ok(0) => panic!(
                        "the server closed the connection while waiting for pane output on \
                         stream {wanted_stream}"
                    ),
                    Ok(n) => connection.receive(&buf[..n]),
                    Err(error)
                        if matches!(
                            error.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) =>
                    {
                        on_tick();
                    }
                    Err(error) => {
                        panic!("reading from the server while waiting for pane output: {error}")
                    }
                }
            }
        }
    }
}
