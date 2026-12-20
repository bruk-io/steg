//! `AppWindow` and [`run`] - the window itself (TASK-1.117's bare, read-only window; typing,
//! resizing and the IME, TASK-1.121; the latency budget, TASK-1.122), moved out of
//! `main.rs` unchanged in logic (this intent's own task: `lib.rs` re-exports exactly these
//! two names, plus `clock`, for `main.rs` and an example target to reach - not a wider
//! surface opened for the tool's own sake, R11). One exception, disclosed where it lives:
//! [`AppWindow::last_applied_seq`], a later task's own narrow, read-only departure - its own
//! doc says why.

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::thread::JoinHandle;

use futures::StreamExt as _;
use gpui::{
    App, AsyncWindowContext, Bounds, Context, EntityInputHandler, FocusHandle, Focusable,
    IntoElement, KeyDownEvent, Modifiers, ParentElement as _, Pixels, Render, Styled as _,
    Subscription, Task, TitlebarOptions, UTF16Selection, Window, WindowAppearance, WindowBounds,
    WindowOptions, div, prelude::*, px, size,
};
use steg_ui::foundations::{self, Appearance, Theme};

use crate::client::{self, Client, ClientEvent, Writer};
use crate::clock::{Clock, SystemClock};
use crate::ime::{self, ImeState};
use crate::keys;
use crate::metrics::CellMetrics;
use crate::model::{Model, describe_end};
use crate::size::{self, GridSize};
use crate::startup::{self, Attached, ShutdownSlot, StartupError};
use crate::terminal_element::{self, CursorFadeState, RowCache};

/// Everything this window holds once attached: the model a background thread feeds, the
/// metrics and row cache painting needs, the client whose own `stop` ends the reader
/// thread, and TASK-1.121's own addition - the writer, the tab this attachment's size is
/// declared for, the size last actually declared (the coalescer's own state, `size.rs`),
/// and the terminal element's own last-painted bounds (read back by `bounds_for_range`).
struct AttachedState {
    model: Rc<RefCell<Model>>,
    metrics: CellMetrics,
    row_cache: Rc<RefCell<RowCache>>,
    /// TASK-1.127's own addition: when the cursor's fade cycle started and whatever wake
    /// is currently scheduled for it (`terminal_element::CursorFadeState`'s own doc).
    cursor_fade: Rc<RefCell<CursorFadeState>>,
    client: Client,
    _receive_task: Task<()>,
    writer: Writer,
    declared_size: Cell<GridSize>,
    last_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    _resize_subscription: Subscription,
    /// `Some` once the pane has ended (TASK-1.129) - `None` for the whole
    /// of this attachment's ordinary life. Keeps the last screen and the
    /// reason, never cleared: a pane does not spontaneously un-end, and
    /// nothing in this app's own design ever re-attaches this state to a
    /// different pane.
    ended: Option<steg_sdk::EndReason>,
}

/// What the window shows right now (TASK-1.117's plan §3/§6).
enum Phase {
    Connecting,
    Attached(Box<AttachedState>),
    Disconnected(String),
}

pub struct AppWindow {
    phase: Phase,
    focus_handle: FocusHandle,
    appearance: Appearance,
    /// Joined as soon as [`startup::spawn`]'s own oneshot resolves, or by
    /// `on_window_should_close` if the window closes first - either way, before the
    /// window's own lifetime ends (TASK-1.117's plan: every thread started is joined on
    /// every path). `stop_startup` is the one place that takes it.
    startup_thread: Option<JoinHandle<()>>,
    /// What `stop_startup` passes to [`startup::interrupt`] to interrupt a still-running
    /// startup thread before joining it (`startup`'s own module doc explains the
    /// mechanism, the two races its sticky state resolves, and its one unavoidable gap -
    /// the bounded wait inside `connect()`'s own retry loop).
    startup_shutdown: ShutdownSlot,
    _startup_task: Task<()>,
    _appearance_subscription: Subscription,
    /// The IME's own composition state (TASK-1.121 plan §2) - meaningless before
    /// `Phase::Attached`, harmless either way (nothing reads it until then).
    ime: ImeState,
    /// The clock [`CursorFadeState`]'s phase is read from (R8, this intent's own spec):
    /// the shipped app's own default, [`clock::SystemClock`], or - once a scenario
    /// supplies one of its own (task 06) - a scenario-held clock, set once here at
    /// construction and handed to `cursor_fade_state` unchanged on every attach.
    clock: Rc<dyn Clock>,
}

impl AppWindow {
    /// Builds the window: `program` is the pane program a scenario chooses (R4) - empty
    /// keeps today's behaviour, the login shell, unchanged (`startup::spawn`'s own doc);
    /// `clock` is what `CursorFadeState`'s phase is read from once attached (R8). Both are
    /// widened parameters on a function `main.rs` already called before this task, not a
    /// new one opened for an example's own sake (R11).
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        program: Vec<String>,
        clock: Rc<dyn Clock>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);

        let weak = cx.weak_entity();
        let appearance_subscription = window.observe_window_appearance({
            let weak = weak.clone();
            move |window, cx| {
                let _ = weak.update(cx, |this: &mut Self, cx| {
                    this.appearance = appearance_from(window.appearance());
                    cx.notify();
                });
            }
        });

        let (startup_thread, startup_receiver, startup_shutdown) = startup::spawn(program);
        let startup_task = window.spawn(cx, async move |cx: &mut AsyncWindowContext| {
            let result = startup_receiver.await;
            let _ = weak.update_in(cx, move |this, window, cx| {
                this.apply_startup_result(result, window, cx);
            });
        });

        Self {
            phase: Phase::Connecting,
            focus_handle,
            appearance: appearance_from(window.appearance()),
            startup_thread: Some(startup_thread),
            startup_shutdown,
            _startup_task: startup_task,
            _appearance_subscription: appearance_subscription,
            ime: ImeState::default(),
            clock,
        }
    }

    /// Joins the startup thread (it has already sent its one result, or the channel was
    /// dropped - either way it is finishing or finished) and moves the window into
    /// [`Phase::Attached`] or [`Phase::Disconnected`]. Joining here is safe and bounded
    /// (startup.rs's module doc): the oneshot has already resolved, so the thread's own
    /// closure, `sender.send(result)` then return, has nothing left to do - unlike
    /// `teardown`, which must never join a thread that might still be running.
    fn apply_startup_result(
        &mut self,
        result: Result<Result<Attached, StartupError>, futures::channel::oneshot::Canceled>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(thread) = self.startup_thread.take() {
            let _ = thread.join();
        }
        let attached = match result {
            Ok(Ok(attached)) => attached,
            Ok(Err(error)) => {
                self.phase = Phase::Disconnected(error.to_string());
                cx.notify();
                return;
            }
            Err(_) => {
                self.phase = Phase::Disconnected("startup ended with no result".into());
                cx.notify();
                return;
            }
        };

        let metrics = CellMetrics::measure(window);
        let model = Rc::new(RefCell::new(Model::from_snapshot(attached.snapshot)));
        let row_cache = terminal_element::row_cache();
        // This window's own clock (R8): the shipped app's default, `SystemClock`, or
        // whatever a scenario supplied at construction instead - the same clock on every
        // attach this window ever makes, through the same `cursor_fade_state` either way.
        let cursor_fade = terminal_element::cursor_fade_state(Rc::clone(&self.clock));

        // One shared event channel for both threads (review finding 1): the reader's own
        // `Disconnected` and the writer thread's own now travel the exact same path to the
        // window, so either side losing the connection is handled identically. `pending_
        // pages` is shared the same way (TASK-1.115's own app-side half): the one place
        // `drain` (`client.rs`) tells a `pane.page` reply apart from a `tab.declare-size`
        // reply sharing this same connection.
        let (events, mut receiver) = futures::channel::mpsc::unbounded();
        let pending_pages = client::pending_pages();
        let client = Client::start(
            attached.stream,
            attached.connection,
            attached.shutdown_handle,
            events.clone(),
            pending_pages.clone(),
        );

        // The writer: a second, encode-only `Connection`, seeded the same way the reader's
        // was (`Connection::open_stream` on the same id) - TASK-1.121 plan §3, TASK-1.117's
        // plan §1's own slot for this; now (review finding 1) its own dedicated thread, fed
        // by a bounded queue, never a socket write on this thread. Its own `tab.declare-
        // size` reply lands on the reader's connection instead (`client.rs`'s own `drain`,
        // which tolerates it); a `pane.page` reply (Task 08's own caller of `Writer::page`,
        // task.md's own words - nothing in this file calls it yet) lands there too, told
        // apart by `pending_pages`.
        let mut writer_connection =
            steg_sdk::Connection::new(steg_sdk::WireRole::Client, steg_sdk::description());
        writer_connection.open_stream(attached.stream_id);
        let mut writer = Writer::new(
            attached.write_handle,
            writer_connection,
            attached.stream_id,
            attached.tab_target,
            attached.pane_target,
            events,
            pending_pages,
        );

        // Declared once on open (TASK-1.121 plan §4), from whatever the window's own
        // viewport already is - before any resize has happened, so the grid starts
        // filling the window rather than waiting for the first one.
        let declared_size = size::grid_size(
            f32::from(window.viewport_size().width),
            f32::from(window.viewport_size().height),
            f32::from(metrics.cell_width),
            f32::from(metrics.line_height),
        );
        writer.declare_size(declared_size.columns, declared_size.rows);

        let resize_subscription = cx.observe_window_bounds(window, |this, window, _cx| {
            this.on_resize(window);
        });

        let weak = cx.weak_entity();
        let receive_task = window.spawn(cx, async move |cx: &mut AsyncWindowContext| {
            while let Some(event) = receiver.next().await {
                let stop = weak
                    .update(cx, |this: &mut Self, cx| {
                        this.handle_client_event(event, cx)
                    })
                    .unwrap_or(true);
                if stop {
                    break;
                }
            }
        });

        self.phase = Phase::Attached(Box::new(AttachedState {
            model,
            metrics,
            row_cache,
            cursor_fade,
            client,
            writer,
            declared_size: Cell::new(declared_size),
            last_bounds: Rc::new(Cell::new(None)),
            _resize_subscription: resize_subscription,
            _receive_task: receive_task,
            ended: None,
        }));
        cx.notify();
    }

    /// Applies one event from the reader thread to the model, or moves the window into
    /// [`Phase::Disconnected`] - returns whether the receive loop should stop (TASK-1.117's
    /// plan §3: "the connection dropping on its own"). An `Update` while not `Attached`
    /// cannot happen today (the receive task is only ever started from
    /// `apply_startup_result`, once `self.phase` already is `Attached`, and nothing moves
    /// it back) - handled as a no-op rather than assumed away, so a later change that did
    /// break that invariant would silently drop a frame instead of panicking.
    fn handle_client_event(&mut self, event: ClientEvent, cx: &mut Context<Self>) -> bool {
        match event {
            ClientEvent::Update(update) => {
                if let Phase::Attached(state) = &self.phase {
                    state.model.borrow_mut().apply(update);
                    cx.notify();
                }
                false
            }
            ClientEvent::Ended(reason) => {
                if let Phase::Attached(state) = &mut self.phase {
                    state.ended = Some(reason);
                    // The backstop against sending anything further
                    // (TASK-1.129) - `Writer::disarm`, never `Writer::
                    // stop` (that method's own doc has the full
                    // reasoning: `stop` would also end the reader's own
                    // read, turning "the pane ended" into "the
                    // connection ended" right here).
                    state.writer.disarm();
                }
                cx.notify();
                // Stops this receive loop for good, rather than guarding
                // the `Disconnected` arm above against a later, stray
                // frame too (`client.rs`'s own `drain` already closes
                // this connection's side of the stream, so any further
                // frame on it decodes as a protocol surprise and would
                // otherwise reach `Disconnected`, overwriting this exact
                // phase change): nothing can reach this function again
                // to undo it. The reader thread itself is left running,
                // parked in its own blocking read, harmless until the
                // window closes (`teardown`'s own job, unchanged).
                true
            }
            ClientEvent::Disconnected => {
                self.phase = Phase::Disconnected("the server closed the connection".into());
                cx.notify();
                true
            }
            // Nothing in this file calls `Writer::page` yet (task.md's own words: Task 08
            // is what wires `Scrollback` into a view), so this arm exists only to keep
            // this match exhaustive (`.claude/rules/rust.md`: "match your own enums
            // without a `_` arm") - the same `false` placeholder Step 6 already left for
            // the fields it had not wired in yet (`model.rs`, `window.rs`'s own doc on
            // that placeholder). Task 08 replaces this with folding the page into a
            // `Scrollback` and redrawing.
            ClientEvent::Page(_result) => false,
        }
    }

    /// The pane-wide sequence number ([`steg_sdk::ScreenUpdate`]'s own `seq`) of the last
    /// update this window's own model has actually applied - `None` before this window has
    /// attached to anything, `Some(0)` from the moment it attaches until its first real
    /// update lands (`Model::last_seq`'s own doc: `0` is never a real `seq`).
    ///
    /// Read-only, no setter, added for exactly one reason: the task that added
    /// `crates/app/examples/capture_scenario` found that a capture tool's own, independent
    /// second connection to the same pane can prove the *server* sent a given update, but
    /// has no way at all to tell whether *this* window's own connection - fed by its own
    /// real OS thread (`crates/app/src/client.rs::read_loop`), decoded and applied on gpui's
    /// own executor (`handle_client_event`'s `Update` arm, above) - has actually applied it
    /// yet. Before this existed, that tool approximated "probably applied by now" with a
    /// fixed sleep, which a reviewer found could silently write a wrong still and still
    /// exit `0` on a sufficiently loaded machine. This is a disclosed, narrow departure from
    /// R11's "no surface only for a tool" (named on that task's own pull request): three
    /// lines, nothing but a plain read, no hook, no callback, no way for a caller to change
    /// anything through it.
    #[must_use]
    pub fn last_applied_seq(&self) -> Option<u64> {
        match &self.phase {
            Phase::Attached(state) => Some(state.model.borrow().last_seq()),
            Phase::Connecting | Phase::Disconnected(_) => None,
        }
    }

    /// Stops the client (if attached) and, if the startup thread hasn't resolved yet,
    /// marks it cancelled and lets go of it - called from `on_window_should_close`, so
    /// closing the window never blocks the main thread on a thread that might still be
    /// running (startup.rs's module doc: a thread this side cannot be sure of unblocking
    /// must not be joined here). `interrupt` ends it sooner if it already has a socket to
    /// shut down, but either way the thread finishes on its own - bounded by its own read
    /// timeout once connected, or by `connect_timeout` while still inside `connect()`'s own
    /// retry loop - never by this call waiting for it. If `apply_startup_result` already
    /// ran, `startup_thread` is already `None` and this is a no-op for it.
    fn teardown(&mut self) {
        startup::interrupt(&self.startup_shutdown);
        drop(self.startup_thread.take());
        if let Phase::Attached(state) = &mut self.phase {
            state.client.stop();
            state.writer.stop();
        }
    }

    /// The resize coalescer's own window-level half (TASK-1.121 plan §4): computes the
    /// viewport's own grid size and, if it differs from what was last actually declared,
    /// declares it. A no-op before attachment (nothing to declare for yet) - registered as
    /// a `Subscription` only once attached (`apply_startup_result`), so this is reachable
    /// only while `Phase::Attached` anyway; the `let else` is defensive, not expected.
    fn on_resize(&mut self, window: &mut Window) {
        let Phase::Attached(state) = &mut self.phase else {
            return;
        };
        // No point declaring a size nothing will ever read again
        // (TASK-1.129) - `Writer::disarm` already makes the wire call
        // itself a no-op once `ended` is set, this just skips the
        // computation that would lead to one.
        if state.ended.is_some() {
            return;
        }
        let viewport = window.viewport_size();
        let computed = size::grid_size(
            f32::from(viewport.width),
            f32::from(viewport.height),
            f32::from(state.metrics.cell_width),
            f32::from(state.metrics.line_height),
        );
        if let Some(next) = size::declare_if_changed(state.declared_size.get(), computed) {
            state.declared_size.set(next);
            state.writer.declare_size(next.columns, next.rows);
        }
    }

    /// Sends `bytes` as input, if attached - a no-op otherwise (there is no writer before
    /// `Phase::Attached`, and nowhere for a keystroke typed before then to go), and also
    /// a no-op once the pane has ended (TASK-1.129, AC #2's "sends no further input") -
    /// covers both `on_key_down`'s own raw key path and the IME's committed-text path
    /// (`replace_text_in_range`), the two callers that funnel through here. `Writer::
    /// disarm` is what actually guarantees nothing reaches the wire either way; this is
    /// for clarity, not load-bearing on its own.
    fn send_bytes(&mut self, bytes: Vec<u8>) {
        if let Phase::Attached(state) = &mut self.phase
            && state.ended.is_none()
        {
            state.writer.send_input(bytes);
        }
    }

    /// The raw key path (TASK-1.121 plan §1): `keys::key_to_bytes` over the keystroke's own
    /// three public fields, sent if it maps to anything. Stops propagation exactly when it
    /// does - the one invariant that guarantees a keystroke this maps never also reaches
    /// `replace_text_in_range` (`keys.rs`'s own doc comment on the dedup rule GPUI's own
    /// macOS backend already enforces).
    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        // TASK-1.127, AC#2: a key press shows the cursor whole at once and restarts the
        // fade cycle - every key reaching this handler, the paste gesture included, not
        // only the ones `key_to_bytes` maps to something; `cx.notify()` is what actually
        // paints the whole cursor this frame rather than waiting for whatever the key
        // itself does next (a server round trip, or nothing at all for an unbound key).
        if let Phase::Attached(state) = &self.phase
            && state.ended.is_none()
        {
            state.cursor_fade.borrow_mut().show_whole();
            cx.notify();
        }
        let keystroke = &event.keystroke;
        if is_paste_keystroke(keystroke) {
            // The one line that reads the real clipboard - `send_pasted_text` is the
            // rest, and is what review's own second round asked be testable without one
            // (its own module-level doc). Consumed either way once recognised as the
            // gesture, even when the clipboard holds nothing - never falls through to
            // `key_to_bytes` (which would return `None` for it regardless, `keys.rs`'s
            // own `modifiers.platform` check) or to the IME path.
            // Skips even reading the real clipboard once the pane has ended (TASK-1.129) -
            // `Writer::disarm` already makes the send itself a no-op; there is simply
            // nothing left to paste into.
            if let Phase::Attached(state) = &mut self.phase
                && state.ended.is_none()
            {
                let clipboard_text = cx.read_from_clipboard().and_then(|item| item.text());
                send_pasted_text_for_model(
                    &mut state.writer,
                    &state.model.borrow(),
                    clipboard_text.as_deref(),
                );
            }
            cx.stop_propagation();
            return;
        }
        let bytes = if let Phase::Attached(state) = &self.phase {
            key_bytes_for_model(
                &state.model.borrow(),
                &keystroke.key,
                keystroke.key_char.as_deref(),
                keystroke.modifiers,
            )
        } else {
            keys::key_to_bytes(
                &keystroke.key,
                keystroke.key_char.as_deref(),
                keystroke.modifiers,
                false,
            )
        };
        if let Some(bytes) = bytes {
            self.send_bytes(bytes);
            cx.stop_propagation();
        }
    }
}

/// `on_key_down`'s raw key path, joined with where its fourth argument (`application_cursor_
/// keys`, R10) comes from: `Model`'s own accessor, read at the moment the key is handled,
/// rather than Step 6's literal `false` placeholder. Pulled out of the handler into its own
/// plain function - the same shape `app.md` asks any window-touching decision to have - so
/// this join itself has a test that runs without a window, not only `key_to_bytes` on its
/// own with a literal bool (`keys.rs`'s own tests already cover that half).
fn key_bytes_for_model(
    model: &Model,
    key: &str,
    key_char: Option<&str>,
    modifiers: Modifiers,
) -> Option<Vec<u8>> {
    keys::key_to_bytes(key, key_char, modifiers, model.application_cursor_keys())
}

/// `on_key_down`'s paste gesture, joined with where [`send_pasted_text`]'s third argument
/// (`bracketed_paste`, R11) comes from: `Model`'s own accessor, read at the moment the paste
/// is handled, rather than Step 6's literal `false` placeholder. The same extraction
/// [`key_bytes_for_model`] gets, for the same reason.
fn send_pasted_text_for_model(writer: &mut Writer, model: &Model, clipboard_text: Option<&str>) {
    send_pasted_text(writer, clipboard_text, model.bracketed_paste());
}

/// A plain Cmd-V: the command key and nothing else besides the key itself (not Cmd-Shift-V,
/// not Cmd-Option-V) - the exact gesture the approved plan names, no more.
fn is_paste_keystroke(keystroke: &gpui::Keystroke) -> bool {
    keystroke.key == "v"
        && keystroke.modifiers.platform
        && !keystroke.modifiers.control
        && !keystroke.modifiers.shift
        && !keystroke.modifiers.alt
        && !keystroke.modifiers.function
}

/// The standard bracketed-paste end marker (`CSI 201 ~`, DEC private mode 2004) -
/// [`wrap_bracketed_paste`]'s own guard against the bracketed-paste injection class of bug
/// (review finding 1): if a clipboard payload already contains this exact byte sequence, an
/// unguarded wrap would close the bracket early, and the receiving program would read
/// everything after it as ordinary typed keystrokes rather than pasted text. This is a
/// documented class of terminal bug, not this task's own guess - WezTerm's own issue
/// tracker, <https://github.com/wez/wezterm/issues/4765>, states it plainly: "If the text
/// you're pasting happens to contain the same sequence of characters that the terminal uses
/// to signify the end of a paste operation, it might prematurely signal the end of the
/// paste," fixed there by escaping the end sequence within the pasted payload - steg takes
/// the same "neutralise it before wrapping" approach but removes the marker outright rather
/// than escaping it, since nothing downstream of this function ever needs to tell an escaped
/// marker apart from ordinary text; the oss-sec mailing list states the underlying principle
/// generally, <https://seclists.org/oss-sec/2018/q2/37>: "In bracketed paste mode, the only
/// sequence that needs to be neutralized is the one that leaves the mode."
const BRACKETED_PASTE_END_MARKER: &str = "\x1b[201~";

/// Removes every occurrence of [`BRACKETED_PASTE_END_MARKER`] from `text`, repeating the
/// pass until none remains. One pass is not enough: removing one real occurrence can leave
/// the bytes on either side of it adjacent, and those bytes can themselves spell the marker
/// again - for example `"A" + "\x1b[201" + "\x1b[201~" + "~" + "B"` has exactly one real
/// occurrence (the middle one); removing it leaves `"A" + "\x1b[201" + "~" + "B"`, which is
/// itself a new occurrence a single `str::replace` call never rescans for. Only the end
/// marker is stripped - a pasted start marker (`\x1b[200~`) with no matching end cannot make
/// the receiving program mistake anything for typed input, so [`wrap_bracketed_paste`]
/// leaves it alone.
fn strip_bracketed_paste_end_marker(text: &str) -> String {
    let mut text = text.to_owned();
    loop {
        let stripped = text.replace(BRACKETED_PASTE_END_MARKER, "");
        // A pass that removed nothing is always shorter by at least one marker's worth of
        // bytes otherwise, so comparing lengths is enough to detect "nothing left to do"
        // without a second, separate equality check on the whole string.
        if stripped.len() == text.len() {
            return stripped;
        }
        text = stripped;
    }
}

/// Wraps `text` between the standard bracketed-paste markers (`CSI 200 ~` before, `CSI 201
/// ~` after - DEC private mode 2004, xterm's own published convention) when
/// `bracketed_paste` is `true`; returns it unchanged when `false` (R11's pure half). Beside
/// `send_pasted_text`, which calls this on the clipboard text before normalising its line
/// endings, so a program that turned the mode on sees the markers it asked for and a
/// program that never did sees exactly what it sees today.
///
/// Every occurrence of the end marker already in `text` is removed first (review finding 1,
/// [`strip_bracketed_paste_end_marker`]), so the result always has exactly one end marker,
/// and it is always the very last bytes - never passed through unchanged when
/// `bracketed_paste` is `false`, since there is nothing to guard against until this function
/// is the one adding the markers in the first place.
fn wrap_bracketed_paste(text: &str, bracketed_paste: bool) -> String {
    if bracketed_paste {
        let text = strip_bracketed_paste_end_marker(text);
        format!("\x1b[200~{text}\x1b[201~")
    } else {
        text.to_owned()
    }
}

/// The testable half of Cmd-V (review's own second round: "pull the mechanism out of the
/// gpui handler into a function that takes the clipboard text as an argument... and the
/// writer, so the handler is one line"). `clipboard_text`, wrapped in bracketed-paste
/// markers when `bracketed_paste` is on (R11) and then normalised the same way a committed
/// IME composition already is (`ime::normalize_line_endings`'s own doc - a pasted document
/// is exactly the kind of text with CRLF or bare CR line endings that doc describes), sent
/// as one `send_input` call on the same writer ordinary input already goes through - so a
/// paste interleaved with typing keeps the order the UI issued them in, the same guarantee
/// review finding 1 gave `Writer`'s own single queue. Sends nothing - not even an empty
/// frame - when the clipboard held no text, or held an empty string: there is nothing a
/// real paste of nothing would ever produce, so nothing is the honest thing to send (checked
/// before any wrapping, so an empty clipboard never produces a pair of markers around
/// nothing either).
fn send_pasted_text(writer: &mut Writer, clipboard_text: Option<&str>, bracketed_paste: bool) {
    let Some(text) = clipboard_text.filter(|text| !text.is_empty()) else {
        return;
    };
    let text = wrap_bracketed_paste(text, bracketed_paste);
    writer.send_input(ime::normalize_line_endings(&text).into_bytes());
}

impl EntityInputHandler for AppWindow {
    /// No editable text buffer exists here (`ime.rs`'s own module doc) - an honest "nothing
    /// selectable" the IME already tolerates.
    fn text_for_range(
        &mut self,
        _range: Range<usize>,
        _adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        None
    }

    /// Real, not hard-coded `None` - this is what lets GPUI's own macOS backend ever learn
    /// a composition is open (`keys.rs`'s own doc comment on the dedup rule), and the
    /// composition's own real length, not a fixed `0..0` (`ime.rs`'s own doc on
    /// `marked_range_utf16` - review finding: a multi-character composition needs its real
    /// length for AppKit's own next `setMarkedText:` call to land correctly).
    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.ime.marked_range_utf16()
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.ime.unmark();
    }

    /// Committed text - the one path a resolved composition or a plain, non-composing
    /// insert ever takes (`ime.rs`'s own doc on `ImeState::commit`).
    fn replace_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let bytes = self.ime.commit(text);
        // TASK-1.127, AC#2: a committed IME composition is a key press too - the same
        // whole-cursor, restarted-cycle treatment `on_key_down`'s own raw key path gets.
        if let Phase::Attached(state) = &self.phase
            && state.ended.is_none()
        {
            state.cursor_fade.borrow_mut().show_whole();
        }
        self.send_bytes(bytes);
        cx.notify();
    }

    /// Marked (uncommitted) text: tracked so `is_composing` is real, sent nowhere (`ime.rs`'s
    /// own stated gap - no preview is drawn for it yet either).
    fn replace_and_mark_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ime.mark(new_text);
        cx.notify();
    }

    /// The terminal's own current cursor cell, so the IME's candidate window anchors there
    /// rather than the window's origin - `None` only before the first paint (`terminal_
    /// element::terminal`'s own doc on `last_bounds`).
    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        _element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let Phase::Attached(state) = &self.phase else {
            return None;
        };
        let bounds = state.last_bounds.get()?;
        let cursor = state.model.borrow().cursor();
        let metrics = &state.metrics;
        Some(Bounds::new(
            gpui::point(
                bounds.origin.x + metrics.cell_width * f32::from(cursor.x),
                bounds.origin.y + metrics.line_height * f32::from(cursor.y),
            ),
            gpui::size(metrics.cell_width, metrics.line_height),
        ))
    }

    fn character_index_for_point(
        &mut self,
        _point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

impl Focusable for AppWindow {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AppWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::with_default_session(self.appearance);
        match &self.phase {
            Phase::Connecting => placeholder(&theme, "connecting…"),
            Phase::Disconnected(message) => {
                placeholder(&theme, &format!("disconnected: {message}"))
            }
            Phase::Attached(state) => {
                let terminal_theme = match theme.appearance() {
                    Appearance::Dark => foundations::steg_dark(theme.session()),
                    Appearance::Light => foundations::steg_light(theme.session()),
                };
                // TASK-1.129: when `ended` is `None` (the ordinary case, for the whole
                // of this attachment's life until its pane ends, if ever), this branch
                // is unchanged from before this task - same chain, same arguments, no
                // wrapping flex container - on purpose: an advisor review of this
                // task's own plan named the risk of a flex-column wrapper shrinking the
                // terminal by a row's worth of space on *every* window, ended or not,
                // which neither this task's own tests nor a live run it is not allowed
                // to perform would catch.
                if let Some(reason) = state.ended {
                    div()
                        .size_full()
                        .flex()
                        .flex_col()
                        .track_focus(&self.focus_handle)
                        .on_key_down(cx.listener(Self::on_key_down))
                        .child(div().flex_1().child(terminal_element::terminal(
                            Rc::clone(&state.model),
                            state.metrics.clone(),
                            terminal_theme,
                            Rc::clone(&state.row_cache),
                            self.focus_handle.clone(),
                            cx.entity(),
                            Rc::clone(&state.last_bounds),
                            Rc::clone(&state.cursor_fade),
                            state.ended.is_some(),
                        )))
                        .child(
                            div()
                                .flex_none()
                                .bg(theme.surface_ground())
                                .text_color(theme.text())
                                .child(describe_end(reason)),
                        )
                } else {
                    div()
                        .size_full()
                        .track_focus(&self.focus_handle)
                        .on_key_down(cx.listener(Self::on_key_down))
                        .child(terminal_element::terminal(
                            Rc::clone(&state.model),
                            state.metrics.clone(),
                            terminal_theme,
                            Rc::clone(&state.row_cache),
                            self.focus_handle.clone(),
                            cx.entity(),
                            Rc::clone(&state.last_bounds),
                            Rc::clone(&state.cursor_fade),
                            state.ended.is_some(),
                        ))
                }
            }
        }
    }
}

fn placeholder(theme: &Theme, message: &str) -> gpui::Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.surface_ground())
        .text_color(theme.text())
        .child(message.to_owned())
}

fn appearance_from(appearance: WindowAppearance) -> Appearance {
    match appearance {
        WindowAppearance::Light | WindowAppearance::VibrantLight => Appearance::Light,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Dark,
    }
}

/// `main.rs`'s own body, moved here so an example target can reach the same window-opening
/// machinery through this crate's one public surface (R11). Opens the real, shown window,
/// with today's own defaults - `program: Vec::new()` (the login shell, unchanged) and
/// `clock: Rc::new(clock::SystemClock)` (the wall clock, unchanged, R8).
pub fn run() {
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = WindowBounds::centered(size(px(900.0), px(600.0)), cx);
        let result = cx.open_window(
            WindowOptions {
                window_bounds: Some(bounds),
                titlebar: Some(TitlebarOptions {
                    title: Some("steg".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                let view =
                    cx.new(|cx| AppWindow::new(window, cx, Vec::new(), Rc::new(SystemClock)));
                window.on_window_should_close(cx, {
                    let view = view.clone();
                    move |_window, cx| {
                        view.update(cx, |view, _cx| view.teardown());
                        true
                    }
                });
                view
            },
        );
        if let Err(error) = result {
            eprintln!("steg-app: failed to open window: {error}");
            cx.quit();
            return;
        }
        cx.activate(true);
    });
}

#[cfg(test)]
mod paste_keystroke_tests {
    use gpui::Modifiers;

    use super::is_paste_keystroke;

    fn keystroke(key: &str, modifiers: Modifiers) -> gpui::Keystroke {
        gpui::Keystroke {
            modifiers,
            key: key.to_owned(),
            key_char: None,
        }
    }

    #[test]
    fn a_plain_cmd_v_is_the_paste_keystroke() {
        let modifiers = Modifiers {
            platform: true,
            ..Modifiers::default()
        };
        assert!(is_paste_keystroke(&keystroke("v", modifiers)));
    }

    #[test]
    fn v_with_no_command_key_is_not_the_paste_keystroke() {
        assert!(!is_paste_keystroke(&keystroke("v", Modifiers::default())));
    }

    #[test]
    fn a_different_key_with_the_command_key_is_not_the_paste_keystroke() {
        let modifiers = Modifiers {
            platform: true,
            ..Modifiers::default()
        };
        assert!(!is_paste_keystroke(&keystroke("c", modifiers)));
    }

    /// Cmd-Shift-V, Cmd-Option-V and the like are a different gesture - the approved
    /// plan names plain Cmd-V only, no more.
    #[test]
    fn cmd_v_with_another_modifier_held_too_is_not_the_paste_keystroke() {
        for modifiers in [
            Modifiers {
                platform: true,
                shift: true,
                ..Modifiers::default()
            },
            Modifiers {
                platform: true,
                alt: true,
                ..Modifiers::default()
            },
            Modifiers {
                platform: true,
                control: true,
                ..Modifiers::default()
            },
        ] {
            assert!(!is_paste_keystroke(&keystroke("v", modifiers)));
        }
    }
}

#[cfg(test)]
mod key_bytes_for_model_tests {
    use gpui::Modifiers;
    use steg_sdk::{Cursor, CursorShape, RowId, Screen, Size};

    use super::{Model, key_bytes_for_model};

    /// A model built straight from a snapshot - the same `Model::from_snapshot` every real
    /// attachment goes through - with `application_cursor_keys` the one field this test
    /// varies; every other field is a plain, unexercised default.
    fn model_with(application_cursor_keys: bool) -> Model {
        Model::from_snapshot(Screen {
            rows: Vec::new(),
            cursor: Cursor {
                x: 0,
                y: 0,
                visible: true,
                blinking: false,
                shape: CursorShape::Block,
            },
            size: Size::new(80, 24),
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys,
            alternate_screen: false,
            // This task ("a-terminal-to-use-every-day/15-top-row-identity"): unused by
            // this module's own key-bytes wiring test - an arbitrary but valid value
            // keeps this fixture compiling.
            top_row: RowId {
                epoch: 0,
                offset: 0,
            },
            oldest_row: RowId {
                epoch: 0,
                offset: 0,
            },
        })
    }

    /// Step 9's own wiring (plan.md, Step 9's proof for R10): the real value `on_key_down`
    /// now hands `key_to_bytes` comes from `Model`'s own field, not Step 6's `false`
    /// placeholder - proved by building the bytes for the same bare arrow with the model
    /// set each way, the same two cases `keys.rs`'s own `bare_arrow_home_end_sends_*` tests
    /// already prove for `key_to_bytes` in isolation. Reverting `key_bytes_for_model`'s own
    /// body to pass a literal `false` instead of `model.application_cursor_keys()` makes
    /// this test fail (the `true` case would still read `\x1b[A`), which is exactly the
    /// mechanism this test is for - `key_to_bytes`'s own tests, with a literal bool handed
    /// in directly, would keep passing either way.
    #[test]
    fn key_bytes_for_model_reads_the_models_own_application_cursor_keys() {
        assert_eq!(
            key_bytes_for_model(&model_with(true), "up", None, Modifiers::none()).as_deref(),
            Some(b"\x1bOA".as_slice()),
            "application_cursor_keys on: the SS3 form"
        );
        assert_eq!(
            key_bytes_for_model(&model_with(false), "up", None, Modifiers::none()).as_deref(),
            Some(b"\x1b[A".as_slice()),
            "application_cursor_keys off: the CSI form"
        );
    }
}

#[cfg(test)]
mod send_pasted_text_tests {
    use std::io::Read as _;
    use std::os::unix::net::UnixStream;

    use steg_sdk::{Connection, Cursor, CursorShape, Incoming, RowId, Screen, Size, WireRole};

    use super::{
        Model, Writer, send_pasted_text, send_pasted_text_for_model, wrap_bracketed_paste,
    };

    /// A model built straight from a snapshot, with `bracketed_paste` the one field this
    /// module's wiring test varies - the same shape `key_bytes_for_model_tests`'s own
    /// `model_with` uses, duplicated here since it is private to that module's own tests.
    fn model_with_bracketed_paste(bracketed_paste: bool) -> Model {
        Model::from_snapshot(Screen {
            rows: Vec::new(),
            cursor: Cursor {
                x: 0,
                y: 0,
                visible: true,
                blinking: false,
                shape: CursorShape::Block,
            },
            size: Size::new(80, 24),
            mouse: None,
            bracketed_paste,
            application_cursor_keys: false,
            alternate_screen: false,
            // This task ("a-terminal-to-use-every-day/15-top-row-identity"): unused by
            // this module's own bracketed-paste wiring test - an arbitrary but valid
            // value keeps this fixture compiling.
            top_row: RowId {
                epoch: 0,
                offset: 0,
            },
            oldest_row: RowId {
                epoch: 0,
                offset: 0,
            },
        })
    }

    /// A real socket pair standing in for the server (testing-rust.md: a real socket in
    /// one process is cheap and is not a double) - the same shape `client.rs`'s own
    /// `start_writer` uses, duplicated here since it is private to that module's own
    /// tests.
    fn writer_and_server() -> (UnixStream, Connection, Writer) {
        let (server_side, app_side) = UnixStream::pair().expect("a socket pair");
        // Bounded, like `client.rs`'s own `start_writer`: a test expecting a frame that
        // never arrives (a real regression, not only this file's own temporary control)
        // must fail with a read error, not hang the test process until something kills it.
        server_side
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .expect("set a read timeout");
        let mut writer_connection = Connection::new(WireRole::Client, steg_sdk::description());
        writer_connection.open_stream(7);
        let (events, _receiver) = futures::channel::mpsc::unbounded();
        let writer = Writer::new(
            app_side,
            writer_connection,
            7,
            "sess/tab-1".to_owned(),
            "sess/tab-1/pane-1".to_owned(),
            events,
            crate::client::pending_pages(),
        );
        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(7);
        (server_side, server_connection, writer)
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

    /// Half a second, bounded, non-panicking: nothing ever arriving is this test's own
    /// passing case (the empty/non-text clipboard tests below), not a broken harness -
    /// the same shape `client.rs`'s own `try_read_reply` uses.
    fn nothing_arrives_within_bound(server_side: &mut UnixStream) -> bool {
        server_side
            .set_read_timeout(Some(std::time::Duration::from_millis(200)))
            .expect("set a read timeout");
        let mut buf = [0_u8; 64];
        matches!(
            server_side.read(&mut buf),
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock
                || err.kind() == std::io::ErrorKind::TimedOut
        )
    }

    #[test]
    fn text_with_crlf_and_bare_lf_arrives_normalised_as_one_send() {
        let (mut server_side, mut server_connection, mut writer) = writer_and_server();
        send_pasted_text(&mut writer, Some("one\r\ntwo\nthree"), false);

        let Incoming::Data { stream, bytes } = read_one(&mut server_side, &mut server_connection)
        else {
            panic!("expected a data frame, not something else decoded off the same bytes");
        };
        assert_eq!(stream, 7);
        assert_eq!(
            bytes, b"one\rtwo\rthree",
            "both the CRLF and the bare LF should become a single \\r, the same \
             normalisation a committed IME composition already gets",
        );
    }

    #[test]
    fn a_paste_between_two_inputs_arrives_in_order_as_exactly_one_send_of_its_own() {
        let (mut server_side, mut server_connection, mut writer) = writer_and_server();
        writer.send_input(b"before".to_vec());
        send_pasted_text(&mut writer, Some("pasted"), false);
        writer.send_input(b"after".to_vec());

        let first = read_one(&mut server_side, &mut server_connection);
        let second = read_one(&mut server_side, &mut server_connection);
        let third = read_one(&mut server_side, &mut server_connection);

        assert!(
            matches!(&first, Incoming::Data { bytes, .. } if bytes == b"before"),
            "expected the input before the paste, got {first:?}"
        );
        assert!(
            matches!(&second, Incoming::Data { bytes, .. } if bytes == b"pasted"),
            "expected the paste as exactly one send, got {second:?}"
        );
        assert!(
            matches!(&third, Incoming::Data { bytes, .. } if bytes == b"after"),
            "expected the input after the paste, got {third:?}"
        );
    }

    #[test]
    fn no_clipboard_text_sends_nothing() {
        let (mut server_side, _server_connection, mut writer) = writer_and_server();
        send_pasted_text(&mut writer, None, false);
        assert!(
            nothing_arrives_within_bound(&mut server_side),
            "a clipboard with no text at all must send nothing, not an empty frame",
        );
    }

    #[test]
    fn an_empty_clipboard_string_sends_nothing() {
        let (mut server_side, _server_connection, mut writer) = writer_and_server();
        send_pasted_text(&mut writer, Some(""), false);
        assert!(
            nothing_arrives_within_bound(&mut server_side),
            "an empty clipboard string must send nothing, not an empty frame",
        );
    }

    /// R11, off: unchanged from before this task - no clipboard text at all still sends
    /// nothing even when the program asked for bracketed paste, the same "nothing is the
    /// honest thing to send" rule as the unwrapped case above, checked before any wrapping.
    #[test]
    fn an_empty_clipboard_string_sends_nothing_even_with_bracketed_paste_on() {
        let (mut server_side, _server_connection, mut writer) = writer_and_server();
        send_pasted_text(&mut writer, Some(""), true);
        assert!(
            nothing_arrives_within_bound(&mut server_side),
            "an empty clipboard string must send nothing, bracketed paste on or not",
        );
    }

    /// R11, on: the pasted text arrives wrapped in the standard bracketed-paste markers
    /// (`CSI 200 ~` ... `CSI 201 ~`, DEC private mode 2004's own published convention) when
    /// the program has asked for it.
    #[test]
    fn bracketed_paste_on_wraps_the_pasted_text_in_the_standard_markers() {
        let (mut server_side, mut server_connection, mut writer) = writer_and_server();
        send_pasted_text(&mut writer, Some("pasted"), true);

        let Incoming::Data { bytes, .. } = read_one(&mut server_side, &mut server_connection)
        else {
            panic!("expected a data frame, not something else decoded off the same bytes");
        };
        assert_eq!(bytes, b"\x1b[200~pasted\x1b[201~");
    }

    /// Step 9's own wiring (plan.md, Step 9's proof for R11): the real value `on_key_down`'s
    /// paste gesture now hands `send_pasted_text` comes from `Model`'s own field, not Step
    /// 6's `false` placeholder - proved by sending the same clipboard text with the model
    /// set each way and reading back what actually arrived. Reverting `send_pasted_text_
    /// for_model`'s own body to pass a literal `false` instead of `model.bracketed_paste()`
    /// makes the "on" case of this test fail (it would arrive unwrapped), which is exactly
    /// the mechanism this test is for - `send_pasted_text`'s own tests, with a literal bool
    /// handed in directly, would keep passing either way.
    #[test]
    fn send_pasted_text_for_model_reads_the_models_own_bracketed_paste() {
        let (mut server_side, mut server_connection, mut writer) = writer_and_server();
        send_pasted_text_for_model(
            &mut writer,
            &model_with_bracketed_paste(true),
            Some("pasted"),
        );
        let Incoming::Data { bytes, .. } = read_one(&mut server_side, &mut server_connection)
        else {
            panic!("expected a data frame, not something else decoded off the same bytes");
        };
        assert_eq!(
            bytes, b"\x1b[200~pasted\x1b[201~",
            "bracketed_paste on: wrapped"
        );

        let (mut server_side, mut server_connection, mut writer) = writer_and_server();
        send_pasted_text_for_model(
            &mut writer,
            &model_with_bracketed_paste(false),
            Some("pasted"),
        );
        let Incoming::Data { bytes, .. } = read_one(&mut server_side, &mut server_connection)
        else {
            panic!("expected a data frame, not something else decoded off the same bytes");
        };
        assert_eq!(bytes, b"pasted", "bracketed_paste off: unwrapped");
    }

    /// `wrap_bracketed_paste` itself, both states (R11's own proof, Done-when's own
    /// wording): wrapped when `true`, unchanged when `false`.
    #[test]
    fn wrap_bracketed_paste_wraps_only_when_on() {
        assert_eq!(
            wrap_bracketed_paste("pasted", true),
            "\x1b[200~pasted\x1b[201~",
        );
        assert_eq!(wrap_bracketed_paste("pasted", false), "pasted");
    }

    /// Review finding 1 (bracketed-paste injection): whatever embedded end markers
    /// `wrap_bracketed_paste` is given, the result has exactly one end marker and it is
    /// always the very last bytes - the one invariant that matters, checked the same way
    /// in every case below rather than hand-written per payload.
    fn assert_exactly_one_trailing_end_marker(wrapped: &str) {
        assert_eq!(
            wrapped.matches("\x1b[201~").count(),
            1,
            "expected exactly one end marker, got {wrapped:?}",
        );
        assert!(
            wrapped.ends_with("\x1b[201~"),
            "the one end marker must be the last bytes, got {wrapped:?}",
        );
    }

    #[test]
    fn an_end_marker_embedded_in_the_middle_of_the_payload_is_removed() {
        let wrapped = wrap_bracketed_paste("abc\x1b[201~def", true);
        assert_eq!(wrapped, "\x1b[200~abcdef\x1b[201~");
        assert_exactly_one_trailing_end_marker(&wrapped);
    }

    #[test]
    fn an_end_marker_at_the_very_start_of_the_payload_is_removed() {
        let wrapped = wrap_bracketed_paste("\x1b[201~abc", true);
        assert_eq!(wrapped, "\x1b[200~abc\x1b[201~");
        assert_exactly_one_trailing_end_marker(&wrapped);
    }

    #[test]
    fn an_end_marker_at_the_very_end_of_the_payload_is_removed() {
        let wrapped = wrap_bracketed_paste("abc\x1b[201~", true);
        assert_eq!(wrapped, "\x1b[200~abc\x1b[201~");
        assert_exactly_one_trailing_end_marker(&wrapped);
    }

    #[test]
    fn two_end_markers_in_a_row_are_both_removed() {
        let wrapped = wrap_bracketed_paste("abc\x1b[201~\x1b[201~def", true);
        assert_eq!(wrapped, "\x1b[200~abcdef\x1b[201~");
        assert_exactly_one_trailing_end_marker(&wrapped);
    }

    /// The nested/joining case `strip_bracketed_paste_end_marker`'s own doc describes: one
    /// real end marker sits between two fragments, `"\x1b[201"` and `"~"`, that themselves
    /// spell a *new* end marker once the real one between them is removed. A single
    /// `str::replace` pass is provably not enough - the test's own fixture check below
    /// proves that - so this only passes if the fix loops.
    #[test]
    fn removing_one_end_marker_that_joins_its_neighbours_into_a_new_one_is_also_removed() {
        let payload = "A\x1b[201\x1b[201~~B";
        assert_eq!(
            payload.replace("\x1b[201~", ""),
            "A\x1b[201~B",
            "fixture check: a single replace pass must still leave one marker behind, or \
             this test does not exercise the loop at all",
        );

        let wrapped = wrap_bracketed_paste(payload, true);
        assert_eq!(wrapped, "\x1b[200~AB\x1b[201~");
        assert_exactly_one_trailing_end_marker(&wrapped);
    }
}
