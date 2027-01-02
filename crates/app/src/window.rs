//! `AppWindow` and [`run`] - the window itself (TASK-1.117's bare, read-only window; typing,
//! resizing and the IME, TASK-1.121; the latency budget, TASK-1.122), moved out of
//! `main.rs` unchanged in logic (this intent's own task: `lib.rs` re-exports exactly these
//! two names, plus `clock`, for `main.rs` and an example target to reach - not a wider
//! surface opened for the tool's own sake, R11). One exception, disclosed where it lives:
//! [`AppWindow::last_applied_seq`], a later task's own narrow, read-only departure - its own
//! doc says why.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::rc::Rc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use futures::StreamExt as _;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{
    App, AsyncWindowContext, AvailableSpace, Bounds, ClickEvent, ClipboardItem, Context,
    DispatchPhase, EntityInputHandler, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    KeyUpEvent, Modifiers, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement as _, Pixels, Point, Render, ScrollEvent, Styled as _,
    Subscription, Task, TitlebarOptions, TouchPhase, UTF16Selection, Window, WindowAppearance,
    WindowBounds, WindowOptions, canvas, div, prelude::*, px, size,
};
use serde_json::{Map, Value};
use steg_ui::atoms::icon::IconKind;
use steg_ui::atoms::outline::{self, Around};
use steg_ui::atoms::tooltip as tooltip_atom;
use steg_ui::foundations::{self, Appearance, TerminalTheme, Theme};
use steg_ui::molecules::pane_caption;

use crate::accessibility::{self, Accessibility};
use crate::actions::{
    Action, PaneAction, ScrollAction, SessionAction, SizeAction, TabAction, action_for,
};
use crate::bar_setting::{self, BarPosition};
use crate::caption;
use crate::client::{self, CallTag, Client, ClientEvent, Writer};
use crate::clipboard_setting::{self, ClipboardSetting};
use crate::clock::{Clock, SystemClock};
use crate::closing::{Closing, Found, Reading, Target};
use crate::divider::{self, Divider, Drag};
use crate::empty;
use crate::ended::{self, Answer, Does, Offer, OpenLines, ReturnPress, Seen};
use crate::find::{self, Find};
use crate::font_setting::{self, SizeCall, SizeCalls, TerminalFont};
use crate::ime::{self, ImeState};
use crate::input_method;
use crate::keys;
use crate::last_session::{self, LastShown};
use crate::layout;
use crate::metrics::{self, CellMetrics};
use crate::model::{Model, describe_end};
use crate::mouse::{self, Decision, Gesture, MouseDownOutcome, PointerCapture};
use crate::option_key::{self, OptionKey};
use crate::palette::{self, Palette, Question};
use crate::pointer::{Pointer, PointerChange};
use crate::reach::{Gathered, Pending};
use crate::rename::Renaming;
use crate::scrollback::Scrollback;
use crate::scrollback_setting;
use crate::scrolls::{Owner, Scrolls};
use crate::selection::{Begun, CellPoint, Granularity, ScreenRows, Selection};
use crate::sessions;
use crate::side_bar;
use crate::size::{self, GridSize};
use crate::smallest_window;
use crate::startup::{self, Attached, Opening, ShutdownSlot, StartupError};
use crate::status_motion::StatusMotion;
use crate::strip::{Strip, TitleBarAction};
use crate::tabs;
use crate::terminal_element::{self, CursorFadeState, RowCache};
use crate::theme_colours::{Drawn, TerminalThemes};
use crate::theme_setting::{self, ThemeSetting};
use crate::tooltip::{self, Moment, Places, Tooltips};
use crate::traffic_lights;

/// Everything this window holds once attached, per pane: the model a background thread
/// feeds, the metrics and row cache painting needs, and TASK-1.121's own addition - the
/// size last actually declared (the coalescer's own state, `size.rs`), and the terminal
/// element's own last-painted bounds (read back by `bounds_for_range`).
/// a-window-to-work-in/26: no longer owns a `Client`, a `Writer` or a `_receive_task` -
/// exactly one of each exists per *connection*, on [`Attachment`] below, shared by every
/// pane sharing it. `stream` and `pane_target` are this pane's own share of what `Writer`
/// needs for every call made on its behalf (`Phase::current_pane_and_writer_mut`'s own
/// doc). `a-window-to-work-in` task 03's own addition: nor does it own a resize
/// subscription any more - that moved to `Attachment` too, since redeclaring every
/// pane's own size on one resize event is a whole-connection concern, not a per-pane one
/// (`Attachment`'s own doc).
struct AttachedState {
    model: Rc<RefCell<Model>>,
    metrics: CellMetrics,
    row_cache: Rc<RefCell<RowCache>>,
    /// TASK-1.127's own addition: when the cursor's fade cycle started and whatever wake
    /// is currently scheduled for it (`terminal_element::CursorFadeState`'s own doc).
    cursor_fade: Rc<RefCell<CursorFadeState>>,
    /// a-window-to-work-in/26: the multiplexing id this pane's own `pane.attach` reply
    /// carried - the key `attachment.streams` maps back to this pane's own
    /// `steg_sdk::PaneId`, and what every `Writer` call made on this pane's behalf names
    /// as its own `stream` argument.
    stream: u32,
    /// a-window-to-work-in/26: this pane's own wire target for `Writer::page` (`pane.
    /// page` has no per-connection default to fall back on - `Writer::new`'s own old doc
    /// had the full reasoning, now carried here since `Writer` no longer fixes one).
    pane_target: String,
    declared_size: Cell<GridSize>,
    last_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// `Some` once the pane has ended (TASK-1.129) - `None` for the whole
    /// of this attachment's ordinary life. Keeps the last screen and the
    /// reason, never cleared: a pane run again is attached to again, which
    /// puts a new state in place of this one ([`has_run_since`]).
    ended: Option<steg_sdk::EndReason>,
    /// This task's own addition (08-app-scroll-view, R3), reworked after review against
    /// task 15's `top_row`/`oldest_row`: the anchor and the fetched rows behind the live
    /// screen a wheel/trackpad scroll moves. `Rc<RefCell<_>>`, the same shape `model`
    /// already is - `terminal_element::terminal`'s own paint closure borrows it directly
    /// at paint time, so a frame's own join (`Scrollback::rows_to_draw`) never clones the
    /// rows it draws (item 7). `handle_client_event`'s `Update` arm calls `Scrollback::
    /// observe_screen` on every update; `on_scroll` moves the anchor; a key press or a
    /// paste resets it (`Phase::send_typed`, `Phase::paste`). C3 (decided):
    /// this is the only place the anchor lives - nothing is added to the server.
    scrollback: Rc<RefCell<Scrollback>>,
    /// The fractional row this task's own wheel/trackpad accumulator (`accumulate_scroll_
    /// rows`) is still carrying between scroll events - a trackpad's own pixel deltas
    /// rarely land on a whole row, and momentum sends many more events after the fingers
    /// lift, so this is what keeps a slow drag from losing or double-counting a row
    /// between them. Reset to `0.0` at the start of each new gesture (`carry_for_phase`),
    /// not carried across one gesture into the next.
    scroll_carry: Cell<f32>,
    /// Which button this window's own pointer currently holds down, and whether its press
    /// was reported - `mouse::PointerCapture`'s own doc (task 10's second pull request).
    pointer_capture: PointerCapture,
    /// The text selected in this pane, if any. Shared with the paint closure like `model`
    /// and `scrollback`, so the highlight is read at the moment it is drawn.
    selection: Rc<RefCell<Option<Selection>>>,
    /// A double-click or triple-click waiting for rows, during which nothing is selected.
    reaching: RefCell<Option<Pending>>,
    /// `a-window-to-work-in` task 11's own half of the two-fact removal rule: `true` once
    /// a fresh layout no longer names this pane, before its own `Ended` has arrived. Kept
    /// drawn either way; `Ended`'s own arm (`handle_client_event`) is what actually removes
    /// the entry, the moment it sees this already `true` - never a further reconciliation
    /// cycle waiting to notice. `false` for the whole of an ordinary attachment's life, the
    /// same posture `ended` above already has.
    layout_gone: bool,
    /// Which run of its program this shows, or, if it began as this was asked for, the one before.
    /// `None` from a server too old to number them.
    run: Option<u64>,
    /// The `pane.attach` that brought this, against [`Attachment::reran`]. Zero for the ones made
    /// at start-up.
    asked: CallTag,
    /// Since when the offer to run it again has been on screen.
    seen: Rc<Seen>,
    /// Why it was not run again, if it was asked to be and was not.
    refusal: Option<Offer>,
}

/// The one connection this window keeps (decision-5 point 2), shared by every pane
/// attached through it (a-window-to-work-in/26) - `AttachedState` no longer owns
/// `client`/`writer`/`_receive_task`, since none of the three is a property of one pane
/// once the connection is shared. `streams` maps the connection's own multiplexing id to
/// the pane it belongs to, filled once per pane as that pane's own attach reply is read
/// (today, entirely inside `apply_startup_result`, before the one receive task below is
/// ever spawned) - `handle_client_event` resolves every stream-borne event through it
/// before reaching that pane's own `AttachedState` in `panes`. `tab_target` is the current
/// tab's own `declare_size` target, shared by every pane in it.
///
/// `a-window-to-work-in` task 03's own additions: `layout` (R2) is the tab's own layout
/// tree as of attach - what `Render::render` draws every pane's own rectangle from
/// (`crate::layout::pane_rectangles`) and orders them by (`Layout::leaves`, doc-15 R112);
/// `current_pane` is the tab's own `current_pane` as of attach - the "known interim
/// state" this task's own pull request states plainly: which one pane keyboard, mouse and
/// IME input reach, never updated again until the reconciliation tasks (10-11) land. The
/// resize subscription moved here from `AttachedState` (task 26 held it per pane, back
/// when there was only ever one): `on_resize` is a whole-connection concern once it
/// redeclares every pane's own size on one resize event, not a per-pane one, so one
/// subscription registering it once is what this task's own call-site resolution means by
/// "all panes, iterated" for that site, not `N` redundant subscriptions firing the same
/// iteration `N` times over.
struct Attachment {
    client: Client,
    writer: Writer,
    _receive_task: Task<()>,
    _resize_subscription: Subscription,
    tab_target: String,
    layout: steg_sdk::Layout,
    current_pane: steg_sdk::PaneId,
    /// The pane the server says fills the tab shown. Which fill is drawn is [`drawn_fill`]'s to say.
    zoomed: Option<steg_sdk::PaneId>,
    /// The fill the panes' sizes and held input last followed ([`follow_fill`]).
    followed_fill: Option<steg_sdk::PaneId>,
    streams: HashMap<u32, steg_sdk::PaneId>,
    panes: HashMap<steg_sdk::PaneId, AttachedState>,
    /// The font's measurements, given to each pane: with no session open there is no pane to
    /// take them from.
    metrics: CellMetrics,
    /// What `metrics` was measured with. A render measures again when the window's differs.
    measured_with: TerminalFont,
    /// Whether `startup::attach_over`'s own `event.watch` subscription actually ended up
    /// live on this connection (`a-window-to-work-in` task 10, review finding 1) -
    /// `false` when the server refused it or its reply did not decode. No
    /// `ClientEvent::Tree` then ever arrives, so nothing is reconciled: `split_pane` reads
    /// this, because a window that will never draw its split must not wait for it.
    watching: bool,
    /// The tab-wide size last actually declared (`a-window-to-work-in` task 04) - this
    /// attachment's own half of the resize coalescer [`size::declare_if_changed`] runs,
    /// parallel to each pane's own `AttachedState::declared_size`. The tab-wide call is
    /// the window's whole content area in cells, never any one pane's own rectangle
    /// (this task's own "Added 2026-12-22" paragraph): it stays the fallback basis for a
    /// leaf this window has not yet declared its own size for, so it still needs
    /// declaring on its own schedule, deduplicated the same way, not on every pane's.
    declared_tab_size: Cell<GridSize>,
    /// What the server was last told of the keyboard, and for which session
    /// ([`Phase::declare_keyboard`]). Forgotten at each pane attached: the server drops what a
    /// window said once it is attached to no pane of the session.
    declared_keyboard: Option<(steg_sdk::SessionId, bool)>,
    /// What the server was last told the window draws a terminal with, and for which session
    /// ([`Phase::declare_theme_colours`]). Forgotten as `declared_keyboard` is.
    declared_theme_colours: Option<(steg_sdk::SessionId, steg_sdk::ThemeColours)>,
    /// The tab's own typed identifier (`a-window-to-work-in` task 11, `startup::Attached`'s
    /// own new field) - what `qualifies_for_reconciliation` compares a `pane.focused`/
    /// `tab.focused` event's own `tab` field against, never `tab_target` (a formatted
    /// string, the wrong type to compare a typed id against - rust.md).
    tab_id: steg_sdk::TabId,
    /// The session shown, whose current tab the window follows.
    session_id: steg_sdk::SessionId,
    /// What the session shown was called, once it has ended and no other has been opened: no
    /// session is open. There are then no panes and no tabs, and `session_id`, `tab_id`,
    /// `current_pane` and `layout` are still those of the one that ended.
    ended_name: Option<String>,
    /// The server's sessions as the last re-read fetched them, in its order. The one shown is
    /// always among them once read, until no session is open.
    sessions: Vec<steg_sdk::SessionRecord>,
    /// Whether the last `session.list` still had the session shown.
    shown_is_listed: bool,
    /// Whether the last click, or the first of a double click, moved what was under the pointer:
    /// one on a session's chip, the new session button or the palette's, or in the palette. The
    /// rest of a double click then does nothing, wherever it lands.
    click_spent: bool,
    /// The session being made, until the window has read the server's sessions with it among
    /// them. Till then its name is not known to be taken, and another is not asked for.
    new_session: Option<NewSession>,
    /// The session last asked for by a click or a key, until it is shown or cannot be. The
    /// server is told nothing: which session a window shows is the window's own.
    asked_session: Option<steg_sdk::SessionId>,
    /// The session's tabs as the last committed cycle fetched them, in the server's order.
    tabs: Vec<steg_sdk::TabRecord>,
    /// What each pane read so far runs, where, and how it stands, for its caption and its tab:
    /// from `event.watch`'s snapshot or `pane.list`, and then its own events.
    records: HashMap<steg_sdk::PaneId, steg_sdk::PaneRecord>,
    /// `pane.list` calls not answered yet, by the tab each was sent for, and the tabs still to
    /// be asked for.
    pane_lists: HashMap<CallTag, steg_sdk::TabId>,
    pane_list_queue: VecDeque<steg_sdk::TabId>,
    /// The tab last asked for by a click or a key, until the server's current tab is read
    /// after that request.
    asked_tab: Option<(CallTag, steg_sdk::TabId)>,
    /// What is typed while something else is on its way to being shown.
    hold: Option<Hold>,
    /// The command palette, while it is open: everything typed and clicked is then its own.
    palette: Option<Palette>,
    /// The field that finds text in the current pane, while it is open: everything typed is then
    /// its own. Which pane it is in follows from the rest ([`Phase::follow_find`]).
    find: Option<Find>,
    /// The `pane.find` not answered yet, which may be for something typed before, or in a field
    /// closed since. The server does not stop a search nobody waits for, so there is only ever one.
    find_call: Option<CallTag>,
    /// The closes asked for and not settled, by the call each waits on.
    closes: HashMap<CallTag, PendingClose>,
    /// The server's `bar-position`, or `None` from one without it: then nothing offers to move
    /// the bar (`put-the-bar-on-the-side` R6).
    bar_position: Option<BarPosition>,
    /// The server's `program-clipboard` setting, or `None` when it has not said: each attach
    /// gives it anew.
    program_clipboard: Option<ClipboardSetting>,
    /// The server's `option-key` setting. Here and not beside the window's theme, as every place
    /// a key becomes bytes has the attachment.
    option_key: OptionKey,
    /// The server's `scrollback-lines` setting, or `None` when it has not said: each attach
    /// gives it anew.
    scrollback_lines: Option<usize>,
    /// The lengths of history asked for and not answered yet.
    scrollback_sent: HashMap<CallTag, usize>,
    /// The themes asked for and not answered yet. Not the palette's, which may close first.
    themes_sent: HashMap<CallTag, ThemeSetting>,
    /// What has been asked about the text size and not answered yet.
    size_calls: SizeCalls,
    /// The panes whose typed text no Return has ended yet.
    lines: OpenLines,
    /// The `pane.start` calls not answered yet, by the pane and the run whose ending was seen.
    starts: HashMap<CallTag, (steg_sdk::PaneId, u64)>,
    /// When each pane was last known to have been run again, among this window's own calls. An
    /// ended pane attached to before that shows an older run ([`has_run_since`]).
    reran: HashMap<steg_sdk::PaneId, CallTag>,
    /// Set when the palette or the find field opens or closes, until another key is pressed.
    spent_key: Option<SpentKey>,
    /// The key that is down, unless it was pressed with Cmd: macOS does not say when that one is
    /// let go.
    key_down: Option<String>,
    /// The panes used in this window, the latest first, for the palette.
    recent: Vec<steg_sdk::PaneId>,
    /// The home folder, which a caption and the palette write as `~`.
    home: Option<String>,
    /// Streams of panes no longer shown, until the server confirms their detach. What still
    /// arrives on one is ignored.
    detaching: HashSet<u32>,
    /// The window's own content area in pixels, cached here (`a-window-to-work-in` task
    /// 11) rather than read from `Window` at reconciliation time: `handle_client_event`
    /// has no `&mut Window` (the receive task's own `weak.update`, not `update_in` -
    /// checked directly), and widening it to get one would turn every reconciliation
    /// decision impure and un-window-less-testable, the opposite of `crates/app/
    /// CLAUDE.md`'s own rule. Set once here at attach (`apply_startup_result`'s own
    /// `content`, already computed there) and kept current by every real resize
    /// (`on_resize`, which already has a `&mut Window` of its own) - never anywhere else,
    /// so the two can never drift.
    content: Cell<Bounds<Pixels>>,
    /// What a reconciliation cycle (`a-window-to-work-in` task 11) is doing right now -
    /// `Reconciliation::Idle` outside any cycle, the state this field starts and always
    /// returns to. `reconciliation_pending`, beside it, is the other half of the task's
    /// own "one reconciliation at a time" rule: set when a qualifying event arrives while
    /// this is not `Idle`, cleared and acted on the moment this returns to it.
    reconciliation: Reconciliation,
    reconciliation_pending: bool,
    /// Mints this attachment's own [`CallTag`] for every call and `pane.attach` it sends - a plain, strictly increasing counter, never the
    /// server's own wire id (`client.rs`'s own `CallTag` doc: opaque to that crate,
    /// chosen by the caller). One counter for the whole attachment, not one per cycle:
    /// nothing about a tag needs to be low or to reset: client.rs's own `PendingRequests`
    /// map is keyed by the server's wire id, never by this value, so two different
    /// cycles' own tags are free to differ by any amount.
    next_call_tag: Cell<CallTag>,
    /// How many reconciliation cycles in a row have ended without committing anything
    /// (review round 2's own finding: a refused attach means the fetched record is stale,
    /// so the right response is to fetch again at once, not to wait for a further event -
    /// but a server that keeps refusing must not be hammered forever). Reset to `0` the
    /// moment a cycle actually commits; checked against [`MAX_CONSECUTIVE_UNCOMMITTED_
    /// CYCLES`] before each immediate retry.
    consecutive_uncommitted_cycles: u8,
    /// R1's own one exception (`a-window-to-work-in` task 06): `Some((tag, pane_id))` for
    /// the span between a click's or a key's own `pane.focus` (tagged `tag`, through the
    /// general call path task 29 built) and that request's own reply - during which
    /// `current_pane_for_display` reads `pane_id` here instead of `Attachment::
    /// current_pane`, since the latest fetched tree is, for exactly that span, known to be
    /// stale (the request that will change it has already gone out but not yet been
    /// answered). Cleared the instant that reply arrives, `Ok` or `Err` alike
    /// (`handle_focus_reply`), or the instant a reconciliation cycle commits a tab the server
    /// fetched after this request, or one that no longer has the pane (`settle_focus`) -
    /// never outlives the one gap it exists to close (R1's own words). On `Attachment`, not a new `AppWindow` field
    /// (task.md's own word, departed from here): `current_pane_for_display` already takes
    /// `&Attachment`, and this field's own lifetime - one connection's belief about that
    /// connection's own tree - is `Attachment`'s, not the window's.
    unanswered_focus_request: Option<(CallTag, steg_sdk::PaneId)>,
    /// The last `pane.focus` the server granted, for a reconciliation that commits a tab
    /// fetched before it (`settle_focus`).
    granted_focus: Option<(CallTag, steg_sdk::PaneId)>,
    /// The `pane.split` or `tab.new` whose new pane is not drawn yet. The server already has
    /// that pane as current while this window still shows the old one, so until it is drawn a
    /// close or a split would act on the wrong pane. Ends when the call is refused, or a tab
    /// fetched after it is committed.
    undrawn_pane: Option<CallTag>,
    /// Whether the connection was lost after every pane had ended, so that no tab or pane will
    /// take the place of the ones drawn.
    session_ended: bool,
    /// The divider being dragged, until the server has it where it was left. `layout` stays
    /// what the server last told of: what is drawn is [`drawn_layout`].
    drag: Option<Drag>,
}

/// What is typed between asking for something else to be shown and its being drawn, which is
/// meant for that and not for the pane still on screen. While there is one nothing acts on a pane.
///
/// Every way a request can end must end this too, or the keyboard is dead: a commit
/// ([`Phase::settle_hold`]), a refusal ([`Phase::handle_hold_reply`],
/// [`Phase::handle_new_session_reply`]), or a re-read that fails
/// for good (`session_gone`, `abandon_cycle`).
struct Hold {
    /// The request. A cycle that began before it knows nothing of what was asked.
    tag: CallTag,
    wanted: Wanted,
    typed: Vec<Typed>,
}

/// What a [`Hold`] is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wanted {
    /// A new tab, until the server says which it is.
    NewTab,
    Tab(steg_sdk::TabId),
    /// A new session, until the server says which it is. Only that answer ends it, or asking for
    /// something else.
    NewSession,
    /// Whatever tab of it is current.
    Session(steg_sdk::SessionId),
    /// A pane chosen in the palette, and the tab it is in. What is typed is for no other pane of
    /// that tab.
    Pane {
        tab: steg_sdk::TabId,
        pane: steg_sdk::PaneId,
    },
}

/// A close sent without force, until the server has done it or the person has been asked.
enum PendingClose {
    /// The close itself is not answered yet.
    Sent(Closing),
    /// It was refused, as something is running, and what that is is being read.
    Refused(Closing),
}

/// The key that was down when the palette or the find field opened or closed, whose repeats are nobody's.
///
/// GPUI says of most keys whether they repeat. Of the ones that type no character, Escape among
/// them, its macOS backend always says they do not (`do_command_by_selector`), so such a key is
/// taken for a repeat until it has been let go.
struct SpentKey {
    down: Option<String>,
}

impl SpentKey {
    /// Whether this key press is a repeat of the spent key.
    fn is_repeated_by(&self, keystroke: &gpui::Keystroke, is_held: bool) -> bool {
        is_held || keystroke.key_char.is_none() && self.down.as_ref() == Some(&keystroke.key)
    }
}

/// How far a session being made is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NewSession {
    /// `session.new` is not answered yet.
    Asked(CallTag),
    /// It is made, and a `session.list` sent after this request has it.
    Made(CallTag),
}

/// One thing typed into a [`Hold`]. A key and a paste are kept as they came: which bytes they
/// mean is for the modes of the pane that gets them.
enum Typed {
    Key(gpui::Keystroke),
    Paste(String),
    /// An input method's text, whose bytes are the same for every pane.
    Committed(Vec<u8>),
}

impl Typed {
    /// What this does to a line being typed.
    fn on_line(&self) -> ended::Typed {
        match self {
            Self::Key(keystroke) => ended::Typed::of(keystroke),
            Self::Paste(text) if text.is_empty() => ended::Typed::Neither,
            Self::Committed(bytes) if bytes.is_empty() => ended::Typed::Neither,
            Self::Paste(_) | Self::Committed(_) => ended::Typed::Text,
        }
    }

    /// What this means to the program in the pane `model` is of.
    fn into_bytes(self, model: &Model, option_key: OptionKey) -> Vec<u8> {
        match self {
            Self::Key(keystroke) => key_bytes_for_model(
                model,
                &keystroke.key,
                keystroke.key_char.as_deref(),
                keystroke.modifiers,
                option_key,
            )
            .unwrap_or_default(),
            Self::Paste(text) => pasted_bytes(&text, model.bracketed_paste()),
            Self::Committed(bytes) => bytes,
        }
    }
}

/// Where what is typed now will go.
#[derive(Clone, Copy)]
struct TypingTarget {
    /// The name field, whatever is behind it. Only the window knows of it.
    rename: bool,
    tab: Option<steg_sdk::TabId>,
    session: Option<steg_sdk::SessionId>,
    hold: Option<CallTag>,
    /// The palette, whatever is behind it.
    palette: bool,
    /// The find field, whichever pane it is in.
    find: bool,
}

impl TypingTarget {
    /// Whether text half composed for `self` is still meant for `later`. A new tab or session has
    /// no id at first, and is then known by its request. Of a session asked for, the tab is not
    /// known until it is shown.
    fn is_still(self, later: Self) -> bool {
        if self.rename || later.rename {
            return self.rename == later.rename;
        }
        if self.palette || later.palette {
            return self.palette == later.palette;
        }
        if self.find || later.find {
            return self.find == later.find;
        }
        self.tab.is_some() && self.tab == later.tab
            || self.hold.is_some() && self.hold == later.hold
            || self.tab.is_none() && self.session.is_some() && self.session == later.session
    }
}

/// The bound on `Attachment::consecutive_uncommitted_cycles` (`a-window-to-work-in` task
/// 11, review round 2): one retry already covers the case the orchestrator's own finding
/// named directly - the fetched record stale by exactly one further change; a second
/// covers a tree still settling after a short burst of changes (several splits made in
/// one breath, say); a third failing too means something is refusing persistently, not
/// momentarily - retrying further would only spend more of the connection's own round
/// trips for no gain, so the window stops here and waits for the next real event instead,
/// which arrives the moment the tree moves again.
const MAX_CONSECUTIVE_UNCOMMITTED_CYCLES: u8 = 3;

/// How many `pane.list` calls are out at once. A call for every tab of a large session would
/// overrun the writer's queue, which reads as a lost connection.
const MAX_PANE_LISTS: usize = 8;

/// How many `pane.attach` calls are out at once, for the same reason: each brings back a whole
/// screen, and the server gives up on a window that leaves too many replies unread.
const MAX_ATTACHES: usize = 8;

/// Whether a cycle that just ended without committing (a refused attach - `handle_pane_
/// attach_reply`'s own `any_refused`) should fetch again immediately, or stop and wait for
/// the next real event instead ([`MAX_CONSECUTIVE_UNCOMMITTED_CYCLES`]'s own doc has the
/// reasoning for the bound itself). Pure, so the bound's own edge - the last immediate
/// retry, and the first refusal that is not retried - is testable with no socket.
fn should_retry_immediately(consecutive_uncommitted_cycles: u8) -> bool {
    consecutive_uncommitted_cycles < MAX_CONSECUTIVE_UNCOMMITTED_CYCLES
}

/// What the window shows right now (TASK-1.117's plan §3/§6). `Attached` wraps one
/// [`Attachment`] (a-window-to-work-in/26) - `a-window-to-work-in` task 03 is the first to
/// put more than one entry in `Attachment::panes`, so every former "the one entry" call
/// site ([`Phase::attached`]/[`Phase::attached_and_writer_mut`], both removed by this
/// task) is resolved to one of three real shapes instead: a lookup by the specific pane
/// id an event's own stream is for ([`resolve_stream`]/[`resolve_ended_stream`]), an
/// iteration over every entry (`on_resize`, `Render::render`'s own force-release check),
/// or the tab's own `current_pane` ([`Phase::current_pane`]/[`Phase::current_pane_and_
/// writer_mut`], below) for keyboard, mouse, paste and IME routing - task.md's own
/// "Amended 2026-12-21 - every call site" names which is which.
enum Phase {
    Connecting,
    /// `Box`ed (clippy's own `large_enum_variant`: `Attachment` owns a `Client`, a
    /// `Writer` and two `HashMap`s, far bigger than `Disconnected`'s own `String`) - the
    /// same shape `Phase::Attached` held before task 02's own restructuring, for the same
    /// reason.
    Attached(Box<Attachment>),
    Disconnected(String),
}

/// What a reconciliation cycle (`a-window-to-work-in` task 11) is doing right now -
/// `Attachment::reconciliation`'s own type. `Idle` outside any cycle; everything else is
/// one cycle in flight, each step keyed by a [`CallTag`] this attachment itself minted
/// (`Attachment::next_call_tag`), since `client.rs` leaves that value entirely up to the
/// caller. The cycle itself is plain data with no decision of its own baked in - every
/// actual decision (which leaves are new, which panes a fresh layout drops, whether a
/// second qualifying event starts a cycle or only sets `reconciliation_pending`) is a free
/// function beside this one, window-less-testable on its own
/// (`qualifies_for_reconciliation`, `decide_new_leaves_to_attach`, `decide_fresh_layout_
/// removals`, `on_qualifying_event`) - `Phase`'s own methods are the only code that ever
/// constructs or matches this enum for real.
enum Reconciliation {
    Idle,
    /// `session.list` sent, to learn the server's sessions and the current tab of the one read.
    AwaitingSessions {
        cycle: Cycle,
    },
    /// `tab.list` sent, to read `current` and the rest of the tabs.
    AwaitingTabs {
        cycle: Cycle,
        tag: CallTag,
        current: steg_sdk::TabId,
    },
    /// The fresh `TabRecord` is in hand; `waiting` and `outstanding` name every leaf it lists
    /// that `panes` does not yet have an entry for: the ones still to be asked for
    /// ([`MAX_ATTACHES`]), and the ones whose `pane.attach` is not answered yet. This cycle
    /// cannot reach `Idle` again until every one sent has answered, refused or not (task.md's
    /// own per-pane soft skip). Keyed by the
    /// `CallTag` minted for that one attach, since that is the only thing a matching
    /// `ClientEvent::Attached` carries back. `any_refused` (review round 2's own finding
    /// on this task's pull request - a real bug, not a style nit) records whether any one
    /// of them came back refused: once `true`, `fresh` is stale by definition (the server
    /// has already moved the tree again) and `commit_reconciliation` must never be called
    /// with it - see `handle_pane_attach_reply`'s own doc on the all-or-nothing rule this
    /// exists to enforce.
    AwaitingAttaches {
        cycle: Cycle,
        /// The `tab.list` that fetched `fresh`: a request with a later tag is one the server
        /// had not seen when it answered.
        show_tag: CallTag,
        tabs: Vec<steg_sdk::TabRecord>,
        fresh: Box<steg_sdk::TabRecord>,
        waiting: VecDeque<steg_sdk::PaneId>,
        outstanding: HashMap<CallTag, (steg_sdk::PaneId, String)>,
        /// Attached by this cycle, so a switch that fails can let them go.
        attached: Vec<steg_sdk::PaneId>,
        any_refused: bool,
    },
}

/// One reconciliation cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cycle {
    /// Its first request, the `session.list` that says which tab is current.
    began: CallTag,
    /// The session it reads: the one asked for when it began, else the one shown.
    session: steg_sdk::SessionId,
}

impl Reconciliation {
    /// The cycle under way.
    fn cycle(&self) -> Option<Cycle> {
        match self {
            Self::Idle => None,
            Self::AwaitingSessions { cycle }
            | Self::AwaitingTabs { cycle, .. }
            | Self::AwaitingAttaches { cycle, .. } => Some(*cycle),
        }
    }
}

/// What a mouse button going down did: whether it landed in a live pane, which takes it, and
/// whether to repaint.
#[derive(Debug, Default, PartialEq, Eq)]
struct Pressed {
    handled: bool,
    repaint: bool,
}

/// Input lives here, not on `AppWindow`, so a test drives the real path without a window.
impl Phase {
    /// The tab's own `current_pane` as of attach (task.md's "Amended 2026-12-21 - every
    /// call site," the "tab's own `current_pane`, renamed to say so" bullet) and the one
    /// shared `Writer`, together - every call site that routes a key, a paste, a wheel, a
    /// mouse gesture or committed IME text by "the one entry" now reaches it through this
    /// instead. An ordinary disjoint-field-then-map-lookup borrow (`attachment.panes`,
    /// keyed by `attachment.current_pane`, and `attachment.writer`, a different field of
    /// the same struct), not a second notion of "current" invented here: task 05's own
    /// `current_pane_for_display` upgrades this exact field into R1's full rule (the
    /// app's own unanswered focus request, when one is outstanding) rather than this task
    /// building a second one it would later have to reconcile away (plan.md's own words
    /// for that step).
    fn current_pane_and_writer_mut(&mut self) -> Option<(&mut AttachedState, &mut Writer)> {
        match self {
            Self::Attached(attachment) => {
                let current = current_pane_for_display(attachment);
                Some((attachment.panes.get_mut(&current)?, &mut attachment.writer))
            }
            Self::Connecting | Self::Disconnected(_) => None,
        }
    }

    /// The pane holding a pressed button, and the shared writer - where a release or a drag
    /// goes (R7: a gesture "keeps going to the pane that captured it until release"), even
    /// if the current pane has changed since the press.
    fn capturing_pane_and_writer_mut(&mut self) -> Option<(&mut AttachedState, &mut Writer)> {
        match self {
            Self::Attached(attachment) => {
                let capturing = capturing_pane(&attachment.panes)?;
                Some((
                    attachment.panes.get_mut(&capturing)?,
                    &mut attachment.writer,
                ))
            }
            Self::Connecting | Self::Disconnected(_) => None,
        }
    }

    /// A held button moving. `None` with no pane holding it, and otherwise whether to repaint.
    fn move_pointer(&mut self, event: &MouseMoveEvent) -> Option<bool> {
        let (state, writer) = self.capturing_pane_and_writer_mut()?;
        let effect = drag_in_pane(state, event);
        if let Some(bytes) = effect.report {
            writer.send_input(state.stream, bytes);
        }
        self.drive_reaches();
        Some(effect.repaint)
    }

    /// A held button coming up, as [`Self::move_pointer`].
    fn release_pointer(&mut self, event: &MouseUpEvent) -> Option<bool> {
        let (state, writer) = self.capturing_pane_and_writer_mut()?;
        let effect = release_in_pane(state, event);
        if let Some(bytes) = effect.report {
            writer.send_input(state.stream, bytes);
        }
        self.drive_reaches();
        Some(effect.repaint)
    }

    fn drive_reaches(&mut self) {
        if let Self::Attached(attachment) = self {
            drive_reaches(attachment);
        }
    }

    /// [`Self::current_pane_and_writer_mut`]'s read-only half, for the two call sites
    /// that read the current pane's state but send nothing (`on_key_down`'s cursor-fade
    /// check, `bounds_for_range`).
    fn current_pane(&self) -> Option<&AttachedState> {
        match self {
            Self::Attached(attachment) => {
                attachment.panes.get(&current_pane_for_display(attachment))
            }
            Self::Connecting | Self::Disconnected(_) => None,
        }
    }

    /// A mouse button going down anywhere in the window. `a-window-to-work-in` task 06
    /// (R7): hit-tests `event.position` against *every* pane's own rectangle
    /// (`layout::pane_rectangles`, recomputed fresh against `Attachment::layout`/`content`,
    /// never `AttachedState::last_bounds`, which is the *content-padded* rectangle
    /// `terminal_element`'s own canvas closure stores, not the gap-separated outer one R7
    /// means by "a pane's own rectangle"; composing the gap at the window's own edge and
    /// every split boundary is `pane_rectangles`'s own job already, confirmed directly: a
    /// point in the gap or the window's own padding falls inside no rectangle, so
    /// `pane_at_point` answering `None` there needs nothing further from this method).
    /// `mouse::mouse_down_outcome` then decides, against `current_pane_for_display`'s own
    /// belief (never `Attachment::current_pane` raw, so a second click on a pane whose own
    /// `pane.focus` is still outstanding is itself ordinary): a hit on a different pane
    /// sends `pane.focus` through the general call path (task 29) and is swallowed entirely:
    /// no mouse report, no selection, no `pointer_capture` press, for either pane,
    /// task.md's own "two distinct results of one call, never both for one mouse-down"; a
    /// hit on the already-current pane is exactly today's own handling, unchanged, now
    /// keyed to that pane's own state instead of `current_pane_and_writer_mut`'s own
    /// stale-during-the-gap resolution. A pane that has already ended is no different, but that
    /// nothing is reported to it: a click there selects text (`a-window-to-work-in` C-ended).
    /// A click anywhere in a pane, its caption too, ends its finished or failed status (R83).
    fn press(&mut self, event: &MouseDownEvent) -> Pressed {
        let Self::Attached(attachment) = self else {
            return Pressed::default();
        };
        // A new left press ends any press still waiting for rows, in whichever pane.
        if event.button == gpui::MouseButton::Left {
            for state in attachment.panes.values() {
                state.reaching.take();
            }
        }
        if attachment.palette.is_some() {
            return Pressed::default();
        }
        if event.click_count <= 1 {
            attachment.click_spent = false;
        } else if attachment.click_spent {
            return Pressed {
                handled: true,
                repaint: false,
            };
        }
        if attachment.hold.is_some() || attachment.ended_name.is_some() {
            return Pressed::default();
        }
        // No other button does anything while a border is held.
        if attachment.drag.is_some_and(|drag| drag.is_held) {
            return Pressed {
                handled: true,
                repaint: false,
            };
        }
        if let Some(place) = divider::place_at(&drawn_dividers(attachment), event.position) {
            // Without events there would be no telling where the server put the border.
            let takes_hold = event.button == gpui::MouseButton::Left && attachment.watching;
            if takes_hold {
                take_hold(attachment, &place, event);
            }
            return Pressed {
                handled: true,
                repaint: takes_hold,
            };
        }
        let rects = drawn_panes(attachment);
        let Some(hit) = mouse::pane_at_point(event.position, &rects) else {
            return Pressed::default();
        };
        let on_caption = rects.iter().any(|(id, rect)| {
            *id == hit && !caption::below_caption(*rect).contains(&event.position)
        });
        if hit != current_pane_for_display(attachment) {
            close_find(attachment);
        }
        let Some(state) = attachment.panes.get_mut(&hit) else {
            return Pressed::default();
        };
        let mode = mouse_mode(state);
        let alternate_screen = state.model.borrow().alternate_screen();
        let current = current_pane_for_display(attachment);
        // The real outcome, decided once and matched on below - `mouse_down_report_bytes`
        // is called with this same value for *both* arms, so a `Focus` outcome's own
        // "never reports" (task.md's own "two distinct results of one call, never both")
        // is this handler's own live behaviour, not a claim about a function production
        // calls only with an `Ordinary` literal built fresh for the call (which would
        // leave the `Focus(_) => None` arm unreachable here, and the property unproven).
        let outcome = mouse::mouse_down_outcome(hit, current);
        dismiss_status(attachment, hit);

        let Attachment { panes, writer, .. } = &mut **attachment;
        let state = panes
            .get_mut(&hit)
            .expect("every leaf of the committed layout has a panes entry");
        // `None` when the clicked pane has never painted (no `last_bounds` yet) or the
        // point lands outside its content area - feeds only the report path below, never
        // gates the `Focus` arm's own `pane.focus` send: a pane with no bounds yet can
        // still be focused, so this must never `return` the whole handler on a missing
        // cell the way the pre-task-06 `Ordinary`-only body did.
        let cell = state.last_bounds.get().and_then(|bounds| {
            metrics::cell_at_point(
                event.position,
                bounds,
                state.metrics.cell_width,
                state.metrics.line_height,
            )
        });

        if let Some(cell) = cell
            && let Some(bytes) = mouse_down_report_bytes(
                outcome,
                mode,
                alternate_screen,
                event.button,
                event.modifiers,
                cell,
            )
        {
            writer.send_input(state.stream, bytes);
        }

        let repaint = match outcome {
            MouseDownOutcome::Focus(pane_id) => {
                focus_pane(attachment, pane_id);
                // R1's own text: the belief is set "synchronously inside the same click
                // handler" - the fill mark (R6) must move this same frame, not wait for
                // the reply.
                true
            }
            // The caption of the pane already current is not its margin: no selection starts
            // there.
            MouseDownOutcome::Ordinary(_) if on_caption => false,
            MouseDownOutcome::Ordinary(_) => press_in_pane(state, event),
        };
        drive_reaches(attachment);
        Pressed {
            handled: true,
            repaint,
        }
    }

    /// The wheel or a trackpad, for the pane under the pointer, current or not. It never moves
    /// focus (`a-window-to-work-in` R9). `None` if no pane is there, as in the gap between two,
    /// and otherwise whether to repaint.
    fn scroll(&mut self, event: &ScrollEvent) -> Option<bool> {
        let Self::Attached(attachment) = self else {
            return None;
        };
        if attachment.palette.is_some()
            || attachment.hold.is_some()
            || attachment.ended_name.is_some()
        {
            return None;
        }
        // In every pane, as a gesture that starts over one can reach another, which may still
        // hold part of a line from an earlier gesture.
        if matches!(event.touch_phase, TouchPhase::Started) {
            for state in attachment.panes.values() {
                state.scroll_carry.set(0.0);
            }
        }
        let rects = drawn_panes(attachment);
        let hit = mouse::pane_at_point(event.position, &rects)?;
        let Attachment { panes, writer, .. } = &mut **attachment;
        let state = panes.get_mut(&hit)?;
        let (mode, alternate_screen, top_row, oldest_row) = {
            let model = state.model.borrow();
            (
                mouse_mode(state),
                model.alternate_screen(),
                model.top_row(),
                model.oldest_row(),
            )
        };
        let repaint = match mouse::decide(
            Gesture::Wheel,
            mode,
            alternate_screen,
            event.modifiers.shift,
        ) {
            Decision::Scroll => {
                let before = view_top(state);
                let moved = scroll_the_view(state, writer, event, top_row, oldest_row);
                follow_view(state, before) || moved
            }
            Decision::ArrowKeys => {
                send_wheel_arrow_keys(state, writer, event);
                false
            }
            Decision::Report => {
                if let Some(mode) = mode
                    && let Some(bytes) = wheel_report_bytes(state, event, mode)
                {
                    writer.send_input(state.stream, bytes);
                }
                false
            }
            // Never the answer for a wheel.
            Decision::Select => false,
        };
        drive_reaches(attachment);
        Some(repaint)
    }

    /// The pane a selection is being dragged out in, and how many rows the pointer at `position`
    /// is past its edge: positive above it. `None` if there is no such drag, if the pointer is
    /// still in the pane, or if there is nothing to scroll into, as on the alternate screen.
    fn drag_past_edge(&self, position: Point<Pixels>) -> Option<(steg_sdk::PaneId, i64)> {
        let Self::Attached(attachment) = self else {
            return None;
        };
        let pane = capturing_pane(&attachment.panes)?;
        let state = attachment.panes.get(&pane)?;
        state.pointer_capture.selecting_cell()?;
        if state.model.borrow().alternate_screen() {
            return None;
        }
        let rects = drawn_panes(attachment);
        let (_, rect) = rects.into_iter().find(|(id, _)| *id == pane)?;
        // Not the grid's own edge: the space around the text is still the pane.
        let area = caption::below_caption(rect);
        let rows = metrics::rows_past_edge(position.y, area, state.metrics.line_height);
        (rows != 0).then_some((pane, rows))
    }

    /// Scrolls the pane a selection is being dragged out in towards the pointer held past its
    /// edge at `position`, and takes the selection along. `None` once there is no such drag, and
    /// otherwise whether to repaint.
    fn scroll_drag(&mut self, position: Point<Pixels>) -> Option<bool> {
        let (pane, rows) = self.drag_past_edge(position)?;
        let Self::Attached(attachment) = self else {
            return None;
        };
        let Attachment { panes, writer, .. } = &mut **attachment;
        let state = panes.get_mut(&pane)?;
        // Going on without the rows asked for could leave a hole, which ends a selection.
        if state.scrollback.borrow().is_request_in_flight() {
            return Some(false);
        }
        let (top_row, oldest_row) = {
            let model = state.model.borrow();
            (model.top_row(), model.oldest_row())
        };
        let most = i64::from(viewport_rows(state));
        let before = view_top(state);
        let moved =
            state
                .scrollback
                .borrow_mut()
                .scroll_by(rows.clamp(-most, most), top_row, oldest_row);
        drive_fetch(state, writer);
        let cell = cell_for_captured_event(state, position);
        let extended = (state.pointer_capture.moved(cell) || view_top(state) != before)
            && extend_selection(state, cell);
        drive_reaches(attachment);
        Some(moved || extended)
    }

    /// The pointer moving, or its button coming up when `is_held` is false, while a border is
    /// held. `None` if none is, and otherwise whether to repaint.
    fn drag_divider(&mut self, position: Point<Pixels>, is_held: bool) -> Option<bool> {
        let Self::Attached(attachment) = self else {
            return None;
        };
        let mut drag = attachment.drag.filter(|drag| drag.is_held)?;
        let moved = drag.follow(
            &attachment.layout,
            &layout::dividers(&attachment.layout, attachment.content.get()),
            tab_cells(attachment),
            smallest_pane(attachment),
            position,
        );
        drag.is_held = is_held;
        attachment.drag = Some(drag);
        if moved || !is_held {
            drive_drag(attachment);
        }
        Some(moved || !is_held)
    }

    /// The border held, if one is.
    fn held_divider(&self) -> Option<Divider> {
        match self {
            Self::Attached(attachment) => attachment
                .drag
                .filter(|drag| drag.is_held)
                .map(|drag| drag.divider),
            Self::Connecting | Self::Disconnected(_) => None,
        }
    }

    /// Asks for `tab` to be current, for a click or a key. The shown one is asked for too: a
    /// switch away from it may be on its way. Nothing changes here until the server says so.
    fn focus_tab(&mut self, tab: steg_sdk::TabId) {
        let Self::Attached(attachment) = self else {
            return;
        };
        if !may_act_on_tabs(attachment) {
            return;
        }
        let target = tab_target(attachment.session_id, tab);
        let params = Map::from_iter([("target".to_owned(), Value::String(target))]);
        let tag = send_call(attachment, "tab.focus", params);
        attachment.asked_tab = Some((tag, tab));
        start_hold(attachment, tag, Wanted::Tab(tab));
    }

    /// Asks for `session` to be shown, for a click or a key: what is typed from here on is for
    /// it. It is shown once a cycle has read it whole. Asking for the one already shown turns
    /// back from another that is on its way, and nothing else.
    ///
    /// Unlike a tab's, this waits for no event, so it holds whatever `watching` says.
    fn show_session(&mut self, session: steg_sdk::SessionId) {
        let Self::Attached(attachment) = self else {
            return;
        };
        if session == wanted_session(attachment) {
            return;
        }
        attachment.asked_session = Some(session);
        attachment.asked_tab = None;
        attachment.consecutive_uncommitted_cycles = 0;
        // No call is sent, but the hold has its place among those that are.
        let tag = next_tag(attachment);
        start_hold(attachment, tag, Wanted::Session(session));
        // A cycle under way for another session starts one for this when it ends.
        if matches!(attachment.reconciliation, Reconciliation::Idle) {
            self.begin_reconciliation_cycle();
        }
    }

    /// Does what a key asked of the sessions, from the one last asked for. A held key does it
    /// once.
    fn act_on_sessions(&mut self, action: SessionAction, is_held: bool) {
        let Self::Attached(attachment) = self else {
            return;
        };
        if is_held || attachment.palette.is_some() {
            return;
        }
        attachment.find = None;
        let from = wanted_session(attachment);
        if let Some(session) = sessions::chosen(&attachment.sessions, from, action) {
            self.show_session(session);
        }
    }

    /// Asks for a new tab running the login shell. The server makes it current, and the window
    /// follows it there.
    fn new_tab(&mut self) {
        let Self::Attached(attachment) = self else {
            return;
        };
        if attachment.palette.is_some() {
            return;
        }
        attachment.find = None;
        if !may_act_on_tabs(attachment) {
            return;
        }
        let params = session_params(attachment.session_id);
        let tag = send_call(attachment, "tab.new", params);
        if attachment.watching {
            attachment.undrawn_pane = Some(tag);
        }
        start_hold(attachment, tag, Wanted::NewTab);
    }

    /// Asks for a new session running the login shell: what is typed from here on is for it. It
    /// is shown once the server has said which it is. Another one on its way is given up.
    /// Nothing while one is being made, so that no two are given one name.
    fn new_session(&mut self) {
        let Self::Attached(attachment) = self else {
            return;
        };
        if attachment.palette.is_some() {
            return;
        }
        attachment.find = None;
        if attachment.new_session.is_some() {
            return;
        }
        let label = sessions::new_label(&attachment.sessions);
        let params = Map::from_iter([("label".to_owned(), Value::String(label))]);
        let tag = send_call(attachment, "session.new", params);
        attachment.new_session = Some(NewSession::Asked(tag));
        // A cycle under way for it starts over for the one shown.
        attachment.asked_session = None;
        start_hold(attachment, tag, Wanted::NewSession);
    }

    /// Asks for `tab` to be closed, never by force: the server refuses while a program is
    /// running in it, and the person is then asked.
    fn close_tab(&mut self, tab: steg_sdk::TabId) {
        let Self::Attached(attachment) = self else {
            return;
        };
        if !may_act_on_tabs(attachment) {
            return;
        }
        let record = attachment.tabs.iter().find(|record| record.id == tab);
        let name =
            record.map(|record| tabs::title(record, attachment.records.get(&record.current_pane)));
        let closing = Closing {
            target: Target::Tab {
                session: attachment.session_id,
                tab,
            },
            name: name.unwrap_or_default(),
        };
        send_close(attachment, closing);
    }

    /// Closes the tab that is shown, as its own close button does. Nothing while another is on its
    /// way, as for a pane: it is not the one meant.
    fn close_shown_tab(&mut self) {
        let Self::Attached(attachment) = self else {
            return;
        };
        if attachment.palette.is_some() {
            return;
        }
        attachment.find = None;
        if attachment.hold.is_none() {
            let shown = attachment.tab_id;
            self.close_tab(shown);
        }
    }

    /// Does what a key asked of the tabs. A held key does it once.
    fn act_on_tabs(&mut self, action: TabAction, is_held: bool) {
        let Self::Attached(attachment) = self else {
            return;
        };
        if is_held || attachment.palette.is_some() {
            return;
        }
        attachment.find = None;
        // From where the keys before this one lead, which may not be shown yet.
        let from = attachment.asked_tab.map_or_else(
            || match &attachment.reconciliation {
                Reconciliation::AwaitingTabs { current, .. } => *current,
                Reconciliation::AwaitingAttaches { fresh, .. } => fresh.id,
                Reconciliation::Idle | Reconciliation::AwaitingSessions { .. } => attachment.tab_id,
            },
            |(_, tab)| tab,
        );
        if let Some(tab) = tabs::chosen(&attachment.tabs, from, action) {
            self.focus_tab(tab);
        }
    }

    /// Whether programs may copy, as the server said.
    fn program_clipboard(&self) -> Option<ClipboardSetting> {
        match self {
            Self::Attached(attachment) => attachment.program_clipboard,
            Self::Connecting | Self::Disconnected(_) => None,
        }
    }

    /// Takes the `program-clipboard` setting from `event`, if it is about that. Returns whether it
    /// was.
    fn follow_program_clipboard(&mut self, event: &ClientEvent) -> bool {
        if let Self::Attached(attachment) = self
            && let ClientEvent::Tree(event) = event
            && let Some(value) = ClipboardSetting::told_by(event)
        {
            attachment.program_clipboard = value;
            return true;
        }
        false
    }

    /// What Option with a printable key does: the server's, or the default with no server.
    fn option_key(&self) -> OptionKey {
        match self {
            Self::Attached(attachment) => attachment.option_key,
            Self::Connecting | Self::Disconnected(_) => OptionKey::default(),
        }
    }

    /// Takes the `option-key` setting from `event`, if it is about that.
    fn follow_option_key(&mut self, event: &ClientEvent) {
        if let Self::Attached(attachment) = self
            && let ClientEvent::Tree(event) = event
            && let Some(option_key) = OptionKey::told_by(event)
        {
            attachment.option_key = option_key;
        }
    }

    /// Takes the `scrollback-lines` setting from `event`, if it is about that, or from the reply
    /// to what was asked, as a server that sends no event leaves nothing else. Returns whether
    /// it did.
    fn follow_scrollback(&mut self, event: &ClientEvent) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        let told = match event {
            ClientEvent::Tree(event) => {
                let told = scrollback_setting::told_by(event);
                // The last of the requests may be older than this.
                if told.is_some() {
                    attachment.scrollback_sent.clear();
                }
                told
            }
            ClientEvent::CallReply { tag, result } => {
                let sent = attachment.scrollback_sent.remove(tag);
                sent.filter(|_| result.is_ok())
            }
            ClientEvent::Update { .. }
            | ClientEvent::Ended { .. }
            | ClientEvent::Attached { .. }
            | ClientEvent::Detached { .. }
            | ClientEvent::Page { .. }
            | ClientEvent::Disconnected => None,
        };
        let Some(lines) = told else {
            return false;
        };
        attachment.scrollback_lines = Some(lines);
        if let Some(palette) = &mut attachment.palette {
            palette.set_scrollback(Some(lines));
        }
        true
    }

    /// Takes the `bar-position` setting from `event`, if it is about that.
    fn follow_bar_position(&mut self, event: &ClientEvent) {
        if let Self::Attached(attachment) = self
            && let ClientEvent::Tree(event) = event
            && let Some(position) = BarPosition::told_by(event)
        {
            attachment.bar_position = Some(position);
            if let Some(palette) = &mut attachment.palette {
                palette.set_bar(Some(position));
            }
        }
    }

    /// Whether the server has the setting that moves the bar, so that a button does.
    fn can_move_bar(&self) -> bool {
        matches!(self, Self::Attached(attachment) if attachment.bar_position.is_some())
    }

    /// Asks the server to move the bar of every window to `position`. The bar moves when the
    /// server says so, and not before.
    fn move_bar(&mut self, position: BarPosition) {
        let Self::Attached(attachment) = self else {
            return;
        };
        if attachment.bar_position.is_none() {
            return;
        }
        let params = Map::from_iter([
            ("target".to_owned(), serde_json::json!(bar_setting::NAME)),
            ("value".to_owned(), serde_json::json!(position.to_wire())),
        ]);
        send_call(attachment, "setting.set", params);
    }

    /// A key typed for the current pane's program. True if the key means any bytes at all, even
    /// with no pane to send them to, so the caller keeps it from the input method.
    fn type_key(&mut self, keystroke: &gpui::Keystroke) -> bool {
        if self.palette().is_some() || self.find().is_some() {
            return true;
        }
        let option_key = self.option_key();
        if let Some(hold) = self.hold_mut() {
            // The pane that gets the key is not known yet, so this asks as for the main screen.
            // Of its modes the keyboard protocol changes whether a key means anything (Ctrl-1
            // does only with it), so a key is kept if it means bytes either way. The alternate
            // screen takes away the bytes of one key only: a held Cmd-Backspace that is
            // replayed onto it sends none.
            let means_bytes = [false, true].into_iter().any(|disambiguate_keys| {
                keys::key_to_bytes(
                    &keystroke.key,
                    keystroke.key_char.as_deref(),
                    keystroke.modifiers,
                    false,
                    disambiguate_keys,
                    false,
                    option_key,
                )
                .is_some()
            });
            if means_bytes {
                hold.typed.push(Typed::Key(keystroke.clone()));
            }
            return means_bytes;
        }
        let bytes = if let Some(state) = self.current_pane() {
            key_bytes_for_model(
                &state.model.borrow(),
                &keystroke.key,
                keystroke.key_char.as_deref(),
                keystroke.modifiers,
                option_key,
            )
        } else {
            keys::key_to_bytes(
                &keystroke.key,
                keystroke.key_char.as_deref(),
                keystroke.modifiers,
                false,
                false,
                false,
                option_key,
            )
        };
        let Some(bytes) = bytes else {
            return false;
        };
        self.note_typed(ended::Typed::of(keystroke));
        self.send_to_current_pane(bytes);
        true
    }

    /// Does what a key asked of the current pane, which may have ended: an ended pane can still
    /// be split, closed or left. `is_held` is a key repeating. Returns whether to repaint.
    ///
    /// A move names the pane it goes to, chosen from the layout on screen, rather than a
    /// direction for the server to resolve against a layout that may already be newer: the
    /// keys typed next must go where the server puts the focus.
    fn act(&mut self, action: PaneAction, is_held: bool) -> bool {
        if is_held && !action.repeats() {
            return false;
        }
        let Self::Attached(attachment) = self else {
            return false;
        };
        if attachment.palette.is_some() {
            return false;
        }
        let is_closed = attachment.find.take().is_some();
        let current = current_pane_for_display(attachment);
        self.act_on(current, action) || is_closed
    }

    /// Does what a key that moves the view asked of the current pane, which may have ended.
    /// Nothing is typed and nothing reaches the program. `is_held` is a key repeating, which
    /// waits for the rows asked for, so that none are passed over unseen. Returns whether to
    /// repaint.
    fn move_view(&mut self, action: ScrollAction, is_held: bool) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        if attachment.palette.is_some() || attachment.hold.is_some() {
            return false;
        }
        let is_closed = attachment.find.take().is_some();
        let pane = current_pane_for_display(attachment);
        let Attachment { panes, writer, .. } = &mut **attachment;
        let Some(state) = panes.get_mut(&pane) else {
            return is_closed;
        };
        let (alternate_screen, top_row, oldest_row) = {
            let model = state.model.borrow();
            (
                model.alternate_screen(),
                model.top_row(),
                model.oldest_row(),
            )
        };
        let is_page = matches!(action, ScrollAction::PageUp | ScrollAction::PageDown);
        let is_waiting = is_page && is_held && state.scrollback.borrow().is_request_in_flight();
        if alternate_screen || is_waiting {
            return is_closed;
        }
        let visible_rows = viewport_rows(state);
        let page = i64::from(visible_rows);
        let before = view_top(state);
        let moved = {
            let mut scrollback = state.scrollback.borrow_mut();
            match action {
                ScrollAction::PageUp => scrollback.scroll_by(page, top_row, oldest_row),
                ScrollAction::PageDown => scrollback.scroll_by(-page, top_row, oldest_row),
                ScrollAction::Top => {
                    scrollback.put_at_top(oldest_row, top_row, oldest_row, visible_rows)
                }
                ScrollAction::Bottom => {
                    scrollback.reset();
                    true
                }
            }
        };
        drive_fetch(state, writer);
        follow_view(state, before) || moved || is_closed
    }

    /// Does what a click on a button in a caption asked of that caption's pane, current or
    /// not. The second click of a double click does nothing: the pane now under the pointer
    /// may be another one. Returns whether to repaint.
    fn click_in_caption(&mut self, button: caption::Button, click_count: usize) -> bool {
        if click_count > 1 || self.palette().is_some() {
            return false;
        }
        if let Self::Attached(attachment) = self {
            close_find(attachment);
        }
        self.act_on(button.pane, button.action)
    }

    /// Does what a click on a button beside the find field asked. Each click on the next match
    /// button counts.
    fn click_in_find(&mut self, button: find::Button) {
        match button {
            find::Button::Next => self.step_in_find(true),
            find::Button::Close => {
                if let Self::Attached(attachment) = self {
                    close_find(attachment);
                }
            }
        }
    }

    /// Does what a click in the bar asked. The rest of a double click on a chip or the new
    /// session button does nothing, wherever it lands: the bar has moved by then, and another
    /// session's chip, a tab's close button or the new tab button may be under the pointer. So
    /// too on a tab's close button, which another tab's may take the place of, on the palette's
    /// button, and after a click in the palette. Elsewhere each click counts.
    fn click_in_bar(&mut self, click: tabs::Click, click_count: usize) {
        let Self::Attached(attachment) = self else {
            return;
        };
        if attachment.palette.is_some() {
            return;
        }
        let counts_once = matches!(
            click,
            tabs::Click::Session(_)
                | tabs::Click::NewSession
                | tabs::Click::Close(_)
                | tabs::Click::MoveBar(_)
                | tabs::Click::Palette
                | tabs::Click::EndSession(_)
        );
        if click_count <= 1 {
            attachment.click_spent = counts_once;
        } else if counts_once || attachment.click_spent {
            return;
        }
        close_find(attachment);
        match click {
            tabs::Click::Show(tab) => self.focus_tab(tab),
            tabs::Click::Close(tab) => self.close_tab(tab),
            tabs::Click::New => self.new_tab(),
            tabs::Click::Session(session) => self.show_session(session),
            tabs::Click::NewSession => self.new_session(),
            tabs::Click::MoveBar(position) => self.move_bar(position),
            tabs::Click::Palette => self.open_palette(),
            tabs::Click::EndSession(session) => self.ask_to_end_session(session),
        }
    }

    /// Does `action` to `pane`. Returns whether to repaint.
    fn act_on(&mut self, pane: steg_sdk::PaneId, action: PaneAction) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        if attachment.hold.is_some() || attachment.ended_name.is_some() {
            return false;
        }
        match action {
            PaneAction::Split(_) | PaneAction::Close if attachment.undrawn_pane.is_some() => false,
            PaneAction::Split(direction) if !split_fits(attachment, pane, direction) => false,
            PaneAction::Split(direction) => {
                split_pane(attachment, pane, direction);
                false
            }
            PaneAction::Close => {
                close_pane(attachment, pane);
                false
            }
            PaneAction::Fill => {
                // With no events there would be no telling that the server did it.
                if attachment.watching {
                    fill_pane(attachment, pane);
                }
                false
            }
            PaneAction::MoveBorder(direction) => move_border(attachment, pane, direction),
            PaneAction::Swap(direction) => {
                if let Some(other) = attachment.layout.neighbour(pane, direction) {
                    swap_panes(attachment, pane, other);
                }
                false
            }
            PaneAction::Focus(direction) => {
                let layout = &attachment.layout;
                let Some(next) = layout
                    .neighbour(pane, direction)
                    .or_else(|| layout.far_edge_pane(pane, direction))
                else {
                    return false;
                };
                focus_pane(attachment, next);
                true
            }
        }
    }

    /// Sends `bytes` as input, if attached - a no-op otherwise (there is no writer before
    /// `Phase::Attached`, and nowhere for a keystroke typed before then to go), and also
    /// a no-op once the pane has ended (TASK-1.129, AC #2's "sends no further input") -
    /// covers both the raw key path (`type_key`) and the IME's committed-text path
    /// (`replace_text_in_range`), the two callers that funnel through here. `Writer::
    /// disarm` is what actually guarantees nothing reaches the wire either way; this is
    /// for clarity, not load-bearing on its own. Nothing goes from here while the palette or the
    /// find field is open: its text comes by [`Self::type_text_in_overlay`].
    fn send_typed(&mut self, bytes: Vec<u8>) {
        if self.palette().is_some() || self.find().is_some() {
            return;
        }
        if let Some(hold) = self.hold_mut() {
            hold.typed.push(Typed::Committed(bytes));
            return;
        }
        if !bytes.is_empty() {
            self.note_typed(ended::Typed::Text);
        }
        self.send_to_current_pane(bytes);
    }

    /// Something was typed for the current pane, whether or not its program has ended. The server
    /// sees what is typed to one that runs, and ends its status; of the others it has to be told.
    fn note_typed(&mut self, typed: ended::Typed) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let pane = current_pane_for_display(attachment);
        if let Some(state) = attachment.panes.get(&pane) {
            let is_line = state.ended.is_some() || !state.model.borrow().alternate_screen();
            attachment.lines.typed(pane, typed, is_line);
            if state.ended.is_some() {
                dismiss_status(attachment, pane);
            }
        }
    }

    /// A key was pressed, whatever it is for: the offer to run a program again has to be seen
    /// afresh in every pane. True if there was one to see.
    fn see_offers_afresh(&self) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        let started_over = attachment
            .panes
            .values()
            .filter(|state| state.seen.start_over());
        started_over.count() > 0
    }

    /// Whether the current pane's offer has been on screen long enough at `now` to be taken.
    fn has_seen_offer(&self, now: Instant) -> bool {
        self.current_pane()
            .is_some_and(|state| state.seen.is_long_enough(now))
    }

    /// A Return for the current pane, if its program has ended: `was_seen` is
    /// [`Self::has_seen_offer`] before this key. The one path by which anything is run again.
    /// Returns whether it was one, and so is used up.
    fn press_return(&mut self, event: &KeyDownEvent, is_composing: bool, was_seen: bool) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        if !ended::is_return(&event.keystroke)
            || attachment.hold.is_some()
            || attachment.palette.is_some()
            || attachment.find.is_some()
        {
            return false;
        }
        let pane = current_pane_for_display(attachment);
        let Some(state) = attachment.panes.get(&pane) else {
            return false;
        };
        if state.ended.is_none() {
            return false;
        }
        let top_row = state.model.borrow().top_row();
        let does = ReturnPress {
            modifiers: event.keystroke.modifiers,
            is_held: event.is_held,
            is_composing,
            is_scrolled: view_top(state) != top_row,
            ends_line: attachment.lines.is_open(pane),
            was_seen,
        }
        .does();
        match does {
            // Still held from before the program ended.
            Does::Nothing if event.is_held => {}
            Does::Nothing => dismiss_status(attachment, pane),
            Does::EndLine => self.note_typed(ended::Typed::Return),
            Does::ScrollBack => {
                state.scrollback.borrow_mut().reset();
                self.note_typed(ended::Typed::Return);
            }
            Does::Run => {
                run_again(attachment, pane);
                dismiss_status(attachment, pane);
            }
        }
        true
    }

    /// Sends what was typed for the current pane, whatever has been opened since.
    fn send_to_current_pane(&mut self, bytes: Vec<u8>) {
        if let Some((state, writer)) = self.current_pane_and_writer_mut()
            && state.ended.is_none()
        {
            // R3: "typing a key ... returns the view to the live screen first" - every
            // byte this app ever sends to the program goes through this one function
            // (the IME's committed-text path included), so this is the one place that
            // guarantee needs stating once.
            state.scrollback.borrow_mut().reset();
            writer.send_input(state.stream, bytes);
        }
    }

    /// Pastes `text` into the current pane, which first returns to the live screen (R3). A pane
    /// whose program has ended takes nothing. An open palette or find field takes the first line.
    fn paste(&mut self, text: Option<&str>) {
        if let Some(palette) = self.palette_mut() {
            palette.paste(text.unwrap_or_default());
            return;
        }
        if self.change_find(|find| find.paste(text.unwrap_or_default())) {
            return;
        }
        if let Some(hold) = self.hold_mut() {
            hold.typed
                .extend(text.map(|text| Typed::Paste(text.to_owned())));
            return;
        }
        if let Some((state, writer)) = self.current_pane_and_writer_mut()
            && state.ended.is_none()
        {
            state.scrollback.borrow_mut().reset();
            send_pasted_text_for_model(writer, state.stream, &state.model.borrow(), text);
        }
        if text.is_some_and(|text| !text.is_empty()) {
            self.note_typed(ended::Typed::Text);
        }
    }

    /// The text Cmd-C copies, if any. The selection may be in a pane that has ended.
    fn text_to_copy(&self) -> Option<String> {
        if let Self::Attached(attachment) = self
            && (attachment.hold.is_some() || attachment.palette.is_some())
        {
            return None;
        }
        self.current_pane().and_then(text_to_copy)
    }

    fn hold_mut(&mut self) -> Option<&mut Hold> {
        match self {
            Self::Attached(attachment) => attachment.hold.as_mut(),
            Self::Connecting | Self::Disconnected(_) => None,
        }
    }

    fn typing_target(&self) -> TypingTarget {
        let Self::Attached(attachment) = self else {
            return TypingTarget {
                rename: false,
                tab: None,
                session: None,
                hold: None,
                palette: false,
                find: false,
            };
        };
        let (tab, session) = match attachment.hold.as_ref().map(|hold| hold.wanted) {
            None if attachment.ended_name.is_some() => (None, None),
            None => (Some(attachment.tab_id), Some(attachment.session_id)),
            Some(Wanted::NewTab | Wanted::NewSession) => (None, None),
            Some(Wanted::Tab(tab) | Wanted::Pane { tab, .. }) => (Some(tab), None),
            Some(Wanted::Session(session)) => (None, Some(session)),
        };
        TypingTarget {
            rename: false,
            tab,
            session,
            hold: attachment.hold.as_ref().map(|hold| hold.tag),
            palette: attachment.palette.is_some(),
            find: attachment.find.is_some(),
        }
    }

    fn find(&self) -> Option<&Find> {
        match self {
            Self::Attached(attachment) => attachment.find.as_ref(),
            Self::Connecting | Self::Disconnected(_) => None,
        }
    }

    fn find_mut(&mut self) -> Option<&mut Find> {
        match self {
            Self::Attached(attachment) => attachment.find.as_mut(),
            Self::Connecting | Self::Disconnected(_) => None,
        }
    }

    /// Opens the find field, or empties it if it is open: from here on everything typed is the
    /// field's, whatever the server has yet to answer. Nothing happens with no pane there or on
    /// its way, or once the connection is lost.
    fn open_find(&mut self) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let has_pane = attachment.ended_name.is_none() || attachment.hold.is_some();
        if attachment.palette.is_some() || attachment.session_ended || !has_pane {
            return;
        }
        if attachment.find.is_none() {
            attachment.find = Some(Find::new());
            spend_key(attachment);
        }
        self.change_find(Find::clear);
    }

    /// Does `change` to the find field, and asks for what it then wants. False if it is closed.
    fn change_find(&mut self, change: impl FnOnce(&mut Find)) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        let Some(find) = &mut attachment.find else {
            return false;
        };
        change(find);
        self.follow_find();
        true
    }

    /// Does what a key means to the open find field, but for steg's shortcuts, which are the
    /// caller's to do. `is_held` is a key repeating: a search that failed is not tried again by one.
    fn press_find_key(&mut self, key: &find::Key, is_held: bool) {
        match key {
            find::Key::Text(text) => {
                self.change_find(|find| find.insert(text));
            }
            find::Key::Backspace => {
                self.change_find(Find::backspace);
            }
            find::Key::Step { is_down } => {
                if !(is_held && self.find().is_some_and(Find::has_failed)) {
                    self.step_in_find(*is_down);
                }
            }
            find::Key::Close => {
                if let Self::Attached(attachment) = self {
                    close_find(attachment);
                }
            }
            find::Key::Shortcut(_)
            | find::Key::EndComposition
            | find::Key::ForInputMethod
            | find::Key::Nothing => {}
        }
    }

    fn step_in_find(&mut self, is_down: bool) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let to = attachment.find.as_mut().and_then(|find| find.step(is_down));
        if let Some(found) = to {
            go_to_match(attachment, &found);
        }
        self.follow_find();
    }

    /// Keeps the find field in the current pane, whatever has just changed, and asks for the next
    /// part of the search. While another pane is on its way it is in none, and asks nothing: when
    /// that is shown, or cannot be, the field is in the one there then, with what was typed. With no
    /// session open it closes. Called after everything that can change any of that, so no change
    /// has to remember to.
    fn follow_find(&mut self) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let Some(find) = &mut attachment.find else {
            return;
        };
        if attachment.hold.is_some() {
            find.leave();
            return;
        }
        if attachment.ended_name.is_some() || attachment.session_ended {
            close_find(attachment);
            return;
        }
        let pane =
            resolve_current_pane(attachment.unanswered_focus_request, attachment.current_pane);
        let Some(state) = attachment.panes.get(&pane) else {
            find.leave();
            return;
        };
        find.enter(pane, find_view(state));
        ask_for_matches(attachment, pane);
    }

    /// The answer to a `pane.find`, if `tag` is one.
    fn handle_find_reply(
        &mut self,
        tag: CallTag,
        result: &Result<Value, steg_sdk::ApiError>,
    ) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        if attachment.find_call.take_if(|sent| *sent == tag).is_none() {
            return false;
        }
        let answer = match result {
            Ok(value) => serde_json::from_value(value.clone()).map_err(|_| None),
            Err(error) => Err(Some(error.code)),
        };
        let to = attachment
            .find
            .as_mut()
            .and_then(|find| find.answered(tag, answer));
        if let Some(found) = to {
            go_to_match(attachment, &found);
        }
        true
    }

    /// Folds one screen update into the pane it is for. False if that is not shown.
    fn handle_update(&mut self, stream: u32, update: steg_sdk::ScreenUpdate) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        if attachment.detaching.contains(&stream) {
            return false;
        }
        let Some(state) = resolve_stream(&attachment.streams, &mut attachment.panes, stream) else {
            eprintln!("unexpected Update for unregistered stream {stream}");
            return false;
        };
        apply_update(state, update);
        // A screen update is one of the events that can change `fetch_decision`'s own answer (an
        // epoch change, `oldest_row` advancing past the anchor), so it is re-driven here too, not
        // only after a scroll.
        drive_fetch(state, &mut attachment.writer);
        if let Some(find) = &mut attachment.find
            && find.pane().is_some()
            && find.pane() == attachment.streams.get(&stream).copied()
        {
            find.screen_changed(find_view(state));
        }
        drive_reaches(attachment);
        self.follow_find();
        true
    }

    fn palette(&self) -> Option<&Palette> {
        match self {
            Self::Attached(attachment) => attachment.palette.as_ref(),
            Self::Connecting | Self::Disconnected(_) => None,
        }
    }

    fn palette_mut(&mut self) -> Option<&mut Palette> {
        match self {
            Self::Attached(attachment) => attachment.palette.as_mut(),
            Self::Connecting | Self::Disconnected(_) => None,
        }
    }

    /// Opens the palette, and asks the server for what it lists without waiting for it: from here
    /// on everything typed and clicked is the palette's. A button or a border still held is let
    /// go. Nothing happens once the connection is lost, as there is then nowhere to go.
    fn open_palette(&mut self) {
        self.open_palette_at(|_| {});
    }

    /// Asks whether to end the open session, for "Session: End". Nothing while none is open or
    /// another is on its way.
    fn ask_to_end_open_session(&mut self) {
        let Self::Attached(attachment) = self else {
            return;
        };
        if may_act_on_tabs(attachment) {
            let session = attachment.session_id;
            self.ask_to_end_session(session);
        }
    }

    /// Asks whether to end `session`, open or not, whatever is running in it, and reads what that
    /// is behind the question.
    fn ask_to_end_session(&mut self, session: steg_sdk::SessionId) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let record = attachment.sessions.iter().find(|open| open.id == session);
        let closing = Closing {
            target: Target::Session(session),
            name: record.map(sessions::name).unwrap_or_default(),
        };
        let found = Found::Session(Reading::new(session));
        self.open_palette_at(|palette| palette.ask(closing, found));
    }

    /// Asks which colour the open session is to have. Nothing while none is open or another is on
    /// its way.
    fn ask_session_colour(&mut self) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let session = attachment.session_id;
        let record = attachment.sessions.iter().find(|open| open.id == session);
        let Some(colour) = record.map(|record| record.colour) else {
            return;
        };
        if !may_act_on_tabs(attachment) {
            return;
        }
        self.open_palette_at(|palette| palette.ask_colour(session, colour));
    }

    /// Asks what the theme is to be. It needs no open session.
    fn ask_theme(&mut self) {
        self.open_palette_at(Palette::ask_theme);
    }

    /// Asks how many lines of history a new pane is to keep. It needs no open session.
    fn ask_scrollback(&mut self) {
        self.open_palette_at(Palette::ask_scrollback);
    }

    /// Opens the palette at the step for the terminal theme of windows in `appearance`, and asks
    /// the server which themes there are. It needs no open session.
    fn ask_terminal_theme(&mut self, appearance: Appearance) {
        self.open_palette_at(|palette| palette.ask_terminal_theme(appearance));
        let Self::Attached(attachment) = self else {
            return;
        };
        if attachment
            .palette
            .as_ref()
            .is_some_and(Palette::wants_themes)
        {
            let tag = send_call(attachment, "theme.list", Map::new());
            if let Some(palette) = &mut attachment.palette {
                palette.themes_asked(tag);
            }
        }
    }

    /// Opens the palette at the step for a setting's value.
    fn ask_setting(&mut self, choices: &'static palette::Choices) {
        self.open_palette_at(|palette| palette.ask_setting(choices));
    }

    /// Opens the palette once `ask` has made it ask something, if it does.
    fn open_palette_at(&mut self, ask: impl FnOnce(&mut Palette)) {
        let Self::Attached(attachment) = self else {
            return;
        };
        if attachment.palette.is_some() || attachment.session_ended {
            return;
        }
        attachment.find = None;
        let_go(attachment);
        let current = attachment
            .ended_name
            .is_none()
            .then(|| current_pane_for_display(attachment));
        let mut palette = Palette::new(
            attachment.sessions.clone(),
            attachment.recent.clone(),
            current,
            attachment.home.clone(),
        );
        palette.set_filled(drawn_fill(attachment).is_some());
        palette.set_bar(attachment.bar_position);
        palette.set_scrollback(attachment.scrollback_lines);
        ask(&mut palette);
        attachment.palette = Some(palette);
        spend_key(attachment);
        send_palette_questions(attachment);
    }

    fn close_palette(&mut self) {
        if let Self::Attached(attachment) = self
            && attachment.palette.take().is_some()
        {
            spend_key(attachment);
        }
    }

    /// Does what a key means to the open palette. Cmd-V's text comes by [`Self::paste`]. Returns
    /// the action chosen, if one was, for the caller to do.
    fn press_palette_key(&mut self, key: palette::Key) -> Option<Action> {
        let palette = self.palette_mut()?;
        match key {
            palette::Key::Text(text) => palette.insert(&text),
            palette::Key::Backspace => palette.backspace(),
            palette::Key::Up => palette.step(false),
            palette::Key::Down => palette.step(true),
            palette::Key::Clear => palette.list(palette::Mode::GoTo),
            palette::Key::Actions => palette.list(palette::Mode::Actions),
            palette::Key::Settings => palette.list_settings(),
            palette::Key::Close => self.close_palette(),
            palette::Key::Choose => {
                let choice = palette.chosen()?;
                return self.choose(choice);
            }
            palette::Key::Paste
            | palette::Key::EndComposition
            | palette::Key::ForInputMethod
            | palette::Key::Nothing => {}
        }
        // From a question to a list, which has then to be read.
        if let Self::Attached(attachment) = self {
            send_palette_questions(attachment);
        }
        None
    }

    /// Lists what the mode chosen does, or closes the palette and goes to the pane chosen in it,
    /// does as was answered, or returns the action chosen. What is no longer listed does nothing.
    fn choose(&mut self, choice: palette::Choice) -> Option<Action> {
        if !self.palette()?.lists(choice) {
            return None;
        }
        match choice {
            palette::Choice::Answer(palette::Answer::Keep) => {
                self.close_palette();
                None
            }
            palette::Choice::Answer(palette::Answer::CloseAnyway) => {
                let confirmed = self.palette_mut()?.confirm();
                self.close_palette();
                if let Self::Attached(attachment) = self
                    && let Some((closing, is_forced)) = confirmed
                {
                    if is_forced {
                        send_forced_close(attachment, closing.target);
                    } else {
                        send_close(attachment, closing);
                    }
                }
                None
            }
            palette::Choice::Pane(pane) => {
                let listing = self.palette()?.listing();
                let row = listing.rows().find(|row| row.pane == pane)?;
                self.go_to(row);
                None
            }
            palette::Choice::Action(action) => {
                self.close_palette();
                Some(action)
            }
            palette::Choice::Mode(mode) => {
                self.palette_mut()?.list(mode);
                None
            }
            palette::Choice::Colour(colour) => {
                self.send_colour(colour);
                None
            }
            palette::Choice::Theme(setting) => {
                self.send_theme(setting);
                None
            }
            palette::Choice::Scrollback(lines) => {
                self.send_scrollback(lines);
                None
            }
            palette::Choice::Value(value) => {
                self.send_setting(value);
                None
            }
            palette::Choice::TerminalTheme(place) => {
                self.send_terminal_theme(place);
                None
            }
        }
    }

    /// Asks the server to give the session the palette asks about `colour`. The palette closes when
    /// that is done.
    fn send_colour(&mut self, colour: steg_sdk::Colour) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let asked_about = attachment.palette.as_ref();
        let Some(session) = asked_about.and_then(Palette::session_to_colour) else {
            return;
        };
        let mut params = session_params(session);
        params.insert("colour".to_owned(), serde_json::json!(colour));
        let tag = send_call(attachment, "session.set", params);
        if let Some(palette) = &mut attachment.palette {
            palette.choice_sent(tag);
        }
    }

    /// Asks the server to make `setting` the theme of every window. The palette closes when that is
    /// done.
    fn send_theme(&mut self, setting: ThemeSetting) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let params = Map::from_iter([
            ("target".to_owned(), serde_json::json!(theme_setting::NAME)),
            ("value".to_owned(), serde_json::json!(setting.to_wire())),
        ]);
        let tag = send_call(attachment, "setting.set", params);
        attachment.themes_sent.insert(tag, setting);
        if let Some(palette) = &mut attachment.palette {
            palette.choice_sent(tag);
        }
    }

    /// Asks the server to have new panes keep `lines` of history. The palette closes when that
    /// is done.
    fn send_scrollback(&mut self, lines: usize) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let params = Map::from_iter([
            (
                "target".to_owned(),
                serde_json::json!(scrollback_setting::NAME),
            ),
            ("value".to_owned(), serde_json::json!(lines.to_string())),
        ]);
        let tag = send_call(attachment, "setting.set", params);
        attachment.scrollback_sent.insert(tag, lines);
        if let Some(palette) = &mut attachment.palette {
            palette.choice_sent(tag);
        }
    }

    /// Asks the server to choose the theme listed at `place`. The palette closes when that is
    /// done, and the server's event says that it is chosen.
    fn send_terminal_theme(&mut self, place: usize) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let asked_about = attachment.palette.as_ref();
        let Some((setting, name)) = asked_about.and_then(|palette| palette.terminal_theme(place))
        else {
            return;
        };
        let params = Map::from_iter([
            ("target".to_owned(), serde_json::json!(setting)),
            ("value".to_owned(), serde_json::json!(name)),
        ]);
        let tag = send_call(attachment, "setting.set", params);
        if let Some(palette) = &mut attachment.palette {
            palette.choice_sent(tag);
        }
    }

    /// Asks the server to give the setting the palette asks about `value`. The palette closes
    /// when that is done, and the server's event says what it is now.
    fn send_setting(&mut self, value: &str) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let asked_about = attachment.palette.as_ref();
        let Some(name) = asked_about.and_then(Palette::setting_to_set) else {
            return;
        };
        let params = Map::from_iter([
            ("target".to_owned(), serde_json::json!(name)),
            ("value".to_owned(), serde_json::json!(value)),
        ]);
        let tag = send_call(attachment, "setting.set", params);
        if let Some(palette) = &mut attachment.palette {
            palette.choice_sent(tag);
        }
    }

    /// What `event`, which the window has just heard, says the theme setting is now. The requests
    /// not answered yet no longer say: the last of them may be older than this.
    fn theme_told_by(&mut self, event: &ClientEvent) -> Option<ThemeSetting> {
        let Self::Attached(attachment) = self else {
            return None;
        };
        match event {
            ClientEvent::Tree(event) => {
                let told = ThemeSetting::told_by(event)?;
                attachment.themes_sent.clear();
                Some(told)
            }
            // A server that sends no event for it.
            ClientEvent::CallReply { tag, result } => {
                let sent = attachment.themes_sent.remove(tag)?;
                result.is_ok().then_some(sent)
            }
            ClientEvent::Update { .. }
            | ClientEvent::Ended { .. }
            | ClientEvent::Attached { .. }
            | ClientEvent::Detached { .. }
            | ClientEvent::Page { .. }
            | ClientEvent::Disconnected => None,
        }
    }

    /// Gives `themes` what `event` says of them, and asks for the colours it needs. True if
    /// what is drawn changed at once.
    fn follow_terminal_themes(
        &mut self,
        event: &steg_sdk::TreeEvent,
        themes: &mut TerminalThemes,
    ) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        themes.told_by(event, |name| {
            let params = Map::from_iter([("target".to_owned(), serde_json::json!(name))]);
            send_call(attachment, "theme.show", params)
        })
    }

    /// Asks the server for another text size, as a key or a row of the palette asked. It closes
    /// an open find field. `in_force` is the size the window draws at.
    fn change_text_size(&mut self, action: SizeAction, in_force: u16) {
        let Self::Attached(attachment) = self else {
            return;
        };
        if attachment.palette.is_some() {
            return;
        }
        attachment.find = None;
        let Attachment {
            size_calls,
            writer,
            next_call_tag,
            ..
        } = &mut **attachment;
        size_calls.press(action, in_force, |call| {
            send_size_call(writer, next_call_tag, call)
        });
    }

    /// Follows `event` for what has been asked about the text size, once `font` has taken what
    /// an event says. A reply no event has told of is taken into `font`: true if it was.
    fn follow_text_size(&mut self, event: &ClientEvent, font: &mut TerminalFont) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        let Attachment {
            size_calls,
            writer,
            next_call_tag,
            ..
        } = &mut **attachment;
        match event {
            ClientEvent::Tree(steg_sdk::TreeEvent::SettingChanged { name, .. })
                if name == font_setting::FONT_SIZE =>
            {
                size_calls.heard();
                false
            }
            ClientEvent::CallReply { tag, result } => {
                let told = size_calls.answered(*tag, result, font.size(), |call| {
                    send_size_call(writer, next_call_tag, call)
                });
                if let Some(size) = told {
                    font.set_size(size);
                }
                told.is_some()
            }
            ClientEvent::Tree(_)
            | ClientEvent::Update { .. }
            | ClientEvent::Ended { .. }
            | ClientEvent::Attached { .. }
            | ClientEvent::Detached { .. }
            | ClientEvent::Page { .. }
            | ClientEvent::Disconnected => false,
        }
    }

    /// Text from an input method, if the palette or the find field is open. False if neither is.
    fn type_text_in_overlay(&mut self, text: &str) -> bool {
        let Some(palette) = self.palette_mut() else {
            return self.change_find(|find| find.insert(text));
        };
        palette.insert(text);
        true
    }

    /// Does what a click over the window did while the palette is open: a row is chosen, and one
    /// outside the box closes it. The rest of a double click does nothing, here or behind it.
    /// Returns the action chosen, if one was, for the caller to do.
    fn click_in_palette(&mut self, click: palette::Click, click_count: usize) -> Option<Action> {
        let Self::Attached(attachment) = self else {
            return None;
        };
        if attachment.palette.is_none() || click_count > 1 {
            return None;
        }
        attachment.click_spent = true;
        match click {
            palette::Click::Outside => {
                self.close_palette();
                None
            }
            palette::Click::Row(choice) => self.choose(choice),
        }
    }

    /// Closes the palette and shows the pane of `row`. The one the window is in is there already,
    /// and one beside it is only given the focus. Any other is made current by the server, and the
    /// window then reads the session it is in for itself, so this waits for no event. What is
    /// typed from here on is for that pane, and goes nowhere if it cannot be shown.
    fn go_to(&mut self, row: &palette::Row) {
        self.close_palette();
        let Self::Attached(attachment) = self else {
            return;
        };
        let is_at_rest = attachment.ended_name.is_none()
            && attachment.hold.is_none()
            && attachment.asked_session.is_none()
            && attachment.asked_tab.is_none()
            // What is under way may yet show another tab, or a new pane.
            && attachment.undrawn_pane.is_none()
            && matches!(attachment.reconciliation, Reconciliation::Idle);
        if is_at_rest && attachment.layout.leaves().contains(&row.pane) {
            if row.pane != current_pane_for_display(attachment) {
                focus_pane(attachment, row.pane);
            }
            return;
        }
        let target = format!("{}.{}", tab_target(row.session, row.tab), row.pane);
        let params = Map::from_iter([("target".to_owned(), Value::String(target))]);
        let tag = send_call(attachment, "pane.focus", params);
        attachment.asked_session = Some(row.session);
        attachment.asked_tab = None;
        attachment.consecutive_uncommitted_cycles = 0;
        let wanted = Wanted::Pane {
            tab: row.tab,
            pane: row.pane,
        };
        start_hold(attachment, tag, wanted);
        if on_qualifying_event(
            &attachment.reconciliation,
            &mut attachment.reconciliation_pending,
        ) {
            self.begin_reconciliation_cycle();
        }
    }

    /// A key going down, before anything else is done with it. True if it only repeats one that
    /// opened or closed the palette or the find field, or was down as that happened: it is then nobody's.
    fn is_spent(&mut self, keystroke: &gpui::Keystroke, is_held: bool) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        let is_repeated = |spent: &SpentKey| spent.is_repeated_by(keystroke, is_held);
        if attachment.spent_key.as_ref().is_some_and(is_repeated) {
            return true;
        }
        attachment.spent_key = None;
        attachment.key_down = (!keystroke.modifiers.platform).then(|| keystroke.key.clone());
        false
    }

    /// The key going down now came before what the palette asks could be seen. It does nothing
    /// for as long as it is held.
    fn ignore_key(&mut self) {
        if let Self::Attached(attachment) = self {
            spend_key(attachment);
        }
    }

    fn key_let_go(&mut self, key: &str) {
        let Self::Attached(attachment) = self else {
            return;
        };
        attachment.key_down.take_if(|down| down == key);
        if let Some(spent) = &mut attachment.spent_key {
            spent.down.take_if(|down| down == key);
        }
    }

    /// Does `act`, and queues whatever it sends as one entry. For what sends something for each
    /// pane of a tab, however many there are ([`Writer::gather`]).
    fn sending_together<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        if let Self::Attached(attachment) = self {
            attachment.writer.gather();
        }
        let done = act(self);
        if let Self::Attached(attachment) = self {
            attachment.writer.send_gathered();
        }
        done
    }
}

/// How long find leaves a pane alone between two passes over its new output (`a-window-to-work-in`
/// plan, Step 36).
const FIND_REST: Duration = Duration::from_millis(100);

/// The session a re-read reads: the one asked for, else the one shown.
fn wanted_session(attachment: &Attachment) -> steg_sdk::SessionId {
    attachment.asked_session.unwrap_or(attachment.session_id)
}

/// Whether another session is to take the place of the one shown, so that nothing may act on this
/// one's tabs.
fn is_session_on_its_way(attachment: &Attachment) -> bool {
    attachment.asked_session.is_some()
        || attachment
            .hold
            .as_ref()
            .is_some_and(|hold| hold.wanted == Wanted::NewSession)
}

/// Whether a click or a key may act on the tabs of the session shown.
fn may_act_on_tabs(attachment: &Attachment) -> bool {
    attachment.ended_name.is_none() && !is_session_on_its_way(attachment)
}

/// Holds what is typed from here on for what the request `tag` asked for, in place of any earlier
/// hold. A button or a border still held is let go. With no events no re-read would follow a
/// request for a tab, and so nothing would end a hold: none is started. A session's re-read is
/// the window's own.
fn start_hold(attachment: &mut Attachment, tag: CallTag, wanted: Wanted) {
    if !attachment.watching && matches!(wanted, Wanted::NewTab | Wanted::Tab(_)) {
        return;
    }
    let_go(attachment);
    attachment.hold = Some(Hold {
        tag,
        wanted,
        typed: Vec::new(),
    });
}

/// Lets go of a button held in a pane and of a border being dragged, as if both had come up.
fn let_go(attachment: &mut Attachment) {
    for (stream, bytes) in force_release_every_pane(&mut attachment.panes) {
        attachment.writer.send_input(stream, bytes);
    }
    if let Some(drag) = attachment.drag.as_mut().filter(|drag| drag.is_held) {
        drag.is_held = false;
        drive_drag(attachment);
    }
}

/// Whatever key is down now is not typed again by being held.
fn spend_key(attachment: &mut Attachment) {
    attachment.spent_key = Some(SpentKey {
        down: attachment.key_down.clone(),
    });
}

/// Closes the find field, leaving the view where it is. Whatever key is down is not typed into the
/// pane by being held.
fn close_find(attachment: &mut Attachment) {
    if attachment.find.take().is_some() {
        spend_key(attachment);
    }
}

/// What the find field is told of the pane it is in.
fn find_view(state: &AttachedState) -> find::View {
    let top = view_top(state);
    let model = state.model.borrow();
    find::View {
        oldest: model.oldest_row(),
        bottom: steg_sdk::RowId {
            offset: top.offset + u64::from(drawn_rows(state).saturating_sub(1)),
            ..top
        },
        live_top: model.top_row(),
        is_full_screen: model.alternate_screen(),
    }
}

/// Asks for the next part of what the find field searches in `pane`, unless an answer is still
/// awaited.
fn ask_for_matches(attachment: &mut Attachment, pane: steg_sdk::PaneId) {
    if attachment.find_call.is_some() {
        return;
    }
    let Some(question) = attachment.find.as_ref().and_then(Find::next_question) else {
        return;
    };
    let Some(mut params) = params_for_pane(attachment, pane) else {
        return;
    };
    params.insert("text".to_owned(), Value::from(question.text));
    if let Some(before) = question.before {
        params.insert("epoch".to_owned(), Value::from(before.row.epoch));
        params.insert("offset".to_owned(), Value::from(before.row.offset));
        params.insert("column".to_owned(), Value::from(before.column));
    }
    let tag = send_call(attachment, "pane.find", params);
    attachment.find_call = Some(tag);
    if let Some(find) = &mut attachment.find {
        find.asked(tag);
    }
}

/// Brings a match into view in the pane the find field is in, however far back it is.
fn go_to_match(attachment: &mut Attachment, found: &steg_sdk::FindMatch) {
    let pane = attachment.find.as_ref().and_then(Find::pane);
    let Some(state) = pane.and_then(|pane| attachment.panes.get_mut(&pane)) else {
        return;
    };
    let before = view_top(state);
    let (top_row, oldest_row) = {
        let model = state.model.borrow();
        (model.top_row(), model.oldest_row())
    };
    let visible_rows = viewport_rows(state);
    state
        .scrollback
        .borrow_mut()
        .show(found.start.row, top_row, oldest_row, visible_rows);
    follow_view(state, before);
    drive_fetch(state, &mut attachment.writer);
}

/// Moves `pane` to the front of the ones used in this window.
fn used(attachment: &mut Attachment, pane: steg_sdk::PaneId) {
    attachment.recent.retain(|recent| *recent != pane);
    attachment.recent.insert(0, pane);
}

/// The layout the panes are drawn in: the server's, with a border being dragged where the
/// pointer has it.
fn drawn_layout(attachment: &Attachment) -> steg_sdk::Layout {
    attachment
        .drag
        .and_then(|drag| drag.divider.placed_in(&attachment.layout, drag.wanted))
        .unwrap_or_else(|| attachment.layout.clone())
}

/// The fill that is drawn: the server's, only while it names the pane typing goes to (R11). A
/// window that has only part of the news of a change draws the split.
fn drawn_fill(attachment: &Attachment) -> Option<steg_sdk::PaneId> {
    let current = current_pane_for_display(attachment);
    attachment.zoomed.filter(|pane| *pane == current)
}

/// Where each pane on screen is drawn. Nothing typed or pointed goes by any other rectangles.
fn drawn_panes(attachment: &Attachment) -> Vec<(steg_sdk::PaneId, Bounds<Pixels>)> {
    layout::drawn_rectangles(
        &drawn_layout(attachment),
        attachment.content.get(),
        drawn_fill(attachment),
    )
}

/// The borders on screen: none while a pane fills the tab.
fn drawn_dividers(attachment: &Attachment) -> Vec<divider::Place> {
    if drawn_fill(attachment).is_some() {
        return Vec::new();
    }
    layout::dividers(&drawn_layout(attachment), attachment.content.get())
}

/// To be called whenever [`drawn_fill`] may have changed. Before panes go out of sight, what is
/// held in them is let go of and a find field in one is closed; then the sizes are declared.
fn follow_fill(attachment: &mut Attachment) {
    let fill = drawn_fill(attachment);
    if fill == attachment.followed_fill {
        return;
    }
    attachment.followed_fill = fill;
    if let Some(palette) = &mut attachment.palette {
        palette.set_filled(fill.is_some());
    }
    if let Some(filled) = fill {
        let leaves = attachment.layout.leaves();
        let is_hidden = |pane: steg_sdk::PaneId| pane != filled && leaves.contains(&pane);
        if attachment
            .find
            .as_ref()
            .and_then(Find::pane)
            .is_some_and(is_hidden)
        {
            close_find(attachment);
        }
        let_go(attachment);
    }
    declare_drawn_sizes(attachment);
}

/// Whether `pane` can be split on `direction`'s side, by its share of the split. One that is not drawn is
/// left to the server.
fn split_fits(
    attachment: &Attachment,
    pane: steg_sdk::PaneId,
    direction: steg_sdk::Direction,
) -> bool {
    let rects = layout::pane_rectangles(&drawn_layout(attachment), attachment.content.get());
    let drawn = rects.into_iter().find(|(id, _)| *id == pane);
    drawn.is_none_or(|(_, rect)| {
        divider::split_fits(rect.size, direction, smallest_pane(attachment))
    })
}

/// The tab's size in cells, which a border is moved by: what it was told, or, where it was told
/// none, what its panes' sizes add up to.
fn tab_cells(attachment: &Attachment) -> GridSize {
    let told = attachment.declared_tab_size.get();
    if told != size::UNDECLARED {
        return told;
    }
    divider::cells_of_panes(&attachment.layout, &|pane| {
        attachment
            .panes
            .get(&pane)
            .map_or(size::UNDECLARED, |state| {
                let size = state.model.borrow().size();
                GridSize {
                    columns: size.columns(),
                    rows: size.rows(),
                }
            })
    })
}

/// The smallest a pane may be made by a drag or a split, from the size of a cell.
fn smallest_pane(attachment: &Attachment) -> gpui::Size<Pixels> {
    let CellMetrics {
        cell_width,
        line_height,
        ..
    } = attachment.metrics;
    let chrome = caption::around_the_grid();
    divider::smallest_pane(size(
        cell_width * f32::from(size::MIN_COLUMNS) + chrome.width,
        line_height * f32::from(size::MIN_ROWS) + chrome.height,
    ))
}

/// A left press on a divider: the first takes hold of it, the second of a double click makes
/// its two sides equal.
fn take_hold(attachment: &mut Attachment, place: &divider::Place, event: &MouseDownEvent) {
    let mut drag = Drag::begin(place, event.position, attachment.drag);
    if event.click_count >= 2 {
        drag.is_held = false;
        drag.even_out(
            &attachment.layout,
            &layout::dividers(&attachment.layout, attachment.content.get()),
            tab_cells(attachment),
            smallest_pane(attachment),
        );
    }
    attachment.drag = Some(drag);
    drive_drag(attachment);
}

/// Moves a border of `pane` one cell towards `direction`, as a drag of it would. Returns
/// whether it moved: with no border that way, or at the smallest pane, nothing is asked.
fn move_border(
    attachment: &mut Attachment,
    pane: steg_sdk::PaneId,
    direction: steg_sdk::Direction,
) -> bool {
    let Some(divider) = divider::border_to_move(&attachment.layout, pane, direction) else {
        return false;
    };
    let places = layout::dividers(&attachment.layout, attachment.content.get());
    let Some(place) = places.iter().find(|place| place.divider == divider) else {
        return false;
    };
    let mut drag = Drag::unheld(place, attachment.drag);
    let moved = drag.nudge(
        &attachment.layout,
        &places,
        tab_cells(attachment),
        smallest_pane(attachment),
        direction,
    );
    if moved {
        attachment.drag = Some(drag);
        drive_drag(attachment);
    }
    moved
}

/// Does what a drag still owes: gives the panes the sizes they are drawn at, and asks the server
/// to move the border there. Nothing while an earlier request is out, whose answer comes back
/// here, so there is never more than one and the last one is for where the border was left.
/// Returns whether what is drawn may have changed.
fn drive_drag(attachment: &mut Attachment) -> bool {
    let Some(drag) = attachment.drag else {
        return false;
    };
    let next = drag.next(&attachment.layout, tab_cells(attachment));
    match next {
        divider::Next::Wait => return false,
        divider::Next::GiveUp => attachment.drag = None,
        divider::Next::Rest if !drag.is_held => attachment.drag = None,
        divider::Next::Rest | divider::Next::Ask(_) => {}
    }
    declare_drawn_sizes(attachment);
    if let divider::Next::Ask(by) = next {
        let Some(mut params) = params_for_pane(attachment, drag.divider.before) else {
            attachment.drag = None;
            return true;
        };
        let direction = direction_word(drag.divider.direction()).to_owned();
        params.insert("direction".to_owned(), Value::String(direction));
        params.insert("by".to_owned(), Value::from(by));
        let tag = send_call(attachment, "pane.resize", params);
        if let Some(drag) = &mut attachment.drag {
            drag.sent(tag);
        }
    }
    true
}

/// Has every pane draw with `metrics`, and tells the server the sizes that gives.
fn take_metrics(attachment: &mut Attachment, metrics: CellMetrics) {
    for state in attachment.panes.values_mut() {
        state.metrics = metrics.clone();
        // What was shaped is the old font's, and a run's key says neither font nor size.
        state.row_cache = terminal_element::row_cache();
    }
    attachment.metrics = metrics;
    attachment.writer.gather();
    declare_drawn_sizes(attachment);
    attachment.writer.send_gathered();
}

/// Gives every pane, and the tab, the size it is drawn at.
fn declare_drawn_sizes(attachment: &mut Attachment) {
    let rects = layout::sized_rectangles(
        &drawn_layout(attachment),
        attachment.content.get(),
        drawn_fill(attachment),
    );
    declare_sizes_for_layout(
        &rects,
        attachment.content.get(),
        &mut attachment.panes,
        &mut attachment.writer,
        &attachment.tab_target,
        &attachment.declared_tab_size,
        attachment.current_pane,
    );
}

/// Calls `method` with this connection's next tag, which is returned to match the reply by.
fn send_call(attachment: &mut Attachment, method: &str, params: Map<String, Value>) -> CallTag {
    let tag = next_tag(attachment);
    attachment.writer.call(tag, method.to_owned(), params);
    tag
}

fn next_tag(attachment: &Attachment) -> CallTag {
    let tag = attachment.next_call_tag.get();
    attachment.next_call_tag.set(tag + 1);
    tag
}

/// Sends `call` with this connection's next tag, as [`send_call`] does.
fn send_size_call(writer: &mut Writer, next_call_tag: &Cell<CallTag>, call: SizeCall) -> CallTag {
    let tag = next_call_tag.get();
    next_call_tag.set(tag + 1);
    let mut params = Map::from_iter([(
        "target".to_owned(),
        serde_json::json!(font_setting::FONT_SIZE),
    )]);
    let method = match call {
        SizeCall::Set(size) => {
            params.insert("value".to_owned(), serde_json::json!(size.to_string()));
            "setting.set"
        }
        SizeCall::Unset => "setting.unset",
        SizeCall::Show => "setting.show",
    };
    writer.call(tag, method.to_owned(), params);
    tag
}

/// What can be done with an ended pane, or `None` if nothing can: with no server, or once the pane
/// was closed.
fn offer(attachment: &Attachment, state: &AttachedState) -> Option<Offer> {
    let has_exited = matches!(state.ended, Some(steg_sdk::EndReason::ProgramExited { .. }));
    if attachment.session_ended || !has_exited {
        return None;
    }
    Some(match state.run {
        None => Offer::TooOld,
        Some(_) => state.refusal.unwrap_or(Offer::RunAgain),
    })
}

/// Asks for the program of `pane` to be run again, naming the run whose ending is drawn, unless it
/// has been asked already or something else is about to take the pane's place.
fn run_again(attachment: &mut Attachment, pane: steg_sdk::PaneId) {
    let is_asked = attachment.starts.values().any(|(asked, _)| *asked == pane);
    let is_leaving = attachment.undrawn_pane.is_some()
        || attachment.asked_tab.is_some()
        || !may_act_on_tabs(attachment);
    let Some(state) = attachment.panes.get(&pane) else {
        return;
    };
    let can_run = matches!(
        offer(attachment, state),
        Some(Offer::RunAgain | Offer::TryAgain)
    );
    let Some(run) = state.run.filter(|_| can_run && !is_asked && !is_leaving) else {
        return;
    };
    let Some(mut params) = params_for_pane(attachment, pane) else {
        return;
    };
    params.insert("run".to_owned(), Value::from(run));
    let tag = send_call(attachment, "pane.start", params);
    attachment.starts.insert(tag, (pane, run));
}

/// Whether what is drawn of `pane` is a run that has ended, and another has begun since it was
/// attached to. An ended stream never resumes, so the pane is then attached to again.
fn has_run_since(
    reran: &HashMap<steg_sdk::PaneId, CallTag>,
    pane: steg_sdk::PaneId,
    state: &AttachedState,
) -> bool {
    state.ended.is_some() && reran.get(&pane).is_some_and(|reran| *reran > state.asked)
}

/// Notes from an event, before `records` takes it, that a pane's program has been run again. A
/// running status says so only of a pane whose program had ended: a shell gives one for each
/// command. It can come before the end of the run before it does, on that run's own stream.
fn note_rerun(attachment: &mut Attachment, event: &steg_sdk::TreeEvent) {
    match event {
        steg_sdk::TreeEvent::PaneStatusChanged {
            pane,
            status: Some(steg_sdk::Status::Running),
        } => {
            let record = attachment.records.get(pane);
            let is_drawn_ended = attachment
                .panes
                .get(pane)
                .is_some_and(|state| state.ended.is_some());
            if is_drawn_ended || record.is_none_or(|record| record.exit_code.is_some()) {
                let tag = next_tag(attachment);
                attachment.reran.insert(*pane, tag);
            }
        }
        steg_sdk::TreeEvent::PaneClosed { id } => {
            attachment.reran.remove(id);
            attachment.lines.forget(*id);
        }
        steg_sdk::TreeEvent::SessionCreated { .. }
        | steg_sdk::TreeEvent::SessionClosed { .. }
        | steg_sdk::TreeEvent::SessionChanged { .. }
        | steg_sdk::TreeEvent::TabCreated { .. }
        | steg_sdk::TreeEvent::TabChanged { .. }
        | steg_sdk::TreeEvent::TabClosed { .. }
        | steg_sdk::TreeEvent::TabFocused { .. }
        | steg_sdk::TreeEvent::TabLayoutChanged { .. }
        | steg_sdk::TreeEvent::PaneCreated { .. }
        | steg_sdk::TreeEvent::PaneChanged { .. }
        | steg_sdk::TreeEvent::PaneFocused { .. }
        | steg_sdk::TreeEvent::PaneCwdChanged { .. }
        | steg_sdk::TreeEvent::PaneTitleChanged { .. }
        | steg_sdk::TreeEvent::PaneBell { .. }
        | steg_sdk::TreeEvent::PaneCopied { .. }
        | steg_sdk::TreeEvent::PaneExited { .. }
        | steg_sdk::TreeEvent::PaneStatusChanged { .. }
        | steg_sdk::TreeEvent::SettingChanged { .. } => {}
    }
}

/// A call's parameters, starting with the pane it acts on. `None` once that pane is gone.
fn params_for_pane(attachment: &Attachment, pane: steg_sdk::PaneId) -> Option<Map<String, Value>> {
    let target = attachment.panes.get(&pane)?.pane_target.clone();
    Some(Map::from_iter([(
        "target".to_owned(),
        Value::String(target),
    )]))
}

/// Asks for a new pane on `direction`'s side of `pane`. The server makes it current, and the
/// next reconciliation draws it.
fn split_pane(attachment: &mut Attachment, pane: steg_sdk::PaneId, direction: steg_sdk::Direction) {
    let Some(mut params) = params_for_pane(attachment, pane) else {
        return;
    };
    let word = direction_word(direction).to_owned();
    params.insert("direction".to_owned(), Value::String(word));
    let tag = send_call(attachment, "pane.split", params);
    if attachment.watching {
        attachment.undrawn_pane = Some(tag);
    }
}

/// Asks for `pane` to fill the tab, or, while a fill is drawn, for the split back. The server's
/// event does the drawing.
fn fill_pane(attachment: &mut Attachment, pane: steg_sdk::PaneId) {
    let Some(mut params) = params_for_pane(attachment, pane) else {
        return;
    };
    let is_filled = drawn_fill(attachment).is_some();
    params.insert("zoomed".to_owned(), Value::Bool(!is_filled));
    send_call(attachment, "pane.set", params);
}

/// Asks for `pane` and `other` to exchange places. The server's event moves them.
fn swap_panes(attachment: &mut Attachment, pane: steg_sdk::PaneId, other: steg_sdk::PaneId) {
    let Some(mut params) = params_for_pane(attachment, pane) else {
        return;
    };
    let Some(mut with) = params_for_pane(attachment, other) else {
        return;
    };
    if let Some(other) = with.remove("target") {
        params.insert("with".to_owned(), other);
        send_call(attachment, "pane.swap", params);
    }
}

fn direction_word(direction: steg_sdk::Direction) -> &'static str {
    match direction {
        steg_sdk::Direction::Left => "left",
        steg_sdk::Direction::Right => "right",
        steg_sdk::Direction::Up => "up",
        steg_sdk::Direction::Down => "down",
    }
}

/// The wire target of a tab, `session:tab`.
fn tab_target(session: steg_sdk::SessionId, tab: steg_sdk::TabId) -> String {
    format!("{session}:{tab}")
}

/// A call's parameters naming `session`.
fn session_params(session: steg_sdk::SessionId) -> Map<String, Value> {
    Map::from_iter([("target".to_owned(), Value::String(session.to_string()))])
}

/// Asks for the panes of each tab whose title, ring or captions need them: an unlabelled one
/// whose current pane is not known, one not `shown` whose status is not, or the one `shown`
/// when any of its panes is not. That one is asked for even while an earlier answer is on its
/// way, which may be from before the pane was made.
fn request_pane_lists(attachment: &mut Attachment, shown: steg_sdk::TabId) {
    attachment.pane_list_queue = attachment
        .tabs
        .iter()
        .filter(|tab| {
            let untitled =
                tab.label.is_none() && !attachment.records.contains_key(&tab.current_pane);
            let unringed = tab.id != shown
                && tab
                    .shown_status
                    .is_some_and(|pane| !has_status(&attachment.records, pane));
            let uncaptioned = tab.id == shown && !all_read(&attachment.records, &tab.layout);
            uncaptioned
                || (untitled || unringed) && !attachment.pane_lists.values().any(|id| *id == tab.id)
        })
        .map(|tab| tab.id)
        .collect();
    send_pane_lists(attachment);
}

fn has_status(
    records: &HashMap<steg_sdk::PaneId, steg_sdk::PaneRecord>,
    pane: steg_sdk::PaneId,
) -> bool {
    records
        .get(&pane)
        .is_some_and(|record| record.status.is_some())
}

/// Whether every pane of `layout` has a record to caption it from.
fn all_read(
    records: &HashMap<steg_sdk::PaneId, steg_sdk::PaneRecord>,
    layout: &steg_sdk::Layout,
) -> bool {
    layout
        .leaves()
        .iter()
        .all(|pane| records.contains_key(pane))
}

/// Sends queued `pane.list` calls up to the limit.
fn send_pane_lists(attachment: &mut Attachment) {
    while attachment.pane_lists.len() < MAX_PANE_LISTS {
        let Some(tab) = attachment.pane_list_queue.pop_front() else {
            return;
        };
        let target = tab_target(attachment.session_id, tab);
        let params = Map::from_iter([("target".to_owned(), Value::String(target))]);
        let tag = send_call(attachment, "pane.list", params);
        attachment.pane_lists.insert(tag, tab);
    }
}

/// Sends the open palette's next questions, up to the limit on `pane.list`, whose reason holds
/// here too.
fn send_palette_questions(attachment: &mut Attachment) {
    while let Some(question) = attachment
        .palette
        .as_mut()
        .and_then(|palette| palette.next_question(MAX_PANE_LISTS))
    {
        let tag = match question {
            Question::Tabs(session) => send_call(attachment, "tab.list", session_params(session)),
            Question::Panes(session, tab) => {
                let target = Value::String(tab_target(session, tab));
                let params = Map::from_iter([("target".to_owned(), target)]);
                send_call(attachment, "pane.list", params)
            }
        };
        if let Some(palette) = &mut attachment.palette {
            palette.asked(tag, question);
        }
    }
}

/// Sends the `pane.attach` calls the cycle under way still owes, up to the limit. None goes out
/// while another session is wanted, but they stay owed: this one may be asked for again before
/// the calls already out have answered.
fn send_attaches(attachment: &mut Attachment) {
    let wanted = wanted_session(attachment);
    let Reconciliation::AwaitingAttaches {
        cycle,
        fresh,
        waiting,
        outstanding,
        ..
    } = &mut attachment.reconciliation
    else {
        return;
    };
    if cycle.session != wanted {
        return;
    }
    let tab_target = tab_target(cycle.session, fresh.id);
    while outstanding.len() < MAX_ATTACHES {
        let Some(pane_id) = waiting.pop_front() else {
            return;
        };
        let tag = attachment.next_call_tag.get();
        attachment.next_call_tag.set(tag + 1);
        let pane_target = format!("{tab_target}.{pane_id}");
        // One held already has ended. It stays drawn until the new one is here, but the server
        // keeps one stream for a pane, so its own is let go of first.
        if let Some(state) = attachment.panes.get(&pane_id)
            && attachment.detaching.insert(state.stream)
        {
            let detach = attachment.next_call_tag.get();
            attachment.next_call_tag.set(detach + 1);
            attachment
                .writer
                .detach(detach, state.stream, pane_target.clone());
        }
        attachment.writer.attach(tag, pane_target.clone());
        outstanding.insert(tag, (pane_id, pane_target));
    }
}

/// Keeps what a `pane.list` said of each pane. True if it could be read. A refusal is left
/// there: the next commit asks again.
fn read_panes(attachment: &mut Attachment, result: Result<Value, steg_sdk::ApiError>) -> bool {
    let Some(panes) = result
        .ok()
        .and_then(|value| serde_json::from_value::<Vec<steg_sdk::PaneRecord>>(value).ok())
    else {
        return false;
    };
    let read = panes.into_iter().map(|pane| (pane.id, pane));
    attachment.records.extend(read);
    true
}

/// Shows `fresh`, whose panes are all held, in place of the tab shown until now, in one step.
/// It is a tab of `session_id`, which may be another session than the old tab's.
fn switch_tab(attachment: &mut Attachment, fresh: steg_sdk::TabRecord) {
    let leaves = fresh.layout.leaves();
    // Ended panes too: the server holds their stream until a detach.
    let gone: Vec<steg_sdk::PaneId> = attachment
        .panes
        .keys()
        .filter(|pane_id| !leaves.contains(pane_id))
        .copied()
        .collect();
    drop_panes(attachment, &gone);
    attachment.tab_id = fresh.id;
    attachment.tab_target = tab_target(attachment.session_id, fresh.id);
    // A pane still held was moved here from the old tab: it now answers to this one.
    for (pane_id, state) in &mut attachment.panes {
        state.pane_target = format!("{}.{pane_id}", attachment.tab_target);
        state.layout_gone = false;
        state.declared_size.set(size::UNDECLARED);
    }
    attachment.layout = fresh.layout;
    attachment.current_pane = fresh.current_pane;
    attachment.zoomed = fresh.zoomed;
    // Everything asked of the old tab's panes is moot.
    attachment.unanswered_focus_request = None;
    attachment.granted_focus = None;
    attachment.undrawn_pane = None;
    attachment.drag = None;
    // The new tab has been told no size, whatever the old one was.
    attachment.declared_tab_size.set(size::UNDECLARED);
    follow_fill(attachment);
    declare_drawn_sizes(attachment);
}

/// Stops showing these panes: lets go of a held button, detaches them and forgets them.
fn drop_panes(attachment: &mut Attachment, gone: &[steg_sdk::PaneId]) {
    for pane_id in gone {
        let Some(mut state) = attachment.panes.remove(pane_id) else {
            continue;
        };
        if state.ended.is_none()
            && let Some(bytes) = force_release_bytes(&mut state.pointer_capture)
        {
            attachment.writer.send_input(state.stream, bytes);
        }
        attachment.streams.remove(&state.stream);
        attachment.detaching.insert(state.stream);
        let tag = next_tag(attachment);
        attachment
            .writer
            .detach(tag, state.stream, state.pane_target);
    }
}

/// Asks for `pane` to be closed, never by force: the server refuses while a program is running
/// in it, and the person is then asked.
fn close_pane(attachment: &mut Attachment, pane: steg_sdk::PaneId) {
    if !attachment.panes.contains_key(&pane) {
        return;
    }
    let record = attachment.records.get(&pane);
    let closing = Closing {
        target: Target::Pane {
            session: attachment.session_id,
            tab: attachment.tab_id,
            pane,
        },
        name: caption::caption_props(record, false, None).title,
    };
    send_close(attachment, closing);
}

/// Asks for a close without force, and keeps what it was for until the server has answered: a
/// refusal is what the person is asked about.
fn send_close(attachment: &mut Attachment, closing: Closing) {
    let (method, params) = close_call(closing.target);
    let tag = send_call(attachment, method, params);
    attachment.closes.insert(tag, PendingClose::Sent(closing));
}

/// Closes `target` with whatever is running in it. Only for the person's own answer to a question
/// that said something is running, or may be.
fn send_forced_close(attachment: &mut Attachment, target: Target) {
    let (method, mut params) = close_call(target);
    params.insert("force".to_owned(), Value::Bool(true));
    send_call(attachment, method, params);
}

/// The call that closes `target`, without force.
fn close_call(target: Target) -> (&'static str, Map<String, Value>) {
    let (method, target) = match target {
        Target::Session(session) => ("session.close", session.to_string()),
        Target::Tab { session, tab } => ("tab.close", tab_target(session, tab)),
        Target::Pane { session, tab, pane } => {
            ("pane.close", format!("{}.{pane}", tab_target(session, tab)))
        }
    };
    let params = Map::from_iter([("target".to_owned(), Value::String(target))]);
    (method, params)
}

/// Asks for `pane` to be current, and treats it as current until the server answers (R1).
fn focus_pane(attachment: &mut Attachment, pane: steg_sdk::PaneId) {
    if let Some(params) = params_for_pane(attachment, pane) {
        let tag = send_call(attachment, "pane.focus", params);
        attachment.unanswered_focus_request = Some((tag, pane));
        used(attachment, pane);
        follow_fill(attachment);
    }
}

/// Tells the server the person has dealt with `pane`, if it has finished or failed (R83; doc-14,
/// Status). What is drawn follows the server's event, and a server too old to know of it refuses.
fn dismiss_status(attachment: &mut Attachment, pane: steg_sdk::PaneId) {
    let status = attachment
        .records
        .get(&pane)
        .and_then(|record| record.status);
    match status {
        Some(steg_sdk::Status::Finished | steg_sdk::Status::Failed { .. }) => {}
        Some(steg_sdk::Status::Running) | None => return,
    }
    if let Some(mut params) = params_for_pane(attachment, pane) {
        params.insert("status".to_owned(), Value::Bool(true));
        send_call(attachment, "pane.unset", params);
    }
}

/// Leaves the window with no session open: the one shown has ended. Its name is kept, to say so.
fn close_session(attachment: &mut Attachment) {
    if attachment.ended_name.is_some() {
        return;
    }
    let ended = attachment.session_id;
    let name = attachment
        .sessions
        .iter()
        .find(|session| session.id == ended)
        .map(sessions::name);
    attachment.ended_name = Some(name.unwrap_or_default());
    attachment.sessions.retain(|session| session.id != ended);
    let gone: Vec<steg_sdk::PaneId> = attachment.panes.keys().copied().collect();
    drop_panes(attachment, &gone);
    attachment.tabs.clear();
    attachment.pane_list_queue.clear();
    attachment.asked_tab = None;
    attachment.unanswered_focus_request = None;
    attachment.granted_focus = None;
    attachment.undrawn_pane = None;
    attachment.drag = None;
}

/// Why `state`'s program ended, once that is to be said. Of a pane that was closed, only when
/// nothing will take its place: otherwise the next reconciliation removes it a moment later,
/// and the words would flash by.
fn end_to_say(attachment: &Attachment, state: &AttachedState) -> Option<steg_sdk::EndReason> {
    let is_last = attachment.session_ended || !attachment.watching;
    state
        .ended
        .filter(|reason| *reason != steg_sdk::EndReason::Closed || is_last)
}

/// a-window-to-work-in/26: resolves a stream-borne event's own stream to that pane's
/// state, through `streams` - the only way `handle_client_event`'s `Update` arm
/// (and `Ended`'s own ordinary half, `resolve_ended_stream` beside this) ever reaches a
/// pane's own state, never "the one entry" directly, once a connection can carry more
/// than one. Generic over `V`, the same reason `the_one_entry` is: testable with a toy
/// value type, no window, no real `AttachedState` (`crates/app/CLAUDE.md`).
fn resolve_stream<'a, V>(
    streams: &HashMap<u32, steg_sdk::PaneId>,
    panes: &'a mut HashMap<steg_sdk::PaneId, V>,
    stream: u32,
) -> Option<&'a mut V> {
    panes.get_mut(streams.get(&stream)?)
}

/// a-window-to-work-in/26: `Ended`'s own routing - removes `stream`'s entry from
/// `streams` (so every later event naming it falls through to [`resolve_stream`]'s own
/// "no entry" case) and resolves the pane it was for. Never says to stop the receive task
/// on its own (task.md's own "Amended 2026-12-21" section, pull request 224): only
/// [`should_replace_phase_on_disconnect`] (below) does, because only a `Disconnected`
/// event means the connection itself is gone.
fn resolve_ended_stream<'a, V>(
    streams: &mut HashMap<u32, steg_sdk::PaneId>,
    panes: &'a mut HashMap<steg_sdk::PaneId, V>,
    stream: u32,
) -> Option<&'a mut V> {
    let pane_id = streams.remove(&stream)?;
    panes.get_mut(&pane_id)
}

/// a-window-to-work-in/26's own amendment: whether a `Disconnected` event should actually
/// replace the window's own phase - `false` only once every attached pane already shows
/// its own "ended" state (`is_ended`'s own answer for each), so a single already-ended
/// pane's own frozen screen and banner are never overwritten by a later, genuine
/// disconnect that carries nothing new to show. An empty `panes` answers `true` - nothing
/// attached to protect, today's own unconditional-replace behaviour, unaffected. Generic
/// over `V`, the same window-less-testing reason [`resolve_stream`] is.
fn should_replace_phase_on_disconnect<V>(
    panes: &HashMap<steg_sdk::PaneId, V>,
    is_ended: impl Fn(&V) -> bool,
) -> bool {
    panes.is_empty() || !panes.values().all(is_ended)
}

/// Whether a tree event may have changed what the window shows: which sessions there are, what each
/// is called, the open one's colour, which tabs the session followed has, which is current, or the current tab's panes. A focus counts
/// for any tab of it, since either kind moves the current tab. Another session's tabs and
/// panes are not shown, so nothing that happens to them counts.
fn qualifies_for_reconciliation(attachment: &Attachment, event: &steg_sdk::TreeEvent) -> bool {
    match event {
        steg_sdk::TreeEvent::SessionCreated { .. }
        | steg_sdk::TreeEvent::SessionClosed { .. }
        | steg_sdk::TreeEvent::SessionChanged { .. } => true,
        steg_sdk::TreeEvent::TabCreated { session, .. }
        | steg_sdk::TreeEvent::TabFocused { session, .. }
        | steg_sdk::TreeEvent::PaneFocused { session, .. } => {
            *session == attachment.session_id
                || attachment
                    .reconciliation
                    .cycle()
                    .is_some_and(|cycle| cycle.session == *session)
        }
        steg_sdk::TreeEvent::PaneCreated { tab, .. }
        | steg_sdk::TreeEvent::TabChanged { id: tab, .. }
        | steg_sdk::TreeEvent::TabClosed { id: tab } => may_follow_tab(attachment, *tab),
        steg_sdk::TreeEvent::PaneClosed { id } => may_follow_pane(attachment, *id),
        // A status changes no tab or pane, but it does change which of a tab's panes its
        // ring reports, and only the server ranks them.
        steg_sdk::TreeEvent::PaneExited { pane, .. }
        | steg_sdk::TreeEvent::PaneStatusChanged { pane, .. } => may_follow_pane(attachment, *pane),
        steg_sdk::TreeEvent::TabLayoutChanged { .. }
        | steg_sdk::TreeEvent::PaneChanged { .. }
        | steg_sdk::TreeEvent::PaneCwdChanged { .. }
        | steg_sdk::TreeEvent::PaneTitleChanged { .. }
        | steg_sdk::TreeEvent::PaneBell { .. }
        | steg_sdk::TreeEvent::PaneCopied { .. }
        | steg_sdk::TreeEvent::SettingChanged { .. } => false,
    }
}

/// Whether the tabs being fetched have yet to arrive. Until then an event about a tab or a pane
/// not known here may be about one of them, and what was fetched may be older than the event.
fn is_reading_tabs(attachment: &Attachment) -> bool {
    match &attachment.reconciliation {
        Reconciliation::AwaitingSessions { .. } | Reconciliation::AwaitingTabs { .. } => true,
        Reconciliation::Idle | Reconciliation::AwaitingAttaches { .. } => false,
    }
}

/// The tabs of the session shown, and those of the one being fetched.
fn followed_tabs(attachment: &Attachment) -> impl Iterator<Item = &steg_sdk::TabRecord> {
    let fetched = match &attachment.reconciliation {
        Reconciliation::AwaitingAttaches { tabs, .. } => tabs.as_slice(),
        Reconciliation::Idle
        | Reconciliation::AwaitingSessions { .. }
        | Reconciliation::AwaitingTabs { .. } => &[],
    };
    attachment.tabs.iter().chain(fetched)
}

fn may_follow_tab(attachment: &Attachment, tab: steg_sdk::TabId) -> bool {
    tab == attachment.tab_id
        || followed_tabs(attachment).any(|followed| followed.id == tab)
        || is_reading_tabs(attachment)
}

fn may_follow_pane(attachment: &Attachment, pane: steg_sdk::PaneId) -> bool {
    attachment.panes.contains_key(&pane)
        || followed_tabs(attachment).any(|tab| tab.layout.leaves().contains(&pane))
        || is_reading_tabs(attachment)
}

/// Whether the bar or a caption shows anything of `pane`.
fn is_in_a_tab_shown(attachment: &Attachment, pane: steg_sdk::PaneId) -> bool {
    attachment.panes.contains_key(&pane)
        || attachment
            .tabs
            .iter()
            .any(|tab| tab.layout.leaves().contains(&pane))
}

/// The sessions a re-read fetched, `fresh`. The one `shown` stays among them when it has ended,
/// as `held` had it, while the window still shows it.
fn take_sessions(
    held: &[steg_sdk::SessionRecord],
    shown: steg_sdk::SessionId,
    mut fresh: Vec<steg_sdk::SessionRecord>,
) -> Vec<steg_sdk::SessionRecord> {
    let is_shown = |session: &steg_sdk::SessionRecord| session.id == shown;
    if !fresh.iter().any(is_shown)
        && let Some(place) = held.iter().position(is_shown)
    {
        fresh.insert(place.min(fresh.len()), held[place].clone());
    }
    fresh
}

/// Takes `layout` into `held`, the layout of the tab `held_by`, if it is that tab's and only
/// borders differ. Returns whether it did.
fn take_borders(
    tab: steg_sdk::TabId,
    layout: &steg_sdk::Layout,
    held_by: steg_sdk::TabId,
    held: &mut steg_sdk::Layout,
) -> bool {
    let is_same = tab == held_by && layout.leaves() == held.leaves();
    if is_same {
        held.clone_from(layout);
    }
    is_same
}

/// Which of a fresh layout's own leaves `panes` has no entry for yet - the ones this
/// reconciliation cycle must send a `pane.attach` for (task.md's own "attach a pane newly
/// present") - and which it holds only an ended run of ([`has_run_since`]). Generic over `V`, the same window-less-testing reason every other pure
/// decision here is (`crates/app/CLAUDE.md`).
fn decide_new_leaves_to_attach<V>(
    panes: &HashMap<steg_sdk::PaneId, V>,
    fresh_leaves: &[steg_sdk::PaneId],
    has_run_since: impl Fn(steg_sdk::PaneId, &V) -> bool,
) -> Vec<steg_sdk::PaneId> {
    let is_wanted = |pane_id: &steg_sdk::PaneId| {
        panes
            .get(pane_id)
            .is_none_or(|state| has_run_since(*pane_id, state))
    };
    fresh_leaves.iter().copied().filter(is_wanted).collect()
}

/// Task 11's own two-fact removal rule, decided here and applied by the caller - never
/// mutated directly inside this function, so the decision stays testable with no map to
/// reset between assertions, the same shape [`should_replace_phase_on_disconnect`]
/// already is. For every pane `fresh_leaves` no longer names: already `ended` (`Ended`
/// arrived first, the natural-exit case already true today) means both facts are true
/// now, so it goes in the first `Vec`, to be removed outright; not yet `ended` (the fresh
/// layout is the *first* of the two facts this time) means it goes in the second, to be
/// marked `layout_gone` and kept drawn - the second fact for `Ended`'s own arm
/// (`handle_client_event`) to close later, without waiting for a further cycle. A pane
/// `fresh_leaves` still names is in neither `Vec`, whatever its own `ended` state reads -
/// the negative control task.md's own "Done when" names by name.
fn decide_fresh_layout_removals<V>(
    panes: &HashMap<steg_sdk::PaneId, V>,
    fresh_leaves: &[steg_sdk::PaneId],
    is_ended: impl Fn(&V) -> bool,
) -> (Vec<steg_sdk::PaneId>, Vec<steg_sdk::PaneId>) {
    let mut remove_now = Vec::new();
    let mut mark_layout_gone = Vec::new();
    for (pane_id, state) in panes {
        if fresh_leaves.contains(pane_id) {
            continue;
        }
        if is_ended(state) {
            remove_now.push(*pane_id);
        } else {
            mark_layout_gone.push(*pane_id);
        }
    }
    (remove_now, mark_layout_gone)
}

/// The other half of task.md's own "one reconciliation at a time" rule: whether a newly
/// qualifying event should start a cycle right now, or only set `pending` for the
/// current cycle to act on once it finishes (`take_pending_cycle`, beside this). Pure -
/// no `Writer`, no socket - so the "exactly one more cycle, never two overlapping ones"
/// case needs none to prove: call this twice while `reconciliation` stays non-`Idle` and
/// `pending` is set only once, never un-set by the second call.
fn on_qualifying_event(reconciliation: &Reconciliation, pending: &mut bool) -> bool {
    if matches!(reconciliation, Reconciliation::Idle) {
        true
    } else {
        *pending = true;
        false
    }
}

/// Reads and clears `reconciliation_pending` in one step - called the moment a cycle
/// returns to `Reconciliation::Idle`, so a cycle queued behind it starts at once, and
/// only once, never leaving a stale `true` for some later, unrelated trigger to
/// misinterpret as its own.
fn take_pending_cycle(pending: &mut bool) -> bool {
    std::mem::take(pending)
}

/// Redeclares each pane's size from its rectangle in `rects` ([`layout::sized_rectangles`]), then the tab-wide one - `a-window-to-work-in`
/// task 04's own call order (`on_resize`'s own doc on why: a pane's own call needs no
/// tab-wide size to exist first, and a later tab-wide declaration never changes a pane
/// that already has its own). Pulled out of `on_resize` (`a-window-to-work-in` task 11)
/// so reconciliation's own completion step calls exactly this, never a second,
/// separately-worded copy that could drift from a real resize's own order - the one
/// difference between the two callers is only ever which `layout`/`content` is handed
/// in, never how either is turned into a declared size. Not generic over `V`
/// (`AttachedState` is this function's own real target, unlike the pure decision
/// functions above): `declare_pane_size_if_due`/`size::grid_size` already read concrete
/// fields (`metrics`, `declared_size`, `stream`, `pane_target`) no toy type needs to
/// stand in for, and every test of this function's own wire-level effect already needs a
/// real `Writer` (`writer_and_server()`) regardless.
fn declare_sizes_for_layout(
    rects: &[(steg_sdk::PaneId, Bounds<Pixels>)],
    content: Bounds<Pixels>,
    panes: &mut HashMap<steg_sdk::PaneId, AttachedState>,
    writer: &mut Writer,
    tab_target: &str,
    declared_tab_size: &Cell<GridSize>,
    current_pane: steg_sdk::PaneId,
) {
    let mut is_any_pane_held = false;
    for &(pane_id, rect) in rects {
        let Some(state) = panes.get_mut(&pane_id) else {
            continue;
        };
        if state.ended.is_some() {
            continue;
        }
        let padded = caption::grid_bounds(rect);
        let computed = size::grid_size(
            f32::from(padded.size.width),
            f32::from(padded.size.height),
            f32::from(state.metrics.cell_width),
            f32::from(state.metrics.line_height),
        );
        let due = size::declare_pane_size_if_due(
            state.ended.is_some(),
            state.declared_size.get(),
            computed,
        );
        is_any_pane_held |= size::is_under_floor(computed);
        // Under the floor, a pane told no size yet is told the one the server has it at, or it
        // has its share of the tab's (`choose-the-terminal-font-and-text-size` R9).
        let kept = (state.declared_size.get() == size::UNDECLARED).then(|| {
            let kept = state.model.borrow().size();
            GridSize {
                columns: kept.columns(),
                rows: kept.rows(),
            }
        });
        let Some(next) = due.or(kept) else {
            continue;
        };
        state.declared_size.set(next);
        writer.declare_pane_size(
            state.stream,
            state.pane_target.clone(),
            next.columns,
            next.rows,
        );
    }

    // Nothing is said of the tab while a pane is under the floor. The server gives a pane its
    // share of the tab's size once this window stops showing it, and a share of a size counted
    // in cells this large would be smaller than what the pane keeps (R9).
    if is_any_pane_held {
        return;
    }
    // The tab-wide call, sent last - see this function's own doc. Keyed by a *live*
    // pane's own stream, preferring `current_pane` when it still qualifies
    // (`on_resize`'s own doc on why a happens-to-have-ended pane must never be the key).
    let live_pane_state = panes
        .get(&current_pane)
        .filter(|state| state.ended.is_none())
        .or_else(|| panes.values().find(|state| state.ended.is_none()));
    if let Some(live_pane_state) = live_pane_state {
        let live_pane_stream = live_pane_state.stream;
        let tab_wide_padded = size::padded_bounds(
            content,
            terminal_element::CONTENT_PADDING_HORIZONTAL,
            terminal_element::CONTENT_PADDING_VERTICAL,
        );
        let tab_wide_computed = size::grid_size(
            f32::from(tab_wide_padded.size.width),
            f32::from(tab_wide_padded.size.height),
            f32::from(live_pane_state.metrics.cell_width),
            f32::from(live_pane_state.metrics.line_height),
        );
        if let Some(next) = size::declare_if_changed(declared_tab_size.get(), tab_wide_computed) {
            declared_tab_size.set(next);
            writer.declare_size(
                live_pane_stream,
                tab_target.to_owned(),
                next.columns,
                next.rows,
            );
        }
    }
}

/// Ends the one connection's client and writer (a-window-to-work-in/26: there is never
/// more than one `(Client, Writer)` pair per connection, regardless of how many panes
/// share it - task 25's own `end_every_attachment`, built against a map of independent
/// pairs under the belief each pane would get its own connection, is simplified to this
/// single-pair shape now that belief is settled otherwise). A plain function over the
/// connection objects themselves, not over [`Attachment`], because it needs nothing else of
/// one, so the window-less test below exercises exactly this and nothing else. `Client::
/// stop`/`Writer::stop` each shut their own socket down and join their own thread
/// (`client.rs`'s own doc on both); calling both is everything `teardown` itself used to
/// do for the one pair it now always has.
fn end_attachment(client: &mut Client, writer: &mut Writer) {
    client.stop();
    writer.stop();
}

/// Pairs every leaf of `layout` that is drawn with its rectangle ([`layout::drawn_rectangles`]) and
/// the state `panes` holds for it, in [`steg_sdk::Layout::leaves`]'s own order (doc-15
/// R112) - never the map's own insertion or iteration order, which a `HashMap` makes no
/// promise about at all. `Render::render` is the one real caller; pulled out as its own
/// pure function (generic over `V`, the same window-less-testing reason [`resolve_stream`]
/// is) so the painting-order claim has a test with no window and no real `AttachedState`
/// (`crates/app/CLAUDE.md`): the order returned is read off `pane_rectangles`'s own
/// `Vec`, composed from `Layout::leaves` the same way that module's own doc already
/// states, and a lookup into `panes` per entry - never a loop over `panes` itself, which
/// is exactly what makes the result independent of the map's own iteration order. A leaf
/// `panes` holds no entry for is skipped, never a panic - defensive only: every leaf this
/// task attaches gets inserted before `Render::render` can ever see it, so this is not
/// expected to filter anything out in practice.
fn panes_in_layout_order<'a, V>(
    layout: &steg_sdk::Layout,
    content: Bounds<Pixels>,
    filled: Option<steg_sdk::PaneId>,
    panes: &'a HashMap<steg_sdk::PaneId, V>,
) -> Vec<(steg_sdk::PaneId, Bounds<Pixels>, &'a V)> {
    layout::drawn_rectangles(layout, content, filled)
        .into_iter()
        .filter_map(|(pane_id, rect)| panes.get(&pane_id).map(|state| (pane_id, rect, state)))
        .collect()
}

/// Which pane is current, for painting (`a-window-to-work-in` task 05, R6's own
/// provisional form; task 06's own upgrade, R1's full rule, in place, per this
/// function's own doc below - never a second helper): the app's own unanswered focus
/// request (`Attachment::unanswered_focus_request`) when one is outstanding, since the
/// latest fetched tree is, for exactly that span, known to be stale; `Attachment::
/// current_pane` otherwise, as it stood at the last attach or reconciliation - no third
/// source (R1's own spec text, quoted verbatim in that requirement's own name).
///
/// **The one place to change**, not a second helper to add beside it - every caller
/// already goes through this one function. The decision itself is `resolve_current_pane`,
/// below, which takes only the two values it reads - never a second, competing "which pane is
/// current" source: this is the only caller of it.
fn current_pane_for_display(attachment: &Attachment) -> steg_sdk::PaneId {
    resolve_current_pane(attachment.unanswered_focus_request, attachment.current_pane)
}

/// R1's own full rule, decided here: `unanswered_focus_request`'s own pane id when it is
/// `Some` (task.md's own words: "which pane is current is read from this field instead,
/// exactly R1's own text"), `current_pane` otherwise. `tag` plays no part in which pane is
/// current, only in matching the eventual reply (`handle_focus_reply`) - ignored here.
fn resolve_current_pane(
    unanswered_focus_request: Option<(CallTag, steg_sdk::PaneId)>,
    current_pane: steg_sdk::PaneId,
) -> steg_sdk::PaneId {
    unanswered_focus_request.map_or(current_pane, |(_, pane_id)| pane_id)
}

/// Which pane is current once the reply tagged `tag` has arrived, or `None` if that reply
/// does not answer the outstanding focus request (so nothing changes). A granted focus is
/// itself the server's word that the clicked pane is now current: falling back to
/// `current_pane` instead would name the *previous* pane until the next reconciliation, and
/// the fill and the keys would jump back to it in between. A refusal does fall back.
fn resolve_focus_reply(
    unanswered_focus_request: Option<(CallTag, steg_sdk::PaneId)>,
    current_pane: steg_sdk::PaneId,
    tag: CallTag,
    granted: bool,
) -> Option<steg_sdk::PaneId> {
    let (awaiting, requested) = unanswered_focus_request?;
    (awaiting == tag).then_some(if granted { requested } else { current_pane })
}

/// What a committed tab leaves of the window's own focus requests.
#[derive(Debug, PartialEq, Eq)]
struct SettledFocus {
    unanswered: Option<(CallTag, steg_sdk::PaneId)>,
    current_pane: steg_sdk::PaneId,
}

/// Which focus stands once `fresh`, fetched by the `tab.list` tagged `show_tag`, is committed.
/// Tags count up and the server takes one connection's requests in order, so a focus request
/// with a later tag is one `fresh` knows nothing of: it stands, answered or not, as long as
/// its pane is still there (R8). Any other gives way to `fresh` (R1).
fn settle_focus(
    unanswered: Option<(CallTag, steg_sdk::PaneId)>,
    granted: Option<(CallTag, steg_sdk::PaneId)>,
    show_tag: CallTag,
    fresh: &steg_sdk::TabRecord,
) -> SettledFocus {
    let leaves = fresh.layout.leaves();
    let stands =
        |(tag, pane): &(CallTag, steg_sdk::PaneId)| *tag > show_tag && leaves.contains(pane);
    SettledFocus {
        unanswered: unanswered.filter(stands),
        current_pane: granted
            .filter(stands)
            .map_or(fresh.current_pane, |(_, pane)| pane),
    }
}

/// The pane holding a pressed button, if any - at most one, since one pointer presses one
/// pane at a time.
fn capturing_pane(panes: &HashMap<steg_sdk::PaneId, AttachedState>) -> Option<steg_sdk::PaneId> {
    panes
        .iter()
        .find(|(_, state)| state.pointer_capture.is_held())
        .map(|(pane_id, _)| *pane_id)
}

/// Whether `pane_id` is the one `current_pane_for_display` names (`a-window-to-work-in`
/// task 05, R6) - the one place this decision is made, `pub(crate)` so
/// `terminal_element`'s own window-less test can assert against the exact function
/// `render`'s per-pane loop calls, not a second, separately-worded copy of the same `==`
/// that could silently drift from it.
pub(crate) fn pane_is_current(pane_id: steg_sdk::PaneId, current_pane: steg_sdk::PaneId) -> bool {
    pane_id == current_pane
}

/// The server's setting for the cursor's dissolve.
pub(crate) const CURSOR_ANIMATION: &str = "cursor-animation";

/// Its step in the palette.
pub(crate) const CURSOR_ANIMATION_CHOICES: palette::Choices = palette::Choices {
    name: CURSOR_ANIMATION,
    title: "Settings: Cursor animation",
    rows: &[("On", "on"), ("Off", "off")],
    hint: "There are two: on and off.",
};

/// What the setting `name` at `value` says about the cursor's dissolve, if it says anything.
/// Another setting, or a value this app does not know, leaves things as they are.
pub(crate) fn resolved_cursor_animation_enabled(name: &str, value: &str) -> Option<bool> {
    match (name, value) {
        (CURSOR_ANIMATION, "on") => Some(true),
        (CURSOR_ANIMATION, "off") => Some(false),
        _ => None,
    }
}

pub struct AppWindow {
    phase: Phase,
    focus_handle: FocusHandle,
    /// The tabs' own focus handle, which a press is kept from ever focusing.
    tab_focus: FocusHandle,
    /// Whether macOS is light or dark.
    macos: Appearance,
    /// The server's setting, which may say otherwise. It outlives the connection.
    theme_setting: ThemeSetting,
    /// The server's `bar-position` setting, which outlives the connection too. `None` before a
    /// server has said, and with a server that does not have it.
    bar_position: Option<BarPosition>,
    /// Where the bar was when the panes were last laid out.
    laid_bar: BarPosition,
    /// The server's font settings. They outlive the connection.
    terminal_font: TerminalFont,
    /// The server's `cursor-animation` setting.
    cursor_animation_enabled: bool,
    /// The two terminal themes chosen, with the colours of any from a file.
    terminal_themes: TerminalThemes,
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
    _activation_subscription: Subscription,
    /// The IME's own composition state (TASK-1.121 plan §2) - meaningless before
    /// `Phase::Attached`, harmless either way (nothing reads it until then).
    ime: ImeState,
    /// Renaming a tab where its name is. Here and not on [`Phase`], as the keyboard stays held
    /// once the connection is lost.
    renaming: Renaming,
    left_rename: crate::rename::Left,
    /// What can be seen of the name field, as it was last drawn.
    rename_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// What the pointer is doing to the bar's tabs.
    tab_pointer: Pointer<tabs::Spot>,
    /// The width of the bar's tabs, while the pointer is over the bar.
    held_tabs: tabs::HeldWidth,
    /// How far the bar's tabs are scrolled.
    tab_row: tabs::Row,
    /// How far the side bar's rows are scrolled.
    side_column: side_bar::Column,
    /// What the pointer is doing to the button shown when no session is open.
    empty_pointer: Pointer<()>,
    /// What the pointer is doing to the buttons in the panes' captions.
    caption_pointer: Pointer<caption::Button>,
    /// What the pointer is doing to the gaps between panes. Whether one is held is the drag's to
    /// say.
    divider_pointer: Pointer<Divider>,
    /// What the pointer is doing to the palette's rows.
    palette_pointer: Pointer<palette::Choice>,
    /// The same for the buttons beside the find field.
    find_pointer: Pointer<find::Button>,
    /// Times find's rest between two passes over new output. A new one ends the one before.
    find_rest: Option<Task<()>>,
    /// Where the pointer last was in a drag, and what scrolls while a selection is dragged past
    /// the pane's edge.
    drag_position: Point<Pixels>,
    drag_scroll: Option<Task<()>>,
    /// The tooltip of the button the pointer rests on, and where the buttons that have one are.
    tooltips: Tooltips,
    tooltip_places: Places,
    /// Times the half second before a tooltip is shown. A new one ends the one before.
    tooltip_wait: Option<Task<()>>,
    /// Whether the system's input method has yet to be told that what it was composing is
    /// dropped.
    composition_dropped: bool,
    /// Whose the scroll that is under way is.
    scrolls: Scrolls,
    /// The clock [`CursorFadeState`]'s phase is read from (R8, this intent's own spec):
    /// the shipped app's own default, [`clock::SystemClock`], or - once a scenario
    /// supplies one of its own (task 06) - a scenario-held clock, set once here at
    /// construction and handed to `cursor_fade_state` unchanged on every attach.
    clock: Rc<dyn Clock>,
    /// What moves about the statuses in the tabs and the captions.
    status_motion: StatusMotion,
    accessibility: Accessibility,
    /// What the last presses on the strip at the top have begun.
    strip: Strip,
    /// Moves the window, or does what macOS does for a double click on its title bar.
    act_as_title_bar: ActAsTitleBar,
    last_shown: LastShown,
    /// Whether the window was in full screen when it was last drawn, and so had no lights.
    drawn_full_screen: bool,
    /// How small macOS lets the window be made.
    smallest: smallest_window::Limit,
    /// Looks for the end of a change to or from full screen. It ends by itself.
    full_screen_watch: Option<Task<()>>,
    _accessibility_watch: Task<()>,
    _bounds_subscription: Subscription,
    _screen_subscriptions: [Subscription; 2],
}

/// Now, as the fills' own fades count it.
fn tooltip_moment(cx: &App) -> Moment {
    Moment {
        now: cx.background_executor().now(),
        is_still: cx.reduce_motion(),
    }
}

/// Carries out what the strip at the top asks for.
type ActAsTitleBar = Rc<dyn Fn(TitleBarAction, &Window)>;

/// How often, and how many times after the window last changed size, it is asked whether it is in
/// full screen: for two seconds.
const FULL_SCREEN_CHECK: Duration = Duration::from_millis(100);
const FULL_SCREEN_CHECKS: usize = 20;

/// How often the view scrolls while a selection is dragged past the pane's edge: 20 times a second,
/// by a row each time at the edge and by one more for each row beyond it.
const DRAG_SCROLL: Duration = Duration::from_millis(50);

impl AppWindow {
    /// Builds the window onto `opening` (its own doc);
    /// `clock` is what `CursorFadeState`'s phase is read from once attached (R8). Both were
    /// widened parameters on a function `main.rs` already called before this task, not a
    /// new one opened for an example's own sake (R11). `accessibility` is asked at every
    /// frame. `read_appearance` says whether the window is light or dark: the
    /// system's own answer, or a scenario's. It is asked here and whenever the system's changes.
    /// `act_as_title_bar` moves the real window; a scenario and a test have none to move.
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        opening: Opening,
        clock: Rc<dyn Clock>,
        accessibility: Accessibility,
        read_appearance: fn(&Window) -> WindowAppearance,
        act_as_title_bar: ActAsTitleBar,
    ) -> Self {
        let Opening {
            program,
            last_session,
        } = opening;
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);

        let weak = cx.weak_entity();
        let appearance_subscription = window.observe_window_appearance({
            let weak = weak.clone();
            move |window, cx| {
                let _ = weak.update(cx, |this: &mut Self, cx| {
                    this.macos = appearance_from(read_appearance(window));
                    cx.notify();
                });
            }
        });

        let activation_subscription = Self::watch_activation(window, cx);

        let (startup_thread, startup_receiver, startup_shutdown) =
            startup::spawn(program, last_session.clone());
        let startup_task = window.spawn(cx, async move |cx: &mut AsyncWindowContext| {
            let result = startup_receiver.await;
            let _ = weak.update_in(cx, move |this, window, cx| {
                this.apply_startup_result(result, window, cx);
            });
        });

        let bar_position = bar_setting::remembered(cx);

        Self {
            bar_position,
            laid_bar: bar_position.unwrap_or_default(),
            phase: Phase::Connecting,
            focus_handle,
            tab_focus: cx.focus_handle(),
            macos: appearance_from(read_appearance(window)),
            theme_setting: ThemeSetting::default(),
            terminal_themes: TerminalThemes::default(),
            terminal_font: TerminalFont::default(),
            cursor_animation_enabled: true,
            startup_thread: Some(startup_thread),
            startup_shutdown,
            _startup_task: startup_task,
            _appearance_subscription: appearance_subscription,
            _activation_subscription: activation_subscription,
            ime: ImeState::default(),
            renaming: Renaming::default(),
            left_rename: crate::rename::Left::default(),
            rename_drawn: Rc::default(),
            tab_pointer: Pointer::default(),
            held_tabs: tabs::HeldWidth::default(),
            tab_row: tabs::Row::default(),
            side_column: side_bar::Column::default(),
            empty_pointer: Pointer::default(),
            caption_pointer: Pointer::default(),
            divider_pointer: Pointer::default(),
            palette_pointer: Pointer::default(),
            find_pointer: Pointer::default(),
            find_rest: None,
            drag_position: Point::default(),
            drag_scroll: None,
            tooltips: Tooltips::default(),
            tooltip_places: Places::default(),
            tooltip_wait: None,
            composition_dropped: false,
            scrolls: Scrolls::default(),
            status_motion: StatusMotion::new(Rc::clone(&clock)),
            clock,
            accessibility,
            strip: Strip::default(),
            act_as_title_bar,
            last_shown: LastShown::new(last_session),
            drawn_full_screen: false,
            smallest: smallest_window::Limit::new(smallest_window::room_on_screen),
            full_screen_watch: None,
            _accessibility_watch: Self::watch_accessibility(cx),
            _bounds_subscription: Self::watch_bounds(window, cx),
            _screen_subscriptions: Self::watch_screens(window, cx),
        }
    }

    /// Hears of Reduce Motion and Increase Contrast being switched on or off.
    fn watch_accessibility(cx: &Context<Self>) -> Task<()> {
        let (watch, changes) = accessibility::Watch::start();
        let redrawing = Self::redraw_at(changes, cx);
        cx.spawn(async move |_, _| {
            let _watch = watch;
            redrawing.await;
        })
    }

    /// Draws the window again at each of `changes`: nothing else may be about to.
    fn redraw_at(mut changes: UnboundedReceiver<()>, cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            while changes.next().await.is_some() {
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
        })
    }

    fn watch_bounds(window: &mut Window, cx: &mut Context<Self>) -> Subscription {
        cx.observe_window_bounds(window, |this, window, cx| {
            this.smallest.check_screen();
            this.watch_full_screen(window, cx);
        })
    }

    /// Hears of the window going to another screen, and of a screen that changes under it.
    fn watch_screens(window: &mut Window, cx: &mut Context<Self>) -> [Subscription; 2] {
        let this = cx.weak_entity();
        [
            cx.observe_window_display(window, |this, _, cx| this.check_screen(cx)),
            cx.observe_displays(move |_, cx| {
                // The window may have closed.
                let _ = this.update(cx, Self::check_screen);
            }),
        ]
    }

    fn check_screen(&mut self, cx: &mut Context<Self>) {
        self.smallest.check_screen();
        cx.notify();
    }

    /// Draws the window again if it enters or leaves full screen after its last change of size:
    /// GPUI draws at each of those, but tells nobody when the change has ended.
    fn watch_full_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.full_screen_watch = Some(cx.spawn_in(window, async move |this, cx| {
            for _ in 0..FULL_SCREEN_CHECKS {
                cx.background_executor().timer(FULL_SCREEN_CHECK).await;
                let checked = this.update_in(cx, |this, window, cx| {
                    if window.is_fullscreen() != this.drawn_full_screen {
                        cx.notify();
                    }
                });
                if checked.is_err() {
                    return;
                }
            }
        }));
    }

    /// Which edge the bar is drawn along.
    fn bar(&self) -> BarPosition {
        self.bar_position.unwrap_or_default()
    }

    /// Lays the panes out again if the bar has moved, as a change of the window's size does:
    /// macOS sends none. An open name field goes with its name to the other bar: an input method's
    /// composition in it ends, and its text stays. A window too
    /// small for the panes beside the bar's new place grows (`put-the-bar-on-the-side` R18).
    fn follow_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let bar = self.bar();
        if std::mem::replace(&mut self.laid_bar, bar) == bar {
            return;
        }
        // Where the top bar's tabs were is no place of anything now.
        self.tab_row = tabs::Row::default();
        self.side_column = side_bar::Column::default();
        self.held_tabs = tabs::HeldWidth::default();
        self.tab_pointer = Pointer::default();
        if let Some(field) = self.renaming.field_mut() {
            field.unmark();
            self.rename_drawn.set(None);
            self.drop_composition();
            cx.notify();
        }
        let now = window.viewport_size();
        let grown = (!window.is_fullscreen())
            .then(|| self.smallest.grown(self.needed_size(), now))
            .flatten();
        if let Some(grown) = grown {
            window.resize(grown);
        }
        // macOS restores the size from before full screen, and then holds it to the smallest it
        // was last told, so a bar moved in full screen needs nothing more on leaving.
        // For the size asked for: the window has it only after this frame, and panes laid out for
        // the one it has now could be smaller than the smallest.
        self.lay_out_panes(grown.unwrap_or(now));
    }

    /// Measures the font again if the settings have changed since it was measured. Here because
    /// shaping needs the window, and before anything is laid out from the cells' size.
    fn follow_font(&mut self, window: &mut Window) {
        let Phase::Attached(attachment) = &mut self.phase else {
            return;
        };
        if attachment.measured_with == self.terminal_font {
            return;
        }
        attachment.measured_with.clone_from(&self.terminal_font);
        let before = Some(&attachment.metrics);
        let metrics = CellMetrics::measure(window, &self.terminal_font, before);
        take_metrics(attachment, metrics);
    }

    /// The smallest the window can be and hold what it draws.
    fn needed_size(&self) -> gpui::Size<Pixels> {
        match &self.phase {
            Phase::Attached(attachment) if attachment.ended_name.is_none() => {
                smallest_window::with_panes(
                    &attachment.layout,
                    smallest_pane(attachment),
                    self.bar(),
                )
            }
            Phase::Attached(_) | Phase::Connecting | Phase::Disconnected(_) => {
                smallest_window::with_one_pane(self.bar())
            }
        }
    }

    /// Has the window stop where the panes it draws are at their smallest, whoever last changed
    /// how they are laid out.
    fn keep_room_for_the_panes(&mut self, cx: &Context<Self>) {
        if let Some(smallest) = self.smallest.follow(self.needed_size()) {
            // Not here: macOS may call back into this window as it is told.
            cx.spawn(async move |_, _| smallest_window::tell_macos(smallest))
                .detach();
        }
    }

    /// Lets `change` say what has happened to the tooltips, and times the half second it may have
    /// begun. While the window is not the active one, or the palette covers it, there are none.
    /// Returns whether they are now to be drawn differently.
    fn change_tooltips(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Tooltips, &Places, Moment),
    ) -> bool {
        let before = self.tooltips;
        let at = tooltip_moment(cx);
        change(&mut self.tooltips, &self.tooltip_places, at);
        if !window.is_window_active() || self.phase.palette().is_some() {
            self.tooltips.end();
        }
        if self.tooltips.waiting() != before.waiting() {
            self.tooltip_wait = self.tooltips.waiting().map(|_| {
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(tooltip_atom::DELAY).await;
                    // The window may have closed.
                    let _ = this.update(cx, |this, cx| {
                        this.tooltips.waited(cx.background_executor().now());
                        cx.notify();
                    });
                })
            });
        }
        self.tooltips.looks_unlike(&before)
    }

    /// [`Self::change_tooltips`] for something that happens between two frames.
    fn tell_tooltips(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Tooltips, &Places, Moment),
    ) {
        if self.change_tooltips(window, cx, change) {
            cx.notify();
        }
    }

    /// Draws the tooltips. It has to be the last thing drawn: only then is it known where every
    /// button is in this frame, and nothing covers it.
    fn draw_tooltips(theme: Rc<Theme>, cx: &Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        canvas(
            move |_, window, cx| {
                let shown = entity.update(cx, |this, cx| {
                    // As GPUI's own hover does: what a key brings under the pointer is not what
                    // the pointer was put on.
                    let may_begin = !window.last_input_was_keyboard();
                    this.change_tooltips(window, cx, |tooltips, places, at| {
                        tooltips.drawn(places, may_begin, at);
                    });
                    let at = tooltip_moment(cx);
                    if this.tooltips.is_fading(at) {
                        window.request_animation_frame();
                    }
                    this.tooltips.shown(&this.tooltip_places, at)
                });
                let drawn = shown.into_iter().filter_map(|(button, bounds, opacity)| {
                    let drawn = tooltip_atom::render(button.text(), opacity, &theme);
                    let drawn = div().debug_selector(|| "tooltip".into()).child(drawn);
                    let mut drawn = drawn.into_any_element();
                    let size = drawn.layout_as_root(AvailableSpace::min_size(), window, cx);
                    let origin = tooltip::place(bounds, size, window.viewport_size())?;
                    drawn.prepaint_at(origin, window, cx);
                    Some(drawn)
                });
                drawn.collect::<Vec<_>>()
            },
            |_, drawn, window, cx| {
                for mut tooltip in drawn {
                    tooltip.paint(window, cx);
                }
            },
        )
        .absolute()
    }

    /// What a press on a button, a tab or a row of either bar does.
    fn bar_click(
        click: tabs::Click,
        cx: &Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |this: &mut Self, event: &ClickEvent, _, cx| {
            this.minding_composition(|this| {
                this.phase.click_in_bar(click, event.click_count());
            });
            cx.notify();
        })
    }

    /// What a press on a tab's name does, in either bar.
    fn bar_tab_name_press(
        tab: steg_sdk::TabId,
        cx: &Context<Self>,
    ) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |this: &mut Self, event: &MouseDownEvent, _, cx| {
            this.press_on_tab_name(tab, event.click_count, cx);
        })
    }

    /// What a press on the name in the open session's row of the side bar does.
    fn bar_row_name_press(
        session: steg_sdk::SessionId,
        cx: &Context<Self>,
    ) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |this: &mut Self, event: &MouseDownEvent, _, cx| {
            this.press_on_row_name(session, event.click_count, cx);
        })
    }

    /// What the pointer does to a spot of either bar.
    fn bar_pointer(
        spot: tabs::Spot,
        cx: &Context<Self>,
    ) -> impl Fn(&PointerChange, &mut Window, &mut App) + 'static {
        cx.listener(move |this: &mut Self, change: &PointerChange, _, cx| {
            if *change == PointerChange::Held(true) {
                this.strip.press_on_control();
            }
            this.tab_pointer.apply(spot, *change);
            cx.notify();
        })
    }

    fn press_on_strip(&mut self, event: &MouseDownEvent, window: &mut Window) {
        if event.button == MouseButton::Left
            && let Some(action) = self.strip.press_on_bar(event.click_count)
        {
            (self.act_as_title_bar)(action, window);
        }
    }

    /// The pointer has moved to `position`, or has left the window from there. Returns whether the
    /// bar may now be drawn differently. A tab that the row brought under the pointer while the
    /// keyboard was in use is one GPUI never says it left.
    fn pointer_moved(&mut self, position: Point<Pixels>, is_over_bar: bool) -> bool {
        let before = self.tab_pointer;
        // A row that scrolled under the pointer while the keyboard was in use is one GPUI never
        // says it left, in either bar.
        if self.bar() == BarPosition::Top {
            let under = self.tab_row.tab_at(position).filter(|_| is_over_bar);
            tabs::leave_other_tabs(&mut self.tab_pointer, under);
        } else if is_over_bar {
            let under = self.side_column.spot_at(position);
            side_bar::leave_other_rows(&mut self.tab_pointer, under);
        } else {
            self.tab_pointer.leave(|_| true);
        }
        self.held_tabs.set_over(is_over_bar) || self.tab_pointer != before
    }

    /// Whether a scroll is for what the pointer is over, and not the rest of one that began over
    /// something else.
    fn hear_scroll(&mut self, event: &ScrollEvent, is_over_bar: bool) -> bool {
        let under = if self.phase.palette().is_some() {
            Owner::Palette
        } else if is_over_bar {
            Owner::Bar
        } else {
            Owner::Panes
        };
        let now = self.clock.now();
        self.scrolls.hear(under, event.touch_phase, now)
    }

    /// Hears every press, movement, release and scroll in the window before anything can stop it,
    /// for the strip, the tabs and the tooltips, and stops a scroll that is for nothing. It has to be the first thing drawn.
    fn hear_first(cx: &Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                let (pressed, moved) = (entity.clone(), entity.clone());
                let (left, released) = (entity.clone(), entity.clone());
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        pressed.update(cx, |this, cx| {
                            this.strip.press();
                            if this.press_while_renaming(event.position) {
                                cx.notify();
                            }
                            this.tell_tooltips(window, cx, |tooltips, places, _| {
                                tooltips.set_held(true);
                                tooltips.pressed(event.position, places);
                            });
                        });
                    }
                });
                window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        let viewport = window.viewport_size();
                        entity.update(cx, |this, cx| {
                            let is_over_bar =
                                tabs::is_over_bar(event.position, viewport, this.bar());
                            // It may be the first that is heard of where the pointer is.
                            if this.held_tabs.set_over(is_over_bar) {
                                cx.notify();
                            }
                            this.tell_tooltips(window, cx, |tooltips, _, _| tooltips.end());
                            if !this.hear_scroll(event, is_over_bar) {
                                cx.stop_propagation();
                            }
                        });
                    }
                });
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        let is_left_down = event.pressed_button == Some(MouseButton::Left);
                        let viewport = window.viewport_size();
                        moved.update(cx, |this, cx| {
                            let is_over_bar =
                                tabs::is_over_bar(event.position, viewport, this.bar());
                            if this.pointer_moved(event.position, is_over_bar) {
                                cx.notify();
                            }
                            if let Some(action) = this.strip.movement(is_left_down) {
                                (this.act_as_title_bar)(action, window);
                            }
                            this.tell_tooltips(window, cx, |tooltips, places, at| {
                                tooltips.set_held(event.pressed_button.is_some());
                                tooltips.pointer_moved(event.position, places, at);
                            });
                        });
                    }
                });
                window.on_mouse_event(move |event: &MouseExitEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        left.update(cx, |this, cx| {
                            if this.pointer_moved(event.position, false) {
                                cx.notify();
                            }
                            this.tell_tooltips(window, cx, |tooltips, _, at| {
                                tooltips.pointer_left_the_window(at);
                            });
                        });
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        released.update(cx, |this, _| {
                            this.strip.release();
                            this.tooltips.set_held(false);
                        });
                    }
                });
            },
        )
        .absolute()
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

        self.theme_setting = attached.theme_setting;
        self.bar_position = attached.bar_position;
        if let Some(position) = attached.bar_position {
            bar_setting::remember(cx, position);
        }
        self.laid_bar = self.bar();
        self.terminal_font = attached.terminal_font;
        self.cursor_animation_enabled = attached.cursor_animation_enabled;
        self.terminal_themes = attached.terminal_themes;

        // The font's own shaped metrics are one value for the whole window (there are no
        // per-pane font settings) - measured here and cloned into every pane's own
        // `AttachedState` below. `follow_font` measures again.
        let metrics = CellMetrics::measure(window, &self.terminal_font, None);

        // One shared event channel for both threads (review finding 1): the reader's own
        // `Disconnected` and the writer thread's own now travel the exact same path to the
        // window, so either side losing the connection is handled identically. `pending_
        // pages` is shared the same way (TASK-1.115's own app-side half): the one place
        // `drain` (`client.rs`) tells a `pane.page` reply apart from a `tab.declare-size`
        // reply sharing this same connection.
        let (events, mut receiver) = futures::channel::mpsc::unbounded();
        let pending_pages = client::pending_pages();
        let pending_requests = client::pending_requests();
        let client = Client::start(
            attached.stream,
            attached.connection,
            attached.shutdown_handle,
            events.clone(),
            pending_pages.clone(),
            pending_requests.clone(),
            attached.pending_tree_events,
        );

        // The writer: a second, encode-only `Connection`, seeded the same way the reader's
        // was (`Connection::open_stream`, once per pane now that this task attaches more
        // than one - task 26's own "one connection, many panes" shape) - TASK-1.121 plan
        // §3, TASK-1.117's plan §1's own slot for this; now (review finding 1) its own
        // dedicated thread, fed by a bounded queue, never a socket write on this thread.
        // Its own `tab.declare-size` reply lands on the reader's connection instead
        // (`client.rs`'s own `drain`, which tolerates it); a `pane.page` reply (Task 08's
        // own caller of `Writer::page`, task.md's own words - nothing in this file calls
        // it yet) lands there too, told apart by `pending_pages`.
        let mut writer_connection =
            steg_sdk::Connection::new(steg_sdk::WireRole::Client, steg_sdk::description());
        for pane_attachment in &attached.panes {
            writer_connection.open_stream(pane_attachment.stream_id);
        }
        // a-window-to-work-in/26: `Writer::new` no longer takes a fixed stream or target -
        // every pane's own command names its own, since more than one may share this
        // writer. `tab_target`/`pane_target` move onto `Attachment`/`AttachedState`
        // instead of being consumed here.
        let mut writer = Writer::new(
            attached.write_handle,
            writer_connection,
            events,
            pending_pages,
            pending_requests,
        );

        writer.gather();

        // R2/R3: every pane's own rectangle inside the window's current content area -
        // `PANE_GAP.resting` is consumed entirely by this one call, both at the window's
        // own edge and at every split boundary (`crate::layout`'s own module doc), which
        // is why each pane's own `padded_bounds` call below composes the content padding
        // *alone*, never `PANE_GAP.resting + content padding` a second time.
        let content = tabs::pane_area(window.viewport_size(), self.bar());
        let filled = attached
            .zoomed
            .filter(|pane| *pane == attached.current_pane);
        let rects: HashMap<steg_sdk::PaneId, Bounds<Pixels>> =
            layout::sized_rectangles(&attached.layout, content, filled)
                .into_iter()
                .collect();

        // `a-window-to-work-in` task 04's own call order, reversed by the owner's own
        // "Added 2026-12-22" paragraph's own correction (2026-12-22, this task's own pull
        // request - the first version sent this tab-wide call first; the reviewer's own
        // stills showed a one-pane window's program resized twice at every attach, 111x29
        // then 110x28, exactly the flicker this order was meant to avoid): **each pane's
        // own call is sent first**, then this one, tab-wide - a pane's own call needs no
        // tab-wide size to exist first (task 28's own design), and a later tab-wide
        // declaration never changes a pane that already has its own
        // (`declared.or(ratio)`), so sending every pane's own call first means each
        // pane's own program goes straight to its real size, once, and this call - the
        // fallback basis for a leaf this window has not (yet) declared its own size for -
        // never touches an already-correctly-sized pane at all. Falls back to the first
        // pane's own stream only if `current_pane` is somehow missing (never expected -
        // the same honest, never-taken-in-practice default `panes_in_layout_order` and
        // the fallback a few lines below make for the same reason) - computed here,
        // before the loop below consumes `attached.panes`, but not sent until after it:
        // safe to key on `current_pane` alone, unlike `on_resize`'s own version of this
        // same call, since nothing has ended yet this early in a fresh attach.
        let current_pane_stream = attached
            .panes
            .iter()
            .find(|pane_attachment| pane_attachment.pane_id == attached.current_pane)
            .or_else(|| attached.panes.first())
            .map(|pane_attachment| pane_attachment.stream_id);

        let mut streams = HashMap::new();
        let mut panes = HashMap::new();
        let mut is_any_pane_held = false;
        for pane_attachment in attached.panes {
            // Falls back to the whole content area only if this leaf's own rectangle is
            // somehow missing (never expected - `rects` is built from the same `Layout`
            // this pane's own id came from) - an honest, never-taken-in-practice default
            // rather than a panic, the same choice this task's own `panes_in_layout_order`
            // makes for the same reason.
            let rect = rects
                .get(&pane_attachment.pane_id)
                .copied()
                .unwrap_or(content);

            // Declared once per pane on open (TASK-1.121 plan §4), from that pane's own
            // rectangle, through `pane.declare-size` naming that pane's own target
            // (`a-window-to-work-in` task 04/28), sent before the tab-wide call below -
            // never this pane's own source of truth once this call lands, regardless of
            // whatever the tab-wide call, sent after, later gives any undeclared sibling.
            // Under the floor (large text, say) the pane is declared at the size the server
            // has it at, so that it keeps it (`choose-the-terminal-font-and-text-size` R9).
            let padded = caption::grid_bounds(rect);
            let computed = size::grid_size(
                f32::from(padded.size.width),
                f32::from(padded.size.height),
                f32::from(metrics.cell_width),
                f32::from(metrics.line_height),
            );
            is_any_pane_held |= size::is_under_floor(computed);
            let kept = GridSize {
                columns: pane_attachment.snapshot.size.columns(),
                rows: pane_attachment.snapshot.size.rows(),
            };
            let declared_size =
                size::declare_pane_size_if_due(false, kept, computed).unwrap_or(kept);
            writer.declare_pane_size(
                pane_attachment.stream_id,
                pane_attachment.pane_target.clone(),
                declared_size.columns,
                declared_size.rows,
            );

            let model = Rc::new(RefCell::new(Model::from_snapshot(pane_attachment.snapshot)));
            let row_cache = terminal_element::row_cache();
            // This window's own clock (R8): the shipped app's default, `SystemClock`, or
            // whatever a scenario supplied at construction instead - the same clock on
            // every attach this window ever makes, through the same `cursor_fade_state`
            // either way.
            let cursor_fade = terminal_element::cursor_fade_state(Rc::clone(&self.clock));

            // Seeded from this pane's own attach snapshot, before anything else ever
            // reads it - `observe_screen`'s own epoch/oldest_row bookkeeping starts here
            // rather than the first `ClientEvent::Update`, the same way `Model::
            // from_snapshot` itself does not wait for one.
            let mut scrollback = Scrollback::new();
            {
                let model_ref = model.borrow();
                scrollback.observe_screen(
                    model_ref.top_row(),
                    model_ref.oldest_row(),
                    model_ref.alternate_screen(),
                );
            }

            streams.insert(pane_attachment.stream_id, pane_attachment.pane_id);
            panes.insert(
                pane_attachment.pane_id,
                AttachedState {
                    model,
                    metrics: metrics.clone(),
                    row_cache,
                    cursor_fade,
                    stream: pane_attachment.stream_id,
                    pane_target: pane_attachment.pane_target,
                    declared_size: Cell::new(declared_size),
                    last_bounds: Rc::new(Cell::new(None)),
                    ended: None,
                    scrollback: Rc::new(RefCell::new(scrollback)),
                    scroll_carry: Cell::new(0.0),
                    pointer_capture: PointerCapture::default(),
                    selection: Rc::default(),
                    reaching: RefCell::default(),
                    layout_gone: false,
                    run: pane_attachment.run,
                    asked: 0,
                    seen: Rc::default(),
                    refusal: None,
                },
            );
        }

        // The tab-wide call, sent last (this task's own 2026-12-22 reversal, explained
        // above): the window's whole content area, inset by the content padding *alone* -
        // never `rect`, any one pane's own rectangle, and never recomputed from one. The
        // fallback basis for a leaf this window has not (yet) declared its own size for
        // (a pane newly split by another client, say, before reconciliation lands) -
        // every pane attached above already has its own declaration by the time this
        // lands, so it changes nothing for any of them.
        let tab_wide_padded = size::padded_bounds(
            content,
            terminal_element::CONTENT_PADDING_HORIZONTAL,
            terminal_element::CONTENT_PADDING_VERTICAL,
        );
        let tab_wide_size = size::grid_size(
            f32::from(tab_wide_padded.size.width),
            f32::from(tab_wide_padded.size.height),
            f32::from(metrics.cell_width),
            f32::from(metrics.line_height),
        );
        // Not said while a pane is under the floor (`declare_sizes_for_layout`'s own reason).
        let declared_tab_size = match current_pane_stream {
            Some(current_pane_stream) if !is_any_pane_held => {
                writer.declare_size(
                    current_pane_stream,
                    attached.tab_target.clone(),
                    tab_wide_size.columns,
                    tab_wide_size.rows,
                );
                tab_wide_size
            }
            _ => size::UNDECLARED,
        };

        writer.send_gathered();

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

        self.phase = Phase::Attached(Box::new(Attachment {
            client,
            writer,
            _receive_task: receive_task,
            _resize_subscription: resize_subscription,
            tab_target: attached.tab_target,
            layout: attached.layout,
            current_pane: attached.current_pane,
            zoomed: attached.zoomed,
            followed_fill: filled,
            streams,
            panes,
            metrics,
            measured_with: self.terminal_font.clone(),
            watching: attached.watching,
            declared_keyboard: None,
            declared_theme_colours: None,
            declared_tab_size: Cell::new(declared_tab_size),
            tab_id: attached.tab_id,
            session_id: attached.session_id,
            ended_name: None,
            sessions: attached.sessions,
            shown_is_listed: true,
            click_spent: false,
            new_session: None,
            asked_session: None,
            tabs: Vec::new(),
            records: attached
                .pane_records
                .into_iter()
                .map(|record| (record.id, record))
                .collect(),
            pane_lists: HashMap::new(),
            pane_list_queue: VecDeque::new(),
            asked_tab: None,
            hold: None,
            palette: None,
            find: None,
            find_call: None,
            closes: HashMap::new(),
            themes_sent: HashMap::new(),
            scrollback_lines: attached.scrollback_lines,
            scrollback_sent: HashMap::new(),
            size_calls: SizeCalls::default(),
            program_clipboard: attached.program_clipboard,
            option_key: attached.option_key,
            bar_position: attached.bar_position,
            lines: OpenLines::default(),
            starts: HashMap::new(),
            reran: HashMap::new(),
            spent_key: None,
            key_down: None,
            recent: Vec::new(),
            home: std::env::var("HOME").ok(),
            detaching: HashSet::new(),
            content: Cell::new(content),
            reconciliation: Reconciliation::Idle,
            reconciliation_pending: false,
            next_call_tag: Cell::new(1),
            consecutive_uncommitted_cycles: 0,
            unanswered_focus_request: None,
            granted_focus: None,
            undrawn_pane: None,
            session_ended: false,
            drag: None,
        }));
        // Reads the sessions and this one's tabs, and catches a change made while attaching.
        self.phase.begin_reconciliation_cycle();
        self.record_shown();
        cx.notify();
    }

    /// Records the session shown, as the one to open next time (R17). One made just now is not
    /// among the sessions until they are next read, and one that has ended is taken out of them.
    fn record_shown(&mut self) {
        let Phase::Attached(attachment) = &self.phase else {
            return;
        };
        let shown = attachment.session_id;
        if let Some(session) = attachment.sessions.iter().find(|one| one.id == shown) {
            self.last_shown.show(session);
        }
    }

    /// Applies one event from the reader thread to the model, or moves the window into
    /// [`Phase::Disconnected`] - returns whether the receive loop should stop (TASK-1.117's
    /// plan §3: "the connection dropping on its own"; a-window-to-work-in/26's own
    /// amendment: now only `Disconnected` or the window closing ever stops it - a single
    /// pane's own `Ended` no longer does, since that would stop every other pane's events
    /// too once a connection carries more than one). An `Update`/`Page` while not
    /// `Attached` cannot happen today (the receive task is only ever started from
    /// `apply_startup_result`, once `self.phase` already is `Attached`, and nothing moves
    /// it back) - handled as a no-op rather than assumed away, so a later change that did
    /// break that invariant would silently drop a frame instead of panicking. Every
    /// stream-borne event resolves the pane it is for through `resolve_stream`/`resolve_
    /// ended_stream` before touching any per-pane field - an event for a stream `streams`
    /// has no entry for is reported and otherwise discarded (never a panic, never routed
    /// to another pane, never ending the connection for every other pane too).
    fn handle_client_event(&mut self, event: ClientEvent, cx: &mut Context<Self>) -> bool {
        self.minding_composition(|this| {
            let key_down = this.phase.key_down();
            let is_closed = this.is_closing_what_is_renamed(&event);
            let stop = this.apply_client_event(event, cx);
            this.hold_the_keyboard_if_gone(is_closed, key_down, cx);
            this.phase.follow_find();
            this.time_find_rest(cx);
            this.record_shown();
            stop
        })
    }

    /// Times a rest of find's that has just begun, after which it asks for what was printed
    /// meanwhile. One begins only with an answer from the server.
    fn time_find_rest(&mut self, cx: &Context<Self>) {
        if !self.phase.find_mut().is_some_and(Find::takes_rest) {
            return;
        }
        self.find_rest = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FIND_REST).await;
            // The window may have closed.
            let _ = this.update(cx, |this, _| {
                this.phase.change_find(Find::end_rest);
            });
        }));
    }

    /// Does `act`, and drops text being composed if what is typed now goes somewhere else.
    fn minding_composition<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.typing_target();
        let done = act(self);
        if !before.is_still(self.typing_target()) {
            self.drop_composition();
        }
        done
    }

    /// Drops what an input method is composing. The system's half is told at the next frame.
    fn drop_composition(&mut self) {
        self.composition_dropped |= self.ime.marked_range_utf16().is_some();
        self.ime.unmark();
    }

    fn apply_client_event(&mut self, event: ClientEvent, cx: &mut Context<Self>) -> bool {
        self.phase.follow_option_key(&event);
        if self.phase.follow_program_clipboard(&event) {
            cx.notify();
        }
        self.phase.follow_bar_position(&event);
        if self.phase.follow_scrollback(&event) {
            cx.notify();
        }
        if let ClientEvent::CallReply { tag, result } = &event
            && self.terminal_themes.answered(*tag, result)
        {
            cx.notify();
            return false;
        }
        if let ClientEvent::Tree(event) = &event
            && self
                .phase
                .follow_terminal_themes(event, &mut self.terminal_themes)
        {
            cx.notify();
        }
        if let Some(setting) = self.phase.theme_told_by(&event) {
            self.theme_setting = setting;
            cx.notify();
        }
        if let ClientEvent::Tree(event) = &event
            && let Some(position) = BarPosition::told_by(event)
        {
            self.bar_position = Some(position);
            bar_setting::remember(cx, position);
            cx.notify();
        }
        if let ClientEvent::Tree(event) = &event
            && let Some(font) = self.terminal_font.told_by(event)
        {
            self.terminal_font = font;
            cx.notify();
        }
        if self.phase.follow_text_size(&event, &mut self.terminal_font) {
            cx.notify();
        }
        if let ClientEvent::Tree(steg_sdk::TreeEvent::SettingChanged { name, value }) = &event
            && let Some(enabled) = resolved_cursor_animation_enabled(name, value)
        {
            self.cursor_animation_enabled = enabled;
            cx.notify();
        }
        match event {
            ClientEvent::Update { stream, update } => {
                if self.phase.handle_update(stream, update) {
                    cx.notify();
                }
                false
            }
            // a-window-to-work-in/26's own amendment: `resolve_ended_stream` removes this
            // stream's own entry from `streams` (so any later frame for it falls through
            // to the "no entry" policy above) and resolves the pane it was for - marked
            // ended, its pointer capture cleared and its own stream disarmed, exactly as
            // before this task. Returns `false` unconditionally: one pane ending never
            // stops this receive task any more - only `Disconnected`, below, or the
            // window closing (`teardown`) ever does.
            ClientEvent::Ended { stream, reason } => {
                self.phase.handle_ended(stream, reason);
                cx.notify();
                false
            }
            // a-window-to-work-in/26's own amendment: replaces `self.phase` only when at
            // least one attached pane has not yet ended (`should_replace_phase_on_
            // disconnect`) - a single already-ended pane's own frozen screen and banner
            // must not be overwritten by a later, genuine disconnect that carries nothing
            // new to show. Still returns `true` unconditionally either way: the
            // connection has genuinely ended, so this receive task stops regardless of
            // whether the phase itself changed.
            ClientEvent::Disconnected => {
                let should_replace = match &self.phase {
                    Phase::Attached(attachment) => should_replace_phase_on_disconnect(
                        &attachment.panes,
                        |state: &AttachedState| state.ended.is_some(),
                    ),
                    Phase::Connecting | Phase::Disconnected(_) => true,
                };
                if should_replace {
                    self.phase = Phase::Disconnected("the server closed the connection".into());
                } else if let Phase::Attached(attachment) = &mut self.phase {
                    // Nothing more will be heard of what takes a closed pane's place.
                    attachment.session_ended = true;
                    attachment.hold = None;
                    attachment.palette = None;
                    attachment.find = None;
                }
                cx.notify();
                true
            }
            // Whatever the phase, and whether or not the pane is drawn: it may be in another
            // tab. Nothing shows it, so no repaint.
            ClientEvent::Tree(steg_sdk::TreeEvent::PaneCopied { text, .. }) => {
                write_program_copy(text, cx);
                false
            }
            ClientEvent::Tree(event) => {
                if self.phase.handle_tree_event(&event) {
                    cx.notify();
                }
                false
            }
            ClientEvent::CallReply { tag, result } => {
                if self.rename_answered(tag, &result) {
                    cx.notify();
                    return false;
                }
                // A close refused while a name is edited asks nothing.
                if !self.renaming.is_closed() && self.phase.forget_close(tag) {
                    return false;
                }
                if self.phase.handle_call_reply(tag, result) {
                    cx.notify();
                }
                false
            }
            // A run-time `pane.attach`'s own reply - a reconciliation cycle's own second
            // step, for each leaf `handle_tabs_reply` found missing from `panes`
            // (`a-window-to-work-in` task 11). `handle_pane_attach_reply` is the only
            // code that ever reads `Reconciliation::AwaitingAttaches`.
            ClientEvent::Attached { tag, result } => {
                if self
                    .phase
                    .handle_pane_attach_reply(tag, result, &self.clock)
                {
                    cx.notify();
                }
                false
            }
            ClientEvent::Detached { stream, result, .. } => {
                self.phase.handle_detached(stream, result.is_ok());
                false
            }
            // Folds the reply into `Scrollback` (success or refusal either way clears
            // `in_flight` - `Scrollback::apply_page`/`fail_fetch`'s own doc), then
            // repaints. A landed, successful reply is one of round 2's own re-drive
            // events (item 2): if the wanted anchor still needs more, the next request
            // goes out at once, rather than waiting for a further scroll. A refusal is
            // not re-driven here - `fail_fetch` leaves nothing about this struct's state
            // changed, so an immediate re-drive would recompute and reissue the identical
            // request on every refusal, forever; the next scroll or screen update already
            // re-drives it once something has actually changed.
            ClientEvent::Page { stream, result } => {
                if self.phase.handle_page(stream, result) {
                    cx.notify();
                }
                false
            }
        }
    }
}

/// Puts the text a program in a pane copied on the clipboard.
fn write_program_copy(text: String, cx: &mut Context<AppWindow>) {
    cx.write_to_clipboard(ClipboardItem::new_string(text));
}

/// Following the server's tree: here, like input, so a test drives it without a window. Each
/// method that can change what is drawn returns whether to repaint.
impl Phase {
    /// A pane's program has ended: it stays drawn, ended, and takes no more input.
    fn handle_ended(&mut self, stream: u32, reason: steg_sdk::EndReason) {
        let Self::Attached(attachment) = self else {
            return;
        };
        if attachment.detaching.contains(&stream) {
            return;
        }
        // Read before `resolve_ended_stream` removes the entry, to remove the pane itself
        // if the fresh layout already dropped it (`layout_gone`).
        let pane_id = attachment.streams.get(&stream).copied();
        let Some(state) =
            resolve_ended_stream(&mut attachment.streams, &mut attachment.panes, stream)
        else {
            eprintln!("unexpected Ended for unregistered stream {stream}");
            return;
        };
        state.ended = Some(reason);
        // Nothing is left to send a held button's release to. A selection being dragged goes on.
        state.pointer_capture.clear_reported();
        // `disarm`, never `stop`: `stop` would end the connection for every other pane.
        attachment.writer.disarm(stream);
        let Some(pane_id) = pane_id else {
            return;
        };
        // Both facts are now true, so no further cycle is needed to remove it.
        if state.layout_gone {
            attachment.panes.remove(&pane_id);
        } else if has_run_since(&attachment.reran, pane_id, state) {
            self.read_again();
        }
    }

    /// Starts a reconciliation cycle, or has one follow the one under way.
    fn read_again(&mut self) {
        if let Self::Attached(attachment) = self
            && on_qualifying_event(
                &attachment.reconciliation,
                &mut attachment.reconciliation_pending,
            )
        {
            self.begin_reconciliation_cycle();
        }
    }

    /// The server's answer to a `pane.start`, if `tag` is one: whether to repaint. Nothing is said
    /// of a pane that no longer shows the run it was asked about.
    fn handle_start_reply(
        &mut self,
        tag: CallTag,
        result: &Result<Value, steg_sdk::ApiError>,
    ) -> Option<bool> {
        let Self::Attached(attachment) = self else {
            return None;
        };
        let (pane, run) = attachment.starts.remove(&tag)?;
        let Some(state) = attachment.panes.get_mut(&pane) else {
            return Some(false);
        };
        if state.ended.is_none() || state.run != Some(run) {
            return Some(false);
        }
        match ended::read_answer(result.as_ref().err().map(|error| error.code)) {
            Answer::HasRun => {
                // The event that says so comes before the answer, but this must not depend on it.
                if !has_run_since(&attachment.reran, pane, state) {
                    let reran = next_tag(attachment);
                    attachment.reran.insert(pane, reran);
                }
                self.read_again();
                Some(false)
            }
            Answer::Refused(refusal) => {
                state.refusal = Some(refusal);
                state.seen.start_over();
                Some(true)
            }
            Answer::Gone => Some(false),
        }
    }

    /// The server's answer to a request for a page of history. A pane whose program has ended
    /// still gets one, though `streams` no longer lists it. True if a pane was waiting for it.
    fn handle_page(
        &mut self,
        stream: u32,
        result: Result<steg_sdk::Page, steg_sdk::ApiError>,
    ) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        if attachment.detaching.contains(&stream) {
            return false;
        }
        let Attachment { panes, writer, .. } = &mut **attachment;
        // The server never uses a stream's number twice on one connection.
        let Some(state) = panes.values_mut().find(|state| state.stream == stream) else {
            eprintln!("unexpected Page reply for unregistered stream {stream}");
            return false;
        };
        match result {
            Ok(page) => {
                apply_page_reply(state, page);
                drive_fetch(state, writer);
            }
            Err(_error) => state.scrollback.borrow_mut().fail_fetch(),
        }
        drive_reaches(attachment);
        true
    }

    /// The server's answer to a `pane.detach`. A refused one stays listed, so that whatever
    /// still arrives on the stream goes on being ignored.
    fn handle_detached(&mut self, stream: u32, detached: bool) {
        if let Self::Attached(attachment) = self
            && detached
            && attachment.detaching.remove(&stream)
        {
            attachment.writer.deregister_stream(stream);
        }
    }

    /// The one trigger for a reconciliation cycle (`a-window-to-work-in` task 11).
    /// `qualifies_for_reconciliation` decides whether this event is one of the six task.md
    /// names; `on_qualifying_event` whether to start a cycle now or only queue one (the "one
    /// reconciliation at a time" rule). Until a cycle completes only a caption changes, by the
    /// pane's own event. True if one did.
    fn handle_tree_event(&mut self, event: &steg_sdk::TreeEvent) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        if let steg_sdk::TreeEvent::TabLayoutChanged {
            tab,
            layout,
            zoomed,
        } = event
        {
            return self.handle_layout_changed(*tab, layout, *zoomed);
        }
        note_rerun(attachment, event);
        // Kept true for the panes of other sessions too, for when they are shown.
        let changed = caption::apply(&mut attachment.records, event);
        let mut repaint = changed.is_some_and(|pane| is_in_a_tab_shown(attachment, pane));
        // Nothing is left to ask about something that has gone.
        attachment.closes.retain(|_, close| {
            let (PendingClose::Sent(closing) | PendingClose::Refused(closing)) = close;
            !closing.target.is_closed_by(event)
        });
        let is_moot = |palette: &mut Palette| palette.is_moot(event);
        if attachment.palette.take_if(is_moot).is_some() {
            spend_key(attachment);
            repaint = true;
        }
        if let steg_sdk::TreeEvent::SessionChanged { id, colour, .. } = event
            && let Some(palette) = &mut attachment.palette
        {
            repaint |= palette.session_changed(*id, *colour);
        }
        if qualifies_for_reconciliation(attachment, event)
            && on_qualifying_event(
                &attachment.reconciliation,
                &mut attachment.reconciliation_pending,
            )
        {
            self.begin_reconciliation_cycle();
        }
        repaint
    }

    /// A tab's layout changed, by this window or another client. The event has it whole, so when
    /// only borders moved nothing is fetched: a drag elsewhere sends many of these. One with
    /// other panes than the ones known here, or in another order, is fetched. What a fetch
    /// already under way has read may be older than this, so another follows it.
    fn handle_layout_changed(
        &mut self,
        tab: steg_sdk::TabId,
        layout: &steg_sdk::Layout,
        zoomed: Option<steg_sdk::PaneId>,
    ) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        let is_shown = tab == attachment.tab_id;
        let has_other_panes = (is_shown && attachment.layout.leaves() != layout.leaves())
            || followed_tabs(attachment)
                .any(|known| known.id == tab && known.layout.leaves() != layout.leaves());
        if !matches!(attachment.reconciliation, Reconciliation::Idle) {
            attachment.reconciliation_pending |= may_follow_tab(attachment, tab);
        } else if has_other_panes {
            self.begin_reconciliation_cycle();
            return false;
        }
        if let Reconciliation::AwaitingAttaches { fresh, .. } = &mut attachment.reconciliation
            && take_borders(tab, layout, fresh.id, &mut fresh.layout)
        {
            fresh.zoomed = zoomed;
        }
        for record in &mut attachment.tabs {
            if take_borders(tab, layout, record.id, &mut record.layout) {
                record.zoomed = zoomed;
            }
        }
        if !take_borders(tab, layout, attachment.tab_id, &mut attachment.layout) {
            return false;
        }
        attachment.zoomed = zoomed;
        follow_fill(attachment);
        if attachment.drag.is_some() {
            drive_drag(attachment);
        } else {
            declare_drawn_sizes(attachment);
        }
        true
    }

    /// The answer to a `pane.resize`. Granted, the event before it said where the border is now.
    /// Refused, the border goes back to where the server has it.
    fn handle_resize_reply(&mut self, tag: CallTag, granted: bool) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        let Some(drag) = &mut attachment.drag else {
            return false;
        };
        if !drag.answered(tag) {
            return false;
        }
        if granted {
            return drive_drag(attachment);
        }
        attachment.drag = None;
        declare_drawn_sizes(attachment);
        true
    }

    /// The answer to a `pane.focus` or to one of a cycle's two calls, told apart
    /// only by the `CallTag` each waits on: every tag comes from the one counter
    /// `Attachment::next_call_tag`, so at most one handler takes any reply.
    fn handle_call_reply(
        &mut self,
        tag: CallTag,
        result: Result<Value, steg_sdk::ApiError>,
    ) -> bool {
        self.sending_together(|phase| {
            let repaint =
                phase.handle_find_reply(tag, &result) || phase.take_call_reply(tag, result);
            phase.follow_find();
            repaint
        })
    }

    fn take_call_reply(&mut self, tag: CallTag, result: Result<Value, steg_sdk::ApiError>) -> bool {
        if let Self::Attached(attachment) = self
            && attachment
                .panes
                .values()
                .any(|state| take_reach_page(state, tag, &result))
        {
            drive_reaches(attachment);
            return true;
        }
        if self.handle_new_session_reply(tag, &result) {
            return false;
        }
        if let Some(repaint) = self.handle_start_reply(tag, &result) {
            return repaint;
        }
        if let Some(is_asked) = self.handle_close_reply(tag, &result) {
            return is_asked;
        }
        if let Some(answered) = self
            .palette_mut()
            .and_then(|palette| palette.choice_answered(tag, &result))
        {
            match answered {
                palette::Answered::Close => self.close_palette(),
                palette::Answered::Stay => {}
            }
            return true;
        }
        if let Self::Attached(attachment) = self
            && let Some(palette) = &mut attachment.palette
            && palette.answered(tag, &result)
        {
            send_palette_questions(attachment);
            return true;
        }
        self.handle_hold_reply(tag, &result);
        if let Self::Attached(attachment) = self
            && attachment.undrawn_pane == Some(tag)
            && result.is_err()
        {
            attachment.undrawn_pane = None;
        }
        if let Self::Attached(attachment) = self
            && attachment.pane_lists.remove(&tag).is_some()
        {
            let read = read_panes(attachment, result);
            send_pane_lists(attachment);
            return read;
        }
        if let Self::Attached(attachment) = self
            && result.is_err()
            && attachment.asked_tab.is_some_and(|(asked, _)| asked == tag)
        {
            attachment.asked_tab = None;
        }
        if self.handle_resize_reply(tag, result.is_ok()) {
            return true;
        }
        let focus_answered = self.handle_focus_reply(tag, &result);
        self.handle_cycle_reply(tag, result) || focus_answered
    }

    /// The server's answer to a close, or to what is running in one it refused, if `tag` is
    /// either: whether the person is now asked. They are not while the palette is open, then or
    /// later: it keeps the keys it has, and the close can be asked for again. An open find field
    /// gives way to the question.
    fn handle_close_reply(
        &mut self,
        tag: CallTag,
        result: &Result<Value, steg_sdk::ApiError>,
    ) -> Option<bool> {
        let Self::Attached(attachment) = self else {
            return None;
        };
        let close = attachment.closes.remove(&tag)?;
        if attachment.palette.is_some() {
            return Some(false);
        }
        match close {
            PendingClose::Sent(closing) => {
                let is_refused = result
                    .as_ref()
                    .is_err_and(|error| error.code == steg_sdk::ErrorCode::ProgramRunning);
                if !is_refused {
                    return Some(false);
                }
                match closing.target {
                    // Read behind the question, as when it was first asked.
                    Target::Session(session) => {
                        let found = Found::Session(Reading::new(session));
                        self.open_palette_at(|palette| palette.ask(closing, found));
                        Some(true)
                    }
                    Target::Tab { session, tab } | Target::Pane { session, tab, .. } => {
                        let tab = Value::String(tab_target(session, tab));
                        let params = Map::from_iter([("target".to_owned(), tab)]);
                        let tag = send_call(attachment, "pane.list", params);
                        let refused = PendingClose::Refused(closing);
                        attachment.closes.insert(tag, refused);
                        Some(false)
                    }
                }
            }
            PendingClose::Refused(closing) => {
                // It may have gone meanwhile.
                let running = closing.running(result);
                let is_asked = running.is_some();
                if let Some(running) = running {
                    self.open_palette_at(|palette| palette.ask(closing, Found::Read(running)));
                }
                Some(is_asked)
            }
        }
    }

    /// The server's answer to `session.new`, if `tag` is that. The session made is then asked for
    /// like any other, keeping what was typed, unless something else has been asked for since. A
    /// refusal discards that, and so does an answer that does not say which session was made.
    /// Once one is made a re-read always follows, which finds its name taken, and once one is
    /// refused after the session shown has ended, which says so.
    fn handle_new_session_reply(
        &mut self,
        tag: CallTag,
        result: &Result<Value, steg_sdk::ApiError>,
    ) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        if attachment.new_session != Some(NewSession::Asked(tag)) {
            return false;
        }
        attachment.new_session = result.is_ok().then_some(NewSession::Made(tag));
        // One that ended while this was awaited is still drawn, and must not stay so.
        let is_re_read = result.is_ok() || !attachment.shown_is_listed;
        let made = result
            .as_ref()
            .ok()
            .and_then(|value| serde_json::from_value(value.get("id")?.clone()).ok());
        if let Some(hold) = attachment.hold.as_mut().filter(|hold| hold.tag == tag) {
            if let Some(session) = made {
                hold.wanted = Wanted::Session(session);
                attachment.asked_session = Some(session);
                attachment.asked_tab = None;
                attachment.consecutive_uncommitted_cycles = 0;
            } else {
                attachment.hold = None;
            }
        }
        if is_re_read
            && on_qualifying_event(
                &attachment.reconciliation,
                &mut attachment.reconciliation_pending,
            )
        {
            self.begin_reconciliation_cycle();
        }
        true
    }

    /// The server's answer to the request a hold is for. A refusal ends the hold, and so does an
    /// answer that does not say which tab was made. Otherwise a re-read ends it: the event that
    /// brings one is sent before the answer, but a hold must not depend on that.
    fn handle_hold_reply(&mut self, tag: CallTag, result: &Result<Value, steg_sdk::ApiError>) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let Some(hold) = attachment.hold.as_mut().filter(|hold| hold.tag == tag) else {
            return;
        };
        let wanted = result.as_ref().ok().and_then(|value| match hold.wanted {
            Wanted::NewTab => {
                let made = serde_json::from_value(value.get("id")?.clone()).ok()?;
                Some(Wanted::Tab(made))
            }
            known @ (Wanted::Tab(_)
            | Wanted::NewSession
            | Wanted::Session(_)
            | Wanted::Pane { .. }) => Some(known),
        });
        let Some(wanted) = wanted else {
            // A pane that has gone leaves the window where it was, whatever session it was in.
            if matches!(hold.wanted, Wanted::Pane { .. }) {
                attachment.asked_session = None;
            }
            attachment.hold = None;
            return;
        };
        hold.wanted = wanted;
        let is_read_after = attachment
            .reconciliation
            .cycle()
            .is_some_and(|cycle| cycle.began > tag);
        if !is_read_after
            && on_qualifying_event(
                &attachment.reconciliation,
                &mut attachment.reconciliation_pending,
            )
        {
            self.begin_reconciliation_cycle();
        }
    }

    /// Ends the hold once a cycle that `began` after its request has committed: what was typed
    /// goes, in order, to the tab asked for if that is the one now shown, and otherwise nowhere.
    /// For a session any cycle that shows it will do: the server was asked nothing. One for a
    /// session being made waits for its own answer.
    /// It is sent as one: the writer's queue is short, and a full one reads as a lost connection.
    fn settle_hold(&mut self, began: CallTag) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let shown = Wanted::Session(attachment.session_id);
        let Some(hold) = attachment.hold.take_if(|hold| {
            hold.wanted == shown || hold.tag < began && hold.wanted != Wanted::NewSession
        }) else {
            return;
        };
        let is_shown = match hold.wanted {
            Wanted::Pane { pane, .. } => pane == current_pane_for_display(attachment),
            wanted
            @ (Wanted::NewTab | Wanted::Tab(_) | Wanted::NewSession | Wanted::Session(_)) => {
                wanted == shown || wanted == Wanted::Tab(attachment.tab_id)
            }
        };
        if !is_shown {
            return;
        }
        for typed in &hold.typed {
            self.note_typed(typed.on_line());
        }
        let option_key = self.option_key();
        let Some(state) = self.current_pane() else {
            return;
        };
        let bytes: Vec<u8> = {
            let model = state.model.borrow();
            hold.typed
                .into_iter()
                .flat_map(|typed| typed.into_bytes(&model, option_key))
                .collect()
        };
        if !bytes.is_empty() {
            self.send_to_current_pane(bytes);
        }
    }

    /// Starts a reconciliation cycle: `session.list` for the sessions and the current tab of the
    /// one wanted, then its `tab.list`, then a `pane.attach` for each pane not held yet. Nothing
    /// drawn changes until all of them have answered, but for the sessions' own names and
    /// colours. Only called while no cycle is in flight.
    fn begin_reconciliation_cycle(&mut self) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let session = wanted_session(attachment);
        let began = send_call(attachment, "session.list", Map::new());
        attachment.reconciliation = Reconciliation::AwaitingSessions {
            cycle: Cycle { began, session },
        };
    }

    /// The reply to `session.list` or `tab.list`, ignored unless it is the one waited for.
    fn handle_cycle_reply(
        &mut self,
        tag: CallTag,
        result: Result<Value, steg_sdk::ApiError>,
    ) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        let (cycle, current) = match attachment.reconciliation {
            Reconciliation::AwaitingSessions { cycle } if cycle.began == tag => (cycle, None),
            Reconciliation::AwaitingTabs {
                cycle,
                tag: awaiting,
                current,
            } if awaiting == tag => (cycle, Some(current)),
            Reconciliation::Idle
            | Reconciliation::AwaitingSessions { .. }
            | Reconciliation::AwaitingTabs { .. }
            | Reconciliation::AwaitingAttaches { .. } => return false,
        };
        if self.start_over_for_another_session(cycle) {
            return false;
        }
        match (current, result) {
            (None, Ok(value)) => self.handle_sessions_reply(cycle, value),
            (Some(current), Ok(value)) => self.handle_tabs_reply(cycle, tag, current, value),
            (Some(_), Err(error)) if error.code == steg_sdk::ErrorCode::NoSuchTarget => {
                self.session_gone(cycle)
            }
            (_, Err(_)) => {
                self.abandon_cycle(cycle);
                false
            }
        }
    }

    /// Drops `cycle` if another session is wanted by now, and starts one for that. Returns
    /// whether it did.
    fn start_over_for_another_session(&mut self, cycle: Cycle) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        if cycle.session == wanted_session(attachment) {
            return false;
        }
        attachment.reconciliation_pending = false;
        self.begin_reconciliation_cycle();
        true
    }

    /// Takes the server's sessions, and asks for the tabs of the one this cycle reads. Returns
    /// whether to repaint.
    fn handle_sessions_reply(&mut self, cycle: Cycle, value: Value) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        let Ok(fresh) = serde_json::from_value::<Vec<steg_sdk::SessionRecord>>(value) else {
            self.abandon_cycle(cycle);
            return false;
        };
        // Read after the request, so it says what the server did with it.
        attachment
            .asked_tab
            .take_if(|(asked, _)| *asked < cycle.began);
        attachment
            .new_session
            .take_if(|new| matches!(new, NewSession::Made(made) if *made < cycle.began));
        let current = fresh
            .iter()
            .find(|session| session.id == cycle.session)
            .map(|session| session.current_tab);
        attachment.shown_is_listed = fresh
            .iter()
            .any(|session| session.id == attachment.session_id);
        let sessions = take_sessions(&attachment.sessions, attachment.session_id, fresh);
        let repaint = sessions != attachment.sessions;
        attachment.sessions = sessions;
        let Some(current) = current else {
            return self.session_gone(cycle) || repaint;
        };
        let tag = send_call(attachment, "tab.list", session_params(cycle.session));
        attachment.reconciliation = Reconciliation::AwaitingTabs {
            cycle,
            tag,
            current,
        };
        repaint
    }

    /// The session `cycle` read has ended. If it is the one shown, no session is open now, unless
    /// a new one is on its way to take its place: its panes then stay until that is shown or
    /// cannot be. One only asked for is given up, and nothing drawn is touched. Returns whether to
    /// repaint.
    fn session_gone(&mut self, cycle: Cycle) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        if cycle.session != attachment.session_id {
            self.give_up_switch();
            return false;
        }
        attachment.reconciliation = Reconciliation::Idle;
        attachment.shown_is_listed = false;
        attachment
            .hold
            .take_if(|hold| hold.wanted != Wanted::NewSession);
        attachment.asked_session = None;
        let is_replaced = attachment.hold.is_some();
        if !is_replaced {
            close_session(attachment);
        }
        self.maybe_start_pending_cycle();
        !is_replaced
    }

    /// Stays on the session shown: the one asked for cannot be. What was typed for it goes
    /// nowhere. The cycle this starts finds out if the one shown has ended meanwhile.
    fn give_up_switch(&mut self) {
        let Self::Attached(attachment) = self else {
            return;
        };
        attachment.hold = None;
        attachment.asked_session = None;
        attachment.consecutive_uncommitted_cycles = 0;
        attachment.reconciliation_pending = false;
        self.begin_reconciliation_cycle();
    }

    /// Sends a `pane.attach` for each pane of the current tab that is not held, or commits at
    /// once when all of them are.
    fn handle_tabs_reply(
        &mut self,
        cycle: Cycle,
        tag: CallTag,
        current: steg_sdk::TabId,
        value: Value,
    ) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        let found = serde_json::from_value::<Vec<steg_sdk::TabRecord>>(value)
            .ok()
            .and_then(|tabs| {
                let fresh = tabs.iter().find(|tab| tab.id == current)?.clone();
                Some((tabs, fresh))
            });
        let Some((tabs, fresh)) = found else {
            self.abandon_cycle(cycle);
            return false;
        };
        let new_leaves = decide_new_leaves_to_attach(
            &attachment.panes,
            &fresh.layout.leaves(),
            |pane, state| has_run_since(&attachment.reran, pane, state),
        );
        if new_leaves.is_empty() {
            return self.finish_cycle(cycle, tabs, fresh, tag);
        }
        attachment.reconciliation = Reconciliation::AwaitingAttaches {
            cycle,
            show_tag: tag,
            tabs,
            fresh: Box::new(fresh),
            waiting: new_leaves.into(),
            outstanding: HashMap::new(),
            attached: Vec::new(),
            any_refused: false,
        };
        send_attaches(attachment);
        false
    }

    /// Ends a cycle that read everything it needs, by showing it. Returns whether to repaint.
    fn finish_cycle(
        &mut self,
        cycle: Cycle,
        tabs: Vec<steg_sdk::TabRecord>,
        fresh: steg_sdk::TabRecord,
        show_tag: CallTag,
    ) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        attachment.reconciliation = Reconciliation::Idle;
        attachment.consecutive_uncommitted_cycles = 0;
        // The one this cycle read, or it would have started over.
        attachment.asked_session = None;
        let repaint = self.commit_reconciliation(cycle.session, tabs, fresh, show_tag);
        if let Self::Attached(attachment) = self {
            used(attachment, current_pane_for_display(attachment));
        }
        self.settle_hold(cycle.began);
        self.maybe_start_pending_cycle();
        repaint
    }

    /// Ends a cycle that committed nothing: what it read was stale or unreadable, so it
    /// fetches again at once, a bounded number of times. A session asked for is then given up.
    /// A hold for a tab asked for since the cycle began stands: the request's own re-read is
    /// still to come.
    fn abandon_cycle(&mut self, cycle: Cycle) {
        let Self::Attached(attachment) = self else {
            return;
        };
        attachment.reconciliation = Reconciliation::Idle;
        attachment.consecutive_uncommitted_cycles =
            attachment.consecutive_uncommitted_cycles.saturating_add(1);
        if should_retry_immediately(attachment.consecutive_uncommitted_cycles) {
            self.begin_reconciliation_cycle();
        } else if cycle.session != attachment.session_id {
            self.give_up_switch();
        } else {
            attachment.asked_session = None;
            attachment.hold.take_if(|hold| match hold.wanted {
                Wanted::NewSession => false,
                Wanted::Session(_) => true,
                Wanted::NewTab | Wanted::Tab(_) | Wanted::Pane { .. } => hold.tag < cycle.began,
            });
            // The sessions cannot be read: that must not be the end of making them.
            attachment
                .new_session
                .take_if(|new| matches!(new, NewSession::Made(_)));
            self.maybe_start_pending_cycle();
        }
    }

    /// A `pane.focus` reply, for a click or a key - ignored if it does not answer the outstanding
    /// request (a later one superseded it, or a reconciliation already discarded the
    /// belief). Granted or refused, the belief ends here (R1); `resolve_focus_reply` has
    /// what each leaves current.
    fn handle_focus_reply(
        &mut self,
        tag: CallTag,
        result: &Result<Value, steg_sdk::ApiError>,
    ) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        let Some(current) = resolve_focus_reply(
            attachment.unanswered_focus_request,
            attachment.current_pane,
            tag,
            result.is_ok(),
        ) else {
            return false;
        };
        attachment.unanswered_focus_request = None;
        // The clicked pane can have been removed while the request was out.
        if attachment.panes.contains_key(&current) {
            if result.is_ok() {
                attachment.granted_focus = Some((tag, current));
            }
            attachment.current_pane = current;
        }
        follow_fill(attachment);
        true
    }

    /// Tells the server whether this window has the keyboard, for the session it shows, when
    /// that differs from what it was last told. The palette and the find field are the
    /// window's own, so they change nothing here.
    fn declare_keyboard(&mut self, has: bool) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let now = (attachment.session_id, has);
        if attachment.ended_name.is_some() || attachment.declared_keyboard == Some(now) {
            return;
        }
        attachment.declared_keyboard = Some(now);
        attachment
            .writer
            .declare_keyboard(attachment.session_id.to_string(), has);
    }

    /// Tells the server what this window draws a terminal with, `theme`, for the session
    /// it shows, when that differs from what it was last told (`trust-full-screen-programs` R14).
    fn declare_theme_colours(&mut self, theme: &TerminalTheme) {
        let Self::Attached(attachment) = self else {
            return;
        };
        let now = (attachment.session_id, theme_colours_of(theme));
        if attachment.ended_name.is_some() || attachment.declared_theme_colours == Some(now) {
            return;
        }
        attachment.declared_theme_colours = Some(now);
        attachment
            .writer
            .declare_theme_colours(attachment.session_id.to_string(), now.1);
    }

    /// A run-time `pane.attach`'s own reply (`a-window-to-work-in` task 11) - ignored
    /// outright if `tag` is not one `handle_tabs_reply` is actually waiting on (not this
    /// attachment's own cycle, or a stale reply). `Ok` builds this pane's own
    /// `AttachedState` from the attach's own snapshot and registers the stream on the
    /// writer's own connection too (`Writer::register_stream`, `client.rs`'s own doc on
    /// why this is a second, explicit step) - inserted into `panes`/`streams` right away,
    /// whatever this cycle's own fate turns out to be below: its own stream is real and
    /// already open on the reader's own connection (task 29's own synchronous-open
    /// design), so it is never left dangling, only possibly *undrawn* until a layout that
    /// names it is actually committed (this method's own "all or nothing" doc, below).
    ///
    /// `Err` is a soft, per-pane skip (task.md's own words: "a pane named by an event but
    /// already gone by the time its own reply arrives... never a fatal error") - but
    /// review round 2's own finding, a real bug in the first version of this task: a
    /// refused attach means the fresh `TabRecord` this cycle fetched is already stale (the
    /// server has moved the tree again since), so `any_refused` is set here, read by the
    /// "all or nothing" decision below - never silently dropped as if nothing else about
    /// this cycle's own fetch were affected by it.
    ///
    /// `declared_size` is left undeclared, never computed here: this pane's own
    /// rectangle does not exist against the *old* layout, only the fresh one
    /// `commit_reconciliation` is about to install - that is where its real size is first
    /// declared, the same single call site every other pane's own resize already goes
    /// through, never a second, separately-worded copy of that computation here too.
    fn handle_pane_attach_reply(
        &mut self,
        tag: CallTag,
        result: Result<steg_sdk::PaneAttached, steg_sdk::ApiError>,
        clock: &Rc<dyn Clock>,
    ) -> bool {
        self.sending_together(|phase| {
            let repaint = phase.take_pane_attach_reply(tag, result, clock);
            phase.follow_find();
            repaint
        })
    }

    fn take_pane_attach_reply(
        &mut self,
        tag: CallTag,
        result: Result<steg_sdk::PaneAttached, steg_sdk::ApiError>,
        clock: &Rc<dyn Clock>,
    ) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        let wanted = wanted_session(attachment);
        let Reconciliation::AwaitingAttaches {
            waiting,
            outstanding,
            attached: of_this_cycle,
            any_refused,
            ..
        } = &mut attachment.reconciliation
        else {
            return false;
        };
        let Some((pane_id, pane_target)) = outstanding.remove(&tag) else {
            return false;
        };
        if result.is_err() {
            *any_refused = true;
            // Nothing more is needed for a cycle that cannot commit.
            waiting.clear();
        } else {
            attachment.declared_keyboard = None;
            attachment.declared_theme_colours = None;
            of_this_cycle.push(pane_id);
        }
        if let Ok(attached) = result {
            let metrics = attachment.metrics.clone();
            let model = Rc::new(RefCell::new(Model::from_snapshot(attached.snapshot)));
            let row_cache = terminal_element::row_cache();
            let cursor_fade = terminal_element::cursor_fade_state(Rc::clone(clock));
            let mut scrollback = Scrollback::new();
            {
                let model_ref = model.borrow();
                scrollback.observe_screen(
                    model_ref.top_row(),
                    model_ref.oldest_row(),
                    model_ref.alternate_screen(),
                );
            }
            attachment.writer.register_stream(attached.stream);
            attachment.streams.insert(attached.stream, pane_id);
            attachment.panes.insert(
                pane_id,
                AttachedState {
                    model,
                    metrics,
                    row_cache,
                    cursor_fade,
                    stream: attached.stream,
                    pane_target,
                    declared_size: Cell::new(size::UNDECLARED),
                    last_bounds: Rc::new(Cell::new(None)),
                    ended: None,
                    scrollback: Rc::new(RefCell::new(scrollback)),
                    scroll_carry: Cell::new(0.0),
                    pointer_capture: PointerCapture::default(),
                    selection: Rc::default(),
                    reaching: RefCell::default(),
                    layout_gone: false,
                    run: attached.run,
                    asked: tag,
                    seen: Rc::default(),
                    refusal: None,
                },
            );
            // The same pane, run again, under the field.
            if let Some(find) = &mut attachment.find
                && find.pane() == Some(pane_id)
                && let Some(state) = attachment.panes.get(&pane_id)
            {
                find.screen_changed(find_view(state));
            }
        }

        send_attaches(attachment);
        let done = matches!(
            &attachment.reconciliation,
            Reconciliation::AwaitingAttaches { outstanding, .. } if outstanding.is_empty()
        );
        if !done {
            return false;
        }
        let Reconciliation::AwaitingAttaches {
            cycle,
            show_tag,
            tabs,
            fresh,
            attached,
            any_refused,
            ..
        } = std::mem::replace(&mut attachment.reconciliation, Reconciliation::Idle)
        else {
            unreachable!("just matched AwaitingAttaches above");
        };
        if cycle.session != wanted {
            drop_panes(attachment, &attached);
            self.start_over_for_another_session(cycle);
            false
        } else if any_refused {
            // All or nothing: a refused attach means `fresh` is stale. A tab being switched
            // to is let go whole; panes added to the shown tab wait, undrawn, for the next
            // cycle.
            if fresh.id != attachment.tab_id {
                drop_panes(attachment, &attached);
            }
            self.abandon_cycle(cycle);
            false
        } else {
            self.finish_cycle(cycle, tabs, *fresh, show_tag)
        }
    }

    /// The one place a reconciliation cycle's own fresh `TabRecord` is actually applied
    /// (`a-window-to-work-in` task 11) - called only once every outstanding `pane.attach`
    /// has answered **and none of them was refused** (`handle_pane_attach_reply`'s own
    /// `any_refused`, review round 2's own "all or nothing" decision: a refused attach
    /// means `fresh` is already stale, so this method is simply never called for that
    /// cycle at all - nothing here needs to guard against it). `layout`/`panes`/`streams`/
    /// `current_pane` are always committed together, never mid-cycle (a fresh layout
    /// naming a leaf `panes` has no entry for yet, however briefly, would make `panes_in_
    /// layout_order` silently skip it - a split would draw as a gap, not a pane). Applies
    /// the two-fact removal rule (`decide_fresh_layout_removals`), replaces `layout`,
    /// moves `current_pane` to the settled value (`settle_focus`) only if it already names a pane in `panes`
    /// (true by construction now that this only runs when every leaf attached, but kept as
    /// a guard rather than assumed - the same discipline that found the bug this doc now
    /// describes) - and redeclares every touched pane's own size, in task 04's own order
    /// (`declare_sizes_for_layout`). The one place this cycle asks for a repaint:
    /// nothing drawn changes before this, whatever took to get here.
    fn commit_reconciliation(
        &mut self,
        session: steg_sdk::SessionId,
        tabs: Vec<steg_sdk::TabRecord>,
        fresh: steg_sdk::TabRecord,
        show_tag: CallTag,
    ) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        if session != attachment.session_id {
            // One that has ended was kept in the bar only while it was shown.
            if !attachment.shown_is_listed {
                let ended = attachment.session_id;
                attachment.sessions.retain(|session| session.id != ended);
                attachment.shown_is_listed = true;
            }
            attachment.session_id = session;
            attachment.ended_name = None;
        }
        attachment.tabs = tabs;
        request_pane_lists(attachment, fresh.id);
        if fresh.id != attachment.tab_id {
            switch_tab(attachment, fresh);
            return true;
        }
        let fresh_leaves = fresh.layout.leaves();
        let settled = settle_focus(
            attachment.unanswered_focus_request,
            attachment.granted_focus,
            show_tag,
            &fresh,
        );
        attachment.unanswered_focus_request = settled.unanswered;
        attachment.undrawn_pane = attachment.undrawn_pane.filter(|split| *split > show_tag);
        let (remove_now, mark_layout_gone) = decide_fresh_layout_removals(
            &attachment.panes,
            &fresh_leaves,
            |state: &AttachedState| state.ended.is_some(),
        );
        // One moved to another tab and back is here again.
        for (pane_id, state) in &mut attachment.panes {
            state.layout_gone = mark_layout_gone.contains(pane_id);
        }
        for pane_id in remove_now {
            if let Some(state) = attachment.panes.remove(&pane_id) {
                attachment.streams.remove(&state.stream);
            }
        }
        attachment.layout = fresh.layout;
        attachment.zoomed = fresh.zoomed;
        let was_current = current_pane_for_display(attachment);
        if let Some(state) = attachment.panes.get(&settled.current_pane) {
            attachment.current_pane = settled.current_pane;
            // Not by a click or a key here: a Return on its way was for the pane before.
            if was_current != settled.current_pane {
                state.seen.start_over();
            }
        }
        // One whose panes have changed is no longer there to drag.
        attachment.drag = attachment
            .drag
            .filter(|drag| drag.divider.ratio_in(&attachment.layout).is_some());
        follow_fill(attachment);
        declare_drawn_sizes(attachment);
        drive_drag(attachment);
        true
    }

    /// The other half of task.md's own "one reconciliation at a time" rule
    /// (`take_pending_cycle`'s own doc): called the moment a cycle reaches `Idle` again,
    /// whether by completing or by a soft failure - starts exactly one more cycle if one
    /// was queued behind it, never more than one regardless of how many qualifying events
    /// actually arrived while this one ran.
    fn maybe_start_pending_cycle(&mut self) {
        let Self::Attached(attachment) = self else {
            return;
        };
        if take_pending_cycle(&mut attachment.reconciliation_pending) {
            self.begin_reconciliation_cycle();
        }
    }
}

impl AppWindow {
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
    ///
    /// `a-window-to-work-in` task 03's own widening: with more than one pane now
    /// possible, "has this window's own model caught up" is a scenario-wide question, not
    /// one pane's - the *minimum* `seq` across every attached pane, so a capture-scenario
    /// still is never sampled before the *slowest* pane's own update has applied, not
    /// only the first one the map happens to hold (task.md's "Amended 2026-12-21 - every
    /// call site," the capture-tooling accessors bullet).
    #[must_use]
    pub fn last_applied_seq(&self) -> Option<u64> {
        match &self.phase {
            Phase::Attached(attachment) => attachment
                .panes
                .values()
                .map(|state| state.model.borrow().last_seq())
                .min(),
            Phase::Connecting | Phase::Disconnected(_) => None,
        }
    }

    /// Whether this window's own `Scrollback` currently has a `pane.page` request
    /// outstanding - `None` before this window has attached to anything. A second,
    /// disclosed, narrow, read-only departure from R11, the same shape as [`Self::
    /// last_applied_seq`] and for the same reason (named on this task's own pull
    /// request): the capture harness's own scroll step needs to know when the request a
    /// scroll can trigger has been answered and applied, and nothing about that ever
    /// reaches the harness's own second connection - a `pane.page` reply travels only
    /// over this window's own attachment stream, matched by request id, never broadcast,
    /// unlike ordinary pane output.
    ///
    /// `a-window-to-work-in` task 03's own widening, the same reason as [`Self::
    /// last_applied_seq`]: `true` if *any* attached pane still has one outstanding, not
    /// only the first the map happens to hold.
    #[must_use]
    pub fn scrollback_request_in_flight(&self) -> Option<bool> {
        match &self.phase {
            Phase::Attached(attachment) => Some(
                attachment
                    .panes
                    .values()
                    .any(|state| state.scrollback.borrow().is_request_in_flight()),
            ),
            Phase::Connecting | Phase::Disconnected(_) => None,
        }
    }

    /// The tab's current pane as the server last told this window: at attach, then after each
    /// reconciliation and each answered focus request. While a focus request is unanswered it
    /// is still the pane before. `None` before this window has attached to anything, and while no
    /// session is open.
    ///
    /// Exposed, read-only, for the capture harness: its mouse steps name a cell of this pane
    /// (`pixel_for_cell`), and a key that acts on the tab is confirmed once this agrees with
    /// the server.
    #[must_use]
    pub fn current_pane_id(&self) -> Option<steg_sdk::PaneId> {
        match &self.phase {
            Phase::Attached(attachment) => attachment
                .ended_name
                .is_none()
                .then_some(attachment.current_pane),
            Phase::Connecting | Phase::Disconnected(_) => None,
        }
    }

    /// The session's tabs in the bar's order, and the one shown: `None` until the tabs have
    /// been read and every one has its title and ring, and every pane
    /// shown its caption. Read-only, for the capture harness.
    #[must_use]
    pub fn shown_tabs(&self) -> Option<(Vec<steg_sdk::TabId>, steg_sdk::TabId)> {
        let Phase::Attached(attachment) = &self.phase else {
            return None;
        };
        let drawn = |tab: &steg_sdk::TabRecord| {
            if tab.id == attachment.tab_id {
                return all_read(&attachment.records, &tab.layout);
            }
            (tab.label.is_some() || attachment.records.contains_key(&tab.current_pane))
                && tab
                    .shown_status
                    .is_none_or(|pane| has_status(&attachment.records, pane))
        };
        (!attachment.tabs.is_empty() && attachment.tabs.iter().all(drawn)).then(|| {
            let tabs = attachment.tabs.iter().map(|tab| tab.id).collect();
            (tabs, attachment.tab_id)
        })
    }

    /// The server's sessions in their order, and the one shown, if one is open. `None` until they
    /// have been read, and while another is on its way. Read-only, for the capture harness.
    #[must_use]
    pub fn shown_sessions(
        &self,
    ) -> Option<(Vec<steg_sdk::SessionId>, Option<steg_sdk::SessionId>)> {
        let Phase::Attached(attachment) = &self.phase else {
            return None;
        };
        let sessions = attachment.sessions.iter().map(|session| session.id);
        let shown = attachment
            .ended_name
            .is_none()
            .then_some(attachment.session_id);
        (!is_session_on_its_way(attachment)).then(|| (sessions.collect(), shown))
    }

    /// What is typed in the palette, or asked in it, and how many rows it lists, or `Some(None)`
    /// while it is closed. `None` until every pane it will list has been read, and before this window has
    /// attached to anything. Read-only, for the capture harness.
    #[must_use]
    pub fn shown_palette(&self) -> Option<Option<(String, usize)>> {
        let Phase::Attached(attachment) = &self.phase else {
            return None;
        };
        let Some(palette) = &attachment.palette else {
            return Some(None);
        };
        palette.shown().map(Some)
    }

    /// What is typed in the find field and what it says of what it found, or `Some(None)` while it
    /// is closed. `None` until it has done searching and the rows it went to have come, and before
    /// this window has attached to anything. Read-only, for the capture harness.
    #[must_use]
    pub fn shown_find(&self) -> Option<Option<(String, String)>> {
        let Phase::Attached(attachment) = &self.phase else {
            return None;
        };
        let Some(find) = &attachment.find else {
            return Some(None);
        };
        let is_done = attachment.find_call.is_none()
            && find.is_up_to_date()
            && self.scrollback_request_in_flight() == Some(false);
        is_done.then(|| {
            let count = find.count().unwrap_or_default();
            Some((find.typed().to_owned(), count))
        })
    }

    /// Whether every running pane drawn has the size last asked for it, so that a picture
    /// taken now shows no pane part way through a resize. Read-only, for the capture harness.
    #[must_use]
    pub fn panes_settled(&self) -> bool {
        let Phase::Attached(attachment) = &self.phase else {
            return false;
        };
        attachment.layout.leaves().iter().all(|pane_id| {
            attachment.panes.get(pane_id).is_some_and(|state| {
                let declared = state.declared_size.get();
                state.ended.is_some()
                    || state.model.borrow().size()
                        == steg_sdk::Size::new(declared.columns, declared.rows)
            })
        })
    }

    /// The pixel point at the top-left of grid cell `(column, row)` of `pane_id`'s own
    /// grid, in this window's own coordinate space - `None` before that pane's first
    /// paint (`last_bounds`'s own doc), before this window has attached to anything, or
    /// if `pane_id` names no pane this window has attached. A third, disclosed, narrow,
    /// read-only departure from R11, the same shape as [`Self::last_applied_seq`]/[`Self::
    /// scrollback_request_in_flight`] and for the same reason (named on task 10's own
    /// pull request): the capture harness's own mouse steps need a real pixel position for
    /// a named cell to dispatch a gesture gpui's own window would actually receive there,
    /// and nothing about this window's own metrics or painted bounds reaches the harness's
    /// second connection, or anywhere else public, otherwise. Plain arithmetic, the same
    /// formula `terminal_element::cell_origin` uses to place anything else on the grid -
    /// no setter, no way for a caller to change anything through it. `pane_id` is this
    /// task's own addition (task.md's own "Amended 2026-12-21 - every call site"): with
    /// more than one pane now possible, a scenario naming a cell must also name which
    /// pane's grid it is in, rather than this always meaning "the one entry."
    #[must_use]
    pub fn pixel_for_cell(
        &self,
        pane_id: steg_sdk::PaneId,
        column: u16,
        row: u16,
    ) -> Option<Point<Pixels>> {
        let Phase::Attached(attachment) = &self.phase else {
            return None;
        };
        let state = attachment.panes.get(&pane_id)?;
        let bounds = state.last_bounds.get()?;
        Some(gpui::point(
            bounds.origin.x + state.metrics.cell_width * f32::from(column),
            bounds.origin.y + state.metrics.line_height * f32::from(row),
        ))
    }

    /// Stops the one connection's client and writer ([`end_attachment`]'s own doc: there
    /// is never more than one pair to end, regardless of how many panes share it) - and,
    /// if the startup thread hasn't resolved yet, marks it cancelled and lets go of it -
    /// called from `on_window_should_close`, so closing the window never blocks the main
    /// thread on a thread that might still be running (startup.rs's module doc: a thread
    /// this side cannot be sure of unblocking must not be joined here). `interrupt` ends
    /// it sooner if it already has a socket to shut down, but either way the thread
    /// finishes on its own - bounded by its own read timeout once connected, or by
    /// `connect_timeout` while still inside `connect()`'s own retry loop - never by this
    /// call waiting for it. If `apply_startup_result` already ran, `startup_thread` is
    /// already `None` and this is a no-op for it.
    fn teardown(&mut self) {
        startup::interrupt(&self.startup_shutdown);
        drop(self.startup_thread.take());
        if let Phase::Attached(attachment) = &mut self.phase {
            end_attachment(&mut attachment.client, &mut attachment.writer);
        }
    }

    /// The resize coalescer's own window-level half (TASK-1.121 plan §4): computes every
    /// attached pane's own grid size, from that pane's own rectangle, and, for each one
    /// that differs from what was last actually declared, declares it - `a-window-to-
    /// work-in` task 03's own "all panes, iterated" call site (task.md's own "Amended
    /// 2026-12-21 - every call site"). A no-op before attachment (nothing to declare for
    /// yet) - registered as a `Subscription` only once attached (`apply_startup_result`),
    /// so this is reachable only while `Phase::Attached` anyway; the `let else` is
    /// defensive, not expected.
    fn on_resize(&mut self, window: &mut Window) {
        self.lay_out_panes(window.viewport_size());
    }

    /// [`Self::on_resize`] for a window of size `viewport`.
    fn lay_out_panes(&mut self, viewport: gpui::Size<Pixels>) {
        let bar = self.bar();
        let Phase::Attached(attachment) = &mut self.phase else {
            return;
        };
        // R2/R3, the same composition `apply_startup_result` uses: `PANE_GAP.resting` is
        // consumed entirely by `pane_rectangles`, both at the window's own edge and at
        // every split boundary - each pane's own `padded_bounds` call below composes the
        // content padding alone.
        let content = tabs::pane_area(viewport, bar);
        // `a-window-to-work-in` task 11: cached here for reconciliation's own completion
        // step, which has no `&mut Window` of its own to read this from directly
        // (`Attachment::content`'s own doc).
        attachment.content.set(content);
        attachment.writer.gather();
        declare_drawn_sizes(attachment);
        attachment.writer.send_gathered();
    }

    /// The raw key path (TASK-1.121 plan §1): `keys::key_to_bytes` over the keystroke's own
    /// three public fields, sent if it maps to anything. Stops propagation exactly when it
    /// does - the one invariant that guarantees a keystroke this maps never also reaches
    /// `replace_text_in_range` (`keys.rs`'s own doc comment on the dedup rule GPUI's own
    /// macOS backend already enforces).
    ///
    /// The palette is asked before anything else, while it is open and just after. What it has no
    /// use for is still consumed: macOS would hand the same key to the input method, which could
    /// give it back as text once the palette has closed.
    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let was_seen = self.phase.has_seen_offer(self.clock.now());
        self.see_offers_afresh(cx);
        if self.phase.is_spent(&event.keystroke, event.is_held) {
            cx.stop_propagation();
            return;
        }
        // Ahead of everything else: while a name is edited no key reaches a program.
        if !self.renaming.is_closed() {
            self.on_rename_key(event, cx);
            return;
        }
        if self.phase.palette().is_some() {
            self.on_palette_key(event, cx);
            return;
        }
        // One that opens the palette closes the find field, below.
        if self.phase.find().is_some() && palette::opened_by(&event.keystroke).is_none() {
            self.on_find_key(event, cx);
            return;
        }
        if let Some(key) = palette::opened_by(&event.keystroke) {
            if !event.is_held {
                self.minding_composition(|this| {
                    this.phase.open_palette();
                    this.phase.press_palette_key(key);
                });
                cx.notify();
            }
            cx.stop_propagation();
            return;
        }
        // TASK-1.127, AC#2: a key press shows the cursor whole at once and restarts the
        // fade cycle - every key reaching this handler, the paste gesture included, not
        // only the ones `key_to_bytes` maps to something; `cx.notify()` is what actually
        // paints the whole cursor this frame rather than waiting for whatever the key
        // itself does next (a server round trip, or nothing at all for an unbound key).
        if let Some(state) = self.phase.current_pane()
            && state.ended.is_none()
        {
            state.cursor_fade.borrow_mut().show_whole();
            cx.notify();
        }
        let keystroke = &event.keystroke;
        // A bound key is always consumed, even when there is nothing for it to act on, or nothing
        // on the clipboard.
        if let Some(action) = action_for(keystroke) {
            self.run(action, event.is_held, cx);
            cx.stop_propagation();
            return;
        }
        let is_composing = self.ime.marked_range_utf16().is_some();
        if self.phase.press_return(event, is_composing, was_seen) {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if self.phase.type_key(keystroke) {
            cx.stop_propagation();
        }
    }

    /// Something was typed. The offers are drawn again, as that is what they are counted from.
    fn see_offers_afresh(&self, cx: &mut Context<Self>) {
        if self.phase.see_offers_afresh() {
            cx.notify();
        }
    }

    /// Does `action`, for a key or a row of the palette, once that has closed. `is_held` is a key
    /// repeating.
    fn run(&mut self, action: Action, is_held: bool, cx: &mut Context<Self>) {
        match action {
            Action::Copy => {
                // The view and the selection stay as they are, and an ended pane's text can
                // still be copied.
                if let Some(text) = self.phase.text_to_copy() {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                }
            }
            Action::Paste => {
                let text = cx.read_from_clipboard().and_then(|item| item.text());
                self.phase.paste(text.as_deref());
                cx.notify();
            }
            Action::Find => {
                if !is_held {
                    self.minding_composition(|this| this.phase.open_find());
                    cx.notify();
                }
            }
            Action::Scroll(action) => {
                if self.minding_composition(|this| this.phase.move_view(action, is_held)) {
                    cx.notify();
                }
            }
            // Either lets go of a border being dragged, which is drawn.
            Action::Tab(action) => {
                self.minding_composition(|this| this.phase.act_on_tabs(action, is_held));
                cx.notify();
            }
            Action::Session(action) => {
                self.minding_composition(|this| this.phase.act_on_sessions(action, is_held));
                cx.notify();
            }
            // A held key steps.
            Action::TextSize(action) => {
                let in_force = self.terminal_font.size();
                self.minding_composition(|this| this.phase.change_text_size(action, in_force));
                cx.notify();
            }
            Action::NewTab
            | Action::CloseTab
            | Action::RenameTab
            | Action::NewSession
            | Action::SetSessionColour
            | Action::RenameSession
            | Action::EndSession
            | Action::SetTheme
            | Action::SetScrollback
            | Action::SetTerminalTheme(_)
            | Action::SetProgramClipboard
            | Action::SetOptionKey
            | Action::SetCursorAnimation
            | Action::MoveBar(_)
            | Action::SetBarPosition
                if is_held => {}
            Action::NewTab => {
                self.minding_composition(|this| this.phase.new_tab());
                cx.notify();
            }
            Action::RenameTab => {
                self.minding_composition(Self::open_rename);
                cx.notify();
            }
            Action::RenameSession => {
                self.minding_composition(Self::open_session_rename);
                cx.notify();
            }
            Action::CloseTab => {
                self.phase.close_shown_tab();
                cx.notify();
            }
            Action::EndSession => {
                self.minding_composition(|this| this.phase.ask_to_end_open_session());
                cx.notify();
            }
            Action::SetSessionColour => {
                self.minding_composition(|this| this.phase.ask_session_colour());
                cx.notify();
            }
            Action::SetTheme => {
                self.minding_composition(|this| this.phase.ask_theme());
                cx.notify();
            }
            Action::SetScrollback => {
                self.minding_composition(|this| this.phase.ask_scrollback());
                cx.notify();
            }
            Action::SetTerminalTheme(appearance) => {
                self.minding_composition(|this| this.phase.ask_terminal_theme(appearance));
                cx.notify();
            }
            Action::SetProgramClipboard => {
                self.minding_composition(|this| {
                    this.phase.ask_setting(&clipboard_setting::CHOICES);
                });
                cx.notify();
            }
            Action::SetOptionKey => {
                self.minding_composition(|this| this.phase.ask_setting(&option_key::CHOICES));
                cx.notify();
            }
            Action::SetCursorAnimation => {
                self.minding_composition(|this| this.phase.ask_setting(&CURSOR_ANIMATION_CHOICES));
                cx.notify();
            }
            Action::MoveBar(position) => {
                self.minding_composition(|this| this.phase.move_bar(position));
                cx.notify();
            }
            Action::SetBarPosition => {
                self.minding_composition(|this| this.phase.ask_setting(&bar_setting::CHOICES));
                cx.notify();
            }
            Action::NewSession => {
                self.minding_composition(|this| this.phase.new_session());
                cx.notify();
            }
            Action::Pane(action) => {
                if self.minding_composition(|this| this.phase.act(action, is_held)) {
                    cx.notify();
                }
            }
        }
    }

    /// A key while the find field is open. Only one an input method needs is passed on. Another of
    /// steg's shortcuts closes the field, in the function that then does it.
    fn on_find_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let is_composing = self.ime.marked_range_utf16().is_some();
        match find::meaning(&event.keystroke, event.is_held, is_composing) {
            find::Key::ForInputMethod => return,
            find::Key::EndComposition => self.drop_composition(),
            // A paste goes into the field once, however long the key is held.
            find::Key::Shortcut(Action::Paste) if event.is_held => {}
            find::Key::Shortcut(action) => self.run(action, event.is_held, cx),
            key @ (find::Key::Text(_)
            | find::Key::Backspace
            | find::Key::Step { .. }
            | find::Key::Close
            | find::Key::Nothing) => {
                self.minding_composition(|this| this.phase.press_find_key(&key, event.is_held));
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// A key while the palette is open. Only one an input method needs is passed on.
    fn on_palette_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let now = self.clock.now();
        let is_heard = |palette: &Palette| palette.hears(now);
        if !self.phase.palette().is_some_and(is_heard) {
            self.phase.ignore_key();
            cx.stop_propagation();
            return;
        }
        let is_composing = self.ime.marked_range_utf16().is_some();
        match palette::meaning(&event.keystroke, event.is_held, is_composing) {
            // Where nothing can be typed there is nothing to compose.
            palette::Key::ForInputMethod => {
                if self.phase.palette().is_some_and(Palette::takes_text) {
                    return;
                }
            }
            palette::Key::EndComposition => self.drop_composition(),
            palette::Key::Paste => {
                let text = cx.read_from_clipboard().and_then(|item| item.text());
                self.phase.paste(text.as_deref());
            }
            key @ (palette::Key::Text(_)
            | palette::Key::Backspace
            | palette::Key::Up
            | palette::Key::Down
            | palette::Key::Choose
            | palette::Key::Close
            | palette::Key::Clear
            | palette::Key::Actions
            | palette::Key::Settings
            | palette::Key::Nothing) => {
                let action = self.minding_composition(|this| this.phase.press_palette_key(key));
                if let Some(action) = action {
                    self.run(action, false, cx);
                }
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn on_key_up(&mut self, event: &KeyUpEvent, _window: &mut Window, _cx: &mut Context<Self>) {
        self.phase.key_let_go(&event.keystroke.key);
        if let Renaming::KeyboardHeld { spent } = &mut self.renaming {
            spent.take_if(|down| *down == event.keystroke.key);
        }
    }

    /// The wheel or a trackpad: what it does, and to which pane, is [`Phase::scroll`]'s.
    fn on_scroll(&mut self, event: &ScrollEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(repaint) = self.phase.scroll(event) else {
            return;
        };
        cx.stop_propagation();
        if repaint {
            cx.notify();
        }
    }

    /// A mouse button going down (R5's event half; R6's "select" case) - what it does to the
    /// pane it lands in is [`press_in_pane`]'s. Takes
    /// keyboard focus explicitly, before stopping propagation (the same review's other
    /// half of that nit: gpui's own click-to-focus listener, registered on this same
    /// `track_focus`-ed element, runs *after* this one in the bubble phase's own
    /// reverse-registration order, confirmed directly against the pinned source - an
    /// unconditional `stop_propagation` would otherwise skip it, harmless only as long as
    /// nothing else in this window is ever focusable). Still the one place a press is
    /// recognised at all - the drag and the release that may follow it are handled by
    /// window-level listeners instead (`terminal_element::terminal`'s own doc, this
    /// task's own review round 3, the second Important finding's own fix: `Window::
    /// capture_pointer` captured the wrong hitbox entirely, since the listeners it was
    /// meant to keep alive live on a different element than the one whose id was
    /// captured, and would have gone stale after one repaint regardless. Dropped outright,
    /// not fixed - gpui gives no way to capture a *different* element's hitbox than the
    /// one inserted in the same prepaint, so there was no correct id for this call to
    /// capture with). The press itself, and which pane it is for, is [`Phase::press`].
    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let had_find = self.phase.find().is_some();
        let pressed = self.minding_composition(|this| this.phase.press(event));
        if had_find && self.phase.find().is_none() {
            cx.notify();
        }
        if pressed.handled {
            window.focus(&self.focus_handle, cx);
            cx.stop_propagation();
        }
        if pressed.repaint {
            cx.notify();
        }
    }

    /// A mouse button coming up - a window-level listener (`terminal_element::terminal`'s
    /// own doc, task 10's own review round 3), not an element one: gpui keeps delivering
    /// move/up events to the window that received the matching press even once the
    /// pointer has left it (confirmed macOS behaviour, named on this pull request), so no
    /// hitbox or capture is needed - only this struct's own `PointerCapture::is_held` gate
    /// (reached via `release` answering `Some`, below). Reports using whichever mode the
    /// matching press itself went out under (`PointerCapture::release`'s own doc), never a
    /// fresh `mouse::decide` call: a press/release pair must stay symmetric, or the
    /// program is left believing a button it never released is still down - the Important
    /// finding this task's second pull request fixed (for the wrong hitbox; this pull
    /// request fixes the fix). Nothing to do if `button` does not match whatever
    /// `on_mouse_down` captured - `PointerCapture::release`'s own doc on that and "nothing
    /// held at all" answering the same way. Never stops propagation (orchestrator's own
    /// decision: a window-level listener has no sibling element-level one left to race
    /// against for this event type any more, so there is nothing to claim exclusively).
    pub(crate) fn on_mouse_up(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        if self.phase.held_divider().is_some() {
            if event.button == gpui::MouseButton::Left {
                self.phase.drag_divider(event.position, false);
                cx.notify();
            }
            return;
        }
        let Some(repaint) = self.phase.release_pointer(event) else {
            return;
        };
        self.drag_scroll = None;
        if repaint {
            cx.notify();
        }
    }

    /// The pointer moving while a button is held - a drag (R5's event half; R6's "select"
    /// case), decided by [`drag_in_pane`]. A window-level listener, the same shape and for the
    /// same reason as `on_mouse_up`'s own doc. Only ever acts for a gesture `on_mouse_down`
    /// already took: a plain hover, or a drag from a press that was refused, does nothing.
    /// Never stops propagation, the same reason `on_mouse_up` does not.
    pub(crate) fn on_mouse_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        // With no button down the release never arrived, and the border stays where it is.
        let is_held = event.pressed_button == Some(gpui::MouseButton::Left);
        if let Some(repaint) = self.phase.drag_divider(event.position, is_held) {
            if repaint {
                cx.notify();
            }
            return;
        }
        let Some(repaint) = self.phase.move_pointer(event) else {
            return;
        };
        if repaint {
            cx.notify();
        }
        self.scroll_with_drag(event.position, cx);
    }

    /// Goes on scrolling for as long as a selection is dragged past the pane's edge, though the
    /// pointer is still and so says nothing. The design is silent on it;
    /// `a-terminal-to-use-every-day` C5 has a selection dragged up into scrollback.
    fn scroll_with_drag(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        self.drag_position = position;
        if self.phase.drag_past_edge(position).is_none() {
            self.drag_scroll = None;
            return;
        }
        if self.drag_scroll.is_some() {
            return;
        }
        self.drag_scroll = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(DRAG_SCROLL).await;
                let goes_on = this.update(cx, |this, cx| {
                    let repaint = this.phase.scroll_drag(this.drag_position);
                    match repaint {
                        Some(true) => cx.notify(),
                        Some(false) => {}
                        None => this.drag_scroll = None,
                    }
                    repaint.is_some()
                });
                // An error is the window having closed.
                if !matches!(goes_on, Ok(true)) {
                    return;
                }
            }
        }));
    }
}

/// What a drag or a release owes: bytes for the pane's program, and whether to repaint.
#[derive(Debug, Default, PartialEq, Eq)]
struct GestureEffect {
    report: Option<Vec<u8>>,
    repaint: bool,
}

/// The mouse mode its program is reported to in. A program that has ended cannot be told,
/// whatever mode it left on.
fn mouse_mode(state: &AttachedState) -> Option<steg_sdk::MouseMode> {
    state
        .model
        .borrow()
        .mouse()
        .filter(|_| state.ended.is_none())
}

/// A button going down in the current pane. Returns whether to repaint.
///
/// A left press always clears the pane's selection, even when the press belongs to the
/// program, and one the app keeps starts a new selection. That one may land in the margin and
/// takes the nearest drawn cell, so a line can be selected from its very edge. Every other
/// press outside the grid is refused, as nothing can be reported there.
fn press_in_pane(state: &mut AttachedState, event: &MouseDownEvent) -> bool {
    let is_left = event.button == gpui::MouseButton::Left;
    let cleared = is_left && state.selection.borrow_mut().take().is_some();
    let Some(bounds) = state.last_bounds.get() else {
        return cleared;
    };
    let mode = mouse_mode(state);
    let alternate_screen = state.model.borrow().alternate_screen();
    let decision = mouse::decide(
        Gesture::Button,
        mode,
        alternate_screen,
        event.modifiers.shift,
    );
    let reported = mode.filter(|_| decision == Decision::Report);
    let selects = is_left && decision == Decision::Select;
    let cell = if selects {
        Some(nearest_cell(state, event.position, drawn_rows(state)))
    } else {
        metrics::cell_at_point(
            event.position,
            bounds,
            state.metrics.cell_width,
            state.metrics.line_height,
        )
    };
    let (Some(cell), Some(button)) = (cell, mouse_button_for_gpui(event.button)) else {
        return cleared;
    };
    state.pointer_capture.press(button, cell, reported);
    if !selects {
        return cleared;
    }
    let begun = Selection::start(
        cell_point(state, cell),
        Granularity::from_click_count(event.click_count),
        &ScreenRows::new(&state.model.borrow(), &state.scrollback.borrow()),
    );
    let (selection, waiting) = match begun {
        Some(Begun::Selected(selection)) => (Some(selection), None),
        Some(Begun::Waiting(pending)) => (None, Some(pending)),
        None => (None, None),
    };
    let selected = selection.is_some();
    *state.selection.borrow_mut() = selection;
    state.reaching.replace(waiting);
    cleared || selected
}

/// The pointer moving with a button held. It follows what the press decided, never the mode
/// or the Shift key of the moment: a selection stays one if Shift is let go, and a press the
/// program was told about never turns into one.
fn drag_in_pane(state: &mut AttachedState, event: &MouseMoveEvent) -> GestureEffect {
    let Some(button) = event.pressed_button else {
        // The release never arrived. Without this the wheel would go on moving the selection.
        if state.pointer_capture.selecting_cell().is_some() {
            state.pointer_capture.clear();
            reconcile_selection(state);
        }
        return GestureEffect::default();
    };
    let cell = cell_for_captured_event(state, event.position);
    if !state.pointer_capture.moved(cell) {
        return GestureEffect::default();
    }
    if state.pointer_capture.selecting_cell().is_some() {
        return GestureEffect {
            report: None,
            repaint: extend_selection(state, cell),
        };
    }
    let mode = mouse_mode(state);
    let alternate_screen = state.model.borrow().alternate_screen();
    let decision = mouse::decide(
        Gesture::Motion,
        mode,
        alternate_screen,
        event.modifiers.shift,
    );
    let report = mode
        .filter(|_| state.pointer_capture.is_reported() && decision == Decision::Report)
        .and_then(|mode| {
            mouse_report_bytes_for_cell(mouse::Action::Drag, button, event.modifiers, cell, mode)
        });
    GestureEffect {
        report,
        repaint: false,
    }
}

/// A button coming up. A reported press gets its release, in the mode it went out under; a
/// selection takes in the last cell and is then finished.
fn release_in_pane(state: &mut AttachedState, event: &MouseUpEvent) -> GestureEffect {
    let Some(button) = mouse_button_for_gpui(event.button) else {
        return GestureEffect::default();
    };
    // The clamped cell (`cell_for_captured_event`'s own doc): a release reached through the
    // window-level listener can land anywhere on screen, even outside this window entirely.
    let cell = cell_for_captured_event(state, event.position);
    let selecting = state.pointer_capture.selecting_cell();
    // The held button from here on: the one that came up may be named differently.
    let Some((button, cell, reported)) = state.pointer_capture.release(button, cell) else {
        return GestureEffect::default();
    };
    let repaint = selecting.is_some_and(|last| last != cell) && extend_selection(state, cell);
    if selecting.is_some() {
        reconcile_selection(state);
    }
    GestureEffect {
        report: reported.and_then(|mode| {
            mouse::mouse_report_bytes(
                mouse::Action::Release,
                Some(button),
                event.modifiers,
                cell.0.saturating_add(1),
                cell.1.saturating_add(1),
                mode,
            )
        }),
        repaint,
    }
}

/// How many rows the painter has room for (`terminal_element::terminal`), which is what
/// decides where a scrolled-back view starts. The model's own count before the first paint.
fn viewport_rows(state: &AttachedState) -> u16 {
    state.last_bounds.get().map_or_else(
        || state.model.borrow().row_count(),
        |bounds| state.metrics.visible_rows(bounds, u16::MAX),
    )
}

/// How many rows of text are drawn right now. A scrolled-back view fills the pane, so this can
/// be more than the grid has, when another client declared a smaller size.
fn drawn_rows(state: &AttachedState) -> u16 {
    let viewport = viewport_rows(state);
    let (model, scrollback) = (state.model.borrow(), state.scrollback.borrow());
    let rows = scrollback.rows_to_draw(model.top_row(), model.rows(), viewport);
    u16::try_from(rows.len()).map_or(viewport, |drawn| drawn.min(viewport))
}

/// The row drawn at the top of the pane right now.
fn view_top(state: &AttachedState) -> steg_sdk::RowId {
    let top_row = state.model.borrow().top_row();
    state
        .scrollback
        .borrow()
        .view_top(top_row, viewport_rows(state))
}

/// The matches of `find` in what `state` draws, or is about to: how much that is may change as it
/// is laid out, by less than a screen.
fn shown_matches(state: &AttachedState, find: &Find) -> Vec<(steg_sdk::FindMatch, bool)> {
    let top = view_top(state);
    let last = steg_sdk::RowId {
        offset: top.offset + u64::from(viewport_rows(state)) * 2,
        ..top
    };
    find.shown(top, last)
}

/// The cell of text drawn at a `(column, row)` cell of the screen.
fn cell_point(state: &AttachedState, (column, row): (u16, u16)) -> CellPoint {
    let top = view_top(state);
    CellPoint {
        row: steg_sdk::RowId {
            offset: top.offset + u64::from(row),
            ..top
        },
        column,
    }
}

/// Takes the pane's selection to the text drawn at `cell`. Returns whether it changed.
fn extend_selection(state: &AttachedState, cell: (u16, u16)) -> bool {
    let to = cell_point(state, cell);
    let (model, scrollback) = (state.model.borrow(), state.scrollback.borrow());
    if let Some(pending) = state.reaching.borrow_mut().as_mut() {
        pending.target = to;
        return false;
    }
    state
        .selection
        .borrow_mut()
        .as_mut()
        .is_some_and(|selection| selection.extend(to, &ScreenRows::new(&model, &scrollback)))
}

/// Brings the pane's selection, or the press waiting to make one, up to date with rows that
/// have changed, and drops it if its text is gone. Returns whether the waiting one was made.
fn reconcile_selection(state: &AttachedState) -> bool {
    let dragging = state.pointer_capture.selecting_cell().is_some();
    let (model, scrollback) = (state.model.borrow(), state.scrollback.borrow());
    let screen = ScreenRows::new(&model, &scrollback);
    let mut selection = state.selection.borrow_mut();
    if selection
        .as_mut()
        .is_some_and(|selection| !selection.observe(&screen, dragging))
    {
        *selection = None;
    }
    let mut reaching = state.reaching.borrow_mut();
    let Some(pending) = reaching.as_mut() else {
        return false;
    };
    if !pending.observe(&screen) {
        *reaching = None;
        return false;
    }
    let Some(made) = pending.resolve(&screen) else {
        return false;
    };
    *reaching = None;
    *selection = Some(made);
    true
}

/// Asks for the page each pane's gesture wants, if none is already on its way. These are
/// requests of their own: the scrollback's one request and the view are left alone.
fn drive_reaches(attachment: &mut Attachment) {
    let Attachment {
        panes,
        writer,
        next_call_tag,
        ..
    } = attachment;
    for state in panes.values() {
        let (model, scrollback) = (state.model.borrow(), state.scrollback.borrow());
        let screen = ScreenRows::new(&model, &scrollback);
        let mut ask = |gathered: &mut Gathered| {
            let Some((first, rows)) = gathered.next_request(&screen) else {
                return;
            };
            let tag = next_call_tag.get();
            next_call_tag.set(tag + 1);
            let params = Map::from_iter([
                ("target".to_owned(), Value::from(state.pane_target.clone())),
                ("epoch".to_owned(), Value::from(first.epoch)),
                ("offset".to_owned(), Value::from(first.offset)),
                ("rows".to_owned(), Value::from(rows)),
            ]);
            writer.call(tag, "pane.page".to_owned(), params);
            gathered.asked(tag, first, rows);
        };
        if let Some(pending) = state.reaching.borrow_mut().as_mut() {
            ask(&mut pending.gathered);
        }
        if let Some(selection) = state.selection.borrow_mut().as_mut() {
            ask(&mut selection.gathered);
        }
    }
}

/// Folds in the page one pane's gesture asked for, if `tag` is one. Returns whether it was.
fn take_reach_page(
    state: &AttachedState,
    tag: CallTag,
    result: &Result<Value, steg_sdk::ApiError>,
) -> bool {
    let page = || {
        let value = result.as_ref().ok()?;
        serde_json::from_value::<steg_sdk::Page>(value.clone()).ok()
    };
    {
        let (model, scrollback) = (state.model.borrow(), state.scrollback.borrow());
        let screen = ScreenRows::new(&model, &scrollback);
        let mut reaching = state.reaching.borrow_mut();
        let mut selection = state.selection.borrow_mut();
        if let Some(pending) = reaching
            .as_mut()
            .filter(|pending| pending.gathered.is_waiting_for(tag))
        {
            match page() {
                Some(page) => pending.gathered.landed(page, &screen),
                None => *reaching = None,
            }
        } else if let Some(selection) = selection
            .as_mut()
            .filter(|selection| selection.gathered.is_waiting_for(tag))
        {
            match page() {
                Some(page) => {
                    selection.gathered.landed(page, &screen);
                    selection.observe(&screen, state.pointer_capture.selecting_cell().is_some());
                }
                None => selection.gathered.refused(),
            }
        } else {
            return false;
        }
    }
    reconcile_selection(state);
    true
}

/// Takes a dragged selection to the text now under a still pointer, if the view has moved
/// since it started at `before`. Never called for output: that would add lines to a
/// selection nobody moved. The new view may draw fewer rows, and an end left below them would
/// take in the next lines of output.
fn follow_view(state: &AttachedState, before: steg_sdk::RowId) -> bool {
    view_top(state) != before
        && state
            .pointer_capture
            .selecting_cell()
            .is_some_and(|(column, row)| {
                let last = drawn_rows(state).saturating_sub(1);
                extend_selection(state, (column, row.min(last)))
            })
}

/// Folds one screen update into everything that reads the screen. The model goes first,
/// because the rest compare against what it now holds.
fn apply_update(state: &mut AttachedState, update: steg_sdk::ScreenUpdate) {
    state.model.borrow_mut().apply(update);
    let mouse_mode = {
        let model = state.model.borrow();
        // `Scrollback::observe_screen` is kept in step here, on every update: an epoch
        // change, `oldest_row` advancing past the anchor and the alternate screen all get
        // noticed as they happen, not from `on_scroll` alone.
        state.scrollback.borrow_mut().observe_screen(
            model.top_row(),
            model.oldest_row(),
            model.alternate_screen(),
        );
        model.mouse()
    };
    // Only the mode going `None` outright, not every tracking-level change (task 10).
    if mouse_mode.is_none() {
        state.pointer_capture.clear_reported();
    }
    reconcile_selection(state);
}

/// Folds one landed page of history into the scrollback and the selection.
fn apply_page_reply(state: &mut AttachedState, page: steg_sdk::Page) {
    let before = view_top(state);
    let visible_rows = visible_rows_for(state);
    state.scrollback.borrow_mut().apply_page(page, visible_rows);
    reconcile_selection(state);
    follow_view(state, before);
}

/// Re-drives [`Scrollback::fetch_decision`] and issues the request it returns, if any -
/// the one place every event that can change the answer (a scroll, a landed reply, a
/// screen update) goes through (round 2's own item 2, answering the second review round's
/// Important finding: `fetch_decision` used to be driven from `on_scroll` alone, so a
/// tick the one-at-a-time guard refused was never revisited once the gesture itself
/// stopped). A pane whose program has ended still fetches: the server keeps its history until
/// the pane is closed.
fn drive_fetch(state: &mut AttachedState, writer: &mut Writer) {
    let (top_row, oldest_row) = {
        let model_ref = state.model.borrow();
        (model_ref.top_row(), model_ref.oldest_row())
    };
    let visible_rows = visible_rows_for(state);
    let decision = state
        .scrollback
        .borrow()
        .fetch_decision(top_row, oldest_row, visible_rows);
    if let Some((first, max_rows)) = decision {
        state.scrollback.borrow_mut().begin_fetch(first, max_rows);
        Scrollback::request_page(writer, state.stream, &state.pane_target, first, max_rows);
    }
}

/// How many rows of the grid the window is actually showing right now, the same bound
/// `paint_grid` itself crops to (`metrics.visible_rows`) - `None` only before the first
/// paint (`last_bounds`'s own doc), in which case the model's own full row count stands
/// in: nothing has been fetched yet either way, so there is nothing for this to gate that
/// the next real paint will not already correct.
fn visible_rows_for(state: &AttachedState) -> u16 {
    let row_count = state.model.borrow().row_count();
    state.last_bounds.get().map_or(row_count, |bounds| {
        state.metrics.visible_rows(bounds, row_count)
    })
}

/// The carry to accumulate this scroll event's own delta into (R3's trackpad case:
/// "accumulate to whole rows, do not lose or double-count"): a fresh gesture
/// (`TouchPhase::Started`) starts clean, discarding whatever an already-ended gesture
/// left over, rather than letting a stray fractional remainder from one gesture bleed
/// into an unrelated later one. `Moved`, `Ended` and `Cancelled` all continue the same
/// gesture's own running carry - `Ended`/`Cancelled` still need to fold in their own
/// final delta before this struct discards it.
fn carry_for_phase(phase: TouchPhase, previous_carry: f32) -> f32 {
    match phase {
        TouchPhase::Started => 0.0,
        TouchPhase::Moved | TouchPhase::Ended | TouchPhase::Cancelled => previous_carry,
    }
}

/// Accumulates one scroll event's own vertical delta, in rows, into `carry` - the pure
/// half of R3's trackpad case, taking plain `f32`s so it is testable with literal inputs
/// (`app.md`). Returns the whole rows to move now and the fractional remainder to carry
/// into the next event, so a slow trackpad drag's own sub-row deltas are never lost (the
/// remainder keeps accumulating) and never double-counted (each call's own `delta_rows`
/// is folded in exactly once, never replayed).
fn accumulate_scroll_rows(carry: f32, delta_rows: f32) -> (i64, f32) {
    let total = carry + delta_rows;
    let whole = total.trunc();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "one scroll event's own row delta never approaches i64::MAX"
    )]
    let whole_rows = whole as i64;
    (whole_rows, total - whole)
}

/// Moves steg's own scrollback view by one wheel/trackpad event's own delta - task 08's
/// own mechanism (R3), pulled into its own function so `on_scroll` can reach it from
/// either of its own two triggers: task 08's own plain gate, or task 10's own
/// Shift-overrides-an-active-mode case. `true` if the anchor actually moved, the same
/// `bool` `Scrollback::scroll_by` itself returns - `on_scroll`'s own callers decide
/// whether that means `cx.notify()`.
fn scroll_the_view(
    state: &mut AttachedState,
    writer: &mut Writer,
    event: &ScrollEvent,
    top_row: steg_sdk::RowId,
    oldest_row: steg_sdk::RowId,
) -> bool {
    // Only the vertical component: this app has no horizontal scroll to speak of, and
    // `ScrollDelta::pixel_delta` gives pixels for both axes in one call either way, so
    // there is nothing to gain from reading `.x` here too.
    let delta_pixels = event.delta.pixel_delta(state.metrics.line_height);
    let delta_rows = delta_pixels.y / state.metrics.line_height;
    let carry = carry_for_phase(event.touch_phase, state.scroll_carry.get());
    let (whole_rows, remainder) = accumulate_scroll_rows(carry, delta_rows);
    state.scroll_carry.set(remainder);
    if whole_rows == 0 {
        return false;
    }
    let moved = state
        .scrollback
        .borrow_mut()
        .scroll_by(whole_rows, top_row, oldest_row);
    // Round 2's own item 2: a scroll is one of the events that can change `fetch_
    // decision`'s own answer - re-driven through the same shared helper every other such
    // event goes through, not inlined here any more.
    drive_fetch(state, writer);
    moved
}

/// R6's own "no scrollback to scroll into" case: the alternate screen, with no mouse
/// reporting on - sends the pane's program one plain Up or Down key press (`keys::
/// key_to_bytes`'s own bare-arrow case, honouring `application_cursor_keys`) per whole row
/// this wheel event moved, in the same direction `scroll_the_view`'s own anchor would have
/// moved (`Scrollback::scroll_by`'s own doc: positive is further back into history, the
/// same direction other terminals already send Up for) - the direction every other
/// terminal already sends for this exact gesture. Shares `scroll_the_view`'s own
/// carry/accumulator state, so a trackpad's own fractional deltas are never lost or
/// double-counted here either, even though nothing is actually scrolled.
fn send_wheel_arrow_keys(state: &mut AttachedState, writer: &mut Writer, event: &ScrollEvent) {
    let delta_pixels = event.delta.pixel_delta(state.metrics.line_height);
    let delta_rows = delta_pixels.y / state.metrics.line_height;
    let carry = carry_for_phase(event.touch_phase, state.scroll_carry.get());
    let (whole_rows, remainder) = accumulate_scroll_rows(carry, delta_rows);
    state.scroll_carry.set(remainder);
    let application_cursor_keys = state.model.borrow().application_cursor_keys();
    if let Some(bytes) = arrow_key_bytes_for_whole_rows(whole_rows, application_cursor_keys) {
        writer.send_input(state.stream, bytes);
    }
}

/// `send_wheel_arrow_keys`'s own join with where `application_cursor_keys` comes from,
/// pulled into its own function so the threading has a test with no window at all (review
/// nit, task 10's second pull request: "gets a row in the unit table") - the same shape
/// `key_bytes_for_model` already is. `None` if `whole_rows` is `0` (nothing moved this
/// event) or `keys::key_to_bytes` has nothing to map "up"/"down" to (never happens in
/// practice - both are always mapped - but matched rather than assumed).
fn arrow_key_bytes_for_whole_rows(
    whole_rows: i64,
    application_cursor_keys: bool,
) -> Option<Vec<u8>> {
    if whole_rows == 0 {
        return None;
    }
    let key = if whole_rows > 0 { "up" } else { "down" };
    // An arrow with no modifier means the same under either value of `option-key`.
    let one_press = keys::key_to_bytes(
        key,
        None,
        Modifiers::none(),
        application_cursor_keys,
        // The keyboard protocol changes nothing about an arrow with no modifier.
        false,
        // Only the alternate screen is scrolled this way.
        true,
        OptionKey::default(),
    )?;
    let mut bytes = Vec::new();
    for _ in 0..whole_rows.unsigned_abs() {
        bytes.extend_from_slice(&one_press);
    }
    Some(bytes)
}

/// R5's own "wheel" case: the bytes to send for a wheel tick task 10's decision says to
/// report, one encoded report per whole row the wheel moved (the same accumulator
/// `scroll_the_view` and `send_wheel_arrow_keys` both use), concatenated in order -
/// `WheelUp` for a tick further back into history, `WheelDown` otherwise
/// (`Scrollback::scroll_by`'s own doc on the sign). `None` if nothing moved this event, if
/// no frame has painted this attachment's grid yet, or if the point falls outside it
/// (`metrics::cell_at_point`'s own doc) - a wheel tick with nowhere on the grid to place
/// its own position is not this task's to report.
fn wheel_report_bytes(
    state: &mut AttachedState,
    event: &ScrollEvent,
    mode: steg_sdk::MouseMode,
) -> Option<Vec<u8>> {
    let (bytes, carry) = wheel_report(
        state.last_bounds.get(),
        state.metrics.cell_width,
        state.metrics.line_height,
        event.position,
        event.delta,
        event.touch_phase,
        event.modifiers,
        state.scroll_carry.get(),
        mode,
    );
    state.scroll_carry.set(carry);
    bytes
}

/// `wheel_report_bytes`'s own pure half - no `gpui::Window`, no socket, so the carry fix
/// has a test with no window at all (review nit, task 10's second pull request). Returns
/// the bytes to send, if any, and the carry to store afterward: resolves `last_bounds`/
/// `cell_at_point` *before* ever touching `carry`, so a wheel tick that arrives before the
/// first paint, or whose position falls outside the grid, returns the *same* `carry` it
/// was given, untouched, with no bytes sent either - the bug the first version of this
/// function had, found on review: it updated the carry unconditionally, before either of
/// those two checks, so a tick that could not be reported still silently consumed the
/// accumulated row count.
#[expect(
    clippy::too_many_arguments,
    reason = "one argument per plain field the real gpui::ScrollEvent carries, plus the four pieces of state (bounds, metrics, carry, mode) that do not come from the event itself - bundling any of these into a struct would not make the function any more testable, only add a type whose only caller is this one"
)]
fn wheel_report(
    last_bounds: Option<Bounds<Pixels>>,
    cell_width: Pixels,
    line_height: Pixels,
    position: Point<Pixels>,
    delta: gpui::ScrollDelta,
    touch_phase: TouchPhase,
    modifiers: Modifiers,
    carry: f32,
    mode: steg_sdk::MouseMode,
) -> (Option<Vec<u8>>, f32) {
    let Some(bounds) = last_bounds else {
        return (None, carry);
    };
    let Some((column, row)) = metrics::cell_at_point(position, bounds, cell_width, line_height)
    else {
        return (None, carry);
    };
    let delta_pixels = delta.pixel_delta(line_height);
    let delta_rows = delta_pixels.y / line_height;
    let carry = carry_for_phase(touch_phase, carry);
    let (whole_rows, remainder) = accumulate_scroll_rows(carry, delta_rows);
    if whole_rows == 0 {
        return (None, remainder);
    }
    let button = if whole_rows > 0 {
        mouse::Button::WheelUp
    } else {
        mouse::Button::WheelDown
    };
    let mut bytes = Vec::new();
    for _ in 0..whole_rows.unsigned_abs() {
        let Some(one) = mouse::mouse_report_bytes(
            mouse::Action::Press,
            Some(button),
            modifiers,
            column.saturating_add(1),
            row.saturating_add(1),
            mode,
        ) else {
            return (None, remainder);
        };
        bytes.extend_from_slice(&one);
    }
    (Some(bytes), remainder)
}

/// `on_mouse_down`'s own report-building decision, pulled out pure (`a-window-to-work-in`
/// task 06, R7's own "never both" property, task.md's own words: "the hit-test's own
/// `Focus` outcome and an ordinary `MouseEvent` outcome must be two distinct results of
/// one call, never both for one mouse-down") - a `Focus` outcome answers `None`
/// structurally, never even consulting `mode`, so no mouse mode a clicked pane's own
/// program happens to have on can make a focusing click report anything; an `Ordinary`
/// outcome defers entirely to `mouse::decide`/`mouse_report_bytes_for_cell`, exactly the
/// computation `on_mouse_down` already made inline before this task.
fn mouse_down_report_bytes(
    outcome: MouseDownOutcome,
    mode: Option<steg_sdk::MouseMode>,
    alternate_screen: bool,
    button: gpui::MouseButton,
    modifiers: Modifiers,
    cell: (u16, u16),
) -> Option<Vec<u8>> {
    match outcome {
        MouseDownOutcome::Focus(_) => None,
        MouseDownOutcome::Ordinary(_) => {
            let decision = mouse::decide(Gesture::Button, mode, alternate_screen, modifiers.shift);
            if !matches!(decision, Decision::Report) {
                return None;
            }
            mode.and_then(|mode| {
                mouse_report_bytes_for_cell(mouse::Action::Press, button, modifiers, cell, mode)
            })
        }
    }
}

/// `on_mouse_down`'s own `gpui::MouseButton` -> `mouse::Button` mapping, R5's event half:
/// `None` for `gpui::MouseButton::Navigate`, which no publication this task found defines
/// an xterm byte sequence for (`mouse.rs`'s own module doc on the convention this task
/// encodes from).
fn mouse_button_for_gpui(button: gpui::MouseButton) -> Option<mouse::Button> {
    match button {
        gpui::MouseButton::Left => Some(mouse::Button::Left),
        gpui::MouseButton::Right => Some(mouse::Button::Right),
        gpui::MouseButton::Middle => Some(mouse::Button::Middle),
        gpui::MouseButton::Navigate(_) => None,
    }
}

/// The cell a move/release event's own `position` falls in while a button is held,
/// clamped to the nearest cell still on the grid (`metrics::cell_at_point_clamped`'s own
/// doc) instead of refused the way a press is (`metrics::cell_at_point`) - this task's own
/// decision: once a button is held, a move or a release can report a real position
/// anywhere on screen, even outside this window entirely, and xterm's own convention is
/// to clamp such a gesture to the nearest edge cell, never to drop it. A selection reaches
/// every row drawn ([`drawn_rows`]); a gesture the program is told about clamps to
/// `visible_rows_for(state)` - the viewport's own visible rows, the same bound the
/// painted grid itself crops to and the ordinary press path's own `bounds.contains`
/// implicitly caps to - never `Model::row_count()` directly (review nit, task 10's third
/// pull request: the model can carry more rows than the window currently shows, so
/// clamping to its own row count instead of what is actually painted could clamp a
/// release below the bottom of the real viewport). `(0, 0)` if no frame has painted this
/// attachment's grid yet - unreachable in practice (nothing is ever held for this to be
/// called about before the press that started it, which always requires `last_bounds` to
/// already be `Some`), kept as an honest fallback rather than a panic.
fn cell_for_captured_event(state: &AttachedState, position: Point<Pixels>) -> (u16, u16) {
    let rows = if state.pointer_capture.selecting_cell().is_some() {
        drawn_rows(state)
    } else {
        visible_rows_for(state)
    };
    nearest_cell(state, position, rows)
}

/// The cell of the pane's first `rows` rows that is nearest to `position`.
fn nearest_cell(state: &AttachedState, position: Point<Pixels>, rows: u16) -> (u16, u16) {
    let Some(bounds) = state.last_bounds.get() else {
        return (0, 0);
    };
    let max_columns = state.metrics.visible_columns(bounds);
    metrics::cell_at_point_clamped(
        position,
        bounds,
        state.metrics.cell_width,
        state.metrics.line_height,
        max_columns,
        rows,
    )
}

/// The bytes to send for a button-based gesture (a press, a release, or a drag) at
/// `cell` (0-based - `cell_at_point`/`cell_at_point_clamped`'s own convention), task 10's
/// own decision says to report (R5) - `None` if `button` has no xterm convention at all
/// (`mouse_button_for_gpui`'s own doc). Task 10's second pull request's own refactor: the
/// cell is now always resolved once by the caller (a press refuses one outside the grid;
/// a drag/release reached through a captured pointer clamps to the nearest edge cell
/// instead - `on_mouse_down`/`on_mouse_up`/`on_mouse_move`'s own doc), never recomputed
/// here a second time from a raw pixel position the way the first version of this
/// function did.
fn mouse_report_bytes_for_cell(
    action: mouse::Action,
    button: gpui::MouseButton,
    modifiers: Modifiers,
    cell: (u16, u16),
    mode: steg_sdk::MouseMode,
) -> Option<Vec<u8>> {
    let button = mouse_button_for_gpui(button)?;
    mouse::mouse_report_bytes(
        action,
        Some(button),
        modifiers,
        cell.0.saturating_add(1),
        cell.1.saturating_add(1),
        mode,
    )
}

/// `PointerCapture::force_release`'s own bytes, turned into a report - task 10's second
/// pull request, the Important finding's own fix: the window losing active status, the
/// pane's mouse mode turning off, or the pane ending, while a *reported* button is still
/// held. `None` either if nothing was held, or what was held was never reported in the
/// first place (`PointerCapture::force_release`'s own doc) - pure, no `gpui::Window`, so
/// it is testable the same way `mouse::mouse_report_bytes` itself already is; only *which*
/// of the three triggers calls it is window-touching glue (`handle_client_event`'s `Update`
/// and `Ended` arms, `Render::render`'s own activation check).
fn force_release_bytes(capture: &mut PointerCapture) -> Option<Vec<u8>> {
    let (button, cell, mode) = capture.force_release()?;
    let button = match button {
        mouse::Button::Left => gpui::MouseButton::Left,
        mouse::Button::Middle => gpui::MouseButton::Middle,
        mouse::Button::Right => gpui::MouseButton::Right,
        // A wheel is never `PointerCapture::press`ed (`on_scroll` never calls it - only
        // `on_mouse_down` does, for an ordinary button), so this is unreachable in
        // practice; matched rather than wildcarded (rust.md) since `mouse::Button` is a
        // closed set this crate owns.
        mouse::Button::WheelUp | mouse::Button::WheelDown => return None,
    };
    mouse_report_bytes_for_cell(
        mouse::Action::Release,
        button,
        Modifiers::none(),
        cell,
        mode,
    )
}

/// `Render::render`'s own force-release check, pulled out as its own pure function so "every
/// attached pane, not only the current one" has a test with no window (review finding on this
/// task's own pull request: the call site still read `current_pane_and_writer_mut`, the
/// single-pane accessor, contradicting task.md's own "Amended 2026-12-21 - every call site"
/// amendment, which puts this site - alongside `on_resize` - in the "all panes, iterated"
/// group, not the "current pane" one). Returns each stream whose own pane's pointer capture
/// was actually force-released, paired with the bytes to send for it - the caller (`Render::
/// render`) is the only window-touching glue left, handing each pair to the one shared
/// `Writer`.
fn force_release_every_pane(
    panes: &mut HashMap<steg_sdk::PaneId, AttachedState>,
) -> Vec<(u32, Vec<u8>)> {
    panes
        .values_mut()
        .filter_map(|state| {
            force_release_bytes(&mut state.pointer_capture).map(|bytes| (state.stream, bytes))
        })
        .collect()
}

/// `on_key_down`'s raw key path, joined with where `application_cursor_keys` (R10) and
/// `alternate_screen` come from: `Model`'s own accessors, read at the moment the key is handled,
/// rather than Step 6's literal `false` placeholder. Pulled out of the handler into its own
/// plain function - the same shape `app.md` asks any window-touching decision to have - so
/// this join itself has a test that runs without a window, not only `key_to_bytes` on its
/// own with a literal bool (`keys.rs`'s own tests already cover that half).
fn key_bytes_for_model(
    model: &Model,
    key: &str,
    key_char: Option<&str>,
    modifiers: Modifiers,
    option_key: OptionKey,
) -> Option<Vec<u8>> {
    keys::key_to_bytes(
        key,
        key_char,
        modifiers,
        model.application_cursor_keys(),
        model.disambiguate_keys(),
        model.alternate_screen(),
        option_key,
    )
}

/// `on_key_down`'s paste gesture, joined with where [`send_pasted_text`]'s third argument
/// (`bracketed_paste`, R11) comes from: `Model`'s own accessor, read at the moment the paste
/// is handled, rather than Step 6's literal `false` placeholder. The same extraction
/// [`key_bytes_for_model`] gets, for the same reason.
fn send_pasted_text_for_model(
    writer: &mut Writer,
    stream: u32,
    model: &Model,
    clipboard_text: Option<&str>,
) {
    send_pasted_text(writer, stream, clipboard_text, model.bracketed_paste());
}

/// The text Cmd-C hands to the clipboard, or `None` to leave the clipboard as it is.
fn text_to_copy(state: &AttachedState) -> Option<String> {
    state.selection.borrow().as_ref()?.text()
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
fn send_pasted_text(
    writer: &mut Writer,
    stream: u32,
    clipboard_text: Option<&str>,
    bracketed_paste: bool,
) {
    let bytes = pasted_bytes(clipboard_text.unwrap_or_default(), bracketed_paste);
    if !bytes.is_empty() {
        writer.send_input(stream, bytes);
    }
}

/// The bytes a paste of `text` sends: none, and no markers either, for an empty one.
fn pasted_bytes(text: &str, bracketed_paste: bool) -> Vec<u8> {
    if text.is_empty() {
        return Vec::new();
    }
    let text = wrap_bracketed_paste(text, bracketed_paste);
    ime::normalize_line_endings(&text).into_bytes()
}

impl EntityInputHandler for AppWindow {
    /// No editable text buffer exists for a pane (`ime.rs`'s own module doc) - an honest "nothing
    /// selectable" the IME already tolerates. The name field has one.
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let (text, within) = self.renaming.field()?.text_in(&range);
        *adjusted_range = Some(within);
        Some(text)
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let range = self.renaming.field()?.selection_utf16();
        Some(UTF16Selection {
            range,
            reversed: false,
        })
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
        match self.renaming.field() {
            Some(field) => field.marked_utf16(),
            None => self.ime.marked_range_utf16(),
        }
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.see_offers_afresh(cx);
        self.ime.unmark();
        if let Some(field) = self.renaming.field_mut() {
            field.unmark();
            cx.notify();
        }
    }

    /// Committed text - the one path a resolved composition or a plain, non-composing
    /// insert ever takes (`ime.rs`'s own doc on `ImeState::commit`).
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.see_offers_afresh(cx);
        let bytes = self.ime.commit(text);
        // The field's, or nobody's: not the pane's.
        if !self.renaming.is_closed() {
            if let Some(field) = self.renaming.field_mut() {
                field.replace(range, text);
            }
            cx.notify();
            return;
        }
        if self.phase.type_text_in_overlay(text) {
            cx.notify();
            return;
        }
        // TASK-1.127, AC#2: a committed IME composition is a key press too - the same
        // whole-cursor, restarted-cycle treatment `on_key_down`'s own raw key path gets.
        if let Some(state) = self.phase.current_pane()
            && state.ended.is_none()
        {
            state.cursor_fade.borrow_mut().show_whole();
        }
        self.phase.send_typed(bytes);
        cx.notify();
    }

    /// Marked (uncommitted) text: tracked so `is_composing` is real, sent nowhere (`ime.rs`'s
    /// own stated gap - no preview is drawn for it yet either).
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.see_offers_afresh(cx);
        self.ime.mark(new_text);
        if let Some(field) = self.renaming.field_mut() {
            field.mark(range, new_text, new_selected_range);
        }
        cx.notify();
    }

    /// The terminal's own current cursor cell, so the IME's candidate window anchors there
    /// rather than the window's origin - `None` only before the first paint (`terminal_
    /// element::terminal`'s own doc on `last_bounds`). The palette's own input while it is open, or
    /// the find field's.
    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        _element_bounds: Bounds<Pixels>,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        if !self.renaming.is_closed() {
            return self.rename_drawn.get();
        }
        if self.phase.palette().is_some() {
            return Some(palette::input_bounds(window.viewport_size()));
        }
        if let Some(find) = self.phase.find() {
            return find.drawn.get();
        }
        let state = self.phase.current_pane()?;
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

impl AppWindow {
    /// Declares the keyboard as the window's activation changes. A window another app covers
    /// draws no frame, so `render` alone would say nothing.
    fn watch_activation(window: &mut Window, cx: &mut Context<Self>) -> Subscription {
        cx.observe_window_activation(window, |this: &mut Self, window, _| {
            this.phase.declare_keyboard(window.is_window_active());
        })
    }
}

impl Focusable for AppWindow {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AppWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Task 10's own fix (the first Important finding): the window losing active
        // status while a *reported* button is still held must not leave the program
        // believing it is still down. Checked here because `render` runs again after any
        // activation change (the platform's own `on_active_status_change` callback always calls
        // `Window::refresh`, which marks the window dirty). Sent at most once per pane: `force_release` clears
        // the held state the moment it answers `Some` (`mouse::tests::force_release_sends_
        // the_release_at_most_once` proves the pure half of this directly), so a second
        // render while the window stays inactive finds nothing held and this is a no-op -
        // cheap on every ordinary render either way. `a-window-to-work-in` task 03's own
        // "all panes, iterated" call site (task.md's own "Amended 2026-12-21 - every call
        // site": "the force-release check itself costs nothing to run for every entry, and
        // doing so for every entry now is simpler to reason about than coupling its
        // correctness to that same, separately-changing routing decision") - fixed here
        // (review finding: this still read `current_pane_and_writer_mut`, the single-pane
        // accessor, contradicting both the task's own amendment and this pull request's own
        // text; see `force_release_every_pane`'s own window-less test for the proof).
        if !window.is_window_active()
            && let Phase::Attached(attachment) = &mut self.phase
        {
            for (stream, bytes) in force_release_every_pane(&mut attachment.panes) {
                attachment.writer.send_input(stream, bytes);
            }
        }
        // Here for a session newly shown, and by the activation observer for the rest.
        self.phase.declare_keyboard(window.is_window_active());
        // Read at every frame. `redraw_at` draws one when it is switched.
        cx.set_reduce_motion((self.accessibility.reduce_motion)());
        self.follow_font(window);
        self.follow_bar(window, cx);
        // After `follow_bar`, which may drop one: no frame need follow this one.
        if std::mem::take(&mut self.composition_dropped) {
            // Not here: the input method may call back into this window as it is told.
            cx.spawn(async |_, _| input_method::discard_composition())
                .detach();
        }
        self.keep_room_for_the_panes(cx);
        let open = match &self.phase {
            Phase::Attached(attachment) => attachment
                .sessions
                .iter()
                .find(|session| session.id == attachment.session_id),
            Phase::Connecting | Phase::Disconnected(_) => None,
        };
        let theme = sessions::theme(
            self.theme_setting.appearance(self.macos),
            open.map(|session| session.colour),
        );
        let theme = Rc::new(theme.with_outlines((self.accessibility.increase_contrast)()));
        let terminal = self
            .terminal_themes
            .drawn(theme.appearance(), theme.session());
        self.phase.declare_theme_colours(&terminal.theme);
        self.drawn_full_screen = window.is_fullscreen();
        let left = tabs::left_edge(self.drawn_full_screen);
        let strip = tabs::strip(cx.listener(|this: &mut Self, event, window, _| {
            this.press_on_strip(event, window);
        }));
        let bar_position = self.bar();
        let is_movable = self.phase.can_move_bar();
        let is_full_screen = self.drawn_full_screen;
        let hearing = Self::hear_first(cx);
        self.tooltip_places.clear();
        let tooltips = Self::draw_tooltips(Rc::clone(&theme), cx);
        // The strip alone, or the side bar with no rows until a server has listed them.
        let unconnected = |strip: gpui::Div| match bar_position {
            BarPosition::Top => strip.into_any_element(),
            BarPosition::Side => side_bar::render(
                strip,
                Vec::new(),
                &side_bar::Column::default(),
                None,
                false,
                false,
                is_full_screen,
                &self.tooltip_places,
                &Pointer::default(),
                &self.tab_focus,
                &theme,
                |_, _| steg_ui::atoms::status::Motion::STILL,
                |click| Self::bar_click(click, cx),
                |tab| Self::bar_tab_name_press(tab, cx),
                |session| Self::bar_row_name_press(session, cx),
                |spot| Self::bar_pointer(spot, cx),
                |_, _, _| {},
            ),
        };
        match &self.phase {
            Phase::Connecting => placeholder(&theme, "connecting…", hearing)
                .child(unconnected(strip))
                .child(tooltips),
            Phase::Disconnected(message) => {
                let mut lost = placeholder(&theme, &format!("disconnected: {message}"), hearing);
                // A keyboard held by the name field is let go by a key from here too.
                if !self.renaming.is_closed() {
                    lost = lost
                        .track_focus(&self.focus_handle)
                        .on_key_down(cx.listener(Self::on_key_down))
                        .on_key_up(cx.listener(Self::on_key_up));
                }
                lost.child(unconnected(strip)).child(tooltips)
            }
            // R2/R3/R4 (this intent's own spec): one terminal element per attached pane,
            // at the rectangle `layout::pane_rectangles` computes for it, in `Layout::
            // leaves()`'s own order (doc-15 R112) - `panes_in_layout_order`'s own doc on
            // why this is never `panes`'s own iteration order. The focused pane's own
            // lighter fill (R6) is task 05's, not this one's: every pane drawn here gets
            // the same fill, stated plainly on this task's own pull request rather than
            // silently left for that task to notice.
            Phase::Attached(attachment) => {
                let content = tabs::pane_area(window.viewport_size(), bar_position);
                // The colours of the hollow cursor and of an ended program's words, read
                // once for this frame from the theme the terminal theme was built with.
                let over = over_terminal(&terminal, &theme);
                // Task 10's own addition: `.on_mouse_down` takes one `gpui::MouseButton`
                // per fluent registration, with no "any button" form of its own
                // (confirmed directly against the pinned `gpui` source, `elements/div.rs`'s
                // own `InteractiveElement` trait) - `on_any_mouse_down` exists only on
                // `Interactivity` itself (R5 names "a click", not "a left click"), reached
                // here via `.interactivity()` on an otherwise-fluent chain, the same `mut`
                // binding `InteractiveElement::interactivity`'s own doc expects. One
                // window-level container, exactly as before this task - the input-routing
                // limitation stated on this pull request means which pane these three
                // handlers actually reach is `Phase::current_pane_and_writer_mut`'s own
                // call, not anything this element's own shape decides.
                //
                let mut container = div()
                    .size_full()
                    .bg(theme.ground(window.viewport_size()))
                    .track_focus(&self.focus_handle)
                    .capture_key_down(cx.listener(|this: &mut Self, _, window, cx| {
                        this.tell_tooltips(window, cx, |tooltips, _, _| tooltips.end());
                    }))
                    .on_key_down(cx.listener(Self::on_key_down))
                    .on_key_up(cx.listener(Self::on_key_up))
                    .on_scroll(cx.listener(Self::on_scroll))
                    .child(hearing);
                container
                    .interactivity()
                    .on_any_mouse_down(cx.listener(Self::on_mouse_down));
                let current_pane = current_pane_for_display(attachment);
                // Only the current pane's caption has buttons.
                self.caption_pointer
                    .retain(|button| button.pane == current_pane);
                let motion = self
                    .status_motion
                    .frame(&attachment.records, cx.reduce_motion());
                let layout = drawn_layout(attachment);
                let is_filled = drawn_fill(attachment).is_some();
                let takes_keys = self.renaming.is_closed()
                    && attachment.palette.is_none()
                    && attachment.find.is_none()
                    && attachment.hold.is_none();
                for (pane_id, rect, state) in panes_in_layout_order(
                    &layout,
                    content,
                    drawn_fill(attachment),
                    &attachment.panes,
                ) {
                    // `a-window-to-work-in` task 05 (R6): whether this pane is the one
                    // `current_pane_for_display` names - the fill (`terminal_element::
                    // terminal`'s own `pane_focused` parameter) and the cursor (through
                    // `paint_cursor`'s own, the same value) both read this, never a second,
                    // separately-computed flag.
                    let pane_focused = pane_is_current(pane_id, current_pane);
                    // Each pane's own rectangle, absolutely positioned inside the one
                    // window-level container above - never a second gap or inset applied
                    // here: `rect` already has `PANE_GAP.resting` consumed by `pane_
                    // rectangles` (R3), and the canvas paint closure inside `terminal_
                    // element::terminal` composes the content padding alone against
                    // whatever bounds this positioning gives it.
                    let positioned = div()
                        .absolute()
                        .left(rect.origin.x)
                        .top(rect.origin.y)
                        .w(rect.size.width)
                        .h(rect.size.height);
                    let caption::CaptionProps {
                        title,
                        directory,
                        status,
                        active,
                    } = caption::caption_props(
                        attachment.records.get(&pane_id),
                        pane_focused,
                        attachment.home.as_deref(),
                    );
                    // While another pane is on its way the field is drawn in the one still there.
                    let find = attachment.find.as_ref().filter(|_| pane_focused);
                    let highlights = find
                        .filter(|find| find.pane() == Some(pane_id))
                        .map(|find| terminal_element::Highlights {
                            matches: shown_matches(state, find),
                            fill: theme.fill_quiet(),
                            current_fill: theme.session(),
                            current_text: theme.surface_ground(),
                        });
                    let searching = find.map(|find| {
                        let button = |button, name, kind, named| {
                            let clicked =
                                cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                                    this.minding_composition(|this| {
                                        this.phase.click_in_find(button)
                                    });
                                    cx.notify();
                                });
                            let changed = cx.listener(
                                move |this: &mut Self, change: &PointerChange, _, cx| {
                                    this.find_pointer.apply(button, *change);
                                    cx.notify();
                                },
                            );
                            caption::find_button(
                                name,
                                kind,
                                self.tooltip_places.mark(named),
                                self.find_pointer.state(button),
                                &theme,
                                clicked,
                                changed,
                            )
                        };
                        pane_caption::searching(
                            title.clone(),
                            find.typed().to_owned(),
                            find.count().map(Into::into),
                            button(
                                find::Button::Next,
                                "next-match",
                                IconKind::ChevronDown,
                                tooltip::Button::NextMatch,
                            ),
                            button(
                                find::Button::Close,
                                "close-search",
                                IconKind::Close,
                                tooltip::Button::CloseSearch,
                            ),
                            Rc::clone(&find.drawn),
                            rect.size.width,
                            &theme,
                        )
                        .into_any_element()
                    });
                    let strip =
                        searching.unwrap_or_else(|| {
                            pane_caption::render(
                                title,
                                directory.map(Into::into),
                                active,
                                status.map(|status| {
                                    let moment = motion.bar(pane_id, status, rect.size.width);
                                    (tabs::ring(status), moment)
                                }),
                                |kind| {
                                    caption::button(
                                        kind,
                                        pane_id,
                                        self.caption_pointer,
                                        &self.tooltip_places,
                                        |direction| split_fits(attachment, pane_id, direction),
                                        is_filled,
                                        &theme,
                                        |button| {
                                            cx.listener(
                                        move |this: &mut Self, click: &ClickEvent, _, cx| {
                                            if this
                                                .phase
                                                .click_in_caption(button, click.click_count())
                                            {
                                                cx.notify();
                                            }
                                        },
                                    )
                                        },
                                        |button| {
                                            cx.listener(
                                        move |this: &mut Self, change: &PointerChange, _, cx| {
                                            this.caption_pointer.apply(button, *change);
                                            cx.notify();
                                        },
                                    )
                                        },
                                    )
                                },
                                rect.size.width,
                                &theme,
                            )
                            .into_any_element()
                        });
                    let element = terminal_element::terminal(
                        Rc::clone(&state.model),
                        Rc::clone(&state.scrollback),
                        Rc::clone(&state.selection),
                        highlights,
                        state.metrics.clone(),
                        terminal.theme,
                        over.hollow_cursor,
                        Rc::clone(&state.row_cache),
                        self.focus_handle.clone(),
                        cx.entity(),
                        Rc::clone(&state.last_bounds),
                        Rc::clone(&state.cursor_fade),
                        state.ended.is_some(),
                        end_to_say(attachment, state).map(|reason| {
                            let offer = offer(attachment, state);
                            terminal_element::EndWords {
                                first: describe_end(reason).into(),
                                second: offer.map(|offer| offer.words().into()),
                                colour: over.end_words,
                                seen: Rc::clone(&state.seen),
                                now: takes_keys.then(|| self.clock.now()),
                            }
                        }),
                        pane_focused,
                        self.cursor_animation_enabled,
                    );
                    // The strip is see-through, so the pane's own fill goes behind it. What is
                    // left under it is `caption::below_caption`. The strip rounds its own fill to
                    // match: GPUI's rounding does not clip a child.
                    let pane_element = positioned
                        .rounded(foundations::RADIUS_SURFACE)
                        .bg(pane_fill(pane_focused, &theme))
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(div().flex_none().child(strip))
                        .child(
                            // Under another theme the terminal area is filled, padding and
                            // all, and rounded with the pane, which does not clip it (R11).
                            div()
                                .flex_1()
                                .min_h(px(0.0))
                                .when_some(terminal.ground, |area, ground| {
                                    area.bg(ground).rounded_b(foundations::RADIUS_SURFACE)
                                })
                                .child(element),
                        )
                        .children(outline::render(
                            if pane_focused {
                                Around::Active
                            } else {
                                Around::Surface
                            },
                            foundations::RADIUS_SURFACE,
                            &theme,
                        ));
                    container = container.child(pane_element);
                }
                let no_session = attachment.ended_name.as_deref().map(|ended| {
                    empty::render(
                        ended,
                        !attachment.sessions.is_empty(),
                        bar_position,
                        self.empty_pointer.state(()),
                        &self.focus_handle,
                        cx.entity(),
                        &theme,
                        cx.listener(|this: &mut Self, event: &ClickEvent, _, cx| {
                            this.minding_composition(|this| {
                                this.phase
                                    .click_in_bar(tabs::Click::NewSession, event.click_count());
                            });
                            cx.notify();
                        }),
                        cx.listener(|this: &mut Self, change: &PointerChange, _, cx| {
                            this.empty_pointer.apply((), *change);
                            cx.notify();
                        }),
                    )
                });
                let is_open = no_session.is_none();
                self.empty_pointer.retain(|()| !is_open);
                container = container.children(no_session);
                let places = if is_open {
                    drawn_dividers(attachment)
                } else {
                    Vec::new()
                };
                self.divider_pointer
                    .retain(|divider| places.iter().any(|place| place.divider == divider));
                let held = self.phase.held_divider();
                // The outer split's last, over the ones inside it, as a press finds it first.
                for place in places.iter().rev() {
                    container = container.child(divider::handle(
                        place,
                        self.divider_pointer,
                        held,
                        &theme,
                        cx.listener({
                            let divider = place.divider;
                            move |this: &mut Self, change: &PointerChange, _, cx| {
                                this.divider_pointer.apply(divider, *change);
                                cx.notify();
                            }
                        }),
                    ));
                }
                // A chip clicked becomes the track, under a pointer that never left it. The
                // side bar's open row stays a row.
                self.tab_pointer.retain(|spot| match spot {
                    tabs::Spot::Session(id) => {
                        (bar_position == BarPosition::Side || id != attachment.session_id)
                            && attachment.sessions.iter().any(|session| session.id == id)
                    }
                    tabs::Spot::Tab(_)
                    | tabs::Spot::NewTab
                    | tabs::Spot::NewSession
                    | tabs::Spot::MoveBar
                    | tabs::Spot::Palette => true,
                });
                // Under the palette the pointer is on no tab.
                let is_over_tabs = self.held_tabs.is_over() && attachment.palette.is_none();
                let brought = (self.tab_row.brought(), self.side_column.brought());
                // Drawn before the tabs are known, so the panes never move.
                let container = if bar_position == BarPosition::Side {
                    let rows = side_bar::rows(
                        &attachment.sessions,
                        is_open.then_some(attachment.session_id),
                        &attachment.tabs,
                        is_open.then_some(attachment.tab_id),
                        &attachment.records,
                    );
                    self.side_column.lay(
                        &rows,
                        attachment.session_id,
                        window.viewport_size(),
                        is_full_screen,
                        self.held_tabs.is_over(),
                        &mut self.tab_pointer,
                        is_over_tabs.then(|| window.mouse_position()),
                        self.renaming.thing().as_ref(),
                    );
                    let side = side_bar::render(
                        strip,
                        rows,
                        &self.side_column,
                        name_edit(&self.renaming, &self.rename_drawn, cx),
                        true,
                        is_movable,
                        is_full_screen,
                        &self.tooltip_places,
                        &self.tab_pointer,
                        &self.tab_focus,
                        &theme,
                        |pane, status| motion.ring(pane, status),
                        |click| Self::bar_click(click, cx),
                        |tab| Self::bar_tab_name_press(tab, cx),
                        |session| Self::bar_row_name_press(session, cx),
                        |spot| Self::bar_pointer(spot, cx),
                        cx.listener(|this: &mut Self, event: &ScrollEvent, window, cx| {
                            let by = event.delta.pixel_delta(window.line_height());
                            if this.side_column.scroll(by) {
                                cx.notify();
                            }
                        }),
                    );
                    container.child(side)
                } else {
                    container.child(tabs::render(
                        strip,
                        &attachment.tabs,
                        is_open.then_some(attachment.tab_id),
                        &sessions::Measured::of(
                            &attachment.sessions,
                            attachment.session_id,
                            window,
                        ),
                        &mut self.held_tabs,
                        &mut self.tab_row,
                        name_edit(&self.renaming, &self.rename_drawn, cx),
                        &attachment.records,
                        &mut self.tab_pointer,
                        is_over_tabs.then(|| window.mouse_position()),
                        &self.tooltip_places,
                        window.viewport_size().width,
                        left,
                        is_movable,
                        &self.tab_focus,
                        &theme,
                        |title| sessions::shown_width(title, window),
                        |pane, status| motion.ring(pane, status),
                        |click| Self::bar_click(click, cx),
                        |tab| Self::bar_tab_name_press(tab, cx),
                        cx.listener(|this: &mut Self, event: &MouseDownEvent, _, cx| {
                            this.press_on_session_name(event.click_count, cx);
                        }),
                        |spot| Self::bar_pointer(spot, cx),
                        cx.listener(|this: &mut Self, event: &ScrollEvent, window, cx| {
                            let by = event.delta.pixel_delta(window.line_height());
                            if this.tab_row.scroll(by) {
                                cx.notify();
                            }
                        }),
                    ))
                };
                // The rest of a scroll would take the new current tab out of view again.
                if (self.tab_row.brought(), self.side_column.brought()) != brought {
                    self.scrolls.drop_the_bars();
                }
                let container = container.children(held.map(divider::cover));
                if attachment.find.is_none() {
                    self.find_pointer = Pointer::default();
                }
                if attachment.palette.is_none() {
                    self.palette_pointer = Pointer::default();
                }
                if let Some(palette) = &attachment.palette {
                    palette.is_drawn(self.clock.now());
                }
                let container = container.children(attachment.palette.as_ref().map(|palette| {
                    palette::render(
                        palette,
                        self.palette_pointer,
                        palette::Behind {
                            viewport: window.viewport_size(),
                            theme: &theme,
                            in_force: palette::InForce {
                                theme: self.theme_setting,
                                program_clipboard: self.phase.program_clipboard(),
                                option_key: self.phase.option_key(),
                                cursor_animation_enabled: self.cursor_animation_enabled,
                                light_terminal_theme: self.terminal_themes.name(Appearance::Light),
                                dark_terminal_theme: self.terminal_themes.name(Appearance::Dark),
                                bar_position,
                            },
                        },
                        |pane, status| motion.ring(pane, status),
                        |click| {
                            cx.listener(move |this: &mut Self, event: &ClickEvent, _, cx| {
                                let is_heard =
                                    this.phase.palette().is_some_and(Palette::hears_click);
                                if !is_heard {
                                    return;
                                }
                                let action = this.minding_composition(|this| {
                                    this.phase.click_in_palette(click, event.click_count())
                                });
                                if let Some(action) = action {
                                    this.run(action, false, cx);
                                }
                                cx.notify();
                            })
                        },
                        |choice| {
                            cx.listener(move |this: &mut Self, change: &PointerChange, _, cx| {
                                this.palette_pointer.apply(choice, *change);
                                cx.notify();
                            })
                        },
                    )
                }));
                let entity = cx.entity();
                let container = container.children(attachment.palette.is_some().then(|| {
                    // Wherever the pointer is, and before the palette's own list takes it.
                    canvas(
                        |_, _, _| {},
                        move |_, (), window, _| {
                            window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
                                if phase == DispatchPhase::Capture {
                                    entity.update(cx, |this, _| {
                                        let now = this.clock.now();
                                        if let Some(palette) = this.phase.palette_mut() {
                                            palette.pressed(now, event.click_count);
                                        }
                                    });
                                }
                            });
                        },
                    )
                    .absolute()
                }));
                let moving = motion.is_moving();
                self.status_motion
                    .drive(moving, cx, |this| &mut this.status_motion);
                container.child(tooltips)
            }
        }
    }
}

/// A pane's fill (`project/App.dc.html`, `p.bg`): "the window, a pane, the active pane"
/// (`project/Tokens.dc.html`, "Rules: surfaces"). It is by which pane is current, and not by whether
/// the window has the keyboard. The ground shows through it, so nothing in the pane paints it again.
pub(crate) fn pane_fill(pane_focused: bool, theme: &Theme) -> gpui::Hsla {
    if pane_focused {
        theme.fill_raised()
    } else {
        theme.fill_pane()
    }
}

/// The colours of what steg draws over a pane's terminal area.
struct OverTerminal {
    /// The outline of an unfocused pane's cursor, and of one a program asked to be hollow.
    hollow_cursor: gpui::Hsla,
    /// The words under an ended program.
    end_words: gpui::Hsla,
}

/// Under steg's own theme these are the design's `text.secondary` (`Atoms.dc.html`, card 07,
/// "a hollow outline otherwise") and `text.muted`. Under any other, which the design does not
/// draw, both are the theme's foreground (`choose-terminal-colour-themes` R12).
fn over_terminal(terminal: &Drawn, theme: &Theme) -> OverTerminal {
    let others = terminal.ground.map(|_| terminal.theme.fg);
    OverTerminal {
        hollow_cursor: others.unwrap_or_else(|| theme.text_secondary()),
        end_words: others.unwrap_or_else(|| theme.text_muted()),
    }
}

fn placeholder(theme: &Theme, message: &str, hearing: impl IntoElement) -> gpui::Div {
    div()
        .child(hearing)
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.surface_ground())
        .text_color(theme.text())
        .child(message.to_owned())
}

/// `theme`'s text and ground colours, as the server is told them: the theme's named ones, not
/// the pixels a pane's see-through fill comes to (spec C1).
fn theme_colours_of(theme: &TerminalTheme) -> steg_sdk::ThemeColours {
    let rgb = |colour: gpui::Hsla| {
        let colour = gpui::Rgba::from(colour);
        // A channel of a colour is from 0 to 1, so the byte holds it.
        let byte = |channel: f32| (channel * 255.0).round() as u8;
        steg_sdk::Rgb {
            r: byte(colour.r),
            g: byte(colour.g),
            b: byte(colour.b),
        }
    };
    steg_sdk::ThemeColours {
        text: rgb(theme.fg),
        background: rgb(theme.bg),
    }
}

fn appearance_from(appearance: WindowAppearance) -> Appearance {
    match appearance {
        WindowAppearance::Light | WindowAppearance::VibrantLight => Appearance::Light,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Dark,
    }
}

/// Opens the real, shown window, with the defaults - `program: Vec::new()` (the login shell)
/// and `clock: Rc::new(SystemClock)` (the wall clock, R8) - and brings the app to the front.
///
/// # Errors
///
/// Fails when macOS gives no window.
pub(crate) fn open(cx: &mut App) -> gpui::Result<()> {
    let bounds = WindowBounds::centered(size(px(900.0), px(600.0)), cx);
    let window = cx.open_window(
        WindowOptions {
            window_bounds: Some(bounds),
            window_min_size: Some(smallest_window::with_one_pane(BarPosition::Top)),
            titlebar: Some(TitlebarOptions {
                title: Some("steg".into()),
                appears_transparent: true,
                traffic_light_position: Some(traffic_lights::first_position()),
            }),
            app_owns_titlebar_drag: true,
            ..Default::default()
        },
        |window, cx| {
            let view = cx.new(|cx| {
                AppWindow::new(
                    window,
                    cx,
                    Opening {
                        program: Vec::new(),
                        last_session: last_session::path(),
                    },
                    Rc::new(SystemClock),
                    Accessibility::MACOS,
                    accessibility::appearance,
                    Rc::new(|action, window| match action {
                        TitleBarAction::Move => window.start_window_move(),
                        TitleBarAction::DoubleClick => window.titlebar_double_click(),
                    }),
                )
            });
            window.on_window_should_close(cx, {
                let view = view.clone();
                move |_window, cx| {
                    view.update(cx, |view, _cx| view.teardown());
                    true
                }
            });
            view
        },
    )?;
    if let Some(position) = traffic_lights::measured_position() {
        // Only a window already closed again cannot be updated.
        let _ = window.update(cx, |_, window, _| {
            window.set_traffic_light_position(position)
        });
    }
    cx.activate(true);
    Ok(())
}

mod renaming;
use renaming::name_edit;

#[cfg(test)]
mod cursor_animation_tests {
    use super::resolved_cursor_animation_enabled;

    #[test]
    fn only_on_and_off_of_cursor_animation_say_anything() {
        let resolved = resolved_cursor_animation_enabled;
        assert_eq!(resolved("cursor-animation", "off"), Some(false));
        assert_eq!(resolved("cursor-animation", "on"), Some(true));
        assert_eq!(resolved("cursor-animation", "sepia"), None);
        assert_eq!(resolved("appearance", "dark"), None);
    }

    #[test]
    fn hearing_a_value_again_changes_nothing() {
        for value in ["on", "off"] {
            for before in [true, false] {
                let apply = |held| {
                    resolved_cursor_animation_enabled("cursor-animation", value).unwrap_or(held)
                };
                assert_eq!(apply(apply(before)), apply(before), "{value} from {before}");
            }
        }
    }
}

/// `choose-terminal-colour-themes` R12.
#[cfg(test)]
mod over_terminal_tests {
    use std::convert::Infallible;

    use serde_json::json;
    use steg_ui::foundations::{Appearance, Theme};

    use super::over_terminal;
    use crate::sessions;
    use crate::theme_colours::TerminalThemes;

    const APPEARANCES: [Appearance; 2] = [Appearance::Light, Appearance::Dark];

    fn colours(themes: &TerminalThemes, theme: &Theme) -> [gpui::Hsla; 2] {
        let terminal = themes.drawn(theme.appearance(), theme.session());
        let over = over_terminal(&terminal, theme);
        [over.hollow_cursor, over.end_words]
    }

    #[test]
    fn under_stegs_own_theme_they_are_the_designs_secondary_and_muted_text() {
        for appearance in APPEARANCES {
            let theme = sessions::theme(appearance, None);
            assert_eq!(
                colours(&TerminalThemes::default(), &theme),
                [theme.text_secondary(), theme.text_muted()],
            );
        }
    }

    #[test]
    fn under_a_files_theme_both_are_its_foreground() {
        let file = json!({
            "name": "night", "source": "file", "usable": true, "reason": null,
            "background": "#102030", "foreground": "#abcdef",
            "selection_background": "#040506", "palette": vec!["#0a0b0c"; 16],
        });
        let themes = TerminalThemes::at_start(Some("night"), Some("night"), |_| {
            Ok::<_, Infallible>(Ok(file.clone()))
        })
        .expect("it cannot fail");
        let foreground: gpui::Hsla = gpui::rgb(0xab_cdef).into();
        for appearance in APPEARANCES {
            let theme = sessions::theme(appearance, None);
            assert_eq!(colours(&themes, &theme), [foreground; 2]);
        }
    }
}

#[cfg(test)]
mod panes_in_layout_order_tests {
    use std::collections::HashMap;

    use gpui::{Bounds, Pixels, point, px, size};
    use steg_sdk::{Layout, Orientation, PaneId, Ratio};

    use super::panes_in_layout_order;

    fn pane(raw: u64) -> PaneId {
        PaneId::from_raw(raw)
    }

    fn content() -> Bounds<Pixels> {
        Bounds::new(point(px(0.0), px(0.0)), size(px(900.0), px(600.0)))
    }

    /// `a-window-to-work-in` task 03's own "Amended 2026-12-21 - painting order": a
    /// layout whose own `Layout::leaves()` order is not pane-id-ascending (asserted
    /// below, not assumed), with the map's three entries inserted in yet a third order
    /// (ascending by id) - so neither the map's own insertion order nor its hash-driven
    /// iteration order could accidentally produce the right answer; only reading `layout::
    /// pane_rectangles`'s own order, as `panes_in_layout_order` does, can.
    #[test]
    fn panes_in_layout_order_follows_layout_leaves_not_the_maps_own_order() {
        let layout = Layout::Split {
            orientation: Orientation::Vertical,
            ratio: Ratio::new(200).expect("a valid ratio"),
            first: Box::new(Layout::Pane(pane(3))),
            second: Box::new(Layout::Split {
                orientation: Orientation::Horizontal,
                ratio: Ratio::new(700).expect("a valid ratio"),
                first: Box::new(Layout::Pane(pane(1))),
                second: Box::new(Layout::Pane(pane(2))),
            }),
        };
        assert_eq!(
            layout.leaves(),
            vec![pane(3), pane(1), pane(2)],
            "this layout's own leaf order is deliberately not pane-id-ascending"
        );
        let panes: HashMap<PaneId, &str> =
            HashMap::from([(pane(1), "one"), (pane(2), "two"), (pane(3), "three")]);

        let ordered = panes_in_layout_order(&layout, content(), None, &panes);
        let ids: Vec<PaneId> = ordered.iter().map(|(id, _, _)| *id).collect();
        let values: Vec<&str> = ordered.iter().map(|(_, _, state)| **state).collect();
        assert_eq!(ids, vec![pane(3), pane(1), pane(2)]);
        assert_eq!(values, vec!["three", "one", "two"]);

        // Negative control (posted on the pull request, not reproduced here - a real
        // negative control changes the code under test, which a unit test cannot do to
        // itself): a scratch edit making this function sort `panes` by `PaneId` instead
        // of reading `pane_rectangles`'s own order makes this exact assertion fail,
        // deterministically painting pane 1 first instead of pane 3 - never a 1-in-6
        // chance tied to `HashMap`'s own per-process hash seed, since the order compared
        // against is this layout's own explicit, asserted-above `leaves()` order.
    }

    /// The defensive, never-taken-in-practice fallback `panes_in_layout_order`'s own doc
    /// names, proven rather than assumed: a leaf with no entry in `panes` is skipped,
    /// never a panic.
    #[test]
    fn a_leaf_with_no_entry_in_panes_is_skipped_not_panicked() {
        let layout = Layout::Pane(pane(1));
        let panes: HashMap<PaneId, &str> = HashMap::new();
        assert_eq!(
            panes_in_layout_order(&layout, content(), None, &panes),
            Vec::new()
        );
    }
}

#[cfg(test)]
mod resolve_stream_tests {
    use std::collections::HashMap;

    use super::{resolve_ended_stream, resolve_stream, should_replace_phase_on_disconnect};

    fn streams_and_panes() -> (
        HashMap<u32, steg_sdk::PaneId>,
        HashMap<steg_sdk::PaneId, String>,
    ) {
        let pane_a = steg_sdk::PaneId::from_raw(0xA);
        let pane_b = steg_sdk::PaneId::from_raw(0xB);
        let streams = HashMap::from([(7_u32, pane_a), (8_u32, pane_b)]);
        let panes = HashMap::from([(pane_a, "a".to_owned()), (pane_b, "b".to_owned())]);
        (streams, panes)
    }

    /// `resolve_stream` finds the registered stream's own pane, mutation through the
    /// returned `&mut` touches only that one entry, and an unregistered stream answers
    /// `None` with every entry left exactly as it was (task.md's own "no entry" policy:
    /// "never routed to an arbitrary pane... every other pane's own state is untouched").
    #[test]
    fn resolve_stream_routes_to_the_right_pane_and_leaves_every_other_entry_untouched() {
        let (streams, mut panes) = streams_and_panes();

        let state = resolve_stream(&streams, &mut panes, 7).expect("stream 7 is registered");
        state.push_str("-touched");
        assert_eq!(
            panes.get(&steg_sdk::PaneId::from_raw(0xA)).unwrap(),
            "a-touched"
        );
        assert_eq!(panes.get(&steg_sdk::PaneId::from_raw(0xB)).unwrap(), "b");

        let before = panes.clone();
        assert_eq!(resolve_stream(&streams, &mut panes, 99), None);
        assert_eq!(panes, before, "an unregistered stream must change nothing");
    }

    /// a-window-to-work-in/26's own proof: three streams, one ends mid-sequence, the
    /// other two keep routing correctly to their own pane's state *after* it does -
    /// `resolve_ended_stream` removes only the ended stream's own entry from `streams`,
    /// never stopping the sequence for the others.
    #[test]
    fn resolve_ended_stream_removes_only_its_own_entry_and_the_others_keep_routing() {
        let pane_a = steg_sdk::PaneId::from_raw(0xA);
        let pane_b = steg_sdk::PaneId::from_raw(0xB);
        let pane_c = steg_sdk::PaneId::from_raw(0xC);
        let mut streams = HashMap::from([(7_u32, pane_a), (8_u32, pane_b), (9_u32, pane_c)]);
        let mut panes: HashMap<steg_sdk::PaneId, Vec<&str>> = HashMap::from([
            (pane_a, Vec::new()),
            (pane_b, Vec::new()),
            (pane_c, Vec::new()),
        ]);

        resolve_stream(&streams, &mut panes, 7)
            .expect("stream 7 is registered")
            .push("update-1-on-7");
        resolve_stream(&streams, &mut panes, 8)
            .expect("stream 8 is registered")
            .push("update-1-on-8");
        resolve_ended_stream(&mut streams, &mut panes, 7)
            .expect("stream 7 is registered")
            .push("ended-on-7");
        assert!(
            !streams.contains_key(&7),
            "the ended stream's own entry must be removed"
        );
        // The two events that matter: routed to B and C *after* A's own stream ended -
        // proving the sequence is never cut short by it.
        resolve_stream(&streams, &mut panes, 8)
            .expect("stream 8 must still route after stream 7 ended")
            .push("update-2-on-8");
        resolve_stream(&streams, &mut panes, 9)
            .expect("stream 9 must still route after stream 7 ended")
            .push("update-1-on-9");

        assert_eq!(panes[&pane_a], vec!["update-1-on-7", "ended-on-7"]);
        assert_eq!(panes[&pane_b], vec!["update-1-on-8", "update-2-on-8"]);
        assert_eq!(panes[&pane_c], vec!["update-1-on-9"]);
    }

    /// Negative control for the test above (task.md's amendment: "restoring the
    /// unconditional stop shows the other two receive nothing further") - the old shape,
    /// stopping the whole sequence the moment the ended stream resolves, starves B and C
    /// of the events they are owed afterwards.
    #[test]
    fn the_old_unconditional_stop_would_have_starved_the_other_two_streams() {
        let pane_a = steg_sdk::PaneId::from_raw(0xA);
        let pane_b = steg_sdk::PaneId::from_raw(0xB);
        let pane_c = steg_sdk::PaneId::from_raw(0xC);
        let mut streams = HashMap::from([(7_u32, pane_a), (8_u32, pane_b), (9_u32, pane_c)]);
        let mut panes: HashMap<steg_sdk::PaneId, Vec<&str>> = HashMap::from([
            (pane_a, Vec::new()),
            (pane_b, Vec::new()),
            (pane_c, Vec::new()),
        ]);

        resolve_stream(&streams, &mut panes, 7)
            .expect("stream 7 is registered")
            .push("update-1-on-7");
        resolve_stream(&streams, &mut panes, 8)
            .expect("stream 8 is registered")
            .push("update-1-on-8");
        // The old, unconditional-stop shape: the sequence simply ends here once the
        // ended stream has been resolved, instead of continuing to the events for 8 and
        // 9 the test above shows still arrive.
        resolve_ended_stream(&mut streams, &mut panes, 7)
            .expect("stream 7 is registered")
            .push("ended-on-7");

        assert_eq!(panes[&pane_a], vec!["update-1-on-7", "ended-on-7"]);
        assert_eq!(
            panes[&pane_b],
            vec!["update-1-on-8"],
            "stopping unconditionally on Ended never lets B's later event arrive"
        );
        assert_eq!(
            panes[&pane_c],
            Vec::<&str>::new(),
            "stopping unconditionally on Ended never lets C's event arrive at all"
        );
    }

    /// a-window-to-work-in/26's own amendment: one live (not yet ended) pane - a
    /// `Disconnected` event should replace the phase, today's ordinary case.
    #[test]
    fn should_replace_phase_on_disconnect_is_true_for_a_live_pane() {
        let panes = HashMap::from([(steg_sdk::PaneId::from_raw(0xA), false)]);
        assert!(should_replace_phase_on_disconnect(&panes, |ended| *ended));
    }

    /// The one case this function exists for: the same single pane, now ended - a
    /// `Disconnected` event must *not* replace the phase, so its own frozen screen and
    /// banner are never overwritten by a disconnect that carries nothing new to show.
    /// The only variable between this test and the one above is that one change.
    #[test]
    fn should_replace_phase_on_disconnect_is_false_once_the_only_pane_has_ended() {
        let panes = HashMap::from([(steg_sdk::PaneId::from_raw(0xA), true)]);
        assert!(!should_replace_phase_on_disconnect(&panes, |ended| *ended));
    }

    /// Nothing attached to protect - today's own unconditional-replace behaviour,
    /// unaffected by this amendment (`should_replace_phase_on_disconnect`'s own doc).
    #[test]
    fn should_replace_phase_on_disconnect_is_true_for_no_panes_attached_at_all() {
        let panes: HashMap<steg_sdk::PaneId, bool> = HashMap::new();
        assert!(should_replace_phase_on_disconnect(&panes, |ended| *ended));
    }
}

#[cfg(test)]
mod key_bytes_for_model_tests {
    use gpui::Modifiers;
    use steg_sdk::{BlinkRequest, Cursor, CursorShape, RowId, Screen, Size};

    use super::{Model, OptionKey, key_bytes_for_model};

    /// A model built straight from a snapshot - the same `Model::from_snapshot` every real
    /// attachment goes through - with `application_cursor_keys` the one field this test
    /// varies; every other field is a plain, unexercised default.
    fn model_with(application_cursor_keys: bool) -> Model {
        Model::from_snapshot(Screen {
            wraps: Vec::new(),
            rows: Vec::new(),
            cursor: Cursor {
                x: 0,
                y: 0,
                visible: true,
                blinking: false,
                blink_request: BlinkRequest::NoRequest,
                shape: CursorShape::Block,
            },
            size: Size::new(80, 24),
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys,
            disambiguate_keys: false,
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
            key_bytes_for_model(
                &model_with(true),
                "up",
                None,
                Modifiers::none(),
                OptionKey::default()
            )
            .as_deref(),
            Some(b"\x1bOA".as_slice()),
            "application_cursor_keys on: the SS3 form"
        );
        assert_eq!(
            key_bytes_for_model(
                &model_with(false),
                "up",
                None,
                Modifiers::none(),
                OptionKey::default()
            )
            .as_deref(),
            Some(b"\x1b[A".as_slice()),
            "application_cursor_keys off: the CSI form"
        );
    }
}

#[cfg(test)]
mod send_pasted_text_tests {
    use std::io::Read as _;
    use std::os::unix::net::UnixStream;

    use steg_sdk::{
        BlinkRequest, Connection, Cursor, CursorShape, Incoming, RowId, Screen, Size, WireRole,
    };

    use super::{
        Model, Writer, send_pasted_text, send_pasted_text_for_model, wrap_bracketed_paste,
    };

    /// A model built straight from a snapshot, with `bracketed_paste` the one field this
    /// module's wiring test varies - the same shape `key_bytes_for_model_tests`'s own
    /// `model_with` uses, duplicated here since it is private to that module's own tests.
    fn model_with_bracketed_paste(bracketed_paste: bool) -> Model {
        Model::from_snapshot(Screen {
            wraps: Vec::new(),
            rows: Vec::new(),
            cursor: Cursor {
                x: 0,
                y: 0,
                visible: true,
                blinking: false,
                blink_request: BlinkRequest::NoRequest,
                shape: CursorShape::Block,
            },
            size: Size::new(80, 24),
            mouse: None,
            bracketed_paste,
            application_cursor_keys: false,
            disambiguate_keys: false,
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
            events,
            crate::client::pending_pages(),
            crate::client::pending_requests(),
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
        send_pasted_text(&mut writer, 7, Some("one\r\ntwo\nthree"), false);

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
        writer.send_input(7, b"before".to_vec());
        send_pasted_text(&mut writer, 7, Some("pasted"), false);
        writer.send_input(7, b"after".to_vec());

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
        send_pasted_text(&mut writer, 7, None, false);
        assert!(
            nothing_arrives_within_bound(&mut server_side),
            "a clipboard with no text at all must send nothing, not an empty frame",
        );
    }

    #[test]
    fn an_empty_clipboard_string_sends_nothing() {
        let (mut server_side, _server_connection, mut writer) = writer_and_server();
        send_pasted_text(&mut writer, 7, Some(""), false);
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
        send_pasted_text(&mut writer, 7, Some(""), true);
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
        send_pasted_text(&mut writer, 7, Some("pasted"), true);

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
            7,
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
            7,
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

#[cfg(test)]
mod wheel_scroll_tests {
    use gpui::{Bounds, Modifiers, Pixels, ScrollDelta, TouchPhase, point, px, size};
    use steg_sdk::{MouseFormat, MouseMode, MouseTracking};

    use super::{
        accumulate_scroll_rows, arrow_key_bytes_for_whole_rows, carry_for_phase,
        force_release_bytes, wheel_report,
    };
    use crate::mouse;

    // The four cases `wheel_scrolls_steg_scrollback` (task 08) used to prove here -
    // primary/no-mode scrolls, alternate/no-mode does not, mode-on scrolls neither
    // screen - moved to `mouse::tests::decision_table` (task 10), once that gate's own
    // call site in `on_scroll` was replaced by `mouse::decide` for every case, not only
    // the ones this gate refused (task.md: "every window-touching call... goes through
    // this one decision function"). Relocated coverage, named here so a reader looking
    // for these four assertions finds where they went: "a wheel tick with no mouse mode
    // scrolls, on the primary screen", "a wheel tick with no mouse mode sends arrow keys,
    // on the alternate screen", "a wheel tick reports when mode is on...", and "a wheel
    // tick reports on the alternate screen too, once mode is on".

    #[test]
    fn carry_for_phase_starts_a_fresh_gesture_clean() {
        assert_eq!(carry_for_phase(TouchPhase::Started, 0.73), 0.0);
    }

    #[test]
    fn carry_for_phase_continues_an_ongoing_gesture_with_its_own_carry() {
        assert_eq!(carry_for_phase(TouchPhase::Moved, 0.42), 0.42);
        assert_eq!(carry_for_phase(TouchPhase::Ended, 0.42), 0.42);
        assert_eq!(carry_for_phase(TouchPhase::Cancelled, 0.42), 0.42);
    }

    #[test]
    fn accumulate_scroll_rows_of_a_single_whole_row_delta_moves_one_row_with_no_carry() {
        let (rows, carry) = accumulate_scroll_rows(0.0, 1.0);
        assert_eq!(rows, 1);
        assert_eq!(carry, 0.0);
    }

    /// R3's own trackpad case: several sub-row deltas in a row neither lose a row nor
    /// double-count one - the fourth of four 0.3-row deltas is what finally crosses a
    /// whole row, and the next call starts from exactly what was left over, not from
    /// zero and not from the whole accumulated total again.
    #[test]
    fn accumulate_scroll_rows_carries_a_fractional_remainder_across_several_calls() {
        let (rows_1, carry_1) = accumulate_scroll_rows(0.0, 0.3);
        assert_eq!(rows_1, 0);
        assert!((carry_1 - 0.3).abs() < 1e-6, "got {carry_1}");

        let (rows_2, carry_2) = accumulate_scroll_rows(carry_1, 0.3);
        assert_eq!(rows_2, 0);
        assert!((carry_2 - 0.6).abs() < 1e-6, "got {carry_2}");

        let (rows_3, carry_3) = accumulate_scroll_rows(carry_2, 0.3);
        assert_eq!(rows_3, 0, "still under one whole row at 0.9");
        assert!((carry_3 - 0.9).abs() < 1e-6);

        let (rows_4, carry_4) = accumulate_scroll_rows(carry_3, 0.3);
        assert_eq!(
            rows_4, 1,
            "the fourth 0.3 finally crosses a whole row (total 1.2)"
        );
        assert!(
            (carry_4 - 0.2).abs() < 1e-6,
            "carries only the 0.2 left over past the whole row, not the whole 1.2 total \
             again and not 0.0 either - got {carry_4}"
        );
    }

    /// The same accumulation, scrolling the other way (toward the live screen): negative
    /// deltas accumulate and round toward zero (`trunc`, not `floor`) the same way, never
    /// losing or double-counting a row just because the sign flipped.
    #[test]
    fn accumulate_scroll_rows_handles_a_negative_delta_the_same_way() {
        let (rows_1, carry_1) = accumulate_scroll_rows(0.0, -0.6);
        assert_eq!(rows_1, 0);
        assert!((carry_1 - -0.6).abs() < 1e-6);

        let (rows_2, carry_2) = accumulate_scroll_rows(carry_1, -0.6);
        assert_eq!(
            rows_2, -1,
            "two -0.6 deltas (total -1.2) cross one whole row back toward live"
        );
        assert!(
            (carry_2 - -0.2).abs() < 1e-6,
            "trunc rounds -1.2 toward zero to -1.0, leaving -0.2 carried forward, not 0.0 - \
             got {carry_2}"
        );
    }

    // --- wheel_report (review nit, task 10's second pull request): the carry fix, with
    // no window at all - resolves the grid *before* ever touching the carry. ------------

    fn sgr_mode() -> MouseMode {
        MouseMode {
            tracking: MouseTracking::Normal,
            format: MouseFormat::Sgr,
        }
    }

    fn grid_bounds() -> Bounds<Pixels> {
        Bounds::new(point(px(0.0), px(0.0)), size(px(800.0), px(600.0)))
    }

    /// The bug the first version of `wheel_report_bytes` had, found on review: before the
    /// first paint (`last_bounds` is `None`), nothing can be reported - and the carry
    /// this call was given must come back exactly as it was, not silently consumed.
    #[test]
    fn wheel_report_before_the_first_paint_sends_nothing_and_leaves_the_carry_untouched() {
        let (bytes, carry) = wheel_report(
            None,
            px(8.0),
            px(10.0),
            point(px(50.0), px(50.0)),
            ScrollDelta::Lines(point(0.0, 5.0)),
            TouchPhase::Started,
            Modifiers::none(),
            0.3,
            sgr_mode(),
        );
        assert_eq!(bytes, None);
        assert_eq!(carry, 0.3, "the carry this call was given, untouched");
    }

    /// The same bug's other half: a position outside the grid also sends nothing and
    /// also leaves the carry untouched - `metrics::cell_at_point`'s own "nowhere to
    /// report" answer, reached here before the carry is ever read or written.
    #[test]
    fn wheel_report_outside_the_grid_sends_nothing_and_leaves_the_carry_untouched() {
        let (bytes, carry) = wheel_report(
            Some(grid_bounds()),
            px(8.0),
            px(10.0),
            point(px(-50.0), px(50.0)),
            ScrollDelta::Lines(point(0.0, 5.0)),
            TouchPhase::Started,
            Modifiers::none(),
            0.3,
            sgr_mode(),
        );
        assert_eq!(bytes, None);
        assert_eq!(carry, 0.3);
    }

    /// The ordinary case, inside the grid: a whole row's worth of delta reports, and the
    /// carry this time *is* updated (nothing left over, since this delta was exactly one
    /// row) - the two rows above are about what happens *before* this point is ever
    /// reached, not that the carry never changes at all.
    #[test]
    fn wheel_report_inside_the_grid_reports_and_updates_the_carry() {
        let (bytes, carry) = wheel_report(
            Some(grid_bounds()),
            px(8.0),
            px(10.0),
            point(px(50.0), px(50.0)),
            ScrollDelta::Lines(point(0.0, 1.0)),
            TouchPhase::Started,
            Modifiers::none(),
            0.0,
            sgr_mode(),
        );
        assert!(bytes.is_some(), "a whole row's worth of delta reports");
        assert_eq!(carry, 0.0, "exactly one whole row, nothing left over");
    }

    // --- arrow_key_bytes_for_whole_rows (R6's "no scrollback to scroll into" case) -----

    #[test]
    fn arrow_key_bytes_for_whole_rows_sends_one_up_per_row_in_the_csi_form_by_default() {
        assert_eq!(
            arrow_key_bytes_for_whole_rows(2, false).as_deref(),
            Some(b"\x1b[A\x1b[A".as_slice())
        );
    }

    #[test]
    fn arrow_key_bytes_for_whole_rows_sends_down_for_a_negative_delta() {
        assert_eq!(
            arrow_key_bytes_for_whole_rows(-1, false).as_deref(),
            Some(b"\x1b[B".as_slice())
        );
    }

    #[test]
    fn arrow_key_bytes_for_whole_rows_sends_nothing_for_zero_rows() {
        assert_eq!(arrow_key_bytes_for_whole_rows(0, false), None);
    }

    /// Review nit, task 10's second pull request: "wheel-to-arrow-keys with application
    /// cursor keys on (SS3 form) gets a row in the unit table" - the one case nothing
    /// reached before this task's second pull request.
    #[test]
    fn arrow_key_bytes_for_whole_rows_sends_the_ss3_form_when_application_cursor_keys_is_on() {
        assert_eq!(
            arrow_key_bytes_for_whole_rows(1, true).as_deref(),
            Some(b"\x1bOA".as_slice())
        );
        assert_eq!(
            arrow_key_bytes_for_whole_rows(-1, true).as_deref(),
            Some(b"\x1bOB".as_slice())
        );
    }

    // --- force_release_bytes (the Important finding's own fix, task 10's second pull
    // request): the stuck-button mechanism's own window-touching glue, pure enough to
    // test without a window regardless (it takes `&mut mouse::PointerCapture` directly,
    // never the whole `AttachedState`). -------------------------------------------------

    #[test]
    fn force_release_bytes_encodes_the_release_for_a_reported_button_still_held() {
        let mut capture = mouse::PointerCapture::default();
        capture.press(mouse::Button::Left, (10, 5), Some(sgr_mode()));
        let bytes = force_release_bytes(&mut capture);
        assert_eq!(bytes.as_deref(), Some(b"\x1b[<0;11;6m".as_slice()));
        assert!(
            !capture.is_held(),
            "force_release always clears the held state"
        );
    }

    #[test]
    fn force_release_bytes_sends_nothing_for_an_unreported_press() {
        let mut capture = mouse::PointerCapture::default();
        capture.press(mouse::Button::Left, (10, 5), None);
        assert_eq!(force_release_bytes(&mut capture), None);
    }

    #[test]
    fn force_release_bytes_sends_nothing_when_nothing_is_held() {
        let mut capture = mouse::PointerCapture::default();
        assert_eq!(force_release_bytes(&mut capture), None);
    }
}

#[cfg(test)]
mod force_release_every_pane_tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use gpui::px;
    use steg_sdk::{
        BlinkRequest, Cursor, CursorShape, MouseFormat, MouseMode, MouseTracking, PaneId, RowId,
        Screen, Size,
    };

    use super::{AttachedState, GridSize, Model, PointerCapture, force_release_every_pane};
    use crate::clock::SystemClock;
    use crate::metrics::CellMetrics;
    use crate::mouse;
    use crate::scrollback::Scrollback;
    use crate::terminal_element;

    fn sgr_mode() -> MouseMode {
        MouseMode {
            tracking: MouseTracking::Normal,
            format: MouseFormat::Sgr,
        }
    }

    /// A minimal, otherwise-unexercised `AttachedState`, enough to drive `force_release_
    /// every_pane` with no window at all (`crates/app/CLAUDE.md`) - every field but `stream`
    /// and `pointer_capture` (the two this test actually varies) is a plain, harmless
    /// default, the same shape `startup.rs`'s own `sample_pane_attached` fixture takes for
    /// an analogous reason.
    pub(super) fn test_attached_state(stream: u32) -> AttachedState {
        let model = Rc::new(RefCell::new(Model::from_snapshot(Screen {
            wraps: Vec::new(),
            rows: Vec::new(),
            cursor: Cursor {
                x: 0,
                y: 0,
                visible: true,
                blinking: false,
                blink_request: BlinkRequest::NoRequest,
                shape: CursorShape::Block,
            },
            size: Size::new(80, 24),
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys: false,
            disambiguate_keys: false,
            alternate_screen: false,
            top_row: RowId {
                epoch: 0,
                offset: 0,
            },
            oldest_row: RowId {
                epoch: 0,
                offset: 0,
            },
        })));
        AttachedState {
            model,
            metrics: CellMetrics {
                cell_width: px(8.0),
                line_height: px(16.0),
                family: "test".into(),
                font_size: px(13.0),
                ligatures: false,
                fallbacks: [].into(),
            },
            row_cache: terminal_element::row_cache(),
            cursor_fade: terminal_element::cursor_fade_state(Rc::new(SystemClock)),
            stream,
            pane_target: "sess/tab/pane".to_owned(),
            declared_size: Cell::new(GridSize {
                columns: 80,
                rows: 24,
            }),
            last_bounds: Rc::new(Cell::new(None)),
            ended: None,
            scrollback: Rc::new(RefCell::new(Scrollback::new())),
            scroll_carry: Cell::new(0.0),
            pointer_capture: PointerCapture::default(),
            selection: Rc::default(),
            reaching: RefCell::default(),
            layout_gone: false,
            run: Some(1),
            asked: 0,
            seen: Rc::default(),
            refusal: None,
        }
    }

    /// The review finding this test exists to catch: `Render::render`'s own force-release
    /// check used to read `current_pane_and_writer_mut`, the single-pane accessor - a pane
    /// other than `current_pane` could hold a reported button forever once the window went
    /// inactive, never force-released. Two panes, stream 7 (nothing held) and stream 8 (a
    /// left button, pressed and reported) - stream 8 is the one that must be released, with
    /// no dependence on which one is "current" (this function is never told which pane is
    /// current at all, which is the point).
    #[test]
    fn force_release_every_pane_releases_a_non_current_pane_too() {
        let current = PaneId::from_raw(1);
        let other = PaneId::from_raw(2);
        let current_state = test_attached_state(7);
        let mut other_state = test_attached_state(8);
        other_state
            .pointer_capture
            .press(mouse::Button::Left, (10, 5), Some(sgr_mode()));

        let mut panes =
            std::collections::HashMap::from([(current, current_state), (other, other_state)]);
        let released = force_release_every_pane(&mut panes);

        assert_eq!(
            released,
            vec![(8, b"\x1b[<0;11;6m".to_vec())],
            "the non-current pane (stream 8) must be force-released; the current one \
             (stream 7), with nothing held, must not appear at all"
        );
        assert!(
            !panes[&other].pointer_capture.is_held(),
            "force_release always clears the held state"
        );
        assert!(
            !panes[&current].pointer_capture.is_held(),
            "nothing was ever held on the current pane, so this stays false throughout"
        );
    }

    /// Negative control for the test above (posted on the pull request, not reproduced
    /// here - a real negative control changes the code under test, which a unit test
    /// cannot do to itself): a scratch edit restoring `Render::render`'s own old call,
    /// `self.phase.current_pane_and_writer_mut()`, silently drops the non-current pane's
    /// own held button - this test is what would have caught it, and does not exercise
    /// `Render::render` itself at all, only the pure function it now calls.
    #[test]
    fn force_release_every_pane_is_empty_when_nothing_anywhere_is_held() {
        let a = PaneId::from_raw(1);
        let b = PaneId::from_raw(2);
        let mut panes = std::collections::HashMap::from([
            (a, test_attached_state(7)),
            (b, test_attached_state(8)),
        ]);
        assert_eq!(force_release_every_pane(&mut panes), Vec::new());
    }
}

#[cfg(test)]
mod selection_gesture_tests {
    use gpui::{Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, point, px};
    use steg_sdk::{
        BlinkRequest, CellStyle, Cursor, CursorShape, EndReason, MouseFormat, MouseMode,
        MouseTracking, Page, Row, RowId, Run, Screen, ScreenUpdate, Size, Underline, Wide,
    };

    use super::force_release_every_pane_tests::test_attached_state;
    use super::{
        AttachedState, GestureEffect, apply_page_reply, apply_update, drag_in_pane, follow_view,
        press_in_pane, release_in_pane, text_to_copy, view_top,
    };

    /// Where the grid starts in the window, so that there is a margin to press in.
    const LEFT: f32 = 14.0;
    const TOP: f32 = 8.0;
    /// The absolute offset of the live screen's first row at the start of every test.
    const FIRST: u64 = 100;
    const ROWS: usize = 5;

    fn id(offset: u64) -> RowId {
        RowId { epoch: 0, offset }
    }

    fn row(text: &str) -> Row {
        vec![Run {
            text: text.to_owned(),
            style: CellStyle {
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
                underline: Underline::None,
                underline_colour: None,
                wide: Wide::Narrow,
                link: false,
                fg_ansi: None,
                bg_ansi: None,
                underline_ansi: None,
            },
        }]
    }

    /// What every row holds: two words, and the row's own number, so copied text says which
    /// row it came from.
    pub(super) fn line(offset: u64) -> Row {
        row(&format!("row {offset} end"))
    }

    pub(super) fn screen(top: u64, rows: Vec<Row>, mouse: Option<MouseMode>) -> Screen {
        Screen {
            wraps: Vec::new(),
            rows,
            cursor: Cursor {
                x: 0,
                y: 0,
                visible: true,
                blinking: false,
                blink_request: BlinkRequest::NoRequest,
                shape: CursorShape::Block,
            },
            size: Size::new(20, 5),
            mouse,
            bracketed_paste: false,
            application_cursor_keys: false,
            disambiguate_keys: false,
            alternate_screen: false,
            top_row: id(top),
            oldest_row: id(0),
        }
    }

    /// The screen after output has moved `top` to its first row.
    fn scrolled_to(state: &mut AttachedState, top: u64) {
        let mouse = state.model.borrow().mouse();
        let rows = (top..).take(ROWS).map(line).collect();
        update(state, screen(top, rows, mouse));
    }

    fn update(state: &mut AttachedState, screen: Screen) {
        apply_update(state, ScreenUpdate::Full { screen, seq: 1 });
    }

    /// A pane of 20 columns and 5 rows, with half a row of space left under the last one.
    fn pane(mouse: Option<MouseMode>) -> AttachedState {
        let mut state = test_attached_state(7);
        state.last_bounds.set(Some(gpui::Bounds::new(
            point(px(LEFT), px(TOP)),
            gpui::size(px(20.0 * 8.0), px(5.5 * 16.0)),
        )));
        let rows = (FIRST..).take(ROWS).map(line).collect();
        update(&mut state, screen(FIRST, rows, mouse));
        state
    }

    pub(super) fn reporting(tracking: MouseTracking) -> MouseMode {
        MouseMode {
            tracking,
            format: MouseFormat::Sgr,
        }
    }

    fn shift() -> Modifiers {
        Modifiers {
            shift: true,
            ..Modifiers::default()
        }
    }

    /// The middle of a cell.
    fn at(column: u16, row: u16) -> gpui::Point<gpui::Pixels> {
        point(
            px(LEFT + 8.0 * f32::from(column) + 4.0),
            px(TOP + 16.0 * f32::from(row) + 8.0),
        )
    }

    fn down(position: gpui::Point<gpui::Pixels>, click_count: usize) -> MouseDownEvent {
        MouseDownEvent {
            button: MouseButton::Left,
            position,
            click_count,
            ..MouseDownEvent::default()
        }
    }

    fn press(state: &mut AttachedState, column: u16, row: u16) -> bool {
        press_in_pane(state, &down(at(column, row), 1))
    }

    fn drag(state: &mut AttachedState, column: u16, row: u16) -> GestureEffect {
        drag_in_pane(
            state,
            &MouseMoveEvent {
                position: at(column, row),
                pressed_button: Some(MouseButton::Left),
                modifiers: Modifiers::default(),
            },
        )
    }

    fn release(state: &mut AttachedState, column: u16, row: u16) -> GestureEffect {
        release_in_pane(
            state,
            &MouseUpEvent {
                button: MouseButton::Left,
                position: at(column, row),
                modifiers: Modifiers::default(),
                click_count: 1,
            },
        )
    }

    fn select_first_word(state: &mut AttachedState) {
        press(state, 0, 0);
        drag(state, 2, 0);
        release(state, 2, 0);
        assert_eq!(text_to_copy(state).as_deref(), Some("row"));
    }

    const NOTHING: GestureEffect = GestureEffect {
        report: None,
        repaint: false,
    };
    const REPAINT: GestureEffect = GestureEffect {
        report: None,
        repaint: true,
    };

    #[test]
    fn a_drag_goes_on_while_output_scrolls_the_text_it_started_on() {
        let mut state = pane(None);
        press(&mut state, 4, 3);
        scrolled_to(&mut state, FIRST + 2);
        assert_eq!(drag(&mut state, 2, 2), REPAINT);
        release(&mut state, 2, 2);
        assert_eq!(text_to_copy(&state).as_deref(), Some("103 end\nrow"));
    }

    #[test]
    fn a_mode_turned_off_forgets_a_reported_press_so_its_drag_does_nothing() {
        let mut state = pane(Some(reporting(MouseTracking::Button)));
        press(&mut state, 1, 1);
        let rows = (FIRST..).take(ROWS).map(line).collect();
        update(&mut state, screen(FIRST, rows, None));
        assert!(!state.pointer_capture.is_held());
        assert_eq!(drag(&mut state, 5, 1), NOTHING);
        assert_eq!(text_to_copy(&state), None);
    }

    #[test]
    fn one_two_and_three_clicks_select_nothing_a_word_and_a_row() {
        for (clicks, expected) in [(1, None), (2, Some("101")), (3, Some("row 101 end"))] {
            let mut state = pane(None);
            press_in_pane(&mut state, &down(at(5, 1), clicks));
            assert_eq!(text_to_copy(&state).as_deref(), expected, "{clicks} clicks");
            release(&mut state, 5, 1);
            assert_eq!(
                text_to_copy(&state).as_deref(),
                expected,
                "{clicks}, released"
            );
        }
    }

    #[test]
    fn a_press_beside_the_grid_starts_at_the_nearest_drawn_cell() {
        let mut state = pane(None);
        press_in_pane(&mut state, &down(point(px(LEFT - 5.0), px(TOP + 24.0)), 1));
        drag(&mut state, 2, 1);
        assert_eq!(text_to_copy(&state).as_deref(), Some("row"));

        // The strip of half a row under the last one.
        let below = point(px(LEFT + 4.0), px(TOP + 5.25 * 16.0));
        press_in_pane(&mut state, &down(below, 1));
        drag(&mut state, 2, 4);
        assert_eq!(text_to_copy(&state).as_deref(), Some("row"));
        drag(&mut state, 6, 4);
        assert_eq!(text_to_copy(&state).as_deref(), Some("row 104"));
    }

    #[test]
    fn a_press_the_program_would_get_is_still_refused_beside_the_grid() {
        let mut state = pane(Some(reporting(MouseTracking::Button)));
        press_in_pane(&mut state, &down(point(px(LEFT - 5.0), px(TOP + 24.0)), 1));
        assert!(!state.pointer_capture.is_held());
    }

    #[test]
    fn a_left_press_clears_the_old_selection_and_a_right_or_middle_press_leaves_it() {
        let mut state = pane(None);
        select_first_word(&mut state);
        for button in [MouseButton::Right, MouseButton::Middle] {
            let other = MouseDownEvent {
                button,
                ..down(at(5, 1), 1)
            };
            assert!(!press_in_pane(&mut state, &other));
            assert_eq!(text_to_copy(&state).as_deref(), Some("row"));
        }
        assert!(press(&mut state, 5, 1));
        assert_eq!(text_to_copy(&state), None);
    }

    #[test]
    fn a_left_press_the_program_gets_clears_the_selection_too() {
        let mut state = pane(None);
        select_first_word(&mut state);
        let rows = (FIRST..).take(ROWS).map(line).collect();
        let mode = Some(reporting(MouseTracking::Button));
        update(&mut state, screen(FIRST, rows, mode));
        assert_eq!(text_to_copy(&state).as_deref(), Some("row"));
        assert!(press(&mut state, 5, 1));
        assert!(state.selection.borrow().is_none());
    }

    #[test]
    fn a_left_press_in_an_ended_pane_clears_its_selection_and_starts_another() {
        let mut state = pane(None);
        select_first_word(&mut state);
        state.ended = Some(EndReason::Closed);
        assert_eq!(text_to_copy(&state).as_deref(), Some("row"));
        assert!(press_in_pane(&mut state, &down(at(5, 1), 2)));
        assert_eq!(text_to_copy(&state).as_deref(), Some("101"));
    }

    #[test]
    fn a_shift_press_selects_over_a_reporting_program_even_once_shift_is_let_go() {
        let mut state = pane(Some(reporting(MouseTracking::Button)));
        let press = MouseDownEvent {
            modifiers: shift(),
            ..down(at(0, 0), 1)
        };
        press_in_pane(&mut state, &press);
        assert_eq!(drag(&mut state, 2, 0), REPAINT, "no bytes for the program");
        assert_eq!(release(&mut state, 2, 0), NOTHING);
        assert_eq!(text_to_copy(&state).as_deref(), Some("row"));
    }

    #[test]
    fn a_reported_press_never_turns_into_a_selection() {
        // Mode 1000 reports presses and releases, but no motion.
        let mut state = pane(Some(reporting(MouseTracking::Normal)));
        press(&mut state, 0, 0);
        assert_eq!(drag(&mut state, 5, 1), NOTHING);
        assert!(state.selection.borrow().is_none());
        assert_eq!(
            release(&mut state, 5, 1).report.as_deref(),
            Some(b"\x1b[<0;6;2m".as_slice())
        );
    }

    #[test]
    fn a_reported_drag_is_sent_once_for_each_cell_it_reaches() {
        let mut state = pane(Some(reporting(MouseTracking::Button)));
        press(&mut state, 0, 0);
        assert_eq!(
            drag(&mut state, 5, 1).report.as_deref(),
            Some(b"\x1b[<32;6;2M".as_slice())
        );
        // Every pane's own listener delivers the same move again.
        assert_eq!(drag(&mut state, 5, 1), NOTHING);
    }

    #[test]
    fn a_double_click_stays_one_word_when_output_scrolls_under_a_still_pointer() {
        let mut state = pane(None);
        press_in_pane(&mut state, &down(at(5, 4), 2));
        scrolled_to(&mut state, FIRST + 3);
        let mut jitter = at(5, 4);
        jitter.x += px(1.0);
        let moved = MouseMoveEvent {
            position: jitter,
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::default(),
        };
        assert_eq!(drag_in_pane(&mut state, &moved), NOTHING);
        assert_eq!(release(&mut state, 5, 4), NOTHING);
        assert_eq!(text_to_copy(&state).as_deref(), Some("104"));
    }

    #[test]
    fn a_release_in_a_new_cell_takes_that_cell_in() {
        let mut state = pane(None);
        press(&mut state, 0, 0);
        assert_eq!(release(&mut state, 2, 0), REPAINT);
        assert_eq!(text_to_copy(&state).as_deref(), Some("row"));
    }

    /// What gpui makes of a left button let go with Ctrl held: a right button coming up, and
    /// no trace of Ctrl.
    fn release_with_ctrl(state: &mut AttachedState, column: u16, row: u16) -> GestureEffect {
        release_in_pane(
            state,
            &MouseUpEvent {
                button: MouseButton::Right,
                position: at(column, row),
                modifiers: Modifiers::default(),
                click_count: 1,
            },
        )
    }

    #[test]
    fn letting_go_with_ctrl_held_finishes_the_selection() {
        let mut state = pane(None);
        press(&mut state, 0, 0);
        assert_eq!(release_with_ctrl(&mut state, 2, 0), REPAINT);
        assert!(!state.pointer_capture.is_held());
        assert_eq!(text_to_copy(&state).as_deref(), Some("row"));

        let mut rows: Vec<Row> = (FIRST..).take(ROWS).map(line).collect();
        rows[0] = row("overwritten");
        update(&mut state, screen(FIRST, rows, None));
        assert!(state.selection.borrow().is_none(), "no drag keeps it alive");
    }

    #[test]
    fn letting_go_with_ctrl_held_reports_the_button_that_was_pressed() {
        let mut state = pane(Some(reporting(MouseTracking::Button)));
        press(&mut state, 0, 0);
        assert_eq!(
            release_with_ctrl(&mut state, 5, 1).report.as_deref(),
            Some(b"\x1b[<0;6;2m".as_slice())
        );
        assert!(!state.pointer_capture.is_held());
    }

    #[test]
    fn a_move_with_no_button_down_ends_a_drag_whose_release_was_lost() {
        let mut state = pane(None);
        press(&mut state, 0, 0);
        drag(&mut state, 2, 0);
        let hover = MouseMoveEvent {
            position: at(9, 3),
            pressed_button: None,
            modifiers: Modifiers::default(),
        };
        assert_eq!(drag_in_pane(&mut state, &hover), NOTHING);
        assert!(!state.pointer_capture.is_held());
        assert_eq!(text_to_copy(&state).as_deref(), Some("row"));
    }

    /// Scrolls the view back by `rows`, as a wheel does.
    fn scroll_back(state: &AttachedState, rows: i64) {
        state
            .scrollback
            .borrow_mut()
            .scroll_by(rows, state.model.borrow().top_row(), id(0));
    }

    /// The reply to a request for the 20 rows above the live screen.
    fn land_history(state: &mut AttachedState) {
        let first = FIRST - 20;
        state.scrollback.borrow_mut().begin_fetch(id(first), 20);
        let rows = (first..FIRST)
            .map(|offset| (id(offset), line(offset)))
            .collect();
        apply_page_reply(
            state,
            Page {
                wraps: Vec::new(),
                rows,
            },
        );
    }

    #[test]
    fn a_press_in_a_scrolled_back_view_starts_on_the_row_drawn_there() {
        let mut state = pane(None);
        land_history(&mut state);
        scroll_back(&state, 3);
        press(&mut state, 0, 1);
        drag(&mut state, 5, 3);
        release(&mut state, 5, 3);
        assert_eq!(
            text_to_copy(&state).as_deref(),
            Some("row 98 end\nrow 99 end\nrow 10"),
            "from a held row into the live screen"
        );
    }

    /// A pane with room for 12 rows whose grid is still 5, as when a smaller client declared
    /// the size last. Scrolled back by `rows`, it draws 12.
    fn roomy_pane(mouse: Option<MouseMode>, rows: i64) -> AttachedState {
        let mut state = pane(mouse);
        state.last_bounds.set(Some(gpui::Bounds::new(
            point(px(LEFT), px(TOP)),
            gpui::size(px(20.0 * 8.0), px(12.0 * 16.0)),
        )));
        land_history(&mut state);
        scroll_back(&state, rows);
        state
    }

    #[test]
    fn a_selection_reaches_every_row_drawn_even_below_the_grids_own_height() {
        let mut state = roomy_pane(None, 15); // rows 85 to 96 are drawn
        press(&mut state, 0, 8);
        assert_eq!(drag(&mut state, 2, 9), REPAINT);
        assert_eq!(text_to_copy(&state).as_deref(), Some("row 93 end\nrow"));
        release(&mut state, 5, 10);
        assert_eq!(
            text_to_copy(&state).as_deref(),
            Some("row 93 end\nrow 94 end\nrow 95")
        );
    }

    #[test]
    fn a_reported_drag_stays_on_the_programs_own_grid() {
        let mut state = roomy_pane(Some(reporting(MouseTracking::Button)), 15);
        press(&mut state, 0, 0);
        assert_eq!(
            drag(&mut state, 5, 9).report.as_deref(),
            Some(b"\x1b[<32;6;5M".as_slice())
        );
    }

    #[test]
    fn a_view_that_shrinks_under_a_still_pointer_does_not_aim_past_the_last_row() {
        let mut state = roomy_pane(None, 15);
        press(&mut state, 0, 10); // row 95
        let before = view_top(&state);
        scroll_back(&state, -15); // back to the live screen: 5 rows are drawn
        assert!(follow_view(&state, before));
        let reached = text_to_copy(&state);
        assert_eq!(
            reached.as_deref().map(|text| text.lines().count()),
            Some(10)
        );
        scrolled_to(&mut state, FIRST + 3);
        assert_eq!(text_to_copy(&state), reached, "output never extends it");
    }

    #[test]
    fn a_wheel_tick_during_a_drag_takes_the_end_with_the_view() {
        let mut state = pane(None);
        land_history(&mut state);
        press(&mut state, 2, 0);
        let before = view_top(&state);
        scroll_back(&state, 2);
        assert!(follow_view(&state, before));
        assert_eq!(
            text_to_copy(&state).as_deref(),
            Some("w 98 end\nrow 99 end\nrow")
        );
        assert!(!follow_view(&state, view_top(&state)), "the view is still");
    }

    #[test]
    fn a_drag_reaches_history_that_lands_after_the_wheel_moved() {
        let mut state = pane(None);
        press(&mut state, 2, 0);
        let before = view_top(&state);
        scroll_back(&state, 2);
        assert!(!follow_view(&state, before), "nothing is held to draw yet");
        land_history(&mut state);
        assert_eq!(
            text_to_copy(&state).as_deref(),
            Some("w 98 end\nrow 99 end\nrow")
        );
    }

    #[test]
    fn a_finished_selection_follows_scrolling_output_and_ends_when_overwritten() {
        let mut state = pane(None);
        press(&mut state, 0, 3);
        drag(&mut state, 6, 3);
        release(&mut state, 6, 3);
        scrolled_to(&mut state, FIRST + 2);
        assert_eq!(text_to_copy(&state).as_deref(), Some("row 103"));

        let mut rows: Vec<Row> = (FIRST + 2..).take(ROWS).map(line).collect();
        rows[1] = row("overwritten");
        update(&mut state, screen(FIRST + 2, rows, None));
        assert!(state.selection.borrow().is_none());
    }

    #[test]
    fn there_is_nothing_to_copy_without_selected_text() {
        let mut state = pane(None);
        assert_eq!(text_to_copy(&state), None, "never selected");
        press(&mut state, 0, 0);
        release(&mut state, 0, 0);
        assert_eq!(text_to_copy(&state), None, "a plain click");
        press(&mut state, 12, 0);
        drag(&mut state, 18, 1);
        assert_eq!(text_to_copy(&state).as_deref(), Some("\nrow 101 end"));
        press(&mut state, 12, 0);
        drag(&mut state, 18, 0);
        assert_eq!(text_to_copy(&state), None, "only blanks");
    }

    #[test]
    fn copying_works_once_the_rows_have_scrolled_off_and_the_pane_has_ended() {
        let mut state = pane(None);
        press(&mut state, 0, 0);
        drag(&mut state, 2, 1);
        release(&mut state, 2, 1);
        scrolled_to(&mut state, FIRST + 50);
        state.ended = Some(EndReason::Closed);
        assert_eq!(text_to_copy(&state).as_deref(), Some("row 100 end\nrow"));
    }
}

#[cfg(test)]
mod end_attachment_tests {
    use std::io::{self, Read};
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    use steg_sdk::{Connection, WireRole};

    use super::end_attachment;
    use crate::client::{self, Client, Writer};

    /// A real socket pair standing in for the one connection's own pair - `Client`'s
    /// reader and `Writer`'s writer sharing clones of the one socket, the same
    /// construction `client.rs`'s own `start_writer_and_client` test helper already uses
    /// (testing-rust.md: "a real socket in one is cheap and is not a double"). Returns the
    /// peer end too, with `read_timeout` already set on it, before this pair's own reader
    /// thread ever starts blocking on the other side of the same socket: setting it only
    /// later, after a real shutdown has already unblocked a real blocked read on this
    /// socket (found empirically, not in any doc), fails with `EINVAL` on this platform -
    /// the existing `start_writer`/`start_writer_and_client` helpers in `client.rs` happen
    /// never to set a timeout after calling `stop`, so this is not a defect they would
    /// have caught. `Client::stop`/`Writer::stop` each shut their own socket down
    /// (`client.rs`'s own doc on both - the reader and the writer share one socket by
    /// design, the same one `shutdown_handle` is a clone of in each), which the peer
    /// observes as EOF on its very next read - a real, end-to-end effect of the pair being
    /// stopped, but not, on its own, a signal of *which* struct's own stop produced it
    /// (review on pull request 212: either one alone already shuts the shared socket
    /// down). `Client::is_stopped`/`Writer::is_stopped`, both test-only, are what the test
    /// below uses to tell the two apart; this peer end is kept for the real-effect check
    /// alongside them.
    fn start_pair(stream: u32, read_timeout: Duration) -> (UnixStream, Client, Writer) {
        let (server_side, app_side) = UnixStream::pair().expect("a socket pair");
        server_side
            .set_read_timeout(Some(read_timeout))
            .expect("set a read timeout before any shutdown can race it");
        let reader_handle = app_side.try_clone().expect("clone for the reader");
        let shutdown_handle = app_side.try_clone().expect("clone for shutdown");

        let mut reader_connection = Connection::new(WireRole::Client, steg_sdk::description());
        reader_connection.open_stream(stream);
        let mut writer_connection = Connection::new(WireRole::Client, steg_sdk::description());
        writer_connection.open_stream(stream);

        let (events, _receiver) = futures::channel::mpsc::unbounded();
        let pages = client::pending_pages();
        let requests = client::pending_requests();
        let app_client = Client::start(
            reader_handle,
            reader_connection,
            shutdown_handle,
            events.clone(),
            pages.clone(),
            requests.clone(),
            Vec::new(),
        );
        let writer = Writer::new(app_side, writer_connection, events, pages, requests);
        (server_side, app_client, writer)
    }

    /// `JoinHandle::join` has no timeout - the same reason `client.rs`'s own `bounded`
    /// helper exists (its module doc) - so the call under test runs on its own thread and
    /// this waits on a plain, timeout-capable channel from the test's own thread instead: a
    /// broken mechanism fails the assertion below, not the test process.
    fn bounded<T: Send>(f: impl FnOnce() -> T + Send) -> T {
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let _ = sender.send(f());
            });
            receiver
                .recv_timeout(Duration::from_secs(2))
                .expect("did not finish within the test's own bound")
        })
    }

    /// Whether `peer`'s own socket has already been shut down from the other side -
    /// `true` for an immediate EOF, `false` if nothing arrives within `peer`'s own read
    /// timeout (`start_pair`'s own doc on why it is set there, up front, rather than
    /// here) - meaning the other side's own socket, and so its reader and writer threads,
    /// are still running. Never waits past that timeout either way - a `peer` whose own
    /// counterpart is stuck, not merely slow, still returns `false` here rather than
    /// hanging the test process.
    fn peer_sees_shutdown_within(peer: &mut UnixStream) -> bool {
        let mut buf = [0_u8; 1];
        match peer.read(&mut buf) {
            Ok(0) => true,
            Ok(_) => panic!("the peer side of this test's own socket never writes anything"),
            Err(err)
                if err.kind() == io::ErrorKind::WouldBlock
                    || err.kind() == io::ErrorKind::TimedOut =>
            {
                false
            }
            Err(err) => panic!("read failed: {err}"),
        }
    }

    /// a-window-to-work-in/26's own single-pair successor to task 25's own
    /// `ends_every_pair_handed_in_not_only_the_first`: this app never has more than one
    /// `(Client, Writer)` pair to end, regardless of how many panes share the connection,
    /// so the three-independent-pairs scenario that test modelled is no longer a shape
    /// this app can produce - proves `end_attachment` ends the one pair's reader thread,
    /// writer thread and socket.
    #[test]
    fn ends_the_one_pairs_reader_writer_and_socket() {
        let (mut peer, mut client, mut writer) = start_pair(7, Duration::from_millis(500));

        bounded(|| {
            end_attachment(&mut client, &mut writer);
        });

        // The check that matters (review on pull request 212, carried forward): `peer_
        // sees_shutdown_within` below is a real effect, but not one this struct's own
        // stop can claim alone - `Client::stop`/`Writer::stop` shut down a clone of the
        // very same socket, so either one alone already produces that peer-side EOF.
        // `is_stopped` reads each struct's own state directly, so a call that stopped
        // the client but not the writer (or the reverse) is caught here too.
        assert!(client.is_stopped(), "the client must be stopped");
        assert!(writer.is_stopped(), "the writer must be stopped");
        assert!(
            peer_sees_shutdown_within(&mut peer),
            "the socket must show the real effect of that stop too"
        );
    }
}

#[cfg(test)]
mod reconciliation_diff_tests {
    use std::collections::{HashMap, HashSet};

    use steg_sdk::PaneId;

    use super::{decide_fresh_layout_removals, decide_new_leaves_to_attach};

    fn pane(raw: u64) -> PaneId {
        PaneId::from_raw(raw)
    }

    /// task.md's own "attach a pane newly present": every fresh leaf `panes` has no
    /// entry for yet, and only those.
    #[test]
    fn leaves_the_fresh_layout_names_but_panes_does_not_have_yet_are_the_ones_to_attach() {
        let panes: HashMap<PaneId, ()> = HashMap::from([(pane(1), ())]);
        let fresh_leaves = [pane(1), pane(2), pane(3)];
        let new_leaves: HashSet<PaneId> =
            decide_new_leaves_to_attach(&panes, &fresh_leaves, |_, ()| false)
                .into_iter()
                .collect();
        assert_eq!(new_leaves, HashSet::from([pane(2), pane(3)]));
    }

    #[test]
    fn a_pane_already_present_is_never_listed_to_attach_again() {
        let panes: HashMap<PaneId, ()> = HashMap::from([(pane(1), ())]);
        let fresh_leaves = [pane(1)];
        assert_eq!(
            decide_new_leaves_to_attach(&panes, &fresh_leaves, |_, ()| false),
            Vec::<PaneId>::new()
        );
    }

    /// The negative control task.md's own "Done when" names by name: a pane the fresh
    /// layout still names is never removed or marked gone, whatever its own `ended`
    /// state reads - `true` and `false` both proven here, deliberately, not just one.
    #[test]
    fn a_pane_the_fresh_layout_still_names_is_never_removed_whatever_its_own_ended_state_reads() {
        let panes: HashMap<PaneId, bool> = HashMap::from([(pane(1), true), (pane(2), false)]);
        let fresh_leaves = [pane(1), pane(2)];
        let (remove_now, mark_layout_gone) =
            decide_fresh_layout_removals(&panes, &fresh_leaves, |ended| *ended);
        assert!(remove_now.is_empty());
        assert!(mark_layout_gone.is_empty());
    }

    /// task.md's own first order: `Ended` arrived first (`ended` already `true` by the
    /// time a fresh layout drops the pane) - both facts are now true, so it is removed
    /// outright, never merely marked.
    #[test]
    fn a_gone_pane_already_ended_is_removed_outright() {
        let panes: HashMap<PaneId, bool> = HashMap::from([(pane(1), true)]);
        let fresh_leaves: [PaneId; 0] = [];
        let (remove_now, mark_layout_gone) =
            decide_fresh_layout_removals(&panes, &fresh_leaves, |ended| *ended);
        assert_eq!(remove_now, vec![pane(1)]);
        assert!(mark_layout_gone.is_empty());
    }

    /// task.md's own other order: the fresh layout is the *first* of the two facts -
    /// `ended` is still `false`, so the pane is only marked, kept drawn, never removed
    /// here (`ClientEvent::Ended`'s own arm is what removes it later, the moment the
    /// second fact arrives).
    #[test]
    fn a_gone_pane_not_yet_ended_is_marked_layout_gone_and_kept_not_removed() {
        let panes: HashMap<PaneId, bool> = HashMap::from([(pane(1), false)]);
        let fresh_leaves: [PaneId; 0] = [];
        let (remove_now, mark_layout_gone) =
            decide_fresh_layout_removals(&panes, &fresh_leaves, |ended| *ended);
        assert!(remove_now.is_empty());
        assert_eq!(mark_layout_gone, vec![pane(1)]);
    }
}

#[cfg(test)]
mod reconciliation_coalescing_tests {
    use steg_sdk::SessionId;

    use super::{Cycle, Reconciliation, on_qualifying_event, take_pending_cycle};

    fn sessions_awaited() -> Reconciliation {
        Reconciliation::AwaitingSessions {
            cycle: Cycle {
                began: 1,
                session: SessionId::from_raw(1),
            },
        }
    }

    /// task.md's own "one reconciliation at a time": idle, a qualifying event starts a
    /// cycle at once, and never sets `pending` to do it.
    #[test]
    fn a_qualifying_event_while_idle_starts_a_cycle_at_once() {
        let mut pending = false;
        assert!(on_qualifying_event(&Reconciliation::Idle, &mut pending));
        assert!(!pending);
    }

    /// The property the orchestrator's own "Done when" names: a second qualifying event
    /// arriving while one is already in flight causes exactly one more cycle, never two
    /// overlapping ones - proven here with no socket at all, since the decision is pure.
    #[test]
    fn a_second_qualifying_event_while_one_is_in_flight_queues_instead_of_starting_a_second_cycle()
    {
        let in_flight = sessions_awaited();
        let mut pending = false;
        assert!(!on_qualifying_event(&in_flight, &mut pending));
        assert!(
            pending,
            "the first event while busy must queue one more cycle"
        );
    }

    /// A third, fourth, however many qualifying events arrive while still busy: still
    /// exactly one pending cycle, never a second one queued behind the first.
    #[test]
    fn further_qualifying_events_while_still_busy_never_queue_a_second_pending_cycle() {
        let in_flight = sessions_awaited();
        let mut pending = false;
        on_qualifying_event(&in_flight, &mut pending);
        assert!(!on_qualifying_event(&in_flight, &mut pending));
        assert!(pending);
    }

    #[test]
    fn take_pending_cycle_reads_and_clears_in_one_step() {
        let mut pending = true;
        assert!(take_pending_cycle(&mut pending));
        assert!(!pending);
        assert!(!take_pending_cycle(&mut pending));
    }
}

#[cfg(test)]
mod retry_bound_tests {
    use super::{MAX_CONSECUTIVE_UNCOMMITTED_CYCLES, should_retry_immediately};

    /// Review round 2's own retry bound: every count below the bound retries at once.
    #[test]
    fn every_count_below_the_bound_retries_immediately() {
        for count in 0..MAX_CONSECUTIVE_UNCOMMITTED_CYCLES {
            assert!(
                should_retry_immediately(count),
                "{count} consecutive uncommitted cycles must still retry at once"
            );
        }
    }

    /// The bound itself: once reached, the window stops retrying and waits for the next
    /// real event instead - proven here, not merely asserted, for the exact value and
    /// the one past it, so a change to the constant alone would not silently widen or
    /// narrow what this test actually checks.
    #[test]
    fn the_bound_itself_and_beyond_do_not_retry() {
        assert!(!should_retry_immediately(
            MAX_CONSECUTIVE_UNCOMMITTED_CYCLES
        ));
        assert!(!should_retry_immediately(
            MAX_CONSECUTIVE_UNCOMMITTED_CYCLES + 1
        ));
    }
}

#[cfg(test)]
mod focus_request_tests {
    use steg_sdk::PaneId;

    use super::{resolve_current_pane, resolve_focus_reply};

    fn pane(raw: u64) -> PaneId {
        PaneId::from_raw(raw)
    }

    /// R1's own full rule (`a-window-to-work-in` task 06): the belief wins over
    /// `current_pane` whenever one is outstanding - no third source, task.md's own words.
    #[test]
    fn the_belief_wins_when_outstanding() {
        assert_eq!(resolve_current_pane(Some((1, pane(2))), pane(1)), pane(2));
    }

    /// With nothing outstanding, `current_pane` stands - the ordinary case, true for
    /// every change made by the CLI, by another window, or by a key (R1's own text).
    #[test]
    fn current_pane_stands_with_nothing_outstanding() {
        assert_eq!(resolve_current_pane(None, pane(1)), pane(1));
    }

    /// A granted focus leaves the clicked pane current, though the last fetched tree still
    /// names the old one - or the fill and the keys would jump back until the next fetch.
    #[test]
    fn a_granted_focus_leaves_the_clicked_pane_current() {
        assert_eq!(
            resolve_focus_reply(Some((7, pane(2))), pane(1), 7, true),
            Some(pane(2))
        );
    }

    #[test]
    fn a_refused_focus_falls_back_to_the_last_fetched_current_pane() {
        assert_eq!(
            resolve_focus_reply(Some((7, pane(2))), pane(1), 7, false),
            Some(pane(1))
        );
    }

    /// Two quick clicks: the first one's reply must not end the second one's belief.
    #[test]
    fn a_reply_to_an_earlier_click_changes_nothing() {
        assert_eq!(
            resolve_focus_reply(Some((8, pane(3))), pane(1), 7, true),
            None
        );
    }

    #[test]
    fn a_reply_with_nothing_outstanding_changes_nothing() {
        assert_eq!(resolve_focus_reply(None, pane(1), 7, true), None);
    }
}

#[cfg(test)]
mod mouse_down_report_bytes_tests {
    use gpui::{Modifiers, MouseButton};
    use steg_sdk::{MouseFormat, MouseMode, MouseTracking, PaneId};

    use super::{MouseDownOutcome, mouse_down_report_bytes};

    fn pane(raw: u64) -> PaneId {
        PaneId::from_raw(raw)
    }

    fn reporting_mode() -> MouseMode {
        MouseMode {
            tracking: MouseTracking::Normal,
            format: MouseFormat::Sgr,
        }
    }

    fn no_shift() -> Modifiers {
        Modifiers::default()
    }

    /// task.md's own "Done when": a `Focus` outcome never produces mouse-report bytes,
    /// even when the clicked pane's own program has mouse reporting on - the property
    /// this function exists to make structurally true, not merely true by coincidence of
    /// what the test happened to pass in.
    #[test]
    fn a_focus_outcome_never_reports_even_with_mouse_reporting_on() {
        assert_eq!(
            mouse_down_report_bytes(
                MouseDownOutcome::Focus(pane(2)),
                Some(reporting_mode()),
                false,
                MouseButton::Left,
                no_shift(),
                (3, 4),
            ),
            None
        );
    }

    /// The negative control task.md's own "Done when" names: with the `Focus`/
    /// `MouseEvent` distinction removed (every outcome treated as `Ordinary`), the
    /// clicked pane's own mouse-report bytes appear for the same, otherwise-identical
    /// input that the test above proves answers `None` - run and posted on this task's
    /// pull request, not reproduced here (a real negative control changes the code under
    /// test, which a unit test cannot do to itself).
    #[test]
    fn an_ordinary_outcome_with_mouse_reporting_on_does_report() {
        assert!(
            mouse_down_report_bytes(
                MouseDownOutcome::Ordinary(pane(1)),
                Some(reporting_mode()),
                false,
                MouseButton::Left,
                no_shift(),
                (3, 4),
            )
            .is_some(),
            "an ordinary click on a pane with mouse reporting on must still report, \
             proving the test above is actually distinguishing the two outcomes"
        );
    }

    /// With no mouse mode at all, neither outcome ever reports - nothing to distinguish
    /// either way, so this is not where the "never both" property could be hiding.
    #[test]
    fn neither_outcome_reports_with_no_mouse_mode() {
        for outcome in [
            MouseDownOutcome::Focus(pane(2)),
            MouseDownOutcome::Ordinary(pane(1)),
        ] {
            assert_eq!(
                mouse_down_report_bytes(
                    outcome,
                    None,
                    false,
                    MouseButton::Left,
                    no_shift(),
                    (3, 4)
                ),
                None
            );
        }
    }
}

#[cfg(test)]
mod declare_sizes_for_layout_tests {
    use std::cell::{Cell, RefCell};
    use std::io::Read;
    use std::os::unix::net::UnixStream;
    use std::rc::Rc;
    use std::time::Duration;

    use gpui::{Bounds, point, px, size};
    use steg_sdk::{
        BlinkRequest, Connection, Cursor, CursorShape, Incoming, Layout, Orientation, PaneId,
        Ratio, RowId, Screen, Size, WireRole,
    };

    use super::{AttachedState, declare_sizes_for_layout};
    use crate::client::{self, Writer};
    use crate::clock::SystemClock;
    use crate::metrics::CellMetrics;
    use crate::model::Model;
    use crate::mouse::PointerCapture;
    use crate::scrollback::Scrollback;
    use crate::size::GridSize;
    use crate::terminal_element;

    /// A real `Writer` over a real socket, the fake server's own peer end - the same
    /// construction `end_attachment_tests`/`send_pasted_text_tests` already use (this
    /// file's own established per-module convention, never a shared helper).
    fn writer_and_server(streams: &[u32]) -> (UnixStream, Connection, Writer) {
        let (server_side, app_side) = UnixStream::pair().expect("a socket pair");
        server_side
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set a read timeout");
        let mut writer_connection = Connection::new(WireRole::Client, steg_sdk::description());
        for &stream in streams {
            writer_connection.open_stream(stream);
        }
        let (events, _receiver) = futures::channel::mpsc::unbounded();
        let writer = Writer::new(
            app_side,
            writer_connection,
            events,
            client::pending_pages(),
            client::pending_requests(),
        );
        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        for &stream in streams {
            server_connection.open_stream(stream);
        }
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

    /// A minimal, real `AttachedState` - the same shape `force_release_every_pane_tests`'s
    /// own `test_attached_state` already proves constructible with no window at all
    /// (`crates/app/CLAUDE.md`), widened here to take `declared_size` explicitly: seeded
    /// away from whatever this test's own content/metrics will actually compute, so a
    /// declare that happens is never confused with one that would have happened anyway.
    fn test_pane(stream: u32, pane_target: &str) -> AttachedState {
        let model = Rc::new(RefCell::new(Model::from_snapshot(Screen {
            wraps: Vec::new(),
            rows: Vec::new(),
            cursor: Cursor {
                x: 0,
                y: 0,
                visible: true,
                blinking: false,
                blink_request: BlinkRequest::NoRequest,
                shape: CursorShape::Block,
            },
            size: Size::new(80, 24),
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys: false,
            disambiguate_keys: false,
            alternate_screen: false,
            top_row: RowId {
                epoch: 0,
                offset: 0,
            },
            oldest_row: RowId {
                epoch: 0,
                offset: 0,
            },
        })));
        AttachedState {
            model,
            metrics: CellMetrics {
                cell_width: px(8.0),
                line_height: px(16.0),
                family: "test".into(),
                font_size: px(13.0),
                ligatures: false,
                fallbacks: [].into(),
            },
            row_cache: terminal_element::row_cache(),
            cursor_fade: terminal_element::cursor_fade_state(Rc::new(SystemClock)),
            stream,
            pane_target: pane_target.to_owned(),
            declared_size: Cell::new(GridSize {
                columns: 1,
                rows: 1,
            }),
            last_bounds: Rc::new(Cell::new(None)),
            ended: None,
            scrollback: Rc::new(RefCell::new(Scrollback::new())),
            scroll_carry: Cell::new(0.0),
            pointer_capture: PointerCapture::default(),
            selection: Rc::default(),
            reaching: RefCell::default(),
            layout_gone: false,
            run: Some(1),
            asked: 0,
            seen: Rc::default(),
            refusal: None,
        }
    }

    fn pane(raw: u64) -> PaneId {
        PaneId::from_raw(raw)
    }

    /// Task 04's own order (task.md), proven directly against the wire for two panes
    /// sharing a layout: each pane's own `pane.declare-size` reaches the server exactly
    /// once, then one `tab.declare-size` - the orchestrator's own "each program resized
    /// once" read as a count, never a presence check (a double-declare would pass a
    /// presence check and still be the wrong behaviour).
    #[test]
    fn declares_each_pane_exactly_once_then_the_tab_wide_call_exactly_once() {
        let (mut server_side, mut server_connection, mut writer) = writer_and_server(&[7, 8]);
        let mut panes = std::collections::HashMap::from([
            (pane(1), test_pane(7, "sess:tab.1")),
            (pane(2), test_pane(8, "sess:tab.2")),
        ]);
        let layout = Layout::Split {
            orientation: Orientation::Horizontal,
            ratio: Ratio::new(500).expect("a valid ratio"),
            first: Box::new(Layout::Pane(pane(1))),
            second: Box::new(Layout::Pane(pane(2))),
        };
        let content = Bounds::new(point(px(0.0), px(0.0)), size(px(400.0), px(200.0)));
        let declared_tab_size = Cell::new(GridSize {
            columns: 1,
            rows: 1,
        });

        declare_sizes_for_layout(
            &crate::layout::pane_rectangles(&layout, content),
            content,
            &mut panes,
            &mut writer,
            "sess:tab",
            &declared_tab_size,
            pane(1),
        );

        let mut pane_declares = 0;
        let mut tab_declares = 0;
        for _ in 0..3 {
            let Incoming::Request { request, .. } =
                read_one(&mut server_side, &mut server_connection)
            else {
                panic!("expected a request frame");
            };
            match request.method.as_str() {
                "pane.declare-size" => pane_declares += 1,
                "tab.declare-size" => tab_declares += 1,
                other => panic!("unexpected method: {other}"),
            }
        }
        assert_eq!(pane_declares, 2, "each pane must be declared exactly once");
        assert_eq!(
            tab_declares, 1,
            "the tab-wide call must be sent exactly once, after every pane's own"
        );
    }

    /// A second call with nothing actually different (the same layout, the same
    /// content) declares nothing further - `size::declare_pane_size_if_due`/`declare_if_
    /// changed`'s own dedup, already relied on by `on_resize`, carries over unchanged to
    /// reconciliation's own completion step since this is the same function either way.
    #[test]
    fn calling_it_again_with_nothing_changed_declares_nothing_further() {
        let (mut server_side, mut server_connection, mut writer) = writer_and_server(&[7]);
        let mut panes = std::collections::HashMap::from([(pane(1), test_pane(7, "sess:tab.1"))]);
        let layout = Layout::Pane(pane(1));
        let content = Bounds::new(point(px(0.0), px(0.0)), size(px(400.0), px(200.0)));
        let declared_tab_size = Cell::new(GridSize {
            columns: 1,
            rows: 1,
        });

        declare_sizes_for_layout(
            &crate::layout::pane_rectangles(&layout, content),
            content,
            &mut panes,
            &mut writer,
            "sess:tab",
            &declared_tab_size,
            pane(1),
        );
        // Drains the first call's own two frames (one pane, one tab-wide - a single
        // pane's layout still gets both, `declare_sizes_for_layout`'s own doc).
        let _ = read_one(&mut server_side, &mut server_connection);
        let _ = read_one(&mut server_side, &mut server_connection);

        declare_sizes_for_layout(
            &crate::layout::pane_rectangles(&layout, content),
            content,
            &mut panes,
            &mut writer,
            "sess:tab",
            &declared_tab_size,
            pane(1),
        );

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
            "nothing changed, so nothing should be declared a second time"
        );
    }
}

/// `a-window-to-work-in` task 11's own end-to-end proof: the full reconciliation cycle
/// (`tab.show` through every outstanding `pane.attach` to `declare_sizes_for_layout`),
/// driven exactly the sequence `begin_reconciliation_cycle`/`handle_show_reply`/
/// `handle_pane_attach_reply`/`commit_reconciliation` perform, over a real `Client`/
/// `Writer` pair and a real fake server - but on plain local state instead of
/// `Attachment`, because those four are `AppWindow` methods that need a real window's
/// `Context`. (An `Attachment` alone can be built in a test: `attachment_tests`.) This is the
/// "window-state test with a fake server whose frames are real" the orchestrator asked
/// for, for each of four scenarios; the sequence itself is the same code reviewed here,
/// not a second copy of the glue's own logic.
#[cfg(test)]
mod reconciliation_cycle_tests {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::io::{Read, Write as _};
    use std::os::unix::net::UnixStream;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use futures::channel::mpsc::UnboundedReceiver;
    use gpui::{Bounds, point, px, size};
    use serde_json::{Map, Value};
    use steg_sdk::{
        BlinkRequest, Connection, Cursor, CursorShape, Incoming, Layout, Orientation, PaneAttached,
        PaneId, Ratio, Response, RowId, Screen, Size, TabRecord, WireRole,
    };

    use super::{
        AttachedState, capturing_pane, decide_fresh_layout_removals, decide_new_leaves_to_attach,
        declare_sizes_for_layout, resolve_current_pane, resolve_focus_reply, settle_focus,
    };
    use crate::client::{self, CallTag, Client, ClientEvent, Writer};
    use crate::clock::SystemClock;
    use crate::layout;
    use crate::metrics::CellMetrics;
    use crate::model::Model;
    use crate::mouse::{self, MouseDownOutcome, PointerCapture};
    use crate::scrollback::Scrollback;
    use crate::size::{self, GridSize};
    use crate::terminal_element;
    use steg_sdk::{ApiError, ErrorCode};

    const TIMEOUT: Duration = Duration::from_secs(2);

    fn pane(raw: u64) -> PaneId {
        PaneId::from_raw(raw)
    }

    /// A real `Client`/`Writer` pair sharing one real events channel, over a real socket
    /// pair - `end_attachment_tests`'s own `start_pair` discards its own receiver;
    /// reading these events for real (`handle_show_reply`/`handle_pane_attach_reply`'s
    /// own job in production) is the entire point here, so this module keeps its own
    /// copy rather than widen that one.
    pub(super) fn start_full_pair(
        streams: &[u32],
    ) -> (UnixStream, Client, Writer, UnboundedReceiver<ClientEvent>) {
        let (server_side, app_side) = UnixStream::pair().expect("a socket pair");
        server_side
            .set_read_timeout(Some(TIMEOUT))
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
        let pages = client::pending_pages();
        let requests = client::pending_requests();
        let app_client = Client::start(
            reader_handle,
            reader_connection,
            shutdown_handle,
            events.clone(),
            pages.clone(),
            requests.clone(),
            Vec::new(),
        );
        let writer = Writer::new(app_side, writer_connection, events, pages, requests);
        (server_side, app_client, writer, receiver)
    }

    fn read_request(
        server_side: &mut UnixStream,
        server_connection: &mut Connection,
    ) -> (u64, steg_sdk::Request) {
        loop {
            if let Some(Incoming::Request { id, request }) = server_connection.poll() {
                return (id, request);
            }
            let mut buf = [0_u8; 65536];
            let n = server_side
                .read(&mut buf)
                .expect("read what the writer wrote");
            assert_ne!(n, 0, "the writer's own handle closed with nothing to read");
            server_connection.receive(&buf[..n]);
        }
    }

    /// The same shape `client.rs`'s own `wait_for_event` already is - copied, not
    /// shared, the same per-module convention this file's own test modules already use.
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

    pub(super) fn test_pane(stream: u32, pane_target: &str) -> AttachedState {
        let model = Rc::new(RefCell::new(Model::from_snapshot(Screen {
            wraps: Vec::new(),
            rows: Vec::new(),
            cursor: Cursor {
                x: 0,
                y: 0,
                visible: true,
                blinking: false,
                blink_request: BlinkRequest::NoRequest,
                shape: CursorShape::Block,
            },
            size: Size::new(80, 24),
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys: false,
            disambiguate_keys: false,
            alternate_screen: false,
            top_row: RowId {
                epoch: 0,
                offset: 0,
            },
            oldest_row: RowId {
                epoch: 0,
                offset: 0,
            },
        })));
        AttachedState {
            model,
            metrics: CellMetrics {
                cell_width: px(8.0),
                line_height: px(16.0),
                family: "test".into(),
                font_size: px(13.0),
                ligatures: false,
                fallbacks: [].into(),
            },
            row_cache: terminal_element::row_cache(),
            cursor_fade: terminal_element::cursor_fade_state(Rc::new(SystemClock)),
            stream,
            pane_target: pane_target.to_owned(),
            declared_size: Cell::new(GridSize {
                columns: 1,
                rows: 1,
            }),
            last_bounds: Rc::new(Cell::new(None)),
            ended: None,
            scrollback: Rc::new(RefCell::new(Scrollback::new())),
            scroll_carry: Cell::new(0.0),
            pointer_capture: PointerCapture::default(),
            selection: Rc::default(),
            reaching: RefCell::default(),
            layout_gone: false,
            run: Some(1),
            asked: 0,
            seen: Rc::default(),
            refusal: None,
        }
    }

    pub(super) fn sample_attached(stream: u32) -> PaneAttached {
        PaneAttached {
            stream,
            run: None,
            snapshot: Screen {
                wraps: Vec::new(),
                rows: Vec::new(),
                cursor: Cursor {
                    x: 0,
                    y: 0,
                    visible: true,
                    blinking: false,
                    blink_request: BlinkRequest::NoRequest,
                    shape: CursorShape::Block,
                },
                size: Size::new(80, 24),
                mouse: None,
                bracketed_paste: false,
                application_cursor_keys: false,
                disambiguate_keys: false,
                alternate_screen: false,
                top_row: RowId {
                    epoch: 0,
                    offset: 0,
                },
                oldest_row: RowId {
                    epoch: 0,
                    offset: 0,
                },
            },
        }
    }

    /// The tab-wide size a real window would already have declared for `content`, before
    /// any reconciliation cycle this test goes on to drive - the same computation
    /// `declare_sizes_for_layout` itself makes (review round 2's own nit: seeding
    /// `declared_tab_size` with an arbitrary, never-really-declared value makes a cycle
    /// that changes no window size at all still look like it sends a tab-wide declare,
    /// an artefact of the test's own setup, not of a real split, close or focus, none of
    /// which ever change the tab's own content area). `test_pane`'s own metrics
    /// (`cell_width: 8.0, line_height: 16.0`) are hard-coded here to match, since every
    /// `AttachedState` these tests build already shares them.
    fn real_tab_wide_size(content: Bounds<gpui::Pixels>) -> GridSize {
        let padded = size::padded_bounds(
            content,
            terminal_element::CONTENT_PADDING_HORIZONTAL,
            terminal_element::CONTENT_PADDING_VERTICAL,
        );
        size::grid_size(
            f32::from(padded.size.width),
            f32::from(padded.size.height),
            8.0,
            16.0,
        )
    }

    /// Drives one full reconciliation cycle - exactly the sequence `begin_reconciliation_
    /// cycle` through `commit_reconciliation` perform in production, called here in the
    /// same order, over the same real `Writer`/fake server - on the plain local state a
    /// test can actually hold. `fresh` is this cycle's own `tab.show` answer;
    /// `attach_results` supplies one result per leaf `fresh.layout.leaves()` names that
    /// `panes` does not have yet (panics if one is missing - a test bug, not a production
    /// one, the same posture `handle_pane_attach_reply`'s own doc already states for a
    /// leaf a test fails to answer for).
    ///
    /// Review round 2's own "all or nothing" decision: if any attach this cycle sent was
    /// refused, `fresh` is never committed - `layout`/`current_pane`/every removal stay
    /// exactly as they were, `consecutive_uncommitted_cycles` increments (the caller's
    /// own job to check against `should_retry_immediately`/`MAX_CONSECUTIVE_UNCOMMITTED_
    /// CYCLES` and call this again if it says so, the same way `handle_pane_attach_reply`
    /// itself does); a pane this cycle *did* successfully attach despite another one's own
    /// refusal is still inserted into `panes`/`streams` regardless (its own stream is
    /// real, already open on the reader's side - never left dangling), just not named by
    /// any committed layout until a later, fully-successful cycle does. Returns whether
    /// this cycle committed.
    #[expect(
        clippy::too_many_arguments,
        reason = "a test-only replica of five production methods' combined state, never a public signature - splitting it into several calls would only let a test forget one of them"
    )]
    fn run_cycle(
        server_side: &mut UnixStream,
        server_connection: &mut Connection,
        writer: &mut Writer,
        events: &mut UnboundedReceiver<ClientEvent>,
        tab_target: &str,
        content: Bounds<gpui::Pixels>,
        streams: &mut HashMap<u32, PaneId>,
        panes: &mut HashMap<PaneId, AttachedState>,
        layout: &mut Layout,
        current_pane: &mut PaneId,
        declared_tab_size: &Cell<GridSize>,
        consecutive_uncommitted_cycles: &mut u8,
        unanswered_focus_request: &mut Option<(CallTag, PaneId)>,
        fresh: TabRecord,
        mut attach_results: HashMap<PaneId, Result<PaneAttached, steg_sdk::ApiError>>,
    ) -> bool {
        let show_tag: CallTag = 1;
        let mut params = Map::new();
        params.insert("target".to_owned(), Value::String(tab_target.to_owned()));
        writer.call(show_tag, "tab.show".to_owned(), params);
        let (id, request) = read_request(server_side, server_connection);
        assert_eq!(request.method, "tab.show");
        let reply_value = serde_json::to_value(&fresh).expect("TabRecord always serialises");
        server_side
            .write_all(&Connection::reply(id, Response::Ok(reply_value)))
            .expect("write the tab.show reply");
        let event = wait_for_event(events, TIMEOUT);
        let ClientEvent::CallReply {
            tag,
            result: Ok(value),
        } = event
        else {
            panic!("expected a successful CallReply for tab.show, got {event:?}");
        };
        assert_eq!(tag, show_tag);
        let decoded_fresh: TabRecord =
            serde_json::from_value(value).expect("the reply decodes as a TabRecord");
        assert_eq!(
            decoded_fresh, fresh,
            "the decoded reply must match what was sent"
        );

        let fresh_leaves = fresh.layout.leaves();
        let new_leaves = decide_new_leaves_to_attach(panes, &fresh_leaves, |_, _| false);
        let mut any_refused = false;
        for (offset, pane_id) in new_leaves.iter().enumerate() {
            let attach_tag: CallTag = 100 + offset as u64;
            let pane_target = format!("{tab_target}.{pane_id}");
            writer.attach(attach_tag, pane_target.clone());
            let (attach_id, attach_request) = read_request(server_side, server_connection);
            assert_eq!(attach_request.method, "pane.attach");
            let result = attach_results
                .remove(pane_id)
                .unwrap_or_else(|| panic!("test must supply an attach result for {pane_id}"));
            match result {
                Ok(attached) => {
                    let attach_reply =
                        serde_json::to_value(&attached).expect("PaneAttached serialises");
                    server_side
                        .write_all(&Connection::reply(attach_id, Response::Ok(attach_reply)))
                        .expect("write the pane.attach reply");
                    // The fake server's own half of a real attach (the same fix task 29's
                    // own attach test needed): a real server already has the new stream
                    // registered on its own accepting connection the moment it replies
                    // with one - this harness's own `server_connection` needs the same,
                    // or decoding anything the writer later sends on it would fail on
                    // this test's own fake server, never the production code this test
                    // is actually proving.
                    server_connection.open_stream(attached.stream);
                    let event = wait_for_event(events, TIMEOUT);
                    let ClientEvent::Attached {
                        tag,
                        result: Ok(got_attached),
                    } = event
                    else {
                        panic!("expected a successful Attached event, got {event:?}");
                    };
                    assert_eq!(tag, attach_tag);
                    writer.register_stream(got_attached.stream);
                    streams.insert(got_attached.stream, *pane_id);
                    panes.insert(*pane_id, test_pane(got_attached.stream, &pane_target));
                }
                Err(refusal) => {
                    server_side
                        .write_all(&Connection::reply(attach_id, Response::Error(refusal)))
                        .expect("write the pane.attach refusal");
                    let event = wait_for_event(events, TIMEOUT);
                    let ClientEvent::Attached {
                        tag,
                        result: Err(_),
                    } = event
                    else {
                        panic!("expected a refused Attached event, got {event:?}");
                    };
                    assert_eq!(tag, attach_tag);
                    any_refused = true;
                }
            }
        }

        let committed = if any_refused {
            *consecutive_uncommitted_cycles = consecutive_uncommitted_cycles.saturating_add(1);
            false
        } else {
            *consecutive_uncommitted_cycles = 0;
            let settled = settle_focus(*unanswered_focus_request, None, show_tag, &fresh);
            *unanswered_focus_request = settled.unanswered;
            let (remove_now, mark_layout_gone) =
                decide_fresh_layout_removals(panes, &fresh_leaves, |state: &AttachedState| {
                    state.ended.is_some()
                });
            for pane_id in mark_layout_gone {
                if let Some(state) = panes.get_mut(&pane_id) {
                    state.layout_gone = true;
                }
            }
            for pane_id in remove_now {
                if let Some(state) = panes.remove(&pane_id) {
                    streams.remove(&state.stream);
                }
            }
            *layout = fresh.layout;
            if panes.contains_key(&settled.current_pane) {
                *current_pane = settled.current_pane;
            }
            declare_sizes_for_layout(
                &crate::layout::pane_rectangles(layout, content),
                content,
                panes,
                writer,
                tab_target,
                declared_tab_size,
                *current_pane,
            );
            true
        };

        // Every leaf the committed layout names has an entry in `panes`, and
        // `current_pane` is one of them - checked here unconditionally, committed or
        // not, the same as production: an aborted cycle changes nothing committed at
        // all, so the invariant holds trivially then too (review round 2's own finding:
        // the first version of this harness checked this only assuming every cycle
        // commits, which is exactly the assumption that let the bug through).
        for leaf in layout.leaves() {
            assert!(
                panes.contains_key(&leaf),
                "every leaf of the committed layout must have a panes entry: {leaf} does not"
            );
        }
        assert!(
            panes.contains_key(current_pane),
            "current_pane must always name a pane actually in panes"
        );

        committed
    }

    fn drain_declare_calls(
        server_side: &mut UnixStream,
        server_connection: &mut Connection,
        count: usize,
    ) -> Vec<String> {
        (0..count)
            .map(|_| read_request(server_side, server_connection).1.method)
            .collect()
    }

    /// The Done-when's own functional test, advisor-corrected: proves `Writer` sends to
    /// the right pane's own target after reconciliation has added a pane that did not
    /// exist when the window attached - through real **input**, never a declare-size
    /// (which reaches the wire whether or not `register_stream` ran at all, task 29's own
    /// finding; only a `Data` frame proves the stream was actually registered).
    #[test]
    fn writer_sends_input_to_the_right_target_after_reconciliation_adds_a_pane() {
        let (mut server_side, _client, mut writer, mut events) = start_full_pair(&[7]);
        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(7);

        let mut streams = HashMap::from([(7_u32, pane(1))]);
        let mut panes = HashMap::from([(pane(1), test_pane(7, "sess:tab.1"))]);
        let mut layout = Layout::Pane(pane(1));
        let mut current_pane = pane(1);
        let declared_tab_size = Cell::new(GridSize {
            columns: 1,
            rows: 1,
        });
        let content = Bounds::new(point(px(0.0), px(0.0)), size(px(400.0), px(200.0)));

        let fresh = TabRecord {
            id: steg_sdk::TabId::from_raw(1),
            label: None,
            title: None,
            position: 1,
            current_pane: pane(1),
            layout: Layout::Split {
                orientation: Orientation::Horizontal,
                ratio: Ratio::new(500).expect("a valid ratio"),
                first: Box::new(Layout::Pane(pane(1))),
                second: Box::new(Layout::Pane(pane(2))),
            },
            shown_status: None,
            zoomed: None,
        };

        let mut consecutive_uncommitted_cycles = 0_u8;
        let mut unanswered_focus_request: Option<(CallTag, PaneId)> = None;
        let committed = run_cycle(
            &mut server_side,
            &mut server_connection,
            &mut writer,
            &mut events,
            "sess:tab",
            content,
            &mut streams,
            &mut panes,
            &mut layout,
            &mut current_pane,
            &declared_tab_size,
            &mut consecutive_uncommitted_cycles,
            &mut unanswered_focus_request,
            fresh,
            HashMap::from([(pane(2), Ok(sample_attached(9)))]),
        );
        assert!(committed);

        // Two declares follow `run_cycle`'s own commit (each pane's own, then the
        // tab-wide one) - drained before the real proof below, which is the new pane's
        // own stream, never a declare.
        let methods = drain_declare_calls(&mut server_side, &mut server_connection, 3);
        assert_eq!(
            methods,
            vec!["pane.declare-size", "pane.declare-size", "tab.declare-size"]
        );

        writer.send_input(9, b"hello".to_vec());
        loop {
            if let Some(incoming) = server_connection.poll() {
                assert!(
                    matches!(&incoming, Incoming::Data { stream: 9, bytes } if bytes == b"hello"),
                    "expected input on the new pane's own stream, got {incoming:?}"
                );
                break;
            }
            let mut buf = [0_u8; 65536];
            let n = server_side.read(&mut buf).expect("read the input");
            assert_ne!(n, 0);
            server_connection.receive(&buf[..n]);
        }
    }

    /// The orchestrator's own first scenario: `steg pane split` and the new pane
    /// appears, each program resized once to its true size - the existing pane's own
    /// rectangle changes too (the tab now has two), so "each" means both, not only the
    /// new one.
    ///
    /// This is also what pins the stills question review round 2 raised: `pane.split`'s
    /// own dispatch re-focuses the new pane but emits no focus event for it at all
    /// (task.md's own citation against `crates/server/src/runtime/start.rs`/`events.rs`),
    /// and this test never sends a `PaneFocused`/`TabFocused` event, only the one cycle
    /// the `pane.created` event itself causes, and `current_pane` still ends on the new pane
    /// (`fresh.current_pane`, carried by `tab.show`'s own reply alone). The window learns
    /// a split's own new focus from that cycle, never from a dedicated focus event - so a
    /// still taken before that one cycle's own commit lands would show the *old* pane
    /// still current, not a bug, the capture tool's own known gap (no sound wait for
    /// reconciliation yet).
    #[test]
    fn a_split_attaches_the_new_pane_and_resizes_every_pane_in_the_tab_exactly_once() {
        let (mut server_side, _client, mut writer, mut events) = start_full_pair(&[7]);
        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(7);

        let mut streams = HashMap::from([(7_u32, pane(1))]);
        let mut panes = HashMap::from([(pane(1), test_pane(7, "sess:tab.1"))]);
        let mut layout = Layout::Pane(pane(1));
        let mut current_pane = pane(1);
        let content = Bounds::new(point(px(0.0), px(0.0)), size(px(400.0), px(200.0)));
        // Review round 2's own nit: a real split never changes the tab's own content
        // area, so a real window would already have this declared from before the
        // split - seeded here with the same real value, not an arbitrary one, so the
        // assertion below reflects what a real split actually sends.
        let declared_tab_size = Cell::new(real_tab_wide_size(content));

        let fresh = TabRecord {
            id: steg_sdk::TabId::from_raw(1),
            label: None,
            title: None,
            position: 1,
            current_pane: pane(2),
            layout: Layout::Split {
                orientation: Orientation::Horizontal,
                ratio: Ratio::new(500).expect("a valid ratio"),
                first: Box::new(Layout::Pane(pane(1))),
                second: Box::new(Layout::Pane(pane(2))),
            },
            shown_status: None,
            zoomed: None,
        };

        let mut consecutive_uncommitted_cycles = 0_u8;
        let mut unanswered_focus_request: Option<(CallTag, PaneId)> = None;
        let committed = run_cycle(
            &mut server_side,
            &mut server_connection,
            &mut writer,
            &mut events,
            "sess:tab",
            content,
            &mut streams,
            &mut panes,
            &mut layout,
            &mut current_pane,
            &declared_tab_size,
            &mut consecutive_uncommitted_cycles,
            &mut unanswered_focus_request,
            fresh,
            HashMap::from([(pane(2), Ok(sample_attached(9)))]),
        );
        assert!(committed);

        assert_eq!(panes.len(), 2);
        assert!(streams.contains_key(&9));
        assert_eq!(current_pane, pane(2), "the split's own refocus wins");

        let methods = drain_declare_calls(&mut server_side, &mut server_connection, 2);
        assert_eq!(
            methods,
            vec!["pane.declare-size", "pane.declare-size"],
            "both panes must be resized exactly once; a real split sends no tab-wide \
             declare at all - the tab's own content area never changes, only how it is \
             split between panes, and `declared_tab_size` already held the right value"
        );
    }

    /// The orchestrator's own second scenario: `steg pane close` of a pane, once its own
    /// `Ended` has already arrived (the natural-exit case), removes it entirely and
    /// resizes the one remaining pane exactly once.
    #[test]
    fn a_close_after_ended_removes_the_pane_and_resizes_the_remaining_one_exactly_once() {
        let (mut server_side, _client, mut writer, mut events) = start_full_pair(&[7, 8]);
        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(7);
        server_connection.open_stream(8);

        let mut panes = HashMap::from([
            (pane(1), test_pane(7, "sess:tab.1")),
            (pane(2), test_pane(8, "sess:tab.2")),
        ]);
        panes.get_mut(&pane(2)).expect("just inserted").ended = Some(steg_sdk::EndReason::Closed);
        let mut streams = HashMap::from([(7_u32, pane(1)), (8_u32, pane(2))]);
        let mut layout = Layout::Split {
            orientation: Orientation::Horizontal,
            ratio: Ratio::new(500).expect("a valid ratio"),
            first: Box::new(Layout::Pane(pane(1))),
            second: Box::new(Layout::Pane(pane(2))),
        };
        let mut current_pane = pane(1);
        let content = Bounds::new(point(px(0.0), px(0.0)), size(px(400.0), px(200.0)));
        // Same nit as the split test above: a close never changes the tab's own
        // content area either, only how many panes share it - seeded with the real
        // value so the assertion below reflects what a real close actually sends.
        let declared_tab_size = Cell::new(real_tab_wide_size(content));

        let fresh = TabRecord {
            id: steg_sdk::TabId::from_raw(1),
            label: None,
            title: None,
            position: 1,
            current_pane: pane(1),
            layout: Layout::Pane(pane(1)),
            shown_status: None,
            zoomed: None,
        };

        let mut consecutive_uncommitted_cycles = 0_u8;
        let mut unanswered_focus_request: Option<(CallTag, PaneId)> = None;
        let committed = run_cycle(
            &mut server_side,
            &mut server_connection,
            &mut writer,
            &mut events,
            "sess:tab",
            content,
            &mut streams,
            &mut panes,
            &mut layout,
            &mut current_pane,
            &declared_tab_size,
            &mut consecutive_uncommitted_cycles,
            &mut unanswered_focus_request,
            fresh,
            HashMap::new(),
        );
        assert!(committed);

        assert_eq!(
            panes.len(),
            1,
            "the ended, now-gone pane must be removed entirely"
        );
        assert!(!panes.contains_key(&pane(2)));
        assert!(
            !streams.contains_key(&8),
            "its own stream entry must go with it"
        );

        let methods = drain_declare_calls(&mut server_side, &mut server_connection, 1);
        assert_eq!(
            methods,
            vec!["pane.declare-size"],
            "the survivor is resized exactly once; a real close sends no tab-wide \
             declare either, for the same reason a real split does not"
        );
    }

    /// The orchestrator's own third scenario: `steg pane focus` of another pane moves
    /// `current_pane` - the one belief keyboard, mouse and typing route through
    /// (`current_pane_for_display`) - with no attach or detach at all, same layout.
    #[test]
    fn a_focus_moves_current_pane_with_no_attach_or_detach() {
        let (mut server_side, _client, mut writer, mut events) = start_full_pair(&[7, 8]);
        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(7);
        server_connection.open_stream(8);

        let mut panes = HashMap::from([
            (pane(1), test_pane(7, "sess:tab.1")),
            (pane(2), test_pane(8, "sess:tab.2")),
        ]);
        let mut streams = HashMap::from([(7_u32, pane(1)), (8_u32, pane(2))]);
        let mut layout = Layout::Split {
            orientation: Orientation::Horizontal,
            ratio: Ratio::new(500).expect("a valid ratio"),
            first: Box::new(Layout::Pane(pane(1))),
            second: Box::new(Layout::Pane(pane(2))),
        };
        let mut current_pane = pane(1);
        let declared_tab_size = Cell::new(GridSize {
            columns: 40,
            rows: 24,
        });
        let content = Bounds::new(point(px(0.0), px(0.0)), size(px(400.0), px(200.0)));

        let fresh = TabRecord {
            id: steg_sdk::TabId::from_raw(1),
            label: None,
            title: None,
            position: 1,
            current_pane: pane(2),
            layout: layout.clone(),
            shown_status: None,
            zoomed: None,
        };

        let mut consecutive_uncommitted_cycles = 0_u8;
        let mut unanswered_focus_request: Option<(CallTag, PaneId)> = None;
        let committed = run_cycle(
            &mut server_side,
            &mut server_connection,
            &mut writer,
            &mut events,
            "sess:tab",
            content,
            &mut streams,
            &mut panes,
            &mut layout,
            &mut current_pane,
            &declared_tab_size,
            &mut consecutive_uncommitted_cycles,
            &mut unanswered_focus_request,
            fresh,
            HashMap::new(),
        );
        assert!(committed);

        assert_eq!(current_pane, pane(2));
        assert_eq!(
            panes.len(),
            2,
            "no attach or detach for a focus-only change"
        );
    }

    /// `a-window-to-work-in` task 06's own holding point: a reconciliation cycle that
    /// commits, for *any* reason, clears a focus request sent before its `tab.show` - never
    /// only its own `pane.focus` reply. Seeded here with a belief naming a pane entirely
    /// unrelated to this cycle's own cause (a split elsewhere), to prove the clearing is
    /// not keyed to what the fresh record happens to say.
    #[test]
    fn a_reconciliation_cycle_that_commits_clears_the_focus_belief_for_any_reason() {
        let (mut server_side, _client, mut writer, mut events) = start_full_pair(&[7]);
        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(7);

        let mut streams = HashMap::from([(7_u32, pane(1))]);
        let mut panes = HashMap::from([(pane(1), test_pane(7, "sess:tab.1"))]);
        let mut layout = Layout::Pane(pane(1));
        let mut current_pane = pane(1);
        let content = Bounds::new(point(px(0.0), px(0.0)), size(px(400.0), px(200.0)));
        let declared_tab_size = Cell::new(real_tab_wide_size(content));

        let fresh = TabRecord {
            id: steg_sdk::TabId::from_raw(1),
            label: None,
            title: None,
            position: 1,
            current_pane: pane(1),
            layout: Layout::Pane(pane(1)),
            shown_status: None,
            zoomed: None,
        };

        let mut consecutive_uncommitted_cycles = 0_u8;
        // A belief already outstanding before this cycle starts, for a reason this
        // cycle's own cause (whatever triggered it) knows nothing about: `run_cycle`'s own
        // `tab.show` is tagged 1.
        let mut unanswered_focus_request: Option<(CallTag, PaneId)> = Some((0, pane(1)));
        let committed = run_cycle(
            &mut server_side,
            &mut server_connection,
            &mut writer,
            &mut events,
            "sess:tab",
            content,
            &mut streams,
            &mut panes,
            &mut layout,
            &mut current_pane,
            &declared_tab_size,
            &mut consecutive_uncommitted_cycles,
            &mut unanswered_focus_request,
            fresh,
            HashMap::new(),
        );

        assert!(committed);
        assert_eq!(
            unanswered_focus_request, None,
            "a committed cycle must clear the belief, whatever it was"
        );
    }

    /// The orchestrator's own fourth scenario: a second split straight after the first
    /// never leaves the window half-updated - two cycles run one after the other (never
    /// concurrently; the coalescing rule that guarantees that is `reconciliation_
    /// coalescing_tests`'s own proof, not repeated here), and the state after both
    /// reflects only the second, final layout - never the first's own, briefly correct,
    /// intermediate one.
    #[test]
    fn a_second_split_straight_after_the_first_ends_on_the_final_layout_never_an_intermediate() {
        let (mut server_side, _client, mut writer, mut events) = start_full_pair(&[7]);
        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(7);

        let mut streams = HashMap::from([(7_u32, pane(1))]);
        let mut panes = HashMap::from([(pane(1), test_pane(7, "sess:tab.1"))]);
        let mut layout = Layout::Pane(pane(1));
        let mut current_pane = pane(1);
        let content = Bounds::new(point(px(0.0), px(0.0)), size(px(400.0), px(200.0)));
        let declared_tab_size = Cell::new(real_tab_wide_size(content));
        let mut consecutive_uncommitted_cycles = 0_u8;
        let mut unanswered_focus_request: Option<(CallTag, PaneId)> = None;

        let first_split = TabRecord {
            id: steg_sdk::TabId::from_raw(1),
            label: None,
            title: None,
            position: 1,
            current_pane: pane(2),
            layout: Layout::Split {
                orientation: Orientation::Horizontal,
                ratio: Ratio::new(500).expect("a valid ratio"),
                first: Box::new(Layout::Pane(pane(1))),
                second: Box::new(Layout::Pane(pane(2))),
            },
            shown_status: None,
            zoomed: None,
        };
        let committed = run_cycle(
            &mut server_side,
            &mut server_connection,
            &mut writer,
            &mut events,
            "sess:tab",
            content,
            &mut streams,
            &mut panes,
            &mut layout,
            &mut current_pane,
            &declared_tab_size,
            &mut consecutive_uncommitted_cycles,
            &mut unanswered_focus_request,
            first_split,
            HashMap::from([(pane(2), Ok(sample_attached(9)))]),
        );
        assert!(committed);
        // Two pane declares, no tab-wide one (the same real-split shape the dedicated
        // split test above proves) - drained here only to clear the wire before the
        // second cycle, not re-asserted.
        let _ = drain_declare_calls(&mut server_side, &mut server_connection, 2);

        let second_split = TabRecord {
            id: steg_sdk::TabId::from_raw(1),
            label: None,
            title: None,
            position: 1,
            current_pane: pane(3),
            layout: Layout::Split {
                orientation: Orientation::Horizontal,
                ratio: Ratio::new(333).expect("a valid ratio"),
                first: Box::new(Layout::Pane(pane(1))),
                second: Box::new(Layout::Split {
                    orientation: Orientation::Vertical,
                    ratio: Ratio::new(500).expect("a valid ratio"),
                    first: Box::new(Layout::Pane(pane(2))),
                    second: Box::new(Layout::Pane(pane(3))),
                }),
            },
            shown_status: None,
            zoomed: None,
        };
        let committed = run_cycle(
            &mut server_side,
            &mut server_connection,
            &mut writer,
            &mut events,
            "sess:tab",
            content,
            &mut streams,
            &mut panes,
            &mut layout,
            &mut current_pane,
            &declared_tab_size,
            &mut consecutive_uncommitted_cycles,
            &mut unanswered_focus_request,
            second_split,
            HashMap::from([(pane(3), Ok(sample_attached(10)))]),
        );
        assert!(committed);

        assert_eq!(panes.len(), 3, "only the final layout's own three panes");
        assert_eq!(
            current_pane,
            pane(3),
            "the final layout's own current_pane, not the first's"
        );
        assert!(streams.contains_key(&9));
        assert!(streams.contains_key(&10));
    }

    /// Review round 2's own Important finding, a real bug: the fresh record names a new
    /// pane as current; that pane's own attach is refused (it is already gone); the pane
    /// that *was* current is also gone from the fresh layout, already `ended` (the
    /// two-fact rule's own "remove outright" case). Committing anyway would leave a
    /// layout naming a leaf `panes` has no entry for (the refused new pane) and
    /// `current_pane` naming nothing at all (the old one, just removed) - exactly the two
    /// invariants `run_cycle` itself asserts after every call, with no further cycle to
    /// repair either one. The fix: the refusal means `fresh` is stale, so none of it - not
    /// the removal either - is committed; the old, consistent state is kept untouched.
    ///
    /// Negative control (posted on this task's pull request): a scratch edit making
    /// `run_cycle` commit unconditionally, the same way the first version of this task
    /// did, fails this exact test - `layout` ends up naming the refused pane with no
    /// entry, `current_pane` ends up naming the removed one, and `run_cycle`'s own
    /// invariant assertions at the end of the very same call catch both at once.
    #[test]
    fn a_refused_new_current_pane_together_with_the_old_ones_removal_commits_neither() {
        let (mut server_side, _client, mut writer, mut events) = start_full_pair(&[7]);
        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(7);

        let old_current = pane(1);
        let mut panes = HashMap::from([(old_current, test_pane(7, "sess:tab.1"))]);
        panes.get_mut(&old_current).expect("just inserted").ended =
            Some(steg_sdk::EndReason::Closed);
        let mut streams = HashMap::from([(7_u32, old_current)]);
        let mut layout = Layout::Pane(old_current);
        let mut current_pane = old_current;
        let content = Bounds::new(point(px(0.0), px(0.0)), size(px(400.0), px(200.0)));
        let declared_tab_size = Cell::new(real_tab_wide_size(content));
        let mut consecutive_uncommitted_cycles = 0_u8;
        let mut unanswered_focus_request: Option<(CallTag, PaneId)> = None;

        let new_current = pane(2);
        let fresh = TabRecord {
            id: steg_sdk::TabId::from_raw(1),
            label: None,
            title: None,
            position: 1,
            current_pane: new_current,
            layout: Layout::Pane(new_current),
            shown_status: None,
            zoomed: None,
        };

        let committed = run_cycle(
            &mut server_side,
            &mut server_connection,
            &mut writer,
            &mut events,
            "sess:tab",
            content,
            &mut streams,
            &mut panes,
            &mut layout,
            &mut current_pane,
            &declared_tab_size,
            &mut consecutive_uncommitted_cycles,
            &mut unanswered_focus_request,
            fresh,
            HashMap::from([(
                new_current,
                Err(steg_sdk::ApiError::new(
                    steg_sdk::ErrorCode::NoSuchTarget,
                    "already gone",
                )),
            )]),
        );

        assert!(!committed, "a refused attach must never commit the cycle");
        assert_eq!(layout, Layout::Pane(old_current), "the old layout stands");
        assert_eq!(current_pane, old_current, "the old current_pane stands");
        assert!(
            panes.contains_key(&old_current),
            "the old current pane must not be removed by a cycle that did not commit"
        );
        assert_eq!(consecutive_uncommitted_cycles, 1);
    }

    /// The orchestrator's own other named case: a refused attach alone, nothing else
    /// about the tree changed - the state is untouched, and the very next cycle (run
    /// again here, simulating the immediate retry `handle_pane_attach_reply` itself
    /// drives) converges once the same pane answers successfully instead.
    #[test]
    fn a_refused_attach_alone_leaves_state_untouched_and_the_next_cycle_converges() {
        let (mut server_side, _client, mut writer, mut events) = start_full_pair(&[7]);
        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(7);

        let mut panes = HashMap::from([(pane(1), test_pane(7, "sess:tab.1"))]);
        let mut streams = HashMap::from([(7_u32, pane(1))]);
        let mut layout = Layout::Pane(pane(1));
        let mut current_pane = pane(1);
        let content = Bounds::new(point(px(0.0), px(0.0)), size(px(400.0), px(200.0)));
        let declared_tab_size = Cell::new(real_tab_wide_size(content));
        let mut consecutive_uncommitted_cycles = 0_u8;
        let mut unanswered_focus_request: Option<(CallTag, PaneId)> = None;

        let fresh = TabRecord {
            id: steg_sdk::TabId::from_raw(1),
            label: None,
            title: None,
            position: 1,
            current_pane: pane(1),
            layout: Layout::Split {
                orientation: Orientation::Horizontal,
                ratio: Ratio::new(500).expect("a valid ratio"),
                first: Box::new(Layout::Pane(pane(1))),
                second: Box::new(Layout::Pane(pane(2))),
            },
            shown_status: None,
            zoomed: None,
        };

        let committed = run_cycle(
            &mut server_side,
            &mut server_connection,
            &mut writer,
            &mut events,
            "sess:tab",
            content,
            &mut streams,
            &mut panes,
            &mut layout,
            &mut current_pane,
            &declared_tab_size,
            &mut consecutive_uncommitted_cycles,
            &mut unanswered_focus_request,
            fresh.clone(),
            HashMap::from([(
                pane(2),
                Err(steg_sdk::ApiError::new(
                    steg_sdk::ErrorCode::NoSuchTarget,
                    "already gone",
                )),
            )]),
        );
        assert!(!committed);
        assert_eq!(layout, Layout::Pane(pane(1)), "nothing else changed either");
        assert_eq!(current_pane, pane(1));
        assert_eq!(panes.len(), 1);
        assert_eq!(consecutive_uncommitted_cycles, 1);

        // Immediate retry, same tree, this time pane 2 actually answers.
        let committed = run_cycle(
            &mut server_side,
            &mut server_connection,
            &mut writer,
            &mut events,
            "sess:tab",
            content,
            &mut streams,
            &mut panes,
            &mut layout,
            &mut current_pane,
            &declared_tab_size,
            &mut consecutive_uncommitted_cycles,
            &mut unanswered_focus_request,
            fresh,
            HashMap::from([(pane(2), Ok(sample_attached(9)))]),
        );
        assert!(committed, "the retry converges once the attach succeeds");
        assert_eq!(
            consecutive_uncommitted_cycles, 0,
            "a commit resets the count"
        );
        assert_eq!(panes.len(), 2);
        assert!(streams.contains_key(&9));
    }

    /// The *wire shape* of `a-window-to-work-in` task 06's own click-focus flow, over a
    /// real `Writer`/`Client` pair and a real fake server, driven through the same real
    /// decision functions `on_mouse_down` itself calls (`layout::pane_rectangles`,
    /// `mouse::pane_at_point`, `mouse::mouse_down_outcome`): a hit on a different pane
    /// really sends a `pane.focus` request through the general call path (task 29) with
    /// the right target, a real reply really clears the belief (`resolve_focus_reply`,
    /// the same function `handle_focus_reply` calls) - in place of the capture-scenario
    /// still the task's own "Done when" asks for: task 15 (`capture-arbitrary-point`)
    /// blocks that (this pull request's own departures have the full reasoning, confirmed
    /// directly against `sampler.rs`'s own `cell_position`, which only ever targets the
    /// *current* pane). The swallow claim itself - that a `Focus` outcome never produces
    /// mouse-report bytes - is `mouse_down_report_bytes_tests`'s own job, proven there
    /// against the same function `on_mouse_down` actually calls with the real outcome;
    /// this test's own "nothing else reaches the wire" assertion below only confirms this
    /// test's own hand-driven call sequence did not itself send a second thing, which is
    /// not evidence about `on_mouse_down`'s own behaviour.
    #[test]
    fn a_click_on_a_different_pane_sends_pane_focus_through_the_general_call_path() {
        let (mut server_side, _client, mut writer, mut events) = start_full_pair(&[7, 8]);
        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(7);
        server_connection.open_stream(8);

        let panes = HashMap::from([
            (pane(1), test_pane(7, "sess:tab.1")),
            (pane(2), test_pane(8, "sess:tab.2")),
        ]);
        let layout = Layout::Split {
            orientation: Orientation::Horizontal,
            ratio: Ratio::new(500).expect("a valid ratio"),
            first: Box::new(Layout::Pane(pane(1))),
            second: Box::new(Layout::Pane(pane(2))),
        };
        let content = Bounds::new(point(px(0.0), px(0.0)), size(px(400.0), px(200.0)));
        let unanswered_focus_request: Option<(CallTag, PaneId)> = None;
        let current = resolve_current_pane(unanswered_focus_request, pane(1));

        // The real hit-test and outcome decision, called for real.
        let rects = layout::pane_rectangles(&layout, content);
        let (_, pane_2_rect) = rects
            .iter()
            .find(|(id, _)| *id == pane(2))
            .expect("pane 2 has a rectangle");
        let hit_point = gpui::point(
            pane_2_rect.origin.x + pane_2_rect.size.width * 0.5,
            pane_2_rect.origin.y + pane_2_rect.size.height * 0.5,
        );
        let hit = mouse::pane_at_point(hit_point, &rects).expect("the point lands inside pane 2");
        assert_eq!(hit, pane(2));
        let outcome = mouse::mouse_down_outcome(hit, current);
        assert_eq!(outcome, MouseDownOutcome::Focus(pane(2)));

        // `on_mouse_down`'s own Focus branch: send `pane.focus` through the general call
        // path (task 29), nothing else.
        let MouseDownOutcome::Focus(pane_id) = outcome else {
            unreachable!("already asserted Focus above")
        };
        let pane_target = panes[&pane_id].pane_target.clone();
        let tag: CallTag = 1;
        let mut params = Map::new();
        params.insert("target".to_owned(), Value::String(pane_target.clone()));
        writer.call(tag, "pane.focus".to_owned(), params);

        let (id, request) = read_request(&mut server_side, &mut server_connection);
        assert_eq!(request.method, "pane.focus");
        assert_eq!(
            request.params.get("target").and_then(Value::as_str),
            Some(pane_target.as_str())
        );

        // This test's own driving code sent exactly one thing - confirms nothing else
        // is sitting on the wire waiting to be read, not that `on_mouse_down` itself
        // would never send more (`mouse_down_report_bytes_tests` carries that claim,
        // against the real function).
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
            "this test's own call sequence sent nothing beyond the one pane.focus request"
        );

        // The reply, and `handle_focus_reply`'s own decision function clearing the
        // field.
        server_side
            .write_all(&Connection::reply(id, Response::Ok(Value::Null)))
            .expect("write the pane.focus reply");
        let event = wait_for_event(&mut events, TIMEOUT);
        let ClientEvent::CallReply { tag: got_tag, .. } = event else {
            panic!("expected a CallReply for pane.focus, got {event:?}");
        };
        assert_eq!(got_tag, tag);
        assert_eq!(
            resolve_focus_reply(Some((tag, pane_id)), pane(1), got_tag, true),
            Some(pane(2))
        );
    }

    /// The coordinator's own holding point: a refusal clears the field too, and the
    /// window falls back to the server's truth - proven over the real wire, the refusal
    /// a real `pane.focus` call can actually answer with.
    #[test]
    fn a_refused_pane_focus_clears_the_belief_and_falls_back_to_the_servers_truth() {
        let (mut server_side, _client, mut writer, mut events) = start_full_pair(&[7]);
        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(7);

        let tag: CallTag = 1;
        let mut params = Map::new();
        params.insert("target".to_owned(), Value::String("sess:tab.2".to_owned()));
        writer.call(tag, "pane.focus".to_owned(), params);
        let (id, request) = read_request(&mut server_side, &mut server_connection);
        assert_eq!(request.method, "pane.focus");

        let refusal = ApiError::new(ErrorCode::NoSuchTarget, "already gone");
        server_side
            .write_all(&Connection::reply(id, Response::Error(refusal)))
            .expect("write the refusal");
        let event = wait_for_event(&mut events, TIMEOUT);
        let ClientEvent::CallReply {
            tag: got_tag,
            result: Err(_),
        } = event
        else {
            panic!("expected a refused CallReply, got {event:?}");
        };
        assert_eq!(got_tag, tag);

        assert_eq!(
            resolve_focus_reply(Some((tag, pane(2))), pane(1), got_tag, false),
            Some(pane(1)),
            "a refusal must fall back to the server's own current pane"
        );
    }

    /// A release or a drag goes to the pane that took the press, whichever pane is current
    /// by then - otherwise that pane's program sees a press that is never released.
    #[test]
    fn a_gesture_belongs_to_the_pane_that_took_the_press() {
        let mut panes = HashMap::from([
            (pane(1), test_pane(7, "sess:tab.1")),
            (pane(2), test_pane(8, "sess:tab.2")),
        ]);
        assert_eq!(capturing_pane(&panes), None);
        panes
            .get_mut(&pane(2))
            .expect("pane 2")
            .pointer_capture
            .press(mouse::Button::Left, (1, 1), None);
        assert_eq!(capturing_pane(&panes), Some(pane(2)));
    }
}

/// Tests over a whole, real [`Attachment`]: what the window holds once connected, with a fake
/// server on the other end of a socket pair and no window.
#[cfg(test)]
mod attachment_tests {
    use std::cell::{Cell, RefCell};
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::io::{Read as _, Write as _};
    use std::os::unix::net::UnixStream;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use futures::channel::mpsc::UnboundedReceiver;
    use gpui::{
        Bounds, KeyDownEvent, Keystroke, MouseButton, MouseDownEvent, ScrollDelta, ScrollEvent,
        Subscription, Task, TouchPhase, point, px,
    };
    use serde_json::{Map, Value, json};
    use steg_sdk::{
        ApiError, Colour, Connection, Direction, EndReason, ErrorCode, Incoming, Layout,
        MouseFormat, MouseMode, MouseTracking, Orientation, Page, PaneId, Ratio, Response, RowId,
        ScreenUpdate, SessionId, SessionRecord, Status, TabId, TabRecord, TreeEvent, WireRole,
    };

    use super::reconciliation_cycle_tests::{sample_attached, start_full_pair, test_pane};
    use super::selection_gesture_tests::{line, reporting, screen};
    use super::{
        AttachedState, Attachment, Phase, Pressed, Reconciliation, Wanted, apply_update,
        current_pane_for_display, declare_drawn_sizes, declare_sizes_for_layout, end_to_say,
        read_panes, start_hold, take_metrics, view_top,
    };
    use crate::actions::{PaneAction, SessionAction, TabAction};
    use crate::client::{Client, ClientEvent, Writer};
    use crate::clock::{Clock, SystemClock};
    use crate::ended::OpenLines;
    use crate::font_setting::{SizeCalls, TerminalFont};
    use crate::mouse;
    use crate::option_key::OptionKey;
    use crate::size::{self, GridSize};
    use crate::tabs;

    mod palette;
    mod reach;
    mod rename;

    #[gpui::test]
    fn a_programs_copy_is_put_on_the_clipboard_without_a_repaint(cx: &mut gpui::TestAppContext) {
        let mut shown = palette::Shown::new(cx);
        let notified = Rc::new(Cell::new(0));
        let count = Rc::clone(&notified);
        let _observation =
            shown.with(|_, _, cx| cx.observe_self(move |_, _| count.set(count.get() + 1)));
        let mut copy = |pane: PaneId, text: &str| {
            let event = TreeEvent::PaneCopied {
                pane,
                text: text.to_owned(),
            };
            shown.with(|window, _, cx| {
                window.handle_client_event(ClientEvent::Tree(event), cx);
                cx.read_from_clipboard().and_then(|item| item.text())
            })
        };

        let text = "  first\tline\n漢字 é  \n";
        assert_eq!(copy(pane(1), text).as_deref(), Some(text));
        // A pane that is not drawn: one in another tab.
        assert_eq!(copy(pane(999), "elsewhere").as_deref(), Some("elsewhere"));
        assert_eq!(notified.get(), 0);

        // Nothing is attached, and the copy is written all the same.
        shown.with(|window, _, _| window.phase = Phase::Disconnected("gone".into()));
        let after = shown.with(|window, _, cx| {
            let event = TreeEvent::PaneCopied {
                pane: pane(1),
                text: "disconnected".to_owned(),
            };
            window.handle_client_event(ClientEvent::Tree(event), cx);
            cx.read_from_clipboard().and_then(|item| item.text())
        });
        assert_eq!(after.as_deref(), Some("disconnected"));
        assert_eq!(notified.get(), 0);

        // The count does see a repaint.
        shown.with(|_, _, cx| cx.notify());
        assert_eq!(notified.get(), 1);
    }

    fn pane(raw: u64) -> PaneId {
        PaneId::from_raw(raw)
    }

    fn split(orientation: Orientation, first: Layout, second: Layout) -> Layout {
        Layout::Split {
            orientation,
            ratio: Ratio::new(500).expect("a valid ratio"),
            first: Box::new(first),
            second: Box::new(second),
        }
    }

    /// The wire target of tab `raw` in the session every attachment here shows.
    fn target_of(raw: u64) -> String {
        format!("{}:{}", SessionId::from_raw(1), TabId::from_raw(raw))
    }

    fn pane_target(tab: u64, id: u64) -> String {
        format!("{}.{}", target_of(tab), pane(id))
    }

    fn tab_record(id: u64, layout: Layout, current: u64) -> TabRecord {
        TabRecord {
            id: TabId::from_raw(id),
            // Labelled, so no `pane.list` is owed for its title.
            label: Some(format!("tab {id}")),
            title: None,
            position: usize::try_from(id).expect("a small id"),
            current_pane: pane(current),
            layout,
            shown_status: None,
            zoomed: None,
        }
    }

    fn session_record(id: u64, current: u64) -> SessionRecord {
        SessionRecord {
            id: SessionId::from_raw(id),
            label: Some(format!("session {id}")),
            position: usize::try_from(id).expect("a small id"),
            colour: Colour::Violet,
            current_tab: TabId::from_raw(current),
            key: None,
        }
    }

    fn test_attachment(
        client: Client,
        writer: Writer,
        layout: Layout,
        panes: HashMap<PaneId, AttachedState>,
        current_pane: PaneId,
    ) -> Attachment {
        let records = panes
            .keys()
            .map(|id| (*id, crate::caption::tests::record(id.into_raw(), "shell")))
            .collect();
        Attachment {
            client,
            writer,
            _receive_task: Task::ready(()),
            _resize_subscription: Subscription::new(|| {}),
            tab_target: target_of(1),
            layout,
            current_pane,
            zoomed: None,
            followed_fill: None,
            streams: panes
                .iter()
                .map(|(id, state)| (state.stream, *id))
                .collect(),
            panes,
            metrics: test_pane(0, "").metrics,
            measured_with: TerminalFont::default(),
            watching: true,
            declared_keyboard: None,
            declared_theme_colours: None,
            declared_tab_size: Cell::new(GridSize {
                columns: size::MIN_COLUMNS,
                rows: size::MIN_ROWS,
            }),
            tab_id: TabId::from_raw(1),
            session_id: SessionId::from_raw(1),
            ended_name: None,
            sessions: vec![session_record(1, 1)],
            shown_is_listed: true,
            click_spent: false,
            new_session: None,
            asked_session: None,
            tabs: Vec::new(),
            records,
            pane_lists: HashMap::new(),
            pane_list_queue: VecDeque::new(),
            asked_tab: None,
            hold: None,
            palette: None,
            find: None,
            find_call: None,
            closes: HashMap::new(),
            themes_sent: HashMap::new(),
            scrollback_sent: HashMap::new(),
            size_calls: SizeCalls::default(),
            program_clipboard: None,
            option_key: OptionKey::default(),
            scrollback_lines: None,
            bar_position: None,
            lines: OpenLines::default(),
            starts: HashMap::new(),
            reran: HashMap::new(),
            spent_key: None,
            key_down: None,
            recent: Vec::new(),
            home: None,
            detaching: HashSet::new(),
            content: Cell::new(Bounds::new(
                point(px(0.0), px(0.0)),
                gpui::size(px(600.0), px(400.0)),
            )),
            reconciliation: Reconciliation::Idle,
            reconciliation_pending: false,
            next_call_tag: Cell::new(1),
            consecutive_uncommitted_cycles: 0,
            unanswered_focus_request: None,
            granted_focus: None,
            undrawn_pane: None,
            session_ended: false,
            drag: None,
        }
    }

    /// The server's end of the connection. It answers only when a test says so, so whatever the
    /// window does before that it does with the request still outstanding.
    struct FakeServer {
        socket: UnixStream,
        connection: Connection,
        unanswered: Vec<(u64, String)>,
        events: UnboundedReceiver<ClientEvent>,
    }

    /// One thing the window sent.
    #[derive(Debug, PartialEq)]
    enum Sent {
        Call(String, Map<String, Value>),
        Typed { stream: u32, bytes: Vec<u8> },
    }

    impl FakeServer {
        /// The next frame of any kind, so a test sees one it did not expect.
        fn next(&mut self) -> Sent {
            loop {
                if let Some(incoming) = self.connection.poll() {
                    if let Incoming::Request { id, request } = incoming {
                        self.unanswered.push((id, request.method.clone()));
                        return Sent::Call(request.method, request.params);
                    }
                    if let Incoming::Data { stream, bytes } = incoming {
                        return Sent::Typed { stream, bytes };
                    }
                    panic!("the window sent something that is neither a call nor input");
                }
                let mut buf = [0_u8; 65536];
                let n = self.socket.read(&mut buf).expect("read what the app sent");
                assert_ne!(n, 0, "the connection closed with nothing to read");
                self.connection.receive(&buf[..n]);
            }
        }

        /// The next thing typed, past any calls sent before it.
        fn next_typed(&mut self) -> Sent {
            loop {
                let sent = self.next();
                if matches!(sent, Sent::Typed { .. }) {
                    return sent;
                }
            }
        }

        /// Answers the oldest call to `method` read so far, and lets the window act on it.
        fn answer(&mut self, phase: &mut Phase, method: &str, response: Response) {
            let event = self.answered(method, response);
            Self::take(phase, event);
        }

        /// Answers the oldest call to `method` read so far. Returns what the window hears of it.
        fn answered(&mut self, method: &str, response: Response) -> ClientEvent {
            let index = self
                .unanswered
                .iter()
                .position(|(_, waiting)| waiting == method)
                .expect("a call to answer");
            let (id, _) = self.unanswered.remove(index);
            self.socket
                .write_all(&Connection::reply(id, response))
                .expect("write the answer");
            let deadline = Instant::now() + Duration::from_secs(2);
            loop {
                if let Ok(event) = self.events.try_recv() {
                    return event;
                }
                assert!(Instant::now() < deadline, "the answer never arrived");
                std::thread::yield_now();
            }
        }

        fn take(phase: &mut Phase, event: ClientEvent) {
            match event {
                ClientEvent::CallReply { tag, result } => {
                    phase.handle_call_reply(tag, result);
                }
                ClientEvent::Attached { tag, result } => {
                    let clock: Rc<dyn Clock> = Rc::new(SystemClock);
                    phase.handle_pane_attach_reply(tag, result, &clock);
                }
                ClientEvent::Page { stream, result } => {
                    phase.handle_page(stream, result);
                }
                ClientEvent::Detached { stream, result, .. } => {
                    phase.handle_detached(stream, result.is_ok());
                }
                ClientEvent::Update { .. }
                | ClientEvent::Ended { .. }
                | ClientEvent::Tree(_)
                | ClientEvent::Disconnected => panic!("expected an answer, not {event:?}"),
            }
        }

        /// Answers the oldest `session.list` with the one session, whose current tab is
        /// `current`, and reads the `tab.list` that follows.
        fn fetch(&mut self, phase: &mut Phase, current: u64) {
            self.list_all(phase, &[session_record(1, current)]);
            assert_eq!(self.next(), list_tabs());
        }

        /// Answers the oldest `session.list`.
        fn list_all(&mut self, phase: &mut Phase, sessions: &[SessionRecord]) {
            let sessions = serde_json::to_value(sessions).expect("sessions serialise");
            self.answer(phase, "session.list", Response::Ok(sessions));
        }

        /// Answers the oldest `tab.list`.
        fn list(&mut self, phase: &mut Phase, tabs: &[TabRecord]) {
            let tabs = serde_json::to_value(tabs).expect("tabs serialise");
            self.answer(phase, "tab.list", Response::Ok(tabs));
        }

        /// A whole fetch of a session whose one tab is the one shown.
        fn show(&mut self, phase: &mut Phase, layout: Layout, current: u64) {
            self.fetch(phase, 1);
            self.list(phase, &[tab_record(1, layout, current)]);
        }

        /// The methods and pane or tab targets of everything called up to the next input.
        fn calls_until_typed(&mut self) -> (Vec<(String, String)>, Sent) {
            let mut calls = Vec::new();
            loop {
                match self.next() {
                    Sent::Call(method, params) => {
                        let target = params.get("target").and_then(Value::as_str);
                        let target = target.unwrap_or_default().to_owned();
                        calls.push((method, target));
                    }
                    typed @ Sent::Typed { .. } => return (calls, typed),
                }
            }
        }

        /// Reads the next call, a `pane.attach` not yet read, and answers it.
        fn attach_next(&mut self, phase: &mut Phase, id: u64) {
            self.read_to_an_attach();
            self.attach(phase, id);
        }

        fn read_to_an_attach(&mut self) {
            while !self
                .unanswered
                .iter()
                .any(|(_, method)| method == "pane.attach")
            {
                self.next();
            }
        }

        /// Answers the oldest `pane.attach`, for pane `id`.
        fn attach(&mut self, phase: &mut Phase, id: u64) {
            self.attach_on(phase, u32::try_from(id).expect("a small id") + 6);
        }

        /// Answers the oldest `pane.attach` with this stream.
        fn attach_on(&mut self, phase: &mut Phase, stream: u32) {
            self.connection.open_stream(stream);
            let pane = serde_json::to_value(sample_attached(stream)).expect("a pane serialises");
            self.answer(phase, "pane.attach", Response::Ok(pane));
        }
    }

    fn created(id: u64) -> TreeEvent {
        TreeEvent::PaneCreated {
            id: pane(id),
            tab: TabId::from_raw(1),
            label: None,
        }
    }

    fn focused(id: u64) -> TreeEvent {
        TreeEvent::PaneFocused {
            session: SessionId::from_raw(1),
            tab: TabId::from_raw(1),
            pane: pane(id),
        }
    }

    fn done() -> Response {
        Response::Ok(Value::Null)
    }

    fn refused() -> Response {
        Response::Error(ApiError::new(ErrorCode::BadRequest, "refused"))
    }

    fn gone() -> Response {
        Response::Error(ApiError::new(ErrorCode::NoSuchTarget, "gone"))
    }

    fn session_call(method: &str) -> Sent {
        let target = json!(SessionId::from_raw(1).to_string());
        Sent::Call(
            method.to_owned(),
            Map::from_iter([("target".to_owned(), target)]),
        )
    }

    fn list_sessions() -> Sent {
        Sent::Call("session.list".to_owned(), Map::new())
    }

    fn list_tabs() -> Sent {
        session_call("tab.list")
    }

    /// Panes 1, 2 and 3, left to right.
    fn row() -> Layout {
        split(
            Orientation::Horizontal,
            Layout::Pane(pane(1)),
            split(
                Orientation::Horizontal,
                Layout::Pane(pane(2)),
                Layout::Pane(pane(3)),
            ),
        )
    }

    /// A window's state attached to every pane of `layout`: pane `n` is on stream `n + 6`, so
    /// that a pane id can never pass for a stream.
    fn attached(layout: Layout, current: u64) -> (Phase, FakeServer) {
        let leaves = layout.leaves();
        let stream = |id: PaneId| u32::try_from(id.into_raw()).expect("a small id") + 6;
        let streams: Vec<u32> = leaves.iter().map(|id| stream(*id)).collect();
        let (socket, client, writer, events) = start_full_pair(&streams);
        let mut connection = Connection::new(WireRole::Server, steg_sdk::description());
        for stream in streams {
            connection.open_stream(stream);
        }
        let panes = leaves
            .into_iter()
            .map(|id| (id, test_pane(stream(id), &pane_target(1, id.into_raw()))))
            .collect();
        let attachment = test_attachment(client, writer, layout, panes, pane(current));
        (
            Phase::Attached(Box::new(attachment)),
            FakeServer {
                socket,
                connection,
                unanswered: Vec::new(),
                events,
            },
        )
    }

    /// Makes the window as large as the app opens it, so that each of two panes has room for two.
    fn enlarge(phase: &mut Phase) {
        attachment_of(phase).content.set(Bounds::new(
            point(px(0.0), px(0.0)),
            gpui::size(px(900.0), px(600.0)),
        ));
    }

    fn side_by_side() -> Layout {
        split(
            Orientation::Horizontal,
            Layout::Pane(pane(1)),
            Layout::Pane(pane(2)),
        )
    }

    /// The only parameter most calls carry: the pane they act on.
    fn call_on(method: &str, id: u64) -> Sent {
        let target = json!(pane_target(1, id));
        Sent::Call(
            method.to_owned(),
            Map::from_iter([("target".to_owned(), target)]),
        )
    }

    fn typed(stream: u32, bytes: &[u8]) -> Sent {
        Sent::Typed {
            stream,
            bytes: bytes.to_vec(),
        }
    }

    fn key(source: &'static str) -> Keystroke {
        Keystroke::parse(source)
            .expect("a valid key")
            .with_simulated_ime()
    }

    /// R8: the click's own answer has not come, and the last fetched tree still names pane 1.
    #[test]
    fn a_key_typed_straight_after_a_click_goes_to_the_clicked_pane() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        let pressed = phase.press(&MouseDownEvent {
            button: MouseButton::Left,
            position: point(px(450.0), px(200.0)),
            click_count: 1,
            ..MouseDownEvent::default()
        });
        assert_eq!(
            pressed,
            Pressed {
                handled: true,
                repaint: true
            }
        );
        assert!(phase.type_key(&key("a")));
        assert_eq!(server.next(), call_on("pane.focus", 2));
        assert_eq!(server.next(), typed(8, b"a"));
    }

    fn left_press(x: f32, y: f32) -> MouseDownEvent {
        MouseDownEvent {
            button: MouseButton::Left,
            position: point(px(x), px(y)),
            click_count: 1,
            ..MouseDownEvent::default()
        }
    }

    /// As painting a pane does: its cells start under its caption.
    fn paint(phase: &mut Phase, id: u64) {
        let Phase::Attached(attachment) = phase else {
            panic!("attached");
        };
        let rects = crate::layout::pane_rectangles(&attachment.layout, attachment.content.get());
        let (_, rect) = rects
            .iter()
            .find(|(leaf, _)| *leaf == pane(id))
            .expect("a pane of the layout");
        let state = &attachment.panes[&pane(id)];
        state
            .last_bounds
            .set(Some(crate::caption::grid_bounds(*rect)));
    }

    fn selecting_cell(phase: &Phase, id: u64) -> Option<(u16, u16)> {
        let Phase::Attached(attachment) = phase else {
            panic!("attached");
        };
        attachment.panes[&pane(id)].pointer_capture.selecting_cell()
    }

    #[test]
    fn a_press_on_the_current_panes_caption_starts_no_selection() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        paint(&mut phase, 1);
        let pressed = phase.press(&left_press(100.0, 20.0));
        assert_eq!((pressed.handled, pressed.repaint), (true, false));
        assert_eq!(selecting_cell(&phase, 1), None);
        phase.type_key(&key("a"));
        assert_eq!(server.next(), typed(7, b"a"));
    }

    #[test]
    fn a_press_on_another_panes_caption_focuses_that_pane() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        phase.press(&left_press(450.0, 20.0));
        assert_eq!(server.next(), call_on("pane.focus", 2));
    }

    /// As the server's word that the program of the pane with this id has ended.
    fn end(phase: &mut Phase, id: u64) {
        let Phase::Attached(attachment) = phase else {
            panic!("attached");
        };
        let state = attachment.panes.get_mut(&pane(id)).expect("the pane");
        state.ended = Some(EndReason::ProgramExited { exit_code: 0 });
        attachment.writer.disarm(state.stream);
    }

    #[test]
    fn a_press_on_an_ended_pane_makes_it_current() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        end(&mut phase, 2);
        let pressed = phase.press(&left_press(450.0, 200.0));
        assert_eq!((pressed.handled, pressed.repaint), (true, true));
        assert_eq!(server.next(), call_on("pane.focus", 2));
        // Current already, so nothing more is asked: the close is the next thing sent.
        phase.press(&left_press(450.0, 200.0));
        phase.act(PaneAction::Close, false);
        assert_eq!(server.next(), call_on("pane.close", 2));
    }

    /// Reads a record of pane 2 with this status, as a fetch of the tab's panes does.
    fn give_status(phase: &mut Phase, status: Value) {
        let Phase::Attached(attachment) = phase else {
            panic!("attached");
        };
        let records = json!([pane_record(2, status)]);
        assert!(read_panes(attachment, Ok(records)));
    }

    fn dismissal() -> Sent {
        let Sent::Call(method, mut params) = call_on("pane.unset", 2) else {
            unreachable!("a call");
        };
        params.insert("status".to_owned(), json!(true));
        Sent::Call(method, params)
    }

    /// R83: "sooner on a key press or click in that pane".
    #[test]
    fn a_click_in_a_finished_or_failed_pane_dismisses_its_status() {
        for (status, y) in [
            (json!("finished"), 200.0),
            (json!({"failed": {"exit_code": 1}}), 200.0),
            // Its caption.
            (json!({"failed": {"exit_code": 1}}), 20.0),
        ] {
            let (mut phase, mut server) = attached(side_by_side(), 1);
            give_status(&mut phase, status);
            phase.press(&left_press(450.0, y));
            assert_eq!(server.next(), dismissal());
            assert_eq!(server.next(), call_on("pane.focus", 2));
            // The one already current, too.
            phase.press(&left_press(450.0, y));
            assert_eq!(server.next(), dismissal());
            // What an older server says.
            server.answer(&mut phase, "pane.unset", refused());
            phase.handle_tree_event(&TreeEvent::PaneStatusChanged {
                pane: pane(2),
                status: None,
            });
            phase.press(&left_press(450.0, y));
            phase.act(PaneAction::Close, false);
            while let Sent::Call(method, _) = server.next() {
                assert_ne!(method, "pane.unset", "nothing is left to dismiss");
                if method == "pane.close" {
                    break;
                }
            }
        }
    }

    #[test]
    fn a_click_leaves_a_running_status_and_another_panes_alone() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        give_status(&mut phase, json!("running"));
        phase.press(&left_press(450.0, 200.0));
        assert_eq!(server.next(), call_on("pane.focus", 2));
        give_status(&mut phase, json!("finished"));
        phase.press(&left_press(100.0, 200.0));
        assert_eq!(server.next(), call_on("pane.focus", 1));
    }

    /// Its stream has closed, so no key pressed there reaches the server as input.
    #[test]
    fn a_key_in_an_ended_pane_dismisses_its_status() {
        let failed = || json!({"failed": {"exit_code": 1}});
        let (mut phase, mut server) = attached(side_by_side(), 2);
        end(&mut phase, 2);
        for key_name in ["a", "up", "escape"] {
            give_status(&mut phase, failed());
            assert!(phase.type_key(&key(key_name)));
            assert_eq!(server.next(), dismissal(), "{key_name}");
        }
        phase.send_typed(b"b".to_vec());
        assert_eq!(server.next(), dismissal());
    }

    /// A Return too early to run the program again is still a key press; one held since before
    /// the program ended is not.
    #[test]
    fn a_return_in_an_ended_pane_dismisses_its_status_unless_held() {
        let (mut phase, mut server) = attached(side_by_side(), 2);
        end(&mut phase, 2);
        give_status(&mut phase, json!("finished"));
        let mut press = KeyDownEvent {
            keystroke: key("enter"),
            is_held: true,
            prefer_character_input: false,
        };
        assert!(phase.press_return(&press, false, false));
        press.is_held = false;
        assert!(phase.press_return(&press, false, false));
        phase.act(PaneAction::Close, false);
        assert_eq!(server.next(), dismissal());
        assert_eq!(server.next(), call_on("pane.close", 2));
    }

    /// The server sees that key as input, and ends the status itself.
    #[test]
    fn a_key_for_a_running_program_asks_nothing_more() {
        let (mut phase, mut server) = attached(side_by_side(), 2);
        give_status(&mut phase, json!("finished"));
        phase.type_key(&key("a"));
        phase.type_key(&key("b"));
        assert_eq!(server.next(), typed(8, b"a"));
        assert_eq!(server.next(), typed(8, b"b"));
    }

    fn click(phase: &mut Phase, id: u64, action: PaneAction, click_count: usize) {
        let button = crate::caption::Button {
            pane: pane(id),
            action,
        };
        assert!(!phase.click_in_caption(button, click_count));
    }

    #[test]
    fn a_button_acts_on_its_own_pane_and_not_the_current_one() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        click(&mut phase, 2, PaneAction::Close, 1);
        assert_eq!(server.next(), call_on("pane.close", 2));
        click(&mut phase, 2, PaneAction::Split(Direction::Down), 1);
        let Sent::Call(method, params) = server.next() else {
            panic!("a call");
        };
        assert_eq!(method, "pane.split");
        assert_eq!(params["target"], json!(pane_target(1, 2)));
        assert_eq!(params["direction"], json!("down"));
    }

    #[test]
    fn the_second_click_of_a_double_click_does_nothing() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        click(&mut phase, 1, PaneAction::Close, 2);
        phase.type_key(&key("a"));
        assert_eq!(server.next(), typed(7, b"a"));
    }

    /// The one already on its way may have been answered before the pane was made.
    #[test]
    fn a_new_panes_caption_is_asked_for_even_while_an_answer_is_awaited() {
        let (mut phase, mut server) = attached(Layout::Pane(pane(1)), 1);
        if let Phase::Attached(attachment) = &mut phase {
            attachment.pane_lists.insert(99, TabId::from_raw(1));
        }
        phase.handle_tree_event(&focused(1));
        assert_eq!(server.next(), list_sessions());
        server.show(&mut phase, side_by_side(), 1);
        server.attach_next(&mut phase, 2);
        phase.type_key(&key("a"));
        let (calls, _) = server.calls_until_typed();
        assert!(
            calls.contains(&call_of("pane.list", target_of(1))),
            "{calls:?}"
        );
    }

    /// Only a status can change what a tab's ring reports, so only it fetches the tabs again.
    #[test]
    fn a_title_or_folder_event_repaints_and_asks_the_server_nothing() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        assert!(phase.handle_tree_event(&TreeEvent::PaneTitleChanged {
            pane: pane(2),
            title: "vim".to_owned(),
        }));
        phase.type_key(&key("a"));
        assert_eq!(server.next(), typed(7, b"a"));
    }

    /// `press-shift-return-and-other-exact-keys` task 06: a key held for a pane that is not
    /// ready is encoded by what that pane has when it is sent, not when it was typed. Ctrl-1
    /// means nothing without the keyboard protocol, and is kept for a pane that may have it.
    #[test]
    fn a_held_key_is_encoded_by_the_protocol_in_force_when_it_is_sent() {
        let cases: [(bool, &[u8]); 2] =
            [(true, b"\x1b[49;5u\x1b[105;5u\x1b[13;2u"), (false, b"\t\r")];
        for (in_force, expected) in cases {
            let (mut phase, mut server) = attached(side_by_side(), 2);
            // The opposite of what the pane has by the time the keys are sent.
            set_disambiguate_keys(&mut phase, 2, !in_force);
            let wanted = Wanted::Pane {
                tab: TabId::from_raw(1),
                pane: pane(2),
            };
            start_hold(attachment_of(&mut phase), 1, wanted);
            for source in ["ctrl-1", "ctrl-i", "shift-enter"] {
                assert!(phase.type_key(&key(source)), "{source}");
            }
            set_disambiguate_keys(&mut phase, 2, in_force);
            phase.settle_hold(2);
            assert_eq!(server.next(), typed(8, expected), "{in_force}");
        }
    }

    fn set_disambiguate_keys(phase: &mut Phase, id: u64, disambiguate_keys: bool) {
        let model = &attachment_of(phase).panes[&pane(id)].model;
        let mut screen = screen(0, Vec::new(), None);
        screen.disambiguate_keys = disambiguate_keys;
        model
            .borrow_mut()
            .apply(ScreenUpdate::Full { screen, seq: 1 });
    }

    #[test]
    fn a_key_typed_straight_after_a_move_goes_to_the_pane_moved_to() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        assert!(phase.act(PaneAction::Focus(Direction::Right), false));
        assert!(phase.type_key(&key("a")));
        assert_eq!(server.next(), call_on("pane.focus", 2));
        assert_eq!(server.next(), typed(8, b"a"));
    }

    #[test]
    fn a_second_move_starts_from_the_first_ones_pane_before_any_answer() {
        let (mut phase, mut server) = attached(row(), 1);
        phase.act(PaneAction::Focus(Direction::Right), false);
        phase.act(PaneAction::Focus(Direction::Right), false);
        assert_eq!(server.next(), call_on("pane.focus", 2));
        assert_eq!(server.next(), call_on("pane.focus", 3));
    }

    /// R8: the tab was fetched for the first move, before the server had seen the second.
    #[test]
    fn a_tab_fetched_before_a_move_does_not_undo_it() {
        let (mut phase, mut server) = attached(row(), 1);
        phase.act(PaneAction::Focus(Direction::Right), false);
        phase.handle_tree_event(&focused(2));
        assert_eq!(server.next(), call_on("pane.focus", 2));
        assert_eq!(server.next(), list_sessions());
        server.fetch(&mut phase, 1);
        phase.act(PaneAction::Focus(Direction::Right), false);
        assert_eq!(server.next(), call_on("pane.focus", 3));

        server.answer(&mut phase, "pane.focus", done());
        server.list(&mut phase, &[tab_record(1, row(), 2)]);
        phase.type_key(&key("a"));
        assert_eq!(server.next_typed(), typed(9, b"a"));

        server.answer(&mut phase, "pane.focus", done());
        phase.type_key(&key("b"));
        assert_eq!(server.next_typed(), typed(9, b"b"));
    }

    /// The move is answered while the fetched tab waits for its new pane to attach.
    #[test]
    fn a_tab_fetched_before_a_move_does_not_undo_it_once_answered() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        phase.handle_tree_event(&created(3));
        assert_eq!(server.next(), list_sessions());
        server.fetch(&mut phase, 1);
        phase.act(PaneAction::Focus(Direction::Right), false);
        assert_eq!(server.next(), call_on("pane.focus", 2));
        server.list(&mut phase, &[tab_record(1, row(), 3)]);
        assert_eq!(server.next(), call_on("pane.attach", 3));
        server.answer(&mut phase, "pane.focus", done());
        server.attach(&mut phase, 3);
        phase.type_key(&key("a"));
        assert_eq!(server.next_typed(), typed(8, b"a"));
    }

    #[test]
    fn a_refused_move_falls_back_to_the_tab_fetched_meanwhile() {
        let (mut phase, mut server) = attached(row(), 1);
        phase.handle_tree_event(&focused(3));
        assert_eq!(server.next(), list_sessions());
        server.fetch(&mut phase, 1);
        phase.act(PaneAction::Focus(Direction::Right), false);
        assert_eq!(server.next(), call_on("pane.focus", 2));
        server.list(&mut phase, &[tab_record(1, row(), 3)]);
        server.answer(&mut phase, "pane.focus", refused());
        phase.type_key(&key("a"));
        assert_eq!(server.next_typed(), typed(9, b"a"));
    }

    #[test]
    fn a_move_to_a_pane_the_fetched_tab_has_lost_is_dropped() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        phase.handle_tree_event(&TreeEvent::PaneClosed { id: pane(2) });
        assert_eq!(server.next(), list_sessions());
        server.fetch(&mut phase, 1);
        phase.act(PaneAction::Focus(Direction::Right), false);
        assert_eq!(server.next(), call_on("pane.focus", 2));
        server.list(&mut phase, &[tab_record(1, Layout::Pane(pane(1)), 1)]);
        phase.type_key(&key("a"));
        assert_eq!(server.next_typed(), typed(7, b"a"));
    }

    /// Another client's later change still wins over an answered move.
    #[test]
    fn a_tab_fetched_after_a_move_is_followed() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        phase.act(PaneAction::Focus(Direction::Right), false);
        assert_eq!(server.next(), call_on("pane.focus", 2));
        server.answer(&mut phase, "pane.focus", done());
        phase.handle_tree_event(&focused(1));
        assert_eq!(server.next(), list_sessions());
        server.show(&mut phase, side_by_side(), 1);
        phase.type_key(&key("a"));
        assert_eq!(server.next_typed(), typed(7, b"a"));
    }

    /// Cmd-D then Cmd-W must never close the pane that was split: the tab fetched here is
    /// older than the split, so it does not end the wait either.
    #[test]
    fn a_close_or_a_split_waits_for_the_last_split_to_be_drawn() {
        let (mut phase, mut server) = attached(Layout::Pane(pane(1)), 1);
        phase.handle_tree_event(&focused(1));
        assert_eq!(server.next(), list_sessions());
        server.fetch(&mut phase, 1);
        phase.act(PaneAction::Split(Direction::Right), false);
        phase.handle_tree_event(&created(2));
        assert!(matches!(server.next(), Sent::Call(method, _) if method == "pane.split"));
        server.list(&mut phase, &[tab_record(1, Layout::Pane(pane(1)), 1)]);
        server.answer(&mut phase, "pane.split", done());
        phase.act(PaneAction::Close, false);
        phase.act(PaneAction::Split(Direction::Down), false);

        while server.next() != list_sessions() {}
        server.show(&mut phase, side_by_side(), 2);
        assert!(matches!(server.next(), Sent::Call(method, _) if method == "pane.attach"));
        server.attach(&mut phase, 2);
        phase.act(PaneAction::Close, false);
        loop {
            let Sent::Call(method, params) = server.next() else {
                panic!("nothing was typed");
            };
            if method == "pane.close" {
                assert_eq!(Sent::Call(method, params), call_on("pane.close", 2));
                break;
            }
        }
    }

    /// Closing a tab's last pane closes the tab. One whose program had already ended gets no
    /// second end frame, so its absence from `session.list` is all that says it has gone.
    #[test]
    fn closing_an_ended_last_pane_leaves_no_session_open() {
        let (mut phase, mut server) = attached(Layout::Pane(pane(1)), 1);
        end_program(&mut phase, 1);
        phase.act(PaneAction::Close, false);
        assert_eq!(server.next(), call_on("pane.close", 1));
        server.answer(&mut phase, "pane.close", done());
        phase.handle_tree_event(&TreeEvent::TabClosed {
            id: TabId::from_raw(1),
        });
        assert_eq!(server.next(), list_sessions());
        server.list_all(&mut phase, &[]);
        assert_says_it_ended(&mut phase, &mut server);
    }

    /// Only a tab that is gone means its panes are.
    #[test]
    fn a_fetch_refused_for_another_reason_leaves_an_ended_pane_as_it_was() {
        let (mut phase, mut server) = attached(Layout::Pane(pane(1)), 1);
        end_program(&mut phase, 1);
        phase.handle_tree_event(&focused(1));
        assert_eq!(server.next(), list_sessions());
        server.answer(&mut phase, "session.list", refused());
        let exited = EndReason::ProgramExited { exit_code: 0 };
        assert_eq!(ended(&phase, 1), Some(exited));
    }

    fn end_program(phase: &mut Phase, id: u64) {
        let Phase::Attached(attachment) = phase else {
            panic!("attached");
        };
        let state = attachment.panes.get_mut(&pane(id)).expect("the pane");
        state.ended = Some(EndReason::ProgramExited { exit_code: 0 });
    }

    fn ended(phase: &Phase, id: u64) -> Option<EndReason> {
        let Phase::Attached(attachment) = phase else {
            panic!("attached");
        };
        attachment.panes[&pane(id)].ended
    }

    #[test]
    fn a_refused_split_leaves_its_pane_free_to_close() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        enlarge(&mut phase);
        phase.act(PaneAction::Split(Direction::Right), false);
        assert!(matches!(server.next(), Sent::Call(method, _) if method == "pane.split"));
        server.answer(&mut phase, "pane.split", refused());
        phase.act(PaneAction::Close, false);
        assert_eq!(server.next(), call_on("pane.close", 1));
    }

    /// With no events, no split is ever drawn: waiting for one would stop the keys for good.
    #[test]
    fn a_window_that_hears_of_no_changes_does_not_wait_for_its_split() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        enlarge(&mut phase);
        if let Phase::Attached(attachment) = &mut phase {
            attachment.watching = false;
        }
        phase.act(PaneAction::Split(Direction::Right), false);
        phase.act(PaneAction::Close, false);
        assert!(matches!(server.next(), Sent::Call(method, _) if method == "pane.split"));
        assert_eq!(server.next(), call_on("pane.close", 1));
    }

    /// Pane 1 beside pane 2 over pane 3, from every pane in every direction. A pane with none
    /// that way, even round the far edge, sends nothing and stays current.
    #[test]
    fn a_move_goes_to_the_neighbour_or_round_to_the_far_edge() {
        for (from, direction, to) in [
            (1, Direction::Left, Some(2)),
            (1, Direction::Right, Some(2)),
            (1, Direction::Up, None),
            (1, Direction::Down, None),
            (2, Direction::Left, Some(1)),
            (2, Direction::Right, Some(1)),
            (2, Direction::Up, Some(3)),
            (2, Direction::Down, Some(3)),
            (3, Direction::Left, Some(1)),
            (3, Direction::Right, Some(1)),
            (3, Direction::Up, Some(2)),
            (3, Direction::Down, Some(2)),
        ] {
            let layout = split(
                Orientation::Horizontal,
                Layout::Pane(pane(1)),
                split(
                    Orientation::Vertical,
                    Layout::Pane(pane(2)),
                    Layout::Pane(pane(3)),
                ),
            );
            let (mut phase, mut server) = attached(layout, from);
            let moved = phase.act(PaneAction::Focus(direction), false);
            assert_eq!(moved, to.is_some(), "{direction:?} from {from}");
            // What is typed next is the first thing to arrive when no call was sent.
            phase.type_key(&key("a"));
            if let Some(to) = to {
                assert_eq!(server.next(), call_on("pane.focus", to));
            }
            let current = to.unwrap_or(from);
            let stream = u32::try_from(current).expect("a small id") + 6;
            assert_eq!(
                server.next(),
                typed(stream, b"a"),
                "{direction:?} from {from}"
            );
        }
    }

    #[test]
    fn a_split_names_the_current_pane_and_the_side_the_new_one_goes() {
        for (direction, word) in [(Direction::Right, "right"), (Direction::Down, "down")] {
            let (mut phase, mut server) = attached(side_by_side(), 2);
            enlarge(&mut phase);
            assert!(!phase.act(PaneAction::Split(direction), false));
            let mut params = Map::new();
            params.insert("target".to_owned(), json!(pane_target(1, 2)));
            params.insert("direction".to_owned(), json!(word));
            assert_eq!(server.next(), Sent::Call("pane.split".to_owned(), params));
        }
    }

    /// The target is the only parameter: `force` is never sent, so a running program is safe.
    #[test]
    fn a_close_names_the_current_pane_and_never_forces() {
        let (mut phase, mut server) = attached(side_by_side(), 2);
        assert!(!phase.act(PaneAction::Close, false));
        assert_eq!(server.next(), call_on("pane.close", 2));
    }

    #[test]
    fn a_held_key_repeats_a_move_but_never_a_split_or_a_close() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        phase.act(PaneAction::Split(Direction::Right), true);
        phase.act(PaneAction::Split(Direction::Down), true);
        phase.act(PaneAction::Close, true);
        phase.act(PaneAction::Focus(Direction::Right), true);
        assert_eq!(server.next(), call_on("pane.focus", 2));
    }

    #[test]
    fn a_pane_whose_program_has_ended_can_still_be_closed() {
        let (mut phase, mut server) = attached(side_by_side(), 2);
        end(&mut phase, 2);
        phase.act(PaneAction::Close, false);
        assert_eq!(server.next(), call_on("pane.close", 2));
    }

    #[test]
    fn the_pane_asked_for_is_current_until_the_server_answers() {
        let (_server_side, client, writer, _events) = start_full_pair(&[7, 8]);
        let mut attachment = test_attachment(
            client,
            writer,
            side_by_side(),
            HashMap::from([
                (pane(1), test_pane(7, &pane_target(1, 1))),
                (pane(2), test_pane(8, &pane_target(1, 2))),
            ]),
            pane(1),
        );
        assert_eq!(current_pane_for_display(&attachment), pane(1));
        attachment.unanswered_focus_request = Some((1, pane(2)));
        assert_eq!(current_pane_for_display(&attachment), pane(2));
    }

    /// Panes 3 and 4, side by side: the second tab's.
    fn second_tab() -> TabRecord {
        let layout = split(
            Orientation::Horizontal,
            Layout::Pane(pane(3)),
            Layout::Pane(pane(4)),
        );
        tab_record(2, layout, 3)
    }

    fn both_tabs(second: TabRecord) -> [TabRecord; 2] {
        [tab_record(1, side_by_side(), 1), second]
    }

    /// Tab 1's two panes shown, with a fetch under way that names tab `fresh` as current.
    fn switching_to(fresh: &TabRecord) -> (Phase, FakeServer) {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        phase.handle_tree_event(&TreeEvent::TabFocused {
            session: SessionId::from_raw(1),
            tab: fresh.id,
            pane: fresh.current_pane,
        });
        assert_eq!(server.next(), list_sessions());
        server.fetch(&mut phase, fresh.id.into_raw());
        server.list(&mut phase, &both_tabs(fresh.clone()));
        (phase, server)
    }

    fn held_panes(phase: &Phase) -> Vec<u64> {
        let Phase::Attached(attachment) = phase else {
            panic!("attached");
        };
        let mut held: Vec<u64> = attachment.panes.keys().map(|id| id.into_raw()).collect();
        held.sort_unstable();
        held
    }

    fn shown(phase: &Phase) -> (u64, Layout) {
        let Phase::Attached(attachment) = phase else {
            panic!("attached");
        };
        (attachment.tab_id.into_raw(), attachment.layout.clone())
    }

    fn attach_call(tab: u64, id: u64) -> Sent {
        let target = json!(pane_target(tab, id));
        Sent::Call(
            "pane.attach".to_owned(),
            Map::from_iter([("target".to_owned(), target)]),
        )
    }

    fn call_of(method: &str, target: String) -> (String, String) {
        (method.to_owned(), target)
    }

    /// `choose-the-terminal-font-and-text-size` R9: a split tab shown once the text is too large
    /// for its panes. Each keeps its size and is told so, and the tab is told none.
    #[test]
    fn a_tab_shown_too_small_for_its_text_keeps_its_panes_sizes() {
        let (mut phase, mut server) = switching_to(&second_tab());
        let mut metrics = attachment_of(&mut phase).metrics.clone();
        metrics.cell_width = px(100.0);
        take_metrics(attachment_of(&mut phase), metrics);
        server.attach_next(&mut phase, 3);
        server.attach_next(&mut phase, 4);

        phase.send_typed(b"mark".to_vec());
        let mut declared = Vec::new();
        loop {
            match server.next() {
                Sent::Call(method, params) if method.ends_with(".declare-size") => {
                    let target = params["target"].as_str().expect("a target").to_owned();
                    let size = (params["columns"].clone(), params["rows"].clone());
                    // The old tab's own came first, at the change of metrics.
                    if target.starts_with(&target_of(2)) {
                        declared.push((method, target, size));
                    }
                }
                Sent::Call(..) => {}
                Sent::Typed { .. } => break,
            }
        }
        declared.sort_by(|a, b| a.1.cmp(&b.1));
        let kept = sample_attached(9).snapshot.size;
        let kept = (json!(kept.columns()), json!(kept.rows()));
        let pane_kept = |id| {
            let method = "pane.declare-size".to_owned();
            (method, pane_target(2, id), kept.clone())
        };
        assert_eq!(declared, [pane_kept(3), pane_kept(4)]);
    }

    /// R9: a split tab whose text is made too large for its panes, then left and come back to.
    /// The server gives a pane it no longer shows its share of the tab's size, so the tab is
    /// told no size counted in the large cells.
    #[test]
    fn a_tab_made_too_small_for_its_text_is_told_no_size() {
        let (mut phase, mut server) = two_sessions();
        let mut metrics = attachment_of(&mut phase).metrics.clone();
        metrics.cell_width = px(100.0);
        take_metrics(attachment_of(&mut phase), metrics);

        phase.send_typed(b"mark".to_vec());
        let (calls, _) = server.calls_until_typed();
        assert!(
            calls.iter().all(|(method, _)| method != "tab.declare-size"),
            "{calls:?}"
        );
    }

    /// The server drops what a window said once it views no pane of the session, as when the
    /// one pane of its tab closes, so it is said again after each attach.
    #[test]
    fn the_keyboard_is_declared_again_once_a_pane_is_attached() {
        let (mut phase, mut server) = switching_to(&second_tab());
        phase.declare_keyboard(true);
        server.attach_next(&mut phase, 3);

        phase.declare_keyboard(true);

        let mut said = 0;
        phase.send_typed(b"mark".to_vec());
        loop {
            match server.next() {
                Sent::Call(method, _) if method == "session.declare-keyboard" => said += 1,
                Sent::Call(..) => {}
                Sent::Typed { .. } => break,
            }
        }
        assert_eq!(said, 2);
    }

    /// The old tab stays drawn and takes the keys until the last pane of the new one is
    /// attached; then the new one replaces it, and only then are the old panes detached.
    #[test]
    fn a_switch_keeps_the_old_tab_until_every_new_pane_is_attached() {
        let (mut phase, mut server) = switching_to(&second_tab());
        assert_eq!(server.next(), attach_call(2, 3));
        assert_eq!(server.next(), attach_call(2, 4));
        server.attach(&mut phase, 3);
        assert_eq!(shown(&phase), (1, side_by_side()));
        phase.type_key(&key("a"));
        assert_eq!(server.next(), typed(7, b"a"));

        if let Phase::Attached(attachment) = &mut phase {
            // Already the size the new tab will be told: it must be told all the same.
            declare_sizes_for_layout(
                &crate::layout::pane_rectangles(&attachment.layout, attachment.content.get()),
                attachment.content.get(),
                &mut attachment.panes,
                &mut attachment.writer,
                &attachment.tab_target,
                &attachment.declared_tab_size,
                attachment.current_pane,
            );
        }
        server.attach(&mut phase, 4);
        assert_eq!(shown(&phase), (2, second_tab().layout));
        assert_eq!(held_panes(&phase), [3, 4]);
        phase.type_key(&key("b"));
        let (calls, typed_after) = server.calls_until_typed();
        assert_eq!(typed_after, typed(9, b"b"));

        let switched: Vec<_> = calls
            .into_iter()
            .skip_while(|(method, _)| method != "pane.detach")
            .collect();
        let mut detached: Vec<String> = switched[..2]
            .iter()
            .map(|(method, target)| {
                assert_eq!(method, "pane.detach");
                target.clone()
            })
            .collect();
        detached.sort();
        assert_eq!(detached, [pane_target(1, 1), pane_target(1, 2)]);
        let mut declared = switched[2..].to_vec();
        declared.sort();
        assert_eq!(
            declared,
            [
                call_of("pane.declare-size", pane_target(2, 3)),
                call_of("pane.declare-size", pane_target(2, 4)),
                call_of("tab.declare-size", target_of(2)),
            ]
        );
    }

    #[test]
    fn a_fetch_of_the_tab_already_shown_rebuilds_nothing() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        let selection = |phase: &Phase| match phase {
            Phase::Attached(attachment) => Rc::clone(&attachment.panes[&pane(1)].selection),
            Phase::Connecting | Phase::Disconnected(_) => panic!("attached"),
        };
        let before = selection(&phase);
        phase.handle_tree_event(&focused(1));
        assert_eq!(server.next(), list_sessions());
        server.show(&mut phase, side_by_side(), 1);
        phase.type_key(&key("a"));
        let (calls, _) = server.calls_until_typed();
        assert!(
            calls
                .iter()
                .all(|(method, _)| method.ends_with("declare-size")),
            "{calls:?}"
        );
        assert!(Rc::ptr_eq(&before, &selection(&phase)));
    }

    /// A pane moved between the tabs is held already: it keeps its stream and answers to
    /// the new tab.
    #[test]
    fn a_pane_already_held_is_not_attached_again_and_takes_the_new_tabs_name() {
        let layout = split(
            Orientation::Horizontal,
            Layout::Pane(pane(2)),
            Layout::Pane(pane(3)),
        );
        let (mut phase, mut server) = switching_to(&tab_record(2, layout, 2));
        assert_eq!(server.next(), attach_call(2, 3));
        server.attach(&mut phase, 3);
        phase.act(PaneAction::Close, false);
        phase.type_key(&key("a"));
        let (calls, typed_after) = server.calls_until_typed();
        assert_eq!(typed_after, typed(8, b"a"));
        let of = |wanted: &str| -> Vec<String> {
            calls
                .iter()
                .filter(|(method, _)| method == wanted)
                .map(|(_, target)| target.clone())
                .collect()
        };
        assert_eq!(of("pane.attach"), Vec::<String>::new());
        assert_eq!(of("pane.detach"), [pane_target(1, 1)]);
        assert_eq!(of("pane.close"), [pane_target(2, 2)]);
    }

    /// The server keeps an ended pane's stream until it is detached.
    #[test]
    fn an_ended_pane_of_the_old_tab_is_detached_too() {
        let (mut phase, mut server) = switching_to(&second_tab());
        end_program(&mut phase, 2);
        server.attach_next(&mut phase, 3);
        server.attach_next(&mut phase, 4);
        phase.type_key(&key("a"));
        let (calls, _) = server.calls_until_typed();
        assert!(calls.contains(&call_of("pane.detach", pane_target(1, 2))));
    }

    #[test]
    fn a_current_tab_missing_from_the_list_commits_nothing_and_fetches_again() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        phase.handle_tree_event(&focused(1));
        assert_eq!(server.next(), list_sessions());
        server.fetch(&mut phase, 2);
        server.list(&mut phase, &[tab_record(1, side_by_side(), 1)]);
        assert_eq!(shown(&phase), (1, side_by_side()));
        assert_eq!(server.next(), list_sessions());
    }

    /// All or nothing: the pane that did attach is let go, and the old tab is untouched.
    #[test]
    fn a_switch_with_a_refused_attach_lets_go_of_what_it_attached() {
        let (mut phase, mut server) = switching_to(&second_tab());
        server.attach_next(&mut phase, 3);
        assert_eq!(server.next(), attach_call(2, 4));
        server.answer(&mut phase, "pane.attach", refused());
        assert_eq!(shown(&phase), (1, side_by_side()));
        assert_eq!(held_panes(&phase), [1, 2]);
        let target = json!(pane_target(2, 3));
        assert_eq!(
            server.next(),
            Sent::Call(
                "pane.detach".to_owned(),
                Map::from_iter([("target".to_owned(), target)])
            )
        );
        assert_eq!(server.next(), list_sessions());
        phase.type_key(&key("a"));
        assert_eq!(server.next(), typed(7, b"a"));
    }

    #[test]
    fn a_button_held_at_a_switch_is_released_before_its_pane_is_detached() {
        let (mut phase, mut server) = switching_to(&second_tab());
        if let Phase::Attached(attachment) = &mut phase {
            let held = attachment.panes.get_mut(&pane(2)).expect("pane 2");
            let mode = MouseMode {
                tracking: MouseTracking::Normal,
                format: MouseFormat::Sgr,
            };
            held.pointer_capture
                .press(mouse::Button::Left, (10, 5), Some(mode));
        }
        server.attach_next(&mut phase, 3);
        server.attach_next(&mut phase, 4);
        // The other pane's detach may come first: the two are dropped in no set order.
        let (before, released) = server.calls_until_typed();
        assert_eq!(released, typed(8, b"\x1b[<0;11;6m"));
        let detach_of_the_held = call_of("pane.detach", pane_target(1, 2));
        assert!(!before.contains(&detach_of_the_held), "{before:?}");
        let target = json!(pane_target(1, 2));
        let next = loop {
            if let Sent::Call(method, params) = server.next()
                && params["target"] == target
            {
                break method;
            }
        };
        assert_eq!(next, "pane.detach");
    }

    #[test]
    fn what_still_arrives_for_a_dropped_stream_brings_nothing_back() {
        let (mut phase, mut server) = switching_to(&second_tab());
        server.attach_next(&mut phase, 3);
        server.attach_next(&mut phase, 4);
        phase.handle_ended(7, EndReason::Closed);
        phase.handle_detached(7, true);
        phase.handle_detached(8, false);
        assert_eq!(held_panes(&phase), [3, 4]);
        let Phase::Attached(attachment) = &phase else {
            panic!("attached");
        };
        assert_eq!(attachment.detaching, HashSet::from([8]));
        assert!(attachment.panes.values().all(|state| state.ended.is_none()));
    }

    #[test]
    fn a_split_not_yet_drawn_does_not_hold_up_the_tab_switched_to() {
        let (mut phase, mut server) = switching_to(&second_tab());
        phase.act(PaneAction::Split(Direction::Right), false);
        server.attach_next(&mut phase, 3);
        server.attach_next(&mut phase, 4);
        phase.act(PaneAction::Close, false);
        phase.type_key(&key("a"));
        let (calls, _) = server.calls_until_typed();
        assert!(calls.contains(&call_of("pane.close", pane_target(2, 3))));
    }

    #[test]
    fn events_during_a_cycle_bring_exactly_one_more() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        phase.handle_tree_event(&focused(1));
        phase.handle_tree_event(&focused(2));
        phase.handle_tree_event(&focused(1));
        assert_eq!(server.next(), list_sessions());
        server.show(&mut phase, side_by_side(), 1);
        while server.next() != list_sessions() {}
        server.show(&mut phase, side_by_side(), 1);
        phase.type_key(&key("a"));
        let (calls, _) = server.calls_until_typed();
        assert!(
            calls.iter().all(|(method, _)| method != "session.list"),
            "{calls:?}"
        );
    }

    /// A call for each at once would overrun the writer's queue.
    #[test]
    fn the_panes_of_many_tabs_are_asked_for_a_few_at_a_time() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        let tabs: Vec<TabRecord> = (1..=100)
            .map(|id| TabRecord {
                label: None,
                ..tab_record(id, side_by_side(), 1 + 2 * id)
            })
            .collect();
        phase.handle_tree_event(&focused(1));
        assert_eq!(server.next(), list_sessions());
        server.fetch(&mut phase, 1);
        server.list(&mut phase, &tabs);
        let outstanding = |phase: &Phase| {
            let Phase::Attached(attachment) = phase else {
                panic!("attached");
            };
            (
                attachment.pane_lists.len(),
                attachment.pane_list_queue.len(),
            )
        };
        assert_eq!(outstanding(&phase), (8, 92));
        while !server.unanswered.iter().any(|(_, m)| m == "pane.list") {
            server.next();
        }
        server.answer(&mut phase, "pane.list", refused());
        assert_eq!(outstanding(&phase), (8, 91));
    }

    fn pane_record(id: u64, status: Value) -> Value {
        json!({
            "id": pane(id), "label": null, "title": null, "kind": "terminal", "cwd": "/",
            "program": "shell", "exit_code": null, "status": status,
        })
    }

    #[test]
    fn an_unshown_tabs_status_is_read_and_then_follows_its_event() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        let busy = TabRecord {
            shown_status: Some(pane(3)),
            zoomed: None,
            ..second_tab()
        };
        phase.handle_tree_event(&focused(1));
        assert_eq!(server.next(), list_sessions());
        server.fetch(&mut phase, 1);
        server.list(&mut phase, &both_tabs(busy.clone()));
        let asked = json!(target_of(2));
        assert_eq!(
            server.next(),
            Sent::Call(
                "pane.list".to_owned(),
                Map::from_iter([("target".to_owned(), asked)])
            )
        );
        let status = |phase: &Phase| {
            let Phase::Attached(attachment) = phase else {
                panic!("attached");
            };
            attachment.records.get(&pane(3))?.status
        };
        let records = json!([pane_record(3, json!("running"))]);
        server.answer(&mut phase, "pane.list", Response::Ok(records));
        assert_eq!(status(&phase), Some(Status::Running));
        phase.handle_tree_event(&TreeEvent::PaneStatusChanged {
            pane: pane(3),
            status: Some(Status::Finished),
        });
        assert_eq!(status(&phase), Some(Status::Finished));
        // Which pane the ring reports is the server's to say.
        while server.next() != list_sessions() {}
    }

    #[test]
    fn two_presses_before_the_first_switch_go_two_tabs_on() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        phase.handle_tree_event(&focused(1));
        assert_eq!(server.next(), list_sessions());
        server.fetch(&mut phase, 1);
        let third = tab_record(3, Layout::Pane(pane(5)), 5);
        let [first, second] = both_tabs(second_tab());
        server.list(&mut phase, &[first, second, third]);
        phase.act_on_tabs(TabAction::Next, false);
        phase.act_on_tabs(TabAction::Next, false);
        mark(&mut phase);
        let (calls, _) = server.calls_until_typed();
        let asked: Vec<_> = calls
            .into_iter()
            .filter(|(method, _)| method == "tab.focus")
            .map(|(_, target)| target)
            .collect();
        assert_eq!(asked, [target_of(2), target_of(3)]);
    }

    /// The other way to a switch: the panes of the closed tab end first.
    #[test]
    fn closing_the_shown_tab_shows_the_one_the_server_moves_to() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        end_program(&mut phase, 1);
        end_program(&mut phase, 2);
        phase.handle_tree_event(&TreeEvent::TabClosed {
            id: TabId::from_raw(1),
        });
        assert_eq!(server.next(), list_sessions());
        server.fetch(&mut phase, 2);
        server.list(&mut phase, &[second_tab()]);
        server.attach_next(&mut phase, 3);
        server.attach_next(&mut phase, 4);
        assert_eq!(shown(&phase).0, 2);
        assert_eq!(held_panes(&phase), [3, 4]);
        phase.type_key(&key("a"));
        let (calls, typed_at) = server.calls_until_typed();
        for id in [1, 2] {
            assert!(calls.contains(&call_of("pane.detach", pane_target(1, id))));
        }
        assert_eq!(typed_at, typed(9, b"a"));
    }

    #[test]
    fn an_unlabelled_tabs_program_is_asked_for_once_and_names_it() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        let unlabelled = TabRecord {
            label: None,
            ..second_tab()
        };
        for _ in 0..2 {
            phase.handle_tree_event(&focused(1));
            while server.next() != list_sessions() {}
            server.fetch(&mut phase, 1);
            server.list(&mut phase, &both_tabs(unlabelled.clone()));
        }
        phase.type_key(&key("a"));
        let (calls, _) = server.calls_until_typed();
        let asked = calls
            .iter()
            .filter(|(method, _)| method == "pane.list")
            .count();
        // The loop read the first fetch's; the second sent none while that one was unanswered.
        assert_eq!(asked, 0, "{calls:?}");

        let record = json!([{
            "id": pane(3), "label": null, "title": null, "kind": "terminal", "cwd": "/",
            "program": "shell", "exit_code": null,
        }]);
        server.answer(&mut phase, "pane.list", Response::Ok(record));
        let Phase::Attached(attachment) = &phase else {
            panic!("attached");
        };
        assert_eq!(
            crate::tabs::title(&unlabelled, attachment.records.get(&pane(3))),
            "shell"
        );

        // Not the tab shown, and its name follows the program all the same.
        assert!(phase.handle_tree_event(&TreeEvent::PaneTitleChanged {
            pane: pane(3),
            title: "vim".to_owned(),
        }));
        let Phase::Attached(attachment) = &phase else {
            panic!("attached");
        };
        let current = attachment.records.get(&pane(3));
        assert_eq!(crate::tabs::title(&unlabelled, current), "vim");
    }

    /// Clicking the shown tab while a switch away is on its way asks to stay: the server is
    /// told, and the fetch that follows finds that tab current again.
    #[test]
    fn choosing_any_tab_asks_the_server_and_changes_nothing_here() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        for tab in [2, 1] {
            phase.focus_tab(TabId::from_raw(tab));
            let target = json!(target_of(tab));
            assert_eq!(
                server.next(),
                Sent::Call(
                    "tab.focus".to_owned(),
                    Map::from_iter([("target".to_owned(), target)])
                )
            );
        }
        assert_eq!(shown(&phase), (1, side_by_side()));
    }

    #[test]
    fn a_tab_key_asks_for_its_tab_the_shown_one_included_and_never_repeats() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        phase.handle_tree_event(&focused(1));
        assert_eq!(server.next(), list_sessions());
        server.fetch(&mut phase, 1);
        server.list(&mut phase, &both_tabs(second_tab()));
        phase.act_on_tabs(TabAction::Next, true);
        phase.act_on_tabs(TabAction::At(2), false);
        phase.act_on_tabs(TabAction::At(0), false);
        phase.act_on_tabs(TabAction::Next, false);
        mark(&mut phase);
        let (calls, _) = server.calls_until_typed();
        let asked: Vec<_> = calls
            .into_iter()
            .filter(|(method, _)| method == "tab.focus")
            .map(|(_, target)| target)
            .collect();
        assert_eq!(asked, [target_of(1), target_of(2)]);
    }

    #[test]
    fn a_new_tab_is_asked_for_in_the_session_shown() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        phase.new_tab();
        assert_eq!(server.next(), session_call("tab.new"));
        assert_eq!(shown(&phase), (1, side_by_side()));
    }

    /// The server has the new tab's pane as current by then: a close would end the pane the
    /// person has just left.
    #[test]
    fn a_close_or_split_before_the_new_tab_is_drawn_is_dropped() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        phase.new_tab();
        phase.act(PaneAction::Close, false);
        phase.act(PaneAction::Split(Direction::Right), false);
        mark(&mut phase);
        let (calls, _) = server.calls_until_typed();
        let methods: Vec<_> = calls.iter().map(|(method, _)| method.as_str()).collect();
        assert_eq!(methods, ["tab.new"]);
        server.answer(&mut phase, "tab.new", refused());
        phase.act(PaneAction::Close, false);
        assert_eq!(server.next(), call_on("pane.close", 1));
    }

    #[test]
    fn closing_a_tab_never_forces_it_and_a_refusal_changes_nothing() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        phase.close_tab(TabId::from_raw(1));
        let target = json!(target_of(1));
        assert_eq!(
            server.next(),
            Sent::Call(
                "tab.close".to_owned(),
                Map::from_iter([("target".to_owned(), target)])
            )
        );
        server.answer(&mut phase, "tab.close", refused());
        assert_eq!(shown(&phase), (1, side_by_side()));
        phase.type_key(&key("a"));
        assert_eq!(server.next(), typed(7, b"a"));
    }

    /// A stalled server and a key repeating: more than the writer's queue and the socket hold
    /// between them, which would read as a lost connection if each key were sent by itself.
    #[test]
    fn a_long_hold_reaches_its_tab_whole() {
        let (mut phase, mut server) = two_tabs();
        phase.focus_tab(TabId::from_raw(1));
        for _ in 0..3000 {
            phase.type_key(&key("a"));
        }
        phase.paste(Some("b"));
        phase.type_key(&key("c"));
        phase.handle_tree_event(&tab_focused(1));
        while server.next() != list_sessions() {}
        server.show(&mut phase, side_by_side(), 1);
        let whole = "a".repeat(3000) + "bc";
        assert_eq!(reached(&mut phase, &mut server), [(7, whole)]);
    }

    /// The re-read queued behind it is the one that knows of the request.
    #[test]
    fn a_re_read_begun_before_the_request_does_not_discard_what_was_held_by_failing() {
        for failing in ["session.list", "tab.list", "pane.attach"] {
            let (mut phase, mut server) = two_tabs();
            attachment_of(&mut phase).consecutive_uncommitted_cycles = 2;
            phase.handle_tree_event(&tab_focused(2));
            while server.next() != list_sessions() {}
            if failing != "session.list" {
                server.fetch(&mut phase, 2);
            }
            if failing == "pane.attach" {
                server.list(&mut phase, &both_tabs(second_tab()));
                answer_next(&mut server, &mut phase, failing, refused());
            }
            phase.focus_tab(TabId::from_raw(1));
            phase.type_key(&key("a"));
            phase.handle_tree_event(&tab_focused(1));
            answer_next(&mut server, &mut phase, failing, refused());
            while server.next() != list_sessions() {}
            server.show(&mut phase, side_by_side(), 1);
            assert_eq!(reached(&mut phase, &mut server), [(7, "a".to_owned())]);
        }
    }

    /// Something typed that no hold takes, so that a test can read everything sent before it.
    fn mark(phase: &mut Phase) {
        let attachment = attachment_of(phase);
        let stream = attachment.panes[&attachment.current_pane].stream;
        attachment.writer.send_input(stream, b"mark".to_vec());
    }

    /// Everything typed so far that reached a pane, and that pane's stream.
    fn reached(phase: &mut Phase, server: &mut FakeServer) -> Vec<(u32, String)> {
        mark(phase);
        let mut all = Vec::new();
        loop {
            if let Sent::Typed { stream, bytes } = server.next() {
                if bytes == b"mark" {
                    return all;
                }
                all.push((stream, String::from_utf8(bytes).expect("text")));
            }
        }
    }

    fn tab_focused(tab: u64) -> TreeEvent {
        TreeEvent::TabFocused {
            session: SessionId::from_raw(1),
            tab: TabId::from_raw(tab),
            pane: pane(1),
        }
    }

    /// Two tabs, the first shown.
    fn two_tabs() -> (Phase, FakeServer) {
        let (mut phase, server) = attached(side_by_side(), 1);
        attachment_of(&mut phase).tabs = both_tabs(second_tab()).to_vec();
        (phase, server)
    }

    /// Something that asks for tab 2, the call it sends, and what the server answers.
    type Ask = (fn(&mut Phase), &'static str, Value);

    /// By a click, by a key, and as a new tab.
    fn ways_to_ask() -> [Ask; 3] {
        [
            (
                |phase| phase.focus_tab(TabId::from_raw(2)),
                "tab.focus",
                Value::Null,
            ),
            (
                |phase| phase.act_on_tabs(TabAction::At(1), false),
                "tab.focus",
                Value::Null,
            ),
            (
                Phase::new_tab,
                "tab.new",
                json!({ "id": TabId::from_raw(2) }),
            ),
        ]
    }

    /// Answers the oldest call to `method`, reading up to it if need be.
    fn answer_next(server: &mut FakeServer, phase: &mut Phase, method: &str, response: Response) {
        while !server.unanswered.iter().any(|(_, sent)| sent == method) {
            server.next();
        }
        server.answer(phase, method, response);
    }

    #[test]
    fn what_is_typed_right_after_asking_for_a_tab_reaches_it_in_order() {
        for (ask, method, answer) in ways_to_ask() {
            let (mut phase, mut server) = two_tabs();
            ask(&mut phase);
            assert!(phase.type_key(&key("a")));
            phase.paste(Some("b"));
            phase.send_typed("é".into());
            assert!(!phase.type_key(&key("cmd-k")), "it means no bytes");
            phase.handle_tree_event(&tab_focused(2));
            answer_next(&mut server, &mut phase, method, Response::Ok(answer));
            phase.type_key(&key("enter"));
            assert_eq!(reached(&mut phase, &mut server), [], "nothing yet");
            assert_eq!(shown(&phase).0, 1);

            server.fetch(&mut phase, 2);
            server.list(&mut phase, &both_tabs(second_tab()));
            server.attach_next(&mut phase, 3);
            // The new pane's own modes say what a paste is, not the old one's.
            let state = attachment_of(&mut phase)
                .panes
                .get_mut(&pane(3))
                .expect("pane 3");
            let mut pasting = screen(0, vec![line(0)], None);
            pasting.bracketed_paste = true;
            apply_update(
                state,
                ScreenUpdate::Full {
                    screen: pasting,
                    seq: 1,
                },
            );
            server.attach_next(&mut phase, 4);
            phase.type_key(&key("c"));
            let expected = ["a\x1b[200~b\x1b[201~é\r", "c"];
            assert_eq!(
                reached(&mut phase, &mut server),
                expected.map(|text| (9, text.to_owned()))
            );
        }
    }

    /// `type-as-in-any-mac-terminal` R6: a key held for a pane not yet ready follows the value.
    #[test]
    fn a_held_option_key_is_sent_as_the_setting_says() {
        let (mut phase, mut server) = two_tabs();
        let set_to = |phase: &mut Phase, value: &str| {
            phase.follow_option_key(&ClientEvent::Tree(TreeEvent::SettingChanged {
                name: "option-key".to_owned(),
                value: value.to_owned(),
            }));
        };
        phase.focus_tab(TabId::from_raw(1));
        assert!(!phase.type_key(&key("alt-b")), "left to the input method");
        set_to(&mut phase, "alt");
        assert!(phase.type_key(&key("alt-b")));
        phase.handle_tree_event(&tab_focused(1));
        assert_eq!(reached(&mut phase, &mut server), [], "nothing yet");
        server.show(&mut phase, side_by_side(), 1);
        assert_eq!(reached(&mut phase, &mut server), [(7, "\x1bb".to_owned())]);
    }

    /// `type-as-in-any-mac-terminal` R11: a key held for a pane not yet ready is sent for the
    /// screen the pane shows when it is ready.
    #[test]
    fn a_held_cmd_backspace_sends_nothing_to_the_alternate_screen() {
        for is_alternate in [false, true] {
            let (mut phase, mut server) = two_tabs();
            phase.focus_tab(TabId::from_raw(1));
            assert!(phase.type_key(&key("cmd-backspace")), "held");
            phase.handle_tree_event(&tab_focused(1));
            let state = attachment_of(&mut phase)
                .panes
                .get_mut(&pane(1))
                .expect("pane 1");
            let mut shown = screen(0, vec![line(0)], None);
            shown.alternate_screen = is_alternate;
            apply_update(
                state,
                ScreenUpdate::Full {
                    screen: shown,
                    seq: 1,
                },
            );
            assert_eq!(reached(&mut phase, &mut server), [], "nothing yet");
            server.show(&mut phase, side_by_side(), 1);
            assert_eq!(phase.type_key(&key("cmd-backspace")), !is_alternate);
            phase.type_key(&key("c"));
            let expected: &[&str] = if is_alternate {
                &["c"]
            } else {
                &["\x18\x7f", "\x18\x7f", "c"]
            };
            let sent: String = reached(&mut phase, &mut server)
                .into_iter()
                .map(|(stream, text)| {
                    assert_eq!(stream, 7);
                    text
                })
                .collect();
            assert_eq!(sent, expected.concat(), "alternate {is_alternate}");
        }
    }

    #[test]
    fn what_is_typed_after_asking_for_the_shown_tab_reaches_it() {
        let (mut phase, mut server) = two_tabs();
        phase.focus_tab(TabId::from_raw(1));
        phase.type_key(&key("a"));
        phase.handle_tree_event(&tab_focused(1));
        assert_eq!(reached(&mut phase, &mut server), []);
        server.show(&mut phase, side_by_side(), 1);
        assert_eq!(reached(&mut phase, &mut server), [(7, "a".to_owned())]);
    }

    /// The keyboard is not dead, and none of what was held turns up.
    fn assert_the_next_key_reaches_the_old_pane(phase: &mut Phase, server: &mut FakeServer) {
        assert_eq!(shown(phase).0, 1);
        phase.type_key(&key("z"));
        assert_eq!(reached(phase, server), [(7, "z".to_owned())]);
    }

    #[test]
    fn a_refused_request_discards_what_was_held() {
        for (ask, method, _) in ways_to_ask() {
            let (mut phase, mut server) = two_tabs();
            ask(&mut phase);
            phase.type_key(&key("a"));
            answer_next(&mut server, &mut phase, method, refused());
            assert_the_next_key_reaches_the_old_pane(&mut phase, &mut server);
        }
    }

    #[test]
    fn a_new_tab_the_server_does_not_name_discards_what_was_held() {
        let (mut phase, mut server) = two_tabs();
        phase.new_tab();
        phase.type_key(&key("a"));
        answer_next(&mut server, &mut phase, "tab.new", done());
        assert_the_next_key_reaches_the_old_pane(&mut phase, &mut server);
    }

    /// Either of a re-read's two calls refused, and the panes of the tab asked for refused.
    #[test]
    fn a_re_read_that_goes_on_failing_discards_what_was_held() {
        for refused_call in ["session.list", "tab.list", "pane.attach"] {
            let (mut phase, mut server) = two_tabs();
            phase.focus_tab(TabId::from_raw(2));
            phase.type_key(&key("a"));
            phase.handle_tree_event(&tab_focused(2));
            for attempt in 1..=3 {
                assert!(phase.hold_mut().is_some(), "{refused_call} {attempt}");
                while server.next() != list_sessions() {}
                if refused_call != "session.list" {
                    server.fetch(&mut phase, 2);
                }
                if refused_call == "pane.attach" {
                    server.list(&mut phase, &both_tabs(second_tab()));
                    answer_next(&mut server, &mut phase, refused_call, refused());
                }
                answer_next(&mut server, &mut phase, refused_call, refused());
            }
            assert_the_next_key_reaches_the_old_pane(&mut phase, &mut server);
        }
    }

    #[test]
    fn a_re_read_that_finds_the_session_gone_discards_what_was_held() {
        for gone_at in ["session.list", "tab.list"] {
            let (mut phase, mut server) = two_tabs();
            phase.focus_tab(TabId::from_raw(2));
            phase.type_key(&key("a"));
            phase.handle_tree_event(&tab_focused(2));
            while server.next() != list_sessions() {}
            if gone_at == "tab.list" {
                server.fetch(&mut phase, 2);
            }
            if gone_at == "session.list" {
                server.list_all(&mut phase, &[]);
            } else {
                server.answer(&mut phase, gone_at, gone());
            }
            assert_says_it_ended(&mut phase, &mut server);
        }
    }

    #[test]
    fn a_re_read_that_finds_another_tab_shown_discards_what_was_held() {
        let (mut phase, mut server) = two_tabs();
        phase.focus_tab(TabId::from_raw(2));
        phase.type_key(&key("a"));
        phase.handle_tree_event(&tab_focused(1));
        while server.next() != list_sessions() {}
        server.fetch(&mut phase, 1);
        server.list(&mut phase, &both_tabs(second_tab()));
        assert_the_next_key_reaches_the_old_pane(&mut phase, &mut server);
    }

    /// It read which tab is current before the request, even though it asked for the tabs after.
    #[test]
    fn a_re_read_begun_before_the_request_does_not_end_the_hold() {
        let (mut phase, mut server) = two_tabs();
        phase.handle_tree_event(&tab_focused(1));
        assert_eq!(server.next(), list_sessions());
        phase.focus_tab(TabId::from_raw(2));
        phase.type_key(&key("a"));
        phase.handle_tree_event(&tab_focused(2));
        assert_eq!(reached(&mut phase, &mut server), []);
        server.fetch(&mut phase, 1);
        server.list(&mut phase, &both_tabs(second_tab()));
        phase.type_key(&key("b"));
        while server.next() != list_sessions() {}
        assert_eq!(reached(&mut phase, &mut server), []);
        server.fetch(&mut phase, 2);
        server.list(&mut phase, &both_tabs(second_tab()));
        server.attach_next(&mut phase, 3);
        server.attach_next(&mut phase, 4);
        assert_eq!(reached(&mut phase, &mut server), [(9, "ab".to_owned())]);
    }

    /// The answer alone brings the re-read that ends the hold.
    #[test]
    fn a_hold_ends_even_if_no_event_follows_the_request() {
        let (mut phase, mut server) = two_tabs();
        phase.focus_tab(TabId::from_raw(1));
        phase.type_key(&key("a"));
        answer_next(&mut server, &mut phase, "tab.focus", done());
        assert_eq!(server.next(), list_sessions());
        server.show(&mut phase, side_by_side(), 1);
        assert_eq!(reached(&mut phase, &mut server), [(7, "a".to_owned())]);
    }

    #[test]
    fn asking_again_starts_an_empty_hold() {
        let (mut phase, mut server) = two_tabs();
        phase.new_tab();
        phase.type_key(&key("a"));
        phase.act_on_tabs(TabAction::At(0), false);
        phase.type_key(&key("b"));
        phase.handle_tree_event(&tab_focused(1));
        answer_next(&mut server, &mut phase, "tab.new", refused());
        while server.next() != list_sessions() {}
        server.show(&mut phase, side_by_side(), 1);
        assert_eq!(reached(&mut phase, &mut server), [(7, "b".to_owned())]);
    }

    #[test]
    fn a_window_that_hears_no_events_holds_nothing_for_a_tab() {
        for (ask, ..) in ways_to_ask() {
            let (mut phase, mut server) = two_tabs();
            attachment_of(&mut phase).watching = false;
            ask(&mut phase);
            assert_the_next_key_reaches_the_old_pane(&mut phase, &mut server);
        }
    }

    #[test]
    fn nothing_acts_on_a_pane_while_a_tab_is_on_its_way() {
        let (mut phase, mut server) = two_panes_with_history([None, None]);
        // The press is on the top row, which waits for a page if there may be rows above it.
        history_from(&mut phase, 100);
        let whole_row = MouseDownEvent {
            click_count: 3,
            ..left_press(100.0, 50.0)
        };
        phase.press(&whole_row);
        assert!(phase.text_to_copy().is_some());
        // Rows to scroll to again, or the wheel could move nothing in any case.
        history_from(&mut phase, 0);
        phase.focus_tab(TabId::from_raw(2));
        assert_eq!(phase.text_to_copy(), None);
        let before = scrolled_to(&mut phase);
        phase.scroll(&wheel(100.0, 3.0, TouchPhase::Moved));
        assert_eq!(scrolled_to(&mut phase), before);
        // On the other pane, on this one, and on the gap between them.
        for x in [450.0, 100.0, 300.0] {
            assert_eq!(phase.press(&left_press(x, 200.0)), Pressed::default());
        }
        assert_eq!(phase.held_divider(), None);
        assert_eq!(selecting_cell(&phase, 1), None);
        for action in [
            PaneAction::Close,
            PaneAction::Split(Direction::Right),
            PaneAction::Focus(Direction::Right),
        ] {
            assert!(!phase.act(action, false));
            click(&mut phase, 1, action, 1);
        }
        mark(&mut phase);
        let (calls, _) = server.calls_until_typed();
        assert!(
            calls
                .iter()
                .all(|(method, _)| method == "tab.focus" || method.ends_with("declare-size")),
            "{calls:?}"
        );
    }

    #[test]
    fn asking_for_a_tab_lets_go_of_a_button_and_of_a_border() {
        let (mut phase, mut server) = two_sized_panes();
        let mode = reporting(MouseTracking::Normal);
        attachment_of(&mut phase)
            .panes
            .get_mut(&pane(2))
            .expect("pane 2")
            .pointer_capture
            .press(mouse::Button::Left, (10, 5), Some(mode));
        phase.focus_tab(TabId::from_raw(2));
        let released = (8, "\x1b[<0;11;6m".to_owned());
        assert_eq!(reached(&mut phase, &mut server), [released]);

        let (mut phase, _server) = two_sized_panes();
        phase.press(&left_press(300.0, 200.0));
        assert!(phase.held_divider().is_some());
        phase.focus_tab(TabId::from_raw(2));
        assert_eq!(phase.held_divider(), None);
        assert_eq!(phase.drag_divider(point(px(350.0), px(200.0)), true), None);
    }

    /// Text half composed when the tab asked for appears was begun for that tab.
    #[test]
    fn text_being_composed_is_kept_for_the_tab_it_was_begun_for() {
        for (ask, method, answer) in ways_to_ask() {
            let (mut phase, mut server) = two_tabs();
            let old_tab = phase.typing_target();
            ask(&mut phase);
            let asked = phase.typing_target();
            assert!(!old_tab.is_still(asked));
            phase.handle_tree_event(&tab_focused(2));
            answer_next(&mut server, &mut phase, method, Response::Ok(answer));
            let named = phase.typing_target();
            assert!(asked.is_still(named));
            while server.next() != list_sessions() {}
            server.fetch(&mut phase, 2);
            server.list(&mut phase, &both_tabs(second_tab()));
            server.attach_next(&mut phase, 3);
            server.attach_next(&mut phase, 4);
            assert_eq!(shown(&phase).0, 2);
            assert!(named.is_still(phase.typing_target()));
        }
        let (mut phase, mut server) = two_tabs();
        phase.new_tab();
        let asked = phase.typing_target();
        answer_next(&mut server, &mut phase, "tab.new", refused());
        assert!(!asked.is_still(phase.typing_target()));
    }

    /// Session 1, shown, and session 2, whose one tab is `second_tab`.
    fn both_sessions() -> [SessionRecord; 2] {
        [session_record(1, 1), session_record(2, 2)]
    }

    fn two_sessions() -> (Phase, FakeServer) {
        let (mut phase, server) = attached(side_by_side(), 1);
        let attachment = attachment_of(&mut phase);
        attachment.sessions = both_sessions().to_vec();
        attachment.tabs = vec![tab_record(1, side_by_side(), 1)];
        (phase, server)
    }

    fn session(id: u64) -> SessionId {
        SessionId::from_raw(id)
    }

    fn shown_session(phase: &mut Phase) -> u64 {
        attachment_of(phase).session_id.into_raw()
    }

    /// Reads calls up to the next `session.list`. Nothing before it may be a focus request.
    fn read_to_a_re_read(server: &mut FakeServer) {
        loop {
            match server.next() {
                Sent::Call(method, _) if method == "session.list" => return,
                Sent::Call(method, _) => assert!(!method.ends_with(".focus"), "{method}"),
                Sent::Typed { bytes, .. } => panic!("typed {bytes:?}"),
            }
        }
    }

    /// Answers a `session.list` not read yet, and then what is asked about session 2.
    fn read_second_session(phase: &mut Phase, server: &mut FakeServer) {
        read_to_a_re_read(server);
        server.list_all(phase, &both_sessions());
        let target = json!(session(2).to_string());
        let params = Map::from_iter([("target".to_owned(), target)]);
        assert_eq!(server.next(), Sent::Call("tab.list".to_owned(), params));
        server.list(phase, &[second_tab()]);
        server.attach_next(phase, 3);
        server.attach_next(phase, 4);
    }

    /// By a click on its chip and by a key.
    const WAYS_TO_SWITCH: [fn(&mut Phase); 2] = [
        |phase| phase.show_session(SessionId::from_raw(2)),
        |phase| phase.act_on_sessions(SessionAction::Next, false),
    ];

    #[test]
    fn what_is_typed_right_after_asking_for_a_session_reaches_it_in_order() {
        for (ask, watching) in WAYS_TO_SWITCH
            .into_iter()
            .flat_map(|ask| [(ask, true), (ask, false)])
        {
            let (mut phase, mut server) = two_sessions();
            attachment_of(&mut phase).watching = watching;
            ask(&mut phase);
            assert!(phase.type_key(&key("a")));
            phase.paste(Some("b"));
            assert_eq!(attachment_of(&mut phase).session_id, session(1));
            read_second_session(&mut phase, &mut server);
            phase.type_key(&key("c"));
            assert_eq!(shown_session(&mut phase), 2);
            assert_eq!(shown(&phase), (2, second_tab().layout));
            assert_eq!(held_panes(&phase), [3, 4]);
            let reached = reached(&mut phase, &mut server);
            assert_eq!(reached, [(9, "ab".to_owned()), (9, "c".to_owned())]);
        }
    }

    /// Session 2 is made by the name the window gave it.
    fn made() -> Response {
        Response::Ok(json!({ "id": session(2) }))
    }

    /// Reads the next call, which asks for a session called `label`.
    fn assert_asks_for_a_session(server: &mut FakeServer, label: &str) {
        let params = Map::from_iter([("label".to_owned(), json!(label))]);
        assert_eq!(server.next(), Sent::Call("session.new".to_owned(), params));
    }

    /// Whether the window hears events or not, and with one that begins a re-read before the
    /// answer, as the server sends them.
    #[test]
    fn what_is_typed_right_after_asking_for_a_new_session_reaches_it_in_order() {
        for watching in [true, false] {
            let (mut phase, mut server) = attached(side_by_side(), 1);
            attachment_of(&mut phase).watching = watching;
            let old = phase.typing_target();
            phase.new_session();
            let asked = phase.typing_target();
            assert!(!old.is_still(asked));
            assert!(phase.type_key(&key("a")));
            phase.paste(Some("b"));
            assert_asks_for_a_session(&mut server, "scratch-1");
            if watching {
                phase.handle_tree_event(&TreeEvent::SessionCreated {
                    id: session(2),
                    label: Some("scratch-1".to_owned()),
                });
                assert_eq!(server.next(), list_sessions());
            }
            server.answer(&mut phase, "session.new", made());
            assert!(asked.is_still(phase.typing_target()));
            phase.type_key(&key("c"));
            if watching {
                // Of a re-read for the old session.
                server.list_all(&mut phase, &both_sessions());
            }
            read_second_session(&mut phase, &mut server);
            assert!(asked.is_still(phase.typing_target()) || phase.hold_mut().is_none());
            phase.type_key(&key("d"));
            assert_eq!(shown_session(&mut phase), 2);
            assert_eq!(attachment_of(&mut phase).new_session, None);
            let reached = reached(&mut phase, &mut server);
            assert_eq!(reached, [(9, "abc".to_owned()), (9, "d".to_owned())]);
        }
    }

    /// Refused, and answered without saying which was made.
    #[test]
    fn a_session_that_cannot_be_made_discards_what_was_typed_for_it() {
        for answer in [refused(), done()] {
            let (mut phase, mut server) = two_sessions();
            phase.new_session();
            phase.type_key(&key("a"));
            answer_next(&mut server, &mut phase, "session.new", answer);
            assert_still_on_the_old_session(&mut phase, &mut server);
        }
        let (mut phase, mut server) = two_sessions();
        phase.new_session();
        answer_next(&mut server, &mut phase, "session.new", refused());
        phase.new_session();
        assert_asks_for_a_session(&mut server, "scratch-1");
    }

    /// Nor after the answer, until its name is known to be taken.
    #[test]
    fn a_second_new_session_before_the_first_is_known_sends_nothing() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        phase.new_session();
        phase.type_key(&key("a"));
        phase.new_session();
        phase.click_in_bar(tabs::Click::NewSession, 1);
        assert_asks_for_a_session(&mut server, "scratch-1");
        server.answer(&mut phase, "session.new", made());
        phase.new_session();
        assert_eq!(server.next(), list_sessions());
        let mut both = both_sessions();
        both[1].label = Some("scratch-1".to_owned());
        server.list_all(&mut phase, &both);
        server.next();
        server.list(&mut phase, &[second_tab()]);
        server.attach_next(&mut phase, 3);
        server.attach_next(&mut phase, 4);
        assert_eq!(reached(&mut phase, &mut server), [(9, "a".to_owned())]);
        phase.new_session();
        assert_asks_for_a_session(&mut server, "scratch-2");
    }

    /// By the second click a chip, or anything else, may be under the pointer.
    #[test]
    fn a_double_click_on_the_new_session_button_makes_one() {
        for second in [
            tabs::Click::NewSession,
            tabs::Click::Session(session(1)),
            tabs::Click::Close(TabId::from_raw(2)),
            tabs::Click::New,
        ] {
            let (mut phase, mut server) = two_sessions();
            phase.click_in_bar(tabs::Click::NewSession, 1);
            answer_next(&mut server, &mut phase, "session.new", made());
            read_second_session(&mut phase, &mut server);
            phase.click_in_bar(second, 2);
            phase.type_key(&key("a"));
            let (calls, first) = server.calls_until_typed();
            assert_eq!(first, typed(9, b"a"));
            for method in ["session.new", "session.list", "tab.close", "tab.new"] {
                assert!(calls.iter().all(|(call, _)| call != method), "{method}");
            }
        }
    }

    /// The one made is not shown, and its answer does not disturb what was typed since.
    #[test]
    fn a_session_asked_for_after_a_new_one_wins() {
        let (mut phase, mut server) = two_sessions();
        phase.new_session();
        phase.type_key(&key("a"));
        phase.show_session(session(2));
        phase.type_key(&key("b"));
        assert_asks_for_a_session(&mut server, "scratch-1");
        let third = Response::Ok(json!({ "id": session(3) }));
        server.answer(&mut phase, "session.new", third);
        read_second_session(&mut phase, &mut server);
        assert_eq!(shown_session(&mut phase), 2);
        assert_eq!(reached(&mut phase, &mut server), [(9, "b".to_owned())]);
    }

    /// The switch under way gives way, and its end does not end the wait for the new one.
    #[test]
    fn a_new_session_asked_for_during_a_switch_wins() {
        let (mut phase, mut server) = two_sessions();
        phase.show_session(session(3));
        phase.type_key(&key("a"));
        phase.new_session();
        phase.type_key(&key("b"));
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &both_sessions());
        answer_next(&mut server, &mut phase, "session.new", made());
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &both_sessions());
        read_second_session(&mut phase, &mut server);
        assert_eq!(shown_session(&mut phase), 2);
        assert_eq!(reached(&mut phase, &mut server), [(9, "b".to_owned())]);
    }

    /// Whatever a re-read of the old session comes to, the new one's answer is still to come.
    #[test]
    fn a_re_read_does_not_end_the_wait_for_a_new_session() {
        for outcome in ["committed", "gone", "failed"] {
            let (mut phase, mut server) = two_sessions();
            phase.new_session();
            phase.type_key(&key("a"));
            phase.handle_tree_event(&tab_focused(1));
            while server.next() != list_sessions() {}
            match outcome {
                "committed" => server.show(&mut phase, side_by_side(), 1),
                "gone" => server.list_all(&mut phase, &[session_record(2, 2)]),
                _ => {
                    server.answer(&mut phase, "session.list", refused());
                    for _ in 1..super::MAX_CONSECUTIVE_UNCOMMITTED_CYCLES {
                        answer_next(&mut server, &mut phase, "session.list", refused());
                    }
                }
            }
            assert!(phase.hold_mut().is_some(), "{outcome}");
            server.answer(&mut phase, "session.new", made());
            read_second_session(&mut phase, &mut server);
            assert_eq!(shown_session(&mut phase), 2, "{outcome}");
            assert_eq!(reached(&mut phase, &mut server), [(9, "a".to_owned())]);
        }
    }

    /// The keyboard comes back, and another can be made.
    #[test]
    fn a_new_session_that_cannot_be_read_is_given_up() {
        let (mut phase, mut server) = two_sessions();
        phase.new_session();
        phase.type_key(&key("a"));
        answer_next(&mut server, &mut phase, "session.new", made());
        // The switch's re-reads, then those of the old session.
        for _ in 0..2 * super::MAX_CONSECUTIVE_UNCOMMITTED_CYCLES {
            answer_next(&mut server, &mut phase, "session.list", refused());
        }
        assert_still_on_the_old_session(&mut phase, &mut server);
        assert_eq!(attachment_of(&mut phase).new_session, None);
    }

    #[test]
    fn nothing_acts_on_a_tab_or_a_pane_while_a_session_is_being_made() {
        let (mut phase, mut server) = two_sessions();
        phase.new_session();
        phase.focus_tab(TabId::from_raw(1));
        phase.close_tab(TabId::from_raw(1));
        phase.act_on_tabs(TabAction::At(0), false);
        phase.new_tab();
        assert!(!phase.act(PaneAction::Close, false));
        mark(&mut phase);
        assert!(phase.hold_mut().is_some());
        answer_next(&mut server, &mut phase, "session.new", refused());
        assert_eq!(server.unanswered, []);
    }

    #[test]
    fn a_switch_there_and_back_sends_no_focus_request() {
        let (mut phase, mut server) = two_sessions();
        phase.show_session(session(2));
        read_second_session(&mut phase, &mut server);
        phase.act_on_sessions(SessionAction::Previous, false);
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &both_sessions());
        assert_eq!(server.next(), list_tabs());
        server.list(&mut phase, &[tab_record(1, side_by_side(), 1)]);
        // The server never uses a stream's number twice.
        for stream in [21, 22] {
            server.read_to_an_attach();
            server.attach_on(&mut phase, stream);
        }
        assert_eq!(shown_session(&mut phase), 1);
        assert_eq!(held_panes(&phase), [1, 2]);
        mark(&mut phase);
        let (calls, _) = server.calls_until_typed();
        assert!(
            calls.iter().all(|(method, _)| !method.ends_with(".focus")),
            "{calls:?}"
        );
    }

    #[test]
    fn a_held_key_switches_once() {
        let (mut phase, mut server) = two_sessions();
        phase.act_on_sessions(SessionAction::Next, true);
        assert_the_next_key_reaches_the_old_pane(&mut phase, &mut server);
    }

    /// The second press counts from the session the first asked for, and drops what was typed
    /// for it.
    #[test]
    fn two_switches_in_a_row_end_on_the_second() {
        let (mut phase, mut server) = two_sessions();
        let mut three = both_sessions().to_vec();
        three.insert(1, session_record(3, 9));
        attachment_of(&mut phase).sessions.clone_from(&three);
        phase.act_on_sessions(SessionAction::Next, false);
        assert_eq!(attachment_of(&mut phase).asked_session, Some(session(3)));
        phase.type_key(&key("a"));
        phase.act_on_sessions(SessionAction::Next, false);
        phase.type_key(&key("b"));
        // The first one's re-read, whose answer is for a session no longer wanted.
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &three);
        read_second_session(&mut phase, &mut server);
        assert_eq!(shown_session(&mut phase), 2);
        assert_eq!(reached(&mut phase, &mut server), [(9, "b".to_owned())]);
    }

    /// Whichever of its answers it waits for, it commits nothing and gives way.
    #[test]
    fn a_re_read_under_way_for_the_old_session_gives_way_to_the_one_asked_for() {
        for waiting_for in ["session.list", "tab.list", "pane.attach"] {
            let (mut phase, mut server) = two_sessions();
            phase.handle_tree_event(&created(5));
            read_to_a_re_read(&mut server);
            if waiting_for != "session.list" {
                server.list_all(&mut phase, &both_sessions());
                assert_eq!(server.next(), list_tabs());
            }
            let grown = split(
                Orientation::Horizontal,
                side_by_side(),
                Layout::Pane(pane(5)),
            );
            let grown = [tab_record(1, grown, 1)];
            if waiting_for == "pane.attach" {
                server.list(&mut phase, &grown);
                assert_eq!(server.next(), attach_call(1, 5));
            }
            phase.show_session(session(2));
            phase.type_key(&key("a"));
            match waiting_for {
                "session.list" => server.list_all(&mut phase, &both_sessions()),
                "tab.list" => server.list(&mut phase, &grown),
                _ => server.attach(&mut phase, 5),
            }
            assert_eq!(shown(&phase), (1, side_by_side()), "{waiting_for}");
            assert_eq!(held_panes(&phase), [1, 2], "{waiting_for}");
            read_second_session(&mut phase, &mut server);
            assert_eq!(shown_session(&mut phase), 2);
            assert_eq!(reached(&mut phase, &mut server), [(9, "a".to_owned())]);
        }
    }

    /// The old session was never left: its panes run, and none says it was closed.
    fn assert_still_on_the_old_session(phase: &mut Phase, server: &mut FakeServer) {
        assert_eq!(shown_session(phase), 1);
        assert_eq!(held_panes(phase), [1, 2]);
        for id in [1, 2] {
            assert_eq!(ended(phase, id), None);
        }
        assert_eq!(attachment_of(phase).ended_name, None);
        assert_eq!(attachment_of(phase).asked_session, None);
        assert_the_next_key_reaches_the_old_pane(phase, server);
    }

    #[test]
    fn a_switch_to_a_session_that_has_ended_stays_on_the_old_one() {
        for gone_at in ["session.list", "tab.list"] {
            let (mut phase, mut server) = two_sessions();
            phase.show_session(session(2));
            phase.type_key(&key("a"));
            read_to_a_re_read(&mut server);
            if gone_at == "session.list" {
                server.list_all(&mut phase, &[session_record(1, 1)]);
            } else {
                server.list_all(&mut phase, &both_sessions());
                answer_next(&mut server, &mut phase, "tab.list", gone());
            }
            assert_still_on_the_old_session(&mut phase, &mut server);
            // A re-read of the old one follows, and finds out if that has ended.
            let attachment = attachment_of(&mut phase);
            let cycle = attachment.reconciliation.cycle().expect("a re-read");
            assert_eq!(cycle.session, session(1));
        }
    }

    #[test]
    fn a_switch_that_goes_on_failing_stays_on_the_old_session() {
        for refused_call in ["session.list", "tab.list", "pane.attach"] {
            let (mut phase, mut server) = two_sessions();
            phase.show_session(session(2));
            phase.type_key(&key("a"));
            for attempt in 1..=3 {
                assert!(phase.hold_mut().is_some(), "{refused_call} {attempt}");
                while server.next() != list_sessions() {}
                if refused_call != "session.list" {
                    server.list_all(&mut phase, &both_sessions());
                }
                if refused_call == "pane.attach" {
                    while !server.unanswered.iter().any(|(_, call)| call == "tab.list") {
                        server.next();
                    }
                    server.list(&mut phase, &[second_tab()]);
                    server.attach_next(&mut phase, 3);
                }
                answer_next(&mut server, &mut phase, refused_call, refused());
            }
            assert_still_on_the_old_session(&mut phase, &mut server);
        }
    }

    /// No session is open: nothing is left of the one that was but its name, and nothing typed or
    /// pressed, and no key for a tab or a pane, sends anything.
    fn assert_says_it_ended(phase: &mut Phase, server: &mut FakeServer) {
        assert_eq!(
            attachment_of(phase).ended_name.as_deref(),
            Some("session 1")
        );
        assert!(held_panes(phase).is_empty());
        assert!(attachment_of(phase).tabs.is_empty());
        assert!(phase.hold_mut().is_none());
        assert!(phase.type_key(&key("z")), "kept from the input method");
        phase.paste(Some("z"));
        phase.send_typed(b"z".to_vec());
        phase.new_tab();
        phase.act_on_tabs(TabAction::At(0), false);
        phase.act_on_tabs(TabAction::Next, false);
        phase.act(PaneAction::Close, false);
        phase.act(PaneAction::Split(Direction::Right), false);
        phase.act(PaneAction::Focus(Direction::Right), false);
        // Where the gap between the panes was.
        assert_eq!(phase.press(&left_press(300.0, 200.0)), Pressed::default());
        // No stream is left to send a mark on, so a call nothing here makes is the last thing sent.
        let last = super::session_params(session(1));
        super::send_call(attachment_of(phase), "session.show", last);
        loop {
            match server.next() {
                Sent::Call(method, _) if method == "session.show" => return,
                Sent::Call(method, _) => assert!(
                    ["pane.detach", "session.list"].contains(&method.as_str()),
                    "{method}"
                ),
                Sent::Typed { bytes, .. } => panic!("typed {bytes:?}"),
            }
        }
    }

    /// The window as it is once the first of the server's sessions, which it showed, has ended.
    fn first_session_ended(left: &[SessionRecord]) -> (Phase, FakeServer) {
        let (mut phase, mut server) = two_sessions();
        phase.handle_ended(7, EndReason::Closed);
        phase.handle_tree_event(&TreeEvent::SessionClosed { id: session(1) });
        assert_eq!(server.next(), list_sessions());
        server.list_all(&mut phase, left);
        (phase, server)
    }

    #[test]
    fn a_window_whose_session_has_ended_says_so_and_sends_nothing_typed() {
        for left in [&[session_record(2, 2)][..], &[]] {
            let (mut phase, mut server) = first_session_ended(left);
            assert_says_it_ended(&mut phase, &mut server);
            assert_eq!(attachment_of(&mut phase).sessions, left);
            // The chips go on following the server.
            phase.handle_tree_event(&TreeEvent::SessionClosed { id: session(2) });
            assert_eq!(server.next(), list_sessions());
            server.list_all(&mut phase, &[session_record(3, 3)]);
            assert_eq!(attachment_of(&mut phase).sessions, [session_record(3, 3)]);
            assert_says_it_ended(&mut phase, &mut server);
        }
    }

    /// By its chip, by either key and as a new one: with no pane held, the first attached has no
    /// other to take the font's measurements from.
    #[test]
    fn a_session_opened_with_none_open_is_attached_and_takes_what_was_typed() {
        let ways: [fn(&mut Phase); 4] = [
            |phase| phase.click_in_bar(tabs::Click::Session(session(2)), 1),
            |phase| phase.act_on_sessions(SessionAction::Next, false),
            |phase| phase.act_on_sessions(SessionAction::Previous, false),
            |phase| phase.click_in_bar(tabs::Click::NewSession, 1),
        ];
        for (index, open) in ways.into_iter().enumerate() {
            let is_new = index == 3;
            let left = [session_record(2, 2)];
            let (mut phase, mut server) = first_session_ended(if is_new { &[] } else { &left });
            open(&mut phase);
            phase.type_key(&key("a"));
            if is_new {
                answer_next(&mut server, &mut phase, "session.new", made());
            }
            read_to_a_re_read(&mut server);
            server.list_all(&mut phase, &left);
            server.next();
            server.list(&mut phase, &[second_tab()]);
            server.attach_next(&mut phase, 3);
            server.attach_next(&mut phase, 4);
            assert_eq!(attachment_of(&mut phase).ended_name, None);
            assert_eq!(shown_session(&mut phase), 2);
            assert_eq!(shown(&phase), (2, second_tab().layout));
            assert_eq!(held_panes(&phase), [3, 4]);
            assert_sizes_match_what_is_drawn(&mut phase);
            assert_eq!(reached(&mut phase, &mut server), [(9, "a".to_owned())]);
        }
    }

    #[test]
    fn a_session_that_cannot_be_opened_with_none_open_leaves_none_open() {
        let (mut phase, mut server) = first_session_ended(&[session_record(2, 2)]);
        phase.new_session();
        phase.type_key(&key("a"));
        answer_next(&mut server, &mut phase, "session.new", refused());
        assert_says_it_ended(&mut phase, &mut server);

        let (mut phase, mut server) = first_session_ended(&[session_record(2, 2)]);
        phase.show_session(session(2));
        phase.type_key(&key("a"));
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &[]);
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &[]);
        assert_says_it_ended(&mut phase, &mut server);
    }

    /// The re-read that follows a failed switch finds the session shown gone too.
    #[test]
    fn a_session_that_ends_during_a_switch_is_said_to_have_only_if_the_switch_fails() {
        let (mut phase, mut server) = two_sessions();
        phase.show_session(session(2));
        phase.type_key(&key("a"));
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &[session_record(2, 2)]);
        // Kept in the bar, and drawn, until the other is.
        assert_eq!(attachment_of(&mut phase).sessions, both_sessions());
        assert_eq!(held_panes(&phase), [1, 2]);
        server.next();
        server.list(&mut phase, &[second_tab()]);
        server.attach_next(&mut phase, 3);
        server.attach_next(&mut phase, 4);
        assert_eq!(attachment_of(&mut phase).ended_name, None);
        assert_eq!(shown_session(&mut phase), 2);
        assert_eq!(attachment_of(&mut phase).sessions, [session_record(2, 2)]);
        assert_eq!(reached(&mut phase, &mut server), [(9, "a".to_owned())]);

        let (mut phase, mut server) = two_sessions();
        phase.show_session(session(2));
        phase.type_key(&key("a"));
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &[]);
        assert_eq!(attachment_of(&mut phase).ended_name, None);
        assert_eq!(held_panes(&phase), [1, 2]);
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &[]);
        assert_says_it_ended(&mut phase, &mut server);
    }

    /// Made in time is covered by `a_re_read_does_not_end_the_wait_for_a_new_session`.
    #[test]
    fn a_session_that_ends_while_a_new_one_is_made_is_said_to_have_once_that_fails() {
        for answer in [refused(), done()] {
            let (mut phase, mut server) = two_sessions();
            phase.new_session();
            phase.type_key(&key("a"));
            phase.handle_tree_event(&TreeEvent::SessionClosed { id: session(1) });
            read_to_a_re_read(&mut server);
            server.list_all(&mut phase, &[session_record(2, 2)]);
            assert_eq!(attachment_of(&mut phase).ended_name, None);
            assert_eq!(held_panes(&phase), [1, 2]);
            server.answer(&mut phase, "session.new", answer);
            read_to_a_re_read(&mut server);
            server.list_all(&mut phase, &[session_record(2, 2)]);
            assert_says_it_ended(&mut phase, &mut server);
        }
    }

    /// By the second click the first session's chip is under the pointer, or anything else.
    #[test]
    fn a_double_click_on_a_chip_switches_once() {
        for second in [
            tabs::Click::Session(session(1)),
            tabs::Click::Show(TabId::from_raw(2)),
            tabs::Click::Close(TabId::from_raw(2)),
            tabs::Click::New,
        ] {
            let (mut phase, mut server) = two_sessions();
            phase.click_in_bar(tabs::Click::Session(session(2)), 1);
            read_second_session(&mut phase, &mut server);
            phase.click_in_bar(second, 2);
            phase.type_key(&key("a"));
            let (calls, first) = server.calls_until_typed();
            assert_eq!(first, typed(9, b"a"));
            for method in ["session.list", "tab.focus", "tab.close", "tab.new"] {
                assert!(calls.iter().all(|(call, _)| call != method), "{method}");
            }
            assert_eq!(shown_session(&mut phase), 2);
        }
    }

    #[test]
    fn each_click_of_a_double_click_on_the_new_tab_button_counts() {
        let (mut phase, mut server) = two_sessions();
        phase.click_in_bar(tabs::Click::New, 1);
        phase.click_in_bar(tabs::Click::New, 2);
        mark(&mut phase);
        let (calls, _) = server.calls_until_typed();
        assert_eq!(calls.len(), 2, "{calls:?}");
    }

    /// The first click closes a tab, or adds one, and another tab is then under the pointer. An
    /// idle shell in it would end without being asked about.
    #[test]
    fn the_second_click_of_a_double_click_closes_no_tab() {
        let close = |tab| tabs::Click::Close(TabId::from_raw(tab));
        for (first, second) in [
            (close(1), close(2)),
            (close(1), tabs::Click::New),
            (tabs::Click::New, close(2)),
        ] {
            let (mut phase, mut server) = two_sessions();
            phase.click_in_bar(first, 1);
            phase.click_in_bar(second, 2);
            mark(&mut phase);
            let (calls, _) = server.calls_until_typed();
            assert_eq!(calls.len(), 1, "{first:?}, {second:?}: {calls:?}");
        }
    }

    /// Back to the first session and again to the second while its panes are coming, with
    /// answers taken in between: it is shown only with all of them.
    #[test]
    fn a_session_asked_for_again_while_it_is_fetched_is_shown_whole() {
        let (mut phase, mut server) = two_sessions();
        phase.show_session(session(2));
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &both_sessions());
        server.next();
        let ids: Vec<_> = (11..=22).collect();
        let layout = (12..=22).fold(Layout::Pane(pane(11)), |layout, id| {
            split(Orientation::Horizontal, layout, Layout::Pane(pane(id)))
        });
        // The current pane is the last to be asked for.
        server.list(&mut phase, &[tab_record(2, layout, 22)]);
        server.attach_next(&mut phase, 11);
        phase.show_session(session(1));
        for id in 12..=15 {
            server.attach_next(&mut phase, id);
        }
        phase.show_session(session(2));
        phase.type_key(&key("a"));
        for id in 16..=22 {
            assert_eq!(shown_session(&mut phase), 1);
            server.attach_next(&mut phase, id);
        }
        assert_eq!(shown_session(&mut phase), 2);
        assert_eq!(held_panes(&phase), ids);
        assert_eq!(reached(&mut phase, &mut server), [(28, "a".to_owned())]);
    }

    #[test]
    fn asking_for_the_shown_session_turns_back_and_drops_what_was_typed_for_the_other() {
        let (mut phase, mut server) = two_sessions();
        phase.show_session(session(1));
        assert_the_next_key_reaches_the_old_pane(&mut phase, &mut server);
        phase.show_session(session(2));
        phase.type_key(&key("a"));
        phase.show_session(session(1));
        phase.type_key(&key("b"));
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &both_sessions());
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &both_sessions());
        assert_eq!(server.next(), list_tabs());
        server.list(&mut phase, &[tab_record(1, side_by_side(), 1)]);
        assert_eq!(held_panes(&phase), [1, 2]);
        assert_eq!(reached(&mut phase, &mut server), [(7, "b".to_owned())]);
    }

    #[test]
    fn nothing_acts_on_a_tab_while_a_session_is_on_its_way() {
        let (mut phase, mut server) = two_sessions();
        phase.show_session(session(2));
        phase.focus_tab(TabId::from_raw(1));
        phase.close_tab(TabId::from_raw(1));
        phase.act_on_tabs(TabAction::At(0), false);
        phase.new_tab();
        assert!(!phase.act(PaneAction::Close, false));
        mark(&mut phase);
        let (calls, _) = server.calls_until_typed();
        assert_eq!(calls, [call_of("session.list", String::new())]);
    }

    /// Pane 90, tab 90 and session 2 are not shown.
    #[test]
    fn what_happens_in_another_session_starts_nothing_and_repaints_nothing() {
        let (mut phase, mut server) = two_sessions();
        let (elsewhere, tab) = (pane(90), TabId::from_raw(90));
        let record = crate::caption::tests::record(90, "shell");
        attachment_of(&mut phase).records.insert(elsewhere, record);
        for event in [
            TreeEvent::TabCreated {
                id: tab,
                session: session(2),
                label: None,
            },
            TreeEvent::PaneCreated {
                id: elsewhere,
                tab,
                label: None,
            },
            TreeEvent::TabFocused {
                session: session(2),
                tab,
                pane: elsewhere,
            },
            TreeEvent::PaneFocused {
                session: session(2),
                tab,
                pane: elsewhere,
            },
            TreeEvent::TabLayoutChanged {
                tab,
                layout: Layout::Pane(elsewhere),
                zoomed: None,
            },
            TreeEvent::PaneTitleChanged {
                pane: elsewhere,
                title: "vim".to_owned(),
            },
            TreeEvent::PaneStatusChanged {
                pane: elsewhere,
                status: Some(Status::Running),
            },
            TreeEvent::PaneClosed { id: elsewhere },
            TreeEvent::TabClosed { id: tab },
        ] {
            assert!(!phase.handle_tree_event(&event), "{event:?}");
        }
        mark(&mut phase);
        assert_eq!(server.calls_until_typed().0, []);
        // Kept for when that session is shown.
        let kept = &attachment_of(&mut phase).records[&elsewhere];
        assert_eq!(kept.title.as_deref(), Some("vim"));
        assert_eq!(kept.status, Some(Status::Running));
    }

    /// An event about a tab of the session being fetched is read again, though that session is
    /// not shown yet.
    #[test]
    fn a_change_to_the_session_on_its_way_is_fetched_again() {
        let (mut phase, mut server) = two_sessions();
        phase.show_session(session(2));
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &both_sessions());
        assert!(matches!(server.next(), Sent::Call(method, _) if method == "tab.list"));
        server.list(&mut phase, &[second_tab()]);
        assert!(!attachment_of(&mut phase).reconciliation_pending);
        phase.handle_tree_event(&TreeEvent::PaneClosed { id: pane(4) });
        assert!(attachment_of(&mut phase).reconciliation_pending);
    }

    #[test]
    fn a_session_made_or_ended_elsewhere_changes_the_bar_at_once() {
        let (mut phase, mut server) = two_sessions();
        let made = TreeEvent::SessionCreated {
            id: session(3),
            label: None,
        };
        phase.handle_tree_event(&made);
        read_to_a_re_read(&mut server);
        let mut three = both_sessions().to_vec();
        three.push(session_record(3, 9));
        server.list_all(&mut phase, &three);
        assert_eq!(attachment_of(&mut phase).sessions, three);
        server.next();
        server.list(&mut phase, &[tab_record(1, side_by_side(), 1)]);
        phase.handle_tree_event(&TreeEvent::SessionClosed { id: session(3) });
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &both_sessions());
        assert_eq!(attachment_of(&mut phase).sessions, both_sessions());
    }

    /// More panes on each side than the writer's queue holds. The server reads nothing while the
    /// window commits, which is when a call for each of them goes out.
    #[test]
    fn a_session_of_many_panes_is_attached_a_few_at_a_time_and_replaces_as_many() {
        /// Split evenly: JSON nested as deep as a row of these would be is refused.
        fn many(first: u64, count: u64) -> Layout {
            if count == 1 {
                return Layout::Pane(pane(first));
            }
            let half = count / 2;
            split(
                Orientation::Horizontal,
                many(first, half),
                many(first + half, count - half),
            )
        }
        let (mut phase, mut server) = attached(many(1, 100), 1);
        attachment_of(&mut phase).sessions = both_sessions().to_vec();
        phase.show_session(session(2));
        phase.type_key(&key("a"));
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &both_sessions());
        server.next();
        server.list(&mut phase, &[tab_record(2, many(101, 100), 101)]);
        for id in 101..201 {
            let Reconciliation::AwaitingAttaches { outstanding, .. } =
                &attachment_of(&mut phase).reconciliation
            else {
                panic!("attaching");
            };
            assert!(outstanding.len() <= 8);
            server.attach_next(&mut phase, id);
        }
        assert_eq!(held_panes(&phase).len(), 100);
        // Every pane's own size, and every old pane's detach, were sent.
        let (calls, typed_first) = server.calls_until_typed();
        assert_eq!(typed_first, typed(107, b"a"));
        let count = |wanted: &str| calls.iter().filter(|(call, _)| call == wanted).count();
        assert_eq!(count("pane.detach"), 100);
        assert!(server.events.try_recv().is_err(), "the connection was lost");
    }

    #[test]
    fn text_being_composed_is_kept_for_the_session_it_was_begun_for() {
        let (mut phase, mut server) = two_sessions();
        let old = phase.typing_target();
        phase.show_session(session(2));
        let asked = phase.typing_target();
        assert!(!old.is_still(asked));
        read_second_session(&mut phase, &mut server);
        assert!(asked.is_still(phase.typing_target()));

        let (mut phase, mut server) = two_sessions();
        phase.show_session(session(2));
        let asked = phase.typing_target();
        read_to_a_re_read(&mut server);
        server.list_all(&mut phase, &[session_record(1, 1)]);
        assert!(!asked.is_still(phase.typing_target()));
    }

    fn said_of(phase: &Phase, id: u64) -> Option<EndReason> {
        let Phase::Attached(attachment) = phase else {
            panic!("attached");
        };
        end_to_say(attachment, &attachment.panes[&pane(id)])
    }

    #[test]
    fn a_closed_pane_says_so_only_once_the_connection_is_lost() {
        let (mut phase, _server) = attached(side_by_side(), 1);
        phase.handle_ended(7, EndReason::Closed);
        phase.handle_ended(8, EndReason::ProgramExited { exit_code: 3 });
        assert_eq!(said_of(&phase, 1), None);
        let exited = Some(EndReason::ProgramExited { exit_code: 3 });
        assert_eq!(said_of(&phase, 2), exited);
        attachment_of(&mut phase).session_ended = true;
        assert_eq!(said_of(&phase, 1), Some(EndReason::Closed));
    }

    /// With no events to follow, nothing will take a closed pane's place.
    #[test]
    fn a_window_that_hears_no_events_says_a_pane_was_closed_at_once() {
        let (mut phase, _server) = attached(side_by_side(), 1);
        if let Phase::Attached(attachment) = &mut phase {
            attachment.watching = false;
        }
        phase.handle_ended(7, EndReason::Closed);
        assert_eq!(said_of(&phase, 1), Some(EndReason::Closed));
    }

    /// Two panes side by side in a 600px window, told their sizes, with the gap at 300px.
    fn two_sized_panes() -> (Phase, FakeServer) {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        paint(&mut phase, 1);
        paint(&mut phase, 2);
        declare_drawn_sizes(attachment_of(&mut phase));
        resizes_sent(&mut phase, &mut server);
        (phase, server)
    }

    /// `choose-the-terminal-font-and-text-size` R9. The left pane is wider than the right one.
    #[test]
    fn a_change_of_metrics_declares_each_pane_that_is_still_20_by_4_or_more() {
        let uneven = Layout::Split {
            orientation: Orientation::Horizontal,
            ratio: Ratio::new(600).expect("a valid ratio"),
            first: Box::new(Layout::Pane(pane(1))),
            second: Box::new(Layout::Pane(pane(2))),
        };
        let (mut phase, mut server) = attached(uneven, 1);
        declare_drawn_sizes(attachment_of(&mut phase));
        let both = [pane_target(1, 1), pane_target(1, 2)];
        assert_eq!(panes_declared(&mut phase, &mut server), both);

        let mut metrics = attachment_of(&mut phase).metrics.clone();
        metrics.cell_width = px(9.0);
        let old_cache = Rc::clone(&attachment_of(&mut phase).panes[&pane(1)].row_cache);
        take_metrics(attachment_of(&mut phase), metrics.clone());
        assert_eq!(panes_declared(&mut phase, &mut server), both);
        for state in attachment_of(&mut phase).panes.values() {
            assert_eq!(state.metrics.cell_width, px(9.0));
            assert!(!Rc::ptr_eq(&state.row_cache, &old_cache));
        }

        // The right pane is now narrower than 20 columns.
        let right = attachment_of(&mut phase).panes[&pane(2)]
            .declared_size
            .get();
        metrics.cell_width = px(9.0 * f32::from(right.columns) / 18.0);
        take_metrics(attachment_of(&mut phase), metrics);
        assert_eq!(panes_declared(&mut phase, &mut server), [pane_target(1, 1)]);
        assert_eq!(
            attachment_of(&mut phase).panes[&pane(2)]
                .declared_size
                .get(),
            right
        );
    }

    /// The target of every `pane.declare-size` sent so far.
    fn panes_declared(phase: &mut Phase, server: &mut FakeServer) -> Vec<String> {
        phase.send_typed(b"mark".to_vec());
        let mut declared = Vec::new();
        loop {
            match server.next() {
                Sent::Call(method, params) if method == "pane.declare-size" => {
                    let target = params["target"].as_str().expect("a target");
                    declared.push(target.to_owned());
                }
                Sent::Call(..) => {}
                Sent::Typed { .. } => {
                    declared.sort();
                    return declared;
                }
            }
        }
    }

    fn attachment_of(phase: &mut Phase) -> &mut Attachment {
        let Phase::Attached(attachment) = phase else {
            panic!("attached");
        };
        attachment
    }

    /// The `by` of every `pane.resize` sent so far, with whatever else was sent read past.
    fn resizes_sent(phase: &mut Phase, server: &mut FakeServer) -> Vec<i64> {
        phase.send_typed(b"mark".to_vec());
        let mut sent = Vec::new();
        loop {
            match server.next() {
                Sent::Call(method, params) if method == "pane.resize" => {
                    assert_eq!(params["target"], json!(pane_target(1, 1)));
                    assert_eq!(params["direction"], json!("right"));
                    sent.push(params["by"].as_i64().expect("a whole number"));
                }
                Sent::Call(..) => {}
                Sent::Typed { .. } => return sent,
            }
        }
    }

    /// Does the resize as the server would: the event, and then the answer.
    fn grant(phase: &mut Phase, server: &mut FakeServer, by: i64) {
        let attachment = attachment_of(phase);
        let columns = attachment.declared_tab_size.get().columns;
        let first = i64::from(ratio_of(&attachment.layout).first_cells(columns)) + by;
        let first = u16::try_from(first).expect("a place inside the tab");
        let moved = borders_moved(Ratio::at_cell(first, columns));
        phase.handle_tree_event(&moved);
        server.answer(phase, "pane.resize", done());
    }

    fn borders_moved(ratio: Ratio) -> TreeEvent {
        TreeEvent::TabLayoutChanged {
            tab: TabId::from_raw(1),
            zoomed: None,
            layout: Layout::Split {
                orientation: Orientation::Horizontal,
                ratio,
                first: Box::new(Layout::Pane(pane(1))),
                second: Box::new(Layout::Pane(pane(2))),
            },
        }
    }

    fn ratio_of(layout: &Layout) -> Ratio {
        let Layout::Split { ratio, .. } = layout else {
            panic!("a split");
        };
        *ratio
    }

    /// Where the gap is drawn, across the window.
    fn gap_at(phase: &mut Phase) -> f32 {
        let attachment = attachment_of(phase);
        let drawn = super::drawn_layout(attachment);
        let places = crate::layout::dividers(&drawn, attachment.content.get());
        f32::from(places[0].grab.center().x)
    }

    fn assert_sizes_match_what_is_drawn(phase: &mut Phase) {
        let attachment = attachment_of(phase);
        let drawn = super::drawn_layout(attachment);
        for (id, rect) in crate::layout::pane_rectangles(&drawn, attachment.content.get()) {
            let state = &attachment.panes[&id];
            let grid = crate::caption::grid_bounds(rect);
            let fits = size::grid_size(
                f32::from(grid.size.width),
                f32::from(grid.size.height),
                f32::from(state.metrics.cell_width),
                f32::from(state.metrics.line_height),
            );
            assert_eq!(state.declared_size.get(), fits, "pane {id}");
        }
    }

    fn drag_to(phase: &mut Phase, x: f32, is_held: bool) {
        assert!(
            phase
                .drag_divider(point(px(x), px(200.0)), is_held)
                .is_some()
        );
    }

    #[test]
    fn a_fast_drag_asks_for_one_move_at_a_time_and_ends_where_it_was_let_go() {
        let (mut phase, mut server) = two_sized_panes();
        let pressed = phase.press(&left_press(300.0, 200.0));
        assert!(pressed.handled);
        for x in 301..=380_u16 {
            drag_to(&mut phase, f32::from(x), true);
        }
        let first = resizes_sent(&mut phase, &mut server);
        assert_eq!(first.len(), 1, "one request, however far the pointer went");
        assert!((gap_at(&mut phase) - 380.0).abs() < 8.0, "drawn at once");
        grant(&mut phase, &mut server, first[0]);
        let second = resizes_sent(&mut phase, &mut server);
        assert_eq!(second.len(), 1, "then straight to where the pointer is");
        for x in (250..380_u16).rev() {
            drag_to(&mut phase, f32::from(x), true);
        }
        drag_to(&mut phase, 240.0, false);
        assert!(resizes_sent(&mut phase, &mut server).is_empty());
        grant(&mut phase, &mut server, second[0]);
        let last = resizes_sent(&mut phase, &mut server);
        assert_eq!(last.len(), 1);
        assert!(last[0] < 0, "back past where it began");
        grant(&mut phase, &mut server, last[0]);
        assert!(resizes_sent(&mut phase, &mut server).is_empty());
        assert_eq!(
            attachment_of(&mut phase).drag,
            None,
            "nothing is left to ask"
        );
        assert!((gap_at(&mut phase) - 240.0).abs() < 8.0);
        assert_sizes_match_what_is_drawn(&mut phase);
    }

    #[test]
    fn a_drag_past_the_smallest_pane_stops_there() {
        let (mut phase, mut server) = two_sized_panes();
        phase.press(&left_press(300.0, 200.0));
        drag_to(&mut phase, 2000.0, false);
        let sent = resizes_sent(&mut phase, &mut server);
        grant(&mut phase, &mut server, sent[0]);
        // The right pane is 200px wide or a little more, up to 594px, and the gap 6px.
        let gap = gap_at(&mut phase);
        assert!(gap <= 391.0 && gap > 382.0, "{gap}");
        assert_sizes_match_what_is_drawn(&mut phase);
    }

    /// Each pane is 291px wide, which is 37 columns, so half of one is under 200px. The key
    /// is refused as the muted button is.
    #[test]
    fn a_split_the_drag_would_not_allow_asks_the_server_for_nothing() {
        let (mut phase, mut server) = two_sized_panes();
        phase.act(PaneAction::Split(Direction::Right), false);
        phase.type_key(&key("a"));
        assert_eq!(server.next(), typed(7, b"a"));
        phase.act(PaneAction::Split(Direction::Down), false);
        assert!(matches!(server.next(), Sent::Call(method, _) if method == "pane.split"));
    }

    #[test]
    fn a_press_on_a_gap_reaches_no_pane() {
        let (mut phase, mut server) = two_sized_panes();
        // Three pixels into the other pane, where the gap is still grabbed.
        for button in [MouseButton::Right, MouseButton::Middle, MouseButton::Left] {
            let press = MouseDownEvent {
                button,
                ..left_press(305.0, 200.0)
            };
            assert!(phase.press(&press).handled);
            let is_held = phase.held_divider().is_some();
            assert_eq!(is_held, button == MouseButton::Left);
        }
        // Nor does another button while it is held, wherever the pointer is.
        phase.press(&MouseDownEvent {
            button: MouseButton::Right,
            ..left_press(500.0, 200.0)
        });
        drag_to(&mut phase, 305.0, false);
        for id in [1, 2] {
            let state = &attachment_of(&mut phase).panes[&pane(id)];
            assert!(!state.pointer_capture.is_held());
            assert!(state.selection.borrow().is_none());
        }
        assert_eq!(attachment_of(&mut phase).unanswered_focus_request, None);
        assert!(resizes_sent(&mut phase, &mut server).is_empty());
    }

    #[test]
    fn a_double_click_on_a_gap_makes_its_sides_equal() {
        let (mut phase, mut server) = two_sized_panes();
        phase.handle_tree_event(&borders_moved(Ratio::new(400).expect("a ratio")));
        let gap = gap_at(&mut phase);
        assert!(gap < 250.0);
        phase.press(&left_press(gap, 200.0));
        drag_to(&mut phase, gap, false);
        phase.press(&MouseDownEvent {
            click_count: 2,
            ..left_press(gap, 200.0)
        });
        let sent = resizes_sent(&mut phase, &mut server);
        grant(&mut phase, &mut server, sent[0]);
        assert_eq!(gap_at(&mut phase), 300.0);
        assert_eq!(attachment_of(&mut phase).drag, None);
    }

    #[test]
    fn a_refused_resize_puts_the_border_back() {
        let (mut phase, mut server) = two_sized_panes();
        phase.press(&left_press(300.0, 200.0));
        drag_to(&mut phase, 360.0, true);
        assert_eq!(resizes_sent(&mut phase, &mut server).len(), 1);
        server.answer(&mut phase, "pane.resize", refused());
        assert_eq!(gap_at(&mut phase), 300.0);
        assert_sizes_match_what_is_drawn(&mut phase);
    }

    #[test]
    fn a_server_that_never_moves_the_border_is_not_asked_for_ever() {
        let (mut phase, mut server) = two_sized_panes();
        phase.press(&left_press(300.0, 200.0));
        drag_to(&mut phase, 360.0, false);
        for _ in 0..3 {
            assert_eq!(resizes_sent(&mut phase, &mut server).len(), 1);
            server.answer(&mut phase, "pane.resize", done());
        }
        assert!(resizes_sent(&mut phase, &mut server).is_empty());
        assert_eq!(gap_at(&mut phase), 300.0);
    }

    #[test]
    fn a_border_moved_elsewhere_moves_here_without_a_fetch() {
        let (mut phase, mut server) = two_sized_panes();
        assert!(phase.handle_tree_event(&borders_moved(Ratio::new(600).expect("a ratio"))));
        assert_sizes_match_what_is_drawn(&mut phase);
        let mut sizes = 0;
        phase.send_typed(b"mark".to_vec());
        while let Sent::Call(method, _) = server.next() {
            assert_eq!(method, "pane.declare-size");
            sizes += 1;
        }
        assert_eq!(sizes, 2);
        let other = TreeEvent::TabLayoutChanged {
            tab: TabId::from_raw(2),
            layout: side_by_side(),
            zoomed: None,
        };
        assert!(!phase.handle_tree_event(&other), "a tab that is not shown");
    }

    /// `steg pane swap`, and a pane moved out of or into the tab shown or another in the bar:
    /// nothing else says so.
    #[test]
    fn a_layout_with_its_panes_changed_elsewhere_is_fetched_at_once() {
        let swapped = split(
            Orientation::Horizontal,
            Layout::Pane(pane(2)),
            Layout::Pane(pane(1)),
        );
        for (tab, layout) in [
            (1, swapped.clone()),
            (1, Layout::Pane(pane(1))),
            (2, side_by_side()),
        ] {
            let (mut phase, mut server) = two_sized_panes();
            attachment_of(&mut phase).tabs = vec![
                tab_record(1, side_by_side(), 1),
                tab_record(2, Layout::Pane(pane(4)), 4),
            ];
            phase.handle_tree_event(&TreeEvent::TabLayoutChanged {
                tab: TabId::from_raw(tab),
                layout,
                zoomed: None,
            });
            mark(&mut phase);
            let asked = call_of("session.list", String::new());
            assert_eq!(server.calls_until_typed().0, [asked], "tab {tab}");
        }

        let (mut phase, mut server) = two_sized_panes();
        phase.handle_tree_event(&TreeEvent::TabLayoutChanged {
            tab: TabId::from_raw(1),
            layout: swapped.clone(),
            zoomed: None,
        });
        assert_eq!(server.next(), list_sessions());
        server.show(&mut phase, swapped.clone(), 1);
        assert_eq!(attachment_of(&mut phase).layout, swapped);
        assert_sizes_match_what_is_drawn(&mut phase);
    }

    #[test]
    fn a_pane_moved_away_and_back_still_shows_how_its_program_ended() {
        let (mut phase, mut server) = attached(side_by_side(), 1);
        for layout in [Layout::Pane(pane(1)), side_by_side()] {
            phase.handle_tree_event(&TreeEvent::TabLayoutChanged {
                tab: TabId::from_raw(1),
                layout: layout.clone(),
                zoomed: None,
            });
            while server.next() != list_sessions() {}
            server.show(&mut phase, layout, 1);
        }
        phase.handle_ended(8, EndReason::ProgramExited { exit_code: 3 });
        let exited = Some(EndReason::ProgramExited { exit_code: 3 });
        assert_eq!(said_of(&phase, 2), exited);
    }

    /// Another client's move can reach this window before the list the server read ahead of it.
    #[test]
    fn a_border_moved_during_a_fetch_is_fetched_again() {
        let (mut phase, mut server) = two_sized_panes();
        phase.handle_tree_event(&focused(1));
        assert_eq!(server.next(), list_sessions());
        phase.handle_tree_event(&borders_moved(Ratio::new(600).expect("a ratio")));
        resizes_sent(&mut phase, &mut server);
        server.fetch(&mut phase, 1);
        server.list(&mut phase, &[tab_record(1, side_by_side(), 1)]);
        assert_eq!(gap_at(&mut phase), 300.0, "as the older list has it");
        while server.next() != list_sessions() {}
    }

    #[test]
    fn a_pane_closed_beside_a_held_border_ends_the_drag() {
        let (mut phase, mut server) = two_sized_panes();
        phase.press(&left_press(300.0, 200.0));
        drag_to(&mut phase, 360.0, true);
        phase.handle_tree_event(&focused(1));
        resizes_sent(&mut phase, &mut server);
        server.show(&mut phase, Layout::Pane(pane(1)), 1);
        assert_eq!(phase.drag_divider(point(px(300.0), px(200.0)), true), None);
    }

    /// Two panes, each showing rows 100 to 104 of its own, with 100 rows of history. Pane 1 is
    /// current.
    fn two_panes_with_history(modes: [Option<MouseMode>; 2]) -> (Phase, FakeServer) {
        let (mut phase, server) = attached(side_by_side(), 1);
        for (id, mode) in [1, 2].into_iter().zip(modes) {
            paint(&mut phase, id);
            let state = attachment_of(&mut phase)
                .panes
                .get_mut(&pane(id))
                .expect("the pane");
            let screen = screen(100, (100..105).map(line).collect(), mode);
            apply_update(state, ScreenUpdate::Full { screen, seq: 1 });
        }
        (phase, server)
    }

    /// Says that the first row there is, in pane 1 of [`two_panes_with_history`], is `oldest`.
    fn history_from(phase: &mut Phase, oldest: u64) {
        let state = attachment_of(phase)
            .panes
            .get_mut(&pane(1))
            .expect("the pane");
        let mut screen = screen(100, (100..105).map(line).collect(), None);
        screen.oldest_row.offset = oldest;
        apply_update(state, ScreenUpdate::Full { screen, seq: 2 });
    }

    const OVER_PANE_1: f32 = 150.0;
    const OVER_PANE_2: f32 = 450.0;

    fn wheel(x: f32, lines: f32, touch_phase: TouchPhase) -> ScrollEvent {
        ScrollEvent {
            position: point(px(x), px(200.0)),
            delta: ScrollDelta::Lines(point(0.0, lines)),
            touch_phase,
            ..ScrollEvent::default()
        }
    }

    /// The first row each pane was scrolled back to, or `None` for one at the bottom.
    fn scrolled_to(phase: &mut Phase) -> [Option<u64>; 2] {
        let panes = &attachment_of(phase).panes;
        [1, 2].map(|id| {
            let row = panes[&pane(id)].scrollback.borrow().anchor_row();
            row.map(|row| row.offset)
        })
    }

    #[test]
    fn the_wheel_scrolls_the_pane_under_the_pointer_and_leaves_the_current_one() {
        let (mut phase, mut server) = two_panes_with_history([None, None]);
        let repaint = phase.scroll(&wheel(OVER_PANE_2, 3.0, TouchPhase::Moved));
        assert_eq!(repaint, Some(true));
        assert_eq!(scrolled_to(&mut phase), [None, Some(97)]);
        let Sent::Call(method, params) = server.next() else {
            panic!("expected a request for history");
        };
        assert_eq!(method, "pane.page");
        assert_eq!(params["target"], json!(pane_target(1, 2)));
        phase.type_key(&key("a"));
        assert_eq!(server.next(), typed(7, b"a"), "no pane was focused");
    }

    #[test]
    fn the_wheel_over_the_gap_or_the_window_edge_scrolls_nothing() {
        let (mut phase, _server) = two_panes_with_history([None, None]);
        for x in [gap_at(&mut phase), 1.0] {
            assert_eq!(phase.scroll(&wheel(x, 3.0, TouchPhase::Moved)), None);
        }
        assert_eq!(scrolled_to(&mut phase), [None, None]);
    }

    #[test]
    fn the_wheel_goes_by_the_mouse_mode_of_the_pane_under_the_pointer() {
        let mode = Some(reporting(MouseTracking::Normal));
        let (mut phase, mut server) = two_panes_with_history([None, mode]);
        phase.scroll(&wheel(OVER_PANE_2, 1.0, TouchPhase::Moved));
        assert_eq!(scrolled_to(&mut phase), [None, None]);
        assert!(matches!(server.next(), Sent::Typed { stream: 8, .. }));

        let (mut phase, _server) = two_panes_with_history([mode, None]);
        phase.scroll(&wheel(OVER_PANE_2, 1.0, TouchPhase::Moved));
        assert_eq!(scrolled_to(&mut phase), [None, Some(99)]);
    }

    #[test]
    fn part_of_a_line_scrolled_over_one_pane_does_not_count_in_another() {
        let (mut phase, _server) = two_panes_with_history([None, None]);
        phase.scroll(&wheel(OVER_PANE_1, 0.75, TouchPhase::Started));
        phase.scroll(&wheel(OVER_PANE_2, 0.75, TouchPhase::Moved));
        assert_eq!(scrolled_to(&mut phase), [None, None]);
        // A new gesture, which reaches pane 2 only after it started over pane 1.
        phase.scroll(&wheel(OVER_PANE_1, 0.5, TouchPhase::Started));
        phase.scroll(&wheel(OVER_PANE_2, 0.5, TouchPhase::Moved));
        assert_eq!(scrolled_to(&mut phase), [None, None]);
        phase.scroll(&wheel(OVER_PANE_2, 0.5, TouchPhase::Moved));
        assert_eq!(scrolled_to(&mut phase), [None, Some(99)]);
    }

    fn drawn_top(phase: &mut Phase, id: u64) -> u64 {
        view_top(&attachment_of(phase).panes[&pane(id)]).offset
    }

    /// Answers the oldest request for history with every row there is.
    fn answer_page(phase: &mut Phase, server: &mut FakeServer) {
        let rows = (0..100).map(|row| {
            (
                RowId {
                    epoch: 0,
                    offset: row,
                },
                line(row),
            )
        });
        let page = Page {
            wraps: Vec::new(),
            rows: rows.collect(),
        };
        let page = serde_json::to_value(page).expect("a page serialises");
        server.answer(phase, "pane.page", Response::Ok(page));
    }

    /// Its program left mouse reporting on, and can no longer be told of the wheel.
    #[test]
    fn a_pane_whose_program_has_ended_scrolls_back_through_its_history() {
        let mode = Some(reporting(MouseTracking::Normal));
        let (mut phase, mut server) = two_panes_with_history([None, mode]);
        phase.handle_ended(8, EndReason::ProgramExited { exit_code: 0 });
        phase.scroll(&wheel(OVER_PANE_2, 200.0, TouchPhase::Moved));
        assert!(matches!(server.next(), Sent::Call(method, _) if method == "pane.page"));
        answer_page(&mut phase, &mut server);
        assert_eq!(drawn_top(&mut phase, 2), 0);
    }

    #[test]
    fn history_asked_for_just_before_the_program_ended_still_lands() {
        let (mut phase, mut server) = two_panes_with_history([None, None]);
        phase.scroll(&wheel(OVER_PANE_2, 200.0, TouchPhase::Moved));
        assert!(matches!(server.next(), Sent::Call(method, _) if method == "pane.page"));
        phase.handle_ended(8, EndReason::ProgramExited { exit_code: 0 });
        answer_page(&mut phase, &mut server);
        assert_eq!(drawn_top(&mut phase, 2), 0);
    }
}
