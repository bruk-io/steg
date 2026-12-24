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
use std::io::Read;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

use gpui::{
    AnyWindowHandle, HeadlessAppContext, Keystroke, Modifiers, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, OperatingSystem, PlatformInput, ScrollDelta, ScrollEvent, ScrollSource,
    TouchPhase, WindowHandle, point, px,
};
use image::codecs::gif::GifEncoder;
use image::{Delay, Frame, RgbaImage};
use steg_app::AppWindow;
use steg_sdk::{Connection, Layout, PaneId, SessionRecord, TabRecord};

use crate::calls;
use crate::scenario::{
    Confirm, MouseAction, Scenario, ShownFind, ShownPalette, ShownSession, ShownTab, Step, TabShape,
};
use crate::wait;

/// How long [`wait_for_pane_count`] waits, in total, before failing the run loudly (R3, R6) -
/// the same generous order of magnitude [`MODEL_CONFIRM_BOUND`] gives, even though the
/// kernel's own synchronous reply ordering (`.claude/rules/kernel.md`) means a mid-scenario
/// `Step::Call`'s own mutation is already applied by the time its own reply is in hand, so this
/// should always resolve on its very first pass - a condition genuinely checked, never merely
/// assumed to already hold (`Step::ExpectPaneCount`'s own doc).
const PANE_COUNT_CONFIRM_BOUND: Duration = Duration::from_secs(20);

/// How often [`wait_for_pane_count`] re-queries the server between passes, if its first query
/// does not already match - the same cadence [`MODEL_POLL_INTERVAL`] gives a comparable wait.
const PANE_COUNT_POLL_INTERVAL: Duration = Duration::from_millis(5);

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

/// The headless app, the window (both as the type-erased handle `capture_screenshot`/
/// `dispatch_keystroke` need, and as the typed handle that reads `AppWindow`'s own state
/// back - [`model_seq`]'s own doc), the never-shown decoy window a [`Step::Focus(false)`]
/// activates in the real window's place (task 09's own addition - `main.rs`'s own module doc
/// on why one exists at all), and the scenario's own clock - everything one sampled tick or
/// one dispatched key touches. Kept separate from the wait connection (see the module doc).
pub struct Drawing<'a> {
    pub cx: &'a mut HeadlessAppContext,
    pub window: AnyWindowHandle,
    pub typed_window: WindowHandle<AppWindow>,
    pub decoy: AnyWindowHandle,
    pub clock: &'a ScenarioClock,
}

/// One tick: advances both clocks in lockstep, lets gpui's own executor run once (draining
/// the now-due fade-wake timer, and whatever `AppWindow`'s own reader thread has *already*
/// delivered by this moment), and captures a frame.
///
/// Callers owe this function one thing it does not check itself: by the time this is
/// called, whatever this step's own boundary still needs to show must already be true of
/// `AppWindow`'s own model - confirmed, not merely likely. For a step that dispatches a key
/// expecting pane output, that confirmation is [`wait_for_model_seq`]; for a step that
/// expects none (`Confirm::NoOutput`), there is nothing in flight to confirm in the first
/// place (this function's own module doc on that arm of [`run`]). This function used to
/// paper over that itself, with a fixed number of short sleeps before every single capture
/// (`fd856b3b`'s own `SETTLE_PASSES`/`SETTLE_PAUSE`) - found, on review, to be exactly the
/// "fixed sleep" R6 rules out: nothing stopped it from capturing before the model had
/// actually caught up on a more loaded machine, silently, with no diagnostic and exit `0`.
fn tick(drawing: &mut Drawing<'_>, interval: Duration, frames: &mut Vec<RgbaImage>) -> RgbaImage {
    drawing.clock.advance(interval);
    drawing.cx.advance_clock(interval);
    drawing.cx.run_until_parked();
    // An unshown window is never told that the display wants a frame, which is what a fading
    // fill (`steg_ui::atoms::fill`) waits for.
    drawing
        .cx
        .update_window(drawing.window, |_, window, cx| {
            window.simulate_next_frame(cx);
        })
        .expect("the headless window is still open");
    drawing.cx.run_until_parked();
    let frame = drawing
        .cx
        .capture_screenshot(drawing.window)
        .expect("the headless renderer returns a frame for an unshown window");
    frames.push(frame.clone());
    frame
}

/// Reads `AppWindow`'s own [`AppWindow::last_applied_seq`] directly - `0` before it has
/// attached to anything, matching `seq`'s own "`0` is never a real one" convention
/// (`crate::wait`'s own module doc), so this is always safe to compare against a real
/// `target_seq` with no `Option` handling at any call site.
fn model_seq(drawing: &mut Drawing<'_>) -> u64 {
    drawing
        .typed_window
        .update(drawing.cx, |view, _window, _cx| view.last_applied_seq())
        .expect("the headless window is still open")
        .unwrap_or(0)
}

/// How often [`wait_for_model_seq`] checks the model again between passes - real time,
/// since what it is actually waiting on is a separate OS thread
/// (`crates/app/src/client.rs::read_loop`) reading, decoding and handing a frame to gpui's
/// own executor; this harness cannot block on that directly (`HeadlessAppContext`'s own
/// executor is driven by this same, single calling thread, with no way to suspend it until
/// a cross-thread wake arrives and still make progress on anything, this included).
const MODEL_POLL_INTERVAL: Duration = Duration::from_millis(5);

/// How long [`wait_for_model_seq`] waits, in total, before failing the run loudly (R3, R6) -
/// the same generous order of magnitude `wait.rs`'s own `WAIT_BOUND` gives the harness's own
/// connection, for the same reason: a real reader thread on a real, possibly loaded machine,
/// never a person's own patience.
const MODEL_CONFIRM_BOUND: Duration = Duration::from_secs(20);

/// How long [`fail_fast_if_server_gone`] waits on one read before giving the model another
/// chance - short enough that it adds nothing noticeable to [`MODEL_POLL_INTERVAL`]'s own
/// cadence, long enough to be a real read, not a busy spin: `set_read_timeout` refuses a
/// zero duration outright (`UnixStream`'s own documented panic-free `Err`, not assumed).
const CONNECTION_POLL_TIMEOUT: Duration = Duration::from_millis(1);

/// Blocks (bounded, R6) until `drawing`'s own window reports, through [`AppWindow::
/// last_applied_seq`] (a disclosed, read-only departure from R11 - this task's own pull
/// request names the reason), that its model has applied an update at or past `target_seq` -
/// the pane-wide sequence number `wait::wait_for_pane_output` already confirmed the *server*
/// sent. That confirms only the server side; this is the other half, and the one this
/// task's own review found missing - without it, nothing stopped a still from being
/// captured before `AppWindow`'s own, separate connection (its own real OS thread, decoding
/// on its own schedule) had actually caught up, silently.
///
/// A bounded loop, not a blind sleep: each pass turns gpui's own executor
/// (`run_until_parked`, applying whatever that thread has *already* delivered by this
/// moment) and checks the real condition before ever letting the caller capture anything -
/// never because some fixed amount of time merely passed (`fd856b3b`'s own finding, which
/// this replaces). The real OS thread this waits on still needs genuine wall-clock time to
/// run, which is why this still sleeps a short, fixed real interval between checks
/// ([`MODEL_POLL_INTERVAL`]) - a disclosed reading of R6's "never... a loop that polls":
/// what makes this different from the sleep it replaces is that every pass checks an actual,
/// checkable fact and the loop can only ever end two ways, confirmed or loudly failed, never
/// by assuming.
///
/// Each pass also checks `wait_stream` for a clean EOF (`fail_fast_if_server_gone`) - a
/// re-review finding on this task's own pull request: this loop's own condition
/// (`AppWindow`'s model) never touches a socket at all, so losing the server mid-wait went
/// unnoticed here until the full `MODEL_CONFIRM_BOUND` ran out - up to twenty seconds of
/// this same loop spinning gpui's own executor for a server that was already gone, on every
/// recipe exit path that left the example process orphaned instead of killing it outright.
/// This reuses the harness's own existing second connection (`wait.rs`'s own module doc:
/// proving only that the *server* sent something, never reading or applying it) rather than
/// adding anything new to read `AppWindow` with.
///
/// Advances neither clock (R2): the scenario's own clock and gpui's own dispatcher clock
/// each advance exactly once, by the caller, strictly after this returns - advancing either
/// one inside this loop would make the cursor-fade dissolve's own phase depend on how many
/// passes a real, scheduling-dependent wait happened to take, exactly the nondeterminism R2
/// rules out.
///
/// # Panics
/// If the model does not report reaching `target_seq` within [`MODEL_CONFIRM_BOUND`], or the
/// harness's own connection closes first - names `step` in the message either way, so a stuck
/// or abandoned run says which step it was on, never merely that it stuck.
fn wait_for_model_seq(
    drawing: &mut Drawing<'_>,
    wait_stream: &mut UnixStream,
    wait_connection: &mut Connection,
    target_seq: u64,
    step: &str,
) {
    let deadline = Instant::now() + MODEL_CONFIRM_BOUND;
    loop {
        drawing.cx.run_until_parked();
        let current = model_seq(drawing);
        if current >= target_seq {
            return;
        }
        fail_fast_if_server_gone(wait_stream, wait_connection, step);
        assert!(
            Instant::now() < deadline,
            "{step}: the window's own model never reported applying seq {target_seq} (last \
             seen {current}) within {MODEL_CONFIRM_BOUND:?} - refusing to capture a still \
             that might not reflect this step's own effect (R6)"
        );
        std::thread::sleep(MODEL_POLL_INTERVAL);
    }
}

/// A short, non-blocking-in-practice read of `stream` (bounded by
/// [`CONNECTION_POLL_TIMEOUT`]) to notice this run's own server disappearing out from under
/// [`wait_for_model_seq`] promptly, instead of only once its full bound runs out (this
/// function's own caller, above, has the rest of the reasoning). Any bytes actually read are
/// handed to `connection`, exactly as every other read in this crate does, so nothing this
/// call happens to pick up is ever lost for a later, real poll of the same connection.
///
/// # Panics
/// If `stream` reports a clean EOF (the server closed it) or any other read error.
fn fail_fast_if_server_gone(stream: &mut UnixStream, connection: &mut Connection, step: &str) {
    stream
        .set_read_timeout(Some(CONNECTION_POLL_TIMEOUT))
        .expect("set a read timeout");
    let mut buf = [0_u8; 65536];
    match stream.read(&mut buf) {
        Ok(0) => panic!(
            "{step}: the server closed this run's own harness connection while waiting on \
             the window's own model - refusing to spin out the rest of \
             {MODEL_CONFIRM_BOUND:?} waiting on a server that is already gone (R3, R6)"
        ),
        Ok(n) => connection.receive(&buf[..n]),
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ) => {}
        Err(error) => panic!(
            "{step}: reading this run's own harness connection while waiting on the window's \
             own model: {error}"
        ),
    }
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

/// Dispatches a wheel/trackpad scroll of `lines` whole lines through gpui's own, always-
/// public `Window::dispatch_event(PlatformInput::Scroll(ScrollEvent { .. }), cx)` - the
/// same mechanism [`dispatch`] is for a keystroke, never OS-level input injection (R1).
/// `at` is a point of the window, so this reaches `AppWindow::on_scroll` exactly the way a
/// real gesture would, never a back door straight into `Scrollback`.
/// `ScrollDelta::Lines`, not `Pixels`: `on_scroll`'s own
/// `event.delta.pixel_delta(line_height)` multiplies a `Lines` delta by `line_height` and
/// divides straight back out again, so a whole-number `lines` here survives as exactly
/// that many whole rows with no fractional carry to account for (`accumulate_scroll_rows`'s
/// own doc). `TouchPhase::Started`: a single discrete event, not a drag's own multi-event
/// gesture, so the carry this phase resets is never an issue here either way - the same
/// sign `on_scroll`'s own doc already gives, confirmed against the pinned gpui commit
/// there: positive scrolls further back into history, negative toward the live screen.
/// `shift` is task 10's own addition: held, the same modifier `AppWindow::on_scroll`'s own
/// `mouse::decide` call reads to override an active mouse mode back to this same plain
/// scroll (`Step::Scroll`'s own doc).
fn dispatch_scroll(drawing: &mut Drawing<'_>, lines: i32, at: (f32, f32), shift: bool) {
    let event = ScrollEvent {
        position: point(px(at.0), px(at.1)),
        delta: ScrollDelta::Lines(point(0.0, lines as f32)),
        modifiers: Modifiers {
            shift,
            ..Modifiers::default()
        },
        touch_phase: TouchPhase::Started,
        source: ScrollSource::default(),
    };
    drawing
        .cx
        .update_window(drawing.window, |_, window, cx| {
            window.dispatch_event(PlatformInput::Scroll(event), cx);
        })
        .expect("dispatch the scripted scroll");
}

/// The scenario's own [`crate::scenario::MouseButton`] (that type's own doc on why this
/// example keeps a button of its own, never `gpui::MouseButton` directly in the TOML) to
/// the real `gpui::MouseButton` a dispatched event carries.
fn gpui_mouse_button(button: crate::scenario::MouseButton) -> gpui::MouseButton {
    match button {
        crate::scenario::MouseButton::Left => gpui::MouseButton::Left,
        crate::scenario::MouseButton::Right => gpui::MouseButton::Right,
        crate::scenario::MouseButton::Middle => gpui::MouseButton::Middle,
    }
}

/// The real pixel position of grid cell `(column, row)`, read through `AppWindow::
/// pixel_for_cell` (that method's own doc on why it exists at all). `a-window-to-work-in`
/// task 03's own addition: `pixel_for_cell` now needs telling which pane's grid the cell
/// is in - every scenario this harness runs today attaches exactly one pane, so `AppWindow
/// ::current_pane_id` (that method's own doc) is the only one any of them could mean.
///
/// # Panics
/// If no pane is attached yet, or if no frame has painted its grid yet - the same "fail
/// loudly with the real reason" choice `Scenario::load` itself makes (that type's own
/// doc).
fn cell_position(drawing: &mut Drawing<'_>, column: u16, row: u16) -> gpui::Point<gpui::Pixels> {
    drawing
        .typed_window
        .update(drawing.cx, |view, _window, _cx| {
            let pane_id = view.current_pane_id()?;
            view.pixel_for_cell(pane_id, column, row)
        })
        .expect("the headless window is still open")
        .unwrap_or_else(|| {
            panic!(
                "cell ({column}, {row}) has no pixel position yet - no pane is attached, \
                 or no frame has painted this attachment's grid"
            )
        })
}

/// Resolves a [`crate::scenario::MouseAt`] to a real pixel position - [`cell_position`] for
/// the grid-cell form, unchanged; a raw point (`a-window-to-work-in` task 15's own
/// addition, R15) dispatched exactly where named, with no pane, grid or window-metrics
/// lookup involved at all - never routed back through `pixel_for_cell`, which only ever
/// answers for a cell inside one named pane's own grid and could not address a point
/// outside every pane's grid in the first place (`MouseAt::Point`'s own doc on why this
/// form exists).
fn mouse_position(
    drawing: &mut Drawing<'_>,
    at: crate::scenario::MouseAt,
) -> gpui::Point<gpui::Pixels> {
    match at {
        crate::scenario::MouseAt::Cell { column, row } => cell_position(drawing, column, row),
        crate::scenario::MouseAt::Point { x, y } => gpui::point(gpui::px(x), gpui::px(y)),
    }
}

/// Dispatches a mouse button press at `position` through gpui's own, always-public
/// `Window::dispatch_event(PlatformInput::MouseDown(MouseDownEvent { .. }), cx)` - the same
/// mechanism [`dispatch`]/[`dispatch_scroll`] are, never OS-level input injection (R1), so
/// this reaches `AppWindow::on_mouse_down` exactly the way a real click would, never a back
/// door straight into `mouse::decide`. `position` is resolved by the caller
/// ([`mouse_position`]'s own doc) - either form of [`crate::scenario::MouseAt`] ends up
/// here as the identical, real `gpui::Point<Pixels>` a genuine pointer event would carry.
fn dispatch_mouse_down(
    drawing: &mut Drawing<'_>,
    position: gpui::Point<gpui::Pixels>,
    button: crate::scenario::MouseButton,
    shift: bool,
) {
    let event = MouseDownEvent {
        button: gpui_mouse_button(button),
        position,
        modifiers: Modifiers {
            shift,
            ..Modifiers::default()
        },
        click_count: 1,
        first_mouse: false,
    };
    drawing
        .cx
        .update_window(drawing.window, |_, window, cx| {
            window.dispatch_event(PlatformInput::MouseDown(event), cx);
        })
        .expect("dispatch the scripted mouse-down");
}

/// [`dispatch_mouse_down`]'s own sibling for a release.
fn dispatch_mouse_up(
    drawing: &mut Drawing<'_>,
    position: gpui::Point<gpui::Pixels>,
    button: crate::scenario::MouseButton,
    shift: bool,
) {
    let event = MouseUpEvent {
        button: gpui_mouse_button(button),
        position,
        modifiers: Modifiers {
            shift,
            ..Modifiers::default()
        },
        click_count: 1,
    };
    drawing
        .cx
        .update_window(drawing.window, |_, window, cx| {
            window.dispatch_event(PlatformInput::MouseUp(event), cx);
        })
        .expect("dispatch the scripted mouse-up");
}

/// [`dispatch_mouse_down`]'s own sibling for a drag: the pointer moving with `button` held
/// (`MouseMoveEvent::pressed_button`, `Some(button)` - `gpui::MouseMoveEvent::dragging`'s
/// own doc on what that means), never a plain hover move (`crate::scenario::MouseAction::
/// Move`'s own doc on why this is the only move this harness simulates).
fn dispatch_mouse_move(
    drawing: &mut Drawing<'_>,
    position: gpui::Point<gpui::Pixels>,
    button: crate::scenario::MouseButton,
    shift: bool,
) {
    let event = MouseMoveEvent {
        position,
        pressed_button: Some(gpui_mouse_button(button)),
        modifiers: Modifiers {
            shift,
            ..Modifiers::default()
        },
    };
    drawing
        .cx
        .update_window(drawing.window, |_, window, cx| {
            window.dispatch_event(PlatformInput::MouseMove(event), cx);
        })
        .expect("dispatch the scripted mouse-move");
}

/// Dispatches one [`crate::scenario::MouseAction`] through whichever of [`dispatch_mouse_
/// down`]/[`dispatch_mouse_up`]/[`dispatch_mouse_move`] it names - the one place `Step::
/// Mouse`'s own two confirm arms (`run`'s own match, below) share the dispatch itself.
/// `at` is resolved to a real pixel position once, here, through [`mouse_position`], before
/// either gesture is dispatched (`a-window-to-work-in` task 15's own addition, R15: the one
/// change this task makes to this function's own shape, keeping every grid-cell caller's
/// own behaviour unchanged).
fn dispatch_mouse(
    drawing: &mut Drawing<'_>,
    action: MouseAction,
    at: crate::scenario::MouseAt,
    button: crate::scenario::MouseButton,
    shift: bool,
) {
    let position = mouse_position(drawing, at);
    match action {
        MouseAction::Down => dispatch_mouse_down(drawing, position, button, shift),
        MouseAction::Up => dispatch_mouse_up(drawing, position, button, shift),
        MouseAction::Move => dispatch_mouse_move(drawing, position, button, shift),
    }
}

/// Blocks (bounded, R6) until `drawing`'s own window reports, through [`AppWindow::
/// scrollback_request_in_flight`], that no `pane.page` request is outstanding any more -
/// the [`Step::Scroll`] equivalent of [`wait_for_model_seq`]. A scroll's own effect never
/// reaches the harness's own wait connection at all (unlike ordinary pane output, and
/// unlike a focus change, which has nothing to wait for in the first place): a `pane.page`
/// reply travels only over the real window's own attachment stream, matched by request id,
/// never broadcast, so there is nothing on `wait_stream` for this to check against the way
/// [`wait_for_model_seq`] checks `target_seq` - only `AppWindow`'s own state. The same
/// bounded-loop shape as `wait_for_model_seq` otherwise, including its own server-gone
/// fail-fast and its own refusal to advance either clock (that function's own module doc's
/// reasoning applies here unchanged).
///
/// # Panics
/// If the request does not clear within [`MODEL_CONFIRM_BOUND`], or the harness's own
/// connection closes first - names `step` in the message either way.
fn wait_for_scrollback(
    drawing: &mut Drawing<'_>,
    wait_stream: &mut UnixStream,
    wait_connection: &mut Connection,
    step: &str,
) {
    let deadline = Instant::now() + MODEL_CONFIRM_BOUND;
    loop {
        drawing.cx.run_until_parked();
        let in_flight = drawing
            .typed_window
            .update(drawing.cx, |view, _window, _cx| {
                view.scrollback_request_in_flight()
            })
            .expect("the headless window is still open")
            .unwrap_or(false);
        if !in_flight {
            return;
        }
        fail_fast_if_server_gone(wait_stream, wait_connection, step);
        assert!(
            Instant::now() < deadline,
            "{step}: the window's own Scrollback still has a pane.page request outstanding \
             after {MODEL_CONFIRM_BOUND:?} - refusing to capture a still that might not \
             reflect this step's own effect (R6)"
        );
        std::thread::sleep(MODEL_POLL_INTERVAL);
    }
}

/// `Step::ExpectPaneCount`'s own proof (`a-window-to-work-in` task 09): queries `pane.list`
/// for `tab_target` fresh, over the harness's own second connection ([`calls::call`] via
/// [`wait::call`]'s own underlying mechanism - the same shared call-and-wait helper a mid-
/// scenario `Step::Call` uses), bounded ([`PANE_COUNT_CONFIRM_BOUND`]) rather than trusted on
/// its first answer - even though the kernel's own synchronous reply ordering means a
/// `Step::Call` immediately before this should already have applied its own mutation by the
/// time this queries, this is a genuinely checked condition, not an assumed one, the same
/// discipline every other wait in this module already holds to.
///
/// # Panics
/// If the server's own count for `tab_target` never matches `expected` within
/// [`PANE_COUNT_CONFIRM_BOUND`], or the connection closes first - names `step`, `expected` and
/// whatever the server last reported.
fn wait_for_pane_count(
    wait_stream: &mut UnixStream,
    wait_connection: &mut Connection,
    wait_attachment: u32,
    last_seq: &mut u64,
    tab_target: &str,
    expected: usize,
    step: &str,
) {
    let deadline = Instant::now() + PANE_COUNT_CONFIRM_BOUND;
    let mut params = serde_json::Map::new();
    params.insert("target".to_string(), serde_json::json!(tab_target));
    loop {
        let response = wait::call(
            wait_stream,
            wait_connection,
            wait_attachment,
            last_seq,
            "pane.list",
            params.clone(),
        );
        let panes = calls::ok_or_panic(response, step, "pane.list");
        let actual = panes.as_array().expect("pane.list returns an array").len();
        if actual == expected {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{step}: expected {expected} pane(s) on {tab_target} but the server still reports \
             {actual} after {PANE_COUNT_CONFIRM_BOUND:?} (R3, R6)"
        );
        std::thread::sleep(PANE_COUNT_POLL_INTERVAL);
    }
}

/// How long a [`Step::KeyForTab`] waits, for the window to be ready and again for the tab to
/// take its shape. As generous as [`MODEL_CONFIRM_BOUND`], since a split starts a real program.
const TAB_CONFIRM_BOUND: Duration = Duration::from_secs(20);

/// The pane the window itself holds as current, or `None` while it is still connecting or has no
/// session open.
fn window_current_pane(drawing: &mut Drawing<'_>) -> Option<PaneId> {
    drawing.cx.run_until_parked();
    drawing
        .typed_window
        .update(drawing.cx, |view, _window, _cx| view.current_pane_id())
        .expect("the headless window is still open")
}

/// Waits (bounded) for the window to have a current pane, or no session open, so that a scenario's
/// first key is not lost on one that is still connecting.
///
/// # Panics
/// If it has none within [`TAB_CONFIRM_BOUND`], or the server goes away first.
fn wait_for_window_ready(
    drawing: &mut Drawing<'_>,
    wait_stream: &mut UnixStream,
    wait_connection: &mut Connection,
    step: &str,
) {
    let deadline = Instant::now() + TAB_CONFIRM_BOUND;
    while window_current_pane(drawing).is_none() && !has_no_session_open(drawing) {
        fail_fast_if_server_gone(wait_stream, wait_connection, step);
        assert!(
            Instant::now() < deadline,
            "{step}: the window had no current pane within {TAB_CONFIRM_BOUND:?}"
        );
        std::thread::sleep(MODEL_POLL_INTERVAL);
    }
}

/// Whether the window says that the session it had open has ended.
fn has_no_session_open(drawing: &mut Drawing<'_>) -> bool {
    drawing
        .typed_window
        .update(drawing.cx, |view, _window, _cx| view.shown_sessions())
        .expect("the headless window is still open")
        .is_some_and(|(_, shown)| shown.is_none())
}

/// `tab` as a scenario describes one. A current pane that is not in the layout is position 0,
/// which no scenario can expect. The share is only told when the scenario asks for it.
fn shape_of(tab: &TabRecord, wants_share: bool) -> TabShape {
    let leaves = tab.layout.leaves();
    let current = leaves.iter().position(|id| *id == tab.current_pane);
    TabShape {
        panes: leaves.len(),
        current: current.map_or(0, |index| index + 1),
        share: match &tab.layout {
            Layout::Split { ratio, .. } if wants_share => Some(ratio.permille()),
            Layout::Split { .. } | Layout::Pane(_) => None,
        },
    }
}

/// Waits (bounded) for the server's own `tab.show` to have the shape `expected` and for the
/// window's current pane to agree with it, then prints the two numbers.
///
/// # Panics
/// If they do not within [`TAB_CONFIRM_BOUND`], or the server goes away first.
#[expect(
    clippy::too_many_arguments,
    reason = "each is a distinct piece of the harness's own state, as on `run`"
)]
fn wait_for_tab_shape(
    drawing: &mut Drawing<'_>,
    wait_stream: &mut UnixStream,
    wait_connection: &mut Connection,
    wait_attachment: u32,
    last_seq: &mut u64,
    tab_target: &str,
    expected: TabShape,
    step: &str,
) {
    let mut params = serde_json::Map::new();
    params.insert("target".to_string(), serde_json::json!(tab_target));
    let deadline = Instant::now() + TAB_CONFIRM_BOUND;
    loop {
        // Turns the window's executor before the server is asked, and again after, so a
        // request the key or the gesture made is never left waiting on this loop.
        drawing.cx.run_until_parked();
        let response = wait::call(
            wait_stream,
            wait_connection,
            wait_attachment,
            last_seq,
            "tab.show",
            params.clone(),
        );
        let tab: TabRecord = serde_json::from_value(calls::ok_or_panic(response, step, "tab.show"))
            .expect("tab.show's reply is a TabRecord");
        let server = shape_of(&tab, expected.share.is_some());
        let window_agrees = window_current_pane(drawing) == Some(tab.current_pane);
        let settled = expected.share.is_none()
            || drawing
                .typed_window
                .update(drawing.cx, |view, _window, _cx| view.panes_settled())
                .expect("the headless window is still open");
        if server == expected && window_agrees && settled {
            // Only the numbers: a pane may be running the real login shell.
            println!("{step}: {} panes, current {}", server.panes, server.current);
            if let Some(share) = server.share {
                println!("{step}: the first side has {share} thousandths");
            }
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{step}: expected {expected:?}, but after {TAB_CONFIRM_BOUND:?} the server has \
             {server:?} and the window's current pane {} the server's",
            if window_agrees { "is" } else { "is not" }
        );
        std::thread::sleep(MODEL_POLL_INTERVAL);
    }
}

/// One session's tabs as the server has them, and whether the window shows the same.
struct TabsCompared {
    server: Option<ShownTab>,
    window_agrees: bool,
    settled: bool,
}

/// Asks the server `method` about `session`, or about nothing in particular.
fn ask(
    wait_stream: &mut UnixStream,
    wait_connection: &mut Connection,
    wait_attachment: u32,
    last_seq: &mut u64,
    method: &str,
    session: Option<&str>,
    step: &str,
) -> serde_json::Value {
    let mut params = serde_json::Map::new();
    if let Some(session) = session {
        params.insert("target".to_string(), serde_json::json!(session));
    }
    let response = wait::call(
        wait_stream,
        wait_connection,
        wait_attachment,
        last_seq,
        method,
        params,
    );
    calls::ok_or_panic(response, step, method)
}

/// Compares the server's `session.show` and `tab.list` for `session` with the window's bar, shown
/// tab, current pane and pane sizes.
fn compare_tabs(
    drawing: &mut Drawing<'_>,
    wait_stream: &mut UnixStream,
    wait_connection: &mut Connection,
    wait_attachment: u32,
    last_seq: &mut u64,
    session: &str,
    step: &str,
) -> TabsCompared {
    drawing.cx.run_until_parked();
    let mut ask = |method: &str| {
        ask(
            wait_stream,
            wait_connection,
            wait_attachment,
            last_seq,
            method,
            Some(session),
            step,
        )
    };
    let record: SessionRecord = serde_json::from_value(ask("session.show"))
        .expect("session.show's reply is a SessionRecord");
    let tabs: Vec<TabRecord> =
        serde_json::from_value(ask("tab.list")).expect("tab.list's reply is a list of TabRecords");
    let ids: Vec<_> = tabs.iter().map(|tab| tab.id).collect();
    let current = tabs.iter().position(|tab| tab.id == record.current_tab);
    let pane = current.map(|index| tabs[index].current_pane);
    drawing.cx.run_until_parked();
    let (bar, window_pane, settled) = drawing
        .typed_window
        .update(drawing.cx, |view, _window, _cx| {
            (
                view.shown_tabs(),
                view.current_pane_id(),
                view.panes_settled(),
            )
        })
        .expect("the headless window is still open");
    TabsCompared {
        server: current.map(|index| ShownTab {
            tabs: tabs.len(),
            shown: index + 1,
        }),
        window_agrees: bar == Some((ids, record.current_tab)) && window_pane == pane,
        settled,
    }
}

/// Waits (bounded) until the server's `session.show` and `tab.list` give the tabs and the shown
/// one `expected` names, the window's bar, shown tab and current pane agree with them, and its
/// panes have the sizes asked for, then prints the two numbers.
///
/// # Panics
/// If that is not so within [`TAB_CONFIRM_BOUND`], or the server goes away first.
#[expect(
    clippy::too_many_arguments,
    reason = "each is a distinct piece of the harness's own state, as on `run`"
)]
fn wait_for_shown_tab(
    drawing: &mut Drawing<'_>,
    wait_stream: &mut UnixStream,
    wait_connection: &mut Connection,
    wait_attachment: u32,
    last_seq: &mut u64,
    session: &str,
    expected: ShownTab,
    step: &str,
) {
    let deadline = Instant::now() + TAB_CONFIRM_BOUND;
    loop {
        let TabsCompared {
            server,
            window_agrees,
            settled,
        } = compare_tabs(
            drawing,
            wait_stream,
            wait_connection,
            wait_attachment,
            last_seq,
            session,
            step,
        );
        if server == Some(expected) && window_agrees && settled {
            println!("{step}: {} tabs, shown {}", expected.tabs, expected.shown);
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{step}: expected {expected:?}, but after {TAB_CONFIRM_BOUND:?} the server has \
             {server:?}, the window {} with it and its panes {} at their sizes",
            if window_agrees { "agrees" } else { "disagrees" },
            if settled { "are" } else { "are not" }
        );
        fail_fast_if_server_gone(wait_stream, wait_connection, step);
        std::thread::sleep(MODEL_POLL_INTERVAL);
    }
}

/// Waits (bounded) until the server has as many sessions as `expected` names, the window's bar
/// has the same ones and shows the one named, and what it shows of that one agrees with the
/// server as for [`wait_for_shown_tab`], then prints the two numbers. When none is to be shown, that
/// the window has none open is all there is to agree on.
///
/// # Panics
/// If that is not so within [`TAB_CONFIRM_BOUND`], or the server goes away first.
fn wait_for_shown_session(
    drawing: &mut Drawing<'_>,
    wait_stream: &mut UnixStream,
    wait_connection: &mut Connection,
    wait_attachment: u32,
    last_seq: &mut u64,
    expected: ShownSession,
    step: &str,
) {
    let deadline = Instant::now() + TAB_CONFIRM_BOUND;
    loop {
        let list = ask(
            wait_stream,
            wait_connection,
            wait_attachment,
            last_seq,
            "session.list",
            None,
            step,
        );
        let sessions: Vec<SessionRecord> =
            serde_json::from_value(list).expect("session.list's reply is a list of SessionRecords");
        let ids: Vec<_> = sessions.iter().map(|session| session.id).collect();
        drawing.cx.run_until_parked();
        let window = drawing
            .typed_window
            .update(drawing.cx, |view, _window, _cx| view.shown_sessions())
            .expect("the headless window is still open");
        let wanted = expected.shown.checked_sub(1).and_then(|at| ids.get(at));
        let is_shown = ids.len() == expected.sessions
            && wanted.is_some() == (expected.shown > 0)
            && window == Some((ids.clone(), wanted.copied()));
        if is_shown {
            let ShownSession { sessions, shown } = expected;
            let Some(wanted) = wanted else {
                println!("{step}: {sessions} sessions, none shown");
                return;
            };
            let tabs = compare_tabs(
                drawing,
                wait_stream,
                wait_connection,
                wait_attachment,
                last_seq,
                &wanted.to_string(),
                step,
            );
            if tabs.server.is_some() && tabs.window_agrees && tabs.settled {
                println!("{step}: {sessions} sessions, shown {shown}");
                return;
            }
        }
        assert!(
            Instant::now() < deadline,
            "{step}: expected {expected:?}, but after {TAB_CONFIRM_BOUND:?} the server has \
             {ids:?} and the window {window:?}"
        );
        fail_fast_if_server_gone(wait_stream, wait_connection, step);
        std::thread::sleep(MODEL_POLL_INTERVAL);
    }
}

/// Waits (bounded) until the window's palette is as `expected` says, with the panes behind it at
/// their asked sizes, then prints what it says.
///
/// # Panics
/// If that is not so within [`TAB_CONFIRM_BOUND`], or the server goes away first.
fn wait_for_palette(
    drawing: &mut Drawing<'_>,
    wait_stream: &mut UnixStream,
    wait_connection: &mut Connection,
    expected: Option<&ShownPalette>,
    step: &str,
) {
    let deadline = Instant::now() + TAB_CONFIRM_BOUND;
    let wanted = Some(expected.map(|shown| (shown.typed.clone(), shown.rows)));
    loop {
        drawing.cx.run_until_parked();
        let (palette, settled) = drawing
            .typed_window
            .update(drawing.cx, |view, _window, _cx| {
                (view.shown_palette(), view.panes_settled())
            })
            .expect("the headless window is still open");
        if palette == wanted && settled {
            println!("{step}: {expected:?}");
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{step}: expected {wanted:?}, but after {TAB_CONFIRM_BOUND:?} it is {palette:?}"
        );
        fail_fast_if_server_gone(wait_stream, wait_connection, step);
        std::thread::sleep(MODEL_POLL_INTERVAL);
    }
}

/// Waits (bounded) until the window's find field is as `expected` says, then prints that.
///
/// # Panics
/// If that is not so within [`TAB_CONFIRM_BOUND`], or the server goes away first.
fn wait_for_find(
    drawing: &mut Drawing<'_>,
    wait_stream: &mut UnixStream,
    wait_connection: &mut Connection,
    expected: Option<&ShownFind>,
    step: &str,
) {
    let deadline = Instant::now() + TAB_CONFIRM_BOUND;
    let wanted = Some(expected.map(|shown| (shown.typed.clone(), shown.count.clone())));
    loop {
        // Find rests between two passes over new output, on the window's own timer.
        drawing.clock.advance(MODEL_POLL_INTERVAL);
        drawing.cx.advance_clock(MODEL_POLL_INTERVAL);
        drawing.cx.run_until_parked();
        let find = drawing
            .typed_window
            .update(drawing.cx, |view, _window, _cx| view.shown_find())
            .expect("the headless window is still open");
        if find == wanted {
            println!("{step}: {expected:?}");
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{step}: expected {wanted:?}, but after {TAB_CONFIRM_BOUND:?} it is {find:?}"
        );
        fail_fast_if_server_gone(wait_stream, wait_connection, step);
        std::thread::sleep(MODEL_POLL_INTERVAL);
    }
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
/// `out_dir/recording.gif` (R5) - or writing nothing at all when the scenario says
/// `stills = false`. `wait_stream`/`wait_connection`/`wait_attachment` are the
/// harness's own second connection, attached to the same pane `drawing.window` is
/// (`wait.rs`'s own doc) - used only to know when the server sent the pane's real output,
/// never to read or apply its content; confirming that `drawing`'s own window has *applied*
/// it is [`wait_for_model_seq`]'s own job, not this connection's. `last_seq` is the same
/// cell [`wait_for_attach`] already seeded - carried in across the call so this run's own
/// first key compares against the `seq` the attach wait last saw, never `0` again as if
/// nothing had happened yet (`wait.rs`'s own doc). `targets`
/// (`a-window-to-work-in` task 09's own addition) is `main.rs`'s own, carried into the
/// scripted timeline exactly as they stood at the end of `[[setup]]` - a mid-scenario
/// `Step::Call`'s own `"$tab"`/`"$last_pane"` substitution is the identical mechanism a
/// `[[setup]]` call already uses ([`calls::substitute_target`]'s own doc), continuing from
/// wherever setup left off rather than starting over. Returns the number of frames in the
/// recording, for the caller's own report.
#[expect(
    clippy::too_many_arguments,
    reason = "every parameter is a distinct piece of harness state main.rs already threads \
              through this one call site; grouping them into a struct would only move the \
              same count onto that struct's own fields, per this crate's own existing \
              precedent on terminal_element::terminal"
)]
pub fn run(
    drawing: &mut Drawing<'_>,
    wait_stream: &mut UnixStream,
    wait_connection: &mut Connection,
    wait_attachment: u32,
    last_seq: &mut u64,
    scenario: &Scenario,
    out_dir: &Path,
    targets: &mut calls::Targets,
) -> usize {
    if scenario.stills {
        std::fs::create_dir_all(out_dir).expect("create the scenario's own output directory");
    }
    let mut frames: Vec<RgbaImage> = Vec::new();
    // A `Confirm::NoOutput` step's own claim - checked, not assumed, over the `Step::Wait`
    // `scenario.rs` requires to follow it (`Confirm`'s own doc): `Some((index, baseline))`
    // from the moment such a step runs until the following `Step::Wait` has checked it.
    let mut pending_no_output_check: Option<(usize, u64)> = None;

    for (index, step) in scenario.steps.iter().enumerate() {
        let boundary = match step {
            Step::Key {
                key,
                confirm: Confirm::SeqAdvances,
            } => {
                // Discards anything already queued on the wait connection before this key
                // is even sent, and updates `last_seq` from whichever of it carries one -
                // otherwise the wait just below could resolve on a frame the pane's own
                // worker tick produced earlier, for an unrelated reason, before this key's
                // real effect ever arrives (`wait::drain_pending`'s own doc: found exactly
                // this way, as a non-reproducible frame across two runs, R2).
                wait::drain_pending(wait_stream, wait_connection, wait_attachment, last_seq);
                dispatch(drawing, key);
                // R6: bounded wait on a *new* real event (its own `seq` past `last_seq` -
                // `wait.rs`'s own doc explains why "any next frame" was not enough) - never
                // a fixed sleep, never a poll-and-check loop. `on_tick` is a no-op here,
                // deliberately (R2): how many times this read-with-timeout loop retries
                // before the real event lands depends on real wall-clock scheduling, which
                // varies run to run even on the same machine - sampling on every retry would
                // make the recording's own frame count, and therefore this step's own
                // boundary still, byte-identical only by chance. Only the *quiet* wait
                // (`Step::Wait`, below) ticks a fixed, author-chosen number of times, which
                // is deterministic by construction.
                let target_seq = wait::wait_for_pane_output(
                    wait_stream,
                    wait_connection,
                    wait_attachment,
                    scenario.interval,
                    last_seq,
                    || {},
                );
                // The other half of R6 (this task's own review finding): the server having
                // sent it is not this *window's* own model having applied it.
                wait_for_model_seq(
                    drawing,
                    wait_stream,
                    wait_connection,
                    target_seq,
                    &format!("step {index} ({key:?})"),
                );
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::Key {
                key,
                confirm: Confirm::NoOutput,
            } => {
                // This key's own point is that it produces no pane output at all
                // (`scenario.rs`'s own doc on `Confirm::NoOutput`) - nothing to wait for on
                // the harness's own connection, and nothing to confirm on `drawing`'s own
                // model either: this key's whole effect, if any, is `AppWindow::
                // on_key_down`'s own synchronous, in-process handling
                // (`show_whole`/`cx.notify()`), never a round trip through the pane - there
                // is no socket, no reader thread, nothing that could still be "in flight" by
                // the time `dispatch` returns, so `tick`'s own single `run_until_parked` is
                // already a positive confirmation, not a guess. Before taking the baseline
                // that claim is checked against, though, `drawing`'s own model is first
                // confirmed caught up to `last_seq` - everything the harness's own
                // connection has already seen the server send as of this point - so that
                // ordinary catch-up lag (the pane's own worker tick producing real traffic
                // before any key is ever sent, `wait.rs`'s own module doc) is never mistaken
                // for this key's own effect (found exactly this way, against the real
                // server, before this comment was written). The claim this step actually
                // makes - that nothing arrives - is checked below, against the model's own
                // `seq` at the end of the `Step::Wait` `scenario.rs` requires to follow it.
                wait_for_model_seq(
                    drawing,
                    wait_stream,
                    wait_connection,
                    *last_seq,
                    &format!("step {index} (catching up before a no-output key)"),
                );
                let baseline = model_seq(drawing);
                dispatch(drawing, key);
                let frame = tick(drawing, scenario.interval, &mut frames);
                pending_no_output_check = Some((index, baseline));
                frame
            }
            Step::KeyForTab { key, expected } => {
                let step = format!("step {index} ({key:?})");
                wait_for_window_ready(drawing, wait_stream, wait_connection, &step);
                dispatch(drawing, key);
                wait_for_tab_shape(
                    drawing,
                    wait_stream,
                    wait_connection,
                    wait_attachment,
                    last_seq,
                    &targets.tab,
                    *expected,
                    &step,
                );
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::MouseForTab {
                action,
                x,
                y,
                button,
                shift,
                expected,
            } => {
                let step = format!("step {index} (mouse {action:?} at ({x}, {y}))");
                wait_for_window_ready(drawing, wait_stream, wait_connection, &step);
                let at = crate::scenario::MouseAt::Point { x: *x, y: *y };
                dispatch_mouse(drawing, *action, at, *button, *shift);
                wait_for_tab_shape(
                    drawing,
                    wait_stream,
                    wait_connection,
                    wait_attachment,
                    last_seq,
                    &targets.tab,
                    *expected,
                    &step,
                );
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::KeyForShownTab { key, expected } => {
                let step = format!("step {index} ({key:?})");
                wait_for_window_ready(drawing, wait_stream, wait_connection, &step);
                dispatch(drawing, key);
                wait_for_shown_tab(
                    drawing,
                    wait_stream,
                    wait_connection,
                    wait_attachment,
                    last_seq,
                    &targets.session,
                    *expected,
                    &step,
                );
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::MouseForShownTab {
                action,
                x,
                y,
                button,
                shift,
                expected,
            } => {
                let step = format!("step {index} (mouse {action:?} at ({x}, {y}))");
                wait_for_window_ready(drawing, wait_stream, wait_connection, &step);
                let at = crate::scenario::MouseAt::Point { x: *x, y: *y };
                dispatch_mouse(drawing, *action, at, *button, *shift);
                wait_for_shown_tab(
                    drawing,
                    wait_stream,
                    wait_connection,
                    wait_attachment,
                    last_seq,
                    &targets.session,
                    *expected,
                    &step,
                );
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::ExpectShownTab(expected) => {
                wait_for_shown_tab(
                    drawing,
                    wait_stream,
                    wait_connection,
                    wait_attachment,
                    last_seq,
                    &targets.session,
                    *expected,
                    &format!("step {index} (expect_shown_tab)"),
                );
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::KeyForShownSession { key, expected } => {
                let step = format!("step {index} ({key:?})");
                wait_for_window_ready(drawing, wait_stream, wait_connection, &step);
                dispatch(drawing, key);
                wait_for_shown_session(
                    drawing,
                    wait_stream,
                    wait_connection,
                    wait_attachment,
                    last_seq,
                    *expected,
                    &step,
                );
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::MouseForShownSession {
                action,
                x,
                y,
                then_key,
                expected,
            } => {
                let step = format!("step {index} (mouse {action:?} at ({x}, {y}))");
                wait_for_window_ready(drawing, wait_stream, wait_connection, &step);
                let at = crate::scenario::MouseAt::Point { x: *x, y: *y };
                let button = crate::scenario::MouseButton::Left;
                dispatch_mouse(drawing, *action, at, button, false);
                if let Some(key) = then_key {
                    dispatch(drawing, key);
                }
                wait_for_shown_session(
                    drawing,
                    wait_stream,
                    wait_connection,
                    wait_attachment,
                    last_seq,
                    *expected,
                    &step,
                );
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::ExpectShownSession(expected) => {
                wait_for_shown_session(
                    drawing,
                    wait_stream,
                    wait_connection,
                    wait_attachment,
                    last_seq,
                    *expected,
                    &format!("step {index} (expect_shown_session)"),
                );
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::KeyForPalette { key, expected } => {
                let step = format!("step {index} ({key:?})");
                wait_for_window_ready(drawing, wait_stream, wait_connection, &step);
                dispatch(drawing, key);
                let expected = expected.as_ref();
                wait_for_palette(drawing, wait_stream, wait_connection, expected, &step);
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::MouseForPalette {
                action,
                x,
                y,
                expected,
            } => {
                let step = format!("step {index} (mouse {action:?} at ({x}, {y}))");
                wait_for_window_ready(drawing, wait_stream, wait_connection, &step);
                let at = crate::scenario::MouseAt::Point { x: *x, y: *y };
                let button = crate::scenario::MouseButton::Left;
                dispatch_mouse(drawing, *action, at, button, false);
                let expected = expected.as_ref();
                wait_for_palette(drawing, wait_stream, wait_connection, expected, &step);
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::ExpectPalette(expected) => {
                let step = format!("step {index} (expect_palette)");
                let expected = expected.as_ref();
                wait_for_palette(drawing, wait_stream, wait_connection, expected, &step);
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::KeyForFind { key, expected } => {
                let step = format!("step {index} ({key:?})");
                wait_for_window_ready(drawing, wait_stream, wait_connection, &step);
                dispatch(drawing, key);
                let expected = expected.as_ref();
                wait_for_find(drawing, wait_stream, wait_connection, expected, &step);
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::ExpectFind(expected) => {
                let step = format!("step {index} (expect_find)");
                let expected = expected.as_ref();
                wait_for_find(drawing, wait_stream, wait_connection, expected, &step);
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::Wait(duration) => {
                let ticks = ticks_for(*duration, scenario.interval);
                let mut last = None;
                for _ in 0..ticks {
                    last = Some(tick(drawing, scenario.interval, &mut frames));
                }
                if let Some((no_output_index, baseline)) = pending_no_output_check.take() {
                    let after = model_seq(drawing);
                    assert_eq!(
                        after, baseline,
                        "step {no_output_index} is confirmed `no-output`, but the window's \
                         own model moved from seq {baseline} to {after} during the quiet wait \
                         that follows it - this scenario's own claim that this key produces \
                         no pane output no longer holds"
                    );
                }
                last.expect("a wait step samples at least one tick")
            }
            Step::Type(text) => {
                // Same per-character mechanism as a `Step::Key` confirmed `seq-advances`
                // (drain anything stale, dispatch, wait for the tty's own echo to actually
                // reach the server, then confirm this window's own model caught up, then
                // exactly one tick) - run once per character so the recording shows the line
                // appear, but only the *last* character's tick is this step's own boundary
                // still (`scenario.rs`'s own doc on `Step::Type`).
                let mut boundary = None;
                for ch in text.chars() {
                    let key = keystroke_for_char(ch);
                    wait::drain_pending(wait_stream, wait_connection, wait_attachment, last_seq);
                    dispatch(drawing, &key);
                    let target_seq = wait::wait_for_pane_output(
                        wait_stream,
                        wait_connection,
                        wait_attachment,
                        scenario.interval,
                        last_seq,
                        || {},
                    );
                    wait_for_model_seq(
                        drawing,
                        wait_stream,
                        wait_connection,
                        target_seq,
                        &format!("step {index} (typing {ch:?})"),
                    );
                    boundary = Some(tick(drawing, scenario.interval, &mut frames));
                }
                boundary.expect("scenario.rs refuses an empty `text` step")
            }
            Step::Focus(active) => {
                // Task 09's own addition: a focus change carries no pane output at all, so
                // unlike every other step above, this never touches the wait connection and
                // never calls `wait::wait_for_pane_output`/`wait_for_model_seq` - there is
                // nothing in flight on the pane to confirm, only the window's own active
                // status, confirmed directly below instead (the same "confirm the real
                // effect landed, never assume" discipline, carried to a window-level event
                // that has no pane output to wait for).
                let active = *active;
                let target = if active {
                    drawing.window
                } else {
                    drawing.decoy
                };
                drawing
                    .cx
                    .update_window(target, |_, window, _cx| window.activate_window())
                    .expect("activate the real window or the decoy for this focus step");
                drawing.cx.run_until_parked();
                let now_active = drawing
                    .cx
                    .update_window(drawing.window, |_, window, _cx| window.is_window_active())
                    .expect("the headless window is still open");
                assert_eq!(
                    now_active,
                    active,
                    "step {index}: activating {} never flipped the real window's own \
                     is_window_active() to {active} - refusing to capture a still that might \
                     not reflect this step's own effect",
                    if active {
                        "the real window"
                    } else {
                        "the decoy"
                    }
                );
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::Scroll {
                lines,
                at,
                report: false,
                shift,
            } => {
                // Task 08's own case (R3's own guarantee: this never sends anything to the
                // pane program on this path), so unlike a `Step::Key` this never touches
                // `wait::wait_for_pane_output` - there is no pane output of this step's own
                // to wait for. What it *can* trigger is a `pane.page` request, confirmed
                // answered and applied by `wait_for_scrollback` instead (that function's own
                // doc on why the wait connection cannot be used for this). `shift` can still
                // be `true` here - task 10's own "Shift overrides an active mode back to a
                // plain scroll" case lands on this exact same arm, since it ends in the same
                // `Decision::Scroll` task 08's own plain case does (`mouse::decide`'s own doc).
                dispatch_scroll(drawing, *lines, *at, *shift);
                wait_for_scrollback(
                    drawing,
                    wait_stream,
                    wait_connection,
                    &format!("step {index} (scroll {lines}, shift={shift})"),
                );
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::Scroll {
                lines,
                at,
                report: true,
                shift,
            } => {
                // Task 10's own new case: a wheel tick that reports to the program, or
                // sends it the alternate screen's own plain arrow keys - both *do* send
                // pane output, so this is confirmed the same way a `Step::Key` already is,
                // never `wait_for_scrollback` (nothing is scrolled on this path at all).
                wait::drain_pending(wait_stream, wait_connection, wait_attachment, last_seq);
                dispatch_scroll(drawing, *lines, *at, *shift);
                let target_seq = wait::wait_for_pane_output(
                    wait_stream,
                    wait_connection,
                    wait_attachment,
                    scenario.interval,
                    last_seq,
                    || {},
                );
                wait_for_model_seq(
                    drawing,
                    wait_stream,
                    wait_connection,
                    target_seq,
                    &format!("step {index} (scroll {lines}, report, shift={shift})"),
                );
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::PaneInput(text) => {
                // This task's own second addition: sends `text` through the harness's own
                // second connection (`wait::send_pane_input`), never through the real
                // window's own input path, so `Scrollback`'s own anchor is never reset by
                // this - the one way to confirm "new output arrives while scrolled back,
                // and the view does not move" deterministically (that function's own doc).
                // Otherwise the same confirmed-wait shape a `Step::Key` already is: drain
                // anything stale first, send, wait for the server to have sent it, then
                // for this window's own model to have applied it, then exactly one tick.
                wait::drain_pending(wait_stream, wait_connection, wait_attachment, last_seq);
                wait::send_pane_input(
                    wait_stream,
                    wait_connection,
                    wait_attachment,
                    text.as_bytes(),
                );
                let target_seq = wait::wait_for_pane_output(
                    wait_stream,
                    wait_connection,
                    wait_attachment,
                    scenario.interval,
                    last_seq,
                    || {},
                );
                wait_for_model_seq(
                    drawing,
                    wait_stream,
                    wait_connection,
                    target_seq,
                    &format!("step {index} (pane_input {text:?})"),
                );
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::Mouse {
                action,
                at,
                button,
                shift,
                confirm: Confirm::SeqAdvances,
            } => {
                // The same confirmed-wait shape a `Step::Key` confirmed `seq-advances`
                // already is (R5's own event half: a report, or the alternate screen's
                // own arrow keys through `on_scroll`'s own gesture fields - `AppWindow::
                // on_mouse_down`/`on_mouse_up`/`on_mouse_move`'s own doc): drain anything
                // stale, dispatch, wait for the server to have sent it, then for this
                // window's own model to have applied it, then exactly one tick.
                wait::drain_pending(wait_stream, wait_connection, wait_attachment, last_seq);
                dispatch_mouse(drawing, *action, *at, *button, *shift);
                let target_seq = wait::wait_for_pane_output(
                    wait_stream,
                    wait_connection,
                    wait_attachment,
                    scenario.interval,
                    last_seq,
                    || {},
                );
                wait_for_model_seq(
                    drawing,
                    wait_stream,
                    wait_connection,
                    target_seq,
                    &format!("step {index} (mouse {action:?} at {at:?})"),
                );
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::Mouse {
                action,
                at,
                button,
                shift,
                confirm: Confirm::NoOutput,
            } => {
                // `Step::Key`'s own `Confirm::NoOutput` arm's doc explains the shape this
                // mirrors: task 11 is not built, so `mouse::decide`'s own "select" answer
                // sends nothing at all yet - confirmed caught up first, then a baseline,
                // then the dispatch, then the quiet wait this scenario's own `Step::Wait`
                // checks the claim against. A raw point that reaches no program
                // (`a-window-to-work-in` task 15, R15), in the gap or the window's margin,
                // lands on this same arm: nothing is in flight to confirm there either.
                wait_for_model_seq(
                    drawing,
                    wait_stream,
                    wait_connection,
                    *last_seq,
                    &format!("step {index} (catching up before a no-output mouse gesture)"),
                );
                let baseline = model_seq(drawing);
                dispatch_mouse(drawing, *action, *at, *button, *shift);
                let frame = tick(drawing, scenario.interval, &mut frames);
                pending_no_output_check = Some((index, baseline));
                frame
            }
            Step::Call(api_call) => {
                // `a-window-to-work-in` task 09's own addition ([`Step::Call`]'s own doc): a
                // server-side mutation that writes nothing to the attached pane's own output
                // stream, so there is no `seq` to wait for here, unlike every arm above -
                // `wait::call` still folds any `StreamControl` frame it happens to see while
                // blocking for this call's own reply into `last_seq`, so a later, seq-
                // dependent step (a key, `pane_input`, ...) never waits on a `seq` this call
                // already consumed. `target` is substituted exactly as a `[[setup]]` call's
                // own already is (`calls::substitute_target`'s own doc), and `last_pane_id` is
                // updated from this call's own reply the same way too, so a later step's own
                // `"$last_pane"` keeps meaning the most recent pane any call resolved or
                // created, setup or mid-scenario alike.
                let mut params = api_call.params.clone();
                if let Some(serde_json::Value::String(target)) = params.get_mut("target") {
                    *target = calls::substitute_target(target, targets);
                }
                let response = wait::call(
                    wait_stream,
                    wait_connection,
                    wait_attachment,
                    last_seq,
                    &api_call.method,
                    params,
                );
                let result =
                    calls::ok_or_panic(response, &format!("step {index}"), &api_call.method);
                // What the server holds after the steps so far, for the run's own log.
                if ["session.show", "setting.show"].contains(&api_call.method.as_str()) {
                    println!("step {index}: {result}");
                }
                calls::update_targets_from_reply(&api_call.method, &result, targets);
                tick(drawing, scenario.interval, &mut frames)
            }
            Step::ExpectPaneCount(expected) => {
                // `a-window-to-work-in` task 09's own addition ([`Step::ExpectPaneCount`]'s
                // own doc): the scenario author's own literal, checked fresh against the
                // server - never inferred from how many calls ran before this step.
                wait_for_pane_count(
                    wait_stream,
                    wait_connection,
                    wait_attachment,
                    last_seq,
                    &targets.tab,
                    *expected,
                    &format!("step {index} (expect_pane_count {expected})"),
                );
                tick(drawing, scenario.interval, &mut frames)
            }
        };
        if scenario.stills {
            write_png(out_dir, index, &boundary);
        }
    }

    if scenario.recording {
        write_gif(out_dir, &frames, scenario.interval);
    }
    frames.len()
}

/// Waits (bounded, R6) for `drawing`'s own window to finish attaching - the one event this
/// module waits for that isn't part of the scripted timeline. `AppWindow`'s own startup
/// (`crates/app/src/startup.rs::attach_over`) always declares a size immediately on a
/// successful attach, which the kernel always broadcasts to every attachment, including
/// this harness's own second one, as that pane's first-ever declared size - the real event
/// this call waits for. `last_seq` starts `0` (nothing seen yet), so the first frame
/// carrying any `seq` at all satisfies this wait (`wait.rs`'s own doc) - the caller keeps
/// this same cell and passes it on to [`run`], so the scripted timeline's own first key
/// compares against the `seq` this call last saw, never against `0` again as if nothing had
/// happened yet. `on_tick` is a no-op (R2's own reasoning on the `Step::Key` branch above
/// applies here too: how long this takes is real wall-clock-dependent, so sampling on every
/// retry would make this run's own first frames non-reproducible) - one deterministic clock
/// advance, once the real event has landed, lets gpui's own executor apply it before the
/// scripted timeline ever reads the window. This step is harness setup, not a scripted
/// step, so - unlike [`tick`] - it captures no frame of its own: there is nothing to put it
/// in (no still, no recording slot) and nothing here ever reads one back. Nor does it wait
/// on `drawing`'s own model the way [`wait_for_model_seq`] does: the scripted timeline's own
/// first real step does that regardless (`model_seq` reads `0` from a window still
/// `Connecting`, so that step's own wait simply keeps polling, bounded, until attach and its
/// own target `seq` are both reached) - adding a second such wait here would only repeat it.
pub fn wait_for_attach(
    drawing: &mut Drawing<'_>,
    wait_stream: &mut UnixStream,
    wait_connection: &mut Connection,
    wait_attachment: u32,
    last_seq: &mut u64,
    interval: Duration,
) {
    wait::wait_for_pane_output(
        wait_stream,
        wait_connection,
        wait_attachment,
        interval,
        last_seq,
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
    // Speed 10 of 30: the default, 1, is many times slower on a frame of over 256 colours and
    // no better to look at here.
    let mut encoder = GifEncoder::new_with_speed(writer, 10);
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
