//! The shapes a client draws a terminal's screen from.
//!
//! doc-16 R105's named exception: the terminal engine and the behaviour
//! that reads it stay in the kernel, but what it holds and what a client
//! draws from are different shapes, and this module is the second one
//! (decision-2 section 3, doc-9 R14).
//!
//! TASK-1.47 puts these on the wire (this module's own doc used to say
//! "whichever task" - this is it, R106): every shape an attachment's own
//! stream carries (the snapshot, and the updates that follow it) derives
//! `serde`, already allowed in this crate for exactly this (`boundaries.
//! toml`'s `[steg-sdk]`). `RowId`/`Page` now derive it too (TASK-1.115,
//! `pane.page`'s own wire shape).

use serde::{Deserialize, Serialize};

use crate::layout::Size;

/// A resolved 24-bit colour.
///
/// Always resolved: the server resolves a cell's palette index, or its
/// default colour, before it reaches here, so a client never needs a
/// palette (decision-2 section 3). A client with sixteen colours of its own
/// can use them through [`CellStyle::fg_ansi`] and its two neighbours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgb {
    /// Red component.
    pub r: u8,
    /// Green component.
    pub g: u8,
    /// Blue component.
    pub b: u8,
}

/// The text and ground colours of the terminal theme a window draws with, as it declares them
/// (`session.declare-theme-colours`) and as a program that asks is told them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeColours {
    /// The text colour.
    pub text: Rgb,
    /// The background colour.
    pub background: Rgb,
}

/// The underline styles a cell can carry (decision-2 section 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Underline {
    /// No underline.
    None,
    /// A single line.
    Single,
    /// Two lines.
    Double,
    /// A wavy line.
    Curly,
    /// A dotted line.
    Dotted,
    /// A dashed line.
    Dashed,
}

/// Whether a cell is a wide character, the spacer after one, or neither
/// (decision-2 section 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Wide {
    /// Not a wide character; this cell is one column wide.
    Narrow,
    /// A wide character; this cell and the next are its two columns.
    Wide,
    /// The second column of the wide character before this one. Carries
    /// no text of its own and is never drawn.
    SpacerTail,
    /// A filler cell at the end of a soft-wrapped line, left by a wide
    /// character that did not fit.
    SpacerHead,
}

/// The visual attributes shared by every cell in one [`Run`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellStyle {
    /// The resolved foreground colour, or `None` for the default.
    pub fg: Option<Rgb>,
    /// The resolved background colour, or `None` for the default.
    pub bg: Option<Rgb>,
    /// Bold.
    pub bold: bool,
    /// Italic.
    pub italic: bool,
    /// Faint (reduced intensity).
    pub faint: bool,
    /// Blinking.
    pub blink: bool,
    /// Foreground and background swapped.
    pub inverse: bool,
    /// Invisible (text hidden, cell still occupies its column).
    pub invisible: bool,
    /// Struck through.
    pub strikethrough: bool,
    /// A line above the text.
    pub overline: bool,
    /// The underline style, if any.
    pub underline: Underline,
    /// The underline's own colour, or `None` to use the foreground.
    pub underline_colour: Option<Rgb>,
    /// Whether this cell is a wide character or one of its spacers.
    pub wide: Wide,
    /// Whether this cell is part of a hyperlink (doc-9 R116).
    ///
    /// Presence only: a link's address is asked for by cell, not carried
    /// here, and two adjacent links are not told apart by this flag alone.
    pub link: bool,
    /// Which of the sixteen terminal colours `fg` is, 0 to 15, or `None` when
    /// it is any other colour or the program has changed that one (OSC 4).
    ///
    /// `fg` is always filled as well, so a client may ignore this. A number
    /// above 15 means nothing and is read as `None`. Older servers send none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fg_ansi: Option<u8>,
    /// The same for `bg`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg_ansi: Option<u8>,
    /// The same for `underline_colour`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underline_ansi: Option<u8>,
}

/// One run of cells sharing the same [`CellStyle`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    /// The run's text, one grapheme cluster per cell it covers (fewer
    /// characters than cells when it covers a wide character, since the
    /// wide character's spacer carries no text of its own).
    pub text: String,
    /// The style shared by every cell this run covers.
    pub style: CellStyle,
}

/// One screen row, as the attribute runs that make it up (decision-2
/// section 3: "a row is attribute runs ..., not a cell array").
pub type Row = Vec<Run>;

/// The cursor's visual shape (decision-2 section 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CursorShape {
    /// A thin vertical bar.
    Bar,
    /// A filled block.
    Block,
    /// A line under the cell.
    Underline,
    /// An outlined, unfilled block.
    BlockHollow,
}

/// The program's own choice, decided (the-cursor-animates-by-default,
/// spec.md's Design section "The program's own choice, decided").
///
/// `NoRequest` is this enum's `Default` (`the-cursor-animates-by-default/
/// 03-the-fact-on-the-wire`, `.claude/rules/sdk.md`'s field-addition rule):
/// an older server's `Cursor`, decoded by a newer client, carries no
/// `blink_request` key at all, and `NoRequest` - "nothing overrides the
/// engine's own default" - is exactly what that server's silence means,
/// the same conservative fallback the watcher itself uses for everything
/// it cannot resolve with confidence (spec.md's Design, "The residual,
/// named plainly, and the conservative fallback": "`Steady` is therefore
/// only ever reported on a confident, exact match").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum BlinkRequest {
    /// The program has made no request the watcher has seen; nothing
    /// overrides the engine's own default.
    #[default]
    NoRequest,
    /// The program's most recent request was for a blinking cursor.
    Blinking,
    /// The program's most recent request was for a steady cursor.
    Steady,
}

/// Where the cursor is, and how it should be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    /// Column, zero-indexed.
    pub x: u16,
    /// Row, zero-indexed.
    pub y: u16,
    /// Whether the cursor is visible at all.
    pub visible: bool,
    /// Whether the cursor should blink.
    pub blinking: bool,
    /// The program's own most recent request for a blinking or a steady
    /// cursor, if any (`the-cursor-animates-by-default/
    /// 03-the-fact-on-the-wire`; R5) - a different question from
    /// `blinking` above, which is the engine's own current render state,
    /// never replaced by this field. `#[serde(default)]`
    /// (`.claude/rules/sdk.md`): this field was added to an
    /// already-shipped record, so an older server's `Cursor` - carrying
    /// no `blink_request` key at all - still decodes, defaulting to
    /// `BlinkRequest::NoRequest` rather than failing the whole struct.
    #[serde(default)]
    pub blink_request: BlinkRequest,
    /// The cursor's shape.
    pub shape: CursorShape,
}

/// Which mouse events a pane's program has asked to be told about (R4, R5;
/// DEC private modes 1000/1002/1003).
///
/// Mode 9 (X10, the oldest and least capable) is deliberately left out of
/// this cut's own enum: no program R12 names (vim, tmux, htop, less) ever
/// asks for only X10 on its own terminfo-driven `smkx`-class entry into
/// mouse mode (confirmed against `infocmp`'s own capabilities for each, the
/// same way R10's module doc confirms `smkx`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseTracking {
    /// Mode 1000: a button press or release only.
    Normal,
    /// Mode 1002: [`Normal`](MouseTracking::Normal), plus movement while a
    /// button is held.
    Button,
    /// Mode 1003: every movement, button held or not.
    Any,
}

/// How a mouse report a pane's program asked for is encoded on the wire
/// back to it (R4, R5; DEC private modes 1005/1006/1015).
///
/// Mode 1016 (SGR-pixels) is deliberately left out, for the same reason
/// [`MouseTracking`] leaves out X10: no named program asks for only it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseFormat {
    /// The original byte-encoded format, limited to coordinates below 223.
    Normal,
    /// Mode 1005: coordinates encoded as UTF-8.
    Utf8,
    /// Mode 1006: coordinates encoded as decimal text (SGR), with no
    /// coordinate limit.
    Sgr,
    /// Mode 1015: urxvt's own decimal-text encoding.
    Urxvt,
}

/// A pane's program's mouse-reporting mode: which events it asked to be
/// told about, and in which format (R4, R5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseMode {
    /// Which events are reported.
    pub tracking: MouseTracking,
    /// How each report is encoded.
    pub format: MouseFormat,
}

/// A terminal's screen: every row, the cursor, and the terminal's size (AC
/// #1; decision-2 section 3: "Snapshot, as plain data... sequence number,
/// size, the screen as rows... the cursor" - `size` closes a field
/// decision-2 already specified that TASK-1.47 left out; TASK-1.114 is the
/// one that reads and reports it, since no caller declared one before it).
///
/// A changed size reaches a client only through a `Screen`, never a bare
/// field on [`ScreenUpdate::Delta`] (TASK-1.114; doc-14's own Size section
/// now specifies this - a size change on an attachment whose own
/// last-told size is stale is delivered as a fresh `Full`, which already
/// carries the current size by construction, never as a bare field on
/// `Delta`: see `crates/server/src/pane.rs`'s own `Attachment::
/// last_told_size` for the mechanism, and the review finding recorded on
/// TASK-1.114's own notes for why - whether a *given attachment* has
/// already been told the current size is attachment-local state the
/// kernel has no way to see, so the kernel cannot decide, call by call,
/// whether a `size` field on `Delta` would be `Some` or `None` for any one
/// caller sharing this terminal's single `changes_since`). Attaching
/// always reads a fresh `Screen` already, so no caller is ever left
/// without a size at all.
///
/// Also carries the four input-mode facts R4 names (doc-16 R105): a
/// pane's program can turn any of these on or off at any time, with no
/// cell changing under it, so each is its own field rather than something
/// read back out of the cells or the cursor.
///
/// Also carries [`top_row`](Screen::top_row) and [`oldest_row`](Screen::
/// oldest_row) (R4; this task, "a-terminal-to-use-every-day/
/// 15-top-row-identity"): the two row identities a client needs before it
/// can page backward into scrollback at all - `pane.page` takes a
/// [`RowId`] to start from, but nothing a client received before this
/// task carried one.
///
/// ## Paging backward: the contract a client follows
///
/// `Terminal::page` (`crates/kernel/src/terminal.rs`) answers completely
/// empty, never a partial page clipped to the real floor, the moment a
/// request's own first row is older than the currently reported
/// `oldest_row` (or names a foreign epoch) - so a client computing "the
/// next page's own first row" from `top_row` alone has no way to keep
/// that computation from landing below the real floor as it nears the top
/// of scrollback, and the empty reply it would get back is indistinguishable
/// from "nothing more exists". With both fields in hand:
///
/// - A client asking for the page before what it already holds computes
///   the next request's own first row as `RowId { epoch: oldest_row.epoch,
///   offset: held_oldest.offset.saturating_sub(count).max(oldest_row.
///   offset) }` - the *later* of "held-oldest minus count" and the most
///   recently reported `oldest_row`, using the newest `oldest_row` the
///   client has seen, never a stale one from an earlier report.
/// - A client knows it has reached the real top exactly when what it
///   already holds begins at an id equal to the most recently reported
///   `oldest_row` - a definite stopping condition, not an inference from
///   an empty reply.
/// - **The race that remains, and how a client must treat it:** between
///   the moment a screen report is read and the moment the next page
///   request actually reaches the server, more lines can be pruned -
///   `oldest_row` can have advanced past what the client computed `first`
///   against. A page requested with the contract above can still come
///   back empty, or shorter than asked for, purely because of this timing,
///   with nothing wrong in the client's own math at the time it asked. A
///   client must not treat an empty or short reply as "exhausted" on its
///   own: it re-checks the request's own `first` against the *newest*
///   `oldest_row` it has since seen (a later report may have already
///   arrived with one) and, if `first` is now behind that newer
///   `oldest_row`, asks again from the newer value rather than giving up.
///   An empty reply means "truly exhausted" only once the request's own
///   `first` was already at or after the `oldest_row` known at the moment
///   the reply is judged, not merely the one known when the request was
///   sent.
/// - **An empty reply while `alternate_screen` is `true` is neither of the
///   above - do not treat it as exhaustion, and do not re-ask against a
///   newer `oldest_row` either.** `Terminal::page` refuses every request
///   while the alternate screen is active, whatever `first` is, even
///   `oldest_row` itself: the engine cannot serve the primary screen's
///   own content then (confirmed by reading it - `crates/kernel/src/
///   terminal.rs`'s own `Terminal::primary_total_rows` doc has the
///   citations), so there is nothing it could return that would not risk
///   naming a different row than the id does before and after. Across
///   an excursion with no column-count-changing resize, every kept row
///   keeps its identity, and `oldest_row` does not move while
///   `alternate_screen` is `true` at all - a client holding it, and
///   seeing no epoch change, needs no special handling beyond waiting
///   for `alternate_screen` to go back to `false`. **A resize that ends
///   the epoch while the alternate screen is active starts a new epoch
///   exactly as it would at any other time** (`Terminal::resize`'s own
///   doc; proved mid-excursion by `a_resize_during_the_excursion_still_
///   holds_the_epoch_rule_with_nothing_reused`, `crates/kernel/src/
///   terminal.rs`'s own test) - a client treats this the same way it
///   treats any other epoch change, the general rule this contract
///   already states above ("an epoch that has since ended" is one of
///   the two reasons a page comes back empty): the moment it sees a
///   newer `oldest_row` whose `epoch` differs from the one it is
///   holding, the held `top_row`/`oldest_row` are from a retired epoch,
///   and it discards them and starts again from the newly reported
///   identities, rather than keep waiting on the stale pair. `top_row`
///   is not part of this contract and is not safe to read for any other
///   purpose during an excursion either - see [`Screen::top_row`]'s own
///   doc for precisely what it reports instead, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screen {
    /// The screen's rows, top to bottom.
    pub rows: Vec<Row>,
    /// The rows that wrap - whose text ran on into the next row at the right edge - each by
    /// its position from the top of the screen, with the number of columns its line runs to:
    /// the screen's width, or a column short of it before a wide character that did not fit.
    /// Every cell up to there that a row's runs do not reach is one space of the line. No
    /// other row wraps. A server too old to say sends none, and so no row is to be joined
    /// (`copy-a-wrapped-line-as-one-line` R6, R9).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wraps: Vec<(u16, u16)>,
    /// The cursor.
    pub cursor: Cursor,
    /// The terminal's size in whole cells, read fresh at the moment this
    /// `Screen` was built (doc-14: "the snapshot already carries a size").
    pub size: Size,
    /// The pane's program's mouse-reporting mode, or `None` when it has
    /// not turned one on (R4, R5).
    pub mouse: Option<MouseMode>,
    /// Whether the pane's program has bracketed paste on (R4, R11).
    pub bracketed_paste: bool,
    /// Whether the pane's program has application cursor keys on (R4, R10;
    /// DECCKM).
    pub application_cursor_keys: bool,
    /// Whether the kitty keyboard protocol is in force: the program in front has asked for
    /// its level 1, "disambiguate escape codes", on the screen that is up
    /// (`press-shift-return-and-other-exact-keys` R3 to R7, R9). False when absent.
    #[serde(default)]
    pub disambiguate_keys: bool,
    /// Whether the alternate screen is the one currently active (R4).
    pub alternate_screen: bool,
    /// The absolute identity of the row drawn as `rows[0]` of this screen -
    /// the live screen's own top row. Not the same as [`oldest_row`](
    /// Screen::oldest_row) on the primary screen once anything has
    /// scrolled into history.
    ///
    /// **While the alternate screen is active, this is *not* the primary
    /// screen's own top row, frozen or otherwise, and a client must not
    /// read it for that meaning then.** Only [`oldest_row`](Screen::
    /// oldest_row) stays frozen at the primary screen's own real value for
    /// the whole excursion - this field does not: it collapses onto
    /// [`oldest_row`](Screen::oldest_row)'s own value the instant the
    /// excursion begins (not because the live screen's own top row happens
    /// to sit there, but because the formula that computes it reads the
    /// alternate screen's own `total_rows`/row count instead of the
    /// primary's, and the alternate screen keeps no scrollback of its
    /// own, confirmed by reading the engine (`third_party/ghostty/src/
    /// terminal/Terminal.zig`'s own `switchScreen` always creates it with
    /// no scrollback allowance at all, so its `total_rows` always equals
    /// its own row count), then springs back to exactly its own,
    /// unchanged pre-excursion value the instant the excursion ends -
    /// never the alternate screen's own, momentary content either way,
    /// and never retired (fixed by pull request 133's own review, against
    /// this task's first cut, which found the opposite - entering the
    /// alternate screen looked like a prune to the kernel's own
    /// pre-existing heuristic, permanently retiring every primary row
    /// that existed before, even though nothing was actually lost - the
    /// kernel's own accounting bug, not a fact about the engine - and the
    /// review's own second round, which found this doc itself then
    /// claiming the opposite of what this field actually does). Nothing
    /// can actually be read under any id while the alternate screen is
    /// active, including whatever `top_row` currently equals: `Terminal::
    /// page` (`crates/kernel/src/terminal.rs`) refuses every request
    /// then, never the alternate screen's own content under a
    /// primary-screen id - see its own doc for why, and `Terminal::
    /// leaving_the_alternate_screen_restores_the_exact_same_row_ids_and_
    /// content` plus `Terminal::top_row_collapses_onto_oldest_row_during_
    /// an_excursion_and_springs_back_on_exit` for the proof that both
    /// fields, and every row they and the rest of scrollback still name,
    /// come back exactly as they were on leaving.
    ///
    /// Across a column-count-changing resize, both fields move to the new
    /// epoch together, but are only *equal* at that instant when nothing
    /// existed behind the live screen before the resize: ghostty's own
    /// reflow carries every previously-retained row forward into the new
    /// epoch, not only the viewport, so a pane that already had real
    /// scrollback starts its new epoch with that same history already
    /// behind `top_row` too (found by this task's own test run, not
    /// assumed - `crates/kernel/src/terminal.rs`'s own
    /// `a_column_changing_resize_bumps_both_top_row_and_oldest_rows_epoch_
    /// together` and `a_column_changing_resize_with_no_prior_scrollback_
    /// lands_top_row_and_oldest_row_equal`). This holds even when the
    /// resize happens mid-excursion, on the alternate screen (`crates/
    /// kernel/src/terminal.rs`'s own `a_resize_during_the_excursion_
    /// still_holds_the_epoch_rule_with_nothing_reused`): every id from
    /// before the resize, on either screen, is retired outright, never
    /// remapped - the epoch rule, not the excursion, decides this. Across
    /// a row-count-only resize, this one moves (the active area's own
    /// height changed) while `oldest_row` does not, unless rows were dropped
    /// from the top, which ends the epoch and moves both.
    pub top_row: RowId,
    /// The absolute identity of the oldest row the pane still retains in
    /// the current epoch - the wire-facing twin of `Terminal::oldest_row`.
    /// Frozen at its own real value for the whole duration of an
    /// alternate-screen excursion that stays within the epoch it began
    /// in - unlike [`top_row`](Screen::top_row), which does not stay at
    /// its own value then; see that field's own doc for precisely what
    /// it reports instead, and why the two still read equal to each
    /// other throughout regardless. Across a row-count-only resize, this
    /// one does **not** move, unless rows were dropped from the top. Across a
    /// column-count-changing resize - no less possible mid-excursion, on the
    /// alternate screen, than at any other time - it lands on the new epoch's floor instead of its
    /// pre-excursion value, the same instant `top_row` does: the epoch
    /// rule, not the excursion, decides this, the same as `top_row`'s
    /// own doc says. See the module doc above ("Paging backward") for
    /// the contract a client follows with both fields in hand, including
    /// this case.
    pub oldest_row: RowId,
}

/// `pane.attach`'s own reply (decision-2 section 3; TASK-1.46's
/// `Returns::Nested`/`Method.follows`): the new stream's id, and the
/// pane's screen at the moment of attaching. `stream` is the field
/// `Follows::Attachment::stream_id_field` names - a generated client
/// reads it to know which stream the updates that follow arrive on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneAttached {
    /// The attachment's own stream id, handed out by this reply (decision-2
    /// section 3: "every other stream id belongs to one attachment, and
    /// the server hands it out in the attach result").
    pub stream: u32,
    /// The pane's screen at the exact moment this attachment was
    /// registered - the point the updates that follow resume from.
    pub snapshot: Screen,
    /// Which run of the pane's program the snapshot shows, counted from 1: what `pane.start`
    /// takes as `run`. `None` from a server too old to number them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<u64>,
}

/// The absolute identity of a row: assigned once, by the server, and never
/// reused for different content within its [`epoch`](RowId::epoch)
/// (doc-9 R15; decision-2 section 3, "scrollback rows need absolute
/// identity, not a window position").
///
/// Scoped to an epoch because a primary-screen resize that changes the
/// column count reflows every row: this can inflate the row count with
/// nothing lost, or prune rows outright, and there is no way to tell the
/// two apart from outside the engine. So a column-count change ends the
/// current epoch rather than trying to map an old id onto its new
/// position. A change of row count alone only moves rows between
/// scrollback and the active area, and keeps the epoch, unless the engine
/// drops rows from the top for it (no history kept, or a full one), which
/// ends the epoch too. Every id from an earlier epoch is
/// answered as gone (`Page::rows` empty), never silently resolved to
/// different content.
///
/// Ordered by `epoch` first, then `offset`, so a later epoch always
/// compares greater regardless of its own offsets, and within one epoch a
/// caller can tell whether one id is ahead of or behind another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RowId {
    /// Which identity epoch this id belongs to.
    pub epoch: u64,
    /// This row's position within its epoch: strictly greater than every
    /// id already retired from the same epoch, and never reused for
    /// different content.
    pub offset: u64,
}

/// Why a pane ended, carried by [`ScreenUpdate::Ended`] (doc-14, "The end
/// of a pane, on its stream").
///
/// A forced close's own real exit code (`SIGHUP`/`SIGKILL`) is not carried
/// under [`Closed`](EndReason::Closed): once the pane is gone from the
/// tree, the signal that ended its program is the server's own
/// implementation detail, not the fact worth telling a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EndReason {
    /// The program ended on its own, with nothing closing the pane around
    /// it.
    ProgramExited {
        /// The program's own exit code.
        exit_code: i32,
    },
    /// The pane itself was closed.
    Closed,
}

/// The rows that changed since a point a caller held, or a whole screen
/// when that point can no longer be served from (AC #4).
///
/// "The given point" is the `seq` a previous [`ScreenUpdate::Delta`] or
/// [`ScreenUpdate::Full`] carried: a caller holds it and hands it back on
/// its next call. There is exactly one current point per terminal, not
/// one per caller (decision-2 section 6's back-pressure rule, "a client
/// that falls behind gets one fresh screen-sized snapshot," holds for
/// every caller but the single most recent one to be served).
///
/// Named `ScreenUpdate`, not `Update` (TASK-1.47's own rename, before this
/// type ever crossed the wire): `of` (`Returns::Nested`) is a bare type
/// name with no module path in front of it in `api show`'s own output, and
/// doc-14 already uses the plain word "update" for layout/session/tab
/// changes elsewhere in the API - a name that reads unambiguously there
/// costs nothing here, since nothing outside this crate names the old one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenUpdate {
    /// The point given was already current, and nothing has changed since.
    Unchanged,
    /// The rows that changed, each by its position from the top of the
    /// screen (not a [`RowId`]: only scrollback and screen paging are
    /// addressed that way - a live update is always the current screen,
    /// so a plain position is enough and matches what a client already
    /// holds from its last snapshot or delta).
    Delta {
        /// Each changed row, by its position from the top of the screen.
        rows: Vec<(u16, Row)>,
        /// Every row of the screen that wraps, as [`Screen::wraps`] has it - not only the
        /// rows this update carries. It replaces the list a client holds; an older server
        /// sends none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        wraps: Vec<(u16, u16)>,
        /// The cursor, read on every call.
        cursor: Cursor,
        /// The pane's program's mouse-reporting mode, read on every call
        /// the same way `cursor` is (R4, R5): a mode can flip with no cell
        /// changing under it, so a `Delta` with no field of its own would
        /// leave a client's copy stale the moment that happens.
        mouse: Option<MouseMode>,
        /// Whether the pane's program has bracketed paste on, read on
        /// every call the same way `cursor` is (R4, R11).
        bracketed_paste: bool,
        /// Whether the pane's program has application cursor keys on, read
        /// on every call the same way `cursor` is (R4, R10; DECCKM).
        application_cursor_keys: bool,
        /// Whether the keyboard protocol is in force, read on every call the
        /// same way `cursor` is (`Screen::disambiguate_keys`).
        #[serde(default)]
        disambiguate_keys: bool,
        /// Whether the alternate screen is the one currently active, read
        /// on every call the same way `cursor` is (R4).
        alternate_screen: bool,
        /// The live screen's own top row **outside an alternate-screen
        /// excursion** - read fresh on every call the same way `cursor`
        /// is (this task, "a-terminal-to-use-every-day/15-top-row-
        /// identity"; `Screen::top_row`'s own doc says precisely what it
        /// reports instead while `alternate_screen` is `true`, and why -
        /// not the frozen value a quick read of this field's name might
        /// suggest).
        top_row: RowId,
        /// The oldest row the pane still retains in the current epoch,
        /// read fresh on every call the same way `cursor` is (`Screen::
        /// oldest_row`'s own doc).
        oldest_row: RowId,
        /// The point to hold and give back on the next call.
        seq: u64,
    },
    /// The point given was `None`, stale, or belonged to a caller other
    /// than the one most recently served: the whole screen, and the point
    /// to hold from here.
    Full {
        /// The whole screen.
        screen: Screen,
        /// The point to hold and give back on the next call.
        seq: u64,
    },
    /// The pane has ended: nothing more will ever follow on this stream
    /// (TASK-1.128; doc-14, "The end of a pane, on its stream"). Sent
    /// once, after any update still owed, and the stream is then closed
    /// on both sides - a client decoding this is expected to stop reading
    /// it as a terminal, not merely apply it as a no-op update.
    Ended {
        /// Why the pane ended.
        reason: EndReason,
    },
}

/// The most rows a `pane.page` *request* may ask for (this task's own
/// review finding: an earlier cut left `rows` unbounded on the wire).
/// This is a request-size limit, not what keeps a reply under the wire's
/// frame cap - a [`Page`]'s rows are the same `Vec<Run>` shape [`Screen`]
/// carries, a full [`CellStyle`] per run, not `pane.capture`'s plain
/// text, and nothing bounds a pane's own width (a client can declare a
/// tab up to `u16::MAX` columns wide, `tab.declare-size`), so even a
/// request within this bound can still build a reply over the cap. The
/// byte budget a reply is actually trimmed to before it is sent
/// (`PAGE_REPLY_BUDGET`, `crates/server/src/runtime/input.rs`) is what
/// guarantees that; this constant only keeps one request from asking for
/// an unreasonable row count in the first place, the same way a bound
/// elsewhere in this API keeps a request sane without being the thing
/// that proves a reply fits.
///
/// Arithmetic, for why 128 specifically: one run, with every `CellStyle`
/// field populated (`fg` and `bg` both `Some`, every boolean `true`,
/// `underline_colour` `Some`, all three colour numbers two digits, a curly
/// underline, and a multi-codepoint grapheme cluster such as a four-person
/// family emoji in `text`) serialises, as plain JSON, to 368 bytes
/// (measured). At `MAX_PAGE_ROWS` (128) rows, that
/// worst case crosses [`crate::MAX_PAYLOAD`] at about 178 columns
/// (`8_388_603 / 128 / 368 ≈ 178.1`) - which is exactly the scenario
/// `PAGE_REPLY_BUDGET`'s own trim exists to catch, not a case this
/// constant closes on its own. 128 is the smallest round number at or
/// above the largest `rows` this crate's own functional tests already
/// ask for (100), which is the actual reason for the number: a client
/// asking for noticeably more than a screenful of scrollback at once is
/// better served by asking again than by one request trying to carry an
/// unbounded amount, however that request's own reply then gets kept
/// under the cap.
pub const MAX_PAGE_ROWS: u16 = 128;

/// A page of rows fetched by absolute identity (AC #2, #3; decision-2
/// section 3's "a page request says which rows it wants and the answer
/// says which rows it got").
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    /// The rows this page actually holds, each with its own id.
    ///
    /// Empty means every row asked for is gone - already pruned, or from
    /// an epoch that has since ended - never a short page padded with
    /// substitutes, and never an error: asking for rows that are gone
    /// answers that they are gone.
    ///
    /// A page that is *not* empty can still hold fewer rows than were
    /// asked for, while more exist right after the last one returned
    /// (this task's own re-review finding): the server trims a reply
    /// that would otherwise be too large to send over the wire,
    /// dropping rows from the end furthest from the row asked to start
    /// at, so what is kept is always a contiguous run beginning there,
    /// never a hole in the middle and never the wrong end. Only an
    /// empty page means nothing is there; a short, non-empty one means
    /// "ask again". To continue, take the last row actually returned -
    /// its own [`RowId`] is right there, carried alongside it - and ask
    /// again from the same `epoch` at `offset + 1`; keep doing that
    /// until a reply comes back empty, which is the only signal that
    /// there is truly nothing more.
    pub rows: Vec<(RowId, Row)>,
    /// The rows of [`rows`](Page::rows) that wrap, each with the columns its line runs to,
    /// as [`Screen::wraps`] has it. The last row's entry says it runs on into the row after
    /// the page. An older server sends none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wraps: Vec<(RowId, u16)>,
}

#[cfg(test)]
mod tests {
    use super::{
        BlinkRequest, CellStyle, Cursor, CursorShape, EndReason, MouseFormat, MouseMode,
        MouseTracking, Page, PaneAttached, Rgb, RowId, Run, Screen, ScreenUpdate, Underline, Wide,
    };
    use crate::layout::Size;

    fn round_trips<T>(value: &T)
    where
        T: serde::Serialize + for<'de> serde::Deserialize<'de> + PartialEq + std::fmt::Debug,
    {
        let json = serde_json::to_vec(value).expect("this task's own shapes always serialise");
        let back: T = serde_json::from_slice(&json)
            .expect("what this task's own shapes serialise always deserialises back");
        assert_eq!(&back, value, "round trip through JSON changed the value");
    }

    #[test]
    fn a_screen_and_a_delta_without_disambiguate_keys_read_it_as_false() {
        let on = Screen {
            disambiguate_keys: true,
            ..sample_screen()
        };
        let delta = ScreenUpdate::Delta {
            wraps: Vec::new(),
            rows: Vec::new(),
            cursor: on.cursor,
            mouse: on.mouse,
            bracketed_paste: on.bracketed_paste,
            application_cursor_keys: on.application_cursor_keys,
            disambiguate_keys: true,
            alternate_screen: on.alternate_screen,
            top_row: on.top_row,
            oldest_row: on.oldest_row,
            seq: 1,
        };
        round_trips(&on);
        round_trips(&delta);

        let mut screen = serde_json::to_value(&on).unwrap();
        screen.as_object_mut().unwrap().remove("disambiguate_keys");
        let screen: Screen = serde_json::from_value(screen).unwrap();
        assert!(!screen.disambiguate_keys);

        let mut delta = serde_json::to_value(&delta).unwrap();
        delta["Delta"]
            .as_object_mut()
            .unwrap()
            .remove("disambiguate_keys");
        let ScreenUpdate::Delta {
            disambiguate_keys, ..
        } = serde_json::from_value(delta).unwrap()
        else {
            panic!("still a delta");
        };
        assert!(!disambiguate_keys);
    }

    #[test]
    fn an_update_without_wraps_reads_as_none_and_an_empty_list_is_not_sent() {
        let screen = Screen {
            wraps: vec![(0, 80)],
            ..sample_screen()
        };
        let delta = ScreenUpdate::Delta {
            rows: Vec::new(),
            wraps: vec![(1, 79)],
            cursor: screen.cursor,
            mouse: screen.mouse,
            bracketed_paste: screen.bracketed_paste,
            application_cursor_keys: screen.application_cursor_keys,
            disambiguate_keys: screen.disambiguate_keys,
            alternate_screen: screen.alternate_screen,
            top_row: screen.top_row,
            oldest_row: screen.oldest_row,
            seq: 1,
        };
        let page = Page {
            rows: Vec::new(),
            wraps: vec![(screen.top_row, 80)],
        };
        round_trips(&screen);
        round_trips(&delta);
        round_trips(&page);

        let mut sent = serde_json::to_value(&screen).unwrap();
        sent.as_object_mut().unwrap().remove("wraps");
        assert_eq!(serde_json::from_value::<Screen>(sent).unwrap().wraps, []);
        let mut sent = serde_json::to_value(&delta).unwrap();
        sent["Delta"].as_object_mut().unwrap().remove("wraps");
        let ScreenUpdate::Delta { wraps, .. } = serde_json::from_value(sent).unwrap() else {
            panic!("still a delta");
        };
        assert_eq!(wraps, []);
        let sent = serde_json::json!({"rows": []});
        assert_eq!(
            serde_json::from_value::<Page>(sent).unwrap(),
            Page::default()
        );

        let screen = sample_screen();
        assert!(screen.wraps.is_empty());
        let delta = ScreenUpdate::Delta {
            rows: Vec::new(),
            wraps: Vec::new(),
            cursor: screen.cursor,
            mouse: screen.mouse,
            bracketed_paste: screen.bracketed_paste,
            application_cursor_keys: screen.application_cursor_keys,
            disambiguate_keys: screen.disambiguate_keys,
            alternate_screen: screen.alternate_screen,
            top_row: screen.top_row,
            oldest_row: screen.oldest_row,
            seq: 1,
        };
        for sent in [
            serde_json::to_value(&screen).unwrap(),
            serde_json::to_value(&delta).unwrap()["Delta"].clone(),
            serde_json::to_value(Page::default()).unwrap(),
        ] {
            assert!(sent.get("wraps").is_none(), "{sent}");
        }
    }

    /// Exercises every field and every `CellStyle`-adjacent variant at
    /// once, so a forgotten `#[derive(Serialize, Deserialize)]` on a
    /// nested type fails this test rather than silently serialising as
    /// `null` or being skipped by a narrower test that never reaches it.
    fn every_underline_and_wide_style() -> Vec<CellStyle> {
        let mut styles = Vec::new();
        for underline in [
            Underline::None,
            Underline::Single,
            Underline::Double,
            Underline::Curly,
            Underline::Dotted,
            Underline::Dashed,
        ] {
            for wide in [Wide::Narrow, Wide::Wide, Wide::SpacerTail, Wide::SpacerHead] {
                let (fg, bg, underline_colour) = (
                    Some(Rgb { r: 1, g: 2, b: 3 }),
                    Some(Rgb { r: 4, g: 5, b: 6 }),
                    Some(Rgb { r: 7, g: 8, b: 9 }),
                );
                for ((fg, bg, underline_colour), (fg_ansi, bg_ansi, underline_ansi)) in [
                    ((None, None, None), (None, None, None)),
                    ((fg, bg, underline_colour), (None, None, None)),
                    ((fg, bg, underline_colour), (Some(0), Some(7), Some(15))),
                ] {
                    styles.push(CellStyle {
                        fg,
                        bg,
                        bold: true,
                        italic: false,
                        faint: true,
                        blink: false,
                        inverse: true,
                        invisible: false,
                        strikethrough: true,
                        overline: false,
                        underline,
                        underline_colour,
                        wide,
                        link: true,
                        fg_ansi,
                        bg_ansi,
                        underline_ansi,
                    });
                }
            }
        }
        styles
    }

    #[test]
    fn every_cell_style_combination_round_trips() {
        for style in every_underline_and_wide_style() {
            round_trips(&style);
        }
    }

    /// `CellStyle` as it was before the three numbers, standing for an older
    /// app or an older server.
    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    struct OlderCellStyle {
        fg: Option<Rgb>,
        bg: Option<Rgb>,
        bold: bool,
        italic: bool,
        faint: bool,
        blink: bool,
        inverse: bool,
        invisible: bool,
        strikethrough: bool,
        overline: bool,
        underline: Underline,
        underline_colour: Option<Rgb>,
        wide: Wide,
        link: bool,
    }

    fn older_style() -> OlderCellStyle {
        OlderCellStyle {
            fg: Some(Rgb { r: 1, g: 2, b: 3 }),
            bg: Some(Rgb { r: 4, g: 5, b: 6 }),
            bold: true,
            italic: false,
            faint: false,
            blink: false,
            inverse: false,
            invisible: false,
            strikethrough: false,
            overline: false,
            underline: Underline::Single,
            underline_colour: Some(Rgb { r: 7, g: 8, b: 9 }),
            wide: Wide::Narrow,
            link: false,
        }
    }

    fn style_from_an_older_server() -> CellStyle {
        let json = serde_json::to_value(older_style()).unwrap();
        serde_json::from_value(json).expect("an older server's style still decodes")
    }

    #[test]
    fn a_style_from_an_older_server_has_no_colour_numbers() {
        let style = style_from_an_older_server();
        assert_eq!(
            (style.fg_ansi, style.bg_ansi, style.underline_ansi),
            (None, None, None)
        );
        assert_eq!(style.fg, older_style().fg);
    }

    #[test]
    fn an_older_app_reads_a_numbered_style_with_its_rgb_intact() {
        let style = CellStyle {
            fg_ansi: Some(1),
            bg_ansi: Some(2),
            underline_ansi: Some(3),
            ..style_from_an_older_server()
        };
        let json = serde_json::to_value(style).unwrap();
        assert_eq!(json["fg_ansi"], 1, "the numbers are really sent");
        let older: OlderCellStyle =
            serde_json::from_value(json).expect("an older app still decodes the new style");
        assert_eq!(older, older_style());
    }

    #[test]
    fn a_style_with_no_colour_numbers_is_sent_as_it_was_before_them() {
        assert_eq!(
            serde_json::to_string(&style_from_an_older_server()).unwrap(),
            serde_json::to_string(&older_style()).unwrap()
        );
    }

    fn sample_screen() -> Screen {
        Screen {
            wraps: Vec::new(),
            rows: every_underline_and_wide_style()
                .into_iter()
                .map(|style| {
                    vec![Run {
                        text: "x".to_string(),
                        style,
                    }]
                })
                .collect(),
            cursor: Cursor {
                x: 3,
                y: 5,
                visible: true,
                blinking: false,
                blink_request: BlinkRequest::Steady,
                shape: CursorShape::BlockHollow,
            },
            size: Size::new(80, 24),
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys: false,
            disambiguate_keys: false,
            alternate_screen: false,
            top_row: RowId {
                epoch: 0,
                offset: 9,
            },
            oldest_row: RowId {
                epoch: 0,
                offset: 2,
            },
        }
    }

    #[test]
    fn a_screen_with_every_cell_style_round_trips() {
        round_trips(&sample_screen());
    }

    /// `sample_screen`'s own `top_row` and `oldest_row` already differ (9
    /// and 2) - this names that on purpose, so a bug that writes one
    /// field's value into the other's slot (a transposed assignment, a
    /// copy-pasted field name) fails here rather than passing by
    /// coincidence of both sides agreeing on the same value.
    #[test]
    fn a_screens_top_row_and_oldest_row_round_trip_as_the_distinct_values_they_are() {
        let screen = sample_screen();
        assert_ne!(
            screen.top_row, screen.oldest_row,
            "this test's own fixture must give the two fields different values"
        );
        let json = serde_json::to_vec(&screen).unwrap();
        let back: Screen = serde_json::from_slice(&json).unwrap();
        assert_eq!(back.top_row, screen.top_row);
        assert_eq!(back.oldest_row, screen.oldest_row);
    }

    #[test]
    fn every_cursor_shape_round_trips() {
        for shape in [
            CursorShape::Bar,
            CursorShape::Block,
            CursorShape::Underline,
            CursorShape::BlockHollow,
        ] {
            round_trips(&Cursor {
                x: 0,
                y: 0,
                visible: true,
                blinking: true,
                blink_request: BlinkRequest::NoRequest,
                shape,
            });
        }
    }

    /// This task's own wire-shape change
    /// (`the-cursor-animates-by-default/03-the-fact-on-the-wire`): one
    /// round trip per `BlinkRequest` variant, embedded in `Cursor` itself
    /// now that it carries the field - `every_blink_request_round_trips`
    /// above already proves the enum's own value round-trips in
    /// isolation; this proves the same three variants in the shape that
    /// actually crosses the wire.
    #[test]
    fn every_blink_request_round_trips_on_cursor() {
        for blink_request in [
            BlinkRequest::NoRequest,
            BlinkRequest::Blinking,
            BlinkRequest::Steady,
        ] {
            round_trips(&Cursor {
                x: 0,
                y: 0,
                visible: true,
                blinking: true,
                blink_request,
                shape: CursorShape::Block,
            });
        }
    }

    /// The new sdk rule (`.claude/rules/sdk.md`, "A field added to an
    /// already-shipped record..."), applied to `blink_request`: an older
    /// server's own `Cursor` - a JSON object with no `blink_request` key
    /// at all - still decodes on a newer client, defaulting to
    /// `BlinkRequest::NoRequest` rather than failing the whole struct.
    /// Negative control: drop `#[serde(default)]` from the field and
    /// confirm this fails to decode at all (a bare, required field with
    /// nothing to fall back to).
    #[test]
    fn a_cursor_with_no_blink_request_key_decodes_as_no_request() {
        let json = serde_json::json!({
            "x": 0,
            "y": 0,
            "visible": true,
            "blinking": false,
            "shape": "Block",
        });
        let cursor: Cursor = serde_json::from_value(json)
            .expect("an older server's Cursor, with no blink_request key at all, still decodes");
        assert_eq!(cursor.blink_request, BlinkRequest::NoRequest);
    }

    /// The other direction of the same rule: an older client's own
    /// (smaller) `Cursor` shape still decodes a newer server's reply, the
    /// extra `blink_request` key simply ignored - ordinary serde
    /// behaviour, since nothing in this crate declares
    /// `#[serde(deny_unknown_fields)]` (confirmed directly, grepped for
    /// it across `crates/sdk/src`), proven here rather than assumed.
    #[test]
    fn an_older_clients_cursor_shape_decodes_a_newer_servers_extra_field() {
        #[derive(serde::Deserialize)]
        #[expect(
            dead_code,
            reason = "stands in for an older client's own Cursor - only its \
                      shape (this crate's current fields minus blink_request) \
                      matters for this test, never its values"
        )]
        struct OlderCursor {
            x: u16,
            y: u16,
            visible: bool,
            blinking: bool,
            shape: CursorShape,
        }

        let json = serde_json::to_value(Cursor {
            x: 0,
            y: 0,
            visible: true,
            blinking: false,
            blink_request: BlinkRequest::Steady,
            shape: CursorShape::Block,
        })
        .unwrap();
        let _: OlderCursor = serde_json::from_value(json).expect(
            "an older client's smaller Cursor shape still decodes a newer \
             server's extra blink_request key",
        );
    }

    #[test]
    fn screen_update_unchanged_round_trips() {
        round_trips(&ScreenUpdate::Unchanged);
    }

    /// Round-trips the enum's own value directly, in isolation -
    /// `every_blink_request_round_trips_on_cursor`, below, proves the
    /// same three variants once embedded in `Cursor`, the shape that
    /// actually crosses the wire (`the-cursor-animates-by-default/
    /// 03-the-fact-on-the-wire`).
    #[test]
    fn every_blink_request_round_trips() {
        for request in [
            BlinkRequest::NoRequest,
            BlinkRequest::Blinking,
            BlinkRequest::Steady,
        ] {
            round_trips(&request);
        }
    }

    #[test]
    fn screen_update_delta_round_trips() {
        round_trips(&ScreenUpdate::Delta {
            wraps: Vec::new(),
            rows: vec![(0, sample_screen().rows[0].clone()), (2, vec![])],
            cursor: sample_screen().cursor,
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys: false,
            disambiguate_keys: false,
            alternate_screen: false,
            top_row: RowId {
                epoch: 0,
                offset: 9,
            },
            oldest_row: RowId {
                epoch: 0,
                offset: 2,
            },
            seq: 42,
        });
    }

    /// `RowId` and `Page` both just gained `Serialize`/`Deserialize` (this
    /// task's own job) - exercises both derives at once, since `Page::
    /// rows` is `Vec<(RowId, Row)>`: a non-empty page, several rows,
    /// several distinct `RowId`s (different `offset`s, and one from a
    /// different `epoch`, so neither field round-tripping by coincidence
    /// of both sides defaulting to the same value would pass unnoticed).
    #[test]
    fn a_page_with_several_rows_from_different_epochs_round_trips() {
        round_trips(&Page {
            wraps: Vec::new(),
            rows: vec![
                (
                    RowId {
                        epoch: 0,
                        offset: 1,
                    },
                    vec![Run {
                        text: "a".to_string(),
                        style: every_underline_and_wide_style()[0].clone(),
                    }],
                ),
                (
                    RowId {
                        epoch: 0,
                        offset: 2,
                    },
                    vec![],
                ),
                (
                    RowId {
                        epoch: 1,
                        offset: 0,
                    },
                    vec![Run {
                        text: "b".to_string(),
                        style: every_underline_and_wide_style()[1].clone(),
                    }],
                ),
            ],
        });
    }

    /// `Page::rows` empty is a real, meaningful value (every row asked for
    /// is gone - the module's own doc), not a placeholder, so it gets its
    /// own round trip rather than being left to `serde`'s default handling
    /// of an empty `Vec`.
    #[test]
    fn a_page_with_every_row_gone_round_trips() {
        round_trips(&Page {
            wraps: Vec::new(),
            rows: Vec::new(),
        });
    }

    /// Exercises every `MouseTracking` variant, so a forgotten
    /// `#[derive(Serialize, Deserialize)]` fails here rather than only
    /// being skipped by a narrower test that never reaches it (the same
    /// reason `every_underline_and_wide_style`, above, exists).
    #[test]
    fn every_mouse_tracking_variant_round_trips() {
        for tracking in [
            MouseTracking::Normal,
            MouseTracking::Button,
            MouseTracking::Any,
        ] {
            round_trips(&tracking);
        }
    }

    /// Exercises every `MouseFormat` variant, for the same reason
    /// `every_mouse_tracking_variant_round_trips` does.
    #[test]
    fn every_mouse_format_variant_round_trips() {
        for format in [
            MouseFormat::Normal,
            MouseFormat::Utf8,
            MouseFormat::Sgr,
            MouseFormat::Urxvt,
        ] {
            round_trips(&format);
        }
    }

    /// Every `MouseTracking` crossed with every `MouseFormat`, so a
    /// `MouseMode` that only round-trips for one particular pairing (the
    /// kind of bug a derive on the outer struct alone would not catch)
    /// fails here.
    #[test]
    fn every_mouse_mode_combination_round_trips() {
        for tracking in [
            MouseTracking::Normal,
            MouseTracking::Button,
            MouseTracking::Any,
        ] {
            for format in [
                MouseFormat::Normal,
                MouseFormat::Utf8,
                MouseFormat::Sgr,
                MouseFormat::Urxvt,
            ] {
                round_trips(&MouseMode { tracking, format });
            }
        }
    }

    /// `a_screen_with_every_cell_style_round_trips` only ever sees the four
    /// input-mode facts at their off value (`sample_screen`'s own
    /// default) - this is the same `Screen`, but with every one of them
    /// turned on, so a field that happens to round-trip correctly only
    /// when `false`/`None` (the common bug for a newly added `bool` whose
    /// `Deserialize` impl is otherwise untested at `true`) fails here.
    #[test]
    fn a_screen_with_every_input_mode_fact_on_round_trips() {
        round_trips(&Screen {
            mouse: Some(MouseMode {
                tracking: MouseTracking::Any,
                format: MouseFormat::Sgr,
            }),
            bracketed_paste: true,
            application_cursor_keys: true,
            disambiguate_keys: false,
            alternate_screen: true,
            ..sample_screen()
        });
    }

    /// The `Delta` sibling of `a_screen_with_every_input_mode_fact_on_round_trips`:
    /// `Delta` carries its own copies of the four fields (module doc,
    /// "not only to `Full`"), so this is its own test, not implied by the
    /// `Screen`-level one above.
    #[test]
    fn screen_update_delta_with_every_input_mode_fact_on_round_trips() {
        round_trips(&ScreenUpdate::Delta {
            wraps: Vec::new(),
            rows: vec![(0, sample_screen().rows[0].clone())],
            cursor: sample_screen().cursor,
            mouse: Some(MouseMode {
                tracking: MouseTracking::Button,
                format: MouseFormat::Utf8,
            }),
            bracketed_paste: true,
            application_cursor_keys: true,
            disambiguate_keys: false,
            alternate_screen: true,
            top_row: RowId {
                epoch: 1,
                offset: 15,
            },
            oldest_row: RowId {
                epoch: 1,
                offset: 4,
            },
            seq: 43,
        });
    }

    #[test]
    fn screen_update_full_round_trips() {
        round_trips(&ScreenUpdate::Full {
            screen: sample_screen(),
            seq: 7,
        });
    }

    #[test]
    fn screen_update_ended_round_trips_for_each_reason() {
        round_trips(&ScreenUpdate::Ended {
            reason: EndReason::ProgramExited { exit_code: 3 },
        });
        round_trips(&ScreenUpdate::Ended {
            reason: EndReason::Closed,
        });
    }

    /// doc-14's own "On the wire" sentence ("The end of a pane, on its
    /// stream") gives these two shapes literally - checked against the
    /// real serialisation, not only round-tripped, so a change to how
    /// `EndReason` derives `Serialize` (an added `#[serde(rename...)]`, a
    /// switch away from the external-tagging default) is caught here
    /// rather than only in the spec's own prose going stale.
    #[test]
    fn screen_update_ended_matches_doc_14s_own_literal_wire_shapes() {
        let program_exited = serde_json::to_value(ScreenUpdate::Ended {
            reason: EndReason::ProgramExited { exit_code: 3 },
        })
        .unwrap();
        assert_eq!(
            program_exited,
            serde_json::json!({"Ended": {"reason": {"ProgramExited": {"exit_code": 3}}}})
        );

        let closed = serde_json::to_value(ScreenUpdate::Ended {
            reason: EndReason::Closed,
        })
        .unwrap();
        assert_eq!(closed, serde_json::json!({"Ended": {"reason": "Closed"}}));
    }

    /// AC #3: "a client built before this change that meets the final
    /// form does not crash." The guarantee is a property of `ScreenUpdate`'s
    /// own derived `Deserialize` (serde returns `Err` on an unknown
    /// variant tag, never panics) - true for any caller of `serde_json::
    /// from_slice::<ScreenUpdate>`, not specific to how any one client
    /// happens to handle a decode error today. A made-up variant name is
    /// used here, not `"Ended"` itself, so this proves the general
    /// forward-compatibility property a future addition would also need,
    /// not merely that today's one new variant round-trips.
    #[test]
    fn decoding_an_unknown_screen_update_variant_is_an_error_not_a_panic() {
        let raw = br#"{"SomeFutureVariantNoClientKnowsYet":{}}"#;
        let result = serde_json::from_slice::<ScreenUpdate>(raw);
        assert!(
            result.is_err(),
            "an unknown ScreenUpdate variant must decode as an error, not succeed with a \
             wrong value: {result:?}"
        );
    }

    /// `pane.attach`'s own reply shape (TASK-1.46's `Returns::Nested`
    /// names this type by `"PaneAttached"`): the stream id and the
    /// snapshot travel as one JSON object, not two separate values.
    #[test]
    fn pane_attached_round_trips_and_carries_both_fields_in_one_object() {
        let attached = PaneAttached {
            stream: 9,
            snapshot: sample_screen(),
            run: Some(2),
        };
        round_trips(&attached);

        let value = serde_json::to_value(&attached).unwrap();
        let object = value
            .as_object()
            .expect("PaneAttached serialises as an object");
        assert!(
            object.contains_key("stream"),
            "the field `Follows::Attachment::stream_id_field` names must really exist: {object:?}"
        );
        assert_eq!(object.get("stream").unwrap(), 9);
        assert!(object.contains_key("snapshot"));
        assert_eq!(object.get("run").unwrap(), 2);
    }

    #[test]
    fn a_pane_attached_from_a_server_that_does_not_number_runs_still_reads() {
        let mut value = serde_json::to_value(PaneAttached {
            stream: 9,
            snapshot: sample_screen(),
            run: Some(2),
        })
        .unwrap();
        value.as_object_mut().unwrap().remove("run");
        let attached: PaneAttached = serde_json::from_value(value).unwrap();
        assert_eq!(attached.run, None);
    }
}
