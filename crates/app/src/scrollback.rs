//! Fetched scrollback rows, held by their own absolute row identity (doc-9 R15) - no
//! `gpui::Window` anywhere in this module (`.claude/rules/app.md`: "what can be decided
//! without a window is a plain function tested without one"). Task 05
//! (a-terminal-to-use-every-day, 05-app-scrollback-request-path) built the request path;
//! this task (08-app-scroll-view, reworked after review against task 15's
//! `top_row`/`oldest_row`) gives it its view half.
//!
//! **The view is anchored to an absolute [`RowId`], not a count of lines from the bottom**
//! (orchestrator's rework, item 1): [`Anchor::At`] names the row drawn at the very top of
//! the viewport. Following the live screen is its own state, [`Anchor::Live`], never a
//! RowId that happens to equal the live screen's own top - new output arriving while
//! scrolled back must not move what the person is looking at, and "the live screen's
//! current top" is exactly the one RowId that *does* move on every line of new output, so
//! it cannot double as "the person asked to follow it".
//!
//! **Held rows and the live screen are joined by identity, not by position**
//! ([`Scrollback::rows_to_draw`], item 2): the held row one before
//! [`Screen::top_row`](steg_sdk::Screen::top_row) sits directly above the live screen's own
//! row 0, found by looking each absolute id up in whichever of the two sets actually has
//! it, never by splicing `held.len()` rows in front of `live[0..]` and trusting the two
//! counts to stay in step - they do not, the moment new output arrives while scrolled back
//! and pushes rows off the live screen's own top between a page request and its reply
//! (the review finding this rework exists to fix). A row this struct needs but does not
//! have, at either end, crops the drawn view short rather than drawing the wrong content
//! or skipping to a different row.
//!
//! **Bootstrapping the very first fetch** (item 5) no longer needs a guess: task 15 put
//! `top_row` on every `Screen`/`ScreenUpdate::Delta`, so the first backward request this
//! struct ever makes is simply "the page ending just above `top_row`" - [`Scrollback::
//! fetch_decision`]'s own backward branch already asks exactly that when nothing is held
//! yet, with no special case (its own frontier defaults to `top_row` itself). The
//! protocol gap this module used to document at length (an earlier cut of this task,
//! before task 15 merged) is closed; there is nothing left to report.
//!
//! **A short reply owes its own continuation** (the sdk's own `Page` doc: "ask again from
//! the last row actually returned, plus one"): [`Scrollback::continuation`] remembers it,
//! across however many further short replies it takes. Required, not optional - a short
//! backward-continuation reply is trimmed from the end *furthest* from the row asked to
//! start at, which for a request extending further into history is the end closest to
//! whatever was already held, so a short reply there leaves a gap adjacent to the
//! existing held range, not at its own far end. Nothing about that range's own minimum or
//! maximum alone would ever reveal the gap again once it exists.
//!
//! **Clamped to `oldest_row`** (item 3): `fetch_decision` never asks for anything at or
//! before the most recently reported `oldest_row` - the sdk's own contract
//! (`crates/sdk/src/screen.rs`'s "Paging backward" module doc) states this is a *definite*
//! stopping condition, not an inference from an empty reply, the moment held begins at an
//! id equal to it. [`Scrollback::observe_screen`] also moves the anchor itself up to
//! `oldest_row` the instant it advances past where the person was looking - the pane
//! pruned what they were looking at, so showing nothing, or the wrong thing, would be
//! worse than moving to the oldest row still kept.
//!
//! **An epoch change drops everything and returns to live** (item 4): `observe_screen`
//! compares `top_row.epoch` against what this struct last saw; a different epoch means
//! every held row's own id is from a retired epoch (the kernel's own `RowId` doc - a
//! column-count resize never remaps an id, it ends the epoch), so there is nothing to
//! reconcile, only to discard. A request already in flight when this happens is not
//! cancelled (there is no cancel on the wire); its own epoch is remembered
//! ([`InFlight::epoch`]) so the reply, whenever it lands, is recognised as stale and
//! discarded rather than applied to the new epoch's otherwise-empty map.
//!
//! **Bounded memory, eviction away from the viewport** (item 6): [`MAX_HELD_ROWS`] caps
//! this struct's own map; past it, [`Scrollback::evict_far_from_view`] removes whichever
//! end (oldest or newest) sits farthest from the current viewport - never a row in it or
//! immediately next to it, the one protection [`Scrollback::protected_range`] enforces.
//!
//! **While the alternate screen is active, there is no scrollback view at all** (item 9):
//! `observe_screen` holds the anchor at `Live` for as long as it is told the alternate
//! screen is on, and reads neither `top_row` nor `oldest_row` for scrollback purposes then
//! (`Screen::top_row`'s own doc: it reports something else entirely during an excursion).
//! Held rows are not dropped by this alone - an excursion with no epoch change keeps every
//! id valid - only the anchor returns, exactly [`Scrollback::reset`] already does for a key
//! or a paste (item 10).
//!
//! ## Round 2: the view could go blank, and fetching had exactly one driver
//!
//! The second review round found that `self.anchor` moving past the edge of what is held
//! or in flight - the very first scroll of any session, or a fast gesture outrunning one
//! round trip, or the gap a short reply leaves - drew nothing at all, because `Scrollback::
//! fetch_decision` was only ever called from `on_scroll`: a tick it refused (the
//! one-at-a-time guard) was never revisited once the gesture itself stopped.
//!
//! **What is drawn is clamped to what can actually be drawn** (item 1): `self.anchor` is
//! where the person *asked* to be - the "wanted" row, unchanged by this round, still
//! clamped only to `oldest_row`/`top_row` ([`Scrollback::scroll_by`]). [`Scrollback::
//! rows_to_draw`] and [`Scrollback::is_scrolled`] instead draw from [`Scrollback::
//! drawn_anchor`]: the wanted row if it is held, else the nearest held row whose own
//! contiguous run still fills the viewport ([`Scrollback::candidate_run_len`] - never a
//! one- or two-row orphan with the live screen's own full screenful suppressed behind it),
//! else the live screen itself. The view is never blank, and the cursor shows exactly when
//! what is drawn really is the live screen (`is_scrolled`'s own new parameters) - the
//! drawn position catches up to the wanted one as rows arrive, with no further input,
//! because of item 2.
//!
//! **Fetching is re-driven after every event that can change its answer, not only a
//! scroll** (item 2): `window.rs`'s own `drive_fetch` calls `fetch_decision` again after
//! `observe_screen` (a screen update, an epoch change, `oldest_row` advancing) and after a
//! landed reply (`apply_page`), never only from `on_scroll`. A tick the one-at-a-time
//! guard refused is no longer stranded until the next wheel tick happens to retry; the
//! very next event that could change the answer re-asks it. Still never more than one
//! request outstanding, and an empty reply still ends fetching in that direction for the
//! epoch, exactly as before.
//!
//! **Fetching ahead by a margin** (item 3) is unchanged from round 1: [`request_size`]
//! already asks for more than the exact viewport needs, within [`MAX_PAGE_ROWS`], so a
//! steady scroll rarely reaches the edge of what is held between one re-drive and the
//! next.
//!
//! **A reply that adds nothing new is treated like an empty one** (item 4), guarding
//! against the request loop re-driving on every event could otherwise risk: `apply_page`
//! compares `self.rows.len()` before and after inserting a non-empty reply's own rows - no
//! growth means every row it carried was already held, so recomputing the identical
//! request from this struct's own extremes would ask for it again forever. Remembered the
//! same way a genuinely empty, floor-reached reply already is ([`Scrollback::last_empty`]).

use std::collections::BTreeMap;

use steg_sdk::{MAX_PAGE_ROWS, Page, Row, RowId};

use crate::client::Writer;

/// The most rows this struct ever holds at once (item 6). Generous headroom for any real
/// window (tens of rows of scrollback within view at once, not thousands) while still
/// bounding memory for a person who leaves a pane scrolled far back: a round number
/// comfortably above any realistic `visible_rows`, not a measurement of one.
const MAX_HELD_ROWS: usize = 4096;

/// How far beyond the exact viewport a row still counts as "next to view" for
/// [`Scrollback::evict_far_from_view`] (item 6's own wording: "never the ones in or next
/// to view"). Shares its size with [`request_size`]'s own margin for the same reason: no
/// tuned constant of its own, just enough that an eviction right at the edge of the
/// viewport cannot immediately remove a row the very next scroll would want back.
const EVICTION_MARGIN_ROWS: u64 = 32;

/// Where the viewport's own top row sits (item 1's own anchor, as its name says): either
/// following the live screen - its own state, never a `RowId` that happens to equal it -
/// or holding still at a particular absolute row while new output keeps arriving behind
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Anchor {
    /// The viewport shows the live screen, unchanged. New output moves what is drawn (it
    /// is the live screen, after all) but never needs a fetch and never holds a `RowId` of
    /// its own.
    Live,
    /// The viewport's own top row is this absolute id, in the epoch [`Scrollback::
    /// observe_screen`] last confirmed is still current.
    At(RowId),
}

/// The one `pane.page` request this struct ever has outstanding at a time (module doc on
/// [`Scrollback::in_flight`]'s own field), and the epoch it was issued in - so a reply
/// that lands after an epoch change ([`Scrollback::observe_screen`]) is recognised as
/// stale and discarded, never applied to a map that has since moved on to a different
/// epoch (item 4, item 5's own "a stale reply... is discarded").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct InFlight {
    /// The request's own starting row.
    first: RowId,
    /// One past the last row this request was trying to reach (`first.offset + count`,
    /// same epoch as `first`) - what [`Scrollback::apply_page`] compares a reply's own
    /// last row against to tell a short reply from a complete one, so it knows whether a
    /// continuation ([`Scrollback::continuation`]) is owed.
    target_end: RowId,
    /// The epoch `first` belongs to, read at the moment the request was decided on - not
    /// necessarily the epoch this struct is in by the time the reply arrives.
    epoch: u64,
    purpose: Purpose,
}

/// What the rows a request brings are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    /// To go with the rows held, which they touch.
    Extend,
    /// To take the place of the rows held, which are nowhere near the view
    /// ([`Scrollback::show`]).
    Replace,
    /// Nothing any more: the view has gone elsewhere since.
    Discard,
}

/// Fetched scrollback rows, keyed by their own absolute identity (doc-9 R15), and the
/// current view anchor (module doc). `window.rs`'s thin shell is the only caller: it reads
/// the live screen's own `top_row`/`oldest_row`/`alternate_screen` off `Model` and hands
/// them to [`Scrollback::observe_screen`] on every update, moves the anchor with
/// [`Scrollback::scroll_by`], and resets it with [`Scrollback::reset`] (a key or a paste).
pub(crate) struct Scrollback {
    /// Each fetched row with the columns its line runs to, if it wraps: one entry, so that
    /// nothing which drops or replaces a row can leave the other behind.
    rows: BTreeMap<RowId, (Row, Option<u16>)>,
    anchor: Anchor,
    /// The epoch this struct's own held rows (if any) and anchor (if scrolled) belong to -
    /// `None` only before the first [`Scrollback::observe_screen`] call. Compared against
    /// a fresh `top_row.epoch` on every call to detect an epoch change (item 4).
    epoch: Option<u64>,
    /// The most recently reported `oldest_row` - `None` only before the first
    /// `observe_screen` call. Read-only outside this module; [`Scrollback::fetch_decision`]
    /// and [`Scrollback::observe_screen`]'s own anchor-clamp both use it (item 3).
    oldest_row: Option<RowId>,
    /// Whether the pane's program currently has the alternate screen active (item 9) -
    /// `observe_screen`'s own last report. Read by [`Scrollback::apply_page`] to tell the
    /// sdk's own third, special case (an empty reply *because* the alternate screen is
    /// active - neither exhaustion nor the race the other two cases are) apart from the
    /// other two.
    alternate_screen: bool,
    in_flight: Option<InFlight>,
    /// The `first` of the most recent request whose reply came back genuinely empty (sdk's
    /// own contract: judged against the newest `oldest_row` seen at the moment the reply
    /// was judged, not the request's own). Guards [`Scrollback::fetch_decision`] against
    /// repeating that exact request every further render; cleared the moment anything
    /// could make a different answer possible - `oldest_row` advancing, the epoch
    /// changing, or any row actually landing (this struct's own documented reasons, beside
    /// each clearing site).
    last_empty: Option<RowId>,
    /// The request [`Scrollback::fetch_decision`] must offer next, before computing
    /// anything else, left by a reply that landed non-empty but short of its own
    /// [`InFlight::target_end`] (the sdk's own continuation protocol, `Page`'s own doc:
    /// "ask again from the last row actually returned, plus one"). A short reply can land
    /// anywhere in a request's own range, not only right at the seam - a backward request
    /// trimmed short leaves its *own* gap, between the rows it did return and whatever was
    /// already held above them, which nothing about the held range's own min/max alone
    /// would otherwise reveal. Cleared by [`Scrollback::begin_fetch`] (it is now in
    /// flight) and by an epoch change or `oldest_row` advancing (`Scrollback::
    /// observe_screen`) - a floor that just moved makes stale any continuation computed
    /// against the old one.
    continuation: Option<(RowId, u16)>,
    /// Whether [`Scrollback::continuation`] is instead the page around a view that has jumped,
    /// whose rows take the place of those held.
    is_jumping: bool,
    /// Where the view was before a jump, which is what is drawn until its rows have come.
    leaving: Option<Anchor>,
}

impl Scrollback {
    /// Starts with nothing fetched, following the live screen.
    pub(crate) fn new() -> Self {
        Self {
            rows: BTreeMap::new(),
            anchor: Anchor::Live,
            epoch: None,
            oldest_row: None,
            alternate_screen: false,
            in_flight: None,
            last_empty: None,
            continuation: None,
            is_jumping: false,
            leaving: None,
        }
    }

    /// Folds in what the live screen most recently reported - `window.rs`'s own call site
    /// is every `ClientEvent::Update` (`Model::top_row`/`Model::oldest_row`/`Model::
    /// alternate_screen`, read right after `Model::apply`), plus once at attach. Five
    /// decisions, in order:
    ///
    /// - **The alternate screen** (item 9): while it is active, there is no scrollback view
    ///   at all - the anchor is held at [`Anchor::Live`] and neither `top_row` nor
    ///   `oldest_row` is read for scrollback purposes (`Screen::top_row`'s own doc: it
    ///   reports something else entirely then). Held rows are not touched by this alone.
    /// - **An epoch change** (item 4): `top_row.epoch` differing from what this struct last
    ///   saw means every held row's own id is from a retired epoch - dropped outright, the
    ///   anchor returns to `Live`, and `last_empty` is cleared (a fresh epoch has its own
    ///   history, not yet known to hold nothing further back). Any request already in
    ///   flight is left exactly as it is - [`InFlight::epoch`] is what lets its own reply be
    ///   recognised as stale later, in [`Scrollback::apply_page`].
    /// - **Held rows at or after `top_row`**: a pane made taller pulls history back into the
    ///   live screen, where the program can write on it. Those copies are dropped, or they
    ///   would be drawn with their old text once they scroll off again.
    /// - **`oldest_row` advancing, within the same epoch** (item 3): the pane pruned
    ///   something. If the anchor was holding at a row older than the new `oldest_row`, it
    ///   moves up to exactly `oldest_row` - the oldest row still kept is the closest honest
    ///   answer to where the person was looking. `last_empty` is cleared too: a floor that
    ///   just moved can make a request that was empty against the old one worth asking
    ///   again. A pending [`Scrollback::continuation`] is *not* simply cleared - that would
    ///   lose it outright on a busy pane, where `oldest_row` advances on every further
    ///   update: a short reply leaves a continuation owed *inside* the backward range
    ///   (module doc), and once `oldest_row` has moved past it, nothing about the held
    ///   range's own minimum or maximum would ever reveal that the gap was still there to
    ///   close. Instead it is shifted up to the new floor and shrunk to match (`shift_
    ///   continuation_to_floor`), and dropped only once the whole owed range is behind the
    ///   floor - genuinely gone, not merely relocated.
    /// - **An anchor at or after `top_row`**: the row the view started at is live again, so
    ///   the view follows the live screen, as [`Scrollback::scroll_by`] would have it.
    pub(crate) fn observe_screen(
        &mut self,
        top_row: RowId,
        oldest_row: RowId,
        alternate_screen: bool,
    ) {
        self.alternate_screen = alternate_screen;
        if alternate_screen {
            self.follow_live();
            // It may have been empty only because this screen was already up.
            self.last_empty = None;
            return;
        }
        if self.epoch.is_some_and(|epoch| epoch != top_row.epoch) {
            self.rows.clear();
            self.follow_live();
            self.last_empty = None;
            self.continuation = None;
        }
        self.epoch = Some(top_row.epoch);
        // `split_off` keeps everything below `top_row` here; the rows it returns are live now.
        drop(self.rows.split_off(&top_row));
        if self.oldest_row != Some(oldest_row) {
            self.oldest_row = Some(oldest_row);
            self.last_empty = None;
            self.continuation = self
                .continuation
                .and_then(|continuation| shift_continuation_to_floor(continuation, oldest_row));
            if let Anchor::At(id) = self.anchor
                && id.offset < oldest_row.offset
            {
                self.anchor = Anchor::At(oldest_row);
            }
        }
        // Last, so it sees the clamp above. An anchor kept on a live row would take the view
        // back there once output scrolled that row off.
        if let Anchor::At(id) = self.anchor
            && id.offset >= top_row.offset
        {
            self.follow_live();
        }
    }

    /// Whether the viewport is actually *drawing* the live screen (`false`) or something
    /// else (`true`) - `window.rs`'s own `scrolled` flag, and the one thing `terminal_
    /// element::terminal` needs to know to decide whether the live cursor's own `(x, y)`
    /// still means anything. Answers from [`Scrollback::drawn_anchor`], not the wanted
    /// `self.anchor` directly (round 2's own fix): while the wanted row is not yet held -
    /// the very first scroll of a session, say - what is actually drawn is the live screen
    /// itself (`drawn_anchor`'s own fallback), and the content shown really is the live
    /// screen then, so the cursor belongs on it; suppressing it from the wanted anchor
    /// alone would hide it over content that is not scrolled back at all.
    pub(crate) fn is_scrolled(&self, top_row: RowId, visible_rows: u16) -> bool {
        self.view_top(top_row, visible_rows) != top_row
    }

    /// The absolute row drawn at the top of the viewport: `top_row` while following the live
    /// screen, or when the anchor is from another epoch, else [`Scrollback::drawn_anchor`].
    pub(crate) fn view_top(&self, top_row: RowId, visible_rows: u16) -> RowId {
        match self.leaving.unwrap_or(self.anchor) {
            Anchor::At(wanted) if wanted.epoch == top_row.epoch => {
                self.drawn_anchor(wanted, top_row, visible_rows)
            }
            Anchor::At(_) | Anchor::Live => top_row,
        }
    }

    /// The row `id` names, wherever it is now: held below `top_row`, or in `live` (whose
    /// first row is `top_row`) at or after it. `None` for a hole, for a row past the end of
    /// the grid, and for any epoch but `top_row`'s own.
    pub(crate) fn row_at<'a>(
        &'a self,
        id: RowId,
        top_row: RowId,
        live: &'a [Row],
    ) -> Option<&'a Row> {
        if id.epoch != top_row.epoch {
            return None;
        }
        match id.offset.checked_sub(top_row.offset) {
            None => self.rows.get(&id).map(|(row, _)| row),
            Some(index) => live.get(usize::try_from(index).ok()?),
        }
    }

    /// The columns the line of the row `id` names runs to, if that row wraps: the entry that
    /// goes with [`Scrollback::row_at`]'s row, from the held rows or from `live_wraps`, the
    /// live screen's own list. `None` also where it is not known to wrap.
    pub(crate) fn wraps_at(
        &self,
        id: RowId,
        top_row: RowId,
        live_wraps: &[(u16, u16)],
    ) -> Option<u16> {
        if id.epoch != top_row.epoch {
            return None;
        }
        match id.offset.checked_sub(top_row.offset) {
            None => self.rows.get(&id)?.1,
            Some(index) => live_wraps
                .iter()
                .find(|(position, _)| u64::from(*position) == index)
                .map(|(_, columns)| *columns),
        }
    }

    /// Whether a `pane.page` request is currently outstanding - `window.rs`'s own
    /// `AppWindow::scrollback_request_in_flight`, the capture harness's one way to know a
    /// scroll step's own request has been answered and applied before it is safe to
    /// capture a still: unlike ordinary pane output, a `pane.page` reply travels only over
    /// this attachment's own stream, matched by request id, never broadcast - there is
    /// nothing on the harness's own second ("wait") connection for a scroll step to wait
    /// on at all.
    pub(crate) fn is_request_in_flight(&self) -> bool {
        self.in_flight.is_some()
    }

    /// Returns the viewport to the live screen (R3: "typing a key or pasting returns the
    /// view to the live screen first", "scrolling down past the bottom... returns to the
    /// live screen too" - the latter via [`Scrollback::scroll_by`]'s own clamp, not this
    /// method). Keeps whatever rows are already held: cheap to show again the next time
    /// the person scrolls back, unlike an epoch change, which must drop them
    /// (`observe_screen`'s own doc).
    pub(crate) fn reset(&mut self) {
        self.follow_live();
    }

    /// Follows the live screen, and gives up a jump that has not landed.
    fn follow_live(&mut self) {
        self.anchor = Anchor::Live;
        self.give_up_jump();
    }

    fn give_up_jump(&mut self) {
        self.leaving = None;
        if std::mem::take(&mut self.is_jumping) {
            self.continuation = None;
        }
        if let Some(in_flight) = &mut self.in_flight
            && in_flight.purpose == Purpose::Replace
        {
            in_flight.purpose = Purpose::Discard;
        }
    }

    /// Brings `row` into view, with it in the middle if it was not there already. Returns whether
    /// the view is to move. When the rows wanted do not touch those held, the next request is for
    /// the page around them, however far that is.
    pub(crate) fn show(
        &mut self,
        row: RowId,
        top_row: RowId,
        oldest_row: RowId,
        visible_rows: u16,
    ) -> bool {
        let visible = u64::from(visible_rows);
        let is_shown = match self.anchor {
            Anchor::Live => row.offset >= top_row.offset,
            Anchor::At(top) => (top.offset..top.offset + visible).contains(&row.offset),
        };
        if is_shown {
            return false;
        }
        // The live screen shows a row of its own without one having to come from the server.
        if row.offset >= top_row.offset {
            self.follow_live();
            return true;
        }
        let first = row
            .offset
            .saturating_sub(visible / 2)
            .max(oldest_row.offset);
        self.move_top(first, top_row, oldest_row, visible_rows);
        true
    }

    /// Puts `row`, or the oldest row kept if that is newer, at the top of the view. A row of the
    /// live screen returns the view to it. Returns whether the view is to move. As with
    /// [`Scrollback::show`], rows that do not touch those held are asked for where they are.
    pub(crate) fn put_at_top(
        &mut self,
        row: RowId,
        top_row: RowId,
        oldest_row: RowId,
        visible_rows: u16,
    ) -> bool {
        let first = row.offset.max(oldest_row.offset);
        let is_there = match self.anchor {
            Anchor::Live => first >= top_row.offset,
            Anchor::At(top) => top.offset == first,
        };
        if is_there {
            return false;
        }
        self.move_top(first, top_row, oldest_row, visible_rows);
        true
    }

    /// Moves the view to start at the row `first`, and sees to it that its rows are asked for.
    fn move_top(&mut self, first: u64, top_row: RowId, oldest_row: RowId, visible_rows: u16) {
        let visible = u64::from(visible_rows);
        if first >= top_row.offset {
            self.follow_live();
            return;
        }
        let before = self.leaving.unwrap_or(self.anchor);
        self.anchor = Anchor::At(RowId {
            offset: first,
            ..top_row
        });
        // What is held, or else what is on its way, reaches from here to here. With neither, the
        // rows just above the live screen are what is asked for first.
        let held = self.rows.keys().next().zip(self.rows.keys().next_back());
        let (from, to) = match (self.in_flight, held) {
            (Some(in_flight), _) if in_flight.purpose == Purpose::Replace => {
                (in_flight.first.offset, in_flight.target_end.offset)
            }
            (_, Some((oldest, newest))) => (oldest.offset, newest.offset + 1),
            (_, None) => (top_row.offset, top_row.offset),
        };
        if first <= to && first + visible >= from {
            if self.is_jumping {
                self.give_up_jump();
            }
            return;
        }
        self.last_empty = None;
        if let Some(in_flight) = &mut self.in_flight {
            in_flight.purpose = Purpose::Discard;
        }
        let size = u64::from(request_size(visible_rows));
        let first = first
            .saturating_sub(size.saturating_sub(visible) / 2)
            .max(oldest_row.offset);
        let count = bounded_u16(top_row.offset - first, request_size(visible_rows));
        let first = RowId {
            offset: first,
            ..top_row
        };
        self.continuation = Some((first, count));
        self.is_jumping = true;
        self.leaving = Some(before);
    }

    /// Moves the anchor by `delta_rows` (positive further back into history, negative
    /// toward the live screen - `window.rs`'s own wheel handler, confirmed against gpui's
    /// own pinned-commit `terminal_view` crate: a positive `ScrollDelta` pixel `y` scrolls
    /// `Scroll::Delta` positive, i.e. back into history), clamped to `oldest_row` at the
    /// far end and snapped back to [`Anchor::Live`] - not merely a `RowId` equal to
    /// `top_row` - the moment it would otherwise land at or past the live screen's own top
    /// (module doc, item 1: "its own state, not offset zero by coincidence"). Returns
    /// whether the anchor actually changed, so a caller knows whether a repaint is owed.
    pub(crate) fn scroll_by(&mut self, delta_rows: i64, top_row: RowId, oldest_row: RowId) -> bool {
        let current = match self.anchor {
            Anchor::Live => top_row,
            Anchor::At(id) => id,
        };
        let new_offset = if delta_rows >= 0 {
            current.offset.saturating_sub(delta_rows.unsigned_abs())
        } else {
            current.offset.saturating_add(delta_rows.unsigned_abs())
        }
        .max(oldest_row.offset);
        let resulting = if new_offset >= top_row.offset {
            Anchor::Live
        } else {
            Anchor::At(RowId {
                epoch: top_row.epoch,
                offset: new_offset,
            })
        };
        let changed = resulting != self.anchor;
        // Rows left from a jump are too far from here to be read towards a page at a time.
        let is_too_far = |newest: &RowId| newest.offset + u64::from(MAX_PAGE_ROWS) < new_offset;
        if self.anchor == Anchor::Live && self.rows.keys().next_back().is_some_and(is_too_far) {
            self.rows.clear();
            self.continuation = None;
            if let Some(in_flight) = &mut self.in_flight {
                in_flight.purpose = Purpose::Discard;
            }
        }
        if resulting == Anchor::Live {
            self.follow_live();
        }
        self.anchor = resulting;
        changed
    }

    /// Asks the server for a page, through `writer`'s own page-request path
    /// ([`Writer::page`]) - this module's only caller of it. Takes no `self`: nothing
    /// about a request depends on what this struct has fetched so far, only on which row
    /// to start from and how many to ask for, both named by the caller. `stream`/
    /// `pane_target` are this pane's own share of what `Writer::page` needs, since more
    /// than one pane can now share `writer` (a-window-to-work-in/26).
    pub(crate) fn request_page(
        writer: &mut Writer,
        stream: u32,
        pane_target: &str,
        first: RowId,
        max_rows: u16,
    ) {
        writer.page(stream, pane_target.to_owned(), first, max_rows);
    }

    /// Marks a request in flight, before `writer.page` is actually called - so the
    /// one-at-a-time rule ([`Scrollback::in_flight`]'s own doc) holds from the moment the
    /// request is decided on, not from whenever its reply happens to land. `first`'s own
    /// epoch is what [`InFlight::epoch`] remembers for later; `count` is what [`InFlight::
    /// target_end`] remembers, so [`Scrollback::apply_page`] can tell a short reply from a
    /// complete one. Clears [`Scrollback::continuation`] - whatever this call is about to
    /// ask for, it is now in flight, not still owed.
    pub(crate) fn begin_fetch(&mut self, first: RowId, count: u16) {
        self.continuation = None;
        let purpose = if std::mem::take(&mut self.is_jumping) {
            Purpose::Replace
        } else {
            Purpose::Extend
        };
        self.in_flight = Some(InFlight {
            first,
            target_end: RowId {
                epoch: first.epoch,
                offset: first.offset + u64::from(count),
            },
            epoch: first.epoch,
            purpose,
        });
    }

    /// Clears the in-flight flag after a `pane.page` call answered with a refusal
    /// (`ClientEvent::Page(Err(_))`) rather than a page - a refusal (a malformed request,
    /// this app's own bug, say) is retryable, so nothing else about this struct's state
    /// changes.
    pub(crate) fn fail_fetch(&mut self) {
        let Some(in_flight) = self.in_flight.take() else {
            return;
        };
        // Of a jump nothing else says what was wanted.
        if in_flight.purpose == Purpose::Replace && Some(in_flight.epoch) == self.epoch {
            let count = in_flight.target_end.offset - in_flight.first.offset;
            self.continuation = Some((in_flight.first, bounded_u16(count, MAX_PAGE_ROWS)));
            self.is_jumping = true;
        }
    }

    /// Folds a page reply in, keyed by each row's own absolute identity - overwriting
    /// whatever this struct already held for that id rather than ever duplicating a row.
    /// `visible_rows` is `metrics.visible_rows` at the moment the reply landed, passed
    /// through to [`Scrollback::evict_far_from_view`] so eviction protects whatever the
    /// viewport needs right now, not whatever it needed when the request was issued.
    ///
    /// A reply with nothing in flight at all (item 5: "a stale reply... is discarded") is
    /// a no-op - either a genuinely stray event, or, after an epoch change, the one case
    /// [`Scrollback::observe_screen`] leaves `in_flight` set for: this is where that
    /// epoch's own stale reply actually gets caught and dropped, by comparing [`InFlight::
    /// epoch`] against the epoch this struct is in *now*.
    ///
    /// An empty [`Page`] is judged against the sdk's own contract
    /// (`crates/sdk/src/screen.rs`'s "Paging backward"): while the alternate screen is
    /// active, it is neither exhaustion nor the race below - the request was refused, not
    /// answered, and nothing here needs retrying on its account. Otherwise, if the
    /// request's own `first` was already at or after the *current* `oldest_row` (judged
    /// now, which may be newer than it was when the request was sent), it is genuine
    /// exhaustion and [`Scrollback::last_empty`] remembers it. If `first` is now *behind* a
    /// newer `oldest_row`, the emptiness is the race the contract names - rows between
    /// `first` and the new floor were pruned after this struct asked - and nothing is
    /// recorded, so [`Scrollback::fetch_decision`] retries from the corrected floor on its
    /// very next call rather than giving up.
    ///
    /// A non-empty reply that falls short of [`InFlight::target_end`] (`Page`'s own doc:
    /// the server trims from the end furthest from `first`, so a short reply's own last
    /// row can land well short of what was asked for) leaves [`Scrollback::continuation`]
    /// set to exactly where `Page`'s own protocol says to ask again from - the row right
    /// after the last one actually returned, for whatever is still owed up to `target_end`.
    /// Without this, a short reply's own gap - between the rows it did return and whatever
    /// was already held above them - would never be revisited: nothing about the held
    /// range's own minimum or maximum alone reveals that a hole was left in the middle of
    /// what looks, from the outside, like one contiguous backward extension.
    ///
    /// A non-empty reply that inserts nothing new at all (round 2, item 4: every row it
    /// carried was already held) is treated the same as a genuinely empty, floor-reached
    /// reply - remembered in [`Scrollback::last_empty`], with no continuation offered -
    /// rather than left to recompute the identical request from this struct's own
    /// extremes, which would ask for it again forever. Checked by comparing `self.rows`'s
    /// own length before and after inserting, cheaper than comparing each id by hand and
    /// exact either way (`BTreeMap::insert` only grows the map for a key it did not
    /// already have).
    pub(crate) fn apply_page(&mut self, page: Page, visible_rows: u16) {
        let Some(in_flight) = self.in_flight.take() else {
            return;
        };
        if Some(in_flight.epoch) != self.epoch || in_flight.purpose == Purpose::Discard {
            return;
        }
        if in_flight.purpose == Purpose::Replace {
            self.leaving = None;
        }
        if page.rows.is_empty() {
            if self.alternate_screen {
                return;
            }
            if let Some(oldest_row) = self.oldest_row
                && in_flight.first.offset >= oldest_row.offset
            {
                self.last_empty = Some(in_flight.first);
            }
            return;
        }
        if in_flight.purpose == Purpose::Replace {
            self.rows.clear();
        }
        let before = self.rows.len();
        let last_received = page.rows.last().map(|(id, _)| *id);
        let wraps: BTreeMap<RowId, u16> = page.wraps.into_iter().collect();
        for (id, row) in page.rows {
            self.rows.insert(id, (row, wraps.get(&id).copied()));
        }
        if self.rows.len() == before {
            self.last_empty = Some(in_flight.first);
            self.continuation = None;
            return;
        }
        self.last_empty = None;
        self.continuation = last_received.and_then(|last| {
            let next_offset = last.offset + 1;
            (next_offset < in_flight.target_end.offset).then(|| {
                let remaining = in_flight.target_end.offset - next_offset;
                (
                    RowId {
                        epoch: last.epoch,
                        offset: next_offset,
                    },
                    bounded_u16(remaining, MAX_PAGE_ROWS),
                )
            })
        });
        self.evict_far_from_view(visible_rows);
    }

    /// The row this struct holds for `id`, if any - test code only: `rows_to_draw` reads
    /// `self.rows` directly, so this never gained a production caller.
    #[cfg(test)]
    pub(crate) fn row(&self, id: RowId) -> Option<&Row> {
        self.rows.get(&id).map(|(row, _)| row)
    }

    /// The anchor's own absolute row, or `None` while following the live screen - test
    /// code only: proves the anchor stays at the exact same `RowId` across an event
    /// (`observe_screen` with new output, say) without caring how `rows_to_draw` would
    /// render it.
    #[cfg(test)]
    pub(crate) fn anchor_row(&self) -> Option<RowId> {
        match self.anchor {
            Anchor::Live => None,
            Anchor::At(id) => Some(id),
        }
    }

    /// Whether, and what, to fetch next, given the live screen's own current `top_row`/
    /// `oldest_row` and `visible_rows` - a plain decision with no `Writer` in sight
    /// (`app.md`). `window.rs`'s thin shell does the actual I/O: calls [`Scrollback::
    /// begin_fetch`] then [`Scrollback::request_page`] when this returns `Some`.
    ///
    /// `None` while following the live screen (nothing to fetch for it) or while a request
    /// is already outstanding (the one-at-a-time rule). Otherwise, three distinct needs,
    /// checked in this order:
    ///
    /// - **A short reply's own continuation** ([`Scrollback::continuation`]): whatever the
    ///   most recent reply left owed, exactly as `Page`'s own doc names it. Checked first,
    ///   ahead of anything this struct would otherwise compute fresh, since it is a request
    ///   already decided and simply not yet reissued.
    /// - **The seam** (item 2, item 5's own "rows scrolling off between request and
    ///   reply"): held's own newest row may have fallen behind `top_row` - new output
    ///   pushing rows off the live screen's own top while scrolled back - leaving a gap
    ///   between what is held and the live screen. Requested only once the viewport's own
    ///   need (`anchor` through `anchor + visible_rows`) actually reaches into it; nothing
    ///   fetches this proactively (an eager "always keep the seam contiguous" fetcher would
    ///   fight [`Scrollback::evict_far_from_view`] the moment the anchor sits deep in
    ///   history and the seam's own rows are the ones farthest from it).
    /// - **Further back**: the viewport is close to, or at, the oldest row already held,
    ///   and there is still real history behind it (`oldest_row` has not been reached).
    ///   Held's own oldest row is the frontier to ask backward from - or, with nothing held
    ///   at all yet, `top_row` itself stands in for it, which is exactly item 5's bootstrap
    ///   ("the page ending just above `top_row`"), with no special case.
    ///
    /// The seam and further-back branches each size their own request with
    /// [`request_size`] and never ask at or beyond `oldest_row`, and both skip a request
    /// identical to [`Scrollback::last_empty`].
    pub(crate) fn fetch_decision(
        &self,
        top_row: RowId,
        oldest_row: RowId,
        visible_rows: u16,
    ) -> Option<(RowId, u16)> {
        if self.in_flight.is_some() {
            return None;
        }
        let Anchor::At(anchor) = self.anchor else {
            return None;
        };
        if let Some(continuation) = self.continuation {
            return Some(continuation);
        }
        let size = request_size(visible_rows);

        if let Some(newest) = self.rows.keys().next_back().copied() {
            // Clamped to `oldest_row`, the same as the backward branch below and
            // `shift_continuation_to_floor` - held rows are never evicted just because
            // `oldest_row` advances past them (only `MAX_HELD_ROWS` triggers eviction, by
            // this task's own design, item 6), so `newest` can sit far below a floor that
            // has since moved on. Without this clamp, a seam request computed from the
            // unclamped `newest + 1` could land entirely behind `oldest_row` - gone,
            // answered empty every time - while the viewport's own actual need (down at
            // the real floor) is never reached at all, because the backward branch below
            // only fires when something is still held *above* the floor to walk back
            // from, which this degenerate case has none of.
            let seam_frontier = (newest.offset + 1).max(oldest_row.offset);
            let view_end = anchor.offset.saturating_add(u64::from(visible_rows));
            if seam_frontier < top_row.offset && view_end > seam_frontier {
                let count = bounded_u16(top_row.offset - seam_frontier, size);
                if count > 0 {
                    let first = RowId {
                        epoch: newest.epoch,
                        offset: seam_frontier,
                    };
                    // Nothing else is asked for either: an empty answer to that would replace
                    // the one remembered, and the two would take turns without end.
                    return (Some(first) != self.last_empty).then_some((first, count));
                }
            }
        }

        let backward_frontier = self.rows.keys().next().copied().unwrap_or(top_row);
        if backward_frontier.offset <= oldest_row.offset {
            return None;
        }
        if anchor.offset
            > backward_frontier
                .offset
                .saturating_add(u64::from(visible_rows))
        {
            return None;
        }
        let count = bounded_u16(backward_frontier.offset - oldest_row.offset, size);
        if count == 0 {
            return None;
        }
        let first = RowId {
            epoch: backward_frontier.epoch,
            offset: backward_frontier.offset - u64::from(count),
        };
        if Some(first) == self.last_empty {
            return None;
        }
        Some((first, count))
    }

    /// Which rows the window should draw right now (module doc): the live screen's own
    /// rows, unchanged, while following it; otherwise [`Scrollback::drawn_anchor`]'s own
    /// row, joined to `live` by absolute identity ([`Scrollback::row_at`]) - `live[0]` is
    /// `top_row` (the caller's own guarantee, read off `Model::rows`/`Model::top_row` together), so a row older
    /// than `top_row` is looked up in `self.rows`, and a row at or after it is read
    /// straight out of `live` at its own position past `top_row`. Stops, cropping the
    /// result short, the moment a wanted row is in neither set - a hole, never papered
    /// over by drawing the wrong content or skipping to a different one (item 2); this can
    /// still happen past `drawn_anchor`'s own starting row (which is never itself a hole,
    /// round 2's own fix), the same "crops, never pads" rule as always.
    ///
    /// Borrows rather than clones every row's own content (item 7: a `Row` is a `Vec<Run>`,
    /// so cloning the whole visible set every render is a real per-frame allocation);
    /// `terminal_element::terminal`'s own canvas closure is what actually owns the borrows
    /// this returns for long enough to paint from them.
    ///
    /// Refuses to join when the wanted anchor's own epoch disagrees with `top_row.epoch`,
    /// the same as following the live screen - defensive, not reachable today:
    /// `observe_screen` always runs on a fresh `top_row`/`oldest_row` before anything else
    /// reads them (`window.rs`'s own `ClientEvent::Update` arm), so the anchor and
    /// `top_row` already agree by the time this is called. Kept anyway, rather than
    /// leaning on that call order alone - `on_resize` no longer forces every declared size
    /// change to end the epoch (this task's own rework, review's own forward flag against
    /// the earlier cut: a real epoch change is detected from `top_row.epoch` directly now,
    /// so nothing else keeps the two in step by construction if that order were ever
    /// disturbed), and joining a stale epoch's own ids against a fresh `top_row` would
    /// otherwise mean nothing at all.
    pub(crate) fn rows_to_draw<'a>(
        &'a self,
        top_row: RowId,
        live: &'a [Row],
        visible_rows: u16,
    ) -> Vec<&'a Row> {
        // Following the live screen draws all of it, whatever `visible_rows` says.
        let drawn = self.leaving.unwrap_or(self.anchor);
        if !matches!(drawn, Anchor::At(wanted) if wanted.epoch == top_row.epoch) {
            return live.iter().collect();
        }
        let top = self.view_top(top_row, visible_rows);
        (0..u64::from(visible_rows))
            .map_while(|step| {
                let id = RowId {
                    epoch: top.epoch,
                    offset: top.offset.saturating_add(step),
                };
                self.row_at(id, top_row, live)
            })
            .collect()
    }

    /// Where the viewport actually starts drawing from, given the wanted row (`self.
    /// anchor`, already confirmed `At` and in the same epoch as `top_row` by both of this
    /// struct's own callers) and the live screen's own current `top_row` - round 2's own
    /// item 1 ("split 'where the user asked to be' from 'what is shown'"). In order:
    ///
    /// - The wanted row itself, if it is held - the ordinary case once enough has been
    ///   fetched, found with a single map lookup.
    /// - Otherwise, the nearest held row *at or after* the wanted one
    ///   (`BTreeMap::range`, a single `O(log n)` lookup, never a linear walk back from
    ///   `top_row` - the candidate is found exactly as fast however far back the person
    ///   scrolled and however little is held), but only if drawing from it would actually
    ///   fill the viewport: its own contiguous run reaches either `visible_rows` or the
    ///   live screen itself ([`Scrollback::candidate_run_len`]). A short run - one or two
    ///   orphan rows before a hole, with the live screen's own full screenful sitting
    ///   right behind it - is never preferred over just showing the live screen.
    /// - Otherwise, `top_row`: the live screen itself. Never blank - the fix round 2's own
    ///   review round found missing: the very first scroll of a session (nothing held at
    ///   all yet) and a fast gesture or a short reply landing the wanted row in a gap both
    ///   used to draw nothing here until the next wheel tick happened to retry the fetch;
    ///   now the view simply shows the live screen until the gap is filled, and moves to
    ///   the wanted row the moment it is (no further input needed, since item 2 re-drives
    ///   fetching from every event that could fill it, not only a further scroll).
    fn drawn_anchor(&self, wanted: RowId, top_row: RowId, visible_rows: u16) -> RowId {
        if self.rows.contains_key(&wanted) {
            return wanted;
        }
        let candidate = self
            .rows
            .range(wanted..)
            .next()
            .map(|(id, _)| *id)
            .filter(|id| id.offset < top_row.offset);
        match candidate {
            Some(candidate)
                if self.candidate_run_len(candidate, top_row, visible_rows) >= visible_rows =>
            {
                candidate
            }
            _ => top_row,
        }
    }

    /// How many rows, starting at `start` and capped at `limit`, are actually drawable
    /// before either a hole or the live screen takes over seamlessly - [`Scrollback::
    /// drawn_anchor`]'s own helper. Reaching `top_row` before `limit` counts as the rest
    /// already being covered (the live screen always has whatever `limit` (`visible_rows`)
    /// asks for, barring an unusually short pane); a hole short of that stops the count
    /// right there. Bounded by `limit` itself - realistically tens of rows - never by how
    /// much history exists behind `start`, which is what keeps [`Scrollback::drawn_anchor`]
    /// a cheap, bounded check rather than a walk proportional to however far back the
    /// person scrolled.
    fn candidate_run_len(&self, start: RowId, top_row: RowId, limit: u16) -> u16 {
        let mut len: u16 = 0;
        while len < limit {
            let offset = start.offset.saturating_add(u64::from(len));
            if offset >= top_row.offset {
                return limit;
            }
            let id = RowId {
                epoch: start.epoch,
                offset,
            };
            if !self.rows.contains_key(&id) {
                break;
            }
            len += 1;
        }
        len
    }

    /// Removes rows over [`MAX_HELD_ROWS`], farthest from the current viewport first
    /// ([`Scrollback::protected_range`]) - never one in or immediately next to it (item 6).
    /// Only the smallest or the largest held key is ever the farthest from a single,
    /// contiguous protected range (anything strictly between the two extremes is, by
    /// definition, closer to the range than at least one of its own ends), so each
    /// eviction compares exactly those two rather than scanning the whole map.
    fn evict_far_from_view(&mut self, visible_rows: u16) {
        while self.rows.len() > MAX_HELD_ROWS {
            let (protected_start, protected_end) = self.protected_range(visible_rows);
            let smallest = self.rows.keys().next().copied();
            let largest = self.rows.keys().next_back().copied();
            let (Some(smallest), Some(largest)) = (smallest, largest) else {
                break;
            };
            let below = protected_start.saturating_sub(smallest.offset);
            let above = largest
                .offset
                .saturating_sub(protected_end.saturating_sub(1));
            if below == 0 && above == 0 {
                // Every held row sits in or next to the viewport - nothing can be evicted
                // without touching it, so this struct is briefly over its own bound rather
                // than wrong.
                break;
            }
            let farthest = if below >= above { smallest } else { largest };
            self.rows.remove(&farthest);
        }
    }

    /// The row-offset range [`Scrollback::evict_far_from_view`] must never remove a row
    /// from, with [`EVICTION_MARGIN_ROWS`] of slack on each side ("never... next to view",
    /// item 6's own wording). While scrolled, this is the viewport itself; while following
    /// the live screen, nothing is actually being viewed out of `self.rows` at all, so the
    /// protection falls back to a small margin around whatever is held closest to the live
    /// screen - the one place a fresh scroll-back would look first.
    fn protected_range(&self, visible_rows: u16) -> (u64, u64) {
        match self.anchor {
            Anchor::Live => {
                let newest = self.rows.keys().next_back().map_or(0, |id| id.offset);
                (
                    newest.saturating_sub(EVICTION_MARGIN_ROWS),
                    newest.saturating_add(1),
                )
            }
            Anchor::At(id) => (
                id.offset.saturating_sub(EVICTION_MARGIN_ROWS),
                id.offset
                    .saturating_add(u64::from(visible_rows))
                    .saturating_add(EVICTION_MARGIN_ROWS),
            ),
        }
    }
}

/// How many rows one fetch asks for: enough for the viewport, plus headroom so scrolling
/// further right away does not immediately need another round trip (item 5: "sized to
/// what the view needs plus a margin") - bounded by [`MAX_PAGE_ROWS`], the wire's own
/// request-size limit. A full `visible_rows`' worth again as the margin: cheap compared
/// to `MAX_PAGE_ROWS` (128) for any realistic window, and simple - one doubling, not a
/// separately tuned constant.
fn request_size(visible_rows: u16) -> u16 {
    visible_rows.saturating_add(visible_rows).min(MAX_PAGE_ROWS)
}

/// `distance`, capped at `cap` and brought back into a `u16` - always exact, never a
/// truncation: the result is never greater than `cap` itself, already a `u16`.
fn bounded_u16(distance: u64, cap: u16) -> u16 {
    let bounded = distance.min(u64::from(cap));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "bounded <= cap, a u16, so it always fits back into one"
    )]
    let bounded = bounded as u16;
    bounded
}

/// Moves a pending [`Scrollback::continuation`] up to `oldest_row` when the floor has
/// advanced past where it starts, shrinking its own count to match - `None` only once the
/// whole range it was owed is now behind the floor (genuinely gone, not merely moved).
/// `observe_screen`'s own doc has the reasoning: simply clearing a continuation here would
/// lose the one thing it exists to remember, on exactly the pane (busy, pruning often)
/// where losing it matters most.
fn shift_continuation_to_floor(
    continuation: (RowId, u16),
    oldest_row: RowId,
) -> Option<(RowId, u16)> {
    let (first, count) = continuation;
    if first.offset >= oldest_row.offset {
        return Some((first, count));
    }
    let end = first.offset + u64::from(count);
    if end <= oldest_row.offset {
        return None;
    }
    Some((
        RowId {
            epoch: first.epoch,
            offset: oldest_row.offset,
        },
        bounded_u16(end - oldest_row.offset, MAX_PAGE_ROWS),
    ))
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write as _};
    use std::os::unix::net::UnixStream;
    use std::time::{Duration, Instant};

    use futures::channel::mpsc::UnboundedReceiver;
    use serde_json::Value;
    use steg_sdk::{CellStyle, Connection, Incoming, Response, Run, Underline, Wide, WireRole};

    use super::*;
    use crate::client::{Client, ClientEvent, pending_pages, pending_requests};

    fn style() -> CellStyle {
        CellStyle {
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
        }
    }

    fn sample_row(text: &str) -> Row {
        vec![Run {
            text: text.to_owned(),
            style: style(),
        }]
    }

    fn row_id(epoch: u64, offset: u64) -> RowId {
        RowId { epoch, offset }
    }

    // --- `request_page` against a real test server, over a real socket, with no window
    // (task.md's own words) ----------------------------------------------------------------

    /// A real socket pair standing in for the server (testing-rust.md: a real socket in
    /// one process is cheap and is not a double), with both a real writer thread
    /// (`Writer`) and a real reader thread (`Client::start`) wired to the one
    /// `PendingPages` each takes a clone of - the same harness `client.rs`'s own
    /// `start_writer_and_client` builds, duplicated here since it is private to that
    /// module's own tests (the same reason this file already duplicates `style`/
    /// `sample_row` rather than sharing them).
    fn start_harness(
        stream: u32,
    ) -> (
        UnixStream,
        Connection,
        Client,
        Writer,
        UnboundedReceiver<ClientEvent>,
    ) {
        let (server_side, app_side) = UnixStream::pair().expect("a socket pair");
        server_side
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set a read timeout");
        let reader_handle = app_side.try_clone().expect("clone for the reader");
        let shutdown_handle = app_side.try_clone().expect("clone for shutdown");

        let mut reader_connection = Connection::new(WireRole::Client, steg_sdk::description());
        reader_connection.open_stream(stream);
        let mut writer_connection = Connection::new(WireRole::Client, steg_sdk::description());
        writer_connection.open_stream(stream);

        let (events, receiver) = futures::channel::mpsc::unbounded();
        let pages = pending_pages();
        let requests = pending_requests();
        let client = Client::start(
            reader_handle,
            reader_connection,
            shutdown_handle,
            events.clone(),
            pages.clone(),
            requests.clone(),
            Vec::new(),
        );
        let writer = Writer::new(app_side, writer_connection, events, pages, requests);

        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(stream);
        (server_side, server_connection, client, writer, receiver)
    }

    /// Reads from `server_side` until a `pane.page` request decodes, and answers it with
    /// `page` - bounded, no sleep, the same shape `crates/server/tests/pane_page.rs`'s own
    /// `call_and_read_reply` uses. Returns the request's own `epoch`/`offset`/`rows`
    /// params, read back as plain values, so a caller can assert exactly what a request
    /// asked for.
    fn answer_next_page_request(
        server_side: &mut UnixStream,
        server_connection: &mut Connection,
        page: &Page,
    ) -> (u64, u64, u16) {
        server_side
            .set_read_timeout(Some(Duration::from_millis(50)))
            .expect("set a short read timeout");
        let deadline = Instant::now() + Duration::from_secs(2);
        let (id, epoch, offset, rows) = loop {
            if let Some(Incoming::Request { id, request }) = server_connection.poll() {
                assert_eq!(request.method, "pane.page");
                let epoch = request
                    .params
                    .get("epoch")
                    .and_then(Value::as_u64)
                    .expect("epoch is a u64");
                let offset = request
                    .params
                    .get("offset")
                    .and_then(Value::as_u64)
                    .expect("offset is a u64");
                let rows = request
                    .params
                    .get("rows")
                    .and_then(Value::as_u64)
                    .and_then(|rows| u16::try_from(rows).ok())
                    .expect("rows is a u16");
                break (id, epoch, offset, rows);
            }
            assert!(
                Instant::now() < deadline,
                "no request arrived within the bound"
            );
            let mut buf = [0_u8; 65536];
            match server_side.read(&mut buf) {
                Ok(0) => panic!("the writer's own handle closed with nothing to read"),
                Ok(n) => server_connection.receive(&buf[..n]),
                Err(err)
                    if err.kind() == std::io::ErrorKind::WouldBlock
                        || err.kind() == std::io::ErrorKind::TimedOut => {}
                Err(err) => panic!("read failed: {err}"),
            }
        };
        let reply_bytes = Connection::reply(
            id,
            Response::Ok(serde_json::to_value(page).expect("Page always serialises")),
        );
        server_side
            .write_all(&reply_bytes)
            .expect("write the reply");
        (epoch, offset, rows)
    }

    /// Polls `events` for the next one, bounded - the same shape `client.rs`'s own
    /// `wait_for_event` uses, duplicated here for the same reason this file's other test
    /// helpers already are.
    fn wait_for_page(events: &mut UnboundedReceiver<ClientEvent>) -> Page {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if let Ok(event) = events.try_recv() {
                let ClientEvent::Page {
                    result: Ok(page), ..
                } = event
                else {
                    panic!("expected a successful Page event, got {event:?}");
                };
                return page;
            }
            assert!(
                Instant::now() < deadline,
                "no event arrived within the bound"
            );
        }
    }

    #[test]
    fn each_fetched_row_is_held_with_whether_it_wraps() {
        let mut scrollback = Scrollback::new();
        let (top, floor) = (row_id(0, 100), row_id(0, 0));
        scrollback.observe_screen(top, floor, false);
        let page = |wraps: Vec<(RowId, u16)>| Page {
            rows: vec![
                (row_id(0, 98), sample_row("one")),
                (row_id(0, 99), sample_row("two")),
            ],
            wraps,
        };
        scrollback.begin_fetch(row_id(0, 98), 2);
        scrollback.apply_page(page(vec![(row_id(0, 99), 80)]), 24);

        // The live list is by position from `top`.
        let read = |id| scrollback.wraps_at(id, top, &[(1, 79)]);
        assert_eq!(read(row_id(0, 98)), None);
        assert_eq!(read(row_id(0, 99)), Some(80));
        assert_eq!(read(row_id(0, 100)), None);
        assert_eq!(read(row_id(0, 101)), Some(79));
        assert_eq!(read(row_id(1, 99)), None, "another epoch");

        // A row that lands again takes its new entry with it, here none.
        scrollback.begin_fetch(row_id(0, 97), 3);
        let mut again = page(Vec::new());
        again.rows.insert(0, (row_id(0, 97), sample_row("zero")));
        scrollback.apply_page(again, 24);
        assert_eq!(scrollback.wraps_at(row_id(0, 99), top, &[]), None);
    }

    #[test]
    fn a_requested_pages_rows_land_in_the_struct_keyed_by_their_own_row_id() {
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_harness(7);
        let mut scrollback = Scrollback::new();
        // A real attach always reports the live screen before anything can be fetched
        // (`window.rs`'s own `apply_startup_result` seeds `observe_screen` right away) -
        // seeded here the same way, so `apply_page`'s own epoch check below has something
        // to compare `begin_fetch`'s epoch against.
        scrollback.observe_screen(row_id(0, 100), row_id(0, 0), false);

        let first = row_id(0, 0);
        Scrollback::request_page(&mut writer, 7, "sess/tab-1/pane-1", first, 10);

        let server_reply = Page {
            wraps: Vec::new(),
            rows: vec![
                (row_id(0, 0), sample_row("hello")),
                (row_id(0, 1), sample_row("world")),
            ],
        };
        let (epoch, offset, rows) =
            answer_next_page_request(&mut server_side, &mut server_connection, &server_reply);
        assert_eq!((epoch, offset, rows), (0, 0, 10));

        let page = wait_for_page(&mut events);
        scrollback.begin_fetch(first, 10);
        scrollback.apply_page(page, 24);

        assert_eq!(
            scrollback.row(row_id(0, 0)),
            Some(&sample_row("hello")),
            "the requested page's own rows must land in the struct"
        );
        assert_eq!(scrollback.row(row_id(0, 1)), Some(&sample_row("world")));
    }

    /// The continuation protocol `Page`'s own doc names, proven through a real
    /// continuation request on the wire, not only through `apply_page`'s own math: a short
    /// page (fewer rows than asked for, simulating the server's own byte-budget trim) is
    /// followed by a second request landing at exactly the last row's own offset plus one,
    /// with no gap and no repeat of a row already held, and its own rows are distinct,
    /// contiguous identities, not a re-fetch of the first page's own rows.
    #[test]
    fn a_short_pages_continuation_request_lands_right_after_the_last_row_with_no_gap_and_no_repeat()
    {
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_harness(7);
        let mut scrollback = Scrollback::new();
        scrollback.observe_screen(row_id(3, 100), row_id(3, 0), false);

        let first = row_id(3, 10);
        Scrollback::request_page(&mut writer, 7, "sess/tab-1/pane-1", first, 5);

        // Fewer rows than the 5 asked for - the server trimming a reply to fit the wire
        // (`Page`'s own doc), simulated here rather than actually built wide enough to
        // overflow a real frame.
        let first_reply = Page {
            wraps: Vec::new(),
            rows: vec![
                (row_id(3, 10), sample_row("ten")),
                (row_id(3, 11), sample_row("eleven")),
            ],
        };
        let (epoch, offset, rows) =
            answer_next_page_request(&mut server_side, &mut server_connection, &first_reply);
        assert_eq!((epoch, offset, rows), (3, 10, 5));

        let page = wait_for_page(&mut events);
        scrollback.begin_fetch(first, 5);
        scrollback.apply_page(page, 24);

        // The last row actually returned was offset 11 - the continuation this test drives
        // by hand starts right after it, no gap and no repeat.
        let next = row_id(3, 12);
        Scrollback::request_page(&mut writer, 7, "sess/tab-1/pane-1", next, 5);
        let second_reply = Page {
            wraps: Vec::new(),
            rows: vec![
                (row_id(3, 12), sample_row("twelve")),
                (row_id(3, 13), sample_row("thirteen")),
            ],
        };
        let (epoch, offset, rows) =
            answer_next_page_request(&mut server_side, &mut server_connection, &second_reply);
        assert_eq!(
            (epoch, offset, rows),
            (3, 12, 5),
            "the continuation request's own wire params must name exactly `next`, not a \
             gap and not a repeat of offset 11"
        );

        let page = wait_for_page(&mut events);
        scrollback.begin_fetch(next, 5);
        scrollback.apply_page(page, 24);

        assert_eq!(scrollback.row(row_id(3, 10)), Some(&sample_row("ten")));
        assert_eq!(scrollback.row(row_id(3, 11)), Some(&sample_row("eleven")));
        assert_eq!(scrollback.row(row_id(3, 12)), Some(&sample_row("twelve")));
        assert_eq!(scrollback.row(row_id(3, 13)), Some(&sample_row("thirteen")));
    }

    #[test]
    fn apply_page_with_nothing_in_flight_is_ignored() {
        let mut scrollback = Scrollback::new();

        scrollback.apply_page(
            Page {
                wraps: Vec::new(),
                rows: vec![(row_id(0, 0), sample_row("stray"))],
            },
            24,
        );

        assert_eq!(
            scrollback.row(row_id(0, 0)),
            None,
            "a reply with no matching request was never asked for - it must be discarded, \
             not inserted"
        );
    }

    // --- Task 08's rework: the anchor, the identity-based join, the fetch decision, the
    // --- bound and eviction, and epoch/oldest_row handling, all pure and none of it
    // --- touching a `Writer` ---------------------------------------------------------------

    fn seeded_from(start_offset: u64, count: u64) -> Scrollback {
        let mut scrollback = Scrollback::new();
        scrollback.observe_screen(row_id(0, start_offset + count), row_id(0, 0), false);
        let rows = (0..count)
            .map(|index| {
                (
                    row_id(0, start_offset + index),
                    sample_row(&format!("row {index}")),
                )
            })
            .collect();
        scrollback.apply_page_for_test(Page {
            wraps: Vec::new(),
            rows,
        });
        scrollback
    }

    /// [`seeded_from`] starting well clear of offset `0` - the common case, where there is
    /// real history behind what is held. The tests that care about the true start of an
    /// epoch's history build that directly with `seeded_from(0, ...)` instead.
    fn seeded(count: u64) -> Scrollback {
        seeded_from(1000, count)
    }

    fn live_rows(count: u16) -> Vec<Row> {
        (0..count)
            .map(|index| sample_row(&format!("live {index}")))
            .collect()
    }

    impl Scrollback {
        /// Test-only shim: seeds rows with `in_flight` already set to the request this
        /// page would be answering, so `apply_page`'s own "nothing in flight" guard does
        /// not discard it - the production call site always goes through `begin_fetch`
        /// first; these fixtures just need the rows in the map with no real request to
        /// drive first.
        #[cfg(test)]
        fn apply_page_for_test(&mut self, page: Page) {
            if let Some((first, _)) = page.rows.first() {
                // The count matches the page's own row count exactly, so `target_end`
                // lands right at the last row - no spurious continuation left behind for
                // a fixture that is not testing that mechanism.
                let count = u16::try_from(page.rows.len()).unwrap_or(u16::MAX);
                self.begin_fetch(*first, count);
            }
            self.apply_page(page, 24);
        }
    }

    #[test]
    fn reset_returns_a_moved_anchor_to_live_and_keeps_the_held_rows() {
        let mut scrollback = seeded(5);
        scrollback.scroll_by(3, row_id(0, 1005), row_id(0, 0));
        assert!(scrollback.is_scrolled(row_id(0, 1005), 24));

        scrollback.reset();

        assert!(
            !scrollback.is_scrolled(row_id(0, 1005), 24),
            "R3: a key or a paste returns to the live screen"
        );
        assert_eq!(
            scrollback.row(row_id(0, 1000)),
            Some(&sample_row("row 0")),
            "reset keeps whatever was already held - only an epoch change drops it"
        );
    }

    const TOP: u64 = 9000;

    /// Asks for what the view needs in a pane with [`TOP`] rows of history, and answers it whole.
    /// Returns the first row asked for.
    fn land(scrollback: &mut Scrollback) -> u64 {
        let (first, count) = scrollback
            .fetch_decision(row_id(0, TOP), row_id(0, 0), 24)
            .expect("a request");
        scrollback.begin_fetch(first, count);
        scrollback.apply_page(page_of(first.offset, count), 24);
        first.offset
    }

    fn page_of(first: u64, count: u16) -> Page {
        let rows = (first..).take(usize::from(count));
        Page {
            wraps: Vec::new(),
            rows: rows
                .map(|offset| (row_id(0, offset), sample_row(&format!("row {offset}"))))
                .collect(),
        }
    }

    fn show(scrollback: &mut Scrollback, row: u64) -> bool {
        scrollback.show(row_id(0, row), row_id(0, TOP), row_id(0, 0), 24)
    }

    fn top_drawn(scrollback: &Scrollback) -> u64 {
        scrollback.view_top(row_id(0, TOP), 24).offset
    }

    #[test]
    fn a_row_thousands_back_is_drawn_in_the_middle_after_one_answer() {
        let mut scrollback = seeded_from(TOP - 50, 50);
        scrollback.scroll_by(10, row_id(0, TOP), row_id(0, 0));
        assert!(show(&mut scrollback, 2000));
        // What was drawn stays until then.
        assert_eq!(top_drawn(&scrollback), TOP - 10);
        land(&mut scrollback);
        assert_eq!(top_drawn(&scrollback), 1988);
        let live = vec![sample_row("live"); 24];
        let drawn = scrollback.rows_to_draw(row_id(0, TOP), &live, 24);
        assert_eq!(drawn.len(), 24);
        assert_eq!(drawn[12], &sample_row("row 2000"));
        // One that is in view moves nothing, and one just past it is read on from there.
        assert!(!show(&mut scrollback, 1995));
        assert!(show(&mut scrollback, 2030));
        assert_eq!(land(&mut scrollback), 2024);
        assert_eq!(top_drawn(&scrollback), 2018);
    }

    #[test]
    fn a_jump_to_the_live_screen_and_to_the_oldest_row_stop_at_the_ends() {
        let mut scrollback = seeded_from(TOP - 50, 50);
        show(&mut scrollback, 3);
        assert_eq!(land(&mut scrollback), 0);
        assert_eq!(top_drawn(&scrollback), 0);
        assert!(show(&mut scrollback, TOP + 5));
        assert!(!scrollback.is_scrolled(row_id(0, TOP), 24));
        assert!(!show(&mut scrollback, TOP));
        // From the live screen, which stays drawn until the rows come.
        assert!(show(&mut scrollback, 5000));
        assert!(!scrollback.is_scrolled(row_id(0, TOP), 24));
        land(&mut scrollback);
        assert_eq!(top_drawn(&scrollback), 4988);
    }

    #[test]
    fn a_page_asked_for_before_a_jump_is_not_mixed_with_the_ones_after_it() {
        let mut scrollback = seeded_from(TOP - 50, 50);
        show(&mut scrollback, 5000);
        let (first, count) = scrollback
            .fetch_decision(row_id(0, TOP), row_id(0, 0), 24)
            .expect("a request");
        scrollback.begin_fetch(first, count);
        // Two more steps before it lands: one within it, and one away from it.
        assert!(show(&mut scrollback, 5020));
        assert!(show(&mut scrollback, 1000));
        scrollback.apply_page(page_of(first.offset, count), 24);
        assert_eq!(scrollback.row(first), None);
        land(&mut scrollback);
        assert_eq!(top_drawn(&scrollback), 988);
        assert_eq!(scrollback.rows.len(), 48);
    }

    #[test]
    fn a_page_that_a_jump_is_refused_is_asked_for_again() {
        let mut scrollback = seeded_from(TOP - 50, 50);
        show(&mut scrollback, 5000);
        let ask =
            |scrollback: &Scrollback| scrollback.fetch_decision(row_id(0, TOP), row_id(0, 0), 24);
        let asked = ask(&scrollback).expect("a request");
        scrollback.begin_fetch(asked.0, asked.1);
        scrollback.fail_fetch();
        assert_eq!(ask(&scrollback), Some(asked));
    }

    /// Reading from the match towards the live screen a page at a time would take a request for
    /// every fifty rows between them, and draw the match meanwhile.
    #[test]
    fn scrolling_back_after_a_jump_and_a_return_starts_from_the_live_screen() {
        let mut scrollback = seeded_from(TOP - 50, 50);
        show(&mut scrollback, 5000);
        land(&mut scrollback);
        scrollback.reset();
        scrollback.scroll_by(3, row_id(0, TOP), row_id(0, 0));
        assert!(!scrollback.is_scrolled(row_id(0, TOP), 24));
        assert_eq!(land(&mut scrollback), TOP - 48);
        assert_eq!(top_drawn(&scrollback), TOP - 3);
    }

    #[test]
    fn new_output_while_scrolled_back_leaves_the_same_row_id_at_the_top() {
        // R3: "New output arriving while the view is scrolled back does not move it" - the
        // thing that must not move is the *absolute row* at the top of the viewport, not a
        // numeric offset that could stay the same by coincidence while the row under it
        // changed (the review finding this rework exists to fix).
        let mut scrollback = seeded(5); // row 0..row 4, adjacent to top_row 1005
        scrollback.scroll_by(2, row_id(0, 1005), row_id(0, 0));
        let anchor_before = scrollback
            .anchor_row()
            .expect("scroll_by(2, ...) must have left this struct scrolled");

        // New output: top_row advances from 1005 to 1008, same epoch, oldest_row unmoved.
        scrollback.observe_screen(row_id(0, 1008), row_id(0, 0), false);

        assert_eq!(
            scrollback.anchor_row(),
            Some(anchor_before),
            "the anchor's own RowId must be exactly what it was before the new output, not \
             merely 'still scrolled by the same count'"
        );
    }

    #[test]
    fn an_epoch_change_drops_every_held_row_and_returns_to_live() {
        let mut scrollback = seeded(5);
        scrollback.scroll_by(3, row_id(0, 1005), row_id(0, 0));

        scrollback.observe_screen(row_id(1, 50), row_id(1, 10), false);

        assert!(
            !scrollback.is_scrolled(row_id(1, 50), 24),
            "an epoch change returns the view to the live screen"
        );
        assert_eq!(
            scrollback.row(row_id(0, 1000)),
            None,
            "every row from the retired epoch must be dropped - none of them can be \
             trusted to still sit where their own RowId says"
        );
    }

    #[test]
    fn an_epoch_change_mid_request_discards_the_stale_reply_rather_than_applying_it() {
        let mut scrollback = seeded(5);
        scrollback.scroll_by(5, row_id(0, 1005), row_id(0, 0)); // lands exactly on the held edge (1000)
        let (first, max_rows) = scrollback
            .fetch_decision(row_id(0, 1005), row_id(0, 0), 24)
            .expect("at the held edge, more should be requested");
        scrollback.begin_fetch(first, max_rows);

        // The epoch changes while that request is still outstanding (a resize, say) -
        // `observe_screen` leaves `in_flight` set (module doc), so the stale reply can
        // still be recognised when it arrives.
        scrollback.observe_screen(row_id(1, 50), row_id(1, 10), false);

        // The old epoch's own reply lands late, naming rows under the retired epoch.
        scrollback.apply_page(
            Page {
                wraps: Vec::new(),
                rows: vec![(
                    RowId {
                        epoch: first.epoch,
                        offset: first.offset,
                    },
                    sample_row("stale"),
                )],
            },
            24,
        );

        assert_eq!(
            scrollback.row(RowId {
                epoch: first.epoch,
                offset: first.offset,
            }),
            None,
            "a reply from a retired epoch must never be inserted into the new epoch's map"
        );
        assert!(
            !scrollback.is_scrolled(row_id(1, 50), 24),
            "the epoch change itself already returned this to the live screen"
        );
    }

    #[test]
    fn oldest_row_advancing_past_the_anchor_moves_it_up_to_the_new_floor() {
        let mut scrollback = seeded_from(0, 10); // rows 0..9, oldest_row starts at 0
        scrollback.scroll_by(1000, row_id(0, 10), row_id(0, 0)); // clamps to the held edge (0)
        assert_eq!(scrollback.anchor_row(), Some(row_id(0, 0)));

        // The pane pruned past where the person was looking: oldest_row advances to 4,
        // same epoch, top_row unchanged.
        scrollback.observe_screen(row_id(0, 10), row_id(0, 4), false);

        assert_eq!(
            scrollback.anchor_row(),
            Some(row_id(0, 4)),
            "item 3: the anchor must move up to the oldest row still kept, not keep \
             pointing at a row that no longer exists"
        );
    }

    #[test]
    fn scroll_by_moves_the_anchor_in_either_direction() {
        let mut scrollback = seeded(10);

        assert!(scrollback.scroll_by(4, row_id(0, 1010), row_id(0, 0)));
        assert_eq!(scrollback.anchor_row(), Some(row_id(0, 1006)));

        assert!(scrollback.scroll_by(-1, row_id(0, 1010), row_id(0, 0)));
        assert_eq!(scrollback.anchor_row(), Some(row_id(0, 1007)));
    }

    #[test]
    fn scroll_by_snaps_to_live_rather_than_landing_exactly_on_top_row() {
        let mut scrollback = seeded(10);
        scrollback.scroll_by(2, row_id(0, 1010), row_id(0, 0));

        let changed = scrollback.scroll_by(-100, row_id(0, 1010), row_id(0, 0));

        assert!(changed);
        assert!(
            !scrollback.is_scrolled(row_id(0, 1010), 24),
            "R3: scrolling down past the bottom returns to the live screen, as its own \
             state - not a RowId that merely equals top_row"
        );
    }

    #[test]
    fn scroll_by_clamps_at_oldest_row_rather_than_going_past_it() {
        let mut scrollback = seeded_from(0, 5); // rows 0..4, oldest_row 0

        let changed = scrollback.scroll_by(1000, row_id(0, 5), row_id(0, 0));

        assert_eq!(
            scrollback.anchor_row(),
            Some(row_id(0, 0)),
            "R3: how far back the view can go is bounded by what the server keeps"
        );
        assert!(changed, "it still moved, just not as far as asked");

        let changed_again = scrollback.scroll_by(1000, row_id(0, 5), row_id(0, 0));
        assert!(
            !changed_again,
            "already at oldest_row - a second push past it must report no change"
        );
    }

    #[test]
    fn fetch_decision_is_none_while_following_the_live_screen() {
        let scrollback = Scrollback::new();

        assert_eq!(
            scrollback.fetch_decision(row_id(0, 100), row_id(0, 0), 24),
            None
        );
    }

    #[test]
    fn fetch_decision_bootstraps_from_top_row_with_nothing_held_yet() {
        // Item 5: the very first scroll-back, nothing fetched at all - the request must
        // end exactly at top_row - 1, the same shape a later backward request has once
        // something is already held.
        let mut scrollback = Scrollback::new();
        scrollback.observe_screen(row_id(0, 1000), row_id(0, 0), false);
        scrollback.scroll_by(10, row_id(0, 1000), row_id(0, 0));

        let (first, count) = scrollback
            .fetch_decision(row_id(0, 1000), row_id(0, 0), 24)
            .expect("nothing held yet is exactly the bootstrap case");

        assert_eq!(count, 48, "request_size(24) = 48");
        assert_eq!(
            first,
            row_id(0, 1000 - 48),
            "ends exactly at top_row - 1, no gap"
        );
    }

    #[test]
    fn fetch_decision_asks_forward_to_close_the_seam_once_the_view_reaches_it() {
        // Item 2's own closing half: `rows_to_draw_crops_at_a_hole_left_by_rows_scrolling_
        // off_between_request_and_reply` proves the *drawing* side stays honest about the
        // gap; this is the half that actually asks for it to be filled.
        let mut scrollback = seeded(5); // row 0..row 4 at offsets 1000..1004
        scrollback.scroll_by(2, row_id(0, 1005), row_id(0, 0)); // anchor at 1003

        // New output arrives while scrolled back: top_row advances to 1008, leaving a
        // seam gap (1005..1007) between held's own newest row (1004) and the live screen.
        scrollback.observe_screen(row_id(0, 1008), row_id(0, 0), false);

        let decision = scrollback
            .fetch_decision(row_id(0, 1008), row_id(0, 0), 24)
            .expect("the viewport (1003..1026) reaches past the seam gap (1005..1007)");

        assert_eq!(
            decision,
            (row_id(0, 1005), 3),
            "closes exactly the gap between held's own newest row and top_row - no more, \
             no less"
        );
    }

    #[test]
    fn fetch_decision_clamps_the_seam_request_to_oldest_row_rather_than_asking_below_it() {
        // The degenerate case the plain seam branch missed: held rows are never evicted
        // just because `oldest_row` advances past them (only `MAX_HELD_ROWS` does,
        // item 6), so held's own newest row can sit far below a floor that has since
        // moved on - a long way behind the pane's own real history. An unclamped seam
        // request computed from `newest + 1` would then ask for rows already gone,
        // forever (an empty reply there is the race, not exhaustion, so nothing ever
        // marks it as hopeless either), while the viewport's own actual need, right at
        // the real floor, is never reached: the backward branch only fires when there is
        // still something held *above* the floor to walk back from, which this scenario
        // has none of.
        let mut scrollback = seeded_from(960, 40); // rows 960..999, far behind the floor below
        scrollback.scroll_by(40, row_id(0, 1000), row_id(0, 0)); // anchor at 960, held's own edge

        // The pane prunes heavily while scrolled back: oldest_row jumps to 4000, top_row
        // to 5000 - held's own newest row (999) is now far below the real floor.
        scrollback.observe_screen(row_id(0, 5000), row_id(0, 4000), false);
        assert_eq!(
            scrollback.anchor_row(),
            Some(row_id(0, 4000)),
            "control: the anchor itself was already pruned forward to the new floor"
        );

        let decision = scrollback
            .fetch_decision(row_id(0, 5000), row_id(0, 4000), 24)
            .expect("the viewport, now at the real floor, still needs rows");

        assert_eq!(
            decision,
            (row_id(0, 4000), 48),
            "asks for what the viewport actually needs, at the real floor - never a row \
             already behind it"
        );
    }

    /// Asks for whatever is due until nothing is, with no row to be had, as when another
    /// client's resize has moved an ended pane to an epoch this window never hears of.
    fn requests_when_every_reply_is_empty(scrollback: &mut Scrollback, top_row: RowId) -> usize {
        for asked in 0..10 {
            let Some((first, count)) = scrollback.fetch_decision(top_row, row_id(0, 0), 24) else {
                return asked;
            };
            scrollback.begin_fetch(first, count);
            scrollback.apply_page(
                Page {
                    wraps: Vec::new(),
                    rows: Vec::new(),
                },
                24,
            );
        }
        panic!("the same rows are asked for again and again");
    }

    #[test]
    fn a_seam_answered_empty_is_not_asked_for_again() {
        let top_row = row_id(0, 1100);
        // Rows 960..999, then a gap up to the live screen.
        let mut scrollback = seeded_from(960, 40);
        scrollback.observe_screen(top_row, row_id(0, 0), false);
        scrollback.scroll_by(110, top_row, row_id(0, 0));
        assert_eq!(
            requests_when_every_reply_is_empty(&mut scrollback, top_row),
            1
        );
    }

    /// Only one empty answer is remembered, so the two edges must not take turns.
    #[test]
    fn a_view_reaching_both_edges_of_the_held_rows_stops_asking_too() {
        let top_row = row_id(0, 1100);
        let mut scrollback = seeded_from(990, 10);
        scrollback.observe_screen(top_row, row_id(0, 0), false);
        scrollback.scroll_by(110, top_row, row_id(0, 0));
        assert_eq!(
            requests_when_every_reply_is_empty(&mut scrollback, top_row),
            1
        );
    }

    /// The server answers empty while a program has the alternate screen, which can be before
    /// this window hears of it.
    #[test]
    fn a_seam_answered_empty_is_asked_for_again_after_the_alternate_screen() {
        let top_row = row_id(0, 1100);
        let mut scrollback = seeded_from(960, 40);
        scrollback.observe_screen(top_row, row_id(0, 0), false);
        scrollback.scroll_by(110, top_row, row_id(0, 0));
        requests_when_every_reply_is_empty(&mut scrollback, top_row);
        scrollback.observe_screen(top_row, row_id(0, 0), true);
        scrollback.observe_screen(top_row, row_id(0, 0), false);
        scrollback.scroll_by(110, top_row, row_id(0, 0));
        let seam = row_id(0, 1000);
        assert_eq!(
            scrollback.fetch_decision(top_row, row_id(0, 0), 24),
            Some((seam, 48))
        );
    }

    #[test]
    fn fetch_decision_is_none_while_far_from_the_held_edge() {
        let mut scrollback = seeded(500);
        scrollback.scroll_by(10, row_id(0, 1500), row_id(0, 0));

        assert_eq!(
            scrollback.fetch_decision(row_id(0, 1500), row_id(0, 0), 24),
            None,
            "anchor (1490) is nowhere near the held edge (1000) yet"
        );
    }

    #[test]
    fn fetch_decision_asks_backward_from_the_oldest_held_row_once_near_the_edge() {
        let mut scrollback = seeded(50); // rows 1000..1049
        scrollback.scroll_by(50, row_id(0, 1050), row_id(0, 0)); // lands exactly on 1000

        let (first, count) = scrollback
            .fetch_decision(row_id(0, 1050), row_id(0, 0), 24)
            .expect("at the held edge, more should be requested");

        assert_eq!(
            count, 48,
            "request_size(24) = 48, plenty of room behind 1000"
        );
        assert_eq!(
            first,
            row_id(0, 1000 - 48),
            "starts exactly 48 before the oldest held row - no gap, no overlap"
        );
    }

    #[test]
    fn fetch_decision_never_fires_a_second_request_while_one_is_in_flight() {
        let mut scrollback = seeded(50);
        scrollback.scroll_by(50, row_id(0, 1050), row_id(0, 0));
        scrollback.begin_fetch(row_id(0, 952), 48);

        assert_eq!(
            scrollback.fetch_decision(row_id(0, 1050), row_id(0, 0), 24),
            None,
            "the control for this: without begin_fetch, the line above already proves a \
             request is offered (fetch_decision_asks_backward_from_the_oldest_held_row_\
             once_near_the_edge); begin_fetch alone is what suppresses it here"
        );
    }

    #[test]
    fn apply_page_clears_in_flight_so_a_further_fetch_can_be_asked_for() {
        let mut scrollback = seeded(50);
        scrollback.scroll_by(50, row_id(0, 1050), row_id(0, 0));
        let first = row_id(0, 999);
        scrollback.begin_fetch(first, 1);
        assert_eq!(
            scrollback.fetch_decision(row_id(0, 1050), row_id(0, 0), 24),
            None,
            "control: still in flight"
        );

        scrollback.apply_page(
            Page {
                wraps: Vec::new(),
                rows: vec![(first, sample_row("row 999"))],
            },
            24,
        );

        assert!(
            scrollback
                .fetch_decision(row_id(0, 1050), row_id(0, 0), 24)
                .is_some(),
            "a landed reply must clear in_flight"
        );
    }

    #[test]
    fn fail_fetch_clears_in_flight_so_a_refusal_is_retryable() {
        let mut scrollback = seeded(50);
        scrollback.scroll_by(50, row_id(0, 1050), row_id(0, 0));
        scrollback.begin_fetch(row_id(0, 952), 48);

        scrollback.fail_fetch();

        assert!(
            scrollback
                .fetch_decision(row_id(0, 1050), row_id(0, 0), 24)
                .is_some(),
            "a refusal must clear in_flight the same way a real reply does"
        );
    }

    #[test]
    fn a_short_page_then_an_empty_page_stops_asking_exactly_once_the_floor_is_reached() {
        // "short page then empty page": a short, non-empty reply must still say to keep
        // going, from exactly the row after the last one actually returned (`Scrollback::
        // continuation`, Page's own continuation protocol); a later, genuinely empty
        // reply, once oldest_row has caught up to where it asked, must stop it - the
        // sdk's own definite stopping condition, not an inference from the empty reply
        // alone.
        let mut scrollback = seeded_from(990, 10); // rows 990..999, adjacent to top_row 1000
        scrollback.observe_screen(row_id(0, 1000), row_id(0, 970), false);
        scrollback.scroll_by(1000, row_id(0, 1000), row_id(0, 970)); // clamps to oldest_row (970)

        let (first, count) = scrollback
            .fetch_decision(row_id(0, 1000), row_id(0, 970), 24)
            .expect("more should be requested, down to oldest_row");
        assert_eq!(
            (first, count),
            (row_id(0, 970), 20),
            "970..990, down to oldest_row"
        );
        scrollback.begin_fetch(first, count);

        // A short reply: only 10 of the 20 rows asked for, but non-empty - the server's
        // own byte-budget trim, simulated here (`Page`'s own doc).
        let short_reply = Page {
            wraps: Vec::new(),
            rows: (0..10)
                .map(|index| (row_id(0, 970 + index), sample_row("x")))
                .collect(),
        };
        scrollback.apply_page(short_reply, 24);
        assert_eq!(
            scrollback.row(row_id(0, 970)),
            Some(&sample_row("x")),
            "the short reply's own rows must still land"
        );

        // What is still owed, up to the original request's own target (990) - continuing
        // from exactly the last row actually returned (979) plus one, the way `Page`'s
        // own doc says to.
        let continued = scrollback
            .fetch_decision(row_id(0, 1000), row_id(0, 970), 24)
            .expect("a short reply owes its own continuation");
        assert_eq!(continued, (row_id(0, 980), 10));
        scrollback.begin_fetch(continued.0, continued.1);

        // Before this second request's reply lands, oldest_row catches up to exactly
        // where it asked (970..979, just received, have since been pruned) - a real,
        // if quick, sequence: nothing from 980 on is retained any more either.
        scrollback.observe_screen(row_id(0, 1000), row_id(0, 980), false);
        scrollback.apply_page(
            Page {
                wraps: Vec::new(),
                rows: Vec::new(),
            },
            24,
        );

        assert_eq!(
            scrollback.fetch_decision(row_id(0, 1000), row_id(0, 980), 24),
            None,
            "held's own frontier (970, still cached) is at or behind the new oldest_row \
             (980) - nothing earlier is reachable any more, and this must not be \
             repeated"
        );
    }

    #[test]
    fn oldest_row_advancing_past_a_pending_continuations_own_first_shifts_it_up_rather_than_losing_it()
     {
        // A continuation left owed by a short reply (module doc) must not simply vanish
        // the moment `oldest_row` advances past where it starts - on a busy pane, that
        // would lose the one thing it exists to remember, since nothing about the held
        // range's own minimum or maximum alone would ever reveal the gap again.
        let mut scrollback = seeded_from(990, 10); // rows 990..999, adjacent to top_row 1000
        scrollback.observe_screen(row_id(0, 1000), row_id(0, 970), false);
        scrollback.scroll_by(1000, row_id(0, 1000), row_id(0, 970));
        let (first, count) = scrollback
            .fetch_decision(row_id(0, 1000), row_id(0, 970), 24)
            .expect("more should be requested, down to oldest_row");
        scrollback.begin_fetch(first, count);
        let short_reply = Page {
            wraps: Vec::new(),
            rows: (0..10)
                .map(|index| (row_id(0, 970 + index), sample_row("x")))
                .collect(),
        };
        scrollback.apply_page(short_reply, 24);
        assert_eq!(
            scrollback.fetch_decision(row_id(0, 1000), row_id(0, 970), 24),
            Some((row_id(0, 980), 10)),
            "control: the continuation (980..989) is owed before oldest_row moves"
        );

        // The pane prunes further while the continuation is still only decided, not yet
        // in flight - oldest_row advances into the middle of what was owed.
        scrollback.observe_screen(row_id(0, 1000), row_id(0, 985), false);

        assert_eq!(
            scrollback.fetch_decision(row_id(0, 1000), row_id(0, 985), 24),
            Some((row_id(0, 985), 5)),
            "shifts up to the new floor rather than vanishing - rows 980..984 are gone, \
             but 985..989 are still owed and must still be asked for"
        );
    }

    #[test]
    fn an_empty_reply_at_or_after_oldest_row_is_remembered_so_it_is_not_repeated() {
        // Chosen so the sdk's own direct "held begins at oldest_row" stop does *not* fire
        // on its own (backward_frontier 1000 is well above oldest_row 900) - isolating
        // `last_empty` as the one thing suppressing the repeat.
        let mut scrollback = seeded(50); // rows 1000..1049
        scrollback.observe_screen(row_id(0, 1050), row_id(0, 900), false);
        scrollback.scroll_by(1000, row_id(0, 1050), row_id(0, 900));

        let (first, count) = scrollback
            .fetch_decision(row_id(0, 1050), row_id(0, 900), 24)
            .expect("control: a request is offered before any reply has come back empty");
        assert_eq!((first, count), (row_id(0, 952), 48));

        scrollback.begin_fetch(first, count);
        scrollback.apply_page(
            Page {
                wraps: Vec::new(),
                rows: Vec::new(),
            },
            24,
        );

        assert_eq!(
            scrollback.fetch_decision(row_id(0, 1050), row_id(0, 900), 24),
            None,
            "the exact same request just came back empty, at or after oldest_row - it \
             must not be repeated"
        );
    }

    #[test]
    fn an_empty_reply_behind_a_newer_oldest_row_is_not_treated_as_exhaustion() {
        // The sdk's own contract: a request's `first` can be behind the *newest* oldest_row
        // by the time its reply is judged (a race) - that must not be mistaken for having
        // reached the real floor.
        let mut scrollback = seeded(10); // rows 1000..1009
        scrollback.scroll_by(1000, row_id(0, 1010), row_id(0, 0)); // scrolls well back (the
        // exact landing spot does not matter to this test - only that something is held
        // and `first`, below, is a plausible in-flight request against it)
        let first = row_id(0, 952); // request_size(24) = 48; 1000 - 48
        scrollback.begin_fetch(first, 48);

        // Before the reply lands, oldest_row advances past `first` - the rows this
        // request wanted were pruned in the meantime.
        scrollback.observe_screen(row_id(0, 1010), row_id(0, 980), false);
        scrollback.apply_page(
            Page {
                wraps: Vec::new(),
                rows: Vec::new(),
            },
            24,
        );

        // fetch_decision must try again, from the corrected floor - not give up.
        let retried = scrollback.fetch_decision(row_id(0, 1010), row_id(0, 980), 24);
        assert!(
            retried.is_some(),
            "an empty reply behind a newer oldest_row is a race, not exhaustion - \
             fetch_decision must offer a corrected request, not stay silent"
        );
    }

    #[test]
    fn an_empty_reply_while_the_alternate_screen_is_active_is_ignored_outright() {
        let mut scrollback = seeded(10); // rows 1000..1009, top_row 1010
        scrollback.scroll_by(10, row_id(0, 1010), row_id(0, 0)); // lands exactly on 1000
        let first = row_id(0, 952); // request_size(24) = 48; 1000 - 48
        scrollback.begin_fetch(first, 48);

        // Entering the alternate screen returns the anchor to Live on its own (item 9) -
        // the reply for the request above still lands while it is active.
        scrollback.observe_screen(row_id(0, 1010), row_id(0, 0), true);
        scrollback.apply_page(
            Page {
                wraps: Vec::new(),
                rows: Vec::new(),
            },
            24,
        );

        // Back on the primary screen (the anchor stays at Live - returning from the
        // alternate screen does not restore it, the same as a key press would not), the
        // person scrolls back to exactly the same row again.
        scrollback.observe_screen(row_id(0, 1010), row_id(0, 0), false);
        scrollback.scroll_by(10, row_id(0, 1010), row_id(0, 0));

        assert_eq!(
            scrollback.fetch_decision(row_id(0, 1010), row_id(0, 0), 24),
            Some((first, 48)),
            "an empty reply caused only by the alternate screen being active must not be \
             remembered as exhaustion - the identical request must still be offered"
        );
    }

    #[test]
    fn entering_the_alternate_screen_returns_the_view_to_live_but_keeps_held_rows() {
        let mut scrollback = seeded(5);
        scrollback.scroll_by(2, row_id(0, 1005), row_id(0, 0));
        assert!(scrollback.is_scrolled(row_id(0, 1005), 24));

        scrollback.observe_screen(row_id(0, 1005), row_id(0, 0), true);

        assert!(
            !scrollback.is_scrolled(row_id(0, 1005), 24),
            "item 9: the alternate screen has no scrollback view of its own"
        );
        assert_eq!(
            scrollback.row(row_id(0, 1000)),
            Some(&sample_row("row 0")),
            "an excursion with no epoch change keeps every id valid - only the anchor \
             returns, the same as a key press does"
        );
    }

    #[test]
    fn fetch_decision_is_none_while_the_alternate_screen_is_active() {
        let mut scrollback = seeded(5);
        scrollback.scroll_by(2, row_id(0, 1005), row_id(0, 0));
        scrollback.observe_screen(row_id(0, 1005), row_id(0, 0), true);

        assert_eq!(
            scrollback.fetch_decision(row_id(0, 1005), row_id(0, 0), 24),
            None,
            "observe_screen already forced this back to Live, which fetch_decision \
             already refuses to fetch for on its own"
        );
    }

    #[test]
    fn apply_page_evicts_the_oldest_rows_once_the_held_bound_is_exceeded() {
        let mut scrollback = Scrollback::new();
        scrollback.observe_screen(
            row_id(0, u64::try_from(MAX_HELD_ROWS).expect("fits") + 10),
            row_id(0, 0),
            false,
        );
        let count = u64::try_from(MAX_HELD_ROWS).expect("MAX_HELD_ROWS fits a u64") + 10;
        let rows = (0..count)
            .map(|offset| (row_id(0, offset), sample_row("x")))
            .collect();

        scrollback.apply_page_for_test(Page {
            wraps: Vec::new(),
            rows,
        });

        assert_eq!(
            scrollback.row(row_id(0, 0)),
            None,
            "the oldest rows must have been evicted to stay at the bound"
        );
        assert!(
            scrollback.row(row_id(0, count - 1)).is_some(),
            "the newest row, right up against the live screen, must never be evicted"
        );
    }

    #[test]
    fn eviction_never_touches_a_row_in_or_next_to_the_current_viewport() {
        // The reviewer's own bug, reproduced and then proven fixed: seed to the bound with
        // the viewport anchored right at the oldest held row (scrolling further back is
        // exactly what is about to happen), then land a further-back page contiguous with
        // it - the old "oldest end only" eviction rule would have evicted exactly those
        // just-fetched rows straight back out, making a sustained backward scroll unable
        // to progress at all. Both the newly fetched rows and the rows still in view must
        // survive; it is the far, unused end (up against the live screen, nowhere near the
        // anchor) that must give way instead.
        let total = u64::try_from(MAX_HELD_ROWS).expect("fits"); // 4096
        let mut scrollback = Scrollback::new();
        scrollback.observe_screen(row_id(0, total + 1000), row_id(0, 0), false); // top_row 5096
        let initial_rows = (0..total)
            .map(|offset| (row_id(0, offset + 1000), sample_row("x"))) // offsets 1000..5095
            .collect();
        scrollback.apply_page_for_test(Page {
            wraps: Vec::new(),
            rows: initial_rows,
        });

        // Scroll all the way back to the oldest held row (1000) - the edge a further
        // backward fetch would be answering.
        scrollback.scroll_by(4096, row_id(0, total + 1000), row_id(0, 0));
        let anchor = scrollback.anchor_row().expect("just scrolled");
        assert_eq!(
            anchor,
            row_id(0, 1000),
            "control: anchored right at the held edge"
        );

        // The further-back page this exact position would trigger: contiguous, landing
        // immediately below what was already held.
        let more_rows = (900..1000)
            .map(|offset| (row_id(0, offset), sample_row("y")))
            .collect();
        scrollback.begin_fetch(row_id(0, 900), 100);
        scrollback.apply_page(
            Page {
                wraps: Vec::new(),
                rows: more_rows,
            },
            24,
        );

        for offset in 900..1024 {
            assert!(
                scrollback.row(row_id(0, offset)).is_some(),
                "row at offset {offset} is the newly fetched batch or the current \
                 viewport - it must never be evicted"
            );
        }
        assert_eq!(
            scrollback.row(row_id(0, 5095)),
            None,
            "the far end, up against the live screen and nowhere near the anchor, is what \
             must give way instead"
        );
    }

    #[test]
    fn held_rows_pulled_back_into_the_live_screen_are_dropped_not_kept_stale() {
        let mut scrollback = seeded(5); // row 0..row 4 at offsets 1000..1004

        // The pane is made taller: two rows of history are live again, same epoch.
        scrollback.observe_screen(row_id(0, 1003), row_id(0, 0), false);
        // The program may write on them there, then output pushes them back into history.
        scrollback.observe_screen(row_id(0, 1005), row_id(0, 0), false);

        assert_eq!(
            scrollback.row(row_id(0, 1002)),
            Some(&sample_row("row 2")),
            "a row that stayed in history is still what was fetched"
        );
        assert_eq!(scrollback.row(row_id(0, 1003)), None);
        assert_eq!(scrollback.row(row_id(0, 1004)), None);
    }

    #[test]
    fn an_anchor_pulled_into_the_live_screen_follows_it_from_then_on() {
        let mut scrollback = seeded(5); // the live screen starts at 1005
        scrollback.scroll_by(2, row_id(0, 1005), row_id(0, 0));
        assert_eq!(scrollback.anchor_row(), Some(row_id(0, 1003)));

        // The pane is made taller, and the row the view started at is live again.
        scrollback.observe_screen(row_id(0, 1003), row_id(0, 0), false);
        assert_eq!(scrollback.anchor_row(), None);
        // Later output must not take the view back to it.
        scrollback.observe_screen(row_id(0, 1010), row_id(0, 0), false);
        assert_eq!(scrollback.anchor_row(), None);
        assert!(!scrollback.is_scrolled(row_id(0, 1010), 24));
    }

    #[test]
    fn an_anchor_still_above_a_taller_live_screen_stays_where_it_is() {
        let mut scrollback = seeded(5);
        scrollback.scroll_by(4, row_id(0, 1005), row_id(0, 0));
        scrollback.observe_screen(row_id(0, 1003), row_id(0, 0), false);
        assert_eq!(scrollback.anchor_row(), Some(row_id(0, 1001)));
    }

    #[test]
    fn rows_to_draw_while_following_live_is_exactly_the_live_rows_unchanged() {
        let scrollback = seeded(5);
        let live = live_rows(24);

        let drawn = scrollback.rows_to_draw(row_id(0, 1005), &live, 24);

        assert_eq!(
            drawn,
            live.iter().collect::<Vec<_>>(),
            "R3: the live screen's own rows, in place, while following it"
        );
    }

    #[test]
    fn view_top_is_top_row_while_live_and_the_drawn_row_once_scrolled() {
        let mut scrollback = seeded(5); // row 0..row 4 at offsets 1000..1004
        let top_row = row_id(0, 1005);
        assert_eq!(scrollback.view_top(top_row, 24), top_row);

        scrollback.scroll_by(2, top_row, row_id(0, 0));
        assert_eq!(scrollback.view_top(top_row, 24), row_id(0, 1003));
        assert_eq!(
            scrollback.view_top(row_id(1, 1005), 24),
            row_id(1, 1005),
            "an anchor from another epoch names nothing on this screen"
        );
    }

    #[test]
    fn row_at_reads_held_rows_below_top_row_and_live_rows_from_it_on() {
        let scrollback = seeded(5); // row 0..row 4 at offsets 1000..1004
        let live = live_rows(3);
        let row_at = |id| scrollback.row_at(id, row_id(0, 1005), &live);

        assert_eq!(row_at(row_id(0, 1004)), Some(&sample_row("row 4")));
        assert_eq!(row_at(row_id(0, 1005)), Some(&live[0]));
        assert_eq!(row_at(row_id(0, 1007)), Some(&live[2]));
    }

    #[test]
    fn row_at_is_none_for_a_hole_past_the_grid_and_in_another_epoch() {
        let scrollback = seeded(5); // row 0..row 4 at offsets 1000..1004
        let live = live_rows(3);
        let row_at = |id| scrollback.row_at(id, row_id(0, 1005), &live);

        assert_eq!(row_at(row_id(0, 999)), None, "never fetched");
        assert_eq!(row_at(row_id(0, 1008)), None, "past the end of the grid");
        assert_eq!(row_at(row_id(1, 1005)), None, "another epoch");
        assert_eq!(
            scrollback.row_at(row_id(0, 1004), row_id(1, 1005), &live),
            None,
            "a held row from an epoch the screen has left"
        );
    }

    #[test]
    fn rows_to_draw_refuses_to_join_across_a_mismatched_epoch() {
        // Defensive (this method's own doc): not reachable through this struct's normal
        // call sites, since `observe_screen` always keeps the anchor and `top_row` in the
        // same epoch before either is read. Exercised directly anyway, since nothing else
        // in this struct's own public surface would catch a regression in that call order.
        let mut scrollback = seeded(5); // anchor ends up in epoch 0
        scrollback.scroll_by(2, row_id(0, 1005), row_id(0, 0));
        let live = live_rows(24);

        // `top_row`'s own epoch (1) disagrees with the anchor's (0).
        let drawn = scrollback.rows_to_draw(row_id(1, 1005), &live, 24);

        assert_eq!(
            drawn,
            live.iter().collect::<Vec<_>>(),
            "a mismatched epoch must draw the live screen, never join a stale epoch's own \
             ids against a fresh top_row"
        );
    }

    #[test]
    fn rows_to_draw_joins_held_and_live_by_identity_not_by_count() {
        let mut scrollback = seeded(5); // row 0..row 4 at offsets 1000..1004
        scrollback.scroll_by(2, row_id(0, 1005), row_id(0, 0)); // anchor at 1003
        let live = live_rows(24); // live[0] is top_row (1005)

        let drawn = scrollback.rows_to_draw(row_id(0, 1005), &live, 24);

        assert_eq!(
            drawn.len(),
            24,
            "still a full screen's worth, cropped the same as live"
        );
        assert_eq!(drawn[0], &sample_row("row 3"), "anchor itself, offset 1003");
        assert_eq!(
            drawn[1],
            &sample_row("row 4"),
            "offset 1004, held's own newest row"
        );
        assert_eq!(
            drawn[2], &live[0],
            "offset 1005 is top_row - read straight out of live, not held"
        );
        assert_eq!(drawn[23], &live[21]);
    }

    #[test]
    fn rows_to_draw_crops_at_a_hole_left_by_rows_scrolling_off_between_request_and_reply() {
        // The review finding this rework fixes: held's own newest row can fall behind
        // top_row if new output arrives while a request is outstanding, leaving a gap the
        // old, positional splice would have papered over with the wrong content.
        let mut scrollback = seeded(5); // row 0..row 4 at offsets 1000..1004
        scrollback.scroll_by(2, row_id(0, 1005), row_id(0, 0)); // anchor at 1003

        // New output arrives: top_row advances to 1008 (offsets 1005..1007 have scrolled
        // off the live screen, but were never held - the seam gap).
        scrollback.observe_screen(row_id(0, 1008), row_id(0, 0), false);
        let live = live_rows(24); // live[0] is now top_row (1008)

        let drawn = scrollback.rows_to_draw(row_id(0, 1008), &live, 24);

        assert_eq!(
            drawn,
            vec![&sample_row("row 3"), &sample_row("row 4")],
            "crops right at the hole (offsets 1005..1007) rather than drawing the wrong \
             content or skipping straight to live"
        );
    }

    #[test]
    fn rows_to_draw_crops_rather_than_pads_once_both_held_and_live_run_out() {
        let mut scrollback = seeded(3);
        scrollback.scroll_by(3, row_id(0, 1003), row_id(0, 0)); // the held edge
        let live = live_rows(5);

        let drawn = scrollback.rows_to_draw(row_id(0, 1003), &live, 24);

        assert_eq!(
            drawn,
            vec![
                &sample_row("row 0"),
                &sample_row("row 1"),
                &sample_row("row 2"),
                &live[0],
                &live[1],
                &live[2],
                &live[3],
                &live[4],
            ],
            "exactly the 3 held rows plus all 5 live rows - 8 total, never padded to 24"
        );
    }

    // --- Round 2: the drawn/wanted split, re-driven fetching, and the no-progress guard,
    // --- the second review round's own Important finding and nit --------------------------

    #[test]
    fn drawn_anchor_prefers_the_live_screen_over_a_short_orphan_run() {
        // A candidate can exist without being worth preferring: an isolated two-row
        // island, with a hole between it and the live screen, is a worse frame than the
        // live screen's own full view - this is what `Scrollback::candidate_run_len`
        // exists to catch (a scratch edit that skips this check would instead draw the
        // two-row island, the negative control posted for this test's own mechanism).
        let mut scrollback = Scrollback::new();
        scrollback.observe_screen(row_id(0, 1000), row_id(0, 0), false);
        scrollback.begin_fetch(row_id(0, 500), 2);
        scrollback.apply_page(
            Page {
                wraps: Vec::new(),
                rows: vec![
                    (row_id(0, 500), sample_row("island 0")),
                    (row_id(0, 501), sample_row("island 1")),
                ],
            },
            24,
        );
        scrollback.scroll_by(600, row_id(0, 1000), row_id(0, 0)); // wanted = 400, below the island
        assert_eq!(scrollback.anchor_row(), Some(row_id(0, 400)));

        let live = live_rows(24);
        let drawn = scrollback.rows_to_draw(row_id(0, 1000), &live, 24);

        assert_eq!(
            drawn,
            live.iter().collect::<Vec<_>>(),
            "a two-row orphan, with a hole before reaching the live screen, must not be \
             preferred over the live screen's own full view"
        );
        assert!(
            !scrollback.is_scrolled(row_id(0, 1000), 24),
            "what is actually drawn is the live screen"
        );
    }

    #[test]
    fn a_fresh_scrollback_with_nothing_held_draws_live_and_still_owes_a_request() {
        // The Important finding itself: the very first scroll of a session must not draw
        // an empty Vec while the fetch it needs is still in flight.
        let mut scrollback = Scrollback::new();
        scrollback.observe_screen(row_id(0, 1000), row_id(0, 0), false);
        scrollback.scroll_by(5, row_id(0, 1000), row_id(0, 0)); // wanted = 995, nothing held
        assert_eq!(
            scrollback.anchor_row(),
            Some(row_id(0, 995)),
            "control: scrolled"
        );
        let live = live_rows(24);

        let drawn = scrollback.rows_to_draw(row_id(0, 1000), &live, 24);
        assert_eq!(
            drawn,
            live.iter().collect::<Vec<_>>(),
            "the live screen, never an empty Vec, while the wanted row is not yet drawable"
        );
        assert!(
            !scrollback.is_scrolled(row_id(0, 1000), 24),
            "what is actually drawn is the live screen, so the cursor belongs on it"
        );

        assert!(
            scrollback
                .fetch_decision(row_id(0, 1000), row_id(0, 0), 24)
                .is_some(),
            "a request to fill the wanted row is still owed"
        );
    }

    #[test]
    fn applying_the_owed_reply_moves_the_drawn_view_to_the_wanted_anchor_with_no_further_scroll() {
        let mut scrollback = Scrollback::new();
        scrollback.observe_screen(row_id(0, 1000), row_id(0, 0), false);
        scrollback.scroll_by(5, row_id(0, 1000), row_id(0, 0)); // wanted = 995
        let wanted = scrollback.anchor_row().expect("scrolled");
        let (first, count) = scrollback
            .fetch_decision(row_id(0, 1000), row_id(0, 0), 24)
            .expect("a request is owed");
        scrollback.begin_fetch(first, count);

        let reply = Page {
            wraps: Vec::new(),
            rows: (0..u64::from(count))
                .map(|index| {
                    (
                        row_id(0, first.offset + index),
                        sample_row(&format!("fetched {index}")),
                    )
                })
                .collect(),
        };
        scrollback.apply_page(reply, 24);

        assert_eq!(
            scrollback.anchor_row(),
            Some(wanted),
            "no further scroll happened - the wanted row itself is unchanged"
        );
        let live = live_rows(24);
        let drawn = scrollback.rows_to_draw(row_id(0, 1000), &live, 24);
        let wanted_index = wanted.offset - first.offset;
        assert_eq!(
            drawn[0],
            &sample_row(&format!("fetched {wanted_index}")),
            "the drawn view moved to exactly the wanted row, not merely to somewhere drawable"
        );
    }

    #[test]
    fn a_fast_gesture_far_past_one_page_stays_non_empty_until_the_wanted_anchor_is_drawable() {
        // The review's own "momentum gesture" scenario: the anchor moves far in one jump
        // (as a fast gesture's own many wheel ticks would, faster than any one round trip),
        // then fetching is driven in a loop the way `window.rs`'s own `drive_fetch` now is
        // after every event - never only after a further scroll - checking at every single
        // step that the drawn view is never empty.
        let mut scrollback = Scrollback::new();
        scrollback.observe_screen(row_id(0, 600), row_id(0, 0), false);
        scrollback.scroll_by(500, row_id(0, 600), row_id(0, 0)); // wanted = 100, far back
        assert_eq!(scrollback.anchor_row(), Some(row_id(0, 100)));
        let live = live_rows(24);

        for step in 0..20 {
            let drawn = scrollback.rows_to_draw(row_id(0, 600), &live, 24);
            assert!(
                !drawn.is_empty(),
                "step {step}: the view must never be empty"
            );

            let Some((first, count)) = scrollback.fetch_decision(row_id(0, 600), row_id(0, 0), 24)
            else {
                break;
            };
            scrollback.begin_fetch(first, count);
            let reply = Page {
                wraps: Vec::new(),
                rows: (0..u64::from(count))
                    .map(|index| {
                        let offset = first.offset + index;
                        (row_id(0, offset), sample_row(&format!("fetched {offset}")))
                    })
                    .collect(),
            };
            scrollback.apply_page(reply, 24);
        }

        assert_eq!(
            scrollback.fetch_decision(row_id(0, 600), row_id(0, 0), 24),
            None,
            "fully caught up - nothing further to fetch"
        );
        let drawn = scrollback.rows_to_draw(row_id(0, 600), &live, 24);
        assert_eq!(
            drawn[0],
            &sample_row("fetched 100"),
            "the drawn view caught up to exactly the wanted row, with no further scroll input"
        );
    }

    #[test]
    fn a_short_replys_own_gap_is_filled_by_the_next_request_with_no_further_scroll_and_the_drawn_view_catches_up()
     {
        let mut scrollback = seeded_from(990, 10); // rows 990..999, adjacent to top_row 1000
        scrollback.observe_screen(row_id(0, 1000), row_id(0, 900), false);
        scrollback.scroll_by(25, row_id(0, 1000), row_id(0, 900)); // wanted = 975
        assert_eq!(scrollback.anchor_row(), Some(row_id(0, 975)));

        let (first, count) = scrollback
            .fetch_decision(row_id(0, 1000), row_id(0, 900), 24)
            .expect("more is owed, down toward oldest_row");
        assert_eq!((first, count), (row_id(0, 942), 48), "covers [942, 990)");
        scrollback.begin_fetch(first, count);

        // Short reply: only 20 of the 48 asked for (942..961) - short of the wanted row
        // (975), leaving a gap (962..989) strictly between this reply and the row 990
        // already held.
        let short_reply = Page {
            wraps: Vec::new(),
            rows: (0..20)
                .map(|index| {
                    (
                        row_id(0, 942 + index),
                        sample_row(&format!("short {index}")),
                    )
                })
                .collect(),
        };
        scrollback.apply_page(short_reply, 24);
        assert_eq!(
            scrollback.anchor_row(),
            Some(row_id(0, 975)),
            "control: no scroll has happened - the wanted row is unchanged"
        );

        // Before the gap is filled: the wanted row (975) is not held, but the view is
        // still not blank - it shows the nearest drawable position, the already-seeded
        // block starting at 990 (a full screenful, live picking up seamlessly from 1000).
        let live = live_rows(24);
        let drawn_before = scrollback.rows_to_draw(row_id(0, 1000), &live, 24);
        assert_eq!(
            drawn_before[0],
            &sample_row("row 0"),
            "draws from row 990 (seeded_from's own index 0), the nearest drawable position"
        );

        // The next request, with no further scroll, fills exactly the remaining gap.
        let continuation = scrollback
            .fetch_decision(row_id(0, 1000), row_id(0, 900), 24)
            .expect("the short reply's own gap is still owed");
        assert_eq!(
            continuation,
            (row_id(0, 962), 28),
            "962..989, exactly the gap"
        );
        scrollback.begin_fetch(continuation.0, continuation.1);
        let fill = Page {
            wraps: Vec::new(),
            rows: (0..28)
                .map(|index| (row_id(0, 962 + index), sample_row(&format!("fill {index}"))))
                .collect(),
        };
        scrollback.apply_page(fill, 24);

        let drawn_after = scrollback.rows_to_draw(row_id(0, 1000), &live, 24);
        assert_eq!(
            drawn_after[0],
            &sample_row("fill 13"), // 975 - 962
            "the drawn view caught up to exactly the wanted row, with no further scroll input"
        );
    }

    #[test]
    fn apply_page_with_a_non_empty_reply_that_adds_nothing_new_is_not_asked_for_again() {
        // Item 4's own guard: a reply that is not empty but inserts nothing new (every row
        // it carried was already held) must not be reissued identically forever.
        let mut scrollback = seeded(50); // rows 1000..1049
        scrollback.scroll_by(50, row_id(0, 1050), row_id(0, 0)); // anchor at 1000
        let (first, count) = scrollback
            .fetch_decision(row_id(0, 1050), row_id(0, 0), 24)
            .expect("more should be requested");
        scrollback.begin_fetch(first, count);

        // A reply entirely of rows this struct already held - nothing new.
        let stale_reply = Page {
            wraps: Vec::new(),
            rows: vec![(row_id(0, 1000), sample_row("row 0"))],
        };
        scrollback.apply_page(stale_reply, 24);

        assert_eq!(
            scrollback.fetch_decision(row_id(0, 1050), row_id(0, 0), 24),
            None,
            "a reply that made no progress must not be asked for again identically"
        );
    }

    #[test]
    fn property_rows_to_draw_is_never_empty_contiguous_and_one_request_outstanding() {
        // Deterministic pseudo-random sequence (xorshift32, fixed seed - no external crate
        // dependency) of scroll/output/prune/epoch/issue/resolve events, checking three
        // invariants after every single step: the drawn view is never empty while the live
        // screen has rows (it always does here - `live_rows_at` is never empty), the rows
        // it returns are contiguous by their own absolute identity (content-encoded as the
        // offset itself, so this is checked directly rather than assumed), and
        // `fetch_decision` never offers a second request while one is already outstanding
        // - "issue" and "resolve" are separate events, so a request can stay outstanding
        // across several unrelated events before its reply lands, the same way a real
        // round trip does.
        fn offset_row(offset: u64) -> Row {
            sample_row(&offset.to_string())
        }
        fn live_rows_at(top_row_offset: u64, count: u16) -> Vec<Row> {
            (0..u64::from(count))
                .map(|index| offset_row(top_row_offset + index))
                .collect()
        }
        fn next(state: &mut u32) -> u32 {
            let mut x = *state;
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            *state = x;
            x
        }

        let mut rng: u32 = 0xC0FF_EE01;
        let mut scrollback = Scrollback::new();
        let mut epoch: u64 = 0;
        let mut top_row_offset: u64 = 2000;
        let mut oldest_row_offset: u64 = 0;
        scrollback.observe_screen(
            row_id(epoch, top_row_offset),
            row_id(epoch, oldest_row_offset),
            false,
        );
        let mut outstanding: Option<(RowId, u16)> = None;

        for step in 0..400 {
            match next(&mut rng) % 6 {
                0 => {
                    let delta = i64::from(next(&mut rng) % 400) - 200;
                    scrollback.scroll_by(
                        delta,
                        row_id(epoch, top_row_offset),
                        row_id(epoch, oldest_row_offset),
                    );
                }
                1 => {
                    top_row_offset += u64::from(next(&mut rng) % 20);
                    scrollback.observe_screen(
                        row_id(epoch, top_row_offset),
                        row_id(epoch, oldest_row_offset),
                        false,
                    );
                }
                2 => {
                    let room = top_row_offset.saturating_sub(oldest_row_offset);
                    oldest_row_offset += u64::from(next(&mut rng) % 10).min(room);
                    scrollback.observe_screen(
                        row_id(epoch, top_row_offset),
                        row_id(epoch, oldest_row_offset),
                        false,
                    );
                }
                3 => {
                    epoch += 1;
                    top_row_offset += 1000;
                    oldest_row_offset = top_row_offset.saturating_sub(5);
                    scrollback.observe_screen(
                        row_id(epoch, top_row_offset),
                        row_id(epoch, oldest_row_offset),
                        false,
                    );
                    // `outstanding` is deliberately left as it is: `observe_screen` never
                    // clears `in_flight` on a real epoch change either (module doc) - a
                    // still-pending `outstanding` here models exactly that, and its own
                    // "stale" resolution below (case 3) already proves the discard works.
                }
                4 => {
                    let top_row = row_id(epoch, top_row_offset);
                    let oldest_row = row_id(epoch, oldest_row_offset);
                    let decision = scrollback.fetch_decision(top_row, oldest_row, 24);
                    if outstanding.is_some() {
                        assert!(
                            decision.is_none(),
                            "step {step}: offered a request while one was already outstanding"
                        );
                    } else if let Some((first, count)) = decision {
                        scrollback.begin_fetch(first, count);
                        outstanding = Some((first, count));
                    }
                }
                _ => {
                    if let Some((first, count)) = outstanding.take() {
                        match next(&mut rng) % 4 {
                            0 => {
                                let reply = Page {
                                    wraps: Vec::new(),
                                    rows: (0..u64::from(count))
                                        .map(|index| {
                                            let offset = first.offset + index;
                                            (row_id(first.epoch, offset), offset_row(offset))
                                        })
                                        .collect(),
                                };
                                scrollback.apply_page(reply, 24);
                            }
                            1 => {
                                let short_count = u64::from(count / 2).max(1);
                                let reply = Page {
                                    wraps: Vec::new(),
                                    rows: (0..short_count)
                                        .map(|index| {
                                            let offset = first.offset + index;
                                            (row_id(first.epoch, offset), offset_row(offset))
                                        })
                                        .collect(),
                                };
                                scrollback.apply_page(reply, 24);
                            }
                            2 => {
                                scrollback.apply_page(
                                    Page {
                                        wraps: Vec::new(),
                                        rows: Vec::new(),
                                    },
                                    24,
                                );
                            }
                            _ => {
                                epoch += 1;
                                top_row_offset += 500;
                                oldest_row_offset = top_row_offset.saturating_sub(5);
                                scrollback.observe_screen(
                                    row_id(epoch, top_row_offset),
                                    row_id(epoch, oldest_row_offset),
                                    false,
                                );
                                scrollback.apply_page(
                                    Page {
                                        wraps: Vec::new(),
                                        rows: vec![(first, offset_row(first.offset))],
                                    },
                                    24,
                                );
                            }
                        }
                    }
                }
            }

            let top_row = row_id(epoch, top_row_offset);
            let live = live_rows_at(top_row_offset, 24);
            let drawn = scrollback.rows_to_draw(top_row, &live, 24);
            assert!(
                !drawn.is_empty(),
                "step {step}: live always has rows, drawn must not be empty"
            );
            let mut previous: Option<u64> = None;
            for row in &drawn {
                let offset: u64 = row[0]
                    .text
                    .parse()
                    .expect("rows are content-encoded as their own absolute offset");
                if let Some(prev) = previous {
                    assert_eq!(
                        offset,
                        prev + 1,
                        "step {step}: drawn rows must be contiguous by identity"
                    );
                }
                previous = Some(offset);
            }
        }
    }
}
