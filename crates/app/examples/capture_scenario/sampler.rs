//! Advances the scenario's own clock, samples a frame at the fixed interval across every
//! wait (R5), and writes the step-boundary stills and the full recording.
//!
//! `ScenarioClock` is the scenario-only [`steg_app::clock::Clock`] implementation the module
//! docs on `crates/app/src/clock.rs` and this intent's own task point at - it lives here, in
//! the example, never in `src/` (R8, R11). It is a bare `Cell<Instant>`: `now()` only ever
//! reads it back, with no callback into anything else, so holding `CursorFadeState`'s own
//! `RefCell` borrow while `paint_cursor_fade` calls `fade_state.clock.now()`
//! (`crates/app/src/terminal_element.rs`) never re-enters that borrow.
//!
//! Two clocks advance together on every sampled tick, not one: this scenario's own
//! [`ScenarioClock`] (what [`steg_app::terminal_element::paint_cursor_fade`] reads to
//! compute the dissolve's phase) and gpui's own `HeadlessAppContext::advance_clock` (what
//! wakes `schedule_fade_wake`'s pending timer, `cx.background_executor().timer(duration)`,
//! so a *new* paint actually happens reflecting the new phase). `Window::render_to_image`
//! only ever reads back the most recently painted frame
//! (`crates/gpui/src/window.rs::render_to_image`, read directly at the pinned rev) - it
//! never forces a fresh paint - so advancing only this scenario's own clock, with gpui's own
//! dispatcher clock left untouched, would capture the same stale frame every time.
//!
//! [`Drawing`] (gpui's own window/executor) and the wait connection (`wait.rs`'s own
//! parameters) are kept as separate function parameters throughout, rather than one struct
//! holding both: a step's own key-wait needs to hand the wait connection to
//! [`wait::wait_for_pane_output`] while a closure that only touches `Drawing` keeps
//! capturing it - one struct spanning both would make that closure capture the whole thing
//! and conflict with the wait connection being borrowed for the same call.

use std::cell::Cell;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

use gpui::{AnyWindowHandle, HeadlessAppContext, Keystroke, OperatingSystem};
use image::codecs::gif::GifEncoder;
use image::{Delay, Frame, RgbaImage};
use steg_sdk::{Connection, Cursor};

use crate::scenario::{Scenario, Step};
use crate::wait;

/// A scenario-only clock (R8): a plain [`Cell<Instant>`], advanced one fixed tick at a time
/// by this module's own [`run`] - never the wall clock.
pub struct ScenarioClock {
    current: Cell<Instant>,
}

impl ScenarioClock {
    #[must_use]
    pub fn new() -> Self {
        Self {
            current: Cell::new(Instant::now()),
        }
    }

    fn advance(&self, by: Duration) {
        self.current.set(self.current.get() + by);
    }
}

impl Default for ScenarioClock {
    fn default() -> Self {
        Self::new()
    }
}

impl steg_app::clock::Clock for ScenarioClock {
    fn now(&self) -> Instant {
        self.current.get()
    }
}

/// The headless app, the window, and the scenario's own clock - everything one sampled
/// tick or one dispatched key touches. Kept separate from the wait connection (see the
/// module doc).
pub struct Drawing<'a> {
    pub cx: &'a mut HeadlessAppContext,
    pub window: AnyWindowHandle,
    pub clock: &'a ScenarioClock,
}

/// How many extra, short real passes [`tick`] gives `AppWindow`'s own reader thread after
/// its first `run_until_parked` - see that function's own doc for why.
const SETTLE_PASSES: u32 = 5;
const SETTLE_PAUSE: Duration = Duration::from_millis(20);

/// One tick: advances both clocks in lockstep, lets gpui's own executor run (draining the
/// now-due fade-wake timer, and any already-arrived pane update `AppWindow`'s own reader
/// thread has delivered), and captures a frame.
///
/// `wait::wait_for_pane_output` only ever proves that *this harness's own* connection has
/// received the pane's real output (R6) - `AppWindow`'s own connection is a separate real OS
/// thread, reading a different socket, and nothing here can observe whether it has applied
/// that same update to its own model yet (R11 forbids adding an accessor that would). A
/// single `run_until_parked` call drains whatever that thread has *already* delivered by the
/// moment this runs, nothing more - found directly, as a step whose still silently failed to
/// reflect its own key despite this harness's own wait already having seen the real event.
/// The bounded, fixed number of short real passes below is what actually closes that gap: a
/// real OS thread genuinely needs some wall-clock time to run on a loaded machine, and this
/// gives it some, deterministically the same amount on every call - it does not change *how
/// many* ticks this scenario takes (R2's own frame-count determinism), only how long each one
/// is allowed to take in real time, which this scenario's own clock values never read.
fn tick(drawing: &mut Drawing<'_>, interval: Duration, frames: &mut Vec<RgbaImage>) -> RgbaImage {
    drawing.clock.advance(interval);
    drawing.cx.advance_clock(interval);
    drawing.cx.run_until_parked();
    for _ in 0..SETTLE_PASSES {
        std::thread::sleep(SETTLE_PAUSE);
        drawing.cx.run_until_parked();
    }
    let frame = drawing
        .cx
        .capture_screenshot(drawing.window)
        .expect("the headless renderer returns a frame for an unshown window");
    frames.push(frame.clone());
    frame
}

/// Dispatches `key` through gpui's own, always-public `Window::dispatch_keystroke` - never
/// OS-level input injection (R1): this calls into the window's existing key-handling chain
/// exactly as a real keystroke would, in process, with nothing reaching the operating
/// system's own event queue.
fn dispatch(drawing: &mut Drawing<'_>, key: &str) {
    let keystroke = Keystroke::parse_with_os(key, OperatingSystem::Mac)
        .unwrap_or_else(|error| panic!("bad keystroke {key:?} in the scenario: {error}"));
    drawing
        .cx
        .update_window(drawing.window, |_, window, cx| {
            window.dispatch_keystroke(keystroke, cx);
        })
        .expect("dispatch the scripted keystroke");
}

/// Maps one character of a [`Step::Type`]'s own fixed line to the keystroke source string
/// [`Keystroke::parse_with_os`] expects.
///
/// Every character this tool's scenarios type is plain ASCII, so this never needs more than
/// gpui's own named `"space"` key and a bare single-character string: `Keystroke`'s own
/// parser already turns a lone uppercase ASCII letter into shift plus its lowercase form
/// (`S` becomes shift-s, read back out through `key_char` as `S` again), and turns a lone
/// `"-"` into the literal hyphen key - its own documented special case for a key string that
/// `ends_with('-')` - rather than an empty, invalid modifier list. Every other printable ASCII
/// character (a digit, `[`, `]`, `{`, `}`, `=`, `>`, a lowercase letter) already parses as
/// itself with no help from this function.
fn keystroke_for_char(ch: char) -> String {
    if ch == ' ' {
        "space".to_string()
    } else {
        ch.to_string()
    }
}

/// Runs every step of `scenario`, writing each step's own boundary still to
/// `out_dir/<index>.png` and the full ordered sequence of every sampled frame to
/// `out_dir/recording.gif` (R5). `wait_stream`/`wait_connection`/`wait_attachment` are the
/// harness's own second connection, attached to the same pane `drawing.window` is
/// (`wait.rs`'s own doc) - used only to know when the pane's real output has reached the
/// server, never to read or apply its content. `last_cursor` is the same cell
/// [`wait_for_attach`] already seeded - carried in across the call so this run's own first
/// key compares against the cursor the attach wait last saw, never `None` again (`wait.rs`'s
/// own doc: `None` is only ever "nothing to compare against yet"). Returns the number of
/// frames in the recording, for the caller's own report.
pub fn run(
    drawing: &mut Drawing<'_>,
    wait_stream: &mut UnixStream,
    wait_connection: &mut Connection,
    wait_attachment: u32,
    last_cursor: &mut Option<Cursor>,
    scenario: &Scenario,
    out_dir: &Path,
) -> usize {
    std::fs::create_dir_all(out_dir).expect("create the scenario's own output directory");
    let mut frames: Vec<RgbaImage> = Vec::new();

    for (index, step) in scenario.steps.iter().enumerate() {
        let boundary = match step {
            Step::Key {
                key,
                expect_pane_output,
            } => {
                // Discards anything already queued on the wait connection before this key
                // is even sent, and updates `last_cursor` from whichever of it carries one -
                // otherwise the wait just below could resolve on a frame the pane's own
                // worker tick produced earlier, for an unrelated reason, before this key's
                // real effect ever arrives (`wait::drain_pending`'s own doc: found exactly
                // this way, as a non-reproducible frame across two runs, R2).
                wait::drain_pending(wait_stream, wait_connection, wait_attachment, last_cursor);
                dispatch(drawing, key);
                if *expect_pane_output {
                    // R6: bounded wait on a *new* real event (its own cursor differs from
                    // `last_cursor` - `wait.rs`'s own doc explains why "any next frame" was
                    // not enough) - never a fixed sleep, never a poll-and-check loop.
                    // `on_tick` is a no-op here, deliberately (R2): how many times this
                    // read-with-timeout loop retries before the real event lands depends on
                    // real wall-clock scheduling, which varies run to run even on the same
                    // machine - sampling on every retry would make the recording's own frame
                    // count, and therefore this step's own boundary still, byte-identical
                    // only by chance. Only the *quiet* wait (`Step::Wait`, below) ticks a
                    // fixed, author-chosen number of times, which is deterministic by
                    // construction.
                    wait::wait_for_pane_output(
                        wait_stream,
                        wait_connection,
                        wait_attachment,
                        scenario.interval,
                        last_cursor,
                        || {},
                    );
                    // Exactly one tick once the real event has landed, so this step's own
                    // boundary still reflects it - the only sample this step contributes.
                    tick(drawing, scenario.interval, &mut frames)
                } else {
                    // This key's own point is that it produces no pane output at all
                    // (`scenario.rs`'s own doc on `expect_pane_output`) - nothing to wait
                    // for, so this takes exactly one sample, after letting gpui's own
                    // executor run once, so the key's *own* synchronous effect
                    // (`on_key_down`'s `show_whole`/`cx.notify()`) still shows.
                    tick(drawing, scenario.interval, &mut frames)
                }
            }
            Step::Wait(duration) => {
                let ticks = ticks_for(*duration, scenario.interval);
                let mut last = None;
                for _ in 0..ticks {
                    last = Some(tick(drawing, scenario.interval, &mut frames));
                }
                last.expect("a wait step samples at least one tick")
            }
            Step::Type(text) => {
                // Same per-character mechanism as a `Step::Key` with `expect_pane_output`
                // true (drain anything stale, dispatch, wait for the tty's own echo to
                // actually land, then exactly one tick) - run once per character so the
                // recording shows the line appear, but only the *last* character's tick is
                // this step's own boundary still (`scenario.rs`'s own doc on `Step::Type`).
                let mut boundary = None;
                for ch in text.chars() {
                    let key = keystroke_for_char(ch);
                    wait::drain_pending(wait_stream, wait_connection, wait_attachment, last_cursor);
                    dispatch(drawing, &key);
                    wait::wait_for_pane_output(
                        wait_stream,
                        wait_connection,
                        wait_attachment,
                        scenario.interval,
                        last_cursor,
                        || {},
                    );
                    boundary = Some(tick(drawing, scenario.interval, &mut frames));
                }
                boundary.expect("scenario.rs refuses an empty `text` step")
            }
        };
        write_png(out_dir, index, &boundary);
    }

    write_gif(out_dir, &frames, scenario.interval);
    frames.len()
}

/// Waits (bounded, R6) for `drawing`'s own window to finish attaching - the one event this
/// module waits for that isn't part of the scripted timeline. `AppWindow`'s own startup
/// (`crates/app/src/startup.rs::attach_over`) always declares a size immediately on a
/// successful attach, which the kernel always broadcasts to every attachment, including
/// this harness's own second one, as that pane's first-ever declared size - the real event
/// this call waits for. `last_cursor` starts `None` (nothing seen yet), so the first frame
/// carrying any cursor at all satisfies this wait (`wait.rs`'s own doc) - the caller keeps
/// this same cell and passes it on to [`run`], so the scripted timeline's own first key
/// compares against the cursor this call last saw, never against `None` again. `on_tick` is
/// a no-op (R2's own reasoning on the `Step::Key` branch above applies here too: how long
/// this takes is real wall-clock-dependent, so sampling on every retry would make this run's
/// own first frames non-reproducible) - one deterministic clock advance, once the real event
/// has landed, lets gpui's own executor apply it before the scripted timeline ever reads the
/// window. This step is harness setup, not a scripted step, so - unlike [`tick`] - it
/// captures no frame of its own: there is nothing to put it in (no still, no recording slot)
/// and nothing here ever reads one back.
pub fn wait_for_attach(
    drawing: &mut Drawing<'_>,
    wait_stream: &mut UnixStream,
    wait_connection: &mut Connection,
    wait_attachment: u32,
    last_cursor: &mut Option<Cursor>,
    interval: Duration,
) {
    wait::wait_for_pane_output(
        wait_stream,
        wait_connection,
        wait_attachment,
        interval,
        last_cursor,
        || {},
    );
    drawing.clock.advance(interval);
    drawing.cx.advance_clock(interval);
    drawing.cx.run_until_parked();
}

/// How many fixed-interval ticks a wait of `duration` samples - at least one, even for a
/// wait shorter than one interval, so every step contributes its own boundary frame.
fn ticks_for(duration: Duration, interval: Duration) -> u32 {
    let ticks = duration.as_millis() / interval.as_millis().max(1);
    u32::try_from(ticks).unwrap_or(u32::MAX).max(1)
}

fn write_png(out_dir: &Path, index: usize, frame: &RgbaImage) {
    let path = out_dir.join(format!("{index}.png"));
    frame
        .save(&path)
        .unwrap_or_else(|error| panic!("write the still {path:?}: {error}"));
}

/// Writes every sampled frame, in order, as one animated GIF (never a recording naming or
/// embedding anything from this machine - `image`'s own GIF encoder carries no such
/// metadata).
fn write_gif(out_dir: &Path, frames: &[RgbaImage], interval: Duration) {
    let path = out_dir.join("recording.gif");
    let file =
        std::fs::File::create(&path).unwrap_or_else(|error| panic!("create {path:?}: {error}"));
    let writer = std::io::BufWriter::new(file);
    let mut encoder = GifEncoder::new(writer);
    let delay = Delay::from_saturating_duration(interval);
    let gif_frames = frames
        .iter()
        .map(|frame| Frame::from_parts(frame.clone(), 0, 0, delay));
    encoder
        .encode_frames(gif_frames)
        .unwrap_or_else(|error| panic!("encode {path:?}: {error}"));
    // `GifEncoder`'s own `Drop` writes the GIF trailer (the underlying `gif::Encoder`'s own
    // `Drop`, `gif-0.14.2/src/encoder.rs::write_trailer`); the `BufWriter` beneath it flushes
    // on drop too - both run here, at the end of this scope, before this function returns.
    drop(encoder);
}
