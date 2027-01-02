//! A terminal: ghostty's VT engine, and the state the kernel reports about
//! it (doc-9 R14, R16, R92; doc-16 R105).
//!
//! What crosses the API - the screen's rows and cursor - is defined in the
//! sdk (`steg_sdk::screen`); this module is the behaviour that produces it,
//! which stays in the kernel.
//!
//! [`Terminal::top_row`]/[`Terminal::oldest_row`] (R4; "a-terminal-to-use-
//! every-day/15-top-row-identity") can both move with no cell content
//! changing under them - inside [`Terminal::write`] (a prune) or
//! [`Terminal::resize`] - the same way the cursor and R4's four input-mode
//! facts already could, which is exactly what [`Terminal::changes_since`]'s
//! own `ReportedFacts`/`last_reported` mechanism exists for. This task's
//! own investigation, settled by a real test run rather than assumed
//! (`a_row_only_resize_with_no_write_before_the_next_changes_since_call_
//! is_not_silently_swallowed_as_unchanged`, in this module's own tests):
//! every resize already reaches a `Delta`/`Full` on its next report, the
//! same way entering or leaving the alternate screen already does, so the
//! existing mechanism already carries both fields along with it. Neither
//! field was folded into `ReportedFacts` - the test that would have found
//! a real gap did not.
//!
//! An excursion into the alternate screen and back (what vim, less and
//! htop do) must leave every primary row's identity exactly as it was
//! (pull request 133's own review finding, against this task's first
//! cut): [`Terminal::write`]'s pruning measurement and [`Terminal::page`]'s
//! own refusal to serve anything while the alternate screen is active are
//! both written with that in mind - see [`Terminal::prune_anchor`] for why
//! a prune can only ever be measured against the primary screen's own page
//! list, and [`Terminal::page`]'s own doc for why it cannot serve anything
//! else in between without risking exactly the reuse that review found.
//!
//! Pull request 133's own fix left a separate, pre-existing bug named but
//! not fixed: a single [`Terminal::write`] call that both prunes
//! scrollback and writes enough further content to regrow `total_rows`
//! back past that same eviction, before a before/after comparison of
//! `total_rows` ever happens, could leave the inferred prune count smaller
//! than the real one. This task ("a-terminal-to-use-every-day/16-exact-
//! prune-accounting") replaces that inference with a measurement: see
//! [`Terminal::write`]'s own doc for the mechanism, and [`Terminal::
//! prune_anchor`] for the type that carries it.
//!
//! That review's own second round found this file then claiming
//! both [`Terminal::top_row`] and [`Terminal::oldest_row`] frozen during
//! the excursion - true only for the latter, and only when no
//! column-count-changing resize ends the epoch meanwhile (the review's
//! own third round): [`Terminal::top_row`] collapses onto [`Terminal::
//! oldest_row`]'s own value for the excursion's duration and springs
//! back on exit, which is not the same thing, and a resize that ends the
//! epoch moves both to the new epoch's own floor instead, exactly as it
//! would at any other time - the epoch rule, not the excursion, decides
//! this, and each method's own doc says so precisely.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use ghostty_vt::fmt::{Format, Formatter, FormatterOptions};
use ghostty_vt::render::{
    CellIterator, CursorVisualStyle, Dirty, RenderState, RowIteration, RowIterator, Snapshot,
};
use ghostty_vt::screen::{
    CellContentTag, CellWide, RowRef, Screen as EngineScreen, TrackedGridRef,
};
use ghostty_vt::style::{
    RgbColor as EngineRgb, Style as EngineStyle, StyleColor, Underline as EngineUnderline,
};
use ghostty_vt::terminal::ClipboardWrite;
use ghostty_vt::terminal::{Mode as EngineMode, Options, Point, PointCoordinate, PointSpace};
use ghostty_vt::{Event, Terminal as Engine};
use steg_sdk::{
    BlinkRequest, CellStyle, Cursor, CursorShape, FindPosition, Found, MouseFormat, MouseMode,
    MouseTracking, Page, Rgb, Row, RowId, Run, Screen, ScreenUpdate, Size, ThemeColours, Underline,
    Wide,
};

use crate::byte_scan::find_byte;
use crate::cursor_blink_request::CursorBlinkRequest;
use crate::error::Error;
use crate::find;
use crate::keyboard::{Groups, Keyboard, Request};
use crate::wrap;

/// A terminal: ghostty's VT engine, plus the facts the kernel reports that
/// the engine does not hold across calls (`cwd`, `title`).
///
/// Neither `Clone`, `PartialEq`, `Send` nor `Sync`: the engine forbids all
/// four by design (decision-3 section 7), and this type does not paper
/// over it. It must be created on, and never moved from, the thread that
/// owns it - TASK-1.40's one-thread-per-pane model - which the compiler
/// enforces here with no `unsafe` (`#![forbid(unsafe_code)]` holds for
/// this crate, `crates/kernel/src/lib.rs`).
#[derive(Debug)]
pub struct Terminal {
    engine: Engine,
    /// The fewest rows of history to keep once that many have been printed. The engine's own
    /// line limit is higher ([`engine_line_limit`]).
    scrollback_limit: usize,
    /// Watches the bytes [`Terminal::write`] feeds `engine`, for the keyboard
    /// protocol's requests and for the one fact R5
    /// (`the-cursor-animates-by-default`) needs that the engine's own
    /// public surface never exposes (`cursor_blink_request`'s own module
    /// doc). One watcher per pane, matching one engine per pane
    /// (spec.md's Design, "Where it lives and what it watches") - built
    /// fresh alongside `engine` in [`Terminal::new`] and never replaced,
    /// so a re-created `Terminal` always starts with a fresh watcher too;
    /// nothing in this crate rebuilds or replaces `engine` on an existing
    /// `Terminal` (confirmed by reading every assignment to `engine` in
    /// this file: only [`Terminal::new`]'s own constructor sets it), so
    /// there is no separate reset path for this field to miss.
    blink_request: CursorBlinkRequest,
    /// What programs asked of the keyboard protocol, on each screen.
    keyboard: Keyboard,
    /// The groups last given, which is what `keyboard`'s entries are compared against.
    groups: Option<Groups>,
    /// Whether a group source has ever been given. Without one no group is ever known and
    /// every entry counts; with one, a group that could not be read matches nothing.
    has_group_source: bool,
    /// The one render state this terminal ever creates (doc-9's scrollback
    /// task: proved by test that a second, independent render state
    /// against the same engine does not work - its own first update sees
    /// whatever the first render state's `update()` already consumed, not
    /// what changed since *this* reader last looked. `screen()` and
    /// [`Terminal::changes_since`] are the only two callers that may read
    /// it, and must not be mixed by two different external callers acting
    /// as if each had its own independent view).
    ///
    /// Shared with the engine's render hold callback, which updates it as a hold begins.
    /// While a hold lasts nothing else does, so it holds the frame the program left up.
    render: Rc<RefCell<RenderState>>,
    /// What the callback keeps beside `render` (`trust-full-screen-programs` R7).
    hold: Rc<RefCell<Hold>>,
    /// The number of the hold [`Terminal::changes_since`] last reported the frame of.
    reported_hold: u64,
    cwd: Option<String>,
    title: String,
    /// Which of `title` and `cwd` have been reported since [`Terminal::take_reported`].
    reported: Reported,
    /// How many rows have been permanently retired within the current
    /// [`epoch`](Terminal::epoch) - the oldest row still retained has this
    /// as its [`RowId::offset`]. Incremented only across a [`write`](Terminal::write)
    /// call, by however many rows a prune dropped; a column-count-changing
    /// [`resize`](Terminal::resize) instead ends the epoch (see `epoch`),
    /// since there is no way to tell a resize's own pruning from reflow
    /// alone growing or shrinking the row count.
    rows_scrolled_off: u64,
    /// One row the kernel already knows the identity of, anchored at the
    /// primary screen's own current bottom-most position every time
    /// [`Terminal::write`] can address it, and read back afterward to
    /// measure exactly how many rows a piece pruned - the mechanism
    /// "a-terminal-to-use-every-day/16-exact-prune-accounting" replaces
    /// the old before/after `total_rows` inference with. `None` until the
    /// primary screen has been addressable at least once since the current
    /// epoch began (construction, or the moment right after an
    /// epoch-ending resize or a lost anchor, whose own fresh floor nothing
    /// has been anchored against yet).
    ///
    /// Stays bound to the primary screen's own page list even while the
    /// alternate screen is active or becomes active partway through a
    /// piece, and even across a piece that leaves the alternate screen and
    /// writes primary content in the same call - confirmed by reading
    /// `ghostty_vt::screen::TrackedGridRef`'s own doc ("belongs to the
    /// terminal screen/page-list that was active when it was created or
    /// last set... even if the terminal has since switched between
    /// primary and alternate screens") and by a throwaway probe test run
    /// before this mechanism was built: an anchor set while the primary
    /// screen was active reported the exact same position before, during
    /// and after an alternate-screen excursion, including a write made
    /// while the alternate screen was active. That is what lets
    /// [`Terminal::reconcile_prune`] run unconditionally, on every piece,
    /// rather than needing its own freeze - unlike the field this
    /// replaces, which had to be frozen by hand because a plain
    /// `total_rows` read could not tell the two screens apart on its own.
    /// A column-count-changing resize ends the epoch exactly as it would
    /// at any other time, even while the alternate screen is active, and
    /// clears this field to `None` instead of leaving a now-meaningless
    /// anchor in place - see [`Terminal::resize`]'s own doc.
    ///
    /// **Owed.** Found by review against this task's own first cut: any
    /// `resize` clears this field to `None` *before* calling into the
    /// engine at all (`Terminal::resize`'s own doc, a different finding),
    /// whether or not the resize changes columns - so a row-count-only
    /// resize, or one that changes columns while the alternate screen is
    /// active, can leave this `None` with the current epoch's own ids
    /// still live, and no epoch bump to retire them. `Terminal::resize`
    /// settles this immediately, re-anchoring right after the engine call
    /// returns, whenever the primary screen is addressable by then. Only
    /// while the alternate screen is still active at that point does
    /// settling have to wait - this field then stays `None`, *owed*,
    /// for as long as the alternate screen does, which can be an entire
    /// full-screen program's own lifetime, not just the next piece
    /// (round 2 of the same review: settling precisely on *every* owed
    /// piece, unconditionally, costs a byte-at-a-time feed for all of it,
    /// which this task's own standing limit forbids on the hot path, so
    /// `Terminal::write_piece` only settles precisely on a piece
    /// [`Terminal::might_leave_the_alternate_screen`] judges worth it,
    /// and otherwise leaves this `None` a while longer, never guessed at:
    /// [`Terminal::reconcile_prune`]'s own `None`-branch ends the epoch
    /// instead whenever the primary screen turns out to be addressable
    /// and this field is still `None`, the correct, if less precise,
    /// outcome for whatever the scan did not catch).
    ///
    /// [`Terminal::write`]'s own doc has the full mechanism: the anchor,
    /// the split bound that keeps it safe to rely on, and the
    /// epoch-ending fallback for when it is lost anyway.
    prune_anchor: Option<PruneAnchor>,
    /// Follows the primary screen's oldest row, so that a change of height can tell whether the
    /// engine dropped rows from the top: it is then lost, or no longer at the top. Set again
    /// after each piece and resize that leaves the primary screen up. It adds no row that a
    /// resize cannot trim, the oldest row being above the cursor.
    oldest_anchor: Option<TrackedGridRef>,
    /// Bumped by a column-count-changing resize, which reflows the
    /// primary screen and leaves no row at the position any previously
    /// issued [`RowId`] named, and by a change of height that dropped rows -
    /// an id from an earlier epoch is always answered as gone, never remapped.
    epoch: u64,
    /// The point [`Terminal::changes_since`] hands out and checks a
    /// caller's own point against. Starts at `0`, a value never handed
    /// out to a caller (the first call that returns anything bumps it to
    /// at least `1`), so a caller claiming `0` is always treated the same
    /// as a caller with no point at all.
    seq: u64,
    /// What [`Terminal::changes_since`] last actually reported beyond the
    /// cells themselves - the cursor (TASK-1.153) and R4's four input-mode
    /// facts (doc-16 R105), folded into this one tracked struct rather
    /// than a second, parallel "did anything but cells change" mechanism
    /// beside it. Read and written only there, the same scope `seq`
    /// already has: `changes_since` is the one caller the server's own
    /// `run_tick` ever makes per pane per tick (`crates/server/src/
    /// pane.rs`, one pane-wide `tracked_seq`, not one per attachment,
    /// confirmed by reading it), so there is exactly one place "did
    /// anything but a cell change" needs an answer. `None` until the
    /// first call that reports anything; invariant, kept by every arm
    /// that sets it: `seq != 0` implies this is `Some`. [`Terminal::
    /// screen`] never touches it - it has no "last reported" state of its
    /// own to get wrong, since it always returns every fact fresh and
    /// unconditionally, every time it is called (the stale/just-armed
    /// attachment's own catch-up path in `pane.rs`), so there is nothing
    /// here for it to consult or update.
    ///
    /// This placement is an assumption about `run_tick`'s own current shape, not a fact
    /// this type enforces: if `pane.rs` ever changed so that more than one caller could
    /// call `changes_since` for the same pane in the same tick with different `seen`
    /// values, this field's own invariant would need re-checking against that new shape
    /// (the plan's own Risks section).
    last_reported: Option<ReportedFacts>,
    /// The wrapping rows last reported with [`Terminal::last_reported`], kept beside it since
    /// a list is not `Copy`: a change to it alone is a change to send.
    last_wraps: Vec<(u16, u16)>,
    /// Every [`CommandMark`] queued since the last [`Terminal::
    /// take_command_marks`] (doc-9 R14, OSC 133; TASK-1.79). Drained by
    /// `crates/server/src/pane.rs`'s own worker thread after every
    /// [`write`](Terminal::write) (TASK-1.84): in practice this holds at
    /// most the marks that one `write` call produced, for the short time
    /// between that call and the next drain, never the whole life of a
    /// pane. `resize` never adds to it - `Terminal::resize` only ever
    /// queues `Event::PtyWrite` through `drain_events`, never `Event::
    /// SemanticPrompt`, which only ever comes from parsing a program's
    /// written bytes - so nothing outside `write` needs to drain this
    /// list.
    command_marks: Vec<CommandMark>,
    /// What the program is owed for its questions since [`Terminal::take_replies`].
    replies: Vec<u8>,
    /// What a program last asked to have copied, until [`Terminal::take_copy`].
    copy: Option<CopiedText>,
    /// Whether the pane has the keyboard, if anyone has said ([`Terminal::set_keyboard`]).
    has_keyboard: Option<bool>,
    /// Whether focus reporting (mode 1004) was on when last looked at.
    focus_reporting: bool,
    /// What a colour question is answered with, if any window has said
    /// ([`Terminal::set_theme_colours`]).
    theme_colours: Option<ThemeColours>,
}

/// Text a program asked to have copied. It may be a secret, so `Debug` gives only its length.
struct CopiedText(String);

impl fmt::Debug for CopiedText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CopiedText({} bytes)", self.0.len())
    }
}

impl CopiedText {
    /// The plain text of a clipboard write, whatever destination it names. Nothing if it
    /// has none, or it is empty or not UTF-8: none of those clears a clipboard here.
    fn of(write: ClipboardWrite) -> Option<Self> {
        let plain = write
            .contents
            .into_iter()
            .find(|c| c.mime == "text/plain")?;
        let text = String::from_utf8(plain.data).ok()?;
        (!text.is_empty()).then_some(Self(text))
    }
}

/// The frames a program holds back with synchronised output (mode 2026), as the engine's
/// render hold callback leaves them.
#[derive(Debug)]
struct Hold {
    /// How many holds have begun. The number of the one that is on, if one is.
    began: u64,
    /// The cursor's blink fact as read before the piece being written.
    blink: BlinkRequest,
    /// What was up when the last hold began, kept until it ends. `None` if it could not
    /// be read, which leaves the terminal shown as it stands.
    frame: Option<HeldFrame>,
}

/// What a [`Screen`] needs besides the render state's own rows, as it was when a hold began.
#[derive(Debug)]
struct HeldFrame {
    palettes: Palettes,
    blink: BlinkRequest,
    mouse: Option<MouseMode>,
    bracketed_paste: bool,
    application_cursor_keys: bool,
    alternate_screen: bool,
    wraps: Vec<(u16, u16)>,
    /// The viewport's top row, followed as rows are pruned above it. `None` on the
    /// alternate screen, whose rows have no identity.
    top: Option<TrackedGridRef>,
}

impl HeldFrame {
    /// Captures what is up now: `render` is updated from the engine and left uncleaned, so
    /// that the rows already dirty are still dirty after the hold.
    fn capture(
        engine: &Engine,
        render: &mut RenderState,
        blink: BlinkRequest,
    ) -> Result<Self, Error> {
        render.update(engine).map_err(Error::Engine)?;
        let alternate_screen = alternate_screen_of(engine)?;
        let top = if alternate_screen {
            None
        } else {
            let first = Point::Viewport(PointCoordinate { x: 0, y: 0 });
            Some(engine.track_grid_ref(first).map_err(Error::Engine)?)
        };
        Ok(Self {
            palettes: Palettes::of(engine)?,
            blink,
            mouse: mouse_mode_of(engine)?,
            bracketed_paste: bracketed_paste_of(engine)?,
            application_cursor_keys: application_cursor_keys_of(engine)?,
            alternate_screen,
            wraps: wrap::screen_wraps(engine)?,
            top,
        })
    }
}

/// Whether a reply the engine made is one to pass on to the program. A reply is a promise, so
/// this lists the ones steg keeps: whether the terminal is well and where its cursor is (DSR),
/// what it is (DA1, DA2 and DA3), its size in cells, asked for or in reports (mode 2048), and
/// whether it has synchronised output (mode 2026) and focus reporting (mode 1004).
///
/// The engine also answers for what steg does not do or has not decided, and those stay unsaid:
/// pictures and the clipboard, and sizes in pixels, which the kernel does not know (doc-16
/// R102). Colours are the window's, and are answered by [`push_colour_replies`] instead. Its
/// answer about the kitty keyboard protocol is never passed on either: it is of the engine's
/// own flags, and [`Terminal::drain_events`] gives the kernel's answer in its place.
fn is_reply_to_pass_on(reply: &[u8]) -> bool {
    if reply.starts_with(b"\x1bP!|") {
        return true;
    }
    let Some(sequence) = reply.strip_prefix(b"\x1b[") else {
        return false;
    };
    match sequence.last() {
        Some(b'R' | b'c') => true,
        Some(b'n') => sequence == b"0n",
        Some(b't') => [&b"8;"[..], b"9;", b"48;"]
            .iter()
            .any(|kind| sequence.starts_with(kind)),
        Some(b'y') => {
            [&b"?2026;"[..], b"?1004;"]
                .iter()
                .any(|mode| sequence.starts_with(mode))
                && sequence.ends_with(b"$y")
        }
        _ => false,
    }
}

/// Answers the text and ground colour questions among `reply`, the engine's answers to one
/// sequence, from `colours` alone (`trust-full-screen-programs` R14, R16): the engine answers
/// with whatever the program has set, which the window does not draw. Each answer ends as the
/// engine's did, in ST or BEL. Every other part is dropped.
fn push_colour_replies(replies: &mut Vec<u8>, reply: &[u8], colours: ThemeColours) {
    let mut rest = reply;
    while let Some(end) = rest.iter().position(|&byte| byte == 0x07 || byte == b'\\') {
        let (part, after) = rest.split_at(end + 1);
        rest = after;
        let colour = if part.starts_with(b"\x1b]10;") {
            (10, colours.text)
        } else if part.starts_with(b"\x1b]11;") {
            (11, colours.background)
        } else {
            continue;
        };
        let (number, Rgb { r, g, b }) = colour;
        let terminator = if part.ends_with(b"\x07") {
            "\x07"
        } else {
            "\x1b\\"
        };
        // Each component twice over is its 16 bits, which is the engine's form.
        let answer =
            format!("\x1b]{number};rgb:{r:02x}{r:02x}/{g:02x}{g:02x}/{b:02x}{b:02x}{terminator}");
        replies.extend_from_slice(answer.as_bytes());
    }
}

/// Puts right what a program can have changed on the screen that is up: DECSTR for the margins,
/// character sets, style and saved cursor, among others, then what that leaves, which is a
/// link, the keyboard protocol's stack, and text still marked as a shell's prompt.
const SCREEN_AS_NEW: &[u8] = b"\x1b[!p\x1b]8;;\x1b\\\x1b[<99u\x1b[=0u\x1b]133;C\x1b\\";

/// Every mode the engine has that a new terminal has off, but for those of the alternate
/// screen. Mode 40 comes before 3, which resizes the terminal while 40 is on.
const DEC_MODES_OFF: &[u16] = &[
    40, 3, 1, 4, 5, 6, 8, 9, 12, 45, 66, 67, 69, 1000, 1002, 1003, 1004, 1005, 1006, 1015, 1016,
    1039, 1045, 2004, 2026, 2031, 2033, 2048, 5522,
];

/// Every mode the engine has that a new terminal has on.
const DEC_MODES_ON: &[u16] = &[7, 25, 1007, 1035, 1036, 2027];

/// [`Terminal::prune_anchor`]'s own payload: the tracked reference, plus
/// the one anchored row's own absolute identity, fixed the moment it is
/// set. A row's identity never changes once assigned - only its
/// *position* does, as pruning above it removes rows and shifts it down -
/// so `floor` never needs to be read fresh from `anchor` itself; only
/// `anchor`'s own *position* does, through [`TrackedGridRef::point`].
#[derive(Debug)]
struct PruneAnchor {
    /// Tracks the anchored row across scrolling, pruning and reflow
    /// (`TrackedGridRef`'s own doc).
    anchor: TrackedGridRef,
    /// The anchored row's own absolute identity (`RowId::offset`), as of
    /// when `anchor` was last set.
    floor: u64,
}

/// What [`Terminal::changes_since`] compares against on its next call to
/// decide whether anything happened that the engine's own cell-dirty flag
/// cannot see (TASK-1.153 for the cursor; R4, doc-16 R105 for the other
/// four) - plain data, compared by value, with no field here doing its
/// own I/O.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ReportedFacts {
    cursor: Cursor,
    mouse: Option<MouseMode>,
    bracketed_paste: bool,
    application_cursor_keys: bool,
    disambiguate_keys: bool,
    alternate_screen: bool,
}

/// What [`Terminal::take_reported`] says a program reported.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reported {
    /// A title, by OSC 0 or OSC 2.
    pub title: bool,
    /// A working directory, by any sequence [`Terminal::cwd`] names.
    pub cwd: bool,
}

/// What a shell reported about a prompt-marked command, from OSC 133
/// (doc-9 R14; TASK-1.79). Only `C` (output started) and `D` (command
/// ended) - this task's own scope; `A`/`B` (prompt/input start) are read
/// by [`command_mark_from`] and dropped, since nothing yet needs them.
/// Adding a variant for them later is additive. Never the engine's own
/// `ghostty_vt::terminal::SemanticPromptEvent`/`SemanticPromptKind` -
/// this is the kernel's own type, so nothing downstream has to depend on
/// `ghostty-vt`'s shapes to read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandMark {
    /// OSC 133 `C`: the command started producing output.
    OutputStarted,
    /// OSC 133 `D`: the command ended. `None` when the shell reported no
    /// exit code (a bare `D`) or one the engine's own OSC parser could
    /// not read - both report the same way, verified by test - never
    /// guessed.
    Ended {
        /// The command's exit code, if the shell reported one.
        exit_code: Option<i32>,
    },
}

impl Terminal {
    /// Creates a terminal of the given size, which keeps at least its `scrollback_lines` newest
    /// rows of history (doc-9 R15, `keep-more-scrollback.R3`), and at most one engine page more.
    /// Nothing keeps no history.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not be created or
    /// configured.
    pub fn new(cols: u16, rows: u16, scrollback_lines: usize) -> Result<Self, Error> {
        let mut engine = Engine::new(Options {
            cols,
            rows,
            ..Options::default()
        })
        .map_err(Error::Engine)?;
        engine
            .set_scrollback_max_lines(Some(engine_line_limit(scrollback_lines, page_rows(cols))))
            .map_err(Error::Engine)?;
        // `Options::default()`'s byte limit (10 MB) is otherwise still in
        // force alongside the line limit, and "the first limit reached
        // wins" (the engine's own doc comment): with long enough lines
        // the byte limit could silently bind before `scrollback_lines`
        // does, which would make R15's configured number not mean what
        // it says. Disabling it makes the line limit the only one in
        // force. A line limit of nothing still keeps up to a page, and only a byte limit of
        // nothing keeps no history at all.
        engine
            .set_scrollback_max_bytes((scrollback_lines == 0).then_some(0))
            .map_err(Error::Engine)?;
        // The engine answers no question about its size until it has been given one this way.
        engine.resize(cols, rows, 0, 0).map_err(Error::Engine)?;
        let render = Rc::new(RefCell::new(RenderState::new().map_err(Error::Engine)?));
        let blink_request = CursorBlinkRequest::new();
        let hold = Rc::new(RefCell::new(Hold {
            began: 0,
            blink: blink_request.current(),
            frame: None,
        }));
        let (held_render, held) = (Rc::clone(&render), Rc::clone(&hold));
        // Runs inside `vt_write`: it reads the engine and tracks a row, and neither writes
        // to it nor drains it.
        engine.set_render_hold(Some(Box::new(move |engine, begins| {
            let mut hold = held.borrow_mut();
            hold.frame = None;
            if begins {
                hold.began += 1;
                let blink = hold.blink;
                hold.frame = HeldFrame::capture(engine, &mut held_render.borrow_mut(), blink).ok();
            }
        })));
        let mut terminal = Self {
            engine,
            scrollback_limit: scrollback_lines,
            blink_request,
            keyboard: Keyboard::default(),
            groups: None,
            has_group_source: false,
            render,
            hold,
            reported_hold: 0,
            cwd: None,
            title: String::new(),
            reported: Reported::default(),
            rows_scrolled_off: 0,
            prune_anchor: None,
            oldest_anchor: None,
            epoch: 0,
            seq: 0,
            last_reported: None,
            last_wraps: Vec::new(),
            command_marks: Vec::new(),
            replies: Vec::new(),
            copy: None,
            has_keyboard: None,
            focus_reporting: false,
            theme_colours: None,
        };
        terminal.track_oldest_row();
        Ok(terminal)
    }

    /// Feeds bytes through the engine's VT parser (doc-9 R14, R92),
    /// measuring exactly how many rows this call pruned from the primary
    /// screen's own scrollback and folding the exact count into
    /// [`Terminal::rows_scrolled_off`] - "a-terminal-to-use-every-day/
    /// 16-exact-prune-accounting", replacing the inference an earlier cut
    /// made from a before/after `total_rows` comparison taken once per
    /// call.
    ///
    /// **The bug this replaces.** A single call spanning both a prune and
    /// enough further content to regrow `total_rows` back past that same
    /// eviction, before the one before/after comparison ever happened,
    /// left the inferred count smaller than the real one - found reviewing
    /// pull request 133, confirmed unrelated to and predating it (`write`
    /// was byte-for-byte unchanged between `origin/main` and that task's
    /// first commit). Because [`Terminal::rows_scrolled_off`] accumulates
    /// rather than recomputes, each mis-count compounded onto the last,
    /// eventually making a `RowId` resolve to different content - the
    /// exact thing [`RowId`]'s own invariant forbids. This task closes
    /// that gap, not merely narrows it: the mechanism below never depends
    /// on observing the engine's state *during* one atomic operation, only
    /// on whether an anchored row is still there *after* it, with the
    /// epoch-ending fallback below as the answer either way - so even one
    /// VT operation whose own numeric parameter is enormous (Insert Lines
    /// or Scroll Up with a huge repeat count) completing atomically and
    /// evicting more than one page at once needs no special case.
    ///
    /// **The mechanism: measure the prune, don't infer it.** Pruning only
    /// ever removes rows from the oldest end, so the drop in the position
    /// of a row anchored at the primary screen's own current bottom - the
    /// live screen's own newest content, the same row [`Terminal::
    /// top_row`]'s own formula names - is exactly how many rows a piece
    /// pruned beneath it, whatever else that piece also wrote above or
    /// below it. [`Terminal::prune_anchor`] carries that anchor;
    /// [`Terminal::reanchor`] moves it onto the current bottom before a
    /// piece, and [`Terminal::reconcile_prune`] reads it back after and
    /// folds the drop in. One anchor and two reads per piece, not per
    /// byte - a 64 KiB pty read (`crates/server/src/pane.rs`'s own
    /// `spawn_relay`) forwarded one byte at a time would put roughly
    /// 130,000 foreign calls on the output hot path, the same path `cat`
    /// of a large file runs through; that approach was drafted, then
    /// rejected for exactly this cost, and is kept only as a test-only
    /// differential oracle, never called from here.
    ///
    /// **The split bound: keeping the anchor itself safe to rely on.** A
    /// piece that writes more new rows than the pane currently keeps can
    /// prune the anchor itself away before the piece finishes, since
    /// pruning removes the oldest rows first and the anchor sits at the
    /// *newest* position before the piece - so [`Terminal::write`] never
    /// feeds the engine more than [`Terminal::split_bound`] bytes in one
    /// piece (a piece can add at most one new row per byte of ordinary
    /// input, the same upper bound the rejected byte-by-byte draft already
    /// established - kept here only to bound growth, not to decide
    /// granularity).
    ///
    /// **When the anchor is gone anyway: end the epoch, never guess.**
    /// Whether the split bound was exceeded or for any other reason, this
    /// does not try to recover an exact count by any other means - see
    /// [`Terminal::reconcile_prune`].
    pub fn write(&mut self, bytes: &[u8]) {
        self.feed(bytes, None);
    }

    /// [`Terminal::write`] with a group source: it is asked at the moment a push or a set of
    /// the keyboard protocol is applied, and what it answers is who asked
    /// (`press-shift-return-and-other-exact-keys` R9). It is not asked otherwise.
    pub fn write_from(&mut self, bytes: &[u8], groups: impl Fn() -> Option<Groups>) {
        self.has_group_source = true;
        self.feed(bytes, Some(&groups));
    }

    fn feed(&mut self, bytes: &[u8], groups: Option<&dyn Fn() -> Option<Groups>>) {
        let piece_len = self.split_bound().max(1);
        for mut chunk in bytes.chunks(piece_len) {
            while !chunk.is_empty() {
                self.hold.borrow_mut().blink = self.blink_request.current();
                // A piece ends where a keyboard request or question does, so that it is
                // applied or answered on the screen that is up at that byte, after what the
                // marks before it say.
                let (length, request) = self.blink_request.observe_until_request(chunk);
                let (piece, rest) = chunk.split_at(length);
                self.write_piece(piece);
                if let Some(request) = request {
                    self.apply_keyboard_request(request, groups);
                }
                chunk = rest;
            }
        }
    }

    fn apply_keyboard_request(
        &mut self,
        request: Request,
        groups: Option<&dyn Fn() -> Option<Groups>>,
    ) {
        let alternate = self.alternate_screen().unwrap_or(false);
        let front = match request {
            Request::Push(_) | Request::Set { .. } => groups.and_then(|groups| {
                self.groups = groups();
                self.groups.map(|groups| groups.front)
            }),
            Request::Pop(_) | Request::Query | Request::Reset => None,
        };
        self.keyboard.apply(request, alternate, front);
    }

    /// Takes the group in front and the pane's own, as they are now; `None` when they cannot
    /// be read.
    pub fn set_groups(&mut self, groups: Option<Groups>) {
        self.groups = groups;
    }

    /// The groups that have asked for something of the keyboard protocol that is still kept.
    #[must_use]
    pub fn noted_groups(&self) -> Vec<i32> {
        self.keyboard.groups()
    }

    /// Forgets what `gone`, groups with no process left, asked of the keyboard protocol.
    pub fn drop_groups(&mut self, gone: &[i32]) {
        self.keyboard.drop_groups(gone);
    }

    /// Whether the keyboard protocol is in force: the program in front has asked for level 1
    /// on the screen that is up.
    #[must_use]
    pub fn disambiguates_keys(&self) -> bool {
        let front = self.groups.map(|groups| groups.front);
        (front.is_some() || !self.has_group_source)
            && self
                .keyboard
                .in_force(self.alternate_screen().unwrap_or(false), front)
    }

    /// The largest number of bytes [`Terminal::write`] ever feeds the
    /// engine in one piece - the split bound [`Terminal::write`]'s own doc
    /// names, chosen so a piece can never add enough new rows to prune
    /// [`Terminal::prune_anchor`] out from under itself before that same
    /// piece's own [`Terminal::reconcile_prune`] reads it back.
    ///
    /// `scrollback_limit` (the pane's own R15 limit) plus the active viewport's own height
    /// (`rows()`, which pruning never touches) is a row count the pane is sure to hold once it
    /// is full, and a piece can add at most one new row per byte of ordinary input. Half of that
    /// sum leaves the anchor well short of being pruned: the pane keeps at least its limit of
    /// history however it prunes ([`engine_line_limit`]). The sum itself is not a safe bound,
    /// found by test, not assumed.
    ///
    /// The bound is a throughput optimisation, not a correctness guarantee on its own: the
    /// epoch-ending fallback ([`Terminal::reconcile_prune`]) is what keeps every case correct.
    ///
    /// Best effort like the rest of this bookkeeping: an engine error
    /// reading the height reads as `0` for that term, never as a
    /// reason to fail - the caller's own `.max(1)` keeps a zero-sized
    /// chunk from panicking `[T]::chunks`, at the cost of feeding the
    /// engine one byte at a time only in that otherwise-unreachable
    /// condition.
    fn split_bound(&self) -> usize {
        let rows = self.engine.rows().map(usize::from).unwrap_or(0);
        (self.scrollback_limit + rows) / 2
    }

    /// Feeds one piece - at most [`Terminal::split_bound`] bytes - through
    /// the engine, then measures exactly how many rows it pruned
    /// ([`Terminal::write`]'s own doc has the full mechanism).
    ///
    /// [`Terminal::reanchor`] runs first, before the piece, when the
    /// primary screen is addressable right now: `Point::Screen` always
    /// resolves against whichever screen is currently active, so there is
    /// no primary row to anchor while the alternate screen is.
    ///
    /// **When the alternate screen is active and an anchor is already in
    /// place** (set before this excursion began, never touched since -
    /// [`Terminal::prune_anchor`]'s own doc on how that happens), nothing
    /// special is needed: the anchor stays bound to the primary screen's
    /// own page list regardless of which screen is current, so even a
    /// piece that leaves the alternate screen and writes primary content
    /// in the same call is still measured exactly against it, by
    /// [`Terminal::reconcile_prune`] alone, afterward.
    ///
    /// **When the alternate screen is active and there is no anchor at
    /// all** - the anchor is *owed* ([`Terminal::prune_anchor`]'s own
    /// doc) - a piece that leaves the alternate screen partway through
    /// and writes real primary content afterward, all in the same call,
    /// cannot be measured by an anchor placed only before or only after
    /// the whole piece (pull request 135's own round-1 review finding
    /// against this task's first cut: `reconcile_prune` finding no
    /// anchor and assuming nothing could have moved is wrong exactly
    /// here, since something *did* move, after the piece's own excursion
    /// ended, and nothing was watching).
    ///
    /// **Settling this precisely costs a byte-at-a-time feed, which this
    /// task's own standing limit forbids on the hot path - found by
    /// round-2 review against this fix's own first cut, which called
    /// precise settling on every owed piece, unbounded for as long as the
    /// alternate screen stayed active**: measured at 18.7x-25.3x slower
    /// feeding ~10 MB of ordinary alternate-screen redraw (htop, vim,
    /// less - cursor addressing and text, never leaving) once an anchor
    /// is owed, against the same output with nothing owed - the task's
    /// own rejected byte-by-byte draft, reinstated exactly, for as long as
    /// a full-screen program keeps running after a resize, which is the
    /// *ordinary* outcome of the very excursion-plus-resize scenario this
    /// fix exists for, not an edge case. So precise settling is never
    /// called unconditionally while owed: [`Terminal::
    /// might_leave_the_alternate_screen`] decides, on this piece alone,
    /// whether it is worth the cost; when it is not, this piece is fed in
    /// one `vt_write` call, exactly like the "already anchored" arm below,
    /// and [`Terminal::reconcile_prune`]'s own existing `None`-branch
    /// check (unchanged since round 1) is what catches it if the scan was
    /// wrong to say so.
    fn write_piece(&mut self, bytes: &[u8]) {
        if !self.alternate_screen().unwrap_or(false) {
            self.reanchor();
            self.engine.vt_write(bytes);
        } else if self.prune_anchor.is_none() && Self::might_leave_the_alternate_screen(bytes) {
            self.feed_settling_an_owed_anchor_if_the_alternate_screen_is_left(bytes);
        } else {
            self.engine.vt_write(bytes);
        }

        self.drain_events();
        self.note_focus_reporting();
        self.reconcile_prune();
        self.track_oldest_row();
    }

    /// Says whether the pane has the keyboard. A program with focus reporting (mode 1004) on is
    /// owed a report when this changes (`trust-full-screen-programs` R11).
    pub fn set_keyboard(&mut self, has: bool) {
        if self.has_keyboard != Some(has) {
            self.has_keyboard = Some(has);
            if self.focus_reporting {
                self.report_focus();
            }
        }
    }

    /// Says what a program asking for the text or ground colour (OSC 10 and 11) is told
    /// (`trust-full-screen-programs` R14). The engine answers only for colours it has, so they
    /// are also its defaults, which no row sent to a client carries.
    pub fn set_theme_colours(&mut self, colours: ThemeColours) {
        let engine = |rgb: Rgb| {
            Some(EngineRgb {
                r: rgb.r,
                g: rgb.g,
                b: rgb.b,
            })
        };
        // On an error nothing is answered, which R15 allows.
        if self
            .engine
            .set_default_fg_color(engine(colours.text))
            .and_then(|engine_| engine_.set_default_bg_color(engine(colours.background)))
            .is_ok()
        {
            self.theme_colours = Some(colours);
        }
    }

    /// Looks at mode 1004 after a piece was written: a program that has just turned it on is
    /// told where it stands (R12).
    fn note_focus_reporting(&mut self) {
        let on = self.engine.mode(EngineMode::FOCUS_EVENT).unwrap_or(false);
        if on && !self.focus_reporting {
            self.report_focus();
        }
        self.focus_reporting = on;
    }

    /// Owes the program a report of the keyboard as it stands, if anyone has said how it does.
    fn report_focus(&mut self) {
        match self.has_keyboard {
            Some(true) => self.replies.extend_from_slice(b"\x1b[I"),
            Some(false) => self.replies.extend_from_slice(b"\x1b[O"),
            None => {}
        }
    }

    /// A precision optimisation, never a correctness mechanism on its
    /// own: a plain substring search (no parser, no VT state of its own)
    /// over this one piece for a DEC private mode that leaves the
    /// alternate screen - `1049` (save cursor and switch, `CSI ? 1049
    /// l`), `1047` (switch without saving, `CSI ? 1047 l`), or the bare
    /// `47` (`CSI ? 47 l`). Deliberately **not** `l` alone - it appears
    /// in nearly every redraw on its own (`CSI ?25l` hides the cursor)
    /// and would match almost every piece, defeating the whole point of
    /// scanning first.
    ///
    /// Anchored on `?`, found by measuring, not assumed: every one of
    /// these three is a DEC *private* mode, which the protocol always
    /// writes as `CSI ? <digits> <h|l>` - `?` is always there - so
    /// searching for `?` first, then checking only what follows each one
    /// found, correctly finds the same substrings a plain, unanchored
    /// search would, while touching far less of the piece.
    ///
    /// **Found by measuring, through three attempts, not assumed to be
    /// cheap just because the needles are short**: a plain `[T]::windows`
    /// comparison, scanning for the three needles independently (three
    /// full passes with no anchor), costs about as much as the `vt_write`
    /// this optimisation is meant to be cheap next to, on a realistic 10
    /// MB of alternate-screen redraw. Anchoring on `?` with the same
    /// per-byte loop (`[u8]::iter().position`) cuts that by less than
    /// half - not enough - because ordinary cursor-addressed redraw
    /// already puts a `?` in most pieces (`CSI ?25l`/`?25h`, cursor
    /// visibility, on every redraw), so almost every piece still pays
    /// the full scan. Anchoring on the digits' own first byte (`1`)
    /// measured *worse* than no anchor at all, for the same shape of
    /// reason: ordinary cursor addressing (`CSI <row>;<col>H`) already
    /// puts a literal `1` in most pieces (column 1 alone guarantees
    /// one). What actually closes the gap is not a better byte to
    /// anchor on, but a faster way to find it:
    /// [`crate::byte_scan::find_byte`] finds `?` eight bytes at a time
    /// (a SWAR - "SIMD within a
    /// register" - byte search, classic, safe, and dependency-free: no
    /// `unsafe` block, which this crate forbids outright, and no new
    /// crate, which this task's own standing limit already forbids for
    /// the property tests' randomness and is held to here too) rather
    /// than one byte at a time - measured directly, over six times
    /// faster than the single-byte loop on the same input, and the
    /// difference that actually brings this under budget.
    ///
    /// A `false` here only ever means "not worth the byte-at-a-time cost
    /// for this piece" - [`Terminal::reconcile_prune`]'s own existing
    /// `None`-branch check still runs afterward regardless, so a form
    /// this scan does not know is not missed silently, only less
    /// precisely measured: a full reset (`ESC c`), which also returns to
    /// the primary screen but carries none of these digits or a `?` at
    /// all; a leave sequence split across this piece and the next, so
    /// this piece's own bytes alone never contain the whole substring;
    /// the mode named as a later parameter of a combined private-mode
    /// sequence (`CSI ?25;1049l`, cursor-visibility and the alternate
    /// screen in one sequence) - the digits do not immediately follow
    /// the `?` there, only a later `;`, so this scan does not match it
    /// even though it is whole within one piece; any other private mode
    /// this task did not name. Every one of those is caught by the
    /// fallback instead, ending the epoch rather than guessing - the
    /// acceptable trade this task's own plan already names for exactly
    /// this shape of gap, confirmed by test below. A
    /// `true` here can also be wrong the other way (a program's own
    /// primary-screen output happening to contain a `?` followed by
    /// these literal digits, or entering the alternate screen again
    /// while already on it) - that only costs one piece's own
    /// byte-at-a-time feed, never more, and never a wrong answer either
    /// way.
    fn might_leave_the_alternate_screen(bytes: &[u8]) -> bool {
        let mut start = 0;
        while let Some(relative) = find_byte(&bytes[start..], b'?') {
            let pos = start + relative;
            let after = &bytes[pos + 1..];
            if after.starts_with(b"1049") || after.starts_with(b"1047") || after.starts_with(b"47")
            {
                return true;
            }
            start = pos + 1;
        }
        false
    }

    /// Feeds `bytes` one byte at a time, only because [`Terminal::
    /// write_piece`] found the alternate screen active with no anchor in
    /// place before this piece started, *and* judged this one piece
    /// worth the cost ([`Terminal::might_leave_the_alternate_screen`]'s
    /// own doc has the full reasoning for both): a `Point::Screen` anchor
    /// cannot be placed on the primary screen while the alternate one is,
    /// so the only way to protect whatever primary content this piece
    /// might also carry, if it leaves the alternate screen partway
    /// through, is to notice the instant it does and anchor right then -
    /// before any more of this piece's own bytes reach the primary
    /// screen, not after.
    fn feed_settling_an_owed_anchor_if_the_alternate_screen_is_left(&mut self, bytes: &[u8]) {
        let mut consumed = bytes.len();
        for (i, &byte) in bytes.iter().enumerate() {
            let one_byte = std::slice::from_ref(&byte);
            self.engine.vt_write(one_byte);
            if !self.alternate_screen().unwrap_or(false) {
                consumed = i + 1;
                break;
            }
        }

        if self.alternate_screen().unwrap_or(false) {
            // Every byte in this piece, and the alternate screen never
            // became inactive - nothing primary-side could have happened
            // at all, the same reasoning `write_piece`'s own doc already
            // gives for the "already anchored" case.
            return;
        }

        // Left the alternate screen partway through (or exactly at the
        // end of) this piece - anchor now, before feeding whatever bytes
        // are left, so the remainder is measured exactly like any
        // ordinary piece.
        self.reanchor();
        let remaining = &bytes[consumed..];
        if !remaining.is_empty() {
            self.engine.vt_write(remaining);
        }
    }

    /// Moves [`Terminal::prune_anchor`] onto the primary screen's own
    /// current bottom-most row - position `total - 1`, absolute identity
    /// `rows_scrolled_off + (total - 1)`, the same row [`Terminal::
    /// top_row`]'s own formula already names as the live screen's own
    /// newest content - right before a piece is fed, so the anchor starts
    /// each piece as far as possible from the pruning frontier the split
    /// bound protects against.
    ///
    /// Only called from [`Terminal::write_piece`] when the primary screen
    /// is addressable. Reuses one `TrackedGridRef` across pieces via its
    /// own [`TrackedGridRef::set`] rather than creating and dropping a
    /// fresh one every piece - `screen.rs`'s own doc suggests sparing use
    /// for a long-lived anchor, which a fresh one every piece is not, but
    /// reusing one this short-lived costs less than repeatedly allocating
    /// and freeing, confirmed by this task's own throughput measurement
    /// (reported on this task's own pull request).
    ///
    /// Best effort, the same spirit the rest of this bookkeeping already
    /// has: an engine error reading `total_rows` or moving the anchor
    /// leaves [`Terminal::prune_anchor`] exactly as it was, to be retried
    /// on the next piece.
    fn reanchor(&mut self) {
        let Ok(total) = self.engine.total_rows() else {
            return;
        };
        let total = total as u64;
        let bottom = total.saturating_sub(1);
        let point = Point::Screen(PointCoordinate {
            x: 0,
            y: u32::try_from(bottom).unwrap_or(u32::MAX),
        });
        let floor = self.rows_scrolled_off + bottom;

        match &mut self.prune_anchor {
            Some(existing) => {
                if existing.anchor.set(&mut self.engine, point).is_ok() {
                    existing.floor = floor;
                }
            }
            None => {
                if let Ok(anchor) = self.engine.track_grid_ref(point) {
                    self.prune_anchor = Some(PruneAnchor { anchor, floor });
                }
            }
        }
    }

    /// Reads [`Terminal::prune_anchor`] back after a piece and folds
    /// exactly how many rows moved out from under it into [`Terminal::
    /// rows_scrolled_off`] - regardless of whatever else the same piece
    /// also wrote above or below it ([`Terminal::write`]'s own doc).
    ///
    /// `Ok(Some(coord))`: the anchored row survived, at `coord.y` - which,
    /// by the same addressing [`Terminal::page`]/[`Terminal::top_row`]
    /// already rely on, means `floor - coord.y` rows were pruned beneath
    /// it during this piece. A result *less* than [`Terminal::
    /// rows_scrolled_off`]'s own current value is a contradiction, not a
    /// real count - pruning only ever removes rows from the oldest end,
    /// so the floor can never retreat; this task's own reading found one
    /// way it still could, on paper, for the anchored row's own *position*
    /// to move the other way (Insert Lines or Scroll Up inside a scroll
    /// region that straddles the anchor) - so this is treated exactly like
    /// losing the anchor outright, below, never averaged or clamped.
    ///
    /// `Ok(None)` or an engine error reading the position: the anchored
    /// row no longer has a meaningful value, or this method cannot prove
    /// it does - either way, [`Terminal::end_epoch_losing_the_anchor`]
    /// ends the epoch rather than guessing.
    ///
    /// Runs unconditionally, even on a piece that skipped [`Terminal::
    /// reanchor`] because the alternate screen was active at its start
    /// ([`Terminal::write_piece`]'s own doc).
    ///
    /// **When [`Terminal::prune_anchor`] is `None`**, found by review
    /// against this task's own first cut to need its own care, not a
    /// blanket "nothing could have moved": that reasoning is only sound
    /// while the primary screen stays unaddressable, so this checks
    /// [`Terminal::alternate_screen`] itself. By the time this runs,
    /// every legitimate way the field reaches `None` with the primary
    /// screen addressable right now has already been settled exactly,
    /// upstream, never left for this method to paper over: a
    /// column-count-changing [`Terminal::resize`] that clears it also
    /// retires the epoch it belonged to, so nothing from before is still
    /// live to protect; an owed anchor (`Terminal::prune_anchor`'s own
    /// doc - a row-count-only `resize` or an ordinary piece that cleared
    /// it while the alternate screen was active) is settled by
    /// [`Terminal::write_piece`] itself the instant the primary screen
    /// becomes addressable again, never deferred to here. What is left
    /// for this method to catch is only a genuine engine error - from
    /// [`Terminal::reanchor`] failing to create or move the anchor even
    /// though it tried, or from [`Terminal::
    /// feed_settling_an_owed_anchor_if_the_alternate_screen_is_left`]'s
    /// own call to it - which this cannot tell apart from "something
    /// moved and nothing was watching" either: never guess, end the
    /// epoch exactly like losing the anchor outright, below.
    fn reconcile_prune(&mut self) {
        let Some(PruneAnchor { anchor, floor }) = &self.prune_anchor else {
            if !self.alternate_screen().unwrap_or(false) {
                self.end_epoch_losing_the_anchor();
            }
            return;
        };
        let floor = *floor;

        match anchor.point(PointSpace::Screen) {
            Ok(Some(coord)) => {
                let measured = floor.saturating_sub(u64::from(coord.y));
                if measured < self.rows_scrolled_off {
                    self.end_epoch_losing_the_anchor();
                } else {
                    self.rows_scrolled_off = measured;
                }
            }
            Ok(None) | Err(_) => self.end_epoch_losing_the_anchor(),
        }
    }

    /// Whether [`Terminal::oldest_anchor`] still follows the oldest row.
    fn follows_oldest_row(&self) -> bool {
        self.oldest_anchor.as_ref().is_some_and(
            |anchor| matches!(anchor.point(PointSpace::Screen), Ok(Some(coord)) if coord.y == 0),
        )
    }

    /// Puts [`Terminal::oldest_anchor`] back on the oldest row, if the primary screen is up and
    /// it is not there. On an engine error it stays off it, which the next change of height
    /// takes for dropped rows.
    fn track_oldest_row(&mut self) {
        if self.alternate_screen().unwrap_or(true) || self.follows_oldest_row() {
            return;
        }
        let top = Point::Screen(PointCoordinate { x: 0, y: 0 });
        match &mut self.oldest_anchor {
            Some(anchor) => {
                let _ = anchor.set(&mut self.engine, top);
            }
            None => self.oldest_anchor = self.engine.track_grid_ref(top).ok(),
        }
    }

    /// Ends the current identity epoch exactly the way a column-count-
    /// changing [`Terminal::resize`] already does: every [`RowId`] issued
    /// before this point is retired, never remapped, because how many rows
    /// were dropped is not known: [`Terminal::reconcile_prune`]'s anchor is
    /// gone, or reports a position this task's own reasoning says is
    /// impossible, or [`Terminal::resize`] lost the oldest row.
    /// This drops the client's held scrollback rather than risking a wrong
    /// one - the safe floor this mechanism relies on, not a last resort to
    /// avoid.
    ///
    /// Best effort for the fresh floor itself, the same as every other
    /// `total_rows` read in this file: an engine error here leaves
    /// [`Terminal::rows_scrolled_off`] exactly as it was, already safely
    /// retired by the epoch bump regardless of what value it holds, since
    /// [`Terminal::page`]'s own foreign-epoch rule answers every
    /// pre-epoch id as gone without ever consulting it.
    fn end_epoch_losing_the_anchor(&mut self) {
        self.epoch += 1;
        if let Ok(total) = self.engine.total_rows() {
            self.rows_scrolled_off = total as u64;
        }
        self.prune_anchor = None;
    }

    /// Drains whatever `ghostty_vt::Terminal::events` is holding into this
    /// terminal's own state.
    ///
    /// `events` never drains itself, and more than [`Terminal::write`]
    /// can push onto it - [`Terminal::resize`] does too, when mode 2048
    /// (in-band size reports) is on - so every engine call that can queue
    /// an event calls this afterwards, rather than leaving it to whichever
    /// `write` happens to come next.
    fn drain_events(&mut self) {
        let events: Vec<Event> = self.engine.events().collect();
        for event in events {
            match event {
                Event::TitleChanged(title) => {
                    self.title = title;
                    self.reported.title = true;
                }
                Event::PwdChanged(pwd) => {
                    if let Some(cwd) = parse_pwd(&pwd) {
                        self.cwd = Some(cwd);
                        self.reported.cwd = true;
                    }
                }
                Event::SemanticPrompt(prompt) => {
                    if let Some(mark) = command_mark_from(prompt) {
                        // The shell is back: what is noted against its own group was written
                        // by a program that had left the front before it was read.
                        if let (CommandMark::Ended { .. }, Some(groups)) = (mark, self.groups) {
                            self.keyboard.drop_groups(&[groups.own]);
                        }
                        self.command_marks.push(mark);
                    }
                }
                Event::PtyWrite(reply) => {
                    if reply.starts_with(b"\x1b]") {
                        if let Some(colours) = self.theme_colours {
                            push_colour_replies(&mut self.replies, &reply, colours);
                        }
                    } else if reply.starts_with(b"\x1b[?") && reply.ends_with(b"u") {
                        // Level 1 is all steg has, whatever was asked for, and only while
                        // the program that asked is in front.
                        let answer: &[u8] = if self.disambiguates_keys() {
                            b"\x1b[?1u"
                        } else {
                            b"\x1b[?0u"
                        };
                        self.replies.extend_from_slice(answer);
                    } else if is_reply_to_pass_on(&reply) {
                        self.replies.extend_from_slice(&reply);
                    }
                }
                Event::ClipboardWrite(write) => {
                    if let Some(text) = CopiedText::of(write) {
                        self.copy = Some(text);
                    }
                }
                Event::Bell
                | Event::DesktopNotification { .. }
                | Event::ProgressReport { .. }
                | Event::RenderHold(_) => {}
            }
        }
    }

    /// Reads the current screen: every row as attribute runs, and the
    /// cursor (AC #1, AC #3; decision-2 section 3).
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report its state.
    pub fn screen(&mut self) -> Result<Screen, Error> {
        if self.holding() {
            let hold = Rc::clone(&self.hold);
            let hold = hold.borrow();
            if let Some(frame) = &hold.frame {
                return self.held_screen(frame);
            }
        }
        let mut render = self.render.borrow_mut();
        let snapshot = render.update(&self.engine).map_err(Error::Engine)?;
        let palettes = Palettes::of(&self.engine)?;
        let rows = all_rows(&snapshot, &palettes)?;
        let cursor = read_cursor(&snapshot, self.blink_request.current())?;
        let size = self.current_size()?;
        drop(render);
        let mouse = self.mouse_mode()?;
        let bracketed_paste = self.bracketed_paste()?;
        let application_cursor_keys = self.application_cursor_keys()?;
        let disambiguate_keys = self.disambiguates_keys();
        let alternate_screen = self.alternate_screen()?;
        let top_row = self.top_row()?;
        let oldest_row = self.oldest_row();
        let wraps = wrap::screen_wraps(&self.engine)?;
        Ok(Screen {
            rows,
            wraps,
            cursor,
            size,
            mouse,
            bracketed_paste,
            application_cursor_keys,
            disambiguate_keys,
            alternate_screen,
            top_row,
            oldest_row,
        })
    }

    /// Whether the program holds synchronised output on.
    fn holding(&self) -> bool {
        self.engine.mode(EngineMode::SYNC_OUTPUT).unwrap_or(false)
    }

    /// The number of the frame being held back, while the program holds synchronised output
    /// (mode 2026) on: one higher for each hold, so that a caller timing one out can tell it
    /// from the next.
    #[must_use]
    pub fn held_frame(&self) -> Option<u64> {
        self.holding().then(|| self.hold.borrow().began)
    }

    /// Ends the hold, if one is on, by turning synchronised output off: what the program has
    /// written is shown from now on. The kernel has no clock (R110), so the caller decides
    /// when a program has held a frame too long.
    pub fn end_hold(&mut self) {
        // The engine refuses only a mode it does not have.
        let _ = self.engine.set_mode(EngineMode::SYNC_OUTPUT, false);
        self.hold.borrow_mut().frame = None;
    }

    /// The screen as it was when the hold began.
    fn held_screen(&self, frame: &HeldFrame) -> Result<Screen, Error> {
        let mut render = self.render.borrow_mut();
        let snapshot = render.held();
        Ok(Screen {
            rows: all_rows(&snapshot, &frame.palettes)?,
            wraps: frame.wraps.clone(),
            cursor: read_cursor(&snapshot, frame.blink)?,
            size: Size::new(
                snapshot.cols().map_err(Error::Engine)?,
                snapshot.rows().map_err(Error::Engine)?,
            ),
            mouse: frame.mouse,
            bracketed_paste: frame.bracketed_paste,
            application_cursor_keys: frame.application_cursor_keys,
            // Not held: it says who is in front now, which a key typed now goes to.
            disambiguate_keys: self.disambiguates_keys(),
            alternate_screen: frame.alternate_screen,
            top_row: self.held_top_row(frame)?,
            oldest_row: self.oldest_row(),
        })
    }

    /// The identity now of the held frame's top row: the oldest row kept, if it has been
    /// pruned since, or if the frame is of the alternate screen.
    fn held_top_row(&self, frame: &HeldFrame) -> Result<RowId, Error> {
        let at = match &frame.top {
            Some(top) => top.point(PointSpace::Screen).map_err(Error::Engine)?,
            None => None,
        };
        Ok(at.map_or_else(
            || self.oldest_row(),
            |at| RowId {
                epoch: self.epoch,
                offset: self.rows_scrolled_off + u64::from(at.y),
            },
        ))
    }

    /// [`Terminal::changes_since`] while a frame is held: the whole of it for a caller who
    /// does not have it, or was told otherwise whether the keyboard protocol is in force, and
    /// nothing for one who does.
    fn held_changes(
        &mut self,
        frame: &HeldFrame,
        began: u64,
        is_current: bool,
    ) -> Result<ScreenUpdate, Error> {
        // The keyboard protocol is not held with the frame: a key typed now goes to whoever
        // is in front now, so a change in it is sent during the hold.
        let disambiguate_keys = self.disambiguates_keys();
        if is_current
            && self.reported_hold == began
            && self
                .last_reported
                .is_some_and(|told| told.disambiguate_keys == disambiguate_keys)
        {
            return Ok(ScreenUpdate::Unchanged);
        }
        let screen = self.held_screen(frame)?;
        self.seq += 1;
        self.reported_hold = began;
        self.last_wraps.clone_from(&screen.wraps);
        self.last_reported = Some(ReportedFacts {
            cursor: screen.cursor,
            mouse: screen.mouse,
            bracketed_paste: screen.bracketed_paste,
            application_cursor_keys: screen.application_cursor_keys,
            disambiguate_keys: screen.disambiguate_keys,
            alternate_screen: screen.alternate_screen,
        });
        Ok(ScreenUpdate::Full {
            screen,
            seq: self.seq,
        })
    }

    /// The terminal's current size, read fresh from the engine (TASK-1.114;
    /// decision-2 section 3, doc-14's size-on-the-wire requirement).
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report it.
    fn current_size(&self) -> Result<Size, Error> {
        Ok(Size::new(self.cols()?, self.rows()?))
    }

    /// The rows that changed since `seen`, the cursor and R4's four
    /// input-mode facts if only one or more of those changed (position,
    /// visibility or shape for the cursor - TASK-1.153; mouse mode,
    /// bracketed paste, application cursor keys or the alternate screen
    /// for the other four - R4, doc-16 R105: the engine's own dirty flag
    /// tracks cell content only, so any of these changing with no cell
    /// change is its own, separate case, a [`ScreenUpdate::Delta`] with
    /// no rows), or a whole screen when `seen` cannot be resumed from (AC
    /// #4, #5).
    ///
    /// `seen` is the `seq` a previous [`ScreenUpdate::Delta`] or
    /// [`ScreenUpdate::Full`] carried; `None` for a caller that has never
    /// called this before. There is exactly one current point per
    /// terminal (this method owns the one [`RenderState`] this terminal
    /// has - proved by test that a second, independent render state does
    /// not see what changed for *it*, only what the first one has not
    /// already consumed), so every caller but the single most recently
    /// served one has a `seen` that is not exactly that point, and is
    /// answered with the whole screen rather than a guess at what it is
    /// missing. That is decision-2 section 6's back-pressure rule ("a
    /// client that falls behind gets one fresh screen-sized snapshot"),
    /// extended here to "or was never caught up to begin with."
    ///
    /// Calling this twice with nothing written in between returns
    /// [`ScreenUpdate::Unchanged`] the second time: the first call already
    /// consumed whatever the engine had marked dirty, and already told
    /// this terminal's own `last_reported` what it just reported, so a
    /// cursor that has not moved, and none of R4's four mode facts that
    /// have not flipped, since does not look like a fresh change either.
    /// Several callers sharing one terminal must
    /// not each call this expecting their own independent view -
    /// TASK-1.47 is where several attachments to one pane are built, and
    /// its job is to call this once per tick and fan the one result out,
    /// each attachment tracking its own delivery progress on top; nothing
    /// here assumes there is only ever one caller, only that calling this
    /// is itself the single point of truth for "what has this terminal
    /// not yet reported" - cursor included.
    ///
    /// While the program holds synchronised output on, this and [`Terminal::screen`] give
    /// the screen as it was when the hold began: a [`ScreenUpdate::Full`] of it for each new
    /// hold, for a caller who is not current, and when whether the keyboard protocol is in
    /// force has changed, and [`ScreenUpdate::Unchanged`] otherwise.
    /// What was dirty stays dirty, so the first report after the hold covers all of it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report its state.
    pub fn changes_since(&mut self, seen: Option<u64>) -> Result<ScreenUpdate, Error> {
        // `seq` starts at 0, which this method never hands out (the first
        // response bumps it to at least 1), so a caller claiming 0 is
        // never "current" - same as a caller with no point at all.
        let is_current = self.seq != 0 && seen == Some(self.seq);

        if self.holding() {
            let hold = Rc::clone(&self.hold);
            let hold = hold.borrow();
            if let Some(frame) = &hold.frame {
                return self.held_changes(frame, hold.began, is_current);
            }
        }

        let render = Rc::clone(&self.render);
        let mut render = render.borrow_mut();
        let snapshot = render.update(&self.engine).map_err(Error::Engine)?;
        let dirty = snapshot.dirty().map_err(Error::Engine)?;
        let palettes = Palettes::of(&self.engine)?;
        let cursor = read_cursor(&snapshot, self.blink_request.current())?;
        // `snapshot` is used again below (`dirty_rows`/`all_rows`, in
        // whichever arm of the match on `dirty` runs), so its borrow of
        // `self.render` is still live here - these four reads go through
        // the free `..._of` functions on `&self.engine` directly, a
        // disjoint field, rather than through the ordinary `&self`
        // accessors beside `alternate_screen`, which would borrow the
        // whole `Terminal` and conflict with that still-live loan.
        let mouse = mouse_mode_of(&self.engine)?;
        let bracketed_paste = bracketed_paste_of(&self.engine)?;
        let application_cursor_keys = application_cursor_keys_of(&self.engine)?;
        let disambiguate_keys = self.disambiguates_keys();
        let alternate_screen = alternate_screen_of(&self.engine)?;
        let top_row = top_row_of(&self.engine, self.epoch, self.rows_scrolled_off)?;
        let oldest_row = oldest_row_of(self.epoch, self.rows_scrolled_off);
        let wraps = wrap::screen_wraps(&self.engine)?;
        let facts = ReportedFacts {
            cursor,
            mouse,
            bracketed_paste,
            application_cursor_keys,
            disambiguate_keys,
            alternate_screen,
        };

        let outcome = if is_current {
            match dirty {
                // TASK-1.153, extended by this task to R4's four mode
                // facts: the engine's own dirty flag tracks cell content
                // only, never the cursor or any of these (confirmed by
                // test: a pure cursor move, DECTCEM, DECSCUSR, DECCKM,
                // bracketed paste and an SGR-mouse/tracking-level change
                // all leave this `Clean`) - so any of them changing since
                // the last report is its own, separate reason to answer
                // with something, even when no cell did.
                Dirty::Clean if Some(facts) != self.last_reported || wraps != self.last_wraps => {
                    Some(Outcome::Delta(Vec::new()))
                }
                Dirty::Clean => None,
                Dirty::Partial => Some(Outcome::Delta(dirty_rows(&snapshot, &palettes)?)),
                Dirty::Full => Some(Outcome::Full(all_rows(&snapshot, &palettes)?)),
            }
        } else {
            Some(Outcome::Full(all_rows(&snapshot, &palettes)?))
        };

        // Every path that is about to report anything (both `Delta` arms
        // and both `Full` arms - the ordinary current-and-dirty one and
        // the stale/foreign-caller one) reports this call's own `facts`,
        // so this is where "what we last told someone about" is updated
        // too - keeping the `seq != 0` implies `last_reported.is_some()`
        // invariant (the field's own doc) regardless of which of the
        // four reporting arms actually ran.
        if outcome.is_some() {
            self.last_reported = Some(facts);
            self.last_wraps.clone_from(&wraps);
        }

        snapshot.clean().map_err(Error::Engine)?;

        Ok(match outcome {
            None => ScreenUpdate::Unchanged,
            Some(Outcome::Delta(rows)) => {
                self.seq += 1;
                ScreenUpdate::Delta {
                    rows,
                    wraps,
                    cursor,
                    mouse,
                    bracketed_paste,
                    application_cursor_keys,
                    disambiguate_keys,
                    alternate_screen,
                    top_row,
                    oldest_row,
                    seq: self.seq,
                }
            }
            Some(Outcome::Full(rows)) => {
                self.seq += 1;
                ScreenUpdate::Full {
                    screen: Screen {
                        rows,
                        wraps,
                        cursor,
                        size: self.current_size()?,
                        mouse,
                        bracketed_paste,
                        application_cursor_keys,
                        disambiguate_keys,
                        alternate_screen,
                        top_row,
                        oldest_row,
                    },
                    seq: self.seq,
                }
            }
        })
    }

    /// The real number of scrollback rows this terminal is holding (AC
    /// #1): never the configured limit. The engine prunes a whole page at a
    /// time, so once the limit has been printed this is at least the limit and
    /// at most one page over it, where one page can hold many times a small
    /// limit's own rows.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report it.
    pub fn scrollback_rows_kept(&self) -> Result<usize, Error> {
        self.engine.scrollback_rows().map_err(Error::Engine)
    }

    /// The absolute identity of the oldest row this terminal still
    /// retains in the current epoch - the smallest id
    /// [`Terminal::page`] will answer for, and so the way a caller
    /// bootstraps into absolute addressing without already knowing a
    /// valid id (not named explicitly in this task's plan, found to be
    /// missing once `page` had to be called from anywhere other than an
    /// id `page` itself had already handed back).
    ///
    /// While the alternate screen is active, this keeps naming the
    /// primary screen's own real floor, frozen at whatever it was the
    /// instant the excursion began, **as long as no column-count-changing
    /// resize ends the epoch meanwhile** (`Terminal::write`'s own doc
    /// says why the freeze itself is correct). A resize ends the epoch
    /// exactly as it would at any other time, even while the alternate
    /// screen is active (`Terminal::resize`'s own doc) - this method
    /// then reports the *new* epoch's own floor instead of the one it
    /// held before the excursion: the epoch rule, not the excursion,
    /// decides this, proved by `a_resize_during_the_excursion_still_
    /// holds_the_epoch_rule_with_nothing_reused` (this module's own
    /// test). Never the alternate screen's own content either way, which
    /// [`Terminal::page`] refuses to serve under any id while the
    /// alternate screen is active, for exactly this reason. [`Terminal::
    /// top_row`] is **not** frozen the same way during that window - see
    /// its own doc.
    #[must_use]
    pub fn oldest_row(&self) -> RowId {
        oldest_row_of(self.epoch, self.rows_scrolled_off)
    }

    /// The absolute identity of the row drawn as the live screen's own
    /// `rows[0]` (R4; "a-terminal-to-use-every-day/15-top-row-identity") -
    /// the wire-facing fact `steg_sdk::Screen::top_row`/`ScreenUpdate::
    /// Delta::top_row` carry. Together with [`Terminal::oldest_row`], the
    /// pair a client needs to page backward into scrollback without ever
    /// mistaking "truly exhausted" for "asked past the real floor" (see
    /// `steg_sdk::screen`'s own module doc, "Paging backward").
    ///
    /// Follows directly from how [`Terminal::page`] already addresses
    /// rows: position `p` in `0..total` (`self.engine.total_rows()`) maps
    /// to absolute offset `self.rows_scrolled_off + p`, and the live
    /// screen's own rows are exactly the last `visible` positions of that
    /// range (confirmed by the existing test `a_page_spanning_the_seam_
    /// between_scrollback_and_the_active_screen_reads_consecutive_rows_in_
    /// order`, which already asserts `page.rows[2 + i] == screen.rows[i]`
    /// for the active area's own rows) - so the top of the live screen
    /// sits at position `total - visible`, same epoch, same floor.
    ///
    /// **While the alternate screen is active, this does not describe
    /// `rows[0]` of anything, and does not stay at its own pre-excursion
    /// value either** (pull request 133's own second review, against this
    /// fix's first cut, which found exactly this stated wrongly in this
    /// method's own doc and the sdk's). `total` and `visible` above are
    /// read from the alternate screen, not the primary, and it never
    /// retains scrollback of its own (`Terminal::prune_anchor`'s
    /// own doc), so `total == visible` there always - landing this on
    /// [`Terminal::oldest_row`]'s own value for as long as the excursion
    /// stays within the epoch it began in, not on this method's own
    /// value from before it began. A caller must not read anything from
    /// this method during that window beyond "it reports whatever
    /// `oldest_row` does right now" (which `Screen::alternate_screen`/
    /// `ScreenUpdate::Delta::alternate_screen`, on the same report,
    /// already say is all it can mean then), and must not expect it to
    /// have held the value it had before.
    ///
    /// **The exception, found by the review's own third round against
    /// this correction's own first cut, which stated the spring-back
    /// below as an unqualified "exactly":** a column-count-changing
    /// resize ends the epoch exactly as it would at any other time, even
    /// while the alternate screen is active (`Terminal::resize`'s own
    /// doc) - this method then reports the *new* epoch's own floor, not
    /// the value it held before the excursion. The epoch rule, not the
    /// excursion, decides this, proved by `a_resize_during_the_
    /// excursion_still_holds_the_epoch_rule_with_nothing_reused` (this
    /// module's own test: a new epoch mid-excursion). Across an
    /// excursion with **no** epoch-ending resize, this method does
    /// spring back to exactly its own, unchanged pre-excursion value the
    /// moment the alternate screen stops being active, since nothing
    /// about the primary screen can have changed while away - pinned by
    /// test, before/during/after: `crates/kernel/src/terminal.rs`'s own
    /// `top_row_collapses_onto_oldest_row_during_an_excursion_and_
    /// springs_back_on_exit` (which never resizes).
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report its row
    /// total or its own row count.
    pub fn top_row(&self) -> Result<RowId, Error> {
        top_row_of(&self.engine, self.epoch, self.rows_scrolled_off)
    }

    /// A page of up to `max_rows` rows starting at `first`, addressed by
    /// absolute identity rather than position (AC #2, #3; decision-2
    /// section 3). Covers scrollback and the active area alike - both are
    /// addressed the same way.
    ///
    /// An empty page means one of two things, never an error and never a
    /// short page padded with substitutes:
    ///
    /// - every row asked for is gone: `first` names a row already pruned
    ///   from the current epoch, or an epoch that has since ended; or
    /// - **the alternate screen is active.** Nothing can be read from the
    ///   primary screen while it is - confirmed by reading the engine
    ///   (`Terminal::prune_anchor`'s own doc): the active screen is
    ///   the only one anything addresses, through one shared pointer, so
    ///   serving the alternate screen's own content under an id that
    ///   names a primary row before and after would be exactly the
    ///   [`RowId`] reuse this type's own invariant forbids - even
    ///   [`Terminal::oldest_row`] itself right now, which still names the
    ///   primary's own frozen floor, not whatever the alternate screen is
    ///   currently drawing ([`Terminal::top_row`] is not frozen the same
    ///   way during this window - see its own doc - but reports exactly
    ///   this same value then, for the same reason). A caller
    ///   sees this coming: `Screen::alternate_screen`/`ScreenUpdate::
    ///   Delta::alternate_screen` already say so on the same report `top_
    ///   row`/`oldest_row` arrived on, so an empty reply while that was
    ///   `true` is never "exhausted" - ask again once it is `false`.
    ///
    /// A one-off query, like [`Terminal::link_at`]: each cell is read
    /// through the engine's point-lookup API, which the engine's own
    /// authors say "may require traversing the full scrollback page list"
    /// and "isn't meant to be used as the core of render loop" - measured
    /// at a few hundred microseconds for a 100-row, 80-column page against
    /// ~10,000 scrollback rows (R15's real default), not promised beyond
    /// that depth, which is untested.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report which
    /// screen is active, or could not read a cell.
    pub fn page(&self, first: RowId, max_rows: u16) -> Result<Page, Error> {
        if self.alternate_screen()? {
            return Ok(Page::default());
        }
        if first.epoch != self.epoch || first.offset < self.rows_scrolled_off {
            return Ok(Page::default());
        }

        let total = self.engine.total_rows().map_err(Error::Engine)?;
        let start = usize::try_from(first.offset - self.rows_scrolled_off).unwrap_or(usize::MAX);
        if start >= total {
            return Ok(Page::default());
        }
        let end = start.saturating_add(usize::from(max_rows)).min(total);

        let cols = self.cols()?;
        let palettes = Palettes::of(&self.engine)?;

        let mut rows = Vec::with_capacity(end - start);
        let mut wraps = Vec::new();
        for position in start..end {
            let id = RowId {
                epoch: self.epoch,
                offset: self.rows_scrolled_off + position as u64,
            };
            let row = self.build_page_row(position as u32, cols, &palettes)?;
            rows.push((id, row));
            let at = Point::Screen(PointCoordinate {
                x: 0,
                y: position as u32,
            });
            if let Some(columns) = wrap::line_columns(&self.engine, at)? {
                wraps.push((id, columns));
            }
        }
        Ok(Page { rows, wraps })
    }

    /// Searches one part of the terminal for `text`, scrollback and the active area alike,
    /// from just before `before` towards older rows, or from the newest row without one.
    ///
    /// Case is ignored. Every place the text begins counts, overlapping or not, and belongs
    /// to the part it begins in, so asking again from each answer's `next` finds each match
    /// once. How much one part reads does not depend on how much is kept.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report its size or which screen is
    /// active, or could not read a cell.
    pub fn find(&self, text: &str, before: Option<FindPosition>) -> Result<Found, Error> {
        if self.alternate_screen()? {
            return Ok(Found::AlternateScreen);
        }
        if text.is_empty() {
            return Ok(Found::Matches {
                matches: Vec::new(),
                next: None,
            });
        }
        let part = find::find_part(
            &self.engine,
            self.oldest_row(),
            text,
            before,
            find::PART_CELLS,
        )?;
        Ok(part.found)
    }

    /// Builds one row's attribute runs for [`Terminal::page`], cell by
    /// cell through the engine's point-lookup API rather than the
    /// render-state path [`Terminal::screen`] uses (that path only ever
    /// visits the viewport, plus whatever overscan is requested - never
    /// an arbitrary absolute row).
    fn build_page_row(&self, y: u32, cols: u16, palettes: &Palettes) -> Result<Row, Error> {
        let mut runs: Row = Vec::new();
        let mut blanks = Vec::new();
        for x in 0..cols {
            let grid_ref = self
                .engine
                .grid_ref(Point::Screen(PointCoordinate { x, y }))
                .map_err(Error::Engine)?;
            let raw = grid_ref.cell().map_err(Error::Engine)?;
            let wide = wide_from(raw.wide().map_err(Error::Engine)?);

            // Same reasoning as `build_row`: never rendered, the
            // preceding `Wide` cell already carries this column.
            if wide == Wide::SpacerTail {
                continue;
            }

            let style = grid_ref.style().map_err(Error::Engine)?;
            let has_hyperlink = raw.has_hyperlink().map_err(Error::Engine)?;
            let resolved = resolved_cell_style(style, wide, has_hyperlink, palettes);
            let text = graphemes_at(&grid_ref)?;
            push_cell(&mut runs, &mut blanks, &text, resolved);
        }
        Ok(finish_row(runs, blanks))
    }

    /// Everything the terminal is keeping, scrollback and then the active area, as plain
    /// text: a line for each row, without the blanks that end it. The same text as a
    /// [`Terminal::page`] of every row, and so empty while the alternate screen is active.
    ///
    /// The engine writes it in one walk over its rows. A page finds each cell again from the
    /// top of the scrollback, which for 9,500 rows of 1,000 columns took 3.7 s.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report which screen is active, count
    /// its rows or write them.
    pub fn text(&self) -> Result<String, Error> {
        if self.alternate_screen()? {
            return Ok(String::new());
        }
        let written = self.formatted_rows()?;
        // The engine leaves out the blank rows at the end. Its own trimming is off, since it
        // takes a space for blank even with a combining mark on it, and drops the mark.
        let total = self.engine.total_rows().map_err(Error::Engine)?;
        let mut text = String::with_capacity(written.len() + total);
        let mut lines = written.split('\n');
        for row in 0..total {
            if row > 0 {
                text.push('\n');
            }
            text.push_str(lines.next().unwrap_or_default().trim_end());
        }
        Ok(text)
    }

    /// As [`Terminal::text`], but a line that wrapped is one line: nothing is put between a
    /// row that wraps and the next, and each blank cell at its end is a space
    /// (`copy-a-wrapped-line-as-one-line` R3, R7). Trailing whitespace is trimmed from each
    /// line so formed.
    ///
    /// # Errors
    ///
    /// As [`Terminal::text`], and if the engine could not read a row or a cell.
    pub fn joined_text(&self) -> Result<String, Error> {
        if self.alternate_screen()? {
            return Ok(String::new());
        }
        let written = self.formatted_rows()?;
        let total = self.engine.total_rows().map_err(Error::Engine)?;
        let mut lines = written.split('\n');
        let mut joined = Joined::default();
        for y in 0..total {
            let line = lines.next().unwrap_or_default();
            let row = u32::try_from(y).unwrap_or(u32::MAX);
            let at = Point::Screen(PointCoordinate { x: 0, y: row });
            match wrap::line_columns(&self.engine, at)? {
                Some(columns) => {
                    // The engine writes only as far as suits it, so the spaces that end
                    // the row are counted from its cells instead.
                    joined.line.push_str(line.trim_end_matches(' '));
                    let spaces = self.spaces_ending(at, columns)?;
                    joined.line.extend(std::iter::repeat_n(' ', spaces));
                }
                None => {
                    joined.line.push_str(line);
                    joined.end_line();
                }
            }
        }
        Ok(joined.finish())
    }

    /// The rows of the active screen alone, joined as [`Terminal::joined_text`] joins them.
    /// It reads the alternate screen while that is up, and a line that began above the
    /// screen starts at the screen's first row.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report its size or read a cell.
    pub fn joined_screen_text(&self) -> Result<String, Error> {
        if self.holding() && self.hold.borrow().frame.is_some() {
            return joined_rows(&self.render.borrow_mut().held());
        }
        let cols = self.cols()?;
        let mut joined = Joined::default();
        for y in 0..self.rows()? {
            let at = Point::Active(PointCoordinate {
                x: 0,
                y: u32::from(y),
            });
            let wraps = wrap::line_columns(&self.engine, at)?;
            let cells = RowRef::new(&self.engine, at).map_err(Error::Engine)?;
            for x in 0..wraps.unwrap_or(cols) {
                let cell = cells.at_column(x).map_err(Error::Engine)?;
                let wide = cell
                    .cell()
                    .and_then(ghostty_vt::screen::Cell::wide)
                    .map_err(Error::Engine)?;
                if matches!(wide, CellWide::SpacerTail | CellWide::SpacerHead) {
                    continue;
                }
                let text = graphemes_at(&cell)?;
                joined
                    .line
                    .push_str(if text.is_empty() { " " } else { &text });
            }
            if wraps.is_none() {
                joined.end_line();
            }
        }
        Ok(joined.finish())
    }

    /// Every row kept as the engine writes it: unjoined and untrimmed.
    fn formatted_rows(&self) -> Result<String, Error> {
        let options = FormatterOptions::new()
            .with_format(Format::Plain)
            .with_unwrap(false)
            .with_trim(false);
        // Not `format_alloc`, which fails when there is nothing to write.
        let mut written = Vec::new();
        Formatter::new(&self.engine, options)
            .and_then(|mut formatter| formatter.format_to(&mut written))
            .map_err(Error::Engine)?;
        Ok(String::from_utf8_lossy(&written).into_owned())
    }

    /// How many cells ending at `columns`, on the row at `at`, are blank or hold a space
    /// with nothing on it.
    fn spaces_ending(&self, at: Point, columns: u16) -> Result<usize, Error> {
        let cells = RowRef::new(&self.engine, at).map_err(Error::Engine)?;
        let mut spaces = 0;
        for x in (0..columns).rev() {
            let cell = cells
                .at_column(x)
                .and_then(|at| at.cell())
                .map_err(Error::Engine)?;
            let blank = match cell.wide().map_err(Error::Engine)? {
                CellWide::Narrow => {
                    let codepoint = cell.codepoint().map_err(Error::Engine)?;
                    let marked = cell.content_tag().map_err(Error::Engine)?
                        == CellContentTag::CodepointGrapheme;
                    codepoint == 0 || (codepoint == u32::from(' ') && !marked)
                }
                CellWide::Wide | CellWide::SpacerTail | CellWide::SpacerHead => false,
            };
            if !blank {
                break;
            }
            spaces += 1;
        }
        Ok(spaces)
    }

    /// The address of the hyperlink at the given viewport cell, or `None`
    /// when it has none (doc-9 R116).
    ///
    /// Asked for when a person acts on a link - a click, not a draw - so
    /// this does not use the render-state path [`Terminal::screen`] does.
    /// It uses the engine's point-lookup API instead, which the engine's
    /// own authors say "isn't meant to be used as the core of render
    /// loop" - exactly why it is reserved for this one-off query.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not resolve the
    /// point or the link's address.
    pub fn link_at(&self, x: u16, y: u32) -> Result<Option<String>, Error> {
        let grid_ref = self
            .engine
            .grid_ref(Point::Viewport(PointCoordinate { x, y }))
            .map_err(Error::Engine)?;
        let mut buf = [0u8; 256];
        match grid_ref.hyperlink_uri(&mut buf) {
            Ok(0) => Ok(None),
            Ok(len) => Ok(Some(uri_from_bytes(&buf[..len]))),
            Err(ghostty_vt::Error::OutOfSpace { required }) => {
                let mut grown = vec![0u8; required];
                let len = grid_ref.hyperlink_uri(&mut grown).map_err(Error::Engine)?;
                Ok(Some(uri_from_bytes(&grown[..len])))
            }
            Err(other) => Err(Error::Engine(other)),
        }
    }

    /// Resizes the terminal (point 8 of this task's brief; TASK-1.42 feeds
    /// this a real client size).
    ///
    /// Pixel geometry is passed as zero: the kernel holds no pixel sizes
    /// (R102, R105 - pixels are the app's). So a program that asks for a
    /// size in pixels (CSI 14 t, CSI 16 t) is not answered, and the pixels
    /// in a mode-2048 size report are zero.
    ///
    /// Drains events the same way [`Terminal::write`] does
    /// ([`Terminal::drain_events`]): a resize with mode 2048 (in-band size
    /// reports) on queues one, and it must not wait for a later `write` to
    /// be drained.
    ///
    /// Clears [`Terminal::prune_anchor`] to `None` before calling into the
    /// engine at all, whether or not this turns out to be a column-count
    /// change - found by test, not assumed, and surprising enough to
    /// record here: a `TrackedGridRef` anchored on a row that has never
    /// been written to (the live screen's own current bottom is exactly
    /// that, most of the time - a cursor freshly moved there by `\r\n`,
    /// with nothing drawn on it yet) measurably corrupts how the *next*
    /// `resize` redistributes rows between scrollback and the active
    /// area, for a row-count-only resize every bit as much as a
    /// column-count-changing one - confirmed by a throwaway probe test
    /// before this guard was added: the same fixture, resized the same
    /// way, read back different content depending only on whether such an
    /// anchor was live across the call, and read back *correctly* whether
    /// there was no anchor at all or the anchor's own row already held
    /// real content. Dropping the anchor first, unconditionally, is the
    /// simplest guard that is also always correct, because the anchor it
    /// creates afterward (below) is never the same one held live during
    /// the call - confirmed by test, not merely argued: holding an anchor
    /// *across* a resize is what corrupts it; one created only once the
    /// call has already returned is not held across anything.
    ///
    /// Re-anchors immediately once the engine call returns, if the
    /// primary screen is addressable by then (found by review: leaving
    /// this to wait for whichever piece happens to come next is not
    /// wrong - nothing can reach the primary screen before then anyway -
    /// but settling it here is simpler to reason about and costs nothing
    /// beyond this call's own `reanchor`). While the alternate screen is
    /// still active once the engine call returns, there is nothing to
    /// anchor yet - [`Terminal::prune_anchor`]'s own doc on how that owed
    /// state gets settled, never left for [`Terminal::reconcile_prune`]
    /// to guess at.
    ///
    /// Ends the current identity epoch when this resize changed the
    /// column count (confirmed by test: a column-count change reflows the
    /// primary screen, which can both inflate the row count with nothing
    /// lost and itself prune rows outright, with no way to tell those two
    /// apart from the outside - so every [`RowId`] issued before this
    /// point is retired rather than guessed at).
    ///
    /// Ends it too when a change of height dropped rows from the top of the
    /// primary screen, whichever screen is up: with no history kept the
    /// engine erases the rows a shrink pushes off, and with a full one it may
    /// drop a whole page. [`Terminal::oldest_anchor`] says whether it did;
    /// `total_rows` cannot, as a shrink also trims blank rows off the bottom.
    /// A change of height that drops nothing only moves rows between
    /// scrollback and the active area, and keeps the epoch.
    ///
    /// A column-count change resizes both screens together (confirmed by
    /// reading the engine: `Terminal.zig`'s own `resize` reflows the
    /// primary screen, then resizes the alternate screen too, in the same
    /// call, regardless of which is active), so the fresh floor this sets
    /// is self-consistent for whichever screen happens to be active right
    /// now even when that is the alternate screen.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not resize, or if its
    /// column count or row total could not be read back afterwards.
    pub fn resize(&mut self, cols: u16, rows: u16) -> Result<(), Error> {
        self.prune_anchor = None;
        // A resize ends a hold, and the row a held frame tracks must not be live across it,
        // for the reason the anchor above is not.
        self.hold.borrow_mut().frame = None;
        let cols_before = self.engine.cols().map_err(Error::Engine)?;
        let rows_before = self.engine.rows().map_err(Error::Engine)?;
        // A reflow prunes as it goes, and the pages it reads were laid out for the old width:
        // the engine is given room for a page of either until it is done.
        self.set_page_of_room(page_rows(cols_before).max(page_rows(cols)))?;
        let result = self.engine.resize(cols, rows, 0, 0).map_err(Error::Engine);
        self.set_page_of_room(page_rows(self.engine.cols().map_err(Error::Engine)?))?;
        self.drain_events();

        if result.is_ok() {
            let cols_after = self.engine.cols().map_err(Error::Engine)?;
            if cols_after != cols_before {
                self.epoch += 1;
                self.rows_scrolled_off = self.engine.total_rows().map_err(Error::Engine)? as u64;
            } else if rows != rows_before && !self.follows_oldest_row() {
                self.end_epoch_losing_the_anchor();
            }
            if !self.alternate_screen().unwrap_or(false) {
                self.reanchor();
            }
            self.track_oldest_row();
        }

        result
    }

    /// Keeps at least `lines` rows of history from now on (`keep-more-scrollback.R4`). Rows
    /// already dropped stay dropped, and no row's id changes. Does nothing when `lines` is not
    /// above the limit it has.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not be given the limit.
    pub fn raise_scrollback_limit(&mut self, lines: usize) -> Result<(), Error> {
        if lines <= self.scrollback_limit {
            return Ok(());
        }
        let kept_none = self.scrollback_limit == 0;
        self.scrollback_limit = lines;
        let cols = self.engine.cols().map_err(Error::Engine)?;
        self.set_page_of_room(page_rows(cols))?;
        if kept_none {
            self.engine
                .set_scrollback_max_bytes(None)
                .map_err(Error::Engine)?;
        }
        Ok(())
    }

    /// Gives the engine the pane's limit and `page` rows over it ([`engine_line_limit`]).
    fn set_page_of_room(&mut self, page: usize) -> Result<(), Error> {
        let limit = engine_line_limit(self.scrollback_limit, page);
        self.engine
            .set_scrollback_max_lines(Some(limit))
            .map_err(Error::Engine)?;
        Ok(())
    }

    /// Makes this as a new terminal is, but for what it is keeping, for another program to run
    /// in (`a-window-to-work-in` R50): nothing the last one set is left, and the cursor is on
    /// the first empty line under what that one printed.
    ///
    /// [`Engine::reset`] would clear the screen and the scrollback too. So this writes the
    /// sequences a program would, through [`Terminal::write`], which keeps count of the rows.
    /// `cols` and `rows` are the size it should have, which a program can also have changed.
    pub fn start_again(&mut self, cols: u16, rows: u16) {
        // CAN, which ends whatever sequence the program was in the middle of.
        let mut bytes = b"\x18".to_vec();
        // The alternate screen keeps a state of its own from one use to the next.
        bytes.extend_from_slice(b"\x1b[?1049h");
        bytes.extend_from_slice(SCREEN_AS_NEW);
        // Each of the ways in has a mode of its own, which leaving by another does not end.
        bytes.extend_from_slice(b"\x1b[?1049l\x1b[?1047l\x1b[?47l\x1b[?1048l");
        bytes.extend_from_slice(SCREEN_AS_NEW);
        for mode in DEC_MODES_OFF {
            bytes.extend_from_slice(format!("\x1b[?{mode}l").as_bytes());
        }
        for mode in DEC_MODES_ON {
            bytes.extend_from_slice(format!("\x1b[?{mode}h").as_bytes());
        }
        bytes.extend_from_slice(b"\x1b[2l\x1b[4l\x1b[20l\x1b[12h");
        // The palette, the three colours, and the tab stops.
        bytes.extend_from_slice(b"\x1b]104\x1b\\\x1b]110\x1b\\\x1b]111\x1b\\\x1b]112\x1b\\");
        bytes.extend_from_slice(b"\x1b[?5W");
        self.write(&bytes);
        if self.current_size().ok() != Some(Size::new(cols, rows)) {
            let _ = self.resize(cols, rows);
        }

        let used = self.rows_drawn_on().unwrap_or(rows);
        self.write(
            if used < rows {
                format!("\x1b[{};1H", used + 1)
            } else {
                format!("\x1b[{rows};1H\r\n")
            }
            .as_bytes(),
        );

        self.title.clear();
        self.cwd = None;
        self.reported = Reported::default();
        self.command_marks.clear();
        self.replies.clear();
        self.copy = None;
        self.blink_request = CursorBlinkRequest::new();
        // The sequences above leave an entry of no flags; a new terminal has none.
        self.keyboard = Keyboard::default();
        self.groups = None;
    }

    /// How many rows of the active area reach down to the last one with something on it, by
    /// the rule the window places an ended program's words by (`output_rows` in
    /// `crates/app/src/terminal_element.rs`): text, or a background.
    fn rows_drawn_on(&self) -> Result<u16, Error> {
        let page = self.page(self.top_row()?, self.rows()?)?;
        let drawn =
            |run: &Run| !run.text.trim().is_empty() || run.style.bg.is_some() || run.style.inverse;
        let used = page
            .rows
            .iter()
            .rposition(|(_, row)| row.iter().any(drawn))
            .map_or(0, |last| last + 1);
        Ok(u16::try_from(used).unwrap_or(u16::MAX))
    }

    /// The terminal's width in columns.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report it.
    pub fn cols(&self) -> Result<u16, Error> {
        self.engine.cols().map_err(Error::Engine)
    }

    /// The terminal's height in rows.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report it.
    pub fn rows(&self) -> Result<u16, Error> {
        self.engine.rows().map_err(Error::Engine)
    }

    /// The terminal's working directory, as last reported by OSC 7, OSC
    /// 9;9 or OSC 1337 `CurrentDir=` (AC #2, doc-9 R16). `None` until a
    /// program reports one; a value this crate cannot parse confidently
    /// as a directory (see [`parse_pwd`]) leaves it at whatever it was
    /// before.
    #[must_use]
    pub fn cwd(&self) -> Option<&str> {
        self.cwd.as_deref()
    }

    /// The terminal's title, as last set by OSC 0 or OSC 2 (AC #2, doc-9
    /// R16). Empty until a program sets one.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The pane's program's mouse-tracking level - which events it asked
    /// to be told about (R4, R5; DEC private modes 1000/1002/1003) - or
    /// `None` if it has not turned any of them on.
    ///
    /// **A documented approximation, not the engine's real behaviour.**
    /// The engine itself keeps one behavioural value that the last
    /// DECSET or DECRST of 1000/1002/1003 overwrites
    /// (`third_party/ghostty/src/terminal/stream_terminal.zig:2054-2079`:
    /// every one of the three unconditionally sets
    /// `self.terminal.flags.mouse_event` to its own level, or to `.none`
    /// on reset - last write wins, not highest). The Rust bindings
    /// (`ghostty_vt`) expose no accessor for that field - confirmed by
    /// reading `ghostty-vt-sys`'s whole `TerminalData` enum and every
    /// `mouse_encoder_*` symbol it declares (pull request 124's review).
    /// They only expose the per-mode bit behind each DEC mode
    /// (`Terminal::mode`, reading `t.modes.get(...)`,
    /// `third_party/ghostty/src/terminal/c/terminal.zig:2082-2085` for
    /// the same read `is_mouse_tracking` uses), and a mode's own bit is
    /// never cleared just because a sibling mode was set afterwards. So
    /// this reads those three bits and answers the highest one set:
    /// `ANY_MOUSE` (1003), then `BUTTON_MOUSE` (1002), then
    /// `NORMAL_MOUSE` (1000).
    ///
    /// This answers the same as the engine's real behaviour whenever at
    /// most one of the three is set, or the highest one set is also the
    /// most recently set; it differs when a lower mode is set after a
    /// higher one that was never reset, and when one of several set
    /// modes is reset while the others stay set
    /// (`mouse_tracking_can_diverge_from_the_engine_when_a_lower_mode_is_set_after_a_higher_one`
    /// is the review's own reproducer of this, pinned as a known
    /// divergence; `mouse_tracking_matches_the_engine_when_tracking_only_grows`
    /// is the case real programs use, where this agrees with the
    /// engine). Consequence: a client may be told to encode mouse
    /// reports at a higher tracking level, or in a different format
    /// (see [`Terminal::mouse_format`]), than the engine itself would.
    ///
    /// Accepted as a documented limitation for this cut (pull request
    /// 124, reviewed and decided by the requester's stand-in): the
    /// follow-up is kernel-side mouse encoding with the engine's own
    /// encoder (`ghostty_vt::mouse::Encoder`, which reads the real
    /// field), to be raised as its own intent, since it is a change to
    /// the accepted spec.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report it.
    pub fn mouse_tracking(&self) -> Result<Option<MouseTracking>, Error> {
        mouse_tracking_of(&self.engine)
    }

    /// How a mouse report the pane's program asked for is encoded on the
    /// wire back to it (R4, R5; DEC private modes 1005/1006/1015):
    /// `Sgr` (1006) first, then `Urxvt` (1015), then `Utf8` (1005), else
    /// `Normal`.
    ///
    /// The same documented approximation as [`Terminal::mouse_tracking`],
    /// and the same reason: the engine keeps one behavioural value that
    /// the last DECSET/DECRST of 1005/1006/1015 overwrites
    /// (`stream_terminal.zig:2083-2086`,
    /// `self.terminal.flags.mouse_format`), the bindings expose no
    /// accessor for it, and the per-mode bits this reads instead are
    /// never cleared by a sibling - see that method's doc for the exact
    /// citations, when this agrees with the engine, when it can diverge,
    /// and the consequence and follow-up (both the same here).
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report it.
    pub fn mouse_format(&self) -> Result<MouseFormat, Error> {
        mouse_format_of(&self.engine)
    }

    /// The pane's program's whole mouse-reporting mode (R4, R5): `None`
    /// when [`Terminal::mouse_tracking`] is `None`, else both it and
    /// [`Terminal::mouse_format`] together.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report it.
    pub fn mouse_mode(&self) -> Result<Option<MouseMode>, Error> {
        mouse_mode_of(&self.engine)
    }

    /// Whether the pane's program has bracketed paste on (R4, R11; DEC
    /// private mode 2004).
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report it.
    pub fn bracketed_paste(&self) -> Result<bool, Error> {
        bracketed_paste_of(&self.engine)
    }

    /// Whether the pane's program has application cursor keys on (R4,
    /// R10; DECCKM).
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report it.
    pub fn application_cursor_keys(&self) -> Result<bool, Error> {
        application_cursor_keys_of(&self.engine)
    }

    /// Whether the alternate screen is active (AC #2, doc-9 R16).
    ///
    /// # Errors
    ///
    /// Returns [`Error::Engine`] if the engine could not report it.
    pub fn alternate_screen(&self) -> Result<bool, Error> {
        alternate_screen_of(&self.engine)
    }

    /// Which of [`Terminal::title`] and [`Terminal::cwd`] a program has reported since the last
    /// call, the same value again included: a second program may report what a first one did,
    /// which the values alone do not show.
    pub fn take_reported(&mut self) -> Reported {
        std::mem::take(&mut self.reported)
    }

    /// Every [`CommandMark`] queued since the last call (doc-9 R14, OSC
    /// 133; TASK-1.79). Drains what it returns - unlike `cwd`/`title`,
    /// which are continuous state a later report simply overwrites, this
    /// is a sequence of discrete occurrences: more than one can arrive
    /// from a single [`Terminal::write`] call (two `C`s in a row, for
    /// example), and none of them are lost between two reads just because
    /// nothing asked in between.
    pub fn take_command_marks(&mut self) -> Vec<CommandMark> {
        std::mem::take(&mut self.command_marks)
    }

    /// What to write to the program's standard input, in order, for what it has asked the
    /// terminal since the last call (doc-9 R14). Both [`Terminal::write`] and
    /// [`Terminal::resize`] can add to it.
    pub fn take_replies(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.replies)
    }

    /// The text a program last asked to have copied (OSC 52, doc-9 R14), once. Only the
    /// latest is kept, as on a clipboard.
    pub fn take_copy(&mut self) -> Option<String> {
        self.copy.take().map(|CopiedText(text)| text)
    }

    /// A test-only accessor
    /// (`the-cursor-animates-by-default/02-the-watcher-wired-into-the-
    /// write-path`): reads `blink_request`'s current fact back directly,
    /// so the differential test below can compare it against the
    /// engine's own `blinking` (read through [`Terminal::screen`]) without
    /// going through a full `Cursor`. `read_cursor`'s own `blink_request`
    /// parameter (`the-cursor-animates-by-default/03-the-fact-on-the-
    /// wire`) gives `Terminal::screen`/`Terminal::changes_since` a real,
    /// production caller of the same fact; this accessor stays, kept
    /// `#[cfg(test)]`, as this differential test's own, narrower way to
    /// reach it.
    #[cfg(test)]
    fn blink_request_fact_for_test(&self) -> steg_sdk::BlinkRequest {
        self.blink_request.current()
    }
}

/// What a call to [`Terminal::changes_since`] found, before it is turned
/// into the [`ScreenUpdate`] variant that also carries the cursor and the new
/// `seq` (kept out of the sdk shape so this module can build the rows
/// first and only touch `self.seq` once, after the borrow on
/// `self.render` the snapshot holds has ended).
enum Outcome {
    Delta(Vec<(u16, Row)>),
    Full(Vec<Row>),
}

/// [`Terminal::mouse_tracking`]'s own logic, as a free function so
/// [`Terminal::changes_since`] can call it on `&self.engine` directly
/// while its own render-state snapshot (`self.render`) is still
/// borrowed, rather than through the ordinary `&self` accessor, which
/// would borrow the whole `Terminal` and conflict with that live loan.
/// See that accessor's own doc for what this answers, the documented
/// approximation it is, and why.
fn mouse_tracking_of(engine: &Engine) -> Result<Option<MouseTracking>, Error> {
    if engine.mode(EngineMode::ANY_MOUSE).map_err(Error::Engine)? {
        Ok(Some(MouseTracking::Any))
    } else if engine
        .mode(EngineMode::BUTTON_MOUSE)
        .map_err(Error::Engine)?
    {
        Ok(Some(MouseTracking::Button))
    } else if engine
        .mode(EngineMode::NORMAL_MOUSE)
        .map_err(Error::Engine)?
    {
        Ok(Some(MouseTracking::Normal))
    } else {
        Ok(None)
    }
}

/// [`Terminal::mouse_format`]'s own logic; see [`mouse_tracking_of`] for
/// why this is a free function.
fn mouse_format_of(engine: &Engine) -> Result<MouseFormat, Error> {
    if engine.mode(EngineMode::SGR_MOUSE).map_err(Error::Engine)? {
        Ok(MouseFormat::Sgr)
    } else if engine
        .mode(EngineMode::URXVT_MOUSE)
        .map_err(Error::Engine)?
    {
        Ok(MouseFormat::Urxvt)
    } else if engine.mode(EngineMode::UTF8_MOUSE).map_err(Error::Engine)? {
        Ok(MouseFormat::Utf8)
    } else {
        Ok(MouseFormat::Normal)
    }
}

/// [`Terminal::mouse_mode`]'s own logic; see [`mouse_tracking_of`] for
/// why this is a free function.
fn mouse_mode_of(engine: &Engine) -> Result<Option<MouseMode>, Error> {
    let Some(tracking) = mouse_tracking_of(engine)? else {
        return Ok(None);
    };
    Ok(Some(MouseMode {
        tracking,
        format: mouse_format_of(engine)?,
    }))
}

/// [`Terminal::bracketed_paste`]'s own logic; see [`mouse_tracking_of`]
/// for why this is a free function.
fn bracketed_paste_of(engine: &Engine) -> Result<bool, Error> {
    engine
        .mode(EngineMode::BRACKETED_PASTE)
        .map_err(Error::Engine)
}

/// [`Terminal::application_cursor_keys`]'s own logic; see
/// [`mouse_tracking_of`] for why this is a free function.
fn application_cursor_keys_of(engine: &Engine) -> Result<bool, Error> {
    engine.mode(EngineMode::DECCKM).map_err(Error::Engine)
}

/// [`Terminal::alternate_screen`]'s own logic; see [`mouse_tracking_of`]
/// for why this is a free function.
fn alternate_screen_of(engine: &Engine) -> Result<bool, Error> {
    Ok(engine.active_screen().map_err(Error::Engine)? == EngineScreen::Alternate)
}

/// The most rows one page of the engine's history can hold at `cols` columns.
///
/// A page's rows and cells fit in under 400 KiB, at 8 bytes a row and 8 a cell; styles, clusters
/// and links are kept beside them and take no rows away from that. A row too wide for such a page
/// is kept in a larger one of 215 rows: from about 48,000 columns, taken here from a little below,
/// since a page held to be too large only keeps more.
fn page_rows(cols: u16) -> usize {
    const PAGE_BYTES: usize = 400 * 1024;
    const TOO_WIDE: u16 = 45_000;
    if cols >= TOO_WIDE {
        215
    } else {
        PAGE_BYTES / (8 * (usize::from(cols) + 1))
    }
}

/// The line limit to give the engine for a pane that is to keep at least `limit` lines.
///
/// The engine treats its limit as a ceiling: once past it, it drops its whole oldest page
/// (`PageList.Limits.enforce`), which leaves up to a page less than the limit. One page over
/// `limit` leaves at least `limit`.
fn engine_line_limit(limit: usize, page: usize) -> usize {
    if limit == 0 { 0 } else { limit + page }
}

/// [`Terminal::oldest_row`]'s own logic, shared with [`Terminal::
/// changes_since`] (which reads `self.epoch`/`self.rows_scrolled_off`
/// directly, the same disjoint-field reason [`mouse_tracking_of`] and its
/// siblings take `&Engine` directly - `epoch`/`rows_scrolled_off` are
/// plain fields, not reached through a `&self` accessor that would
/// borrow the whole `Terminal` and conflict with `self.render`'s own live
/// loan there).
fn oldest_row_of(epoch: u64, rows_scrolled_off: u64) -> RowId {
    RowId {
        epoch,
        offset: rows_scrolled_off,
    }
}

/// [`Terminal::top_row`]'s own logic; see [`oldest_row_of`] for why this
/// takes `&Engine` plus the two plain fields directly, rather than going
/// through `&self` accessors, the same reason [`mouse_tracking_of`] and
/// its siblings do.
fn top_row_of(engine: &Engine, epoch: u64, rows_scrolled_off: u64) -> Result<RowId, Error> {
    let total = engine.total_rows().map_err(Error::Engine)?;
    let visible = usize::from(engine.rows().map_err(Error::Engine)?);
    let above_the_fold = total.saturating_sub(visible) as u64;
    Ok(RowId {
        epoch,
        offset: rows_scrolled_off + above_the_fold,
    })
}

/// Text being joined: the lines that have ended, and the one still being read.
#[derive(Default)]
struct Joined {
    text: String,
    line: String,
    ended: usize,
}

impl Joined {
    fn end_line(&mut self) {
        if self.ended > 0 {
            self.text.push('\n');
        }
        self.text.push_str(self.line.trim_end());
        self.line.clear();
        self.ended += 1;
    }

    fn finish(self) -> String {
        self.text
    }
}

/// Walks every row the given snapshot holds (the viewport, plus whatever
/// overscan is requested - none, here), building each with [`build_row`].
/// Shared by [`Terminal::screen`] and [`Terminal::changes_since`]'s
/// [`ScreenUpdate::Full`] arm, so a whole-screen read means the same thing from
/// either caller.
fn all_rows(snapshot: &Snapshot<'_>, palettes: &Palettes) -> Result<Vec<Row>, Error> {
    let mut row_iterator = RowIterator::new().map_err(Error::Engine)?;
    let mut row_iteration = row_iterator.update(snapshot).map_err(Error::Engine)?;
    let mut cell_iterator = CellIterator::new().map_err(Error::Engine)?;

    let mut rows = Vec::new();
    while let Some(row) = row_iteration.next() {
        rows.push(build_row(row, &mut cell_iterator, palettes)?);
    }
    Ok(rows)
}

/// A held frame's rows, joined as [`Terminal::joined_screen_text`] joins the live ones, by
/// the rule [`wrap::line_columns`] reads: a row runs on when it is marked wrapped and the row
/// under it is marked as its continuation.
fn joined_rows(snapshot: &Snapshot<'_>) -> Result<String, Error> {
    let mut row_iterator = RowIterator::new().map_err(Error::Engine)?;
    let mut row_iteration = row_iterator.update(snapshot).map_err(Error::Engine)?;
    let mut cell_iterator = CellIterator::new().map_err(Error::Engine)?;

    // Each row's text, and its two marks.
    let mut rows = Vec::new();
    while let Some(row) = row_iteration.next() {
        let raw = row.raw_row().map_err(Error::Engine)?;
        let wrapped = raw.is_wrapped().map_err(Error::Engine)?;
        let continuation = raw.is_wrap_continuation().map_err(Error::Engine)?;
        let mut cells = cell_iterator.update(row).map_err(Error::Engine)?;
        let mut line = String::new();
        while let Some(cell) = cells.next() {
            let wide = cell
                .raw_cell()
                .and_then(ghostty_vt::screen::Cell::wide)
                .map_err(Error::Engine)?;
            if matches!(wide, CellWide::SpacerTail | CellWide::SpacerHead) {
                continue;
            }
            let mut text = String::new();
            cell.graphemes_utf8(&mut text).map_err(Error::Engine)?;
            line.push_str(if text.is_empty() { " " } else { &text });
        }
        rows.push((line, wrapped, continuation));
    }

    let mut joined = Joined::default();
    let mut following = rows.iter().skip(1);
    for (line, wrapped, _) in &rows {
        joined.line.push_str(line);
        let runs_on = following.next().is_some_and(|next| *wrapped && next.2);
        if !runs_on {
            joined.end_line();
        }
    }
    Ok(joined.finish())
}

/// Walks only the rows the given snapshot's render state has marked
/// dirty, each paired with its position from the top of the screen
/// (`RowIteration::next_dirty`'s own `u16`). Used by
/// [`Terminal::changes_since`]'s [`ScreenUpdate::Delta`] arm; never called when
/// the snapshot's own [`Dirty`] is `Full` or `Clean` (`next_dirty` would
/// return every row, or none, respectively - the caller already branches
/// on `Dirty` to pick the cheaper read).
fn dirty_rows(snapshot: &Snapshot<'_>, palettes: &Palettes) -> Result<Vec<(u16, Row)>, Error> {
    let mut row_iterator = RowIterator::new().map_err(Error::Engine)?;
    let mut row_iteration = row_iterator.update(snapshot).map_err(Error::Engine)?;
    let mut cell_iterator = CellIterator::new().map_err(Error::Engine)?;

    let mut rows = Vec::new();
    while let Some((y, row)) = row_iteration.next_dirty() {
        rows.push((y, build_row(row, &mut cell_iterator, palettes)?));
    }
    Ok(rows)
}

/// Builds one row's attribute runs by walking its cells left to right,
/// starting a new [`Run`] whenever the resolved [`CellStyle`] changes
/// (decision-2 section 3).
fn build_row(
    row: &RowIteration<'_>,
    cells: &mut CellIterator,
    palettes: &Palettes,
) -> Result<Row, Error> {
    let mut iteration = cells.update(row).map_err(Error::Engine)?;
    let mut runs: Row = Vec::new();
    let mut blanks = Vec::new();
    while let Some(cell) = iteration.next() {
        let raw = cell.raw_cell().map_err(Error::Engine)?;
        let wide = wide_from(raw.wide().map_err(Error::Engine)?);

        // Never rendered (the engine's own doc comment): the preceding
        // `Wide` cell already carries this column's text and width.
        if wide == Wide::SpacerTail {
            continue;
        }

        let style = cell.style().map_err(Error::Engine)?;
        let has_hyperlink = raw.has_hyperlink().map_err(Error::Engine)?;
        let resolved = resolved_cell_style(style, wide, has_hyperlink, palettes);
        let mut text = String::new();
        cell.graphemes_utf8(&mut text).map_err(Error::Engine)?;
        push_cell(&mut runs, &mut blanks, &text, resolved);
    }
    Ok(finish_row(runs, blanks))
}

/// Adds one cell. A cell with no text waits in `blanks` and becomes a space, in its own
/// style, only if text follows it, so trailing blanks stay unsent.
///
/// Without the space, a reader counting columns by characters places
/// everything after the gap too far left.
fn push_cell(runs: &mut Row, blanks: &mut Vec<CellStyle>, text: &str, style: CellStyle) {
    if text.is_empty() {
        blanks.push(style);
        return;
    }
    for blank in blanks.drain(..) {
        push_text(runs, " ", blank);
    }
    push_text(runs, text, style);
}

/// Extends the last run when it has the same style, or starts a new one.
fn push_text(runs: &mut Row, text: &str, style: CellStyle) {
    match runs.last_mut() {
        Some(last) if last.style == style => last.text.push_str(text),
        _ => runs.push(Run {
            text: text.to_owned(),
            style,
        }),
    }
}

/// Ends a row, dropping the blanks still waiting. A row with no text at all
/// is one empty run in its first cell's style, never no runs, so its first
/// run can always be read.
fn finish_row(mut runs: Row, blanks: Vec<CellStyle>) -> Row {
    if runs.is_empty()
        && let Some(style) = blanks.into_iter().next()
    {
        runs.push(Run {
            text: String::new(),
            style,
        });
    }
    runs
}

/// The engine's 256 colours as they are now, and as they were before any
/// program changed one with OSC 4.
#[derive(Debug)]
struct Palettes {
    current: [EngineRgb; 256],
    default: [EngineRgb; 256],
}

impl Palettes {
    fn of(engine: &Engine) -> Result<Self, Error> {
        Ok(Self {
            current: engine.color_palette().map_err(Error::Engine)?.0,
            default: engine.default_color_palette().map_err(Error::Engine)?.0,
        })
    }
}

/// Resolves one cell's drawable style from its raw style and flags.
///
/// Shared by [`build_row`] (the render-state path) and
/// [`Terminal::build_page_row`] (the scrollback/screen paging path, which
/// reads a row's cells through the engine's point-lookup API instead), so
/// the two cannot silently resolve the same cell to a different
/// [`CellStyle`] - a risk this task's own review named: the render-state
/// path's `CellIteration::fg_color`/`bg_color` resolve a palette index
/// for free, but the point-lookup path's `GridRef::style` does not, so
/// both paths resolve `fg`/`bg`/`underline_colour` here, uniformly,
/// through [`resolve_style_color`].
fn resolved_cell_style(
    style: EngineStyle,
    wide: Wide,
    has_hyperlink: bool,
    palettes: &Palettes,
) -> CellStyle {
    CellStyle {
        fg: resolve_style_color(style.fg_color, palettes),
        bg: resolve_style_color(style.bg_color, palettes),
        bold: style.bold,
        italic: style.italic,
        faint: style.faint,
        blink: style.blink,
        inverse: style.inverse,
        invisible: style.invisible,
        strikethrough: style.strikethrough,
        overline: style.overline,
        underline: underline_from(style.underline),
        underline_colour: resolve_style_color(style.underline_color, palettes),
        wide,
        link: has_hyperlink,
        fg_ansi: ansi_number(style.fg_color, palettes),
        bg_ansi: ansi_number(style.bg_color, palettes),
        underline_ansi: ansi_number(style.underline_color, palettes),
    }
}

/// Resolves a style colour (possibly a palette index) to the RGB value a
/// client draws, the same resolution the engine already does for a cell's
/// foreground and background (decision-2 section 3).
fn resolve_style_color(color: StyleColor, palettes: &Palettes) -> Option<Rgb> {
    match color {
        StyleColor::None => None,
        StyleColor::Rgb(rgb) => Some(rgb_from(rgb)),
        StyleColor::Palette(index) => palettes
            .current
            .get(usize::from(index.0))
            .copied()
            .map(rgb_from),
    }
}

/// Which of the sixteen terminal colours a style colour is, for a client
/// that draws those in its own values. `None` once the program has changed
/// that colour (OSC 4): its own value is then the one to draw.
fn ansi_number(color: StyleColor, palettes: &Palettes) -> Option<u8> {
    let StyleColor::Palette(index) = color else {
        return None;
    };
    let entry = usize::from(index.0);
    let unchanged = palettes.current.get(entry) == palettes.default.get(entry);
    (entry < 16 && unchanged).then_some(index.0)
}

/// Reads one cell's grapheme cluster through the point-lookup API
/// ([`Terminal::build_page_row`]), growing the buffer once if the first,
/// fixed-size try is too small - the same grow-and-retry shape
/// [`Terminal::link_at`] already uses for a hyperlink's address.
pub(crate) fn graphemes_at(grid_ref: &ghostty_vt::screen::GridRef<'_>) -> Result<String, Error> {
    let mut buf = [' '; 8];
    match grid_ref.graphemes(&mut buf) {
        Ok(n) => Ok(buf[..n].iter().collect()),
        Err(ghostty_vt::Error::OutOfSpace { required }) => {
            let mut grown = vec![' '; required];
            let n = grid_ref.graphemes(&mut grown).map_err(Error::Engine)?;
            Ok(grown[..n].iter().collect())
        }
        Err(other) => Err(Error::Engine(other)),
    }
}

fn rgb_from(value: ghostty_vt::style::RgbColor) -> Rgb {
    Rgb {
        r: value.r,
        g: value.g,
        b: value.b,
    }
}

fn wide_from(value: CellWide) -> Wide {
    match value {
        CellWide::Narrow => Wide::Narrow,
        CellWide::Wide => Wide::Wide,
        CellWide::SpacerTail => Wide::SpacerTail,
        CellWide::SpacerHead => Wide::SpacerHead,
    }
}

// `ghostty_vt::style::Underline` is `#[non_exhaustive]`, so the compiler
// requires a wildcard arm here regardless of how many variants are
// covered - this is not the "match your own enums without one" case
// rust.md means, since this enum is not ours. Every current variant is
// named anyway, so clippy's `wildcard_enum_match_arm` does not fire (it
// only flags a `_` that stands in for a *named, uncovered* variant) and
// no `#[expect]` is needed.
fn underline_from(value: EngineUnderline) -> Underline {
    match value {
        EngineUnderline::None => Underline::None,
        EngineUnderline::Single => Underline::Single,
        EngineUnderline::Double => Underline::Double,
        EngineUnderline::Curly => Underline::Curly,
        EngineUnderline::Dotted => Underline::Dotted,
        EngineUnderline::Dashed => Underline::Dashed,
        _ => Underline::None,
    }
}

// Same reasoning as `underline_from`: `CursorVisualStyle` is
// `#[non_exhaustive]` in the engine crate, and every current variant is
// named here too.
fn cursor_shape_from(value: CursorVisualStyle) -> CursorShape {
    match value {
        CursorVisualStyle::Bar => CursorShape::Bar,
        CursorVisualStyle::Block => CursorShape::Block,
        CursorVisualStyle::Underline => CursorShape::Underline,
        CursorVisualStyle::BlockHollow => CursorShape::BlockHollow,
        _ => CursorShape::Block,
    }
}

/// Reads the cursor from a render-state snapshot in one call.
///
/// `x`/`y` are only meaningful while the cursor is within the viewport
/// (not scrolled out of view); this task's cell model carries no separate
/// flag for that, so an out-of-viewport cursor reports position `(0, 0)`.
///
/// `blink_request` is filled by the caller from `self`'s own watcher
/// (`the-cursor-animates-by-default/03-the-fact-on-the-wire`) - a
/// different question from `cursor.blinking` above, which stays read from
/// the engine's own render state exactly as it always has, never replaced
/// by the watcher's own fact.
fn read_cursor(snapshot: &Snapshot<'_>, blink_request: BlinkRequest) -> Result<Cursor, Error> {
    let cursor = snapshot.cursor().map_err(Error::Engine)?;
    let (x, y) = cursor.viewport.map_or((0, 0), |v| (v.x, v.y));
    Ok(Cursor {
        x,
        y,
        visible: cursor.visible,
        blinking: cursor.blinking,
        blink_request,
        shape: cursor_shape_from(cursor.visual_style),
    })
}

/// Turns one engine-level OSC 133 step into this crate's own
/// [`CommandMark`], or `None` for a step this task doesn't need
/// (`PromptStart`/`InputStart` - OSC 133 `A`/`B`). `has_exit_code` is the
/// engine's own say on whether `exit_code` means anything - a bare `D`
/// and a `D` with a code the engine's OSC parser could not read both set
/// it to `false` (verified by test), so trusting it here is already
/// correct; nothing here second-guesses it.
fn command_mark_from(event: ghostty_vt::terminal::SemanticPromptEvent) -> Option<CommandMark> {
    use ghostty_vt::terminal::SemanticPromptKind;
    match event.kind {
        SemanticPromptKind::OutputStart => Some(CommandMark::OutputStarted),
        SemanticPromptKind::CommandEnd => Some(CommandMark::Ended {
            exit_code: event.has_exit_code.then_some(event.exit_code),
        }),
        SemanticPromptKind::PromptStart | SemanticPromptKind::InputStart => None,
    }
}

/// Parses the value an `Event::PwdChanged` carries into a plain path.
///
/// `PwdChanged` carries the raw, unvalidated value of whichever of three
/// OSC sequences set it (checked against ghostty's own parsers,
/// `third_party/ghostty/src/terminal/osc/parsers/{report_pwd,osc9,
/// iterm2}.zig`):
///
/// - OSC 7 (`report_pwd.zig`): whatever bytes follow `7;`, unparsed - a
///   `file://<host>/<path>` URI in practice, but the engine does not check
///   that it is one.
/// - OSC 9;9 (`osc9.zig`, a ConEmu extension): whatever bytes follow
///   `9;9;`, equally unvalidated - ghostty's own test feeds it `"ab"`.
/// - OSC 1337 `CurrentDir=` (`iterm2.zig`): whatever follows `=`, same
///   story - ghostty's own test feeds it `"abc123"`.
///
/// So this crate is the only place that decides what counts as a
/// directory: a `file://` URI with a non-empty path (`/` for an empty one,
/// since `file:///` and `file://host/` both mean the root), or a value
/// with no scheme that is itself an absolute path. Anything else - another
/// scheme, a relative path, an empty value, or a `file://` path whose
/// percent-encoding does not decode - is `None`, and the caller keeps
/// whatever `cwd` it already had rather than replace it with a guess.
fn parse_pwd(raw: &str) -> Option<String> {
    if let Some(after_scheme) = raw.strip_prefix("file://") {
        // `after_scheme` is `<host>/<path>`; `split_once` consumes the
        // separating `/`, so it is put back in front of the decoded path.
        // A host with no `/` at all - not even a trailing one - has no
        // path to take, well-formed or not.
        let (_host, path) = after_scheme.split_once('/')?;
        return Some(format!("/{}", percent_decode(path)?));
    }
    if raw.starts_with('/') {
        return Some(raw.to_string());
    }
    None
}

/// Decodes `%XX` escapes in a URI path. `None` on any malformed escape,
/// rather than passing invalid-looking bytes through unchanged: the
/// caller treats that as a value it cannot parse confidently, not as a
/// path with a few odd characters in it. Byte-oriented on purpose: it
/// never slices the input `&str` by index, so malformed input - this is a
/// path a running program chose, not a trusted value - cannot panic on a
/// non-UTF-8-boundary slice.
fn percent_decode(value: &str) -> Option<String> {
    fn hex_digit(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }

    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let high = bytes.get(i + 1).copied().and_then(hex_digit)?;
            let low = bytes.get(i + 2).copied().and_then(hex_digit)?;
            out.push(high * 16 + low);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// A hyperlink's URI, as UTF-8 bytes from the engine's buffer. Lossy on
/// purpose: a malformed URI from a running program should not crash the
/// query that asked about it.
fn uri_from_bytes(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(test)]
mod resize_ids;
#[cfg(test)]
mod scrollback_limit;
#[cfg(test)]
mod wrap_property;

#[cfg(test)]
mod tests {
    use steg_sdk::{
        BlinkRequest, MouseFormat, MouseMode, MouseTracking, Rgb, RowId, ScreenUpdate, Underline,
        Wide,
    };

    use ghostty_vt::screen::Screen as EngineScreen;
    use ghostty_vt::terminal::{Point, PointCoordinate, PointSpace};

    use super::{CommandMark, CursorShape, DEC_MODES_OFF, DEC_MODES_ON, Reported, Terminal};

    /// A small, self-contained, deterministic generator for the
    /// differential and property tests below (task 16's own standing
    /// limit: no new workspace dependency such as `rand` - confirmed by
    /// grepping every `Cargo.toml` in the workspace) - splitmix64, chosen
    /// for being cheap and well mixed, not for cryptographic strength,
    /// which a reproducible test fixture never needs.
    struct Lcg(u64);

    impl Lcg {
        fn new(seed: u64) -> Self {
            Self(seed)
        }

        fn next_u64(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        /// A value in `[low, high)`.
        fn range(&mut self, low: usize, high: usize) -> usize {
            low + (self.next_u64() % (high - low) as u64) as usize
        }

        /// `true` about `percent` times out of 100.
        fn percent(&mut self, percent: u64) -> bool {
            self.next_u64() % 100 < percent
        }
    }

    /// The property/differential tests' own numbered-line generator:
    /// deterministic, and short enough never to wrap at any width these
    /// tests use (confirmed: always well under 30, the smallest column
    /// width used below), so every line becomes exactly one row - the
    /// bytes fed to `Terminal::write`, ending in the real `\r\n` a line
    /// would.
    fn line_feed_bytes(i: u64) -> String {
        format!("line{i:010}\r\n")
    }

    /// The same line's own rendered text, as a kept row must show it -
    /// no `\r\n`, since neither is a printable cell.
    fn line_rendered_text(i: u64) -> String {
        format!("line{i:010}")
    }

    // --- Prompt marks erase and keep nothing ---------------------------------
    // (`move-through-scrollback-from-the-keyboard` R7, R17)

    /// Each way of marking a prompt that the engine obeys. The last three are the ones that
    /// ask it to clear the prompt on a resize: two by name, one by a full reset, which puts
    /// the engine's own default back.
    const PROMPT_MARKS: [(&str, &str); 5] = [
        ("P", "\x1b]133;P\x07"),
        ("A", "\x1b]133;A\x07"),
        ("A redraw=1", "\x1b]133;A;redraw=1\x07"),
        ("A redraw=last", "\x1b]133;A;redraw=last\x07"),
        ("A after RIS", "\x1bc\x1b]133;A\x07"),
    ];

    /// A 20 by 6 pane showing a line of output, then a prompt that starts with `mark` and
    /// runs onto a second row, where the cursor is left.
    fn at_a_prompt(mark: &str) -> Terminal {
        let mut terminal = Terminal::new(20, 6, 100).unwrap();
        // The mark's own sequence goes where the prompt starts, after the output, but a
        // reset in it has to come before the output it would otherwise clear.
        let (reset, mark) = match mark.strip_prefix("\x1bc") {
            Some(mark) => ("\x1bc", mark),
            None => ("", mark),
        };
        terminal.write(format!("{reset}output\r\n{mark}$ first\r\nsecond").as_bytes());
        terminal
    }

    #[test]
    fn a_resize_keeps_every_row_of_a_marked_prompt() {
        for (name, mark) in PROMPT_MARKS {
            for (cols, rows) in [(15, 6), (30, 6), (20, 2), (20, 10)] {
                let mut terminal = at_a_prompt(mark);
                terminal.resize(cols, rows).unwrap();
                assert_eq!(
                    lines(&terminal),
                    ["output", "$ first", "second"],
                    "133;{name}, resized to {cols} by {rows}"
                );
            }
        }
    }

    /// Ctrl-L at a prompt and `clear` send these bytes.
    #[test]
    fn clearing_the_screen_at_a_marked_prompt_keeps_no_more_than_without_the_mark() {
        const CLEAR: &[u8] = b"\x1b[H\x1b[2J";
        let mut unmarked = at_a_prompt("");
        unmarked.write(CLEAR);
        for (name, mark) in PROMPT_MARKS {
            let mut terminal = at_a_prompt(mark);
            terminal.write(CLEAR);
            assert_eq!(
                terminal.text().unwrap(),
                unmarked.text().unwrap(),
                "133;{name}"
            );
        }
    }

    /// ED 22 is a program asking by name for the screen to be kept, mark or no mark.
    #[test]
    fn clearing_the_screen_into_the_history_still_keeps_it() {
        let mut terminal = at_a_prompt("\x1b]133;P\x07");
        terminal.write(b"\x1b[H\x1b[22J");
        assert_eq!(lines(&terminal), ["output", "$ first", "second"]);
    }

    // --- OSC 133 command marks (doc-9 R14; TASK-1.79) -----------------------

    /// The text of every row kept, without the blanks that end it.
    fn lines(terminal: &Terminal) -> Vec<String> {
        let text = terminal.text().unwrap();
        let mut lines: Vec<String> = text.lines().map(|line| line.trim_end().into()).collect();
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        lines
    }

    /// What a program can leave set that a reader of the engine can see, on the screen that is
    /// up.
    fn left_set(terminal: &Terminal) -> String {
        use ghostty_vt::terminal::{Mode, ModeKind};
        let engine = &terminal.engine;
        let dec = [DEC_MODES_OFF, DEC_MODES_ON, &[47, 1047, 1048, 1049]].concat();
        let on: Vec<u16> = dec
            .into_iter()
            .map(|mode| Mode::new(mode, ModeKind::Dec))
            .chain([2, 4, 12, 20].map(|mode| Mode::new(mode, ModeKind::Ansi)))
            .filter(|mode| engine.mode(*mode).unwrap())
            .map(Mode::value)
            .collect();
        format!(
            "{on:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
            engine.active_screen().unwrap(),
            engine.kitty_keyboard_flags().unwrap(),
            engine.cursor_style().unwrap(),
            engine.is_vt_ground().unwrap(),
            engine.fg_color().unwrap(),
            engine.bg_color().unwrap(),
            engine.cursor_color().unwrap(),
            engine.color_palette().unwrap().0 == engine.default_color_palette().unwrap().0,
            (terminal.title(), terminal.cwd(), terminal.reported),
        )
    }

    /// Both screens after the same output, which shows what cannot be read: margins, character
    /// sets, tab stops, the saved cursor and a link.
    fn assert_as_new(mut again: Terminal, what: &str) {
        let mut new = Terminal::new(20, 6, 100).unwrap();
        assert_eq!(left_set(&again), left_set(&new), "{what}");
        assert!(again.take_command_marks().is_empty(), "{what}");
        for screen in ["", "\x1b[?1049h"] {
            // From the top of an empty screen, so that only what was left set can differ.
            let start = format!("{screen}\x1b[2J\x1b[H");
            let output = "a\tb\r\nqqq\x0eqqq\x0f\x1b[9;9Hlow\r\nnext\x1b8home\r\n\r\n\
                          wide enough to wrap at the edge";
            for terminal in [&mut again, &mut new] {
                terminal.write(start.as_bytes());
                assert!(terminal.engine.is_vt_ground().unwrap());
            }
            assert_eq!(left_set(&again), left_set(&new), "{what}, {screen:?}");
            again.write(output.as_bytes());
            new.write(output.as_bytes());
            let (again, new) = (again.screen().unwrap(), new.screen().unwrap());
            assert_eq!(again.rows, new.rows, "{what}, {screen:?}");
            assert_eq!(again.cursor, new.cursor, "{what}, {screen:?}");
            assert_eq!(again.mouse, new.mouse, "{what}, {screen:?}");
        }
    }

    #[test]
    fn started_again_a_terminal_is_as_new_whatever_was_left_set() {
        let every_mode_flipped: String = DEC_MODES_OFF
            .iter()
            .filter(|mode| ![40, 3].contains(*mode))
            .map(|mode| format!("\x1b[?{mode}h"))
            .chain(DEC_MODES_ON.iter().map(|mode| format!("\x1b[?{mode}l")))
            .chain(["\x1b[2h\x1b[4h\x1b[20h\x1b[12l".to_owned()])
            .collect();
        let the_rest = "\x1b[2;4r\x1b[?69h\x1b[3;9s\x1b(0\x1b)0\x0e\x1b[1;4;31;42m\x1b[5 q\
                        \x1b[>5u\x1b[>9u\x1b[3g\x1b[2;3H\x1b7\x1b]8;;https://a.b\x1b\\\
                        \x1b]4;1;#123456\x1b\\\x1b]10;#111111\x1b\\\x1b]11;#222222\x1b\\\
                        \x1b]12;#333333\x1b\\\x1b]2;title\x1b\\\x1b]7;file:///tmp\x1b\\\
                        \x1b]133;A\x1b\\\x1b[?25l";
        for (what, left) in [
            ("nothing", String::new()),
            ("modes", every_mode_flipped.clone()),
            ("the rest", the_rest.to_owned()),
            (
                "on the alternate screen",
                format!("\x1b[?1049h{every_mode_flipped}{the_rest}"),
            ),
            ("by mode 47", format!("\x1b[?47h{the_rest}")),
            ("by mode 1047", format!("\x1b[?1047h{the_rest}")),
            (
                "left behind there",
                format!("\x1b[?1049h{the_rest}\x1b[?1049l"),
            ),
            ("in CSI", "\x1b[1;2".to_owned()),
            ("in an escape", "\x1b".to_owned()),
            ("in a title", "\x1b]2;half".to_owned()),
            ("in a link", "\x1b]8;;https://a.b".to_owned()),
            ("in a mark", "\x1b]133;C".to_owned()),
            ("in DCS", "\x1bP$qm".to_owned()),
            ("in APC", "\x1b_Gf=24".to_owned()),
            (
                "all, in a sequence",
                format!("\x1b[?1049h{every_mode_flipped}{the_rest}\x1b[4"),
            ),
        ] {
            let mut terminal = Terminal::new(20, 6, 100).unwrap();
            terminal.write(left.as_bytes());
            terminal.start_again(20, 6);
            assert_as_new(terminal, what);
        }
        let mut terminal = Terminal::new(20, 6, 100).unwrap();
        terminal.write(b"\xe2\x82");
        terminal.start_again(20, 6);
        assert_as_new(terminal, "in a character");
    }

    #[test]
    fn started_again_a_terminal_has_the_size_it_should_whatever_a_program_made_it() {
        let mut terminal = Terminal::new(20, 6, 100).unwrap();
        terminal.write(b"\x1b[?40h\x1b[?3h");
        assert_eq!(terminal.cols().unwrap(), 132);
        terminal.start_again(20, 6);
        assert_eq!(
            (terminal.cols().unwrap(), terminal.rows().unwrap()),
            (20, 6)
        );
        assert_as_new(terminal, "132 columns");
    }

    #[test]
    fn output_after_starting_again_is_on_the_first_empty_line_under_the_old() {
        for (before, after) in [
            ("", vec!["new"]),
            ("one\r\n", vec!["one", "new"]),
            ("one", vec!["one", "new"]),
            ("one\r\n\r\n\r\n", vec!["one", "new"]),
            // The cursor was left above the last of the output.
            ("one\r\ntwo\x1b[H", vec!["one", "two", "new"]),
            ("1\r\n2\r\n3\r\n4", vec!["1", "2", "3", "4", "new"]),
            (
                "1\r\n2\r\n3\r\n4\r\n5",
                vec!["1", "2", "3", "4", "5", "new"],
            ),
            // With a region set, the bottom row does not scroll by itself.
            ("1\r\n2\r\n3\r\n4\x1b[1;2r", vec!["1", "2", "3", "4", "new"]),
            // What a program drew on the alternate screen goes, as when it leaves by itself.
            ("one\r\n\x1b[?1049hdrawn", vec!["one", "new"]),
            // A row with a background is not empty.
            ("one\r\n\x1b[41m  ", vec!["one", "", "new"]),
        ] {
            let mut terminal = Terminal::new(10, 4, 100).unwrap();
            terminal.write(before.as_bytes());
            terminal.start_again(10, 4);
            terminal.write(b"new");
            assert_eq!(lines(&terminal), after, "{before:?}");
        }
    }

    #[test]
    fn starting_again_keeps_every_rows_identity() {
        let mut terminal = Terminal::new(20, 4, 100).unwrap();
        for i in 0..30 {
            terminal.write(line_feed_bytes(i).as_bytes());
        }
        let oldest = terminal.oldest_row();
        let before = terminal.page(oldest, 30).unwrap();
        terminal.write(b"\x1b[?1049h");
        terminal.start_again(20, 4);
        terminal.write(b"new\r\n");
        assert_eq!(terminal.page(oldest, 30).unwrap(), before);
    }

    #[test]
    fn a_client_is_told_what_starting_again_changed() {
        let mut terminal = Terminal::new(10, 4, 100).unwrap();
        terminal.write(b"one\x1b[?1049h\x1b[?1000h\x1b[?25l");
        let ScreenUpdate::Full { seq, .. } = terminal.changes_since(None).unwrap() else {
            panic!("the first is a whole screen");
        };
        terminal.start_again(10, 4);
        let (alternate_screen, mouse, cursor) = match terminal.changes_since(Some(seq)).unwrap() {
            ScreenUpdate::Full { screen, .. } => {
                (screen.alternate_screen, screen.mouse, screen.cursor)
            }
            ScreenUpdate::Delta {
                alternate_screen,
                mouse,
                cursor,
                ..
            } => (alternate_screen, mouse, cursor),
            ScreenUpdate::Unchanged | ScreenUpdate::Ended { .. } => panic!("it changed"),
        };
        assert!(!alternate_screen && mouse.is_none() && cursor.visible);
        assert_eq!((cursor.x, cursor.y), (0, 1));
    }

    #[test]
    fn output_started_mark_on_osc_133_c() {
        let mut term = Terminal::new(10, 2, 100).unwrap();

        term.write(b"\x1b]133;C\x07");

        assert_eq!(term.take_command_marks(), vec![CommandMark::OutputStarted]);
    }

    #[test]
    fn command_ended_with_its_exit_code_on_osc_133_d() {
        let mut term = Terminal::new(10, 2, 100).unwrap();

        term.write(b"\x1b]133;C\x07\x1b]133;D;0\x07");

        assert_eq!(
            term.take_command_marks(),
            vec![
                CommandMark::OutputStarted,
                CommandMark::Ended { exit_code: Some(0) }
            ]
        );
    }

    #[test]
    fn command_ended_with_no_exit_code_reports_none() {
        // A bare `D` - some shells send this to close an already-open mark
        // with nothing more to say (zsh/fish/bash's own integration
        // scripts all have this path).
        let mut term = Terminal::new(10, 2, 100).unwrap();

        term.write(b"\x1b]133;D\x07");

        assert_eq!(
            term.take_command_marks(),
            vec![CommandMark::Ended { exit_code: None }]
        );
    }

    #[test]
    fn command_ended_with_a_malformed_exit_code_reports_none() {
        // The engine's own OSC parser treats a code it can't read the same
        // way it treats no code at all - verified by test, not assumed, so
        // nothing here needs its own validation beyond trusting the
        // engine's `has_exit_code`.
        let mut term = Terminal::new(10, 2, 100).unwrap();

        term.write(b"\x1b]133;D;abc\x07");

        assert_eq!(
            term.take_command_marks(),
            vec![CommandMark::Ended { exit_code: None }]
        );
    }

    #[test]
    fn command_ended_fires_with_no_preceding_output_started() {
        // The engine enforces no ordering between marks ("shells differ in
        // what they report... handle each event on its own" - the sys
        // crate's own doc comment on the callback type).
        let mut term = Terminal::new(10, 2, 100).unwrap();

        term.write(b"\x1b]133;D;5\x07");

        assert_eq!(
            term.take_command_marks(),
            vec![CommandMark::Ended { exit_code: Some(5) }]
        );
    }

    #[test]
    fn two_output_started_marks_in_a_row_are_both_kept() {
        // A shell may redraw the same prompt more than once (the sys
        // crate's own doc comment: "treat a repeated PROMPT_START as
        // harmless"); this crate passes each mark through rather than
        // deduping - idempotency, if wanted, is for whatever reads
        // `take_command_marks` next, not for this module.
        let mut term = Terminal::new(10, 2, 100).unwrap();

        term.write(b"\x1b]133;C\x07\x1b]133;C\x07\x1b]133;D;7\x07");

        assert_eq!(
            term.take_command_marks(),
            vec![
                CommandMark::OutputStarted,
                CommandMark::OutputStarted,
                CommandMark::Ended { exit_code: Some(7) }
            ]
        );
    }

    #[test]
    fn a_mark_split_across_two_writes_still_resolves() {
        // The real engine's own OSC parser carries a partial sequence's
        // state across two separate `write` calls - exactly the buffering
        // a hand-rolled byte-scanner over the pty stream would have to
        // reimplement for itself (decision-3's own argument for choosing
        // an engine with a real parser in the first place).
        let mut term = Terminal::new(10, 2, 100).unwrap();

        term.write(b"\x1b]133;D;");
        term.write(b"9\x07");

        assert_eq!(
            term.take_command_marks(),
            vec![CommandMark::Ended { exit_code: Some(9) }]
        );
    }

    #[test]
    fn take_command_marks_drains_what_it_returns() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"\x1b]133;C\x07");

        let first = term.take_command_marks();
        let second = term.take_command_marks();

        assert_eq!(first, vec![CommandMark::OutputStarted]);
        assert_eq!(second, vec![]);
    }

    #[test]
    fn a_shell_with_no_prompt_marks_produces_no_command_marks() {
        // AC #4 of the parent, now-split task: nothing is guessed. Plain
        // output with no OSC 133 at all produces an empty queue, not a
        // default or inferred mark.
        let mut term = Terminal::new(10, 2, 100).unwrap();

        term.write(b"ordinary output, no escape sequences\n");

        assert_eq!(term.take_command_marks(), vec![]);
    }

    #[test]
    fn writing_plain_text_produces_one_run() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"hi");

        let screen = term.screen().unwrap();

        assert_eq!(screen.rows[0].len(), 1);
        assert_eq!(screen.rows[0][0].text, "hi");
    }

    #[test]
    fn an_sgr_colour_change_splits_the_row_into_two_runs_with_the_right_fg() {
        // Exactly as wide as the text: a cell the cursor never visits keeps
        // its original default style regardless of the "current" SGR, so a
        // wider row would leave a third, untouched run after "cd".
        let mut term = Terminal::new(4, 1, 100).unwrap();
        term.write(b"ab\x1b[38;2;10;20;30mcd");

        let screen = term.screen().unwrap();
        let runs = &screen.rows[0];

        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].text, "ab");
        assert_eq!(runs[0].style.fg, None);
        assert_eq!(runs[1].text, "cd");
        assert_eq!(
            runs[1].style.fg,
            Some(Rgb {
                r: 10,
                g: 20,
                b: 30
            })
        );
    }

    #[test]
    fn the_cursor_position_is_reported() {
        let mut term = Terminal::new(10, 3, 100).unwrap();
        // Move to row 2, column 3 (1-indexed), then print: the cursor
        // advances one cell to the right of where it printed.
        term.write(b"\x1b[2;3Hx");

        let screen = term.screen().unwrap();

        assert_eq!((screen.cursor.x, screen.cursor.y), (3, 1));
    }

    #[test]
    fn osc_7_sets_the_reported_cwd() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        assert_eq!(term.cwd(), None);

        term.write(b"\x1b]7;file:///tmp/project\x07");

        assert_eq!(term.cwd(), Some("/tmp/project"));
    }

    #[test]
    fn a_file_uri_with_no_host_and_no_path_reports_the_root() {
        let mut term = Terminal::new(10, 2, 100).unwrap();

        term.write(b"\x1b]7;file:///\x07");

        assert_eq!(term.cwd(), Some("/"));
    }

    #[test]
    fn a_file_uri_with_a_host_and_an_empty_path_reports_the_root() {
        let mut term = Terminal::new(10, 2, 100).unwrap();

        term.write(b"\x1b]7;file://host/\x07");

        assert_eq!(term.cwd(), Some("/"));
    }

    #[test]
    fn a_file_uri_with_a_host_and_no_slash_at_all_is_ignored() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"\x1b]7;file:///tmp/first\x07");
        assert_eq!(term.cwd(), Some("/tmp/first"));

        // A host with nothing after it at all - not even a trailing `/` -
        // has no path to take, well-formed or not.
        term.write(b"\x1b]7;file://host\x07");

        assert_eq!(term.cwd(), Some("/tmp/first"));
    }

    #[test]
    fn a_plain_absolute_path_is_accepted_through_osc_1337_current_dir() {
        // OSC 1337 `CurrentDir=` (`iterm2.zig`) carries whatever follows
        // `=` with no validation of its own - ghostty's own test feeds it
        // a bare `"abc123"` - so a plain absolute path through it is a
        // real path the engine supports, not an invented one.
        let mut term = Terminal::new(10, 2, 100).unwrap();

        term.write(b"\x1b]1337;CurrentDir=/tmp/plain\x07");

        assert_eq!(term.cwd(), Some("/tmp/plain"));
    }

    #[test]
    fn a_value_with_another_scheme_is_ignored() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"\x1b]7;file:///tmp/first\x07");
        assert_eq!(term.cwd(), Some("/tmp/first"));

        term.write(b"\x1b]7;http://x/y\x07");

        assert_eq!(term.cwd(), Some("/tmp/first"));
    }

    #[test]
    fn a_relative_path_is_ignored() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"\x1b]7;file:///tmp/first\x07");
        assert_eq!(term.cwd(), Some("/tmp/first"));

        term.write(b"\x1b]7;relative/path\x07");

        assert_eq!(term.cwd(), Some("/tmp/first"));
    }

    #[test]
    fn an_empty_value_is_ignored() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"\x1b]7;file:///tmp/first\x07");
        assert_eq!(term.cwd(), Some("/tmp/first"));

        term.write(b"\x1b]7;\x07");

        assert_eq!(term.cwd(), Some("/tmp/first"));
    }

    #[test]
    fn bad_percent_encoding_is_ignored() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"\x1b]7;file:///tmp/first\x07");
        assert_eq!(term.cwd(), Some("/tmp/first"));

        // `%zz` is not a hex escape.
        term.write(b"\x1b]7;file:///tmp/%zzbad\x07");

        assert_eq!(term.cwd(), Some("/tmp/first"));
    }

    #[test]
    fn a_title_or_folder_reported_again_counts_as_a_report() {
        let mut term = Terminal::new(20, 5, 100).unwrap();
        let title = Reported {
            title: true,
            cwd: false,
        };
        let cwd = Reported {
            title: false,
            cwd: true,
        };
        assert_eq!(term.take_reported(), Reported::default());
        for _ in 0..2 {
            term.write(b"\x1b]2;hello\x07");
            assert_eq!(term.take_reported(), title);
            term.write(b"\x1b]7;file:///tmp\x07");
            assert_eq!(term.take_reported(), cwd);
            term.write(b"plain output");
            assert_eq!(term.take_reported(), Reported::default());
        }
    }

    #[test]
    fn osc_2_sets_the_reported_title() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        assert_eq!(term.title(), "");

        term.write(b"\x1b]2;hello\x07");

        assert_eq!(term.title(), "hello");
    }

    #[test]
    fn entering_and_leaving_the_alternate_screen_is_reported() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        assert!(!term.alternate_screen().unwrap());

        term.write(b"\x1b[?1049h");
        assert!(term.alternate_screen().unwrap());

        term.write(b"\x1b[?1049l");
        assert!(!term.alternate_screen().unwrap());
    }

    /// This task's own follow-up (pull request 133's own review, against this
    /// task's first cut) replaces the claim this test used to make: entering the
    /// alternate screen does **not** retire the primary screen's own rows -
    /// [`Terminal::write`]'s own prune heuristic merely *looked* like it did, by
    /// reading whichever screen's `total_rows` happened to be active rather than
    /// the primary's own (see [`Terminal::prune_anchor`]'s own doc for how
    /// this was confirmed by reading the engine). Every row the primary screen
    /// held before the excursion, and still holds after, keeps the exact same
    /// identity and the exact same content - proved here, not assumed - and
    /// nothing is ever served under any id while the excursion is under way,
    /// since the engine itself cannot serve the primary screen's own content
    /// then (confirmed the same way: `ScreenSet`'s own `active` pointer is the
    /// one thing every read and write dispatches through).
    #[test]
    fn leaving_the_alternate_screen_restores_the_exact_same_row_ids_and_content() {
        let mut term = Terminal::new(10, 3, 1000).unwrap();
        for i in 0..20 {
            term.write(format!("L{i:02}\r\n").as_bytes());
        }
        let top_before = term.top_row().unwrap();
        let oldest_before = term.oldest_row();
        assert!(
            top_before.offset > oldest_before.offset,
            "this test needs real scrollback behind the live screen before entering alt"
        );
        let scrollback_before = term.page(oldest_before, u16::MAX).unwrap();

        term.write(b"\x1b[?1049h"); // enter the alternate screen

        let top_alt = term.top_row().unwrap();
        let oldest_alt = term.oldest_row();
        assert_eq!(
            top_alt, oldest_alt,
            "the alternate screen keeps no scrollback of its own, so the two fields must \
             be the same row there"
        );
        assert_eq!(
            oldest_alt, oldest_before,
            "oldest_row must keep naming the primary screen's own frozen floor while the \
             alternate screen is active - the real floor must not move merely from \
             entering it"
        );
        assert!(term.screen().unwrap().alternate_screen);
        assert!(
            term.page(top_alt, 1).unwrap().rows.is_empty(),
            "nothing may be served under any id while the alternate screen is active - \
             the engine itself cannot address the primary screen's own content then, so \
             serving the alternate screen's own content under a primary id would be \
             exactly the reuse pull request 133's review found"
        );

        term.write(b"\x1b[?1049l"); // leave the alternate screen

        let top_after = term.top_row().unwrap();
        let oldest_after = term.oldest_row();
        assert!(!term.screen().unwrap().alternate_screen);

        assert_eq!(
            top_after, top_before,
            "top_row must come back exactly as it was"
        );
        assert_eq!(
            oldest_after, oldest_before,
            "oldest_row must come back exactly as it was"
        );
        assert_eq!(
            term.page(oldest_after, u16::MAX).unwrap(),
            scrollback_before,
            "every row the primary screen and its scrollback still hold must have the \
             exact same identity and the exact same content as before the excursion"
        );
    }

    /// The review's own second-round finding on pull request 133: `oldest_row` stays
    /// frozen at its own pre-excursion value for the whole excursion, but `top_row`
    /// does **not** - it collapses onto `oldest_row`'s own value the moment the
    /// alternate screen becomes active (not because the live screen's own top row
    /// happens to sit there - it is a side effect of `top_row_of`'s own formula
    /// reading the alternate screen's `total_rows`/`rows` instead of the primary's,
    /// and finding them equal, since the alternate screen keeps no scrollback of its
    /// own), then springs back to exactly its own, unchanged pre-excursion value the
    /// moment the alternate screen stops being active - **true here because this
    /// fixture never resizes; not true in general**, the review's own third round
    /// found, the same shape as round one's own finding (a test's own comment
    /// claiming something false, not its assertions, which are fine for the
    /// scenario this test actually builds). A column-count-changing resize ends the
    /// epoch exactly as it would at any other time, even while the alternate screen
    /// is active, and both fields then report the *new* epoch's own floor instead
    /// of springing back to their pre-excursion ones - the epoch rule, not the
    /// excursion, decides this, proved separately by `a_resize_during_the_
    /// excursion_still_holds_the_epoch_rule_with_nothing_reused`. Measured by the
    /// review as `offset: 18`, then `0`, then `18` again in this exact,
    /// never-resizing fixture. Pinned directly, before/during/after, so the docs
    /// this finding corrected (`Screen::top_row`/`ScreenUpdate::Delta::top_row`'s
    /// own doc, the "Paging backward" contract, and this method's own doc) cannot
    /// drift back to claiming `top_row` is frozen too, or that either field's
    /// spring-back holds across a resize.
    ///
    /// `top_row_of`'s own formula is unchanged by this fix, but this test still has
    /// a real negative control: reverting `Terminal::write`'s pruning inference to
    /// the pre-fix heuristic (the same scratch edit the main fix's own control uses)
    /// makes `rows_scrolled_off` itself jump on entry, which this method reads
    /// directly - so it fails too, just not for the collapse/spring-back reason this
    /// test is named for (confirmed by running it: it fails because `oldest_before`
    /// no longer matches what `top_row`/`oldest_row` report at all once entered, not
    /// because the collapse itself stopped happening). See the evidence comment.
    #[test]
    fn top_row_collapses_onto_oldest_row_during_an_excursion_and_springs_back_on_exit() {
        let mut term = Terminal::new(10, 3, 1000).unwrap();
        for i in 0..20 {
            term.write(format!("L{i:02}\r\n").as_bytes());
        }
        let top_before = term.top_row().unwrap();
        let oldest_before = term.oldest_row();
        assert!(
            top_before.offset > oldest_before.offset,
            "this test needs real scrollback behind the live screen before entering alt"
        );

        term.write(b"\x1b[?1049h"); // enter the alternate screen

        assert_eq!(
            term.top_row().unwrap(),
            oldest_before,
            "top_row must collapse onto oldest_row's own value while the alternate \
             screen is active, not stay at its own pre-excursion value"
        );
        assert_eq!(
            term.oldest_row(),
            oldest_before,
            "oldest_row must not move while the alternate screen is active"
        );

        term.write(b"\x1b[?1049l"); // leave the alternate screen

        assert_eq!(
            term.top_row().unwrap(),
            top_before,
            "top_row must spring back to exactly its own pre-excursion value once the \
             alternate screen is no longer active"
        );
        assert_eq!(
            term.oldest_row(),
            oldest_before,
            "oldest_row still must not have moved, on either side of the excursion"
        );
    }

    /// The review's own reproducer on pull request 133, against this task's first
    /// cut, reproduced directly here: 20 lines into a 10x3 pane, `RowId { epoch: 0,
    /// offset: 18 }` named `"L18"` before entering the alternate screen and `"L00"`
    /// after leaving it - same id, different content, which is exactly what this
    /// type's own invariant (`every_row_id_grows_and_is_never_reused_for_different_
    /// content`) forbids.
    #[test]
    fn an_excursion_into_the_alternate_screen_and_back_never_reuses_a_row_ids_content() {
        let mut term = Terminal::new(10, 3, 1000).unwrap();
        for i in 0..20 {
            term.write(format!("L{i:02}\r\n").as_bytes());
        }
        let id = RowId {
            epoch: 0,
            offset: 18,
        };
        let before = term.page(id, 1).unwrap();
        assert_eq!(
            before.rows.len(),
            1,
            "this id must resolve before the excursion"
        );

        term.write(b"\x1b[?1049h"); // enter the alternate screen
        term.write(b"\x1b[?1049l"); // leave it

        let after = term.page(id, 1).unwrap();
        assert_eq!(
            after.rows, before.rows,
            "a RowId must never resolve to different content across an alternate-screen \
             excursion"
        );
    }

    /// "What it must make true": every row the pane kept before an excursion, kept
    /// through it, is provably unchanged after - paged by identity, twice, over the
    /// whole range (scrollback and the live screen together), not merely spot-checked
    /// at one id.
    #[test]
    fn an_excursion_leaves_every_kept_rows_identity_and_content_exactly_as_it_was() {
        let mut term = Terminal::new(10, 3, 1000).unwrap();
        for i in 0..20 {
            term.write(format!("L{i:02}\r\n").as_bytes());
        }
        let oldest = term.oldest_row();
        let before = term.page(oldest, u16::MAX).unwrap();
        assert!(
            before.rows.len() > 3,
            "this test needs real scrollback behind the live screen"
        );

        term.write(b"\x1b[?1049h");
        term.write(b"\x1b[?1049l");

        assert_eq!(term.oldest_row(), oldest, "the floor itself must not move");
        let after = term.page(oldest, u16::MAX).unwrap();
        assert_eq!(
            after, before,
            "every row the primary screen and its scrollback still hold must keep the \
             same identity and the same content across the excursion"
        );
        // Paging the same range again must agree too - not merely lucky once.
        assert_eq!(term.page(oldest, u16::MAX).unwrap(), after);
    }

    /// The same proof as above, with scrollback genuinely at its configured cap and
    /// real pruning having already happened before the excursion even starts - not
    /// merely "more than zero rows scrolled off" (this test's own first cut fell into
    /// exactly the trap `screens_oldest_row_field_is_the_real_floor_once_pruning_has_
    /// actually_happened`'s own comment names: `scrollback_rows_kept() > 0` is true the
    /// moment more lines than the viewport holds have been written, regardless of
    /// whether the engine's own page-granularity pruning has evicted anything yet - a
    /// small line count or short lines can sit entirely inside one page with nothing
    /// actually retired, found the hard way by the review on this fix, by running the
    /// test's own fixture standalone and finding `oldest_row` stuck at offset `0`
    /// throughout. Reuses that sibling test's own fixture, which does reach a real
    /// eviction, and its own `offset > 0` guard, rather than inventing a new one).
    #[test]
    fn an_excursion_at_the_scrollback_cap_does_not_reuse_any_kept_rows_identity() {
        let mut term = Terminal::new(10, 2, 500).unwrap();
        let line = "x".repeat(60);
        for _ in 0..4000 {
            term.write(format!("{line}\r\n").as_bytes());
        }

        let oldest = term.oldest_row();
        assert!(
            oldest.offset > 0,
            "this test needs real pruning to have already happened, not just an \
             untouched epoch starting at offset 0"
        );
        let before = term.page(oldest, u16::MAX).unwrap();
        assert!(!before.rows.is_empty());

        term.write(b"\x1b[?1049h");
        term.write(b"\x1b[?1049l");

        assert_eq!(
            term.oldest_row(),
            oldest,
            "the real floor must not move merely from the excursion"
        );
        assert_eq!(term.page(oldest, u16::MAX).unwrap(), before);
    }

    /// Output written after returning from the excursion must pick the numbering up
    /// exactly where it left off: one more row pushed into scrollback moves `top_row`
    /// by exactly one, never by a gap and never back onto an id already used.
    #[test]
    fn output_written_after_returning_continues_the_numbering_with_no_gap_or_reuse() {
        let mut term = Terminal::new(10, 3, 1000).unwrap();
        for i in 0..20 {
            term.write(format!("L{i:02}\r\n").as_bytes());
        }
        let top_before = term.top_row().unwrap();

        term.write(b"\x1b[?1049h");
        term.write(b"\x1b[?1049l");

        term.write(b"M00\r\n"); // exactly one more row, written after returning

        let top_after = term.top_row().unwrap();
        assert_eq!(
            top_after.epoch, top_before.epoch,
            "no resize happened - this must still be the same epoch"
        );
        assert_eq!(
            top_after.offset,
            top_before.offset + 1,
            "exactly one more row scrolled into history: top_row must move by exactly \
             one, no gap and no repeat"
        );
        assert!(
            !term
                .page(
                    RowId {
                        epoch: top_after.epoch,
                        offset: top_after.offset - 1,
                    },
                    1
                )
                .unwrap()
                .rows
                .is_empty(),
            "the row immediately before the new top row must be real, contiguous \
             content - the one that just scrolled off"
        );
    }

    /// A column-count-changing resize issued while the alternate screen is active
    /// still ends the epoch for every id issued before it, on either screen - never
    /// remapping one - and the new epoch's own content, once readable again, resolves
    /// the same way twice.
    #[test]
    fn a_resize_during_the_excursion_still_holds_the_epoch_rule_with_nothing_reused() {
        let mut term = Terminal::new(10, 3, 1000).unwrap();
        for i in 0..20 {
            term.write(format!("L{i:02}\r\n").as_bytes());
        }
        let oldest_before_excursion = term.oldest_row();

        term.write(b"\x1b[?1049h"); // enter the alternate screen
        term.resize(6, 3).unwrap(); // column-count change, still on the alternate screen
        let oldest_mid = term.oldest_row();
        assert_eq!(
            oldest_mid.epoch,
            oldest_before_excursion.epoch + 1,
            "a column-count change ends the epoch whichever screen is active"
        );

        term.write(b"\x1b[?1049l"); // leave the alternate screen, same (new) epoch

        let oldest_after = term.oldest_row();
        assert_eq!(
            oldest_after, oldest_mid,
            "leaving the alternate screen alone must never move the floor or bump the \
             epoch again"
        );
        assert!(
            term.page(oldest_before_excursion, 1)
                .unwrap()
                .rows
                .is_empty(),
            "the pre-resize epoch's own floor must stay retired, never reused for the \
             new epoch's content"
        );
        let first_read = term.page(oldest_after, u16::MAX).unwrap();
        assert!(
            !first_read.rows.is_empty(),
            "the new epoch's own floor must resolve to real content now that the \
             primary screen is readable again"
        );
        assert_eq!(
            term.page(oldest_after, u16::MAX).unwrap(),
            first_read,
            "paging the new epoch's own content twice must agree - nothing reused \
             between the two reads"
        );
    }

    /// A column-count-changing resize during the excursion widens the columns
    /// instead, which can make the primary screen's own reflowed `total_rows` come
    /// out *smaller* than whatever it was in the old epoch - proving
    /// [`Terminal::prune_anchor`] really is cleared to `None` on the resize (not
    /// merely left stale), since a stale pre-resize anchor compared against the
    /// new, smaller, post-return total would otherwise read as a further prune and
    /// wrongly push the new epoch's own floor forward past content that is still
    /// there.
    #[test]
    fn a_resize_during_the_excursion_does_not_compare_the_new_epoch_against_the_old_ones_baseline()
    {
        let mut term = Terminal::new(10, 3, 1000).unwrap();
        // Narrow columns: each line wraps into two rows, inflating `total_rows`
        // well past what the same text needs once the columns widen below.
        for i in 0..20 {
            term.write(format!("L{i:02}AAAAAAAAAA\r\n").as_bytes());
        }

        term.write(b"\x1b[?1049h"); // enter the alternate screen
        term.resize(40, 3).unwrap(); // widen the columns: ends the epoch, reflows
        let oldest_mid = term.oldest_row();

        term.write(b"\x1b[?1049l"); // leave the alternate screen, same (new) epoch

        assert_eq!(
            term.oldest_row(),
            oldest_mid,
            "the new epoch's own floor, set the instant the resize ended the old \
             epoch, must not move again merely from returning to the primary screen - \
             nothing on the primary screen can have changed while away"
        );
        assert!(
            !term.page(oldest_mid, 1).unwrap().rows.is_empty(),
            "the new epoch's own floor must still resolve to real content, not read \
             as having been pruned against a different epoch's own total"
        );
    }

    /// Mode 47 - the bare screen toggle, with no cursor save and no implicit clear -
    /// must be no less safe than 1049: the fix keys on which screen is active, not on
    /// which mode number asked for it.
    #[test]
    fn entering_and_leaving_via_mode_47_does_not_reuse_a_row_ids_content() {
        let mut term = Terminal::new(10, 3, 1000).unwrap();
        for i in 0..20 {
            term.write(format!("L{i:02}\r\n").as_bytes());
        }
        let id = term.oldest_row();
        let before = term.page(id, 1).unwrap();

        term.write(b"\x1b[?47h");
        assert!(term.alternate_screen().unwrap());
        term.write(b"\x1b[?47l");
        assert!(!term.alternate_screen().unwrap());

        assert_eq!(term.oldest_row(), id);
        assert_eq!(term.page(id, 1).unwrap(), before);
    }

    /// Mode 1047 - which clears the alternate screen (not the primary) when leaving
    /// it, see `Terminal.zig`'s own `switchScreenMode` - must be no less safe either.
    #[test]
    fn entering_and_leaving_via_mode_1047_does_not_reuse_a_row_ids_content() {
        let mut term = Terminal::new(10, 3, 1000).unwrap();
        for i in 0..20 {
            term.write(format!("L{i:02}\r\n").as_bytes());
        }
        let id = term.oldest_row();
        let before = term.page(id, 1).unwrap();

        term.write(b"\x1b[?1047h");
        assert!(term.alternate_screen().unwrap());
        term.write(b"\x1b[?1047l");
        assert!(!term.alternate_screen().unwrap());

        assert_eq!(term.oldest_row(), id);
        assert_eq!(term.page(id, 1).unwrap(), before);
    }

    /// A full reset (`ESC c`, RIS) issued while on the alternate screen returns to
    /// the primary screen (confirmed by running this, not assumed) and genuinely
    /// clears its scrollback - a real prune, correctly reflected as one, not reuse.
    #[test]
    fn a_full_reset_issued_while_on_the_alternate_screen_returns_to_a_clean_primary_screen() {
        let mut term = Terminal::new(10, 3, 1000).unwrap();
        for i in 0..20 {
            term.write(format!("L{i:02}\r\n").as_bytes());
        }
        term.write(b"\x1b[?1049h"); // enter the alternate screen

        term.write(b"\x1bc"); // RIS, issued while on the alternate screen

        assert!(
            !term.alternate_screen().unwrap(),
            "a full reset must return to the primary screen"
        );
        let oldest = term.oldest_row();
        let top = term.top_row().unwrap();
        assert_eq!(
            oldest, top,
            "a freshly reset screen has nothing behind it yet, the same as any other \
             reset"
        );
        assert!(
            !term.page(oldest, 1).unwrap().rows.is_empty(),
            "the reset screen's own floor must resolve to real content"
        );
    }

    #[test]
    fn a_wide_character_is_marked_wide_and_its_spacer_is_skipped() {
        let mut term = Terminal::new(10, 1, 100).unwrap();
        term.write("好a".as_bytes());

        let screen = term.screen().unwrap();
        let runs = &screen.rows[0];

        let wide_run = runs.iter().find(|r| r.text == "好").unwrap();
        assert_eq!(wide_run.style.wide, Wide::Wide);

        let narrow_run = runs.iter().find(|r| r.text == "a").unwrap();
        assert_eq!(narrow_run.style.wide, Wide::Narrow);
    }

    /// A cell no program wrote, with text after it, is a column the reader
    /// must still count (task 18).
    mod blank_cells {
        use steg_sdk::{Rgb, Row, Wide};

        use super::Terminal;

        /// The rows a fresh ten-column terminal shows after `input`, read
        /// through `screen` and through `page`: the two build rows
        /// separately, so each test must hold for both.
        fn rows_both_ways(input: &str) -> [(&'static str, Vec<Row>); 2] {
            let mut term = Terminal::new(10, 2, 100).unwrap();
            term.write(input.as_bytes());

            let screen = term.screen().unwrap().rows;
            let page = term.page(term.top_row().unwrap(), 2).unwrap().rows;
            let page = page.into_iter().map(|(_, row)| row).collect();

            [("screen", screen), ("page", page)]
        }

        fn texts(row: &Row) -> Vec<&str> {
            row.iter().map(|run| run.text.as_str()).collect()
        }

        #[test]
        fn a_gap_left_by_moving_the_cursor_reads_as_spaces() {
            for (reader, rows) in rows_both_ways("a\x1b[3Cb") {
                assert_eq!(texts(&rows[0]), ["a   b"], "{reader}");
            }
        }

        #[test]
        fn a_gap_before_the_first_text_on_a_row_reads_as_spaces() {
            for (reader, rows) in rows_both_ways("\x1b[2;3Hx") {
                assert_eq!(texts(&rows[1]), ["  x"], "{reader}");
            }
        }

        #[test]
        fn a_gap_after_a_wide_character_keeps_the_next_text_in_its_column() {
            for (reader, rows) in rows_both_ways("好\x1b[2Cb") {
                let row = &rows[0];
                assert_eq!(texts(row), ["好", "  b"], "{reader}");

                // The wide character is two columns, so the gap is columns
                // 2 and 3, and `b` is in column 4.
                assert_eq!(row[0].style.wide, Wide::Wide, "{reader}");
                assert_eq!(row[1].style.wide, Wide::Narrow, "{reader}");
            }
        }

        #[test]
        fn blank_cells_after_the_last_text_are_not_sent() {
            for (reader, rows) in rows_both_ways("hi") {
                assert_eq!(texts(&rows[0]), ["hi"], "{reader}");
            }
        }

        #[test]
        fn a_gap_keeps_its_own_style_not_that_of_the_text_after_it() {
            let palette_red = Rgb {
                r: 204,
                g: 102,
                b: 102,
            };
            for (reader, rows) in rows_both_ways("ab\x1b[31m\x1b[3Ccd") {
                let row = &rows[0];
                assert_eq!(texts(row), ["ab   ", "cd"], "{reader}");
                assert_eq!(row[0].style.fg, None, "{reader}");
                assert_eq!(row[1].style.fg, Some(palette_red), "{reader}");
            }
        }

        #[test]
        fn an_untouched_row_is_exactly_one_empty_run() {
            for (reader, rows) in rows_both_ways("hi") {
                assert_eq!(texts(&rows[1]), [""], "{reader}");
            }
        }
    }

    /// Which of the sixteen colours a cell's colour is, sent beside its RGB.
    mod colour_numbers {
        use steg_sdk::{CellStyle, Rgb, Row, ScreenUpdate};

        use super::{Terminal, expect_delta, expect_full};

        /// The live screen's first row, and the same line read from history
        /// after it has scrolled off.
        fn rows_both_ways(input: &str) -> [(&'static str, Row); 2] {
            let mut term = Terminal::new(10, 2, 100).unwrap();
            let first = term.top_row().unwrap();
            term.write(input.as_bytes());
            let live = term.screen().unwrap().rows.remove(0);
            term.write(b"\x1b[0m\r\n\r\n\r\n");
            assert_ne!(term.top_row().unwrap(), first, "the line is in history");
            let (_, history) = term.page(first, 1).unwrap().rows.remove(0);
            [("live", live), ("history", history)]
        }

        fn numbers(style: &CellStyle) -> [Option<u8>; 3] {
            [style.fg_ansi, style.bg_ansi, style.underline_ansi]
        }

        #[test]
        fn a_colour_chosen_by_number_carries_it_beside_its_rgb() {
            for (number, fg, bg) in [(0, 30, 40), (7, 37, 47), (8, 90, 100), (15, 97, 107)] {
                let input = format!("\x1b[4;{fg};{bg};58;5;{number}mx");
                for (reader, row) in rows_both_ways(&input) {
                    let style = &row[0].style;
                    assert_eq!(numbers(style), [Some(number); 3], "{reader} {number}");
                    assert!(style.fg.is_some(), "{reader} {number}");
                    assert_eq!(style.bg, style.fg, "{reader} {number}");
                    assert_eq!(style.underline_colour, style.fg, "{reader} {number}");
                }
            }
        }

        #[test]
        fn any_other_colour_is_sent_by_value_only() {
            let own = Some(Rgb { r: 1, g: 2, b: 3 });
            let cube_blue = Some(Rgb { r: 0, g: 0, b: 95 });
            let grey = Some(Rgb {
                r: 238,
                g: 238,
                b: 238,
            });
            for (colour, expected) in [("2;1;2;3", own), ("5;17", cube_blue), ("5;255", grey)] {
                let input = format!("\x1b[4;38;{colour};48;{colour};58;{colour}mx");
                for (reader, row) in rows_both_ways(&input) {
                    let style = &row[0].style;
                    assert_eq!(numbers(style), [None; 3], "{reader} {colour}");
                    assert_eq!(style.fg, expected, "{reader} {colour}");
                    assert_eq!(style.bg, expected, "{reader} {colour}");
                    assert_eq!(style.underline_colour, expected, "{reader} {colour}");
                }
            }
            for (reader, row) in rows_both_ways("\x1b[38;5;16mx") {
                assert_eq!(
                    row[0].style.fg_ansi, None,
                    "{reader}: the first above fifteen"
                );
            }
        }

        #[test]
        fn the_default_colours_have_no_number() {
            for (reader, row) in rows_both_ways("x") {
                assert_eq!(numbers(&row[0].style), [None; 3], "{reader}");
            }
        }

        #[test]
        fn a_number_and_the_same_colour_by_value_are_separate_runs() {
            for (reader, row) in rows_both_ways("\x1b[31ma\x1b[38;2;204;102;102mb") {
                assert_eq!(row[0].style.fg, row[1].style.fg, "{reader}");
                assert_eq!(row[0].style.fg_ansi, Some(1), "{reader}");
                assert_eq!(row[1].style.fg_ansi, None, "{reader}");
            }
        }

        /// OSC 4 changes a cell already on the screen, so the row must also
        /// be sent again: read through `changes_since`, as a client is.
        #[test]
        fn a_colour_the_program_changes_loses_its_number_until_it_is_put_back() {
            let mut term = Terminal::new(10, 2, 100).unwrap();
            term.write(b"\x1b[31;42mx");
            let (before, _) = expect_full(term.changes_since(None).unwrap());
            let before = before.rows[0][0].style.clone();
            assert_eq!(numbers(&before), [Some(1), Some(2), None]);

            let mut read = |bytes: &[u8]| {
                let (_, seq) = expect_full(term.changes_since(None).unwrap());
                term.write(bytes);
                let update = term.changes_since(Some(seq)).unwrap();
                let live = if matches!(update, ScreenUpdate::Full { .. }) {
                    expect_full(update).0.rows.remove(0)
                } else {
                    expect_delta(update).remove(0).1
                };
                let first = term.top_row().unwrap();
                let (_, paged) = term.page(first, 1).unwrap().rows.remove(0);
                assert_eq!(live, paged, "both readers agree");
                live[0].style.clone()
            };

            let changed = read(b"\x1b]4;1;rgb:0a/14/1e\x1b\\");
            assert_eq!(numbers(&changed), [None, Some(2), None]);
            assert_eq!(
                changed.fg,
                Some(Rgb {
                    r: 10,
                    g: 20,
                    b: 30
                })
            );

            assert_eq!(read(b"\x1b]104;1\x1b\\"), before);
        }
    }

    #[test]
    fn curly_underline_with_its_own_colour_round_trips() {
        let mut term = Terminal::new(10, 1, 100).unwrap();
        term.write(b"\x1b[4:3m\x1b[58:2::10:20:30mx");

        let screen = term.screen().unwrap();
        let run = &screen.rows[0][0];

        assert_eq!(run.style.underline, Underline::Curly);
        assert_eq!(
            run.style.underline_colour,
            Some(Rgb {
                r: 10,
                g: 20,
                b: 30
            })
        );
    }

    #[test]
    fn decscusr_sets_the_reported_cursor_shape() {
        let mut term = Terminal::new(10, 1, 100).unwrap();
        term.write(b"\x1b[4 q");

        let screen = term.screen().unwrap();

        assert_eq!(screen.cursor.shape, CursorShape::Underline);
    }

    #[test]
    fn a_hyperlink_marks_its_cells_and_nothing_else() {
        let mut term = Terminal::new(20, 1, 100).unwrap();
        term.write(b"\x1b]8;;http://example.com\x1b\\linked\x1b]8;;\x1b\\ plain");

        let screen = term.screen().unwrap();
        let runs = &screen.rows[0];

        let linked = runs.iter().find(|r| r.text.contains("linked")).unwrap();
        assert!(linked.style.link);

        let plain = runs.iter().find(|r| r.text.contains("plain")).unwrap();
        assert!(!plain.style.link);
    }

    #[test]
    fn link_at_returns_the_address_of_a_linked_cell() {
        let mut term = Terminal::new(20, 1, 100).unwrap();
        term.write(b"\x1b]8;;http://example.com\x1b\\hi\x1b]8;;\x1b\\");

        assert_eq!(
            term.link_at(0, 0).unwrap(),
            Some("http://example.com".to_string())
        );
    }

    #[test]
    fn link_at_returns_none_for_a_cell_with_no_link() {
        let mut term = Terminal::new(20, 1, 100).unwrap();
        term.write(b"plain text");

        assert_eq!(term.link_at(0, 0).unwrap(), None);
    }

    #[test]
    fn link_at_grows_its_buffer_for_an_address_longer_than_the_first_try() {
        // Longer than `link_at`'s first, 256-byte buffer, so this only
        // passes if the `OutOfSpace` branch retries with a bigger one.
        let long_uri = format!("http://example.com/{}", "a".repeat(300));
        assert!(long_uri.len() > 256);

        let mut term = Terminal::new(20, 1, 100).unwrap();
        term.write(format!("\x1b]8;;{long_uri}\x1b\\hi\x1b]8;;\x1b\\").as_bytes());

        assert_eq!(term.link_at(0, 0).unwrap(), Some(long_uri));
    }

    #[test]
    fn resize_drains_the_in_band_size_report_event_so_it_does_not_leak_to_the_next_read() {
        use ghostty_vt::terminal::{Mode, ModeKind};

        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.engine
            .set_mode(Mode::new(2048, ModeKind::Dec), true)
            .unwrap();

        term.resize(5, 3).unwrap();

        // `resize` must have drained whatever it queued itself: nothing
        // is left over for a later read of the engine's own queue to see
        // (`Terminal` has no public accessor for it - this module's own
        // test code can reach the private `engine` field directly, which
        // is the only way to observe that the queue, not just this type's
        // own state, ended up empty).
        let leftover: Vec<_> = term.engine.events().collect();
        assert!(
            leftover.is_empty(),
            "resize must drain what it queues itself, not leave it for the next write/resize \
             to see: {leftover:?}"
        );
    }

    #[test]
    fn a_question_steg_can_answer_is_answered() {
        for (question, reply) in [
            ("\x1b[5n", "\x1b[0n"),
            ("\x1b[2;4H\x1b[6n", "\x1b[2;4R"),
            ("\x1b[2;4H\x1b[?6n", "\x1b[?2;4;1R"),
            ("\x1b[c", "\x1b[?62;22c"),
            ("\x1b[>c", "\x1b[>1;10;0c"),
            ("\x1b[=c", "\x1bP!|00000000\x1b\\"),
            ("\x1b[18t", "\x1b[8;3;10t"),
            ("\x1b[?2048h", "\x1b[48;3;10;0;0t"),
        ] {
            let mut term = Terminal::new(10, 3, 100).unwrap();
            term.write(question.as_bytes());
            let replies = String::from_utf8(term.take_replies()).unwrap();
            assert_eq!(replies, reply, "{question:?}");
            assert_eq!(term.take_replies(), b"", "{question:?} is answered once");
        }
    }

    // --- The keyboard protocol's stacks (R2) ------------------------------

    fn engine_flags(terminal: &Terminal) -> u8 {
        terminal.engine.kitty_keyboard_flags().unwrap().bits()
    }

    fn kept_flags(terminal: &Terminal) -> u8 {
        terminal
            .keyboard
            .flags(terminal.alternate_screen().unwrap())
    }

    /// The engine runs a C0 control, and ignores DEL, between `ESC` and what follows, and the
    /// sequence goes on: a request split that way counts here too.
    #[test]
    fn a_control_between_esc_and_the_bracket_does_not_lose_a_request() {
        for byte in [0x00, 0x07, 0x0a, 0x0d, 0x17, 0x19, 0x1c, 0x1f, 0x7f] {
            let mut terminal = Terminal::new(80, 24, 100).unwrap();
            terminal.write(&[0x1b, byte, b'[', b'>', b'1', b'u']);
            assert_eq!(engine_flags(&terminal), 1, "{byte:#x}");
            assert!(terminal.disambiguates_keys(), "{byte:#x}");
        }
        for byte in [0x18, 0x1a] {
            let mut terminal = Terminal::new(80, 24, 100).unwrap();
            terminal.write(&[0x1b, byte, b'[', b'>', b'1', b'u']);
            assert_eq!(engine_flags(&terminal), 0, "{byte:#x}");
            assert!(!terminal.disambiguates_keys(), "{byte:#x}");
        }
    }

    /// One piece of a run: mostly requests, some of them ones the engine ignores, among
    /// changes of screen, resets and text.
    fn keyboard_output(random: &mut Lcg) -> String {
        let flags = random.range(0, 40);
        match random.range(0, 16) {
            0 => format!("\x1b[>{flags}u"),
            1 => "\x1b[>u".into(),
            2 => format!("\x1b[>{flags};1u"),
            3 => format!("\x1b[<{}u", random.range(0, 11)),
            4 => "\x1b[<u".into(),
            5 => format!("\x1b[={flags}u"),
            6 => format!("\x1b[={flags};{}u", random.range(0, 5)),
            7 => "\x1b[=u".into(),
            8 => format!("\x1b[={flags};2;9u"),
            9 => [
                "\x1b[?1049h",
                "\x1b[?1049l",
                "\x1b[?47h",
                "\x1b[?47l",
                "\x1b[?1047h",
                "\x1b[?1047l",
            ][random.range(0, 6)]
            .into(),
            10 if random.percent(30) => "\x1bc".into(),
            11 => "\x1b[!p\x1b[u\x1b[?u".into(),
            12 => [
                "\x1b[>1:1u",
                "\x1b[>1 u",
                "\x1b[?>1u",
                "\x1b]0;\x1b[>1u",
                "\x1bP\x1b[>3u",
            ][random.range(0, 5)]
            .into(),
            13 => format!("\x1b[>{flags}\x18u"),
            14 => format!("\x1b[>;{flags}u"),
            _ => "text\r\n".into(),
        }
    }

    #[test]
    fn the_kept_flags_agree_with_the_engines_over_generated_runs() {
        for seed in 0..200 {
            let mut random = Lcg::new(seed);
            let mut terminal = Terminal::new(20, 6, 100).unwrap();
            let mut sent = String::new();
            for _ in 0..60 {
                let piece: String = (0..random.range(1, 4))
                    .map(|_| keyboard_output(&mut random))
                    .collect();
                let split = random.range(0, piece.len() + 1);
                terminal.write(&piece.as_bytes()[..split]);
                terminal.write(&piece.as_bytes()[split..]);
                sent.push_str(&piece);
                assert_eq!(
                    kept_flags(&terminal),
                    engine_flags(&terminal),
                    "seed {seed}: {sent:?}"
                );
            }
        }
    }

    #[test]
    fn a_request_split_across_two_writes_is_applied() {
        let request = b"\x1b[=1;1u";
        for split in 0..=request.len() {
            let mut terminal = Terminal::new(20, 6, 100).unwrap();
            terminal.write(&request[..split]);
            terminal.write(&request[split..]);
            assert!(terminal.keyboard.in_force(false, None), "{split}");
        }
    }

    #[test]
    fn a_request_is_applied_to_the_screen_that_is_up_where_it_ends() {
        let mut terminal = Terminal::new(20, 6, 100).unwrap();

        terminal.write(b"\x1b[>1u\x1b[?1049h\x1b[>5u\x1b[?1049l\x1b[>3u\x1b[<1u");

        assert_eq!(terminal.keyboard.flags(false), 1);
        assert_eq!(terminal.keyboard.flags(true), 5);
    }

    #[test]
    fn started_again_a_terminal_keeps_nothing_of_what_was_asked() {
        let mut terminal = Terminal::new(20, 6, 100).unwrap();
        terminal.write(b"\x1b[>1u\x1b[?1049h\x1b[>1u");

        terminal.start_again(20, 6);

        assert_eq!(terminal.keyboard, crate::keyboard::Keyboard::default());
    }

    #[test]
    fn a_question_about_what_steg_does_not_do_is_not_answered() {
        for (question, about) in [
            (
                "\x1b]10;?\x07\x1b]11;?\x07\x1b]12;?\x07",
                "the main colours",
            ),
            (
                "\x1b]11;#102030\x07\x1b]11;?\x07",
                "a colour the program set",
            ),
            ("\x1b]4;1;?\x07", "a palette colour"),
            ("\x1b]21;foreground=?\x07", "a colour, asked kitty's way"),
            ("\x1b[?996n", "a light or a dark window"),
            ("\x1b]52;c;?\x07", "the clipboard"),
            (
                "\x1b]5522;type=read;dGV4dC9wbGFpbg==\x1b\\",
                "the clipboard, asked kitty's way",
            ),
            ("\x1b_Gi=1,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\", "pictures"),
            ("\x1b[14t\x1b[16t", "pixels"),
        ] {
            let mut term = Terminal::new(10, 3, 100).unwrap();
            term.write(question.as_bytes());
            let replies = String::from_utf8(term.take_replies()).unwrap();
            assert_eq!(replies, "", "{about}");
            assert_eq!(term.take_copy(), None, "{about}");
        }
    }

    /// An OSC 52 request naming `destination` and carrying `payload` as it stands.
    fn osc_52(destination: &str, payload: &str) -> Vec<u8> {
        format!("\x1b]52;{destination};{payload}\x07").into_bytes()
    }

    #[test]
    fn an_osc_52_copy_is_taken_once_whatever_destination_it_names() {
        for destination in ["c", "s", "p", ""] {
            let mut term = Terminal::new(20, 3, 100).unwrap();
            term.write(&osc_52(destination, "aGVsbG8="));

            assert_eq!(
                term.take_copy().as_deref(),
                Some("hello"),
                "{destination:?}"
            );
            assert_eq!(term.take_copy(), None, "{destination:?}");
        }
    }

    #[test]
    fn a_copy_keeps_its_text_exactly() {
        let mut term = Terminal::new(20, 3, 100).unwrap();
        // "  one\n\ttwo é ✓ 🦀\r\n  "
        term.write(&osc_52("c", "ICBvbmUKCXR3byDDqSDinJMg8J+mgA0KICA="));

        assert_eq!(
            term.take_copy().as_deref(),
            Some("  one\n\ttwo é ✓ 🦀\r\n  ")
        );
    }

    #[test]
    fn a_request_with_no_text_leaves_the_waiting_copy_alone() {
        for (payload, about) in [
            ("", "an empty request"),
            ("not base64!", "bad base64"),
            ("//4=", "bad UTF-8"),
        ] {
            let mut term = Terminal::new(20, 3, 100).unwrap();
            term.write(&osc_52("c", payload));
            assert_eq!(term.take_copy(), None, "{about}");

            term.write(&osc_52("c", "aGVsbG8="));
            term.write(&osc_52("c", payload));
            assert_eq!(term.take_copy().as_deref(), Some("hello"), "{about}");
        }
    }

    #[test]
    fn the_later_of_two_copies_is_the_one_taken() {
        let mut term = Terminal::new(20, 3, 100).unwrap();
        term.write(&osc_52("c", "Zmlyc3Q="));
        term.write(&osc_52("p", "c2Vjb25k"));

        assert_eq!(term.take_copy().as_deref(), Some("second"));
        assert_eq!(term.take_copy(), None);
    }

    #[test]
    fn a_terminal_started_again_has_no_copy_to_take() {
        let mut term = Terminal::new(20, 3, 100).unwrap();
        term.write(&osc_52("c", "aGVsbG8="));
        term.start_again(20, 3);
        assert_eq!(term.take_copy(), None);

        // A request the ended program never finished.
        term.write(b"\x1b]52;c;aGVsbG8=");
        term.start_again(20, 3);
        assert_eq!(term.take_copy(), None);
    }

    #[test]
    fn the_debug_of_a_waiting_copy_holds_none_of_its_text() {
        let mut term = Terminal::new(20, 3, 100).unwrap();
        term.write(&osc_52("c", "aHVudGVyMg=="));

        let shown = format!("{:?}", term.copy);

        assert_eq!(shown, "Some(CopiedText(7 bytes))");
        assert!(!format!("{term:?}").contains("hunter2"));
        assert_eq!(term.take_copy().as_deref(), Some("hunter2"));
    }

    /// The answer to `CSI ? u` to each write in turn (R1).
    fn protocol_answers(terminal: &mut Terminal, output: &str) -> String {
        terminal.write(output.as_bytes());
        String::from_utf8(terminal.take_replies()).unwrap()
    }

    #[test]
    fn a_program_that_asks_about_the_keyboard_protocol_is_told_level_1_or_none() {
        for (output, reply) in [
            ("\x1b[?u", "\x1b[?0u"),
            ("\x1b[>1u\x1b[?u", "\x1b[?1u"),
            ("\x1b[>31u\x1b[?u", "\x1b[?1u"),
            ("\x1b[>2u\x1b[?u", "\x1b[?0u"),
            ("\x1b[>1u\x1b[<u\x1b[?u", "\x1b[?0u"),
            ("\x1b[?u\x1b[>1u", "\x1b[?0u"),
            // The screen that is up where the question is asked, not where the output ends.
            ("\x1b[>1u\x1b[?u\x1b[?1049h", "\x1b[?1u"),
            ("\x1b[?1049h\x1b[>1u\x1b[?u\x1b[?1049l", "\x1b[?1u"),
        ] {
            let mut terminal = Terminal::new(10, 3, 100).unwrap();
            assert_eq!(protocol_answers(&mut terminal, output), reply, "{output:?}");
        }
    }

    #[test]
    fn a_resize_reports_the_new_size_to_a_program_that_asked_for_reports() {
        let mut term = Terminal::new(10, 3, 100).unwrap();
        term.resize(12, 4).unwrap();
        assert_eq!(term.take_replies(), b"", "not asked for");
        term.write(b"\x1b[?2048h");
        term.take_replies();

        term.resize(20, 5).unwrap();

        assert_eq!(term.take_replies(), b"\x1b[48;5;20;0;0t");
    }

    #[test]
    fn a_new_program_is_not_sent_what_the_last_one_was_owed() {
        let mut term = Terminal::new(10, 3, 100).unwrap();
        term.write(b"\x1b[?2048h\x1b[6n");

        term.start_again(20, 5);

        assert_eq!(term.take_replies(), b"");
    }

    #[test]
    fn resizing_changes_the_reported_size_and_reflows_text() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        assert_eq!((term.cols().unwrap(), term.rows().unwrap()), (10, 2));

        term.write(b"\x1b[?7h0123456789");
        term.resize(5, 4).unwrap();

        assert_eq!((term.cols().unwrap(), term.rows().unwrap()), (5, 4));

        let screen = term.screen().unwrap();
        assert_eq!(screen.rows[0][0].text, "01234");
        assert_eq!(screen.rows[1][0].text, "56789");
    }

    #[test]
    fn growing_only_the_columns_keeps_the_text_readable_at_the_new_width() {
        let mut term = Terminal::new(5, 2, 100).unwrap();
        term.write(b"\x1b[?7h01234");

        term.resize(10, 2).unwrap();

        assert_eq!((term.cols().unwrap(), term.rows().unwrap()), (10, 2));
        let screen = term.screen().unwrap();
        assert_eq!(screen.rows[0][0].text, "01234");
    }

    #[test]
    fn shrinking_only_the_columns_reflows_the_text() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"\x1b[?7h0123456789");

        term.resize(5, 2).unwrap();

        assert_eq!((term.cols().unwrap(), term.rows().unwrap()), (5, 2));
        let screen = term.screen().unwrap();
        assert_eq!(screen.rows[0][0].text, "01234");
        assert_eq!(screen.rows[1][0].text, "56789");
    }

    #[test]
    fn growing_only_the_rows_keeps_the_text_readable_at_the_new_height() {
        let mut term = Terminal::new(5, 2, 100).unwrap();
        term.write(b"\x1b[?7h01234");

        term.resize(5, 5).unwrap();

        assert_eq!((term.cols().unwrap(), term.rows().unwrap()), (5, 5));
        let screen = term.screen().unwrap();
        assert_eq!(screen.rows[0][0].text, "01234");
    }

    #[test]
    fn shrinking_only_the_rows_keeps_the_active_lines_text() {
        let mut term = Terminal::new(5, 4, 100).unwrap();
        term.write(b"\x1b[?7h01234\r\n56789");

        term.resize(5, 2).unwrap();

        assert_eq!((term.cols().unwrap(), term.rows().unwrap()), (5, 2));
        let screen = term.screen().unwrap();
        assert_eq!(screen.rows[0][0].text, "01234");
        assert_eq!(screen.rows[1][0].text, "56789");
    }

    // --- AC #1: a configurable scrollback limit, with the real count kept reported ---

    #[test]
    fn scrollback_rows_kept_grows_as_lines_are_fed_in() {
        let mut term = Terminal::new(10, 2, 500).unwrap();
        assert_eq!(term.scrollback_rows_kept().unwrap(), 0);

        for i in 0..40 {
            term.write(format!("line{i:03}\r\n").as_bytes());
        }

        // 40 lines into a 2-row viewport: most of them are in scrollback.
        assert!(
            (30..=40).contains(&term.scrollback_rows_kept().unwrap()),
            "expected scrollback to have grown with the lines written: {}",
            term.scrollback_rows_kept().unwrap()
        );
    }

    #[test]
    fn the_configured_limit_keeps_the_real_count_near_itself_once_warmed_up() {
        let mut term = Terminal::new(10, 2, 500).unwrap();
        let line = "x".repeat(60);

        // Many more lines than the 500-line limit, so pruning has
        // happened more than once by the end.
        for _ in 0..4000 {
            term.write(format!("{line}\r\n").as_bytes());
        }

        let kept = term.scrollback_rows_kept().unwrap();
        // Page-granularity pruning only approximates the configured
        // limit, and how loosely depends on how many rows fit in one
        // ~400 KiB page: this task's plan measured a tight 9,434-10,024
        // sawtooth (about +/-6%) around a real 10,000-line limit with
        // realistic line lengths, but a much larger overshoot - several
        // times the limit - at a small configured limit with short
        // lines, because one page then holds far more rows than the
        // limit itself. This test's own 500-line limit with 60-byte
        // lines sits in between: the bound below is generous enough not
        // to be fragile against the engine's exact pruning schedule,
        // while still proving pruning bounds growth at all (4,000 lines
        // were written; nowhere near that many are kept).
        assert!(
            (400..=3500).contains(&kept),
            "expected the retained count to be bounded well under the 4,000 lines written, not {kept}"
        );
    }

    #[test]
    fn the_line_limit_governs_even_past_the_engines_disabled_byte_limit() {
        // `ghostty_vt::terminal::Options::default()`'s byte limit (10 MB)
        // is otherwise still in force alongside the line limit, and "the
        // first limit reached wins" (the engine's own doc comment) -
        // `Terminal::new` disables it so the configured line count is the
        // only limit left. This writes well past 10 MB of content while
        // staying far under a generous line limit: if the byte limit were
        // still active, content would have started pruning around line
        // ~200 (10 MB / ~50,000 bytes per line), long before this test's
        // 300 lines or its 1,000-line configured limit.
        let mut term = Terminal::new(10, 2, 1000).unwrap();
        let line = "x".repeat(50_000);
        for _ in 0..300 {
            term.write(format!("{line}\r\n").as_bytes());
        }

        let kept = term.scrollback_rows_kept().unwrap();
        assert!(
            kept > 250,
            "the byte limit appears to still be in force: only {kept} rows kept"
        );
    }

    /// What a full history loses to larger text, which gives a pane fewer columns
    /// (`choose-the-terminal-font-and-text-size` C3). This records what the engine does today:
    /// it drops rows on the narrowing resize itself, and widening does not bring them back.
    #[test]
    fn narrowing_a_full_history_drops_the_oldest_wrapped_lines_but_no_short_ones() {
        // Each line starts with its number, from 0, and 12,000 of them are written, so the
        // number of lines held is 12,000 less the oldest one's.
        for (length, oldest_written, oldest_at_40, oldest_back_at_80) in
            [(79, 1773, 6445, 6445), (6, 1773, 1773, 1773)]
        {
            let line = |number: u32| format!("{number:06}{}", "x".repeat(length - 6));
            let mut term = Terminal::new(80, 24, 10_000).unwrap();
            for number in 0..12_000 {
                term.write(format!("{}\r\n", line(number)).as_bytes());
            }
            let oldest = |term: &Terminal| {
                let text = term.joined_text().unwrap();
                text.lines().next().unwrap().to_owned()
            };
            assert_eq!(oldest(&term), line(oldest_written), "{length}: as written");

            term.resize(40, 24).unwrap();
            assert_eq!(oldest(&term), line(oldest_at_40), "{length}: at 40");

            term.resize(80, 24).unwrap();
            assert_eq!(
                oldest(&term),
                line(oldest_back_at_80),
                "{length}: back at 80"
            );
        }
    }

    // --- AC #2: every row has an absolute identity that only grows and is never reused ---

    #[test]
    fn every_row_id_grows_and_is_never_reused_for_different_content() {
        let mut term = Terminal::new(10, 2, 50).unwrap();

        // Feed enough numbered lines to prune scrollback at least once,
        // all within one epoch (no resize anywhere near this test).
        for i in 0..3000 {
            term.write(format!("line{i:05}\r\n").as_bytes());
        }

        let floor = term.oldest_row();
        let page = term.page(floor, 1).unwrap();
        assert!(
            !page.rows.is_empty(),
            "the oldest retained row should still answer for its own id"
        );
        let (oldest_id, oldest_row) = page.rows[0].clone();
        assert_eq!(oldest_id, floor);
        let oldest_text: String = oldest_row.iter().map(|run| run.text.as_str()).collect();

        // An id older than the floor (already pruned) is gone, not
        // substituted with whatever now happens to be nearby.
        if oldest_id.offset > 0 {
            let pruned_id = RowId {
                epoch: oldest_id.epoch,
                offset: oldest_id.offset - 1,
            };
            assert!(
                term.page(pruned_id, 1).unwrap().rows.is_empty(),
                "a row older than the floor should be reported gone"
            );
        }

        // Write enough more lines to prune further, past the row that
        // was oldest a moment ago.
        for i in 3000..6000 {
            term.write(format!("line{i:05}\r\n").as_bytes());
        }

        // The previously-oldest row's id must still be gone - never
        // remapped to whatever content now sits at a higher offset.
        assert!(
            term.page(oldest_id, 1).unwrap().rows.is_empty(),
            "a pruned id must never answer with different content later"
        );

        // The id handed to the oldest row now is strictly greater, and
        // its content is different (the id was not reused).
        let new_floor = term.oldest_row();
        assert!(new_floor.offset > oldest_id.offset);
        let new_page = term.page(new_floor, 1).unwrap();
        let new_text: String = new_page.rows[0].1[0].text.clone();
        assert_ne!(new_text, oldest_text);
    }

    /// The wire-facing field, not only the pre-existing `Terminal::oldest_row` method
    /// checked in isolation: with real pruning having actually happened (not merely "more
    /// than zero rows scrolled off"), `Screen::oldest_row` equals the real floor, that row
    /// still answers for itself, and one offset earlier than it is reported gone, not a
    /// partial answer.
    #[test]
    fn screens_oldest_row_field_is_the_real_floor_once_pruning_has_actually_happened() {
        // The same line count, length and configured limit
        // `the_configured_limit_keeps_the_real_count_near_itself_once_warmed_up` already
        // uses to force real pruning: a tiny line count or a small enough configured
        // limit can still fit entirely within one of the engine's own pruning pages
        // (that test's own comment), leaving `oldest_row` at offset `0` with nothing
        // actually retired - confirmed the hard way, by a first version of this test that
        // used `Terminal::new(10, 2, 50)` with 3000 short lines and found exactly that.
        let mut term = Terminal::new(10, 2, 500).unwrap();
        let line = "x".repeat(60);
        for _ in 0..4000 {
            term.write(format!("{line}\r\n").as_bytes());
        }

        let floor = term.oldest_row();
        assert!(
            floor.offset > 0,
            "this test needs real pruning to have already happened, not just an untouched \
             epoch starting at offset 0"
        );

        let screen = term.screen().unwrap();
        assert_eq!(
            screen.oldest_row, floor,
            "Screen's own wire-facing field must be the real floor, not a placeholder"
        );

        assert!(
            !term.page(floor, 1).unwrap().rows.is_empty(),
            "the real floor must still answer for itself"
        );

        let one_before = RowId {
            epoch: floor.epoch,
            offset: floor.offset - 1,
        };
        assert!(
            term.page(one_before, 1).unwrap().rows.is_empty(),
            "one offset earlier than the real floor must be reported gone, never a partial answer"
        );
    }

    #[test]
    fn a_page_spanning_the_seam_between_scrollback_and_the_active_screen_reads_consecutive_rows_in_order()
     {
        // decision-2 section 3 names exactly this seam - a page that
        // starts in scrollback and crosses into the live screen - as the
        // historical bug absolute identity was built to fix (two
        // different moments stitched together at the seam).
        let mut term = Terminal::new(10, 3, 1000).unwrap();
        for i in 0..20 {
            term.write(format!("L{i:02}\r\n").as_bytes());
        }

        let scrollback = term.scrollback_rows_kept().unwrap();
        let viewport_rows = usize::from(term.rows().unwrap());
        let floor = term.oldest_row();
        assert!(
            scrollback >= 2,
            "need at least two scrollback rows before the seam for this test"
        );

        // Two rows before the seam, reading straight through it.
        let start = RowId {
            epoch: floor.epoch,
            offset: floor.offset + scrollback as u64 - 2,
        };
        let max_rows = 2 + viewport_rows as u16;

        let page = term.page(start, max_rows).unwrap();

        assert_eq!(page.rows.len(), usize::from(max_rows));
        for pair in page.rows.windows(2) {
            assert_eq!(pair[0].0.epoch, pair[1].0.epoch);
            assert_eq!(
                pair[1].0.offset,
                pair[0].0.offset + 1,
                "ids across the seam must stay consecutive"
            );
        }

        // The last `viewport_rows` entries are exactly today's active
        // screen, read independently through `screen()`: the two reads
        // must agree row for row across the seam.
        let screen = term.screen().unwrap();
        for i in 0..viewport_rows {
            let (_, page_row) = &page.rows[2 + i];
            assert_eq!(
                *page_row, screen.rows[i],
                "row {i} of the active area should match between page() and screen()"
            );
        }
    }

    /// This task's own proof for `top_row`: a page asked for exactly the rows immediately
    /// before `term.top_row()` returns exactly the rows that scrolled off (no gap, no
    /// repeat - its own row count matches, pruning-free in this test so nothing is lost
    /// along the way), and the row right after the last one it returns is exactly
    /// `screen().rows[0]` - i.e. `top_row` names precisely the live screen's own top row,
    /// contiguous with its own scrollback.
    #[test]
    fn the_rows_immediately_before_top_row_are_exactly_what_scrolled_off_and_are_contiguous_with_the_live_screen()
     {
        let mut term = Terminal::new(10, 3, 1000).unwrap();
        for i in 0..20 {
            term.write(format!("L{i:02}\r\n").as_bytes());
        }

        let top = term.top_row().unwrap();
        let floor = term.oldest_row();
        assert_eq!(
            top.epoch, floor.epoch,
            "no resize happened, so both stay in one epoch"
        );

        let scrolled_off = usize::try_from(top.offset - floor.offset)
            .expect("a small test fixture's own row count fits a usize");
        assert!(
            scrolled_off > 0,
            "this test needs real scrollback behind the live screen for the proof to mean \
             anything"
        );

        let before = term
            .page(
                RowId {
                    epoch: floor.epoch,
                    offset: top.offset - scrolled_off as u64,
                },
                u16::try_from(scrolled_off).expect("this test's own fixture is tiny"),
            )
            .unwrap();
        assert_eq!(
            before.rows.len(),
            scrolled_off,
            "no gap and no repeat: exactly the rows that scrolled off, nothing fewer"
        );

        let screen = term.screen().unwrap();
        let right_after = term.page(top, 1).unwrap();
        assert_eq!(
            right_after.rows[0].1, screen.rows[0],
            "top_row must name exactly the live screen's own top row"
        );
        assert_ne!(
            before.rows.last().unwrap().1,
            screen.rows[0],
            "sanity: the last scrolled-off row and the live screen's own top row must be \
             different content, not the same row read twice"
        );
    }

    #[test]
    fn the_newest_rows_id_resolves_and_one_past_it_is_gone() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"hi");

        let floor = term.oldest_row();
        let total = term.scrollback_rows_kept().unwrap() + usize::from(term.rows().unwrap());
        let newest_offset = floor.offset + total as u64 - 1;

        let newest = RowId {
            epoch: floor.epoch,
            offset: newest_offset,
        };
        assert!(
            !term.page(newest, 1).unwrap().rows.is_empty(),
            "the newest row's own id should resolve"
        );

        let one_past = RowId {
            epoch: floor.epoch,
            offset: newest_offset + 1,
        };
        assert!(
            term.page(one_past, 1).unwrap().rows.is_empty(),
            "one past the newest row should be reported gone, not substituted"
        );
    }

    #[test]
    fn a_page_request_larger_than_what_is_kept_returns_only_what_exists() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"hi");

        let floor = term.oldest_row();
        let total = term.scrollback_rows_kept().unwrap() + usize::from(term.rows().unwrap());

        let page = term.page(floor, u16::MAX).unwrap();

        assert_eq!(
            page.rows.len(),
            total,
            "a page request larger than what is kept must return only what exists, not pad or error"
        );
    }

    // --- task 16 ("a-terminal-to-use-every-day/16-exact-prune-accounting"):
    // confirming `TrackedGridRef`'s own real behaviour by test, not only by
    // reading its doc comment, before `write`/`reanchor`/`reconcile_prune`
    // above rely on it ---

    #[test]
    fn tracked_grid_ref_screen_space_addressing_matches_pages_own_zero_is_oldest_row_formula() {
        let mut term = Terminal::new(10, 3, 1000).unwrap();
        for i in 0..20 {
            term.write(format!("L{i:02}\r\n").as_bytes());
        }
        let floor = term.oldest_row();
        let total = term.engine.total_rows().unwrap();

        for position in 0..total {
            let mut raw_text = String::new();
            for x in 0..3u16 {
                let grid_ref = term
                    .engine
                    .grid_ref(Point::Screen(PointCoordinate {
                        x,
                        y: position as u32,
                    }))
                    .unwrap();
                let mut buf = [' '; 2];
                let n = grid_ref.graphemes(&mut buf).unwrap();
                raw_text.push_str(&buf[..n].iter().collect::<String>());
            }

            let id = RowId {
                epoch: floor.epoch,
                offset: floor.offset + position as u64,
            };
            let page = term.page(id, 1).unwrap();
            let page_text = page.rows[0].1[0].text.clone();

            assert_eq!(
                raw_text, page_text,
                "position {position}: Point::Screen's own addressing must name the same row \
                 Terminal::page does"
            );
        }
    }

    #[test]
    fn a_tracked_grid_ref_follows_its_row_across_a_real_page_eviction_with_an_exact_drop() {
        let mut term = Terminal::new(80, 24, 10_000).unwrap();
        for i in 0..20_000u32 {
            term.write(
                format!("line{i:06}, realistic eighty column width filler text here\r\n")
                    .as_bytes(),
            );
        }
        let total_before = term.engine.total_rows().unwrap() as u64;
        let anchor = term
            .engine
            .track_grid_ref(Point::Screen(PointCoordinate {
                x: 0,
                y: (total_before - 1) as u32,
            }))
            .unwrap();

        // A modest follow-on batch: each line adds exactly one row (well
        // under 80 columns, confirmed by construction), so whatever
        // `total_rows` did not gain, a real eviction took - this task's
        // own ground truth, independent of any bookkeeping this task
        // adds (`write`'s own doc has the full reasoning for why a naive
        // before/after diff cannot be trusted to be this, in general).
        for i in 20_000..20_200u32 {
            term.write(
                format!("line{i:06}, realistic eighty column width filler text here\r\n")
                    .as_bytes(),
            );
        }
        let total_after = term.engine.total_rows().unwrap() as u64;
        let net_change = total_after as i64 - total_before as i64;
        let real_dropped = 200i64 - net_change;
        assert!(
            real_dropped > 0,
            "this fixture must reach a real, partial eviction - found by this task's own \
             probe to hold at this exact cap/line-length/batch-size combination"
        );

        let coord = anchor.point(PointSpace::Screen).unwrap().expect(
            "a modest follow-on batch must not prune the anchored, newest pre-batch row away",
        );
        let measured_dropped = (total_before - 1) as i64 - i64::from(coord.y);

        assert_eq!(
            measured_dropped, real_dropped,
            "the anchor's own position drop must equal exactly how many rows were really \
             pruned, confirmed against ground truth independent of this task's own mechanism"
        );
    }

    #[test]
    fn a_tracked_grid_ref_survives_a_row_only_resize_at_the_same_position() {
        let mut term = Terminal::new(10, 10, 100).unwrap();
        for i in 0..30 {
            term.write(format!("line{i:03}\r\n").as_bytes());
        }
        let total = term.engine.total_rows().unwrap();
        let anchor = term
            .engine
            .track_grid_ref(Point::Screen(PointCoordinate {
                x: 0,
                y: (total - 1) as u32,
            }))
            .unwrap();

        term.resize(10, 3).unwrap(); // rows only: never reflows or prunes

        let coord = anchor.point(PointSpace::Screen).unwrap().unwrap();
        assert_eq!(
            coord.y,
            (total - 1) as u32,
            "a row-only resize must not move an existing row's own position, so an anchor \
             set on it must stay exactly where it was"
        );
    }

    #[test]
    fn a_tracked_grid_ref_stays_bound_to_the_primary_screens_page_list_across_an_alternate_screen_excursion()
     {
        let mut term = Terminal::new(10, 3, 1000).unwrap();
        for i in 0..20 {
            term.write(format!("L{i:02}\r\n").as_bytes());
        }
        let total = term.engine.total_rows().unwrap();
        let anchor = term
            .engine
            .track_grid_ref(Point::Screen(PointCoordinate {
                x: 0,
                y: (total - 1) as u32,
            }))
            .unwrap();
        let before = anchor.point(PointSpace::Screen).unwrap();

        term.write(b"\x1b[?1049h"); // enter the alternate screen
        let during = anchor.point(PointSpace::Screen).unwrap();

        term.write(b"ignored on the alternate screen\r\n");
        let during_after_alt_write = anchor.point(PointSpace::Screen).unwrap();

        term.write(b"\x1b[?1049l"); // leave the alternate screen
        let after = anchor.point(PointSpace::Screen).unwrap();

        assert_eq!(
            before,
            Some(PointCoordinate {
                x: 0,
                y: (total - 1) as u32
            })
        );
        assert_eq!(
            during, before,
            "an anchor set on the primary screen must keep reporting the same position \
             while the alternate screen is active, not go empty or shift"
        );
        assert_eq!(
            during_after_alt_write, before,
            "a write made entirely on the alternate screen must not move an anchor bound \
             to the primary screen's own page list"
        );
        assert_eq!(
            after, before,
            "leaving the alternate screen must not have moved the anchor either, since \
             nothing touched the primary screen while away"
        );
    }

    /// The reviewer's own reproducer on pull request 133's "For the requester"
    /// section, rebuilt here as a permanent regression test: a probe terminal
    /// finds the real eviction boundary first (the same technique, not guessed
    /// at), then one combined `write()` call is fed spanning exactly that
    /// boundary and enough further regrowth to fully mask it under the old
    /// before/after `total_rows` heuristic this task replaces - proving the
    /// id that boundary retires is reported gone, never resolved to the
    /// regrown content that took its place. This task's own negative control
    /// (posted on the pull request) reverts `write`'s own mechanism in a
    /// scratch edit and reruns this exact test to show it fails first, for
    /// the right reason, before the fix.
    #[test]
    fn a_combined_write_spanning_a_real_eviction_and_enough_regrowth_to_mask_it_does_not_reuse_an_id()
     {
        let cols = 10;
        let rows_h = 2;
        let cap = 50;

        // Probe: find the first line index whose own write call actually
        // retires something - `Terminal::write` is already exact for a
        // one-line-at-a-time feed in this sense (no single call spans more
        // than one line's worth of change), so the probe's own floor is
        // trustworthy for finding *where* the boundary is, which is all it
        // is used for.
        let mut probe = Terminal::new(cols, rows_h, cap).unwrap();
        let mut boundary_line = None;
        for i in 0..20_000u32 {
            probe.write(format!("line{i:05}\r\n").as_bytes());
            if probe.oldest_row().offset > 0 {
                boundary_line = Some(i);
                break;
            }
        }
        let boundary_line =
            boundary_line.expect("this fixture must reach a real eviction within 20,000 lines");
        assert!(
            boundary_line > 0,
            "need real content fed before the boundary line itself, so there is a victim id \
             to check"
        );

        // The victim: the real terminal's own oldest row, one line before
        // the boundary - established one line at a time, the same safe
        // granularity the probe above used, so this part is trustworthy.
        let mut term = Terminal::new(cols, rows_h, cap).unwrap();
        for i in 0..boundary_line {
            term.write(format!("line{i:05}\r\n").as_bytes());
        }
        let victim_id = term.oldest_row();
        assert_eq!(
            victim_id,
            RowId {
                epoch: 0,
                offset: 0
            },
            "with nothing retired yet, the victim must be the very first line fed"
        );

        // One combined write() call: the boundary line itself (which
        // retires the victim), immediately followed by enough further
        // lines to regrow total_rows back past where it started - under
        // the old "compare total_rows once before and once after the
        // whole call" heuristic, net growth here would read as "nothing
        // pruned", leaving the victim looking still valid. How many extra
        // lines that takes is found the same safe, one-at-a-time way as
        // the boundary itself, continuing straight on from `probe` -
        // which already holds exactly this fixture's own history up to
        // and including the boundary line - rather than guessed at or
        // oversupplied (this scrollback's own page-granularity pruning is
        // lumpy enough that a merely generous guess either undershoots or
        // prunes far harder than intended, confirmed by running this
        // exact fixture).
        let total_before_combined = term.engine.total_rows().unwrap() as u64;
        let mut extra_lines_needed = 0u64;
        let mut next_extra_line = boundary_line as u64 + 1;
        loop {
            probe.write(format!("line{next_extra_line:05}\r\n").as_bytes());
            next_extra_line += 1;
            extra_lines_needed += 1;
            if probe.engine.total_rows().unwrap() as u64 >= total_before_combined {
                break;
            }
            assert!(
                extra_lines_needed < 1_000_000,
                "must find the regrowth point within a bounded number of lines"
            );
        }

        let mut combined = Vec::new();
        combined.extend_from_slice(format!("line{boundary_line:05}\r\n").as_bytes());
        for i in 0..extra_lines_needed {
            let extra = boundary_line as u64 + 1 + i;
            combined.extend_from_slice(format!("line{extra:05}\r\n").as_bytes());
        }

        term.write(&combined);
        let total_after_combined = term.engine.total_rows().unwrap() as u64;
        assert!(
            total_after_combined >= total_before_combined,
            "this fixture must regrow at least back to where it started, so the masking \
             this test is named for is real, not merely a smaller-than-expected prune \
             (before={total_before_combined}, after={total_after_combined})"
        );

        assert!(
            term.page(victim_id, 1).unwrap().rows.is_empty(),
            "the victim id must be reported gone, never resolved to whatever content the \
             masking regrowth left in its place"
        );
    }

    /// The pull request 135 reviewer's own reproducer, against this task's
    /// first cut: a resize while the alternate screen is active - even one
    /// that changes nothing, so it never bumps the epoch on its own -
    /// clears `Terminal::prune_anchor` and leaves it owed, since the
    /// anchor cannot be placed on the primary screen then. The next piece
    /// that leaves the alternate screen and writes real primary content
    /// in the same call used to reach `Terminal::reconcile_prune` with no
    /// anchor and the alternate screen no longer active, read as "nothing
    /// could have moved" and silently drop the prune that followed - the
    /// reviewer's own scratch probe got an id resolving to `"line00000"`
    /// before and `"line04356"` after, with `rows_scrolled_off` never
    /// having moved at all. Fixed: `Terminal::write_piece` settles the
    /// owed anchor the instant it notices the alternate screen was left,
    /// before any more of that same piece's own bytes reach the primary
    /// screen, so the prune that follows is measured exactly - no epoch
    /// bump needed at all, confirmed below by checking `Terminal::epoch`
    /// stayed exactly as it was.
    #[test]
    fn a_resize_while_the_alternate_screen_is_active_does_not_drop_a_prune_that_follows_in_the_same_piece()
     {
        let cols = 10;
        let rows_h = 2;
        let cap = 50;

        let mut probe = Terminal::new(cols, rows_h, cap).unwrap();
        let mut boundary_line = None;
        for i in 0..20_000u32 {
            probe.write(format!("line{i:05}\r\n").as_bytes());
            if probe.oldest_row().offset > 0 {
                boundary_line = Some(i);
                break;
            }
        }
        let boundary_line =
            boundary_line.expect("this fixture must reach a real eviction within 20,000 lines");

        let mut term = Terminal::new(cols, rows_h, cap).unwrap();
        for i in 0..boundary_line {
            term.write(format!("line{i:05}\r\n").as_bytes());
        }
        let victim_id = term.oldest_row();
        assert!(!term.page(victim_id, 1).unwrap().rows.is_empty());
        let epoch_before = term.epoch;

        term.write(b"\x1b[?1049h"); // enter the alternate screen
        term.resize(cols, rows_h).unwrap(); // a no-op resize, still on the alternate screen
        assert!(
            term.prune_anchor.is_none(),
            "the anchor cannot be placed on the primary screen while the alternate one is \
             active - it must be owed here, not silently dropped or guessed at"
        );

        // One combined write() call: leave the alternate screen, then
        // immediately the line that retires the victim - the reviewer's
        // own shape, the anchor settling and the real prune both inside
        // one piece.
        let mut combined = Vec::new();
        combined.extend_from_slice(b"\x1b[?1049l");
        combined.extend_from_slice(format!("line{boundary_line:05}\r\n").as_bytes());
        term.write(&combined);

        assert_eq!(
            term.epoch, epoch_before,
            "settling the owed anchor exactly, mid-piece, must measure this prune without \
             needing to end the epoch at all"
        );
        assert!(
            term.page(victim_id, 1).unwrap().rows.is_empty(),
            "the victim id must be reported gone, never resolved to the regrown content \
             that took its place"
        );
    }

    /// One of the forms `Terminal::might_leave_the_alternate_screen`'s
    /// own scan does not know, named in its own doc: a leave sequence
    /// split across two of `Terminal::write`'s own internal pieces, so
    /// neither piece's own bytes contain the whole substring the scan
    /// looks for (the `?` lands in the first piece, the digits and `l`
    /// in the second - neither piece has both). Built precisely, not
    /// guessed at: a filler piece sized to land exactly `Terminal::
    /// split_bound`'s own bound bytes in, ending partway through
    /// `"\x1b[?1049l"`. Owed settling cannot catch this (the scan misses
    /// both halves), so the epoch-ending fallback must - the acceptable
    /// trade this task's own plan names for exactly this shape of gap -
    /// and the victim id already live before the split must come out
    /// gone, never resolved to whatever regrew in its place.
    #[test]
    fn a_leave_sequence_split_across_two_pieces_ends_the_epoch_and_never_reuses_an_id() {
        let cols = 10;
        let rows_h = 2;
        let cap = 50;

        let mut probe = Terminal::new(cols, rows_h, cap).unwrap();
        let mut boundary_line = None;
        for i in 0..20_000u32 {
            probe.write(format!("line{i:05}\r\n").as_bytes());
            if probe.oldest_row().offset > 0 {
                boundary_line = Some(i);
                break;
            }
        }
        let boundary_line =
            boundary_line.expect("this fixture must reach a real eviction within 20,000 lines");

        let mut term = Terminal::new(cols, rows_h, cap).unwrap();
        for i in 0..boundary_line {
            term.write(format!("line{i:05}\r\n").as_bytes());
        }
        let victim_id = term.oldest_row();
        assert!(!term.page(victim_id, 1).unwrap().rows.is_empty());
        let epoch_before = term.epoch;

        term.write(b"\x1b[?1049h"); // enter the alternate screen
        term.resize(cols, rows_h).unwrap(); // a no-op resize, still on the alternate screen
        assert!(term.prune_anchor.is_none(), "the anchor must be owed here");

        // Split exactly after the `?`, so neither piece's own bytes
        // contain `?` immediately followed by the digits: the first
        // piece ends in `"\x1b[?"`, the second begins with `"1049l"`.
        let bound = term.split_bound();
        let leave_prefix = b"\x1b[?"; // 3 bytes, in the first piece
        let leave_suffix = b"1049l"; // 5 bytes, starting the second piece
        let filler_len = bound - leave_prefix.len();
        let mut combined = vec![b'\n'; filler_len]; // harmless, still on the alternate screen
        combined.extend_from_slice(leave_prefix);
        combined.extend_from_slice(leave_suffix);
        combined.extend_from_slice(format!("line{boundary_line:05}\r\n").as_bytes());

        // Pin the split itself, not just its intended effect: the first
        // piece must actually end with `leave_prefix` (confirming `bound`
        // still matches what `Terminal::write` itself will chunk by), and
        // the scan must miss both halves - otherwise this test would be
        // proving something other than what its own name says.
        assert!(
            combined[..bound].ends_with(leave_prefix),
            "the split must land exactly after the `?`, inside the leave sequence"
        );
        assert!(
            !Terminal::might_leave_the_alternate_screen(&combined[..bound]),
            "the first piece alone must not trip the scan"
        );
        assert!(
            !Terminal::might_leave_the_alternate_screen(&combined[bound..]),
            "the second piece alone must not trip the scan either - it has no `?` of its own"
        );

        term.write(&combined);

        assert!(
            term.epoch > epoch_before,
            "a leave sequence split across two pieces defeats the scan on both halves - the \
             epoch-ending fallback must catch it instead"
        );
        assert!(
            term.page(victim_id, 1).unwrap().rows.is_empty(),
            "the victim id must be reported gone, never resolved to whatever regrew in its \
             place"
        );
    }

    /// `ESC c` (RIS, a full reset) while an anchor is owed: it returns to
    /// the primary screen (`Terminal.zig`'s own full-reset behaviour,
    /// already confirmed by `a_full_reset_issued_while_on_the_alternate_
    /// screen_returns_to_a_clean_primary_screen`) but carries none of the
    /// digits or the `?` [`Terminal::might_leave_the_alternate_screen`]
    /// looks for, so the scan never matches it - one of the forms its own
    /// doc names as missed, not caught by the optimisation, caught by the
    /// epoch-ending fallback instead. Safe either way: nothing from
    /// before the reset is left to be reused, since a full reset clears
    /// the primary screen's own scrollback outright regardless of this
    /// mechanism.
    #[test]
    fn a_full_reset_while_owed_is_safe() {
        let cols = 10;
        let rows_h = 3;
        let cap = 1000;

        let mut term = Terminal::new(cols, rows_h, cap).unwrap();
        for i in 0..20 {
            term.write(format!("L{i:02}\r\n").as_bytes());
        }
        let victim_id = term.oldest_row();
        assert!(!term.page(victim_id, 1).unwrap().rows.is_empty());
        let epoch_before = term.epoch;

        term.write(b"\x1b[?1049h"); // enter the alternate screen
        term.resize(cols, rows_h).unwrap(); // a no-op resize, still on the alternate screen
        assert!(term.prune_anchor.is_none(), "the anchor must be owed here");

        term.write(b"\x1bc"); // RIS, issued while owed

        assert!(
            !term.alternate_screen().unwrap(),
            "a full reset must return to the primary screen"
        );
        assert!(
            term.epoch > epoch_before,
            "the scan does not know RIS - it carries neither `?` nor these digits - so the \
             epoch-ending fallback must catch this instead"
        );
        assert!(
            term.page(victim_id, 1).unwrap().rows.is_empty(),
            "the victim id must be reported gone, never resolved to the freshly reset \
             screen's own content"
        );
        let new_floor = term.oldest_row();
        assert!(
            !term.page(new_floor, 1).unwrap().rows.is_empty(),
            "the new epoch's own floor must resolve to real content"
        );
    }

    /// What chunking into split-bound-sized pieces actually buys, shown
    /// directly: the exact same bytes - two split bounds' worth, fed
    /// against a pane at the top of its own sawtooth - survive through
    /// the real `Terminal::write` (which chunks them into two safe
    /// pieces) and do not survive fed as one piece via `Terminal::
    /// write_piece` directly (this module's own private helper, called
    /// here only to prove the point, never how production code reaches
    /// it). This is the split bound's own negative control: disabling
    /// the chunking in `Terminal::write` reproduces exactly the "fed as
    /// one piece" arm below failing, which the task's own plan's warning
    /// about page-granularity catch-up eviction predicts.
    #[test]
    fn chunking_into_split_bound_sized_pieces_is_what_keeps_the_anchor_alive() {
        let build_warmed_up_pane = || {
            let mut term = Terminal::new(80, 24, 10_000).unwrap();
            let mut total_at_peak = 0usize;
            for i in 0..40_000u32 {
                term.write(
                    format!("line{i:06}, realistic eighty column width filler text here\r\n")
                        .as_bytes(),
                );
                let total = term.engine.total_rows().unwrap();
                if total < total_at_peak {
                    break;
                }
                total_at_peak = total;
            }
            term
        };

        let mut chunked = build_warmed_up_pane();
        let epoch_before = chunked.epoch;
        // Three bounds is more rows than the pane keeps at its fullest.
        let piece = vec![b'\n'; chunked.split_bound() * 3];
        chunked.write(&piece); // the real, public API: chunks internally
        assert_eq!(
            chunked.epoch, epoch_before,
            "the real write() must chunk this into two safe pieces and keep the anchor"
        );

        let mut whole = build_warmed_up_pane();
        let epoch_before = whole.epoch;
        whole.write_piece(&piece); // bypasses chunking entirely
        assert!(
            whole.epoch > epoch_before,
            "the same bytes, fed as one piece with no chunking, must lose the anchor - \
             proving the chunking above is what kept it alive, not mere chance"
        );
    }

    /// `Terminal::split_bound`'s own formula confirmed at its own
    /// boundary, at the worst case this task's own reasoning relies on: a
    /// pane warmed up one line at a time (trustworthy - the same
    /// reasoning `every_row_id_grows_and_is_never_reused_for_different_
    /// content` already relies on for its own floor) to exactly the top
    /// of its own sawtooth (`scrollback_max_lines + rows()` itself - the
    /// instant one more line would prune, found by watching for the
    /// first drop rather than assumed), then fed one piece of exactly
    /// [`Terminal::split_bound`]'s own bytes (each a bare line feed - the
    /// worst case, one new row per byte) must still have the anchor the
    /// real `Terminal::write` sets survive. One byte over is not
    /// asserted either way here - "allowed to lose it", per this task's
    /// own plan - and is covered by the epoch-ending fallback test below,
    /// not left unchecked.
    #[test]
    fn a_piece_sized_exactly_at_the_split_bound_leaves_the_anchor_intact() {
        let mut term = Terminal::new(80, 24, 10_000).unwrap();
        let mut total_at_peak = 0usize;
        for i in 0..40_000u32 {
            term.write(
                format!("line{i:06}, realistic eighty column width filler text here\r\n")
                    .as_bytes(),
            );
            let total = term.engine.total_rows().unwrap();
            if total < total_at_peak {
                break; // the previous write left it at the peak
            }
            total_at_peak = total;
        }
        assert!(
            term.oldest_row().offset > 0,
            "this fixture must reach real pruning before the boundary piece is fed"
        );

        let bound = term.split_bound();
        let epoch_before = term.epoch;
        let floor = term.oldest_row();
        let newest_id_before = RowId {
            epoch: floor.epoch,
            offset: floor.offset + total_at_peak as u64 - 1,
        };

        term.write(&vec![b'\n'; bound]);

        assert_eq!(
            term.epoch, epoch_before,
            "a piece sized exactly at the split bound must not lose the anchor and end the \
             epoch, at the worst case (a pane right at the top of its own sawtooth)"
        );
        assert!(
            !term.page(newest_id_before, 1).unwrap().rows.is_empty(),
            "the row the anchor was set on, immediately before the boundary piece, must \
             still resolve afterward"
        );
    }

    /// The other half of the finding above, at the cap this task's own property tests use (300
    /// lines): many pieces of the split bound in a row keep the anchor there too, since a pane
    /// keeps at least its limit of history (`keep-more-scrollback.R3`) and a piece is at most
    /// half of that and the screen's height.
    #[test]
    fn repeated_split_bound_sized_pieces_keep_the_anchor_at_a_tiny_cap() {
        let mut term = Terminal::new(80, 24, 300).unwrap();
        for i in 0..1_200u32 {
            term.write(
                format!("line{i:06}, realistic eighty column width filler text here\r\n")
                    .as_bytes(),
            );
        }
        assert!(term.oldest_row().offset > 0);

        let bound = term.split_bound();
        let epoch_before = term.epoch;
        let floor_before = term.oldest_row();
        let top_before = term.top_row().unwrap();

        // A hundred of them in one `write` call, which is chunked into bound-sized pieces.
        term.write(&vec![b'\n'; bound * 100]);

        assert_eq!(
            term.epoch, epoch_before,
            "the anchor must outlive every piece, so no id is retired by losing it"
        );
        assert!(
            term.page(floor_before, 1).unwrap().rows.is_empty(),
            "every row from before the growth is pruned"
        );
        assert!(
            term.page(top_before, 1).unwrap().rows.is_empty(),
            "every row from before the growth is pruned, not only the floor"
        );
        let new_floor = term.oldest_row();
        assert!(
            !term.page(new_floor, 1).unwrap().rows.is_empty(),
            "the new floor must resolve to real content"
        );
    }

    /// The epoch-ending fallback this task relies on, forced deliberately:
    /// `Terminal::write` itself never feeds the engine more than
    /// [`Terminal::split_bound`] bytes in one piece (confirmed safe at
    /// exactly that bound by the test above), precisely so the fallback
    /// below is rarely needed in practice - this task's own named,
    /// residual gap is a *single* VT operation whose own parameter is
    /// enormous (Insert Lines or Scroll Up with a huge repeat count,
    /// completing atomically within one short escape sequence, however
    /// small the piece carrying it is), which this mechanism closes by
    /// never depending on observing the engine's state *during* such an
    /// operation - only on whether the anchor is still there *after* it.
    /// `Terminal::write_piece`, this module's own private helper, is
    /// called directly here with a piece far larger than the bound - the
    /// most direct way to prove the fallback itself, independent of
    /// which real VT construct would ever hand it one this large.
    ///
    /// The epoch must move strictly forward - never assumed to be by
    /// exactly one step, since nothing requires it - and no id issued
    /// before the call may resolve to anything after, exactly as a
    /// column-count-changing resize already retires its own prior ids.
    #[test]
    fn a_piece_far_larger_than_the_split_bound_ends_the_epoch_and_retires_every_prior_id() {
        let mut term = Terminal::new(80, 24, 2_000).unwrap();
        for i in 0..5_000u32 {
            term.write(
                format!("line{i:06}, realistic eighty column width filler text here\r\n")
                    .as_bytes(),
            );
        }
        let epoch_before = term.epoch;
        let floor_before = term.oldest_row();
        let top_before = term.top_row().unwrap();
        assert!(
            !term.page(floor_before, 1).unwrap().rows.is_empty(),
            "the pre-piece floor must resolve before the epoch-ending piece is fed"
        );

        let bound = term.split_bound();
        let piece = vec![b'\n'; bound * 20];
        term.write_piece(&piece);

        assert!(
            term.epoch > epoch_before,
            "a piece far larger than the split bound, fed as one piece, must end the epoch \
             at least once"
        );
        assert!(
            term.page(floor_before, 1).unwrap().rows.is_empty(),
            "an id from before the epoch-ending piece must be reported gone"
        );
        assert!(
            term.page(top_before, 1).unwrap().rows.is_empty(),
            "every id from before the epoch-ending piece must be retired, not only the floor"
        );
        let new_floor = term.oldest_row();
        assert_eq!(
            new_floor.epoch, term.epoch,
            "the new floor must belong to whichever epoch write() ended on"
        );
        assert!(
            new_floor.epoch > epoch_before,
            "the new floor must belong to a later epoch than the one this call started in"
        );
        assert!(
            !term.page(new_floor, 1).unwrap().rows.is_empty(),
            "the new epoch's own floor must resolve to real content"
        );
    }

    /// Measured, not argued, for this task's own pull request: how often
    /// the epoch-ending fallback itself fires - as opposed to a
    /// column-count-changing resize's own *deliberate* epoch bump, which
    /// is a different, always-expected mechanism - across a realistic
    /// session at doc-9 R15's own real default (10,000 lines): a large
    /// `cat`, a window resize on the primary screen, and a resize inside
    /// a full-screen program followed by exiting it (this task's own
    /// `TrackedGridRef`-owed window, `Terminal::prune_anchor`'s own
    /// doc). Every epoch change here is asserted to be exactly the
    /// deliberate kind, at exactly the two resizes that change columns -
    /// the fallback itself never fires once in this whole session.
    #[test]
    fn the_epoch_ending_fallback_does_not_fire_once_in_a_realistic_session() {
        let mut term = Terminal::new(80, 24, 10_000).unwrap();

        let mut buffer = Vec::new();
        let mut i = 0u64;
        while buffer.len() < 10 * 1024 * 1024 {
            buffer.extend_from_slice(
                format!("line{i:010}, eighty column width filler text goes here for realism\r\n")
                    .as_bytes(),
            );
            i += 1;
        }
        let epoch_before_cat = term.epoch;
        term.write(&buffer); // a large `cat`
        assert_eq!(
            term.epoch, epoch_before_cat,
            "a plain, ordinary cat must never bump the epoch at all"
        );

        let epoch_before_primary_resize = term.epoch;
        term.resize(100, 30).unwrap(); // a window resize on the primary screen
        assert_eq!(
            term.epoch,
            epoch_before_primary_resize + 1,
            "a column-count-changing resize must bump the epoch exactly once, deliberately"
        );

        term.write(b"\x1b[?1049h"); // a full-screen program starts
        let epoch_before_fullscreen_resize = term.epoch;
        term.resize(90, 28).unwrap(); // a resize while it is up
        assert_eq!(
            term.epoch,
            epoch_before_fullscreen_resize + 1,
            "a column-count-changing resize must bump the epoch exactly once even while the \
             alternate screen is active, deliberately - the same rule as any other time"
        );

        let epoch_before_exit = term.epoch;
        term.write(b"\x1b[?1049l$ \r\n"); // the program exits, the shell redraws its prompt
        assert_eq!(
            term.epoch, epoch_before_exit,
            "exiting a full-screen program and the shell's own prompt redraw that follows \
             must not fire the epoch-ending fallback - the owed anchor settles exactly, \
             with no epoch bump needed at all"
        );
    }

    /// Test-only byte-by-byte reference: feeds the engine one byte at a
    /// time and infers pruning from a before/after `total_rows` compare,
    /// the shape the rejected draft this task names proposed and this
    /// task's own `write` replaces. Kept only as the differential oracle
    /// below - the standing limit this task names forbids calling
    /// anything like this from production code, and nothing here is
    /// reachable from [`Terminal::write`] or anywhere else it is
    /// reachable.
    ///
    /// Trusted because a single byte can add at most one new row - but
    /// this task's own investigation (the probe behind `a_combined_
    /// write_spanning_a_real_eviction_and_enough_regrowth_to_mask_it_
    /// does_not_reuse_an_id`, above) found that even this one-byte
    /// granularity can still mask a prune, when a single byte's own
    /// scroll event also triggers an eviction within that same engine
    /// operation - so the differential test below compares *resulting
    /// identities and content*, the thing this task's own plan asks for,
    /// never this oracle's own internal counter: a masked prune here
    /// shows up as a disagreement to resolve against what the engine
    /// actually holds live, not as a silent pass.
    struct ByteByByteOracle {
        engine: ghostty_vt::Terminal,
        rows_scrolled_off: u64,
        primary_total_rows: Option<u64>,
    }

    impl ByteByByteOracle {
        fn new(cols: u16, rows: u16, scrollback_lines: usize) -> Self {
            let mut engine = ghostty_vt::Terminal::new(ghostty_vt::terminal::Options {
                cols,
                rows,
                ..ghostty_vt::terminal::Options::default()
            })
            .unwrap();
            engine
                .set_scrollback_max_lines(Some(scrollback_lines))
                .unwrap();
            engine.set_scrollback_max_bytes(None).unwrap();
            Self {
                engine,
                rows_scrolled_off: 0,
                primary_total_rows: None,
            }
        }

        fn write(&mut self, bytes: &[u8]) {
            for &byte in bytes {
                self.engine.vt_write(&[byte]);
                // Drain and discard: this oracle tracks no cwd/title, but
                // the engine's own event queue must still be drained so
                // it never grows unboundedly across many bytes.
                let _ = self.engine.events().count();

                let is_alternate = self
                    .engine
                    .active_screen()
                    .map(|screen| screen == EngineScreen::Alternate)
                    .unwrap_or(false);
                if is_alternate {
                    continue;
                }
                let Ok(after) = self.engine.total_rows() else {
                    continue;
                };
                let after = after as u64;
                if let Some(before) = self.primary_total_rows
                    && after < before
                {
                    self.rows_scrolled_off += before - after;
                }
                self.primary_total_rows = Some(after);
            }
        }

        fn oldest_offset(&self) -> u64 {
            self.rows_scrolled_off
        }

        /// Reads one row's own rendered text at absolute `offset`,
        /// mirroring `Terminal::page`'s own addressing exactly (`position
        /// = offset - rows_scrolled_off`) - `None` when `offset` is
        /// outside the currently kept range.
        fn read_row_text(&self, offset: u64, cols: u16) -> Option<String> {
            let total = self.engine.total_rows().ok()? as u64;
            if offset < self.rows_scrolled_off {
                return None;
            }
            let position = offset - self.rows_scrolled_off;
            if position >= total {
                return None;
            }
            let mut text = String::new();
            for x in 0..cols {
                let grid_ref = self
                    .engine
                    .grid_ref(Point::Screen(PointCoordinate {
                        x,
                        y: position as u32,
                    }))
                    .ok()?;
                let mut buf = [' '; 8];
                let n = grid_ref.graphemes(&mut buf).ok()?;
                text.push_str(&buf[..n].iter().collect::<String>());
            }
            Some(text)
        }
    }

    /// The differential test this task's own plan calls for: the same
    /// input, fed through both the real anchor-based `Terminal::write`
    /// and the test-only byte-by-byte reference above, checked for
    /// agreement at every checkpoint - every row either side currently
    /// keeps.
    ///
    /// **Found by running this exact test, not assumed**: the two do not
    /// always agree, and the reference, not the real mechanism, is the
    /// one that is wrong when they diverge. The oracle's own masking
    /// limit (`ByteByByteOracle`'s own doc) can still fire even at one-
    /// byte granularity, confirmed here directly, and because the
    /// oracle's own floor accumulates (the same shape `rows_scrolled_off`
    /// itself has), one masked byte does not merely misname one row - it
    /// shifts *every* row the oracle reports from that point on by the
    /// same constant amount, which is why this checks the shift itself
    /// (`oracle floor` vs the real mechanism's own, both compared against
    /// ground truth), not a per-row count that would scale with however
    /// many rows happen to be kept. So this test's own ground truth is
    /// independent of either mechanism's bookkeeping - the generator's
    /// own deterministic content, `line_rendered_text(offset)`, true for
    /// every offset in this fixture because it never resizes (one epoch,
    /// offset equals feed index exactly throughout) - and checks: the
    /// real mechanism matches that ground truth at every offset, always
    /// (no drift tolerated, ever); the oracle's own floor, compared
    /// against the real mechanism's own (both ultimately checked against
    /// the same ground truth), only ever drifts by a small, bounded
    /// amount, and never shrinks back down once drifted (a cumulative
    /// bookkeeping error, not a transient one) - consistent with "exact
    /// only up to one row per eviction event", not unbounded. Reported on
    /// this task's own pull request: the final drift this fixture's own
    /// seed produced.
    #[test]
    fn the_anchor_based_write_matches_a_byte_by_byte_reference_at_every_checkpoint() {
        let cols = 30u16;
        let rows_h = 8u16;
        let cap = 300usize;
        let mut rng = Lcg::new(0xD1FF_0001_A11C_E000);

        let mut real = Terminal::new(cols, rows_h, cap).unwrap();
        let mut oracle = ByteByByteOracle::new(cols, rows_h, cap);

        let mut next_feed_index = 0u64;
        let total_lines = 2_500u64;
        let mut step = 0usize;
        let mut max_drift_seen = 0i64;

        while next_feed_index < total_lines {
            step += 1;
            let lines_this_chunk = rng.range(1, 40) as u64;
            let mut bytes = Vec::new();
            for _ in 0..lines_this_chunk {
                if next_feed_index >= total_lines {
                    break;
                }
                bytes.extend_from_slice(line_feed_bytes(next_feed_index).as_bytes());
                next_feed_index += 1;
            }
            if bytes.is_empty() {
                continue;
            }

            real.write(&bytes);
            oracle.write(&bytes);

            let real_floor = real.oldest_row();
            let oracle_floor = oracle.oldest_offset();
            let lo = real_floor.offset.max(oracle_floor);
            let real_total = real.engine.total_rows().unwrap() as u64;
            // Never past `next_feed_index`: the live screen's own current
            // bottom row can be a fresh blank line the cursor just moved
            // to (nothing written there yet), which both sides correctly
            // report as kept but neither has given content matching any
            // fed line - comparing it against ground truth would be
            // comparing against a line that has not been fed yet, not a
            // real disagreement.
            let hi = (real_floor.offset + real_total)
                .min(oracle_floor + oracle.engine.total_rows().map(|t| t as u64).unwrap_or(0))
                .min(next_feed_index);
            for offset in lo..hi {
                let expected = line_rendered_text(offset);
                let real_text = real
                    .page(
                        RowId {
                            epoch: real_floor.epoch,
                            offset,
                        },
                        1,
                    )
                    .unwrap()
                    .rows
                    .first()
                    .map(|(_, row)| row.first().map_or(String::new(), |r| r.text.clone()));
                assert_eq!(
                    real_text.as_deref(),
                    Some(expected.as_str()),
                    "seed 0xD1FF0001A11CE000 step {step} offset {offset}: the real, anchor- \
                     based write must always match this fixture's own ground truth"
                );
            }

            // The oracle's own floor, checked against ground truth by
            // parsing the feed index straight out of its own claimed
            // content at that position - a drift here shifts every row
            // the oracle reports by the same amount, so the floor alone
            // already tells the whole story for this checkpoint.
            if let Some(oracle_floor_text) = oracle.read_row_text(oracle_floor, cols) {
                let parsed: Option<i64> = oracle_floor_text
                    .strip_prefix("line")
                    .and_then(|s| s.parse().ok());
                if let Some(parsed) = parsed {
                    let drift = parsed - oracle_floor as i64;
                    max_drift_seen = max_drift_seen.max(drift.abs());
                }
            }
        }

        assert!(
            max_drift_seen <= 1,
            "seed 0xD1FF0001A11CE000: the byte-by-byte reference's own floor drifted by \
             {max_drift_seen} rows from ground truth over the whole run - this exact, \
             deterministic fixture is observed to hit the oracle's own masking limit exactly \
             once (confirmed by running it), so 1 is the tight bound for this seed, not a \
             loose one: any more would mean either a second masking event this fixture did \
             not have before, or a real regression in the real mechanism this test's own \
             ground-truth check (above, no tolerance at all) would already have caught first"
        );
        println!(
            "the byte-by-byte reference's own floor drifted by at most {max_drift_seen} rows \
             from ground truth over {step} checkpoints (its own known masking limit, not a \
             defect in the real mechanism - see this test's own doc)"
        );
    }

    /// Tracks, for the property tests below, where the *current* epoch's
    /// own floor and the generator's own feed index stood the instant
    /// this epoch began - so a column-count-changing resize that ends the
    /// epoch mid-run does not make checking kept rows against the
    /// generator's own content meaningless, only rebased: this task's
    /// own "checked fresh within the new epoch, not across it" rule.
    struct EpochTracker {
        epoch: u64,
        offset_at_epoch_start: u64,
        feed_index_at_epoch_start: u64,
    }

    impl EpochTracker {
        fn new() -> Self {
            Self {
                epoch: 0,
                offset_at_epoch_start: 0,
                feed_index_at_epoch_start: 0,
            }
        }

        /// Rebases on an epoch change, found by comparing against what
        /// this tracker last saw - never assumed to land exactly on this
        /// chunk's own boundary, since the real mechanism's own epoch-
        /// ending fallback can fire on any of `Terminal::write`'s own
        /// internal pieces, not only at the edges of whatever chunk size
        /// this test's own generator happened to pick. So the new
        /// epoch's own `feed_index_at_epoch_start` is never computed from
        /// `next_feed_index` (which names where the *whole* chunk ends,
        /// not where mid-chunk the epoch actually turned over) - it is
        /// read back from the new epoch's own floor content directly,
        /// the same real, already-proven-correct mechanism every other
        /// check in this test trusts.
        fn rebase_if_needed(&mut self, term: &mut Terminal, next_feed_index: u64) {
            if term.epoch == self.epoch {
                return;
            }
            self.epoch = term.epoch;
            let oldest = term.oldest_row();
            self.offset_at_epoch_start = oldest.offset;
            self.feed_index_at_epoch_start = term
                .page(oldest, 1)
                .unwrap()
                .rows
                .first()
                .and_then(|(_, row)| row.first())
                .and_then(|run| run.text.strip_prefix("line"))
                .and_then(|digits| digits.parse().ok())
                .unwrap_or(next_feed_index);
        }

        fn expected_feed_index_for(&self, offset: u64) -> u64 {
            self.feed_index_at_epoch_start + (offset - self.offset_at_epoch_start)
        }
    }

    /// Checks every row `Terminal::oldest_row` through `Terminal::top_row`
    /// currently names against the line the generator gave it, within the
    /// current epoch (`tracker`'s own doc) - this task's own property, "a
    /// `RowId` never names two different rows' content, and every row the
    /// pane still retains has the identity it was first given", made
    /// concrete and checkable. Does nothing while the alternate screen is
    /// active: nothing can be read from the primary screen then, and
    /// nothing primary-side could have changed anyway.
    fn verify_kept_rows_match_their_generator_content(
        term: &mut Terminal,
        tracker: &mut EpochTracker,
        next_feed_index: u64,
        seed: u64,
        step: usize,
    ) {
        if term.alternate_screen().unwrap() {
            return;
        }
        tracker.rebase_if_needed(term, next_feed_index);

        let oldest = term.oldest_row();
        let top = term.top_row().unwrap();
        assert_eq!(
            oldest.epoch, top.epoch,
            "seed {seed:#x} step {step}: oldest_row/top_row must agree on the current epoch"
        );
        let page = term.page(oldest, u16::MAX).unwrap();
        for (id, row) in &page.rows {
            let expected_feed_index = tracker.expected_feed_index_for(id.offset);
            // The live screen's own current bottom row can be a fresh
            // blank line the cursor just moved to (nothing written there
            // yet, after a trailing `\r\n`) - not a row this epoch has
            // actually given content, so nothing to check it against.
            if expected_feed_index >= next_feed_index {
                continue;
            }
            let text = row.first().map(|run| run.text.as_str()).unwrap_or("");
            let expected_text = line_rendered_text(expected_feed_index);
            assert_eq!(
                text, expected_text,
                "seed {seed:#x} step {step}: row {id:?} must hold the line this epoch's own \
                 addressing says it should, not a reused or stale one"
            );
        }
    }

    /// This task's own three property tests, one driver: numbered lines
    /// at the scrollback cap, fed in randomly sized chunks mixing many
    /// small ones with occasional large ones (so the split bound's own
    /// boundary and realistic 64 KiB-sized pty reads are both exercised),
    /// checked after every single write - optionally with row-count-only
    /// and column-count-changing resizes mixed in at random points, and
    /// optionally with alternate-screen excursions (entering and leaving
    /// mid-stream, including inside the same chunk) mixed in too.
    /// Seeded and deterministic, bounded in total iterations rather than
    /// wall-clock time, and every failure message names the seed and the
    /// step so a failure can be replayed exactly.
    fn run_numbered_lines_property_test(seed: u64, mix_resizes: bool, mix_excursions: bool) {
        let mut rng = Lcg::new(seed);
        let cap = 300usize;
        let mut cols = 20u16;
        let mut rows_h = 5u16;
        let total_lines = 3_000u64;
        let both_mixed_in = mix_resizes && mix_excursions;

        let mut term = Terminal::new(cols, rows_h, cap).unwrap();
        let mut tracker = EpochTracker::new();
        let mut next_feed_index = 0u64;
        let mut step = 0usize;
        let mut in_alt = false;
        let mut resizes_done = 0usize;
        let mut same_chunk_excursions_done = 0usize;
        let mut resizes_while_in_alt_done = 0usize;
        let mut leave_and_write_done = 0usize;

        while next_feed_index < total_lines {
            step += 1;
            let mut bytes = Vec::new();

            // A resize is its own kernel call, never byte content -
            // issued between chunks, not spliced into one. When both
            // mechanisms are mixed in, a resize may land while already on
            // the alternate screen, including a genuine no-op (same cols
            // and rows) - the pull request 135 reviewer's own reproducer,
            // which a resize that always changes something would never
            // reach.
            if mix_resizes && rng.percent(8) {
                let candidate_cols = [20u16, 25, 30, 40][rng.range(0, 4)];
                let candidate_rows = [3u16, 5, 8, 10][rng.range(0, 4)];
                let is_noop = (candidate_cols, candidate_rows) == (cols, rows_h);
                if !is_noop || (both_mixed_in && in_alt && rng.percent(50)) {
                    term.resize(candidate_cols, candidate_rows).unwrap();
                    cols = candidate_cols;
                    rows_h = candidate_rows;
                    resizes_done += 1;
                    if in_alt {
                        resizes_while_in_alt_done += 1;
                    }
                }
            }

            let entered_this_chunk = mix_excursions && !in_alt && rng.percent(12);
            if entered_this_chunk {
                bytes.extend_from_slice(b"\x1b[?1049h");
                in_alt = true;
            }

            let lines_this_chunk = if rng.percent(15) {
                rng.range(60, 200)
            } else {
                rng.range(1, 4)
            };
            for _ in 0..lines_this_chunk {
                if in_alt {
                    bytes.extend_from_slice(b"ignored on the alternate screen\r\n");
                } else {
                    if next_feed_index >= total_lines {
                        break;
                    }
                    bytes.extend_from_slice(line_feed_bytes(next_feed_index).as_bytes());
                    next_feed_index += 1;
                }
            }

            let left_this_chunk = mix_excursions && in_alt && rng.percent(40);
            if left_this_chunk {
                bytes.extend_from_slice(b"\x1b[?1049l");
                in_alt = false;

                // When both mechanisms are mixed in, sometimes keep
                // writing real primary content in the very same piece,
                // right after the mode sequence that leaves the
                // alternate screen - the pull request 135 reviewer's own
                // shape (leave-and-write inside one piece), which a
                // chunk that always ends at the leave sequence would
                // never reach.
                if both_mixed_in && rng.percent(50) {
                    let more_lines = rng.range(1, 10);
                    for _ in 0..more_lines {
                        if next_feed_index >= total_lines {
                            break;
                        }
                        bytes.extend_from_slice(line_feed_bytes(next_feed_index).as_bytes());
                        next_feed_index += 1;
                    }
                    leave_and_write_done += 1;
                }
            }
            if entered_this_chunk && left_this_chunk {
                same_chunk_excursions_done += 1;
            }

            if bytes.is_empty() {
                continue;
            }
            term.write(&bytes);

            verify_kept_rows_match_their_generator_content(
                &mut term,
                &mut tracker,
                next_feed_index,
                seed,
                step,
            );
        }

        if mix_resizes {
            assert!(
                resizes_done > 0,
                "seed {seed:#x}: this run must actually exercise at least one resize"
            );
        }
        if mix_excursions {
            assert!(
                same_chunk_excursions_done > 0,
                "seed {seed:#x}: this run must actually exercise entering and leaving the \
                 alternate screen inside the same chunk at least once"
            );
        }
        if both_mixed_in {
            assert!(
                resizes_while_in_alt_done > 0,
                "seed {seed:#x}: this run must actually exercise a resize while the \
                 alternate screen is active at least once"
            );
            assert!(
                leave_and_write_done > 0,
                "seed {seed:#x}: this run must actually exercise leaving the alternate \
                 screen and writing real primary content in the same piece at least once"
            );
        }
    }

    #[test]
    fn property_numbered_lines_at_the_cap_in_random_chunks_keep_every_identity() {
        run_numbered_lines_property_test(0x5EED_0000_0000_0001, false, false);
    }

    #[test]
    fn property_numbered_lines_with_resizes_mixed_in_keep_every_identity() {
        run_numbered_lines_property_test(0x5EED_0000_0000_0002, true, false);
    }

    #[test]
    fn property_numbered_lines_with_alternate_screen_excursions_mixed_in_keep_every_identity() {
        run_numbered_lines_property_test(0x5EED_0000_0000_0003, false, true);
    }

    /// The fourth combination the pull request 135 review named as
    /// missing: chunking, resizes and alternate-screen excursions all
    /// mixed in together, including a resize landing while the alternate
    /// screen is active (a genuine no-op one among them -
    /// `run_numbered_lines_property_test`'s own doc, above) and leaving
    /// the alternate screen with real primary content following in the
    /// very same piece - the exact shape the review's own reproducer
    /// used, now exercised at random, many times, by a seeded generator
    /// rather than only by the one handwritten regression test.
    #[test]
    fn property_numbered_lines_with_resizes_and_excursions_both_mixed_in_keep_every_identity() {
        run_numbered_lines_property_test(0x5EED_0000_0000_0004, true, true);
    }

    // --- AC #3: what a resize does to row identity ---

    #[test]
    fn a_column_changing_resize_retires_every_id_from_before_it() {
        let mut term = Terminal::new(40, 3, 1000).unwrap();
        for i in 0..3000 {
            term.write(format!("line{i:05}\r\n").as_bytes());
        }
        let id_before = term.oldest_row();
        assert!(!term.page(id_before, 1).unwrap().rows.is_empty());

        term.resize(10, 3).unwrap(); // column count changes: reflows

        assert!(
            term.page(id_before, 1).unwrap().rows.is_empty(),
            "an id from before a column-changing resize must be reported gone, not remapped"
        );
    }

    #[test]
    fn a_row_only_resize_never_retires_an_id() {
        let mut term = Terminal::new(10, 10, 100).unwrap();
        for i in 0..30 {
            term.write(format!("line{i:03}\r\n").as_bytes());
        }
        let id = term.oldest_row();
        let before = term.page(id, 1).unwrap();
        assert!(!before.rows.is_empty());
        let before_text = before.rows[0].1[0].text.clone();

        term.resize(10, 3).unwrap(); // rows only, cols unchanged
        term.resize(10, 20).unwrap(); // rows only, the other direction

        let after = term.page(id, 1).unwrap();
        assert!(
            !after.rows.is_empty(),
            "a row-only resize must not retire this id"
        );
        assert_eq!(before_text, after.rows[0].1[0].text);
    }

    #[test]
    fn a_resize_to_the_same_size_does_not_end_the_epoch() {
        let mut term = Terminal::new(10, 3, 100).unwrap();
        for i in 0..10 {
            term.write(format!("line{i:02}\r\n").as_bytes());
        }
        let id = term.oldest_row();
        let before = term.page(id, 1).unwrap();
        assert!(!before.rows.is_empty());

        term.resize(10, 3).unwrap(); // same cols, same rows: a true no-op

        assert_eq!(
            term.oldest_row(),
            id,
            "a no-op resize must not move the floor or bump the epoch"
        );
        let after = term.page(id, 1).unwrap();
        assert!(
            !after.rows.is_empty(),
            "a no-op resize must not retire this id"
        );
        assert_eq!(before.rows[0].1, after.rows[0].1);
    }

    /// `top_row`/`oldest_row`'s own equivalent of `a_column_changing_resize_retires_every_
    /// id_from_before_it`: a column-count change ends the epoch, so both fields land on
    /// the new epoch together. Whether they also land *equal* to each other depends on
    /// whether any scrollback existed before the resize to reflow forward - this task's
    /// own finding, found wrong by this very test: with no real scrollback beforehand
    /// (`a_column_changing_resize_with_no_prior_scrollback_lands_top_row_and_oldest_row_
    /// equal`, beside this one), the reflowed terminal holds nothing beyond the viewport,
    /// so `total_rows() == visible` and the two fields agree - but ghostty's own reflow
    /// carries *all* prior scrollback forward into the new epoch, not only the viewport,
    /// so when real scrollback already existed, the new epoch starts with that much
    /// history already behind its own `top_row`, and the two fields disagree.
    #[test]
    fn a_column_changing_resize_bumps_both_top_row_and_oldest_rows_epoch_together() {
        let mut term = Terminal::new(40, 3, 1000).unwrap();
        for i in 0..3000 {
            term.write(format!("line{i:05}\r\n").as_bytes());
        }
        let top_before = term.top_row().unwrap();
        let oldest_before = term.oldest_row();

        term.resize(10, 3).unwrap(); // column count changes: ends the epoch

        let top_after = term.top_row().unwrap();
        let oldest_after = term.oldest_row();
        assert_eq!(
            top_after.epoch,
            top_before.epoch + 1,
            "a column-count change must bump top_row's own epoch"
        );
        assert_eq!(
            oldest_after.epoch,
            oldest_before.epoch + 1,
            "a column-count change must bump oldest_row's own epoch too, the same one"
        );
        assert!(
            top_after.offset >= oldest_after.offset,
            "the live screen's own top row can never sit behind the real floor: top {top_after:?}, oldest {oldest_after:?}"
        );
        assert_ne!(
            top_after, oldest_after,
            "this test's own fixture reflows substantial prior scrollback (3000 lines at \
             40 columns) into the narrower 10-column epoch, so real history must already \
             sit behind top_row the instant the new epoch starts - unlike the no-prior-\
             scrollback case beside this test"
        );
    }

    /// The other half of the finding above: with no real scrollback behind the live
    /// screen before a column-changing resize, the reflowed terminal holds nothing beyond
    /// its own viewport the instant the new epoch starts, so `top_row` and `oldest_row`
    /// land equal - the case the task's own original wording described, true only for a
    /// pane with little to no history yet.
    #[test]
    fn a_column_changing_resize_with_no_prior_scrollback_lands_top_row_and_oldest_row_equal() {
        let mut term = Terminal::new(40, 3, 1000).unwrap();
        term.write(b"hi"); // far less than one viewport's worth of content

        term.resize(10, 3).unwrap(); // column count changes: ends the epoch

        let top_after = term.top_row().unwrap();
        let oldest_after = term.oldest_row();
        assert_eq!(
            top_after, oldest_after,
            "with nothing behind the live screen before the resize, the new epoch must \
             start with no history behind top_row either"
        );
    }

    /// `top_row`/`oldest_row`'s own equivalent of `a_row_only_resize_never_retires_an_id`:
    /// a row-count-only resize never ends the epoch (neither field's own `epoch` moves),
    /// `oldest_row`'s own offset stays exactly as it was, but `top_row`'s own offset does
    /// move - the active area's own height changed, so the live screen's own top position
    /// changed with it.
    #[test]
    fn a_row_only_resize_moves_top_row_but_leaves_oldest_rows_offset_exactly_as_it_was() {
        let mut term = Terminal::new(10, 10, 100).unwrap();
        for i in 0..30 {
            term.write(format!("line{i:03}\r\n").as_bytes());
        }
        let oldest_before = term.oldest_row();
        let top_before = term.top_row().unwrap();

        term.resize(10, 3).unwrap(); // rows only, cols unchanged

        let oldest_after = term.oldest_row();
        let top_after = term.top_row().unwrap();
        assert_eq!(
            oldest_after, oldest_before,
            "a row-only resize must not move the floor"
        );
        assert_eq!(
            top_after.epoch, top_before.epoch,
            "a row-only resize must never end the epoch"
        );
        assert_ne!(
            top_after.offset, top_before.offset,
            "the active area's own height changed, so the live screen's own top row must move"
        );

        term.resize(10, 20).unwrap(); // rows only, the other direction

        let oldest_after_second = term.oldest_row();
        let top_after_second = term.top_row().unwrap();
        assert_eq!(
            oldest_after_second, oldest_before,
            "a row-only resize must not move the floor, in either direction"
        );
        assert_ne!(
            top_after_second.offset, top_after.offset,
            "growing the rows again must move top_row's own offset again"
        );
    }

    // --- `copy-a-wrapped-line-as-one-line` R9: which rows wrap ---

    /// Two rows of one line, `abcdefghij` and `klm`, then `end`.
    fn one_wrapped_line() -> Terminal {
        let mut term = Terminal::new(10, 4, 100).unwrap();
        term.write(b"abcdefghijklm\r\nend");
        term
    }

    #[test]
    fn a_screen_lists_the_rows_that_wrap_and_how_far_each_line_runs() {
        let mut term = one_wrapped_line();
        assert_eq!(term.screen().unwrap().wraps, [(0, 10)]);
        assert_eq!(
            expect_full(term.changes_since(None).unwrap()).0.wraps,
            [(0, 10)]
        );

        // A wide character that does not fit leaves a gap, which the line stops short of.
        let mut term = Terminal::new(10, 4, 100).unwrap();
        term.write("abcdefghi\u{4e16}".as_bytes());
        assert_eq!(term.screen().unwrap().wraps, [(0, 9)]);
    }

    #[test]
    fn a_delta_lists_every_wrapping_row_not_only_the_rows_it_carries() {
        let mut term = one_wrapped_line();
        let (_, seq) = expect_full(term.changes_since(None).unwrap());
        term.write(b"!");
        let ScreenUpdate::Delta { rows, wraps, .. } = term.changes_since(Some(seq)).unwrap() else {
            panic!("a delta");
        };
        assert!(rows.iter().all(|(row, _)| *row != 0), "{rows:?}");
        assert_eq!(wraps, [(0, 10)]);
    }

    #[test]
    fn a_change_to_the_list_alone_is_a_delta() {
        let mut term = one_wrapped_line();
        let (_, seq) = expect_full(term.changes_since(None).unwrap());
        // The engine marks a row dirty with each change to its marks that a program can make,
        // so what was last told is changed instead.
        term.last_wraps = vec![(2, 10)];
        let ScreenUpdate::Delta { rows, wraps, .. } = term.changes_since(Some(seq)).unwrap() else {
            panic!("a delta");
        };
        assert!(rows.is_empty(), "{rows:?}");
        assert_eq!(wraps, [(0, 10)]);
    }

    #[test]
    fn a_page_lists_its_rows_that_wrap_by_their_ids() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"abcdefghijklm\r\n1\r\n2\r\n3");
        let oldest = term.oldest_row();
        let page = term.page(oldest, 5).unwrap();
        assert_eq!(page.wraps, [(oldest, 10)]);
        // The row it runs on into need not be in the page.
        assert_eq!(term.page(oldest, 1).unwrap().wraps, [(oldest, 10)]);
    }

    #[test]
    fn a_held_frame_lists_the_rows_that_wrapped_in_it() {
        let mut term = one_wrapped_line();
        term.write(b"\x1b[?2026h\x1b[2J\x1b[Hgone");
        assert_eq!(term.screen().unwrap().wraps, [(0, 10)]);
        let (screen, _) = expect_full(term.changes_since(None).unwrap());
        assert_eq!(screen.wraps, [(0, 10)]);
        term.write(b"\x1b[?2026l");
        assert_eq!(term.screen().unwrap().wraps, []);
    }

    // --- AC #4: the rows changed since a given point ---

    /// Unwraps an [`ScreenUpdate::Full`] for a test assertion, or fails with a
    /// message naming which variant actually came back. A plain
    /// wildcard arm is refused here (`clippy::wildcard_enum_match_arm`,
    /// since `ScreenUpdate` is this crate's own enum, not a foreign one), so
    /// every arm is named.
    fn expect_full(update: ScreenUpdate) -> (steg_sdk::Screen, u64) {
        match update {
            ScreenUpdate::Full { screen, seq } => (screen, seq),
            ScreenUpdate::Unchanged => panic!("expected Full, got Unchanged"),
            ScreenUpdate::Delta { .. } => panic!("expected Full, got Delta"),
            // The kernel's own `changes_since` never produces this
            // variant - it is injected only by the server's own worker
            // (TASK-1.128), a layer above the kernel - but `ScreenUpdate`
            // is shared, so this match must still name it.
            ScreenUpdate::Ended { .. } => panic!("expected Full, got Ended"),
        }
    }

    /// Same as [`expect_full`], for [`ScreenUpdate::Delta`].
    fn expect_delta(update: ScreenUpdate) -> Vec<(u16, steg_sdk::Row)> {
        match update {
            ScreenUpdate::Delta { rows, .. } => rows,
            ScreenUpdate::Unchanged => panic!("expected Delta, got Unchanged"),
            ScreenUpdate::Full { .. } => panic!("expected Delta, got Full"),
            ScreenUpdate::Ended { .. } => panic!("expected Delta, got Ended"),
        }
    }

    #[test]
    fn changes_since_gives_a_full_screen_to_a_caller_with_no_point() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"hi");

        let (screen, seq) = expect_full(term.changes_since(None).unwrap());
        assert_eq!(screen.rows[0][0].text, "hi");
        assert!(seq > 0);
    }

    #[test]
    fn changes_since_reports_unchanged_when_nothing_happened_since_the_last_call() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"hi");
        let (_, seq) = expect_full(term.changes_since(None).unwrap());

        assert_eq!(
            term.changes_since(Some(seq)).unwrap(),
            ScreenUpdate::Unchanged
        );
    }

    #[test]
    fn changes_since_reports_a_delta_of_only_the_changed_rows() {
        let mut term = Terminal::new(10, 3, 100).unwrap();
        term.write(b"first\r\nsecond");
        let (_, seq) = expect_full(term.changes_since(None).unwrap());

        term.write(b"\r\nthird");

        let rows = expect_delta(term.changes_since(Some(seq)).unwrap());
        assert!(!rows.is_empty());
        let changed: Vec<u16> = rows.iter().map(|(y, _)| *y).collect();
        assert!(
            changed.contains(&2),
            "row 2 (\"third\") should be in the delta: {changed:?}"
        );
    }

    // --- TASK-1.153: a cursor-only change (position, visibility, shape) ---------------

    #[test]
    fn changes_since_reports_a_cursor_only_delta_when_only_the_cursor_moved() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"hi");
        let (_, seq) = expect_full(term.changes_since(None).unwrap());

        term.write(b"\x1b[C"); // CSI cursor-forward, no cell write

        match term.changes_since(Some(seq)).unwrap() {
            ScreenUpdate::Delta { rows, cursor, .. } => {
                assert!(
                    rows.is_empty(),
                    "no cell changed, so no row should be in the delta"
                );
                assert_eq!(cursor.x, 3, "the cursor should have moved one column right");
            }
            other @ (ScreenUpdate::Unchanged
            | ScreenUpdate::Full { .. }
            | ScreenUpdate::Ended { .. }) => {
                panic!("expected a cursor-only Delta, got {other:?}")
            }
        }
    }

    #[test]
    fn changes_since_reports_a_cursor_only_delta_when_only_visibility_changed() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"hi");
        let (_, seq) = expect_full(term.changes_since(None).unwrap());

        term.write(b"\x1b[?25l"); // DECTCEM: hide the cursor, no cell write

        match term.changes_since(Some(seq)).unwrap() {
            ScreenUpdate::Delta { rows, cursor, .. } => {
                assert!(rows.is_empty());
                assert!(!cursor.visible, "the cursor should now be hidden");
            }
            other @ (ScreenUpdate::Unchanged
            | ScreenUpdate::Full { .. }
            | ScreenUpdate::Ended { .. }) => {
                panic!("expected a cursor-only Delta, got {other:?}")
            }
        }
    }

    #[test]
    fn changes_since_reports_a_cursor_only_delta_when_only_the_shape_changed() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        // Establish a known baseline (steady block) before the first read,
        // so the one change under test is unambiguous - the engine's own
        // default cursor style is not assumed.
        term.write(b"hi\x1b[2 q");
        let (baseline, seq) = expect_full(term.changes_since(None).unwrap());
        assert!(
            !baseline.cursor.blinking && baseline.cursor.shape == CursorShape::Block,
            "the baseline must be steady block for this test's own transition to mean \
             anything: got {:?}",
            baseline.cursor
        );

        term.write(b"\x1b[1 q"); // DECSCUSR: blinking block - no cell write

        match term.changes_since(Some(seq)).unwrap() {
            ScreenUpdate::Delta { rows, cursor, .. } => {
                assert!(rows.is_empty());
                assert_eq!(cursor.shape, CursorShape::Block);
                assert!(cursor.blinking, "DECSCUSR 1 is blinking");
            }
            other @ (ScreenUpdate::Unchanged
            | ScreenUpdate::Full { .. }
            | ScreenUpdate::Ended { .. }) => {
                panic!("expected a cursor-only Delta, got {other:?}")
            }
        }
    }

    // --- the-cursor-animates-by-default/03-the-fact-on-the-wire: a change
    // of the watcher's own fact alone, with no cell and no other cursor
    // field moving, must still reach a caller as a cursor-only delta -
    // `ReportedFacts.cursor: Cursor` compares by value (`#[derive(...,
    // PartialEq)]`), so `blink_request` joining `Cursor` is already part
    // of what this comparison catches; this proves it rather than
    // assuming the derive reaches the new field.

    #[test]
    fn changes_since_reports_a_cursor_only_delta_when_only_the_blink_request_changed() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        // DECSCUSR 2 (steady block) establishes a known baseline before
        // the first read - the same technique
        // `changes_since_reports_a_cursor_only_delta_when_only_the_shape_
        // changed` already uses.
        term.write(b"hi\x1b[2 q");
        let (baseline, seq) = expect_full(term.changes_since(None).unwrap());
        assert_eq!(
            baseline.cursor.blink_request,
            BlinkRequest::Steady,
            "the baseline must carry an explicit steady request for this test's own \
             transition to mean anything: got {:?}",
            baseline.cursor
        );

        // Mode 12 reset (`CSI ?12l`) is spec.md's own deliberate departure
        // (Design, "The program's own choice, decided", item 2): the
        // watcher resolves this to `NoRequest`, not `Steady`, even though
        // it is the same mode bit DECSCUSR's own blink value already set
        // - so the engine's own rendered `blinking` does not move either
        // (both the baseline above and this write resolve to `false`);
        // only the watcher's own fact does. No cell write, no cursor
        // move, no shape or visibility change.
        term.write(b"\x1b[?12l");

        match term.changes_since(Some(seq)).unwrap() {
            ScreenUpdate::Delta { rows, cursor, .. } => {
                assert!(
                    rows.is_empty(),
                    "no cell changed, so no row should be in the delta"
                );
                assert_eq!(cursor.blink_request, BlinkRequest::NoRequest);
                assert_eq!(
                    cursor.blinking, baseline.cursor.blinking,
                    "the engine's own blink flag must stay exactly as it was - only the \
                     watcher's own fact is meant to move here"
                );
                assert_eq!(cursor.shape, baseline.cursor.shape);
                assert_eq!(cursor.x, baseline.cursor.x);
                assert_eq!(cursor.y, baseline.cursor.y);
                assert_eq!(cursor.visible, baseline.cursor.visible);
            }
            other @ (ScreenUpdate::Unchanged
            | ScreenUpdate::Full { .. }
            | ScreenUpdate::Ended { .. }) => {
                panic!("expected a cursor-only Delta, got {other:?}")
            }
        }
    }

    #[test]
    fn a_cursor_only_delta_is_reported_once_then_idle_stays_silent() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"hi");
        let (_, seq) = expect_full(term.changes_since(None).unwrap());

        term.write(b"\x1b[C");
        let ScreenUpdate::Delta { seq: new_seq, .. } = term.changes_since(Some(seq)).unwrap()
        else {
            panic!("expected the cursor-only Delta this is built on top of");
        };

        // Nothing written since - an idle tick right after the cursor-only
        // report must still see Unchanged, not report the same, unmoved
        // cursor again (AC #2).
        assert_eq!(
            term.changes_since(Some(new_seq)).unwrap(),
            ScreenUpdate::Unchanged
        );
    }

    /// A stale/behind caller's own `Full` must update `last_reported_cursor` too
    /// (TASK-1.153, "mind several attached clients reading at different
    /// sequences") - not provable by the `Full`'s own cursor field alone (that
    /// is always fresh, whether or not `last_reported_cursor` is updated), so
    /// this drives a *third* call, now current again, and checks it correctly
    /// sees `Unchanged` rather than wrongly repeating the same cursor as a
    /// fresh change - which is exactly what would happen if the stale caller's
    /// own `Full` arm left `last_reported_cursor` behind.
    #[test]
    fn a_stale_callers_full_also_updates_last_reported_cursor() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"hi");
        let (_, seq_after_hi) = expect_full(term.changes_since(None).unwrap());

        term.write(b"\x1b[C"); // cursor -> column 3
        // The "current" caller sees the cursor-only Delta, bumping `seq`.
        let ScreenUpdate::Delta { .. } = term.changes_since(Some(seq_after_hi)).unwrap() else {
            panic!("expected the cursor-only Delta");
        };

        term.write(b"\x1b[C"); // cursor -> column 4, still no cell write
        // A second, behind caller - still holding the *old* seq from before
        // either cursor move - gets a Full instead (it is stale on content
        // too, not only on the cursor), carrying the real, current cursor.
        let (screen, seq_after_stale_full) =
            expect_full(term.changes_since(Some(seq_after_hi)).unwrap());
        assert_eq!(screen.cursor.x, 4);

        // Nothing written since that stale Full - a caller now current
        // (holding its own fresh seq) must see Unchanged, not another
        // cursor-only Delta repeating the same, unmoved cursor. This is
        // exactly what would fail if the stale caller's own Full had not
        // also updated `last_reported_cursor`.
        assert_eq!(
            term.changes_since(Some(seq_after_stale_full)).unwrap(),
            ScreenUpdate::Unchanged
        );
    }

    #[test]
    fn changes_since_gives_a_stale_or_foreign_point_a_full_screen_not_a_partial_one() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"hi");
        let _ = term.changes_since(None).unwrap();
        term.write(b" there");

        let (screen, _) = expect_full(term.changes_since(Some(999)).unwrap());
        assert_eq!(screen.rows[0][0].text, "hi there");
    }

    // --- AC #5: several readers at different points ---

    #[test]
    fn two_callers_sharing_one_terminal_must_each_track_their_own_point() {
        let mut term = Terminal::new(20, 2, 100).unwrap();
        term.write(b"first");

        // Caller A reads first and gets everything (`Full`, as any first
        // read must).
        let (_, seq_a) = expect_full(term.changes_since(None).unwrap());

        term.write(b" second");

        // Caller B, with no point of its own, also gets a whole screen -
        // not whatever A has already consumed from the shared render
        // state (proving a `RenderState` per reader would not be needed
        // even if it worked, since this one shared state already answers
        // a late caller correctly - and proving it does *not* work is
        // what the next assertion is for).
        let (screen, _) = expect_full(term.changes_since(None).unwrap());
        assert_eq!(screen.rows[0][0].text, "first second");

        // Caller A, calling again with its *own* previous point, now also
        // gets a whole screen rather than a delta of what changed since
        // its own last read: B's call displaced A as "the" caller this
        // terminal considers current. A single shared `RenderState`
        // cannot serve two readers their own deltas at once - exactly why
        // TASK-1.47's fan-out (one call per tick, copied to every
        // attachment) is the only correct way to serve several readers,
        // not an independent call per attachment.
        let _ = expect_full(term.changes_since(Some(seq_a)).unwrap());
    }

    // --- R4: the four input-mode facts, read from the engine (doc-16 R105) ---

    #[test]
    fn application_cursor_keys_is_reported_on_and_off() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        assert!(!term.application_cursor_keys().unwrap());

        term.write(b"\x1b[?1h"); // DECCKM on
        assert!(term.application_cursor_keys().unwrap());

        term.write(b"\x1b[?1l"); // DECCKM off
        assert!(!term.application_cursor_keys().unwrap());
    }

    #[test]
    fn bracketed_paste_is_reported_on_and_off() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        assert!(!term.bracketed_paste().unwrap());

        term.write(b"\x1b[?2004h");
        assert!(term.bracketed_paste().unwrap());

        term.write(b"\x1b[?2004l");
        assert!(!term.bracketed_paste().unwrap());
    }

    #[test]
    fn sgr_mouse_format_alone_leaves_tracking_off() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        assert_eq!(term.mouse_format().unwrap(), MouseFormat::Normal);
        assert_eq!(term.mouse_tracking().unwrap(), None);
        assert_eq!(term.mouse_mode().unwrap(), None);

        term.write(b"\x1b[?1006h"); // SGR mouse format, alone: no tracking-level mode set

        assert_eq!(term.mouse_format().unwrap(), MouseFormat::Sgr);
        assert_eq!(
            term.mouse_tracking().unwrap(),
            None,
            "the format bit alone must not turn tracking on"
        );
        assert_eq!(
            term.mouse_mode().unwrap(),
            None,
            "mouse_mode must stay None until a tracking level is also on"
        );

        term.write(b"\x1b[?1006l");
        assert_eq!(term.mouse_format().unwrap(), MouseFormat::Normal);
    }

    #[test]
    fn sgr_mouse_format_together_with_button_tracking_reports_both_in_mouse_mode() {
        let mut term = Terminal::new(10, 2, 100).unwrap();

        term.write(b"\x1b[?1006h\x1b[?1002h"); // SGR format, button-tracking level

        assert_eq!(
            term.mouse_mode().unwrap(),
            Some(MouseMode {
                tracking: MouseTracking::Button,
                format: MouseFormat::Sgr,
            })
        );

        term.write(b"\x1b[?1006l\x1b[?1002l");
        assert_eq!(term.mouse_mode().unwrap(), None);
    }

    #[test]
    fn mouse_tracking_pins_the_highest_set_wins_approximation() {
        // Pins this task's own documented approximation
        // (`Terminal::mouse_tracking`'s own doc, and pull request 124's
        // review) - not a claim that this is the engine's real
        // behaviour. The engine keeps one last-write-wins value; this
        // reads the per-mode bits instead and answers the highest one
        // set.
        let mut term = Terminal::new(10, 2, 100).unwrap();

        // Normal (1000) and button (1002) both on: button, the higher of
        // the two, must win.
        term.write(b"\x1b[?1000h\x1b[?1002h");
        assert_eq!(term.mouse_tracking().unwrap(), Some(MouseTracking::Button));

        // Any-motion (1003) joins them, with the other two still set
        // underneath it: any, the highest of the three, must win.
        term.write(b"\x1b[?1003h");
        assert_eq!(term.mouse_tracking().unwrap(), Some(MouseTracking::Any));
    }

    #[test]
    fn mouse_format_pins_the_highest_set_wins_approximation() {
        // The same kind of pin as `mouse_tracking_pins_the_highest_set_wins_approximation`,
        // for the same reason - see that test's own comment.
        let mut term = Terminal::new(10, 2, 100).unwrap();

        term.write(b"\x1b[?1005h\x1b[?1015h"); // utf8 and urxvt both on
        assert_eq!(term.mouse_format().unwrap(), MouseFormat::Urxvt);

        term.write(b"\x1b[?1006h"); // sgr joins them: sgr must win
        assert_eq!(term.mouse_format().unwrap(), MouseFormat::Sgr);
    }

    #[test]
    fn mouse_tracking_can_diverge_from_the_engine_when_a_lower_mode_is_set_after_a_higher_one() {
        // The review's own reproducer (pull request 124): `CSI ?1003h`
        // then `CSI ?1000h`, with 1003 never reset. The engine's own
        // real behaviour at this point is Normal - the last DECSET it
        // actually saw (`third_party/ghostty/src/terminal/
        // stream_terminal.zig:2061-2066`: `self.terminal.flags.
        // mouse_event = .normal`) - but this task's highest-set-wins
        // approximation (`Terminal::mouse_tracking`'s own doc) reports
        // Any, since mode 1003's own bit (`third_party/ghostty/src/
        // terminal/c/terminal.zig:2082-2085`) is still set and is never
        // cleared just because 1000 was set afterwards.
        //
        // This is the accepted, documented divergence (pull request
        // 124's review, decided by the requester's stand-in), not a bug
        // in this test - it asserts what steg reports today, and is
        // expected to change once the follow-up (kernel-side mouse
        // encoding with the engine's own encoder) lands.
        let mut term = Terminal::new(10, 2, 100).unwrap();

        term.write(b"\x1b[?1003h\x1b[?1000h");

        assert_eq!(
            term.mouse_tracking().unwrap(),
            Some(MouseTracking::Any),
            "what steg reports today under the highest-set-wins \
             approximation; the engine's own real behaviour here is Normal"
        );
    }

    #[test]
    fn mouse_tracking_matches_the_engine_when_tracking_only_grows() {
        // The case real programs use: each mode is set once, with no
        // lower mode ever set after a higher one, and nothing reset
        // until the sequence ends. Here "highest set" and "last set"
        // are the same mode at every step, so this task's approximation
        // (`Terminal::mouse_tracking`'s own doc) agrees with the
        // engine's real last-write-wins behaviour throughout.
        let mut term = Terminal::new(10, 2, 100).unwrap();

        term.write(b"\x1b[?1000h"); // normal tracking
        assert_eq!(term.mouse_tracking().unwrap(), Some(MouseTracking::Normal));
        assert_eq!(term.mouse_format().unwrap(), MouseFormat::Normal);

        term.write(b"\x1b[?1002h"); // tracking grows: button
        assert_eq!(term.mouse_tracking().unwrap(), Some(MouseTracking::Button));

        term.write(b"\x1b[?1006h"); // sgr format joins it
        assert_eq!(term.mouse_format().unwrap(), MouseFormat::Sgr);
        assert_eq!(
            term.mouse_mode().unwrap(),
            Some(MouseMode {
                tracking: MouseTracking::Button,
                format: MouseFormat::Sgr,
            })
        );

        // Reset all three, in a different order than they were set.
        term.write(b"\x1b[?1006l\x1b[?1000l\x1b[?1002l");
        assert_eq!(
            term.mouse_tracking().unwrap(),
            None,
            "tracking must end off once every mode that was set is reset"
        );
        assert_eq!(
            term.mouse_format().unwrap(),
            MouseFormat::Normal,
            "format must end at its default once every mode that was set is reset"
        );
        assert_eq!(term.mouse_mode().unwrap(), None);
    }

    #[test]
    fn decrst_of_the_active_mouse_mode_turns_tracking_off() {
        // Only one DEC mode is ever set here, so this does not touch the
        // Important review finding on `mouse_tracking_of`/`mouse_format_of`'s
        // precedence (highest-capability-wins, which does not match the
        // engine's own last-write-wins behaviour once a sibling mode is set
        // without the first being cleared - see this task's pull request):
        // with no sibling mode in play, "highest wins" and "last write wins"
        // agree, so this case is decided the same way under either reading.
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"\x1b[?1000h"); // DECSET 1000: normal mouse tracking on
        assert_eq!(term.mouse_tracking().unwrap(), Some(MouseTracking::Normal));

        term.write(b"\x1b[?1000l"); // DECRST 1000: the same mode, off
        assert_eq!(
            term.mouse_tracking().unwrap(),
            None,
            "resetting the only mode that was set must turn tracking off"
        );
    }

    #[test]
    fn full_reset_clears_all_four_mode_facts() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"\x1b[?1h\x1b[?2004h\x1b[?1006h\x1b[?1002h\x1b[?1049h");
        assert!(term.application_cursor_keys().unwrap());
        assert!(term.bracketed_paste().unwrap());
        assert!(term.alternate_screen().unwrap());
        assert_eq!(term.mouse_tracking().unwrap(), Some(MouseTracking::Button));

        term.write(b"\x1bc"); // ESC c: RIS, full reset

        assert!(
            !term.application_cursor_keys().unwrap(),
            "a full reset must turn DECCKM off"
        );
        assert!(
            !term.bracketed_paste().unwrap(),
            "a full reset must turn bracketed paste off"
        );
        assert!(
            !term.alternate_screen().unwrap(),
            "a full reset must leave the alternate screen"
        );
        assert_eq!(
            term.mouse_tracking().unwrap(),
            None,
            "a full reset must turn mouse tracking off"
        );
        assert_eq!(
            term.mouse_format().unwrap(),
            MouseFormat::Normal,
            "a full reset must put the mouse format back to its default"
        );
    }

    #[test]
    fn leaving_the_alternate_screen_only_clears_alternate_screen() {
        // A "never changes" test (`.claude/rules/testing.md`): DECCKM,
        // bracketed paste and mouse mode are independent of which screen
        // buffer is active, so leaving the alternate screen (DEC mode 1049)
        // must flip `alternate_screen` alone, not any of the other three.
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"\x1b[?1h\x1b[?2004h\x1b[?1006h\x1b[?1002h\x1b[?1049h");
        assert!(term.alternate_screen().unwrap());

        term.write(b"\x1b[?1049l"); // leave the alternate screen

        assert!(
            !term.alternate_screen().unwrap(),
            "left the alternate screen"
        );
        assert!(
            term.application_cursor_keys().unwrap(),
            "leaving the alternate screen must not touch DECCKM"
        );
        assert!(
            term.bracketed_paste().unwrap(),
            "leaving the alternate screen must not touch bracketed paste"
        );
        assert_eq!(
            term.mouse_mode().unwrap(),
            Some(MouseMode {
                tracking: MouseTracking::Button,
                format: MouseFormat::Sgr,
            }),
            "leaving the alternate screen must not touch mouse mode"
        );
    }

    #[test]
    fn screen_reports_the_four_mode_facts_live_not_a_placeholder() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"\x1b[?1h\x1b[?2004h\x1b[?1006h\x1b[?1002h\x1b[?1049h");

        let screen = term.screen().unwrap();

        assert!(screen.application_cursor_keys);
        assert!(screen.bracketed_paste);
        assert!(screen.alternate_screen);
        assert_eq!(
            screen.mouse,
            Some(MouseMode {
                tracking: MouseTracking::Button,
                format: MouseFormat::Sgr,
            })
        );
    }

    // --- this task's own two wire-facing row identities: top_row, oldest_row ---

    #[test]
    fn screen_reports_top_row_and_oldest_row_live_not_a_placeholder() {
        let mut term = Terminal::new(10, 3, 1000).unwrap();
        for i in 0..20 {
            term.write(format!("L{i:02}\r\n").as_bytes());
        }

        let screen = term.screen().unwrap();
        assert_eq!(screen.top_row, term.top_row().unwrap());
        assert_eq!(screen.oldest_row, term.oldest_row());
        assert_ne!(
            screen.top_row, screen.oldest_row,
            "this test's own fixture must have real scrollback behind the live screen, \
             so the two fields genuinely differ rather than agreeing by coincidence"
        );
    }

    // --- this task's own extension of TASK-1.153: a mode-only change still reaches a client ---

    #[test]
    fn a_mode_only_change_produces_a_delta_with_empty_rows_not_unchanged() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"hi");
        let (_, seq) = expect_full(term.changes_since(None).unwrap());

        term.write(b"\x1b[?1h"); // DECCKM on, no cell write

        match term.changes_since(Some(seq)).unwrap() {
            ScreenUpdate::Delta {
                rows,
                application_cursor_keys,
                ..
            } => {
                assert!(
                    rows.is_empty(),
                    "no cell changed, so no row should be in the delta"
                );
                assert!(
                    application_cursor_keys,
                    "the mode-only Delta should carry the new, already-on fact"
                );
            }
            other @ (ScreenUpdate::Unchanged
            | ScreenUpdate::Full { .. }
            | ScreenUpdate::Ended { .. }) => {
                panic!("expected a mode-only Delta, got {other:?}")
            }
        }
    }

    #[test]
    fn a_mouse_mode_only_change_produces_a_delta_with_empty_rows_not_unchanged() {
        // Separate from the DECCKM case above: mouse mode is its own
        // fact, built from two separately-read engine modes
        // (`mouse_mode_of`, not a single `Terminal::mode` call like the
        // other three), so this is its own branch through the same
        // `Dirty::Clean if Some(facts) != self.last_reported` guard, not
        // merely a restatement of the DECCKM case.
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"hi");
        let (_, seq) = expect_full(term.changes_since(None).unwrap());

        term.write(b"\x1b[?1006h\x1b[?1002h"); // SGR format, button tracking - no cell write

        match term.changes_since(Some(seq)).unwrap() {
            ScreenUpdate::Delta { rows, mouse, .. } => {
                assert!(
                    rows.is_empty(),
                    "no cell changed, so no row should be in the delta"
                );
                assert_eq!(
                    mouse,
                    Some(MouseMode {
                        tracking: MouseTracking::Button,
                        format: MouseFormat::Sgr,
                    })
                );
            }
            other @ (ScreenUpdate::Unchanged
            | ScreenUpdate::Full { .. }
            | ScreenUpdate::Ended { .. }) => {
                panic!("expected a mouse-mode-only Delta, got {other:?}")
            }
        }
    }

    // The alternate screen is deliberately left out of the "mode changed, no
    // cell changed" group above: entering or leaving it (mode 1049) redraws the
    // whole viewport, so every DEC sequence this task tried to flip it with
    // dirtied cells too - never reaching the `Dirty::Clean` guard on its own.
    // Whether some other sequence could flip it with no cell changing is not
    // checked here; this only proves the fact still reaches a client through
    // `changes_since` by whichever path a real flip does take.
    #[test]
    fn changes_since_carries_the_alternate_screen_fact_when_it_flips() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"hi");
        let (screen, seq) = expect_full(term.changes_since(None).unwrap());
        assert!(!screen.alternate_screen);

        term.write(b"\x1b[?1049h"); // enters the alternate screen

        match term.changes_since(Some(seq)).unwrap() {
            ScreenUpdate::Delta {
                alternate_screen, ..
            } => assert!(alternate_screen),
            ScreenUpdate::Full { screen, .. } => assert!(screen.alternate_screen),
            other @ (ScreenUpdate::Unchanged | ScreenUpdate::Ended { .. }) => {
                panic!("expected alternate_screen to be reported as on, got {other:?}")
            }
        }
    }

    #[test]
    fn a_mode_only_delta_is_reported_once_then_idle_stays_silent() {
        let mut term = Terminal::new(10, 2, 100).unwrap();
        term.write(b"hi");
        let (_, seq) = expect_full(term.changes_since(None).unwrap());

        term.write(b"\x1b[?2004h"); // bracketed paste on, no cell write
        let ScreenUpdate::Delta { seq: new_seq, .. } = term.changes_since(Some(seq)).unwrap()
        else {
            panic!("expected the mode-only Delta this is built on top of");
        };

        // Nothing written since - an idle tick right after the mode-only
        // report must still see Unchanged, not report the same, unmoved
        // facts again.
        assert_eq!(
            term.changes_since(Some(new_seq)).unwrap(),
            ScreenUpdate::Unchanged
        );
    }

    // --- this task's own investigation: can top_row or oldest_row change with no cell
    // change? Both move only inside `write` (a prune, which only ever accompanies new
    // content - cells already changed in the same call) or `resize`. The alternate-screen
    // fact already proved every flip it tried dirtied cells too
    // (`changes_since_carries_the_alternate_screen_fact_when_it_flips`'s own comment); this
    // is the equivalent proof for a resize, which this task's own task.md names explicitly
    // as not yet confirmed either way. ---

    /// If this ever reported `Unchanged`, both fields would need folding into
    /// `ReportedFacts` the same way the cursor and the four mode facts already are. It does
    /// not: a row-count-only resize with nothing written before the next `changes_since`
    /// call still reaches a `Delta`/`Full` that carries the moved fields along with it, the
    /// same way entering or leaving the alternate screen already does - so the existing
    /// mechanism already covers this, and no new tracked field is added. The fixture is
    /// `a_row_only_resize_moves_top_row_but_leaves_oldest_rows_offset_exactly_as_it_was`'s
    /// own (30 lines into a 10-row pane, resized down to 3 rows): chosen, and checked by
    /// its own assertion below, specifically *because* it moves `top_row` - a fixture that
    /// did not move either field would make this test pass without ever exercising the
    /// case it is for.
    #[test]
    fn a_row_only_resize_with_no_write_before_the_next_changes_since_call_is_not_silently_swallowed_as_unchanged()
     {
        let mut term = Terminal::new(10, 10, 100).unwrap();
        for i in 0..30 {
            term.write(format!("line{i:03}\r\n").as_bytes());
        }
        let (_, seq) = expect_full(term.changes_since(None).unwrap());
        let top_before = term.top_row().unwrap();

        term.resize(10, 3).unwrap(); // rows only; no write before the next changes_since call

        let top_after = term.top_row().unwrap();
        assert_ne!(
            top_after, top_before,
            "this test's own fixture must actually move top_row across the resize, or the \
             assertion below would pass without proving anything"
        );

        match term.changes_since(Some(seq)).unwrap() {
            ScreenUpdate::Unchanged => panic!(
                "top_row moved (from {top_before:?} to {top_after:?}) with no cell change \
                 under it - this must never report Unchanged, or ReportedFacts would need \
                 to track both fields"
            ),
            ScreenUpdate::Delta { .. } | ScreenUpdate::Full { .. } => {}
            ScreenUpdate::Ended { .. } => panic!("unexpected Ended from changes_since"),
        }
    }

    /// The idle-tick regression this task's own "What it must make true" names: nothing
    /// about carrying `top_row`/`oldest_row` on every report should make an otherwise
    /// unchanged terminal ever report anything, on an ordinary tick with neither a write
    /// nor a resize at all.
    #[test]
    fn an_idle_tick_with_neither_a_write_nor_a_resize_still_reports_unchanged() {
        let mut term = Terminal::new(10, 5, 1000).unwrap();
        term.write(b"hi");
        let (_, seq) = expect_full(term.changes_since(None).unwrap());

        assert_eq!(
            term.changes_since(Some(seq)).unwrap(),
            ScreenUpdate::Unchanged,
            "nothing happened since the last report - top_row and oldest_row read fresh \
             every call must not, on their own, turn an idle tick into a spurious update"
        );
    }

    // --- the-cursor-animates-by-default/02-the-watcher-wired-into-the-write-path:
    // the differential test, against the real engine, through `Terminal::write`.

    /// spec.md's own one-directional comparison rule (`spec.md:442-444`),
    /// applied with no exemption in either direction (this task's own
    /// "Amended 2026-12-20" part 2 has the reasoning in full): a
    /// `Blinking` fact whose engine `blinking` reads `false`, or a
    /// `Steady` fact whose engine `blinking` reads `true`, each fail this
    /// check outright, every time. `NoRequest` constrains nothing at all -
    /// "what the comparison cannot see", the same amendment's own words.
    fn assert_fact_agrees_with_the_engine(fact: BlinkRequest, blinking: bool, context: &str) {
        match fact {
            BlinkRequest::Blinking => assert!(
                blinking,
                "{context}: the watcher reports Blinking but the engine's own blinking reads \
                 false"
            ),
            BlinkRequest::Steady => assert!(
                !blinking,
                "{context}: the watcher reports Steady but the engine's own blinking reads true"
            ),
            BlinkRequest::NoRequest => {
                // Unconstrained either way - spec.md's own rule leaves this
                // case unchecked by design (this task's own "Amended
                // 2026-12-20" part 2: "what the comparison cannot see").
            }
        }
    }

    /// Feeds `pieces` through `Terminal::write`, one call per piece - so a
    /// transcript spanning more than one call (the second review round's
    /// own named case, below) exercises the real write path across calls,
    /// not only a single `observe` - then checks the final fact (this
    /// task's own test-only accessor, `Terminal::blink_request_fact_for_
    /// test`) against the engine's own `blinking`, read through
    /// `Terminal::screen` alone - never `changes_since` (this task's own
    /// "Amended 2026-12-20" part 2 has why: the two share this terminal's
    /// one render state and must not be mixed by two callers acting as if
    /// each had an independent view, this module's own doc above
    /// `Terminal`).
    /// The shared implementation behind `assert_differential_agreement` - also called directly
    /// by `randomised_differential_run`
    /// (`the-cursor-animates-by-default/10-a-differential-run-that-can-fail`), which needs the
    /// whole-stream comparison's own final fact for its own coverage floor (that task's own
    /// item 4).
    fn differential_agreement_fact(pieces: &[&[u8]], context: &str) -> BlinkRequest {
        let mut term = Terminal::new(40, 10, 1_000).unwrap();
        for piece in pieces {
            term.write(piece);
        }
        let fact = term.blink_request_fact_for_test();
        let blinking = term.screen().unwrap().cursor.blinking;
        assert_fact_agrees_with_the_engine(fact, blinking, context);
        fact
    }

    fn assert_differential_agreement(pieces: &[&[u8]], context: &str) {
        differential_agreement_fact(pieces, context);
    }

    /// Checks `bytes` fed whole, in one `Terminal::write` call, and once
    /// more split at a seeded-random byte boundary across two calls - the
    /// "resolves identically either way" property this task's own item 3
    /// states for `feed_settling_an_owed_anchor_if_the_alternate_screen_
    /// is_left`'s own byte-at-a-time path, now checked against the real
    /// engine over an arbitrary split, not only between two watchers.
    fn assert_differential_agreement_whole_and_split(bytes: &[u8], rng: &mut Lcg, context: &str) {
        assert_differential_agreement(&[bytes], &format!("{context} (whole)"));
        let split = rng.range(0, bytes.len() + 1);
        assert_differential_agreement(
            &[&bytes[..split], &bytes[split..]],
            &format!("{context} (split at byte {split} of {})", bytes.len()),
        );
    }

    /// The differential test's own corpus: real escape-sequence
    /// transcripts - printed text, cursor addressing, DECSCUSR variants,
    /// mode 12 toggling, RIS, DECSTR, mixed with ordinary output - each
    /// checked whole and at one seeded-random split (this task's own item
    /// 5). No case here is expected to disagree with the engine: the
    /// merged watcher (task 01's own fixes) already resolves every one of
    /// them correctly, confirmed directly against the engine by this test,
    /// not assumed (this task's own "Amended 2026-12-20" part 2).
    #[test]
    fn differential_test_against_the_real_engine_over_a_corpus_and_its_random_splits() {
        let mut rng = Lcg::new(0x5EED_D1FF_0000_0002);

        let corpus: &[(&str, &[u8])] = &[
            (
                "printed text only, no cursor-style request at all",
                b"hello, world\r\nsecond line of output\r\n",
            ),
            (
                "cursor addressing only, no cursor-style request",
                b"\x1b[5;10Hfoo\x1b[2;2Hbar",
            ),
            ("decscusr blinking block", b"\x1b[1 q"),
            ("decscusr steady block", b"\x1b[2 q"),
            ("decscusr explicit default", b"\x1b[0 q"),
            ("mode 12 set alone", b"\x1b[?12h"),
            ("mode 12 reset alone", b"\x1b[?12l"),
            (
                "mode 12 combined with an unrelated mode, set",
                b"\x1b[?25;12h",
            ),
            (
                "mode 12 set then reset combined with an unrelated mode",
                b"\x1b[?12h\x1b[?25;12l",
            ),
            ("ris after an explicit steady choice", b"\x1b[2 q\x1bc"),
            ("decstr after an explicit steady choice", b"\x1b[4 q\x1b[!p"),
            (
                "an explicit blinking request, then an unrelated CSI and printed text",
                b"\x1b[1 q\x1b[5;10H\x1b[2Khello there, this is ordinary output\r\n",
            ),
            (
                // Amended 2026-12-21 (after merging task 09's own CSI
                // lookahead skip, "09-skipping-sequences-that-cannot-
                // matter"): the final byte here is `q`, one of the four
                // `final_byte_may_dispatch` names, so this sequence is
                // never eligible for that task's own skip (which only
                // ever fires for a final outside `{q, h, l, p}`) - it
                // always falls through to the unmodified per-byte
                // machine and reaches `CsiState::resolve`, unlike the
                // item right above this one (final byte `H`, now
                // skipped without ever calling `resolve` at all). Kept
                // deliberately reachable through `resolve`'s own
                // `Unrecognised` catch-all (two parameters is invalid
                // for DECSCUSR) so this corpus - and this task's own
                // negative control below - still exercises that arm
                // after the merge, not only the lookahead's own
                // short-circuit.
                "an explicit blinking request, then a malformed DECSCUSR (two params) and \
                 printed text",
                b"\x1b[1 q\x1b[2;3 qhello there, this is ordinary output as well\r\n",
            ),
            (
                "an explicit steady request, then ordinary printed text",
                b"\x1b[2 qhello there, this is ordinary output too\r\n",
            ),
            (
                "steady overwritten by a later blinking request",
                b"\x1b[2 q\x1b[1 q",
            ),
            (
                "blinking overwritten by a later steady request",
                b"\x1b[1 q\x1b[2 q",
            ),
            (
                "cnorm's own bytes, a curses program's ordinary exit",
                b"\x1b[?12l\x1b[?25h",
            ),
        ];

        for (name, bytes) in corpus {
            assert_differential_agreement_whole_and_split(bytes, &mut rng, name);
        }
    }

    /// The first review round's own two cases (this task's own "Amended
    /// 2026-12-20" part 1): closed within task 01 by removing the 64-byte
    /// buffer cap, not carried forward as a disagreement, but kept here as
    /// permanent differential tests since nothing before this task ran
    /// them against the real engine through `Terminal::write` rather than
    /// the watcher alone - plus each one's own seeded random split.
    #[test]
    fn differential_test_first_review_rounds_named_cases() {
        let mut rng = Lcg::new(0x5EED_D1FF_0000_0003);

        let mut twenty_three_params = b"\x1b[?".to_vec();
        for _ in 0..22 {
            twenty_three_params.extend_from_slice(b"999;");
        }
        twenty_three_params.extend_from_slice(b"12h");
        assert_differential_agreement_whole_and_split(
            &twenty_three_params,
            &mut rng,
            "a 23-parameter mode-12-set sequence dispatches mode 12 in the engine",
        );

        let mut hundred_leading_zeros = b"\x1b[?".to_vec();
        hundred_leading_zeros.extend(std::iter::repeat_n(b'0', 100));
        hundred_leading_zeros.extend_from_slice(b"12h");
        assert_differential_agreement_whole_and_split(
            &hundred_leading_zeros,
            &mut rng,
            "a single parameter padded with a hundred leading zeros still dispatches mode 12",
        );
    }

    // --- the-cursor-animates-by-default/10-a-differential-run-that-can-
    // fail: found by the rebuilt randomised run itself (stream 48368 of
    // the 100,000-stream large run, minimised by hand), not read or
    // anticipated. `transition_escape` never applied the same `anywhere_
    // high_byte` partition `transition_csi` and `transition_string`
    // already share; fixed in `cursor_blink_request.rs`. Checked against
    // the real engine both ways a probe could resolve - group 2 (a raw
    // byte with its own redirect) and group 3 (a raw byte with no row
    // anywhere) - not assumed from reading `parse_table.zig` alone,
    // since `escape`'s own raw-byte handling (UTF-8-decoded, like
    // `ground`, or fed raw, like a CSI) was not settled by either task
    // 07's or this task's own reading before these two tests were run.

    /// Confirmed against the real engine (a one-off scratch probe, since
    /// reverted): `ESC` then the raw byte `0x9B` - no SOS/DCS/OSC
    /// introducer at all, nothing but a lone `ESC` pending - still
    /// restarts a CSI and dispatches mode 12 set, exactly as it already
    /// does from every other state. `escape` is fed raw bytes, the same
    /// as a CSI or a string - not UTF-8-decoded first, the way `ground`
    /// is (round 1's own finding, PR #182).
    #[test]
    fn a_group_2_high_byte_right_after_a_lone_escape_restarts_a_csi_and_dispatches_mode_12_set() {
        assert_fact_is_exactly(
            &[b"\x1b\x9b?12h"],
            BlinkRequest::Blinking,
            "ESC \\x9b ?12h, with no string or DCS introducer at all: the watcher must follow \
             the engine's own CSI restart from a lone pending escape",
        );
    }

    /// The minimised stream the large randomised run actually found
    /// (131 bytes, cut down to 8): a group-3 byte (no row anywhere in
    /// the real table) right after a lone `ESC` must leave the scan
    /// waiting in `Escape`, not fall back to `Ground` - the RIS that
    /// follows it is still recognised by the real engine, moving
    /// `blinking` from `true` back to its own default, `false`. Before
    /// the fix, the watcher never saw the RIS at all and kept the stale
    /// `Blinking` fact - a `(Blinking, blinking == false)` pair,
    /// `assert_differential_agreement`'s own rule fails outright (the
    /// intolerable direction, item 5's own table).
    #[test]
    fn a_group_3_high_byte_right_after_a_lone_escape_leaves_a_pending_ris_recognised() {
        assert_differential_agreement(
            &[b"\x1b[1 q\x1b\xA0c"],
            "blinking, then ESC, an undisturbed group-3 byte, then RIS's own final byte: the \
             engine's RIS must still be recognised, not missed because the group-3 byte looked \
             like it ended the escape",
        );
    }

    /// The second review round's own case (this task's own "Amended
    /// 2026-12-20" part 1): a colon in a mode-12 sequence after an
    /// explicit steady request dispatches nothing in the engine, so the
    /// prior `Steady` fact survives - fed here through `Terminal::write`
    /// across two calls (the steady request, then the colon-separated
    /// mode-12 sequence, exactly as the amendment states it), for both
    /// mode 12's set and reset forms, plus each form's own seeded random
    /// split of the whole, concatenated transcript.
    #[test]
    fn differential_test_second_review_rounds_named_case() {
        let mut rng = Lcg::new(0x5EED_D1FF_0000_0004);

        assert_differential_agreement(
            &[b"\x1b[2 q", b"\x1b[?12:25h"],
            "steady, then a colon-separated mode-12 set, across two calls: Steady must survive",
        );
        assert_differential_agreement_whole_and_split(
            b"\x1b[2 q\x1b[?12:25h",
            &mut rng,
            "steady, then a colon-separated mode-12 set: Steady must survive",
        );

        assert_differential_agreement(
            &[b"\x1b[2 q", b"\x1b[?12:25l"],
            "steady, then a colon-separated mode-12 reset, across two calls: Steady must survive",
        );
        assert_differential_agreement_whole_and_split(
            b"\x1b[2 q\x1b[?12:25l",
            &mut rng,
            "steady, then a colon-separated mode-12 reset: Steady must survive",
        );
    }

    // --- the-cursor-animates-by-default/07-differential-run-and-string-state-
    // high-bytes: the third review's own named cases (https://github.com/
    // bruk-io/steg/pull/182#issuecomment-7898396132), fed through
    // `Terminal::write` via this task's own harness, extended from task 02's.
    //
    // A departure from `.claude/skills/testing/SKILL.md`'s own bug procedure,
    // stated plainly: the skill says to reproduce a bug in a new test file;
    // this task's own text says to extend task 02's harness here, not build a
    // second one ("this task extends that harness, it does not build a
    // second one") - the repository's own stated convention for this exact
    // harness governs over the skill's default, per the skill's own words
    // ("the repository's existing test conventions govern where they differ
    // from this").
    //
    // `assert_differential_agreement`'s own one-directional rule leaves
    // `NoRequest` unconstrained by design (this task's own text, item 3,
    // citing task 02's "Amended 2026-12-20" part 2) - so the two "fresh
    // watcher" forms below would pass that lenient rule both before and
    // after the fix (before: watcher stays `NoRequest`, engine's `blinking`
    // reads `true`, and `NoRequest` is never checked against anything). Only
    // the two "preceded by an explicit steady request" forms can fail the
    // lenient rule (a `Steady` fact paired with `blinking == true` is exactly
    // what that rule refuses). So the two fresh-watcher forms assert the
    // fact exactly instead, which is the only assertion strong enough to
    // prove the fix for them, and the only one this task's own negative
    // control (item 1's fix reverted) will actually catch for those two.

    /// Feeds `pieces` through `Terminal::write`, one call per piece, then
    /// asserts the watcher's own fact is exactly `expected` - stronger than
    /// `assert_differential_agreement`'s own one-directional rule, needed
    /// for the two named cases below where a fresh watcher's `NoRequest`
    /// would otherwise pass that lenient rule vacuously, proving nothing.
    fn assert_fact_is_exactly(pieces: &[&[u8]], expected: BlinkRequest, context: &str) {
        let mut term = Terminal::new(40, 10, 1_000).unwrap();
        for piece in pieces {
            term.write(piece);
        }
        let fact = term.blink_request_fact_for_test();
        assert_eq!(
            fact, expected,
            "{context}: expected {expected:?}, got {fact:?}"
        );
    }

    /// The third review's own first scratch test: `ESC X \x9b ?12h` (SOS,
    /// then the un-overridden anywhere byte, then mode 12 set) - the real
    /// engine restarts a CSI at `\x9b` and dispatches mode 12 set, moving
    /// `blinking` from `false` to `true`. A fresh watcher that still
    /// swallows `\x9b` as ordinary SOS payload never notices the restart at
    /// all and stays at `NoRequest` - a miss `assert_differential_agreement`
    /// cannot see (`NoRequest` is unconstrained), so this asserts the fact
    /// exactly instead.
    #[test]
    fn the_third_reviews_case_0x9b_inside_sos_restarts_a_csi_and_dispatches_mode_12_set() {
        assert_fact_is_exactly(
            &[b"\x1bX\x9b?12h"],
            BlinkRequest::Blinking,
            "ESC X \\x9b ?12h: the watcher must follow the engine's own CSI restart",
        );
    }

    /// The third review's own sharper shape for the same case: `CSI 2 q`
    /// (explicit steady) then `ESC X \x9b ?12h` - the real engine overwrites
    /// the explicit steady request with `blinking == true`. Before the fix,
    /// the watcher swallows `\x9b` as SOS payload and keeps a *stale*
    /// `Steady` the engine itself superseded - this pair is what
    /// `assert_differential_agreement`'s own rule does catch (`Steady`
    /// paired with `blinking == true` fails it outright), unlike the fresh
    /// form above.
    #[test]
    fn the_third_reviews_case_0x9b_inside_sos_after_an_explicit_steady_request_is_overwritten_to_blinking()
     {
        let mut rng = Lcg::new(0x5EED_D1FF_0000_0007);
        assert_differential_agreement(
            &[b"\x1b[2 q", b"\x1bX\x9b?12h"],
            "steady, then 0x9b inside SOS restarting a CSI that dispatches mode 12 set, across \
             two calls: the engine's own overwrite to blinking must be followed, not a stale \
             Steady",
        );
        assert_differential_agreement_whole_and_split(
            b"\x1b[2 q\x1bX\x9b?12h",
            &mut rng,
            "steady, then 0x9b inside SOS restarting a CSI that dispatches mode 12 set",
        );
    }

    /// The third review's own second scratch test, confirming the DCS-header
    /// half independently of SOS/PM/APC's own, different, single-state case:
    /// `ESC P \x9b ?12h` (DCS, before its own final byte - still in the
    /// header) - the same restart, the same engine behaviour, the same miss
    /// before the fix.
    #[test]
    fn the_third_reviews_case_0x9b_inside_a_dcs_header_restarts_a_csi_and_dispatches_mode_12_set() {
        assert_fact_is_exactly(
            &[b"\x1bP\x9b?12h"],
            BlinkRequest::Blinking,
            "ESC P \\x9b ?12h: the watcher must follow the engine's own CSI restart from inside \
             a DCS header",
        );
    }

    /// The DCS-header form of the sharper shape: `CSI 2 q` then
    /// `ESC P \x9b ?12h`.
    #[test]
    fn the_third_reviews_case_0x9b_inside_a_dcs_header_after_an_explicit_steady_request_is_overwritten_to_blinking()
     {
        let mut rng = Lcg::new(0x5EED_D1FF_0000_0008);
        assert_differential_agreement(
            &[b"\x1b[2 q", b"\x1bP\x9b?12h"],
            "steady, then 0x9b inside a DCS header restarting a CSI that dispatches mode 12 \
             set, across two calls: the engine's own overwrite to blinking must be followed, \
             not a stale Steady",
        );
        assert_differential_agreement_whole_and_split(
            b"\x1b[2 q\x1bP\x9b?12h",
            &mut rng,
            "steady, then 0x9b inside a DCS header restarting a CSI that dispatches mode 12 set",
        );
    }

    // --- the-cursor-animates-by-default/10-a-differential-run-that-can-
    // fail: the randomised differential run, rebuilt so it can actually
    // fail.
    //
    // Pull request 219's own review
    // (https://github.com/bruk-io/steg/pull/219#issuecomment-7920700530)
    // found the run built to task 07's own item 3 vacuous at both
    // committed scales: drawing only single bytes from an ~84-byte
    // alphabet, it never once left the watcher's own fact away from
    // `NoRequest` - 0 of 3,000 and 0 of 150,000 streams, counted directly
    // - so the comparison rule's own unconstrained `NoRequest` cell (the
    // table below) was the only cell the run ever reached. This section
    // rewrites `weighted_alphabet`, `random_stream` and
    // `randomised_differential_run` in place, and the two tests that call
    // it, so the run can actually catch a defect: whole-token draws that
    // assemble a dispatching or near-miss sequence often enough to
    // matter, three starting-fact prefixes cycled across streams, a third
    // way of feeding each stream (per-chunk comparison, not only once at
    // the end), and a measured coverage floor the run asserts itself so
    // it cannot silently become vacuous again.
    //
    // **The comparison table (item 5), written out in full** - the
    // strongest comparison the engine's existing wrapper allows, checked
    // directly against source before this task's own text was written:
    // `third_party/ghostty-vt-patched/src/render.rs:819-832`'s
    // render-state `Cursor` exposes `blinking: bool`, `visible: bool`,
    // `password_input: bool`, `visual_style: CursorVisualStyle`
    // (DECSCUSR's shape component only - cannot discriminate `Blinking`
    // from `Steady`, by construction, and does not move on a mode-12
    // toggle either) and a viewport position - nothing else.
    // `third_party/ghostty/src/terminal/render.zig:1036`
    // (`self.cursor.blinking = t.modes.get(.cursor_blinking)`) is the
    // exact line that fills `blinking`, confirming
    // `Terminal::mode(Mode::CURSOR_BLINKING)` and
    // `render().cursor().blinking` read the identical bit, two ways, not
    // two facts - one oracle, not two. The one field that would add
    // something, `third_party/ghostty/src/terminal/Terminal.zig:270`'s
    // own terminal-level `Cursor.is_default: bool`, is not exposed
    // through the C API at all (grepped
    // `third_party/ghostty/src/terminal/c/` and
    // `third_party/ghostty/include/ghostty/vt/` for `is_default`: only
    // `Style.is_default`, a cell's own style, an unrelated question) -
    // the known ceiling, confirmed by reading, not worked around.
    //
    // | watcher's fact | engine's `blinking` | verdict | reason |
    // |---|---|---|---|
    // | `Blinking` | `true` | agrees | the program's explicit blinking request is in effect; consistent |
    // | `Blinking` | `false` | **contradiction** | the watcher records a blinking request the engine does not hold - a change the engine never made, or one it has since undone with nothing the watcher saw; the intolerable direction |
    // | `Steady` | `false` | agrees | the program's explicit steady request is in effect; consistent |
    // | `Steady` | `true` | **contradiction** | the watcher holds a steady request the engine has overwritten, or invented one it never made; also the intolerable direction |
    // | `NoRequest` | `true` | unconstrained, always passes | the ordinary case (nothing requested, the engine's own default) and a silent, complete miss read identically here - "what the comparison cannot see" |
    // | `NoRequest` | `false` | unconstrained, always passes | the same, the other value - also why `?12l`'s own departure needs no by-name exclusion |
    //
    // No row is added, removed or exempted by this task:
    // `assert_fact_agrees_with_the_engine` (above) already computes
    // exactly this; the table is what this task adds, so a reader does
    // not have to re-derive it.

    /// One whole token this watcher's grammar can dispatch, does not act
    /// on at all, or has been found to mishandle before (item 1's own
    /// enumeration, a-f) - emitted as a complete unit rather than
    /// assembled one independent byte at a time, so the generator
    /// actually produces these sequences often enough to matter (the
    /// single-byte alphabet's own failure mode, pull request 219's
    /// review). Grouped by item 1's own lettered sub-list; within 1.c,
    /// named by the pull request 182 review round each shape is cited
    /// from.
    fn whole_tokens() -> Vec<Vec<u8>> {
        let mut tokens: Vec<Vec<u8>> = [
            // 1.a: every sequence this watcher's four CSI finals
            // (q/h/l/p) can dispatch.
            &b"\x1b[0 q"[..],
            &b"\x1b[1 q"[..],
            &b"\x1b[2 q"[..],
            &b"\x1b[3 q"[..],
            &b"\x1b[4 q"[..],
            &b"\x1b[5 q"[..],
            &b"\x1b[6 q"[..],
            &b"\x1b[7 q"[..], // one past the last recognised DECSCUSR value
            &b"\x1b[?12h"[..],
            &b"\x1b[?12l"[..],
            &b"\x1b[?25;12h"[..],
            &b"\x1b[?12;25h"[..],
            &b"\x1b[?25;12l"[..],
            &b"\x1b[?12;25l"[..],
            &b"\x1bc"[..],   // RIS
            &b"\x1b[!p"[..], // DECSTR
            // 1.b: complete sequences this watcher does not act on at
            // all.
            &b"\x1b[5;10H"[..], // cursor addressing
            &b"\x1b[31m"[..],   // SGR colour
            &b"\x1b[2K"[..],    // erase
            &b"\x1b[12h"[..], // the bare, ANSI-mode SRM - never this watcher's DEC-private mode 12
            &b"\x1b[12l"[..],
            // 1.f: plain text, as its own token, mixed with the
            // single-byte noise.
            &b"plain text"[..],
            // 1.c, round 2 (fixed-length shapes).
            &b"\x1b[?12:25h"[..],
            &b"\x1b[?12:25l"[..],
            // the colon forms again, each preceded by an explicit steady
            // request within the same token - the sharper shape round
            // 2's own review used, since a miss alone understates it:
            // the real engine refuses the colon dispatch outright, so a
            // correct watcher's prior Steady must survive untouched.
            &b"\x1b[2 q\x1b[?12:25h"[..],
            &b"\x1b[2 q\x1b[?12:25l"[..],
            &b"\x1b[2: q"[..],
            &b"\x1b[2; q"[..],
            &b"\x1b[2:3 q"[..],
            &b"\x1b[2;3 q"[..],
            // round 2's own nit: a raw byte 0xA0 mid-CSI must never abort
            // - the engine continues parsing straight through it, so
            // DECSCUSR steady must still dispatch.
            &b"\x1b[2\xa0 q"[..],
            // round 1's own nit 2: a stray raw byte 0x85 mid-CSI aborts
            // with no dispatch - already fixed within task 01's own
            // 0x80-0x8F ground-abort rule, named here so a regression of
            // that rule is reachable by the run too.
            &b"\x1b[2\x85 q"[..],
            // 1.c, round 3 (fixed-length shapes).
            &b"\x1bX\x9b?12h"[..],
            &b"\x1bP\x9b?12h"[..],
            &b"\x1bP:"[..],
            // 1.d: string introducers with a real body and both
            // terminator forms, and the raw C1 form of each introducer
            // landing directly in the matching string-skip state with no
            // two-byte ESC form at all.
            &b"\x1bXabc\x1b\\"[..],
            &b"\x1b]abc\x1b\\"[..],
            &b"\x1b]abc\x07"[..], // OSC's own bare-BEL terminator
            &b"\x1b^abc\x1b\\"[..],
            &b"\x1b_abc\x1b\\"[..],
            &b"\x1bPabc\x1b\\"[..],
            &b"\x98abc\x1b\\"[..], // raw C1 SOS
            &b"\x9dabc\x1b\\"[..], // raw C1 OSC
            &b"\x9eabc\x1b\\"[..], // raw C1 PM
            &b"\x9fabc\x1b\\"[..], // raw C1 APC
            &b"\x90abc\x1b\\"[..], // raw C1 DCS
        ]
        .into_iter()
        .map(<[u8]>::to_vec)
        .collect();

        // 1.c, round 1: variable-length shapes, built rather than typed
        // out byte by byte - the same shapes `cursor_blink_request.rs`'s
        // own named tests use.
        tokens.push({
            // 23 parameters, mode 12 last - one under MAX_PARAMS:
            // dispatches.
            let mut bytes = b"\x1b[?".to_vec();
            for _ in 0..22 {
                bytes.extend_from_slice(b"999;");
            }
            bytes.extend_from_slice(b"12h");
            bytes
        });
        tokens.push({
            // a single parameter padded with a hundred leading zeros:
            // dispatches.
            let mut bytes = b"\x1b[?".to_vec();
            bytes.extend(std::iter::repeat_n(b'0', 100));
            bytes.extend_from_slice(b"12h");
            bytes
        });
        tokens.push({
            // exactly MAX_PARAMS (24) parameters, mode 12 last:
            // dispatches.
            let mut bytes = b"\x1b[?".to_vec();
            for _ in 0..23 {
                bytes.extend_from_slice(b"999;");
            }
            bytes.extend_from_slice(b"12h");
            bytes
        });
        tokens.push({
            // one past MAX_PARAMS (25), mode 12 last: dispatches nothing.
            let mut bytes = b"\x1b[?".to_vec();
            for _ in 0..24 {
                bytes.extend_from_slice(b"999;");
            }
            bytes.extend_from_slice(b"12h");
            bytes
        });
        tokens.push({
            // a parameter value that saturates rather than wraps.
            let mut bytes = b"\x1b[".to_vec();
            bytes.extend(std::iter::repeat_n(b'9', 20));
            bytes.extend_from_slice(b" q");
            bytes
        });

        tokens
    }

    /// One item this generator can draw: a single byte from the run's
    /// own general-purpose, unanticipated-shape alphabet
    /// (`weighted_alphabet`, unchanged by this task), or a whole token
    /// (`whole_tokens`, this task's own addition).
    enum AlphabetItem<'a> {
        Byte(u8),
        Token(&'a [u8]),
    }

    /// The run's own weighted alphabet (item 1's own text, unchanged):
    /// every named byte in one list, so a draw from it actually exercises
    /// this watcher's grammar instead of mostly producing printed text -
    /// the run's own general-purpose, unanticipated-shape half, now
    /// mixed with `whole_tokens`'s own whole-unit half rather than being
    /// the only thing drawn. `ESC` and the five string introducers are
    /// each repeated to raise their own weight: nothing in this grammar -
    /// a CSI, a string type, a sequence restarting mid-string - happens
    /// without one, and a single entry among 70-odd distinct bytes would
    /// make a useful combination too rare for a modest stream length to
    /// reach reliably.
    fn weighted_alphabet() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&[0x1B, 0x1B, 0x1B, 0x1B]); // ESC, weighted up
        bytes.push(b'[');
        bytes.push(b'?');
        bytes.extend_from_slice(b"0123456789");
        bytes.push(b';');
        bytes.push(b':');
        bytes.push(b' ');
        bytes.extend_from_slice(b"qhlp!c");
        bytes.push(0x18); // CAN
        bytes.push(0x1A); // SUB
        bytes.push(0x07); // BEL
        bytes.push(b'\\'); // the 7-bit ST's second byte
        // The four string introducers (SOS/OSC/PM/APC) and DCS, weighted
        // up: the run needs to actually enter a string type often enough
        // to then test a raw high byte inside one.
        for _ in 0..3 {
            bytes.extend_from_slice(b"X]^_P");
        }
        // 0x80..=0x9F in full - the "anywhere" groups 1 and 2
        // (`anywhere_high_byte`'s own doc in `cursor_blink_request.rs`),
        // the bytes task 07's own fix is about.
        bytes.extend((0x80u16..=0x9F).map(|b| b as u8));
        // A representative sample of group 3 (`0xA0..=0xFF`, 96 values) -
        // sampled, not listed in full, so it does not dilute every other
        // byte's own weight to nothing; confirms group 3's "no special
        // case" by construction over a run, not only task 01's own named
        // boundary tests.
        bytes.extend_from_slice(&[0xA0, 0xB3, 0xC6, 0xD9, 0xE2, 0xEF, 0xF5, 0xFF]);
        bytes
    }

    /// How many times each whole token is repeated in the combined pool
    /// below, so that a single draw of *any one* whole token is at least
    /// as likely as a single draw of *any one* single byte - including
    /// `ESC`, the single byte weighted highest at `4` occurrences above
    /// (item 1's own text: "at least as often as any one single byte is
    /// drawn").
    const TOKEN_WEIGHT: usize = 4;

    /// The combined pool `random_stream` draws from: every single byte in
    /// `bytes` at its own weight (repeats already baked in by
    /// `weighted_alphabet`), and every whole token in `tokens` repeated
    /// `TOKEN_WEIGHT` times.
    fn build_pool<'a>(bytes: &[u8], tokens: &'a [Vec<u8>]) -> Vec<AlphabetItem<'a>> {
        let mut pool: Vec<AlphabetItem<'a>> =
            bytes.iter().map(|&b| AlphabetItem::Byte(b)).collect();
        for token in tokens {
            for _ in 0..TOKEN_WEIGHT {
                pool.push(AlphabetItem::Token(token));
            }
        }
        pool
    }

    /// One random stream: `draws` items drawn from `pool` and
    /// concatenated. A draw is either one byte or one whole token, so the
    /// resulting stream's own byte length varies rather than being fixed
    /// at `draws`.
    fn random_stream(rng: &mut Lcg, pool: &[AlphabetItem<'_>], draws: usize) -> Vec<u8> {
        let mut bytes = Vec::new();
        for _ in 0..draws {
            match &pool[rng.range(0, pool.len())] {
                AlphabetItem::Byte(b) => bytes.push(*b),
                AlphabetItem::Token(t) => bytes.extend_from_slice(t),
            }
        }
        bytes
    }

    /// The three starting facts (item 2), cycled deterministically across
    /// streams so all three are exercised in roughly equal measure:
    /// nothing (`NoRequest`, the engine's own confirmed default - task
    /// 07's own "Amended 2026-12-21" correction to task 02's stated
    /// premise); `\x1b[2 q` for an explicit `Steady`; `\x1b[?12h` for an
    /// explicit `Blinking`.
    fn starting_fact_prefix(stream_index: usize) -> &'static [u8] {
        match stream_index % 3 {
            0 => b"",
            1 => b"\x1b[2 q",
            _ => b"\x1b[?12h",
        }
    }

    /// The fact `starting_fact_prefix` alone establishes, before the
    /// random tail runs at all - the same `stream_index % 3` cycling,
    /// stated as the fact rather than the bytes that produce it. Used so
    /// the coverage floor below can tell a stream's own final fact apart
    /// from the one its prefix already gave it, rather than counting
    /// absolute shares the prefixes alone would satisfy regardless of
    /// what the random tail does (found by review on this task's own
    /// pull request: with the three prefixes kept but the generator
    /// reduced to single random bytes, the old, absolute-share floor
    /// passed - see `Coverage`'s own doc).
    fn prefix_fact(stream_index: usize) -> BlinkRequest {
        match stream_index % 3 {
            0 => BlinkRequest::NoRequest,
            1 => BlinkRequest::Steady,
            _ => BlinkRequest::Blinking,
        }
    }

    /// A seeded-random number of chunks (at least three) at seeded-random
    /// boundaries (item 3): the whole stream's own byte range, `0..=len`,
    /// split at `chunk_count - 1` boundary points - some chunks may come
    /// out empty, when two boundaries land on the same byte or the
    /// stream itself is short, which is harmless (`Terminal::write` on an
    /// empty slice is a no-op).
    fn random_chunk_boundaries(rng: &mut Lcg, len: usize) -> Vec<usize> {
        let chunk_count = rng.range(3, 6); // 3, 4 or 5 chunks
        let mut boundaries: Vec<usize> = (0..chunk_count - 1)
            .map(|_| rng.range(0, len + 1))
            .collect();
        boundaries.sort_unstable();
        boundaries
    }

    /// `bytes` split at `boundaries` into `boundaries.len() + 1` chunks.
    fn split_into_chunks<'a>(bytes: &'a [u8], boundaries: &[usize]) -> Vec<&'a [u8]> {
        let mut chunks = Vec::with_capacity(boundaries.len() + 1);
        let mut start = 0;
        for &boundary in boundaries {
            chunks.push(&bytes[start..boundary]);
            start = boundary;
        }
        chunks.push(&bytes[start..]);
        chunks
    }

    /// Feeds `chunks` through `Terminal::write`, one call per chunk,
    /// comparing the watcher's fact against the engine's own `blinking`
    /// after *every* chunk is fed - not only once at the end (item 3): a
    /// transient wrong assertion a later chunk's own bytes would
    /// otherwise overwrite is visible at the moment it happens, invisible
    /// to a check that only ever looks at the final state.
    fn assert_differential_agreement_after_every_chunk(chunks: &[&[u8]], context: &str) {
        let mut term = Terminal::new(40, 10, 1_000).unwrap();
        for (index, chunk) in chunks.iter().enumerate() {
            term.write(chunk);
            let fact = term.blink_request_fact_for_test();
            let blinking = term.screen().unwrap().cursor.blinking;
            assert_fact_agrees_with_the_engine(
                fact,
                blinking,
                &format!("{context} (after chunk {index} of {})", chunks.len()),
            );
        }
    }

    /// The run's own measured coverage floor (item 4), counted across the
    /// whole run rather than per stream, and asserted by the test itself,
    /// so a future change to the alphabet, the prefixes or the stream
    /// length cannot make this run quietly vacuous again without the run
    /// itself failing to say so.
    ///
    /// **Corrected, after review on this task's own pull request.** The
    /// first version of this floor counted each stream's own *absolute*
    /// final fact (how many streams end on `NoRequest`/`Blinking`/
    /// `Steady`, out of the whole run) - which the three starting-fact
    /// prefixes alone already satisfy, before the random tail does
    /// anything at all: with the generator reduced to single random
    /// bytes (no whole tokens, so the tail essentially never dispatches
    /// anything - item 1's own reasoning for why the single-byte
    /// alphabet alone was vacuous) but the three prefixes kept, roughly
    /// a third of streams start, and then stay, on each of the three
    /// facts - comfortably clearing both the old "60% moved off
    /// `NoRequest`" floor and the old "one in seven" per-fact floor,
    /// while the tail changed almost nothing (the required
    /// demonstration on the pull request: that reduced generator fails
    /// the floor below, restored it passes). The floor has to measure
    /// what the random tail does, not what the fixed prefix already
    /// guarantees on its own - `prefix_fact` is exactly the fact a
    /// stream started from, before its own tail ran, so comparing it
    /// against the stream's own final fact isolates the tail's own
    /// effect:
    ///
    /// - `moved`: how many streams end on a fact *different* from their
    ///   own prefix's - the tail changed something, in either direction,
    ///   whichever two facts were involved.
    /// - `arrived_at[fact]`: of those, how many arrived at each of the
    ///   three facts specifically, from a *different* starting fact -
    ///   confirms the tail can reach every fact from somewhere else, not
    ///   only ever nudge streams into one favourite corner while leaving
    ///   the other two unreachable by the tail.
    #[derive(Default)]
    struct Coverage {
        moved: usize,
        arrived_at: [usize; 3],
    }

    impl Coverage {
        fn fact_index(fact: BlinkRequest) -> usize {
            match fact {
                BlinkRequest::NoRequest => 0,
                BlinkRequest::Blinking => 1,
                BlinkRequest::Steady => 2,
            }
        }

        /// `prefix_fact` is the fact the stream's own prefix alone
        /// established; `final_fact` is what the whole-stream comparison
        /// read once the tail had run too.
        fn record(&mut self, prefix_fact: BlinkRequest, final_fact: BlinkRequest) {
            if prefix_fact != final_fact {
                self.moved += 1;
                self.arrived_at[Self::fact_index(final_fact)] += 1;
            }
        }

        /// At least one in four streams end on a fact different from
        /// their own prefix's (the tail actually did something); of
        /// those, each of the three facts is arrived at, from a
        /// different starting fact, by at least one in twenty-five
        /// streams of the whole run (the tail can reach every fact from
        /// somewhere else, not only its own favourite corner).
        ///
        /// Measured at this task's own final commit, both runs
        /// consistent with each other: the bounded run (1,500 streams)
        /// has 967 streams (64.5%) move off their own prefix's fact, of
        /// which `NoRequest` is arrived at 229 times (15.3% of the whole
        /// run), `Blinking` 450 times (30.0%), `Steady` 288 times
        /// (19.2%); the large run (100,000 streams) has 66,544 streams
        /// (66.5%) move, arriving at `NoRequest` 16,700 times (16.7%),
        /// `Blinking` 30,363 times (30.4%), `Steady` 19,481 times
        /// (19.5%). The `moved` floor (25%) sits comfortably below both
        /// measured ~65% shares; each `arrived_at` floor (4%, "one in
        /// twenty-five") sits comfortably below the measured worst case
        /// (15.3%, `NoRequest` on the bounded run) - the same reasoning
        /// the first version of this floor already gave for not matching
        /// the measured numbers exactly: `whole_tokens` is expected to
        /// grow, and each addition shifts these shares (confirmed
        /// directly: adding this task's own three extra tokens moved the
        /// first version's own `Steady` share from 19.5% to 30.2%) - so
        /// the floor stays clear of both the measured numbers and "zero,
        /// always, no matter which direction", the figure the required
        /// demonstration above reproduces for the reduced generator.
        fn assert_floor(&self, streams: usize) {
            assert!(
                self.moved * 4 >= streams,
                "coverage floor missed: only {} of {streams} streams moved off their own \
                 prefix's fact - at least one in four is required (arrived_at={:?})",
                self.moved,
                self.arrived_at
            );
            for (name, count) in [
                ("NoRequest", self.arrived_at[0]),
                ("Blinking", self.arrived_at[1]),
                ("Steady", self.arrived_at[2]),
            ] {
                assert!(
                    count * 25 >= streams,
                    "coverage floor missed: only {count} of {streams} streams arrived at \
                     {name} from a different starting fact - at least one in twenty-five is \
                     required (moved={}, arrived_at={:?})",
                    self.moved,
                    self.arrived_at
                );
            }
        }
    }

    /// The run itself: `streams` byte streams, each `draws` items drawn
    /// from the combined single-byte-and-whole-token pool (`build_pool`),
    /// prefixed into one of the three starting facts
    /// (`starting_fact_prefix`, cycled deterministically) and fed three
    /// ways - whole, in one `Terminal::write` call; split at a
    /// seeded-random byte boundary across two calls; and split into a
    /// seeded-random number of chunks at seeded-random boundaries,
    /// compared after every chunk - under task 02's own one-directional
    /// comparison rule, applied with no exemption of either direction
    /// (item 5's own table above). The whole-stream comparison's own
    /// final fact feeds the run's own coverage floor (item 4), asserted
    /// once the whole run has completed.
    fn randomised_differential_run(seed: u64, streams: usize, draws: usize) {
        let mut rng = Lcg::new(seed);
        let bytes_alphabet = weighted_alphabet();
        let tokens = whole_tokens();
        let pool = build_pool(&bytes_alphabet, &tokens);
        let mut coverage = Coverage::default();

        for i in 0..streams {
            let mut bytes = starting_fact_prefix(i).to_vec();
            bytes.extend_from_slice(&random_stream(&mut rng, &pool, draws));
            let context = format!("random stream {i}, prefix {}: {bytes:?}", i % 3);

            let fact = differential_agreement_fact(&[&bytes], &format!("{context} (whole)"));
            coverage.record(prefix_fact(i), fact);

            let split = rng.range(0, bytes.len() + 1);
            assert_differential_agreement(
                &[&bytes[..split], &bytes[split..]],
                &format!("{context} (split at byte {split})"),
            );

            let boundaries = random_chunk_boundaries(&mut rng, bytes.len());
            let chunks = split_into_chunks(&bytes, &boundaries);
            assert_differential_agreement_after_every_chunk(&chunks, &context);
        }

        coverage.assert_floor(streams);
    }

    /// The run `just test`/`just check` actually carry: bounded in wall
    /// time (measured and reported on the pull request, not asserted here,
    /// since the kernel never reads a clock itself,
    /// `.claude/rules/kernel.md`; read instead from `cargo test`'s own
    /// reported run time).
    #[test]
    fn randomised_differential_run_against_the_real_engine() {
        randomised_differential_run(0x5EED_D1FF_000A_0001, 1_500, 10);
    }

    /// The larger run: orders of magnitude more streams, for occasional,
    /// deliberate use rather than every `just check` - `#[ignore]`d, run on
    /// demand (`just test-cursor-blink-differential-control`) and recorded
    /// as a pull request comment, following `crates/server/tests/openpty_
    /// race.rs`'s own module doc and `justfile`'s own `test-openpty-race-
    /// control` as this repository's own precedent for exactly this shape
    /// of thing (a test whose own thoroughness trades against every
    /// ordinary run's speed, kept as code and run on demand).
    #[test]
    #[ignore]
    fn randomised_differential_run_against_the_real_engine_large() {
        randomised_differential_run(0x5EED_D1FF_000B_0002, 100_000, 14);
    }

    // --- every kept row as text (`pane.capture --scrollback`) ---

    /// Every kept row through [`Terminal::page`], a line each, without the blanks that end it.
    fn paged_text(term: &Terminal) -> String {
        let page = term.page(term.oldest_row(), u16::MAX).unwrap();
        let line = |row: &steg_sdk::Row| {
            let line: String = row.iter().map(|run| run.text.as_str()).collect();
            line.trim_end().to_owned()
        };
        let lines: Vec<String> = page.rows.iter().map(|(_, row)| line(row)).collect();
        lines.join("\n")
    }

    #[test]
    fn kept_text_is_the_text_of_every_row() {
        let mut term = Terminal::new(12, 6, 1_000).unwrap();
        let printed = concat!(
            "\r\n\r\n",                           // blank rows first
            "plain\r\n",                          // a short row
            "a row that wraps over the edge\r\n", // two and a half rows
            "trailing   \r\n",                    // spaces that were printed
            "no-break\u{a0}\u{a0}\r\n",           // white space that is not a space
            "\x1b[5Cgap\x1b[2Cgap\r\n",           // cells never written to
            "\x1b[31mred\x1b[0m\x1b[44m  \x1b[K\x1b[0m\r\n",
            "eleven col \u{6f22}\u{5b57}\r\n", // a wide character that does not fit the edge
            "e\u{301}\u{302} \u{1f469}\u{200d}\u{1f680}\r\n",
            "a \u{301}b\r\n", // a mark on a space, between text
            "c \u{301}\r\n",  // and at the end of a row
            "\x1b]8;;https://example.com\x07link\x1b]8;;\x07\r\n",
            "\r\n\r\nlast\r\n\r\n", // blank rows between, and at the end
        );
        term.write(printed.as_bytes());

        let text = term.text().unwrap();
        assert_eq!(text, paged_text(&term));
        assert!(
            text.starts_with("\n\nplain\na row that w\nraps over th\ne edge\n"),
            "{text:?}"
        );
        assert!(text.contains("\na \u{301}b\nc \u{301}\n"), "{text:?}");
        assert!(text.ends_with("link\n\n\nlast\n\n"), "{text:?}");
    }

    #[test]
    fn kept_text_of_an_empty_terminal_is_its_blank_rows() {
        let term = Terminal::new(10, 3, 100).unwrap();
        assert_eq!(term.text().unwrap(), "\n\n");
        assert_eq!(term.text().unwrap(), paged_text(&term));
    }

    #[test]
    fn kept_text_starts_at_the_oldest_row_still_kept() {
        let mut term = Terminal::new(80, 24, 200).unwrap();
        for i in 0..5_000 {
            term.write(line_feed_bytes(i).as_bytes());
        }
        assert!(term.oldest_row().offset > 0, "rows must have been dropped");
        let text = term.text().unwrap();
        assert_eq!(text, paged_text(&term));
        assert!(text.ends_with(&format!("{}\n", line_rendered_text(4_999))));
    }

    #[test]
    fn there_is_no_kept_text_while_the_alternate_screen_is_active() {
        let mut term = Terminal::new(10, 3, 100).unwrap();
        term.write(b"before\r\n\x1b[?1049hfull");
        assert_eq!(term.text().unwrap(), "");
    }

    fn written(cols: u16, rows: u16, bytes: &str) -> Terminal {
        let mut terminal = Terminal::new(cols, rows, 100).unwrap();
        terminal.write(bytes.as_bytes());
        terminal
    }

    #[test]
    fn a_line_over_two_rows_is_joined_as_one() {
        let terminal = written(10, 4, "abcdefghijklmno");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghijklmno\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghijklmno\n\n"
        );
    }

    #[test]
    fn a_line_over_three_rows_is_joined_as_one() {
        let terminal = written(10, 4, "abcdefghijklmnopqrstuvw");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghijklmnopqrstuvw\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghijklmnopqrstuvw\n"
        );
    }

    #[test]
    fn a_space_that_ends_a_wrapping_row_is_part_of_the_line() {
        let terminal = written(10, 4, "abcdefghi jk");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghi jk\n\n");
        assert_eq!(terminal.joined_screen_text().unwrap(), "abcdefghi jk\n\n");
    }

    #[test]
    fn unwritten_cells_that_end_a_wrapping_row_are_spaces() {
        let terminal = written(10, 4, "abc\x1b[1;10H kl");
        assert_eq!(terminal.joined_text().unwrap(), "abc       kl\n\n");
        assert_eq!(terminal.joined_screen_text().unwrap(), "abc       kl\n\n");
    }

    #[test]
    fn the_gap_before_a_wide_character_that_did_not_fit_adds_nothing() {
        let terminal = written(10, 4, "abcdefghi\u{4e16}x");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghi\u{4e16}x\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghi\u{4e16}x\n\n"
        );
    }

    #[test]
    fn a_space_before_the_gap_left_by_a_wide_character_is_part_of_the_line() {
        let terminal = written(10, 4, "abcdefgh \u{4e16}x");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefgh \u{4e16}x\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefgh \u{4e16}x\n\n"
        );
    }

    #[test]
    fn a_combined_character_at_the_wrap_is_kept() {
        let terminal = written(10, 4, "abcdefghie\u{301}kl");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghie\u{301}kl\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghie\u{301}kl\n\n"
        );
    }

    #[test]
    fn a_space_with_a_combining_mark_that_ends_a_wrapping_row_is_text() {
        let terminal = written(10, 4, "abcdefghi \u{301}kl");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghi \u{301}kl\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghi \u{301}kl\n\n"
        );
    }

    #[test]
    fn a_line_exactly_the_width_then_a_newline_keeps_its_break() {
        let terminal = written(10, 4, "abcdefghij\r\nkl");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\nkl\n\n");
        assert_eq!(terminal.joined_screen_text().unwrap(), "abcdefghij\nkl\n\n");
    }

    #[test]
    fn rows_placed_one_at_a_time_by_the_cursor_keep_their_breaks() {
        let terminal = written(10, 4, "\x1b[1;1Habcdefghij\x1b[2;1Hklmno");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\nklmno\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\nklmno\n\n"
        );
    }

    #[test]
    fn joined_screen_text_starts_a_line_from_above_at_the_first_row() {
        let terminal = written(10, 2, "abcdefghijklmnopqrstuvw");
        assert_eq!(terminal.joined_screen_text().unwrap(), "klmnopqrstuvw");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghijklmnopqrstuvw");
    }

    #[test]
    fn on_the_alternate_screen_only_the_screen_is_joined() {
        let terminal = written(10, 3, "\x1b[?1049habcdefghijklmno");
        assert_eq!(terminal.joined_screen_text().unwrap(), "abcdefghijklmno\n");
        assert_eq!(terminal.joined_text().unwrap(), "");
    }

    #[test]
    fn scrolling_the_screen_up_keeps_the_line_one_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[S");
        assert_eq!(terminal.joined_screen_text().unwrap(), "klmno\n\n\n");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghijklmno\n\n\n");
    }

    #[test]
    fn rewriting_part_of_the_first_row_keeps_the_line_one_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;1HXYZ");
        assert_eq!(terminal.joined_text().unwrap(), "XYZdefghijklmno\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "XYZdefghijklmno\n\n"
        );
    }

    #[test]
    fn erasing_the_end_of_the_first_row_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;4H\x1b[KXYZ");
        assert_eq!(terminal.joined_text().unwrap(), "abcXYZ\nklmno\n\n");
        assert_eq!(terminal.joined_screen_text().unwrap(), "abcXYZ\nklmno\n\n");
    }

    #[test]
    fn erasing_the_first_row_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;1H\x1b[2KXYZ");
        assert_eq!(terminal.joined_text().unwrap(), "XYZ\nklmno\n\n");
        assert_eq!(terminal.joined_screen_text().unwrap(), "XYZ\nklmno\n\n");
    }

    #[test]
    fn erasing_the_start_of_the_first_row_keeps_the_blanks_in_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;5H\x1b[1K");
        assert_eq!(terminal.joined_text().unwrap(), "     fghijklmno\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "     fghijklmno\n\n"
        );
    }

    #[test]
    fn erasing_the_start_of_the_second_row_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[2;3H\x1b[1K");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\n   no\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\n   no\n\n"
        );
    }

    #[test]
    fn erasing_characters_to_the_end_of_the_first_row_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;5H\x1b[20X");
        assert_eq!(terminal.joined_text().unwrap(), "abcd\nklmno\n\n");
        assert_eq!(terminal.joined_screen_text().unwrap(), "abcd\nklmno\n\n");
    }

    #[test]
    fn erasing_the_display_leaves_no_mark() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[2J\x1b[1;1Hnew\x1b[2;1Hrows");
        assert_eq!(terminal.joined_text().unwrap(), "new\nrows\n\n");
        assert_eq!(terminal.joined_screen_text().unwrap(), "new\nrows\n\n");
    }

    #[test]
    fn erasing_the_display_from_the_first_row_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;4H\x1b[JXY\x1b[2;1Hrows");
        assert_eq!(terminal.joined_text().unwrap(), "abcXY\nrows\n\n");
        assert_eq!(terminal.joined_screen_text().unwrap(), "abcXY\nrows\n\n");
    }

    #[test]
    fn inserting_a_line_inside_a_wrapped_line_breaks_it() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[2;1H\x1b[Lstatus");
        assert_eq!(
            terminal.joined_text().unwrap(),
            "abcdefghij\nstatus\nklmno\n"
        );
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\nstatus\nklmno\n"
        );
    }

    #[test]
    fn inserting_a_line_above_a_wrapped_line_breaks_it() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;1H\x1b[Lstatus");
        assert_eq!(
            terminal.joined_text().unwrap(),
            "status\nabcdefghij\nklmno\n"
        );
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "status\nabcdefghij\nklmno\n"
        );
    }

    #[test]
    fn deleting_the_first_row_leaves_the_second_alone() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;1H\x1b[M");
        assert_eq!(terminal.joined_text().unwrap(), "klmno\n\n\n");
        assert_eq!(terminal.joined_screen_text().unwrap(), "klmno\n\n\n");
    }

    #[test]
    fn deleting_the_second_row_leaves_the_first_alone() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[2;1H\x1b[M");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\n\n\n");
        assert_eq!(terminal.joined_screen_text().unwrap(), "abcdefghij\n\n\n");
    }

    #[test]
    fn deleting_characters_in_the_first_row_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;1H\x1b[3P");
        assert_eq!(terminal.joined_text().unwrap(), "defghij\nklmno\n\n");
        assert_eq!(terminal.joined_screen_text().unwrap(), "defghij\nklmno\n\n");
    }

    #[test]
    fn deleting_characters_in_the_second_row_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[2;1H\x1b[3P");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\nno\n\n");
        assert_eq!(terminal.joined_screen_text().unwrap(), "abcdefghij\nno\n\n");
    }

    #[test]
    fn scrolling_up_inside_a_region_breaks_the_line_at_its_edge() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[2;4r\x1b[4;1H\nnext");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\n\n\nnext");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\n\n\nnext"
        );
    }

    #[test]
    fn scrolling_down_inside_a_region_breaks_the_line_at_its_edge() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[2;4r\x1b[2;1H\x1bMnext");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\nnext\nklmno\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\nnext\nklmno\n"
        );
    }

    #[test]
    fn scrolling_the_screen_down_keeps_the_line_one_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[T\x1b[1;1Htop");
        assert_eq!(terminal.joined_text().unwrap(), "top\nabcdefghij\nklmno\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "top\nabcdefghij\nklmno\n"
        );
    }

    #[test]
    fn resizing_the_primary_screen_reflows_and_keeps_the_line_one_line() {
        for (cols, breaks) in [(5, 3), (8, 4), (12, 4), (20, 5)] {
            let mut terminal = written(10, 6, "abcdefghijklmno\r\nzz");
            terminal.resize(cols, 6).unwrap();
            let want = format!("abcdefghijklmno\nzz{}", "\n".repeat(breaks - 1));
            assert_eq!(terminal.joined_text().unwrap(), want, "{cols} columns");
            assert_eq!(
                terminal.joined_screen_text().unwrap(),
                want,
                "{cols} columns"
            );
        }
    }

    #[test]
    fn resizing_the_alternate_screen_wider_keeps_the_break() {
        for cols in [12, 20] {
            let mut terminal = written(10, 6, "\x1b[?1049habcdefghijklmno\r\nzz");
            terminal.resize(cols, 6).unwrap();
            assert_eq!(
                terminal.joined_screen_text().unwrap(),
                "abcdefghij\nklmno\nzz\n\n\n",
                "{cols} columns"
            );
        }
    }

    // The cases from here hold because of steg's patch to the engine
    // (third_party/ghostty-wrap-marks.patch): upstream keeps its wrap marks through them.

    #[test]
    fn resizing_the_alternate_screen_narrower_breaks_the_line() {
        for (cols, first) in [(5, "abcde"), (8, "abcdefgh")] {
            let mut terminal = written(10, 6, "\x1b[?1049habcdefghijklmno\r\nzz");
            terminal.resize(cols, 6).unwrap();
            assert_eq!(
                terminal.joined_screen_text().unwrap(),
                format!("{first}\nklmno\nzz\n\n\n"),
                "{cols} columns"
            );
        }
    }

    #[test]
    fn rewriting_the_whole_first_row_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;1HMENU  ONE ");
        assert_eq!(terminal.joined_text().unwrap(), "MENU  ONE\nklmno\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "MENU  ONE\nklmno\n\n"
        );
    }

    #[test]
    fn rewriting_the_second_row_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[2;1Hstatus");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\nstatus\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\nstatus\n\n"
        );
    }

    #[test]
    fn redrawing_both_rows_by_the_cursor_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;1HMENU\x1b[2;1Hstatus");
        assert_eq!(terminal.joined_text().unwrap(), "MENUefghij\nstatus\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "MENUefghij\nstatus\n\n"
        );
    }

    #[test]
    fn erasing_the_end_of_the_second_row_and_writing_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[2;1H\x1b[Kstatus");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\nstatus\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\nstatus\n\n"
        );
    }

    #[test]
    fn erasing_the_second_row_and_writing_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[2;1H\x1b[2Kstatus");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\nstatus\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\nstatus\n\n"
        );
    }

    #[test]
    fn erasing_the_display_from_the_second_row_and_writing_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[2;1H\x1b[Jrows");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\nrows\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\nrows\n\n"
        );
    }

    #[test]
    fn erasing_the_display_up_to_the_first_row_and_writing_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;10H\x1b[1J\x1b[1;1Hnew");
        assert_eq!(terminal.joined_text().unwrap(), "new\nklmno\n\n");
        assert_eq!(terminal.joined_screen_text().unwrap(), "new\nklmno\n\n");
    }

    #[test]
    fn erasing_every_character_of_the_second_row_and_writing_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[2;1H\x1b[20Xstatus");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\nstatus\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\nstatus\n\n"
        );
    }

    #[test]
    fn deleting_every_character_of_the_second_row_and_writing_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[2;1H\x1b[20Pstatus");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\nstatus\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\nstatus\n\n"
        );
    }

    #[test]
    fn inserting_characters_in_the_first_row_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;1H\x1b[3@");
        assert_eq!(terminal.joined_text().unwrap(), "   abcdefg\nklmno\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "   abcdefg\nklmno\n\n"
        );
    }

    #[test]
    fn inserting_characters_in_the_second_row_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[2;1H\x1b[3@");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\n   klmno\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\n   klmno\n\n"
        );
    }

    #[test]
    fn redrawing_a_whole_wrapped_line_keeps_it_one_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;1HABCDEFGHIJKLMNO");
        assert_eq!(terminal.joined_text().unwrap(), "ABCDEFGHIJKLMNO\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "ABCDEFGHIJKLMNO\n\n"
        );
    }

    #[test]
    fn wrapping_onto_a_row_that_holds_a_wide_character_joins_the_line() {
        let terminal = written(10, 4, "\x1b[2;1H字\x1b[1;1Habcdefghijklmno");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghijklmno\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghijklmno\n\n"
        );
    }

    #[test]
    fn wrapping_in_insert_mode_joins_the_line() {
        let terminal = written(10, 4, "\x1b[4habcdefghijklmno");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghijklmno\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghijklmno\n\n"
        );
    }

    #[test]
    fn rewriting_the_middle_of_both_rows_keeps_the_line_one_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;4HX\x1b[2;3HY");
        assert_eq!(terminal.joined_text().unwrap(), "abcXefghijklYno\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcXefghijklYno\n\n"
        );
    }

    #[test]
    fn writing_over_the_last_cell_of_the_first_row_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[1;10HX");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghiX\nklmno\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghiX\nklmno\n\n"
        );
    }

    #[test]
    fn writing_over_half_a_wide_character_at_the_start_of_a_row_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghij字klm\x1b[2;2Hx");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\n xklm\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\n xklm\n\n"
        );
    }

    #[test]
    fn deleting_a_line_inside_side_margins_breaks_the_line() {
        let terminal = written(
            10,
            4,
            "abcdefghijklmno\r\nzz\x1b[?69h\x1b[1;5s\x1b[2;1H\x1b[M",
        );
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\nzz\n\n");
        assert_eq!(terminal.joined_screen_text().unwrap(), "abcdefghij\nzz\n\n");
    }

    #[test]
    fn resizing_the_alternate_screen_narrower_then_wider_breaks_the_line() {
        // The wider of the two is a width the screen has had, which the engine takes without
        // making its rows again.
        let mut terminal = Terminal::new(20, 6, 100).unwrap();
        terminal.write(b"\x1b[?1049h");
        terminal.resize(10, 6).unwrap();
        terminal.write(b"abcdefghijklmno\r\nzz");
        terminal.resize(20, 6).unwrap();
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\nklmno\nzz\n\n\n"
        );
    }

    #[test]
    fn resizing_without_wraparound_narrower_then_wider_breaks_the_line() {
        let mut terminal = Terminal::new(20, 4, 100).unwrap();
        terminal.write(b"\x1b[?7l");
        terminal.resize(10, 4).unwrap();
        terminal.write(b"\x1b[?7habcdefghijklmno\x1b[?7l");
        terminal.resize(20, 4).unwrap();
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\nklmno\n\n");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\nklmno\n\n"
        );
    }

    #[test]
    fn blanking_the_half_of_a_wide_character_in_the_first_column_breaks_the_line() {
        // The cursor is on the second half, so the edit also blanks the first column.
        for (edit, second) in [
            ("\x1b[X", "  klm"),
            ("\x1b[P", " klm"),
            ("\x1b[@", "   klm"),
            ("\x1b[4hQ", " Q klm"),
        ] {
            let terminal = written(10, 4, &format!("abcdefghij\u{5b57}klm\x1b[2;2H{edit}"));
            assert_eq!(
                terminal.joined_screen_text().unwrap(),
                format!("abcdefghij\n{second}\n\n"),
                "{edit:?}"
            );
        }
    }

    #[test]
    fn blanking_the_half_of_a_wide_character_in_the_last_column_breaks_the_line() {
        // A right margin a column short of the edge, through the wide character there.
        for (edit, expected) in [
            ("\x1b[@", "a bcdefgh\nklm\n\n"),
            ("\x1b[P", "acdefgh\nklm\n\n"),
            ("\x1b[M", "klm\n\n\n"),
            ("\x1b[L", "\nabcdefgh\nklm\n"),
        ] {
            let terminal = written(
                10,
                4,
                &format!("abcdefgh\u{5b57}klm\x1b[?69h\x1b[1;9s\x1b[1;2H{edit}"),
            );
            assert_eq!(terminal.joined_screen_text().unwrap(), expected, "{edit:?}");
        }
    }

    #[test]
    fn moving_lines_inside_margins_through_a_wide_character_in_the_first_column_breaks_the_line() {
        for edit in ["\x1b[M", "\x1b[L"] {
            let terminal = written(
                10,
                4,
                &format!("abcdefghij\u{5b57}klmnopqrstu\x1b[?69h\x1b[2;5s\x1b[2;2H{edit}"),
            );
            let text = terminal.joined_screen_text().unwrap();
            assert_eq!(text.lines().next(), Some("abcdefghij"), "{edit:?} {text:?}");
        }
    }

    #[test]
    fn a_wrap_that_stays_on_its_row_does_not_join_the_row_below() {
        // A region scroll moves the first row of a wrapped line up from over its second.
        // Then text wraps at the bottom of the region, right of its side margin, where a
        // wrap stays on its row.
        let terminal = written(
            10,
            4,
            "\x1b[2;1Habcdefghijklmno\x1b[1;2r\x1b[S\x1b[?69h\x1b[1;5s\x1b[2;9Hxyz",
        );
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\nz       xy\nklmno\n"
        );
    }

    #[test]
    fn rewriting_the_last_text_before_a_wrapped_wide_character_breaks_the_line() {
        // The wide character did not fit, so the first row's text ends a column short.
        for (edit, first) in [
            ("\x1b[1;9HZ", "abcdefghZ"),
            ("\x1b[?69h\x1b[1;9s\x1b[1;2H\x1b[@", "a bcdefgh"),
        ] {
            let terminal = written(10, 4, &format!("abcdefghi\u{5b57}x{edit}"));
            assert_eq!(
                terminal.joined_screen_text().unwrap(),
                format!("{first}\n\u{5b57}x\n\n"),
                "{edit:?}"
            );
        }
    }

    #[test]
    fn a_wrap_left_pending_over_a_scroll_or_a_restore_joins_only_the_text_it_followed() {
        // The last column is written, so the next character wraps. Before it is printed,
        // the last cell of the row under the cursor becomes another.
        for (between, expected) in [
            ("\x1b[S", "ABCDEFGHIJ\nxy\n\n"),
            ("\x1b[T", "\nxycdefghij\nABCDEFGHIJ\n"),
            ("\x1b7\x1b[1;10HZ\x1b8", "abcdefghiZ\nxyCDEFGHIJ\n\n"),
        ] {
            let terminal = written(
                10,
                4,
                &format!("\x1b[2;1HABCDEFGHIJ\x1b[1;1Habcdefghij{between}xy"),
            );
            assert_eq!(
                terminal.joined_screen_text().unwrap(),
                expected,
                "{between:?}"
            );
        }
    }

    #[test]
    fn a_wrap_left_pending_over_a_change_of_colour_still_joins() {
        let terminal = written(10, 4, "abcdefghij\x1b[31m\x1b[?25lk\u{301}");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghijk\u{301}\n\n"
        );
    }

    #[test]
    fn a_wrap_after_a_combining_mark_on_the_last_character_still_joins() {
        let terminal = written(10, 4, "abcdefghij\u{301}k");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\u{301}k\n\n"
        );
    }

    #[test]
    fn a_wide_character_that_wraps_over_another_adds_no_space_before_it() {
        let terminal = written(10, 4, "\x1b[2;1Ha\u{4e16}cd\x1b[1;1Habcdefghi\u{5b57}");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghi\u{5b57} cd\n\n"
        );
    }

    #[test]
    fn moving_lines_inside_margins_over_the_gap_before_a_wide_character_breaks_the_line() {
        // The margins are far from the last column, but the gap there is taken all the same.
        // The row under the region keeps the wide character.
        let terminal = written(
            10,
            4,
            "\x1b[2;1Habcdefghi\u{5b57}x\x1b[1;2r\x1b[?69h\x1b[1;3s\x1b[1;1H\x1b[L",
        );
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "\n   defghi\n\u{5b57}x\n"
        );
    }

    #[test]
    fn moving_lines_inside_margins_through_the_last_wide_character_before_a_gap_breaks_the_line() {
        // The right margin is two columns short of the edge, and the wide character across
        // it is the last text of its row.
        let terminal = written(10, 4, "abcdefg\u{4e16}\u{5b57}x\x1b[?69h\x1b[5;8s\x1b[S");
        let text = terminal.joined_screen_text().unwrap();
        assert!(!text.lines().next().unwrap().contains('x'), "{text:?}");
    }

    #[test]
    fn what_a_scrolled_clear_keeps_above_the_alternate_screen_is_joined_to_nothing() {
        // The clear keeps the screen's row above it, wrap mark and all. The screen then
        // scrolls on, and a taller one takes that row back.
        let mut terminal = written(10, 3, "\x1b[?1049habcdefghijk\x1b[2K\x1b[22J");
        terminal.write(b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ");
        terminal.resize(10, 4).unwrap();
        let text = terminal.joined_screen_text().unwrap();
        assert_eq!(text.lines().next(), Some("abcdefghij"), "{text:?}");
    }

    #[test]
    fn a_run_of_wide_characters_that_blanks_the_text_before_a_gap_breaks_the_line() {
        // A right margin a column short of the edge. A wide character does not fit there, so
        // the column, the last of the row's text, is blanked and the run wraps inside the
        // margin.
        let terminal = written(
            10,
            4,
            "abcdefghi\u{5b57}x\x1b[?2027l\x1b[?69h\x1b[3;9s\x1b[1;3H\u{4e16}\u{4e16}\u{4e16}\u{4e16}",
        );
        let text = terminal.joined_screen_text().unwrap();
        assert_eq!(
            text.lines().next(),
            Some("ab\u{4e16}\u{4e16}\u{4e16}"),
            "{text:?}"
        );
    }

    #[test]
    fn a_shell_that_returns_to_the_second_row_while_a_command_is_typed_breaks_it() {
        let terminal = written(10, 4, "abcdefghij \r\x1b[Kk\rkl");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\nkl\n\n");
        assert_eq!(terminal.joined_screen_text().unwrap(), "abcdefghij\nkl\n\n");
    }

    #[test]
    fn a_line_of_three_rows_scrolled_in_a_region_breaks_at_its_edge() {
        let terminal = written(10, 4, "abcdefghijklmnopqrstuvw\x1b[2;4r\x1b[4;1H\nnext");
        assert_eq!(terminal.joined_text().unwrap(), "abcdefghij\nuvw\n\nnext");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghij\nuvw\n\nnext"
        );
    }

    /// The header was the first row of a wrapped line before it was rewritten, so the engine
    /// still marks it as wrapping. A longer line then wraps and scrolls in the region under
    /// it, until a row that continues that line is the region's first.
    #[test]
    fn a_wrapped_line_scrolling_under_a_rewritten_header_is_not_joined_to_it() {
        for (screen, history) in [("", true), ("\x1b[?1049h", false)] {
            let terminal = written(
                10,
                4,
                &format!(
                    "{screen}abcdefghijklmno\x1b[1;1HTITLE     \x1b[2;4r\x1b[4;1H\r\n\
                     abcdefghijklmnopqrstuvw\r\n"
                ),
            );
            let want = "TITLE\nklmnopqrstuvw\n";
            assert_eq!(terminal.joined_screen_text().unwrap(), want);
            if history {
                assert_eq!(terminal.joined_text().unwrap(), want);
            }
        }
    }

    /// The engine scrolls a region that lies over two of its pages by another path. At 200
    /// columns a page holds a few hundred rows, and every place one can end is met by adding
    /// one row of history at a time.
    #[test]
    fn a_region_over_two_pages_of_the_engine_breaks_the_line_at_its_edge() {
        let mut terminal = Terminal::new(200, 4, 5_000).unwrap();
        let typed = format!("\x1b[H\x1b[2J{}uvw\x1b[2;4r\x1b[4;1H\n", "x".repeat(400));
        let want = format!("{}\nuvw\n\n", "x".repeat(200));
        for history in 0..1_000 {
            terminal.write(typed.as_bytes());
            assert_eq!(
                terminal.joined_screen_text().unwrap(),
                want,
                "after {history} rows"
            );
            terminal.write(b"\x1b[r\x1b[4;1H\n");
        }
    }

    #[test]
    fn a_wrap_at_the_right_margin_breaks_the_line() {
        let terminal = written(10, 4, "abcdefghijklmno\x1b[?69h\x1b[1;5s\x1b[1;5HXY");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdXfghij\nYlmno\n\n"
        );
    }

    #[test]
    fn a_wrap_to_a_left_margin_breaks_the_line() {
        let terminal = written(10, 4, "\x1b[?69h\x1b[3;10s\x1b[1;3Habcdefghijkl");
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "  abcdefgh\n  ijkl\n\n"
        );
    }

    /// Below a scroll region, the screen's last row wraps onto itself.
    #[test]
    fn a_wrap_that_stays_on_its_row_does_not_join_it_to_the_row_above() {
        let terminal = written(
            10,
            4,
            "\x1b[3;1Habcdefghijklmno\x1b[1;2r\x1b[4;1H0123456789XY",
        );
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "\n\nabcdefghij\nXY23456789"
        );
    }

    /// A resize clears no prompt, so one that wrapped is reflowed as any wrapped line is.
    #[test]
    fn a_wrapped_prompt_is_kept_and_reflowed_by_a_resize() {
        let mut terminal = written(10, 4, "\x1b]133;A;redraw=1\x07abcdefghijklmno");
        terminal.resize(12, 4).unwrap();
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghijklmno\n\n"
        );
    }

    /// The engine reflows rows by the other mark, which is left alone, so widening the pane
    /// lays two rows that both hold text out as it did before the patch.
    #[test]
    fn widening_after_the_second_row_was_rewritten_reflows_as_one_line() {
        let mut terminal = written(10, 4, "abcdefghijklmno\x1b[2;1Hstatus");
        terminal.resize(20, 4).unwrap();
        assert_eq!(
            terminal.joined_screen_text().unwrap(),
            "abcdefghijstatus\n\n\n"
        );
    }

    /// Reflow does read the mark the patch clears: upstream gives a blank row that carries
    /// it no row of its own, so what follows moves up onto the line above the blank one
    /// (`abcdefghijzz` at 20 columns). Cleared, the row under the blank one stays a line of
    /// its own, and the cursor stays on it.
    #[test]
    fn resizing_over_an_erased_second_row_does_not_pull_the_line_below_up() {
        for (cols, want, cursor) in [
            (8, "abcdefghij\nzz\n\n\n", (2, 2)),
            (20, "abcdefghij\nzz\n\n\n\n", (2, 1)),
        ] {
            let mut terminal = written(10, 6, "abcdefghijklmno\r\nzz\x1b[2;1H\x1b[2K\x1b[3;3H");
            terminal.resize(cols, 6).unwrap();
            assert_eq!(
                terminal.joined_screen_text().unwrap(),
                want,
                "{cols} columns"
            );
            let at = terminal.screen().unwrap().cursor;
            assert_eq!((at.x, at.y), cursor, "{cols} columns");
        }
    }

    fn shown(screen: &steg_sdk::Screen) -> Vec<String> {
        screen
            .rows
            .iter()
            .map(|row| row.iter().map(|run| run.text.as_str()).collect())
            .collect()
    }

    fn whole(update: ScreenUpdate) -> (steg_sdk::Screen, u64) {
        match update {
            ScreenUpdate::Full { screen, seq } => (screen, seq),
            other @ (ScreenUpdate::Unchanged
            | ScreenUpdate::Delta { .. }
            | ScreenUpdate::Ended { .. }) => panic!("expected a whole screen, got {other:?}"),
        }
    }

    #[test]
    fn a_marked_frame_is_not_shown_until_it_ends() {
        let mut term = Terminal::new(20, 4, 100).unwrap();
        term.write(b"before");
        let (_, seen) = whole(term.changes_since(None).unwrap());
        term.write(b"\x1b[?2026h\x1b[Hafter!\x1b[?2004h");

        let held = term.screen().unwrap();
        assert_eq!(shown(&held)[0], "before");
        assert_eq!(held.cursor.x, 6);
        assert!(!held.bracketed_paste);
        let (frame, seq) = whole(term.changes_since(Some(seen)).unwrap());
        assert_eq!(frame, held);
        term.write(b"\r\nmore");
        assert_eq!(
            term.changes_since(Some(seq)).unwrap(),
            ScreenUpdate::Unchanged
        );
        let (for_a_new_caller, seq) = whole(term.changes_since(None).unwrap());
        assert_eq!(for_a_new_caller, held);

        term.write(b"\x1b[?2026l");
        let ScreenUpdate::Delta {
            rows,
            bracketed_paste,
            ..
        } = term.changes_since(Some(seq)).unwrap()
        else {
            panic!("expected the rows that changed");
        };
        let changed: Vec<u16> = rows.iter().map(|(y, _)| *y).collect();
        assert!(changed.contains(&0) && changed.contains(&1), "{changed:?}");
        assert!(bracketed_paste);
    }

    #[test]
    fn a_frame_ended_and_begun_in_one_write_is_shown() {
        let mut term = Terminal::new(20, 4, 100).unwrap();
        term.write(b"\x1b[?2026h");
        let (_, mut seen) = whole(term.changes_since(None).unwrap());
        let mut numbers = vec![term.held_frame().unwrap()];
        for n in 0..5 {
            term.write(format!("\x1b[Hframe {n}\x1b[?2026l\x1b[?2026h\x1b[Hhidden!").as_bytes());
            let (screen, seq) = whole(term.changes_since(Some(seen)).unwrap());
            assert_eq!(shown(&screen)[0], format!("frame {n}"));
            seen = seq;
            numbers.push(term.held_frame().unwrap());
        }
        assert!(
            numbers.windows(2).all(|pair| pair[1] > pair[0]),
            "{numbers:?}"
        );
    }

    #[test]
    fn marking_again_during_a_frame_is_the_same_frame() {
        let mut term = Terminal::new(20, 4, 100).unwrap();
        term.write(b"one\x1b[?2026h\x1b[Htwo");
        let number = term.held_frame();
        term.write(b"\x1b[?2026h");
        assert_eq!(term.held_frame(), number);
        assert_eq!(shown(&term.screen().unwrap())[0], "one");

        term.end_hold();
        assert_eq!(term.held_frame(), None);
        assert_eq!(shown(&term.screen().unwrap())[0], "two");
    }

    #[test]
    fn a_resize_and_a_reset_end_a_frame() {
        let mut term = Terminal::new(20, 4, 100).unwrap();
        term.write(b"one\x1b[?2026h\x1b[Htwo");
        term.resize(30, 4).unwrap();
        assert_eq!(term.held_frame(), None);
        assert_eq!(shown(&term.screen().unwrap())[0], "two");

        term.write(b"\x1b[?2026h\x1b[Hsix");
        term.write(b"\x1bcafter");
        assert_eq!(term.held_frame(), None);
        assert_eq!(shown(&term.screen().unwrap())[0], "after");
    }

    #[test]
    fn a_held_frame_of_the_alternate_screen_has_no_row_identity() {
        let mut term = Terminal::new(20, 4, 100).unwrap();
        term.write(b"a\r\nb\r\nc\r\nd\r\ne\r\n\x1b[?1049h\x1b[Hfull\x1b[?2026h\x1b[?1049l");
        let held = term.screen().unwrap();
        assert!(held.alternate_screen);
        assert_eq!(held.top_row, held.oldest_row);
        assert_eq!(shown(&held)[0], "full");
    }

    #[test]
    fn a_held_frame_joins_its_wrapped_lines() {
        let mut term = Terminal::new(10, 4, 100).unwrap();
        term.write(b"abcdefghijklm\r\nnext");
        let live = term.joined_screen_text().unwrap();
        term.write(b"\x1b[?2026h\x1b[2J\x1b[Hgone");
        assert_eq!(term.joined_screen_text().unwrap(), live);
        assert!(live.starts_with("abcdefghijklm\nnext"), "{live:?}");
    }

    #[test]
    fn frames_that_begin_and_end_as_rows_are_pruned_keep_their_rows() {
        let mut term = Terminal::new(40, 10, 300).unwrap();
        let mut written = 0_u64;
        let mut pruned = 0;
        for round in 0..200 {
            let mut bytes = String::new();
            for _ in 0..20 {
                bytes.push_str("\x1b[?2026l");
                bytes.push_str(&line_feed_bytes(written));
                written += 1;
                bytes.push_str("\x1b[?2026h");
            }
            // Enough after the last frame began to prune its top row, in some rounds.
            for _ in 0..(round % 7) * 150 {
                bytes.push_str(&line_feed_bytes(written));
                written += 1;
            }
            term.write(bytes.as_bytes());

            let held = term.screen().unwrap();
            assert!(held.top_row.epoch == held.oldest_row.epoch);
            if held.top_row == held.oldest_row {
                pruned += 1;
                continue;
            }
            let page = term.page(held.top_row, 1).unwrap();
            let there: String = page.rows[0].1.iter().map(|run| run.text.as_str()).collect();
            assert_eq!(there, shown(&held)[0], "round {round}");
        }
        assert!(pruned > 0, "no frame outlived its top row");

        term.end_hold();
        let kept = term.text().unwrap();
        let kept: Vec<&str> = kept.lines().filter(|line| !line.is_empty()).collect();
        let first = written - kept.len() as u64;
        for (line, number) in kept.iter().zip(first..) {
            assert_eq!(*line, line_rendered_text(number));
        }
    }

    #[test]
    fn only_the_modes_for_marked_frames_and_focus_are_answered_about() {
        let mut term = Terminal::new(20, 4, 100).unwrap();
        term.write(b"\x1b[?2026$p\x1b[?2004$p\x1b[?1004$p\x1b[4$p");
        assert_eq!(term.take_replies(), b"\x1b[?2026;2$y\x1b[?1004;2$y");
        term.write(b"\x1b[?2026h\x1b[?2026$p");
        assert_eq!(term.take_replies(), b"\x1b[?2026;1$y");
    }

    #[test]
    fn turning_focus_reporting_on_reports_the_keyboard_as_it_stands() {
        for (has, reply) in [
            (Some(true), &b"\x1b[I"[..]),
            (Some(false), b"\x1b[O"),
            (None, b""),
        ] {
            let mut term = Terminal::new(20, 4, 100).unwrap();
            if let Some(has) = has {
                term.set_keyboard(has);
            }
            assert_eq!(term.take_replies(), b"", "{has:?}: the mode is off");

            term.write(b"\x1b[?1004h");
            assert_eq!(term.take_replies(), reply, "{has:?}");

            term.write(b"\x1b[?1004h more");
            assert_eq!(term.take_replies(), b"", "{has:?}: it was on already");
        }
    }

    #[test]
    fn each_change_of_the_keyboard_is_reported_once_while_the_mode_is_on() {
        let mut term = Terminal::new(20, 4, 100).unwrap();
        term.write(b"\x1b[?1004h");
        for (has, reply) in [
            (true, &b"\x1b[I"[..]),
            (true, b""),
            (false, b"\x1b[O"),
            (false, b""),
        ] {
            term.set_keyboard(has);
            assert_eq!(term.take_replies(), reply, "{has}");
        }

        term.write(b"\x1b[?1004l");
        term.set_keyboard(true);
        assert_eq!(term.take_replies(), b"");
    }

    #[test]
    fn a_new_run_has_focus_reporting_off_and_is_told_when_it_turns_it_on() {
        let mut term = Terminal::new(20, 4, 100).unwrap();
        term.set_keyboard(true);
        term.write(b"\x1b[?1004h");
        term.start_again(20, 4);
        assert_eq!(term.take_replies(), b"");

        term.set_keyboard(false);
        assert_eq!(term.take_replies(), b"");
        term.write(b"\x1b[?1004h");
        assert_eq!(term.take_replies(), b"\x1b[O");
    }
}

#[cfg(test)]
mod theme_colour_tests {
    use steg_sdk::{Rgb, ThemeColours};

    use super::Terminal;

    // The bytes of a line ending among them, so that a reply holding one would show.
    const COLOURS: ThemeColours = ThemeColours {
        text: Rgb {
            r: 0x0d,
            g: 0x0a,
            b: 0xff,
        },
        background: Rgb {
            r: 0x1c,
            g: 0x1b,
            b: 0x21,
        },
    };

    const TEXT: &[u8] = b"\x1b]10;rgb:0d0d/0a0a/ffff";
    const GROUND: &[u8] = b"\x1b]11;rgb:1c1c/1b1b/2121";

    fn terminal() -> Terminal {
        let mut term = Terminal::new(20, 4, 100).unwrap();
        term.set_theme_colours(COLOURS);
        term
    }

    fn replies(term: &mut Terminal, written: &[u8]) -> Vec<u8> {
        term.write(written);
        term.take_replies()
    }

    #[test]
    fn a_colour_question_goes_unanswered_until_a_window_has_said() {
        let mut term = Terminal::new(20, 4, 100).unwrap();
        assert_eq!(replies(&mut term, b"\x1b]10;?\x07\x1b]11;?\x07"), b"");
        // Nor when the program has set colours the engine could answer with.
        let set = b"\x1b]10;#ff0000\x07\x1b]11;#00ff00\x07\x1b]10;?;?\x07";
        assert_eq!(replies(&mut term, set), b"");
    }

    #[test]
    fn each_answer_is_the_windows_colour_and_ends_as_the_question_did() {
        let mut term = terminal();
        for (question, answer) in [
            (&b"\x1b]10;?\x07"[..], [TEXT, b"\x07"].concat()),
            (b"\x1b]10;?\x1b\\", [TEXT, b"\x1b\\"].concat()),
            (b"\x1b]11;?\x07", [GROUND, b"\x07"].concat()),
            (b"\x1b]11;?\x1b\\", [GROUND, b"\x1b\\"].concat()),
        ] {
            assert_eq!(replies(&mut term, question), answer, "{question:?}");
        }
    }

    #[test]
    fn a_colour_the_program_set_itself_changes_no_answer() {
        let mut term = terminal();
        let written = b"\x1b]10;#ff0000\x07\x1b]11;#00ff00\x07\x1b]10;?\x07\x1b]11;?\x07";
        let answer = [TEXT, b"\x07", GROUND, b"\x07"].concat();
        assert_eq!(replies(&mut term, written), answer);
    }

    #[test]
    fn one_question_for_both_is_answered_for_both_and_nothing_else_it_asks() {
        let mut term = terminal();
        let both = [TEXT, b"\x1b\\", GROUND, b"\x1b\\"].concat();
        assert_eq!(replies(&mut term, b"\x1b]10;?;?\x1b\\"), both);
        // The third is the cursor's, which the engine answers once the program has set one.
        let asked = b"\x1b]12;#ff0000\x07\x1b]10;?;?;?\x1b\\";
        assert_eq!(replies(&mut term, asked), both);
        let unanswered = b"\x1b]12;?\x07\x1b]4;1;?\x07\x1b[?996n\x1b]21;foreground=?\x07";
        assert_eq!(replies(&mut term, unanswered), b"");
    }

    #[test]
    fn a_run_started_again_is_still_told() {
        let mut term = terminal();
        term.start_again(20, 4);
        term.take_replies();
        assert_eq!(
            replies(&mut term, b"\x1b]11;?\x07"),
            [GROUND, b"\x07"].concat()
        );
    }

    #[test]
    fn saying_the_colours_changes_no_row_sent_to_a_client() {
        let mut term = Terminal::new(20, 4, 100).unwrap();
        term.write(b"plain \x1b[7minverse\x1b[m \x1b[31;44mred\x1b[m\r\n\x1b[1mbold");
        let before = term.screen().unwrap();

        term.set_theme_colours(COLOURS);

        assert_eq!(term.screen().unwrap().rows, before.rows);
        assert_eq!(term.screen().unwrap().cursor, before.cursor);
    }
}

#[cfg(test)]
mod keyboard_group_tests {
    use super::{Groups, ScreenUpdate, Terminal};

    const SHELL: Groups = Groups { own: 1, front: 1 };
    const JOB: Groups = Groups { own: 1, front: 2 };
    const OTHER: Groups = Groups { own: 1, front: 3 };
    const PUSH: &[u8] = b"\x1b[>1u";

    fn terminal() -> Terminal {
        Terminal::new(20, 5, 100).unwrap()
    }

    #[test]
    fn a_terminal_with_no_group_source_has_the_protocol_in_force_after_a_push() {
        let mut terminal = terminal();
        terminal.write(PUSH);
        assert!(terminal.disambiguates_keys());
        assert!(terminal.noted_groups().is_empty());
    }

    #[test]
    fn the_first_push_is_noted_against_the_group_in_front_and_goes_when_it_is_gone() {
        let mut terminal = terminal();
        terminal.write_from(PUSH, || Some(JOB));
        assert_eq!(terminal.noted_groups(), [2]);
        assert!(terminal.disambiguates_keys());

        terminal.set_groups(Some(SHELL));
        assert!(
            !terminal.disambiguates_keys(),
            "the program is not in front"
        );
        terminal.set_groups(Some(JOB));
        assert!(terminal.disambiguates_keys());

        terminal.drop_groups(&[2]);
        assert!(terminal.noted_groups().is_empty());
        assert!(!terminal.disambiguates_keys());
    }

    #[test]
    fn a_program_is_told_none_when_the_group_that_asked_is_not_in_front() {
        let mut terminal = terminal();
        terminal.write_from(PUSH, || Some(JOB));

        terminal.set_groups(Some(SHELL));
        terminal.write(b"\x1b[?u");
        assert_eq!(terminal.take_replies(), b"\x1b[?0u");

        terminal.set_groups(Some(JOB));
        terminal.write(b"\x1b[?u");
        assert_eq!(terminal.take_replies(), b"\x1b[?1u");
    }

    #[test]
    fn a_set_renames_the_top_entry_to_the_group_that_set_it() {
        let mut terminal = terminal();
        terminal.write_from(PUSH, || Some(JOB));
        terminal.write_from(b"\x1b[=1u", || Some(OTHER));
        assert_eq!(terminal.noted_groups(), [3]);
    }

    #[test]
    fn a_group_that_cannot_be_read_matches_nothing() {
        let mut terminal = terminal();
        terminal.write_from(PUSH, || None);
        assert!(!terminal.disambiguates_keys());
        terminal.set_groups(Some(JOB));
        assert!(!terminal.disambiguates_keys());
    }

    #[test]
    fn a_gone_group_under_the_top_loses_its_entry() {
        let mut terminal = terminal();
        terminal.write_from(PUSH, || Some(JOB));
        terminal.write_from(PUSH, || Some(OTHER));
        terminal.drop_groups(&[2]);
        assert_eq!(terminal.noted_groups(), [3]);
        assert!(terminal.disambiguates_keys());

        terminal.write_from(b"\x1b[<u", || Some(OTHER));
        terminal.set_groups(Some(JOB));
        assert!(!terminal.disambiguates_keys());
        assert!(terminal.noted_groups().is_empty());
    }

    #[test]
    fn a_command_ended_mark_drops_the_panes_own_entries_and_no_other() {
        for mark in [&b"\x1b]133;D;0\x07"[..], b"\x1b]133;D\x07"] {
            let mut terminal = terminal();
            terminal.write_from(PUSH, || Some(JOB));
            terminal.write_from(PUSH, || Some(SHELL));
            terminal.write_from(b"\x1b[?1049h\x1b[>1u", || Some(SHELL));
            terminal.write_from(mark, || Some(SHELL));
            assert_eq!(terminal.noted_groups(), [2], "{mark:?}");
        }
    }

    #[test]
    fn a_mark_in_the_same_piece_as_a_later_push_leaves_that_push() {
        let mut terminal = terminal();
        terminal.write_from(b"\x1b[>1u\x1b]133;D;0\x07\x1b[>1u", || Some(SHELL));
        assert_eq!(terminal.noted_groups(), [1]);
        terminal.write_from(b"\x1b[<u", || Some(SHELL));
        assert!(terminal.noted_groups().is_empty());
    }

    #[test]
    fn a_change_in_who_is_in_front_alone_makes_an_update_and_the_screen_says_it() {
        let mut terminal = terminal();
        let ScreenUpdate::Full { screen, mut seq } = terminal.changes_since(None).unwrap() else {
            panic!("the first update is the whole screen");
        };
        assert!(!screen.disambiguate_keys);

        terminal.write_from(PUSH, || Some(JOB));
        for (front, in_force) in [(JOB, true), (SHELL, false), (JOB, true)] {
            terminal.set_groups(Some(front));
            let update = terminal.changes_since(Some(seq)).unwrap();
            let ScreenUpdate::Delta {
                rows,
                disambiguate_keys,
                seq: next,
                ..
            } = update
            else {
                panic!("an update with no rows, got {update:?}");
            };
            assert!(rows.is_empty());
            assert_eq!(disambiguate_keys, in_force);
            assert_eq!(terminal.screen().unwrap().disambiguate_keys, in_force);
            seq = next;
        }
        assert_eq!(
            terminal.changes_since(Some(seq)).unwrap(),
            ScreenUpdate::Unchanged
        );
    }

    #[test]
    fn a_held_frame_says_who_is_in_front_now() {
        let mut terminal = terminal();
        terminal.write_from(b"\x1b[>1u\x1b[?2026h", || Some(JOB));
        assert!(terminal.screen().unwrap().disambiguate_keys);
        terminal.set_groups(Some(SHELL));
        assert!(!terminal.screen().unwrap().disambiguate_keys);
    }

    #[test]
    fn a_change_in_who_is_in_front_is_sent_while_a_frame_is_held() {
        let mut terminal = terminal();
        terminal.write_from(b"\x1b[>1u\x1b[?2026h", || Some(JOB));
        let ScreenUpdate::Full { screen, mut seq } = terminal.changes_since(None).unwrap() else {
            panic!("the first update is the whole screen");
        };
        assert!(screen.disambiguate_keys);

        for (front, in_force) in [(SHELL, false), (JOB, true)] {
            terminal.set_groups(Some(front));
            let update = terminal.changes_since(Some(seq)).unwrap();
            let ScreenUpdate::Full { screen, seq: next } = update else {
                panic!("the held frame again, got {update:?}");
            };
            assert_eq!(screen.disambiguate_keys, in_force);
            seq = next;
            assert_eq!(
                terminal.changes_since(Some(seq)).unwrap(),
                ScreenUpdate::Unchanged
            );
        }
    }

    #[test]
    fn output_with_no_push_or_set_does_not_ask_for_the_groups() {
        let mut terminal = terminal();
        terminal.write_from(b"text\x1b[<u\x1bc\x1b]133;D;0\x07", || {
            panic!("nothing was asked")
        });
    }
}
