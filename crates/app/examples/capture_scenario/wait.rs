//! The bounded wait itself (R6): blocks on the harness's own second `steg_sdk::Connection` -
//! attached to the same pane `AppWindow` is - for its next real frame, over a genuine
//! blocking socket read with its own fixed bound, never a fixed sleep and never a loop that
//! polls.
//!
//! Task 05's own resolved question (this intent's spec, Design, "One scenario or two") is
//! why this needs no new accessor on `AppWindow` at all (R11):
//! `crates/server/tests/attach.rs`'s own
//! `two_connections_attached_to_one_pane_each_get_their_own_updates_and_a_detach_does_not_
//! touch_the_other` already proves the server permits a second, independent attachment to
//! one pane, each getting its own updates. This module's connection is exactly that second
//! attachment - opened and owned by `main.rs`, reading the pane's real output directly, with
//! no dependence on what `AppWindow`'s own, separate connection sees or when its own reader
//! thread gets to it.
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
//! module uses instead: the decoded cursor position itself, compared against what it was
//! the last time this module looked (`last_cursor`) - a frame whose own cursor has not
//! actually moved is exactly as uninformative as no frame at all, whatever else it carries.

use std::io::Read;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use steg_sdk::{Connection, Cursor, Incoming, ScreenUpdate};

/// A stuck wait fails the scenario loudly within this bound (R3), rather than hanging -
/// generous enough for a real attach, a real pane and a real server on a loaded machine
/// (this repository's own tests give themselves the same kind of margin against
/// concurrent CPU contention, e.g. `crates/server/tests/attach.rs`'s own `stop_server`),
/// not for a person to wait out by hand.
pub const WAIT_BOUND: Duration = Duration::from_secs(20);

/// The cursor a decoded update itself carries, if it carries one at all - `Unchanged` and
/// `Ended` report nothing new (`steg_sdk::screen::ScreenUpdate`'s own doc), so they are
/// never informative here either way.
fn cursor_of(update: &ScreenUpdate) -> Option<Cursor> {
    match update {
        ScreenUpdate::Full { screen, .. } => Some(screen.cursor),
        ScreenUpdate::Delta { cursor, .. } => Some(*cursor),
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
/// ([`QUIET_WINDOW`]), updating `last_cursor` from whichever of them carries one - called
/// right before dispatching a key, so the *next* call to [`wait_for_pane_output`] compares
/// against the cursor this pane was already at, not a stale value from several steps ago, or
/// from a backlog this call quit draining too early.
///
/// Bounded for the same reason every wait in this module is (R3): a pane producing output
/// faster than this drains it would otherwise loop here without end; one second is generous
/// for draining a short backlog, nowhere near a person's own patience.
pub fn drain_pending(
    stream: &mut UnixStream,
    connection: &mut Connection,
    wanted_stream: u32,
    last_cursor: &mut Option<Cursor>,
) {
    let overall_deadline = Instant::now() + Duration::from_secs(1);
    let mut quiet_since = Instant::now();
    loop {
        match connection.poll() {
            Some(Incoming::StreamControl {
                stream: frame_stream,
                payload,
            }) if frame_stream == wanted_stream => {
                let update: ScreenUpdate = serde_json::from_slice(&payload)
                    .expect("a screen update always deserialises (decision-2 section 3)");
                if let Some(cursor) = cursor_of(&update) {
                    *last_cursor = Some(cursor);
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
        let overall_remaining = overall_deadline.saturating_duration_since(Instant::now());
        if overall_remaining.is_zero() {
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

/// Blocks until a real, *new* frame for `wanted_stream` is decoded off `stream` - one whose
/// own cursor differs from `last_cursor` (or, when `last_cursor` is `None`, the first frame
/// carrying a cursor at all - the attach wait's own case, where there is nothing yet to
/// compare against and any real frame confirms the window attached). Updates `last_cursor`
/// to what it finds before returning, so the caller's next wait compares against this
/// frame's own cursor, not a stale one (the module doc explains why "any next frame" is not
/// enough on its own).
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
    last_cursor: &mut Option<Cursor>,
    mut on_tick: impl FnMut(),
) {
    let deadline = Instant::now() + WAIT_BOUND;
    loop {
        match connection.poll() {
            Some(Incoming::StreamControl {
                stream: frame_stream,
                payload,
            }) if frame_stream == wanted_stream => {
                let update: ScreenUpdate = serde_json::from_slice(&payload)
                    .expect("a screen update always deserialises (decision-2 section 3)");
                if let Some(cursor) = cursor_of(&update)
                    && Some(cursor) != *last_cursor
                {
                    *last_cursor = Some(cursor);
                    return;
                }
                // Either carries no cursor at all (`Unchanged`/`Ended`), or the same one
                // already seen - the pane's own worker tick producing real, decodable
                // traffic for a reason unrelated to the key this wait is about (the module
                // doc's own finding). Either way, equally uninformative: keep waiting for a
                // frame whose own cursor actually differs.
            }
            Some(_) => {} // some other frame - fine, keep waiting for `wanted_stream`
            None => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                assert!(
                    !remaining.is_zero(),
                    "no new pane output arrived on stream {wanted_stream} within \
                     {WAIT_BOUND:?} - the scenario is stuck (R3, R6)"
                );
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
