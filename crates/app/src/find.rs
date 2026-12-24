//! Finding text in the current pane, and all that is decided about it without a window: what a
//! key means to the field, where a search starts, what to ask the server next, which match is
//! current, and what the count says.
//!
//! The design: `States.dc.html`, "Search in a pane", and `App.dc.html`, "Find in this pane". It
//! draws the field, "2 of 5" and one button. The other words are the spec's
//! (`a-window-to-work-in` R41).
//!
//! `window.rs` keeps the field, sends what [`Find::next_question`] asks for, and is where nothing
//! typed for it can reach a pane.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{Bounds, Keystroke, Modifiers, Pixels};
use steg_sdk::{ErrorCode, FindMatch, FindPosition, Found, MAX_FIND_TEXT, PaneId, RowId};

use crate::actions::{Action, action_for};
use crate::client::CallTag;
use crate::palette;

/// The most matches kept on each side of the place a search starts from.
const MAX_MATCHES: usize = 1000;

/// What a key means while the field is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Key {
    Text(String),
    Backspace,
    /// The next match down, or the one above.
    Step {
        is_down: bool,
    },
    Close,
    /// Another of steg's shortcuts. Copying, pasting and finding keep the field open.
    Shortcut(Action),
    /// Ends what an input method is composing, and nothing else.
    EndComposition,
    /// The input method's: it gives back text, or starts composing. The only one to pass on.
    ForInputMethod,
    /// Nothing, but it is still taken: passed on, it could come back as text.
    Nothing,
}

/// What `keystroke` means to the open field. Of what is typed it reads what the palette does.
pub(crate) fn meaning(keystroke: &Keystroke, is_held: bool, is_composing: bool) -> Key {
    if let Some(action) = action_for(keystroke) {
        return Key::Shortcut(action);
    }
    if keystroke.key == "enter" && !is_composing {
        return match keystroke.modifiers {
            modifiers if modifiers == Modifiers::none() => Key::Step { is_down: true },
            modifiers if modifiers == Modifiers::shift() => Key::Step { is_down: false },
            _ => Key::Nothing,
        };
    }
    match palette::meaning(keystroke, is_held, is_composing) {
        palette::Key::Text(text) => Key::Text(text),
        palette::Key::Backspace => Key::Backspace,
        palette::Key::Close => Key::Close,
        palette::Key::EndComposition => Key::EndComposition,
        palette::Key::ForInputMethod => Key::ForInputMethod,
        palette::Key::Up
        | palette::Key::Down
        | palette::Key::Choose
        | palette::Key::Paste
        | palette::Key::Clear
        | palette::Key::Actions
        | palette::Key::Settings
        | palette::Key::Nothing => Key::Nothing,
    }
}

/// A button beside the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Button {
    Next,
    Close,
}

/// What a pane shows and keeps at the moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct View {
    /// The oldest row it keeps.
    pub(crate) oldest: RowId,
    /// The row at the bottom of what is drawn.
    pub(crate) bottom: RowId,
    /// The top of the live screen, whatever is drawn. Rows from here on can still change.
    pub(crate) live_top: RowId,
    /// Whether a full-screen program is up, which has no scrollback to search.
    pub(crate) is_full_screen: bool,
}

impl View {
    fn keeps(self, row: RowId) -> bool {
        row.epoch == self.oldest.epoch && row.offset >= self.oldest.offset
    }
}

/// How far a search is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Reading from the place towards older rows, on from here if some have been read.
    Above(Option<FindPosition>),
    /// Reading from the newest row down to the place, on from here if some have been read.
    Below(Option<FindPosition>),
    Read,
    /// The server no longer has the place, and the update that says so is on its way.
    PlaceGone,
    Failed,
    /// The server does not know the method.
    TooOld,
    FullScreen,
}

/// A second look at the rows that may have changed since they were last searched, and at those
/// printed since. What it finds replaces what was found there before, all at once.
struct Pass {
    /// The oldest row looked at.
    from: RowId,
    /// Where to go on from, once some have been read.
    next: Option<FindPosition>,
    /// Newest first.
    found: Vec<FindMatch>,
    is_cut_newer: bool,
}

/// The time left alone after a search or a pass before the next pass, so that a busy program is
/// not read without pause. The window keeps the time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rest {
    Over,
    /// The window has not been told.
    Begun,
    Timed,
}

/// The open field, and the search for what is typed in it.
pub(crate) struct Find {
    typed: String,
    /// The pane it is in: `None` while the one it is for is on its way.
    pane: Option<PaneId>,
    /// What was last heard of that pane.
    view: Option<View>,
    /// The row at the bottom of the view as the field took the pane. Every search starts there.
    place: Option<RowId>,
    is_full_screen: bool,
    stage: Stage,
    /// The matches at or above the place, and those below it, both newest first.
    above: Vec<FindMatch>,
    below: Vec<FindMatch>,
    /// Whether some were left out that are older, or newer, than all of those kept.
    is_cut_older: bool,
    is_cut_newer: bool,
    current: Option<FindMatch>,
    /// Whether this text has already moved the view to a match. Only a person moves it again.
    has_gone_to_match: bool,
    /// Whether output has already pushed out a place this text was being searched from.
    has_lost_place: bool,
    /// The top of the live screen as it was last searched, or the oldest row that has been its top
    /// since.
    searched_top: Option<RowId>,
    /// Whether the screen has changed since it was last searched.
    has_changed: bool,
    pass: Option<Pass>,
    rest: Rest,
    /// The call this search waits on. One sent for an earlier search is not it.
    awaited: Option<CallTag>,
    /// Where the text was last drawn.
    pub(crate) drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Find {
    pub(crate) fn new() -> Self {
        Self {
            typed: String::new(),
            pane: None,
            view: None,
            place: None,
            is_full_screen: false,
            stage: Stage::Above(None),
            above: Vec::new(),
            below: Vec::new(),
            is_cut_older: false,
            is_cut_newer: false,
            current: None,
            has_gone_to_match: false,
            has_lost_place: false,
            searched_top: None,
            has_changed: false,
            pass: None,
            rest: Rest::Over,
            awaited: None,
            drawn: Rc::default(),
        }
    }

    pub(crate) fn typed(&self) -> &str {
        &self.typed
    }

    pub(crate) fn pane(&self) -> Option<PaneId> {
        self.pane
    }

    /// Adds `text` at the end of what is typed, without anything in it that is not to be seen,
    /// and as much of it as the server takes.
    pub(crate) fn insert(&mut self, text: &str) {
        let room = MAX_FIND_TEXT.saturating_sub(self.typed.chars().count());
        let length = self.typed.len();
        let seen = text.chars().filter(|c| !c.is_control()).take(room);
        self.typed.extend(seen);
        if self.typed.len() != length {
            self.start();
        }
    }

    /// Adds the first line of `text`.
    pub(crate) fn paste(&mut self, text: &str) {
        self.insert(text.lines().next().unwrap_or_default());
    }

    pub(crate) fn backspace(&mut self) {
        if self.typed.pop().is_some() {
            self.start();
        }
    }

    pub(crate) fn clear(&mut self) {
        self.typed.clear();
        self.start();
    }

    /// Starts a search that is new to the person: it goes to the match it chooses.
    fn start(&mut self) {
        self.has_gone_to_match = false;
        self.has_lost_place = false;
        self.search();
    }

    /// Forgets what was found, and searches from the place, or from the bottom of the view if that
    /// is gone.
    fn search(&mut self) {
        self.above.clear();
        self.below.clear();
        self.is_cut_older = false;
        self.is_cut_newer = false;
        self.current = None;
        self.awaited = None;
        self.pass = None;
        self.has_changed = false;
        self.searched_top = self.view.map(|view| view.live_top);
        if !self.is_full_screen
            && let Some(view) = self.view
        {
            self.place = Some(
                self.place
                    .filter(|&place| view.keeps(place))
                    .unwrap_or(view.bottom),
            );
        }
        self.stage = if self.is_full_screen {
            Stage::FullScreen
        } else {
            Stage::Above(None)
        };
    }

    /// The field is in no pane: the one it is for is on its way.
    pub(crate) fn leave(&mut self) {
        if self.pane.take().is_some() {
            self.view = None;
            self.place = None;
            self.is_full_screen = false;
            self.start();
        }
    }

    /// The field is in `pane`, which it searches afresh if it was in another.
    pub(crate) fn enter(&mut self, pane: PaneId, view: View) {
        self.view = Some(view);
        if self.pane == Some(pane) {
            return;
        }
        self.pane = Some(pane);
        self.is_full_screen = view.is_full_screen;
        self.place = None;
        self.start();
    }

    /// Takes a change to the pane's screen. After a change of width everything is searched again.
    /// Otherwise what was found and is still kept stays, and what may have changed is due a pass.
    /// A place pushed out while the rows above it are read is replaced by the bottom of `view`.
    /// That happens once: under a program that prints faster than the search it would never end,
    /// so from then on the rows below are read, which are all there are.
    pub(crate) fn screen_changed(&mut self, view: View) {
        self.view = Some(view);
        if view.is_full_screen {
            if !self.is_full_screen {
                self.is_full_screen = true;
                self.place = None;
                self.start();
            }
            return;
        }
        self.is_full_screen = false;
        let is_same_epoch = self
            .place
            .is_some_and(|place| place.epoch == view.oldest.epoch);
        let is_place_kept = self.place.is_some_and(|place| view.keeps(place));
        self.has_changed = true;
        self.searched_top = Some(
            self.searched_top
                .map_or(view.live_top, |top| top.min(view.live_top)),
        );
        match self.stage {
            Stage::FullScreen => self.start(),
            Stage::Above(_) | Stage::Below(_) | Stage::Read | Stage::PlaceGone
                if !is_same_epoch =>
            {
                self.start();
            }
            Stage::Above(_) | Stage::PlaceGone if !is_place_kept => {
                let place = self.place;
                self.search();
                if self.has_lost_place {
                    self.place = place;
                    self.stage = Stage::Below(None);
                }
                self.has_lost_place = true;
            }
            Stage::PlaceGone => self.search(),
            // Every row still kept is below a place that is gone.
            Stage::Above(_) | Stage::Below(_) => self.drop_all_but(view),
            Stage::Read | Stage::Failed | Stage::TooOld => {
                if !is_place_kept {
                    self.place = Some(view.bottom);
                }
                self.drop_all_but(view);
            }
        }
    }

    /// Drops the matches no longer kept. With none left of some, they are looked for again.
    fn drop_all_but(&mut self, view: View) {
        let count = self.above.len() + self.below.len();
        let is_kept = |found: &FindMatch| view.keeps(found.start.row);
        self.above.retain(is_kept);
        self.below.retain(is_kept);
        if let Some(pass) = &mut self.pass {
            pass.found.retain(is_kept);
        }
        let left = self.above.len() + self.below.len();
        if left == count {
            return;
        }
        // Those left out were older still.
        self.is_cut_older = false;
        self.settle_current();
        if left == 0 && self.stage == Stage::Read {
            self.search_quietly();
        }
    }

    /// Searches everything again without moving the view.
    fn search_quietly(&mut self) {
        self.has_gone_to_match = true;
        self.has_lost_place = false;
        self.search();
    }

    /// Keeps the current match if it is still among those found. If not, the nearest above takes
    /// its place, else the nearest below.
    fn settle_current(&mut self) {
        let Some(current) = self.current else {
            return;
        };
        let nearest = self
            .newest_first()
            .find(|found| found.start <= current.start)
            .or(self.newest_first().last());
        self.current = nearest;
    }

    /// Whether what was found is of the screen as it was last heard of.
    pub(crate) fn is_up_to_date(&self) -> bool {
        self.typed.is_empty()
            || match self.stage {
                Stage::Read => !self.has_changed && self.pass.is_none(),
                Stage::Failed | Stage::TooOld | Stage::FullScreen => true,
                Stage::Above(_) | Stage::Below(_) | Stage::PlaceGone => false,
            }
    }

    /// Whether a rest has begun that the caller is to time, and end with [`Self::end_rest`].
    pub(crate) fn takes_rest(&mut self) -> bool {
        let has_begun = self.rest == Rest::Begun;
        if has_begun {
            self.rest = Rest::Timed;
        }
        has_begun
    }

    pub(crate) fn end_rest(&mut self) {
        self.rest = Rest::Over;
    }

    pub(crate) fn has_failed(&self) -> bool {
        self.stage == Stage::Failed
    }

    /// Where to search next, before a position: `None` while there is nothing to ask.
    pub(crate) fn next_question(&self) -> Option<Question<'_>> {
        if self.typed.is_empty() || self.awaited.is_some() || self.pane.is_none() {
            return None;
        }
        let before = match self.stage {
            Stage::Above(None) => Some(after(self.place?)),
            Stage::Above(next) | Stage::Below(next) => next,
            Stage::Read => match &self.pass {
                Some(pass) => pass.next,
                None if self.has_changed && self.rest == Rest::Over => None,
                None => return None,
            },
            Stage::PlaceGone | Stage::Failed | Stage::TooOld | Stage::FullScreen => {
                return None;
            }
        };
        Some(Question {
            text: &self.typed,
            before,
        })
    }

    pub(crate) fn asked(&mut self, tag: CallTag) {
        self.awaited = Some(tag);
        if self.stage == Stage::Read && self.pass.is_none() {
            self.begin_pass();
        }
    }

    fn begin_pass(&mut self) {
        let (Some(view), Some(top)) = (self.view, self.searched_top) else {
            return;
        };
        // A match can begin above the screen and run on into it. Each row it covers has at least
        // one of its characters.
        let rows_above = self.typed.chars().count().saturating_sub(1);
        self.pass = Some(Pass {
            from: RowId {
                offset: top.offset.saturating_sub(rows_above as u64),
                ..top
            },
            next: None,
            found: Vec::new(),
            is_cut_newer: false,
        });
        self.searched_top = Some(view.live_top);
        self.has_changed = false;
    }

    /// Takes the answer to the call `tag`, unless it was sent for something typed before. Returns
    /// a match to go to, if one is now current. A request from here is always well formed, so one
    /// refused as malformed was sent to a server without the method. `Err(None)` is an answer that
    /// cannot be read.
    pub(crate) fn answered(
        &mut self,
        tag: CallTag,
        answer: Result<Found, Option<ErrorCode>>,
    ) -> Option<FindMatch> {
        self.awaited.take_if(|awaited| *awaited == tag)?;
        let was_searching = self.stage != Stage::Read;
        match answer {
            Err(Some(ErrorCode::BadRequest)) => self.stage = Stage::TooOld,
            Err(_) => self.stage = Stage::Failed,
            Ok(Found::AlternateScreen) => {
                self.start();
                self.stage = Stage::FullScreen;
            }
            Ok(Found::Gone) => self.read_to_the_end(),
            // The width has changed, and the update that says so is on its way.
            Ok(Found::Matches { matches, next }) if self.is_of_another_epoch(&matches, next) => {
                self.search();
                self.stage = Stage::PlaceGone;
            }
            Ok(Found::Matches { mut matches, next }) => {
                // The update that pushed some out can come before the answer that has them.
                matches.retain(|found| self.view.is_none_or(|view| view.keeps(found.start.row)));
                match self.stage {
                    Stage::Above(_) => self.read_above(matches, next),
                    Stage::Below(_) => self.read_below(&matches, next),
                    Stage::Read => self.read_pass(&matches, next),
                    Stage::PlaceGone | Stage::Failed | Stage::TooOld | Stage::FullScreen => {}
                }
            }
        }
        if self.has_gone_to_match || self.stage == Stage::Read && !was_searching {
            return None;
        }
        self.has_gone_to_match = self.current.is_some();
        self.current
    }

    fn is_of_another_epoch(&self, matches: &[FindMatch], next: Option<FindPosition>) -> bool {
        let mut positions = matches.iter().map(|found| found.start).chain(next);
        positions.any(|at| Some(at.row.epoch) != self.place.map(|place| place.epoch))
    }

    /// Output has pushed out the rows still to be read, so there is nothing older. Starting again
    /// would never end under a program that prints without pause.
    fn read_to_the_end(&mut self) {
        match self.stage {
            Stage::Above(None) => self.stage = Stage::PlaceGone,
            Stage::Above(Some(_)) => self.read_above(Vec::new(), None),
            Stage::Below(_) => self.read_below(&[], None),
            Stage::Read => self.read_pass(&[], None),
            Stage::PlaceGone | Stage::Failed | Stage::TooOld | Stage::FullScreen => {}
        }
    }

    fn read_above(&mut self, matches: Vec<FindMatch>, next: Option<FindPosition>) {
        self.above.extend(matches);
        let is_full = self.above.len() > MAX_MATCHES;
        self.above.truncate(MAX_MATCHES);
        self.is_cut_older |= is_full;
        self.stage = match next {
            Some(next) if !is_full => Stage::Above(Some(next)),
            Some(_) | None => Stage::Below(None),
        };
        self.current = self.current.or(self.above.first().copied());
    }

    fn read_below(&mut self, matches: &[FindMatch], next: Option<FindPosition>) {
        let Some(place) = self.place else {
            return;
        };
        let below = matches
            .iter()
            .take_while(|found| found.start >= after(place));
        self.below.extend(below);
        self.is_cut_newer |= keep_oldest(&mut self.below, 0);
        // One stepped to can be too far from the place now.
        self.settle_current();
        self.stage = match next {
            Some(next) if next > after(place) => Stage::Below(Some(next)),
            Some(_) | None => Stage::Read,
        };
        if self.stage == Stage::Read {
            self.current = self.current.or(self.below.last().copied());
            self.rest = Rest::Begun;
        }
    }

    fn read_pass(&mut self, matches: &[FindMatch], next: Option<FindPosition>) {
        let (Some(place), Some(mut pass)) = (self.place, self.pass.take()) else {
            return;
        };
        let from = FindPosition {
            row: pass.from,
            column: 0,
        };
        let since = matches.iter().take_while(|found| found.start >= from);
        pass.found.extend(since);
        let above = count_above(&pass.found, place);
        pass.is_cut_newer |= keep_oldest(&mut pass.found, above);
        pass.next = next.filter(|next| *next > from && above <= MAX_MATCHES);
        if pass.next.is_some() {
            self.pass = Some(pass);
        } else {
            self.finish_pass(pass, from, place);
        }
    }

    /// Puts what a pass found in place of what was found in the same rows.
    fn finish_pass(&mut self, pass: Pass, from: FindPosition, place: RowId) {
        self.rest = Rest::Begun;
        let mut all = pass.found;
        // Past the newest kept there are some that were left out, so any further on are too.
        if self.is_cut_newer
            && let Some(newest) = self.newest_first().next()
        {
            all.retain(|found| found.start <= newest.start);
        }
        all.extend(self.newest_first().filter(|found| found.start < from));
        let above = count_above(&all, place);
        self.is_cut_newer |= pass.is_cut_newer | keep_oldest(&mut all, above);
        self.above = all.split_off(all.len() - above);
        self.below = all;
        self.is_cut_older |= above > MAX_MATCHES;
        self.above.truncate(MAX_MATCHES);
        self.settle_current();
        let nearest = self.above.first().or(self.below.last());
        self.current = self.current.or(nearest.copied());
        if self.current.is_none() && self.is_cut_newer {
            self.search_quietly();
        }
    }

    /// Goes to the next match down, or up, round at the ends, and returns it. After a search that
    /// failed it tries again instead.
    pub(crate) fn step(&mut self, is_down: bool) -> Option<FindMatch> {
        if self.stage == Stage::Failed {
            self.start();
            return None;
        }
        let place = self
            .newest_first()
            .position(|found| Some(found) == self.current)?;
        let count = self.above.len() + self.below.len();
        let next = if is_down {
            place.checked_sub(1).unwrap_or(count - 1)
        } else {
            (place + 1) % count
        };
        let found = self.newest_first().nth(next);
        self.current = found;
        found
    }

    fn newest_first(&self) -> impl Iterator<Item = FindMatch> {
        self.below.iter().chain(&self.above).copied()
    }

    /// What the field says of what was found: nothing while nothing is typed.
    pub(crate) fn count(&self) -> Option<String> {
        if self.typed.is_empty() {
            return None;
        }
        Some(match self.stage {
            Stage::Above(_) | Stage::Below(_) | Stage::PlaceGone => "searching".to_owned(),
            Stage::Failed => "search failed".to_owned(),
            Stage::TooOld => "needs a newer server".to_owned(),
            Stage::FullScreen => "not in full-screen programs".to_owned(),
            Stage::Read => {
                let count = self.above.len() + self.below.len();
                let place = self
                    .newest_first()
                    .position(|found| Some(found) == self.current);
                match place {
                    // From the top.
                    Some(place) => {
                        let more = if self.is_cut_older || self.is_cut_newer {
                            "+"
                        } else {
                            ""
                        };
                        format!("{} of {count}{more}", count - place)
                    }
                    None => "no matches".to_owned(),
                }
            }
        })
    }

    /// The matches with a cell in the rows from `first` to `last`, and whether each is the current
    /// one.
    pub(crate) fn shown(&self, first: RowId, last: RowId) -> Vec<(FindMatch, bool)> {
        self.newest_first()
            .filter(|found| found.end.row >= first && found.start.row <= last)
            .map(|found| (found, Some(found) == self.current))
            .collect()
    }
}

/// What to ask the server.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Question<'a> {
    pub(crate) text: &'a str,
    /// Search only what begins before this. `None` starts at the newest row.
    pub(crate) before: Option<FindPosition>,
}

/// How many of `found`, newest first, are at or above `place`.
fn count_above(found: &[FindMatch], place: RowId) -> usize {
    found.len() - found.partition_point(|found| found.start >= after(place))
}

/// Leaves out the newest of `found`, newest first, so that at most [`MAX_MATCHES`] are left
/// besides the oldest `above`. Returns whether there were any to leave out.
fn keep_oldest(found: &mut Vec<FindMatch>, above: usize) -> bool {
    let too_many = found.len().saturating_sub(above + MAX_MATCHES);
    found.drain(..too_many);
    too_many > 0
}

/// The position just after the row `place`.
fn after(place: RowId) -> FindPosition {
    FindPosition {
        row: RowId {
            offset: place.offset + 1,
            ..place
        },
        column: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPOCH: u64 = 3;

    fn row(offset: u64) -> RowId {
        RowId {
            epoch: EPOCH,
            offset,
        }
    }

    fn at(offset: u64) -> FindPosition {
        FindPosition {
            row: row(offset),
            column: 0,
        }
    }

    fn found(offset: u64) -> FindMatch {
        FindMatch {
            start: at(offset),
            end: FindPosition {
                column: 2,
                ..at(offset)
            },
        }
    }

    /// A part with a match on each of these rows, and where it goes on from.
    fn part(rows: impl IntoIterator<Item = u64>, next: Option<u64>) -> Found {
        Found::Matches {
            matches: rows.into_iter().map(found).collect(),
            next: next.map(at),
        }
    }

    fn view(oldest: u64, bottom: u64) -> View {
        View {
            oldest: row(oldest),
            bottom: row(bottom),
            live_top: row(bottom.saturating_sub(4)),
            is_full_screen: false,
        }
    }

    /// Searching for "a" in a pane whose view ends at row 100.
    fn searching() -> Find {
        let mut find = Find::new();
        find.enter(PaneId::from_raw(1), view(0, 100));
        find.insert("a");
        find
    }

    /// Sends the next question, as call `tag`, and returns where it starts.
    fn ask(find: &mut Find, tag: CallTag) -> Option<FindPosition> {
        let before = find.next_question().expect("a question").before;
        find.asked(tag);
        before
    }

    /// Asks, and answers that. Returns the row gone to.
    fn read(find: &mut Find, answer: Found) -> Option<u64> {
        ask(find, 1);
        let to = find.answered(1, Ok(answer))?;
        Some(to.start.row.offset)
    }

    fn count(find: &Find) -> String {
        find.count().expect("something typed")
    }

    fn current(find: &Find) -> Option<u64> {
        Some(find.current?.start.row.offset)
    }

    /// Everything read, with matches on `above` and `below`, newest first.
    fn read_whole(above: &[u64], below: &[u64]) -> Find {
        let mut find = searching();
        read(&mut find, part(above.iter().copied(), None));
        read(&mut find, part(below.iter().copied(), None));
        assert_eq!(find.next_question(), None);
        find
    }

    #[test]
    fn nothing_is_asked_or_said_until_something_is_typed() {
        let mut find = Find::new();
        find.enter(PaneId::from_raw(1), view(0, 100));
        assert_eq!((find.next_question(), find.count()), (None, None));
        find.insert("a");
        let question = find.next_question().expect("a question");
        assert_eq!((question.text, question.before), ("a", Some(at(101))));
        assert_eq!(count(&find), "searching");
        find.backspace();
        assert_eq!((find.next_question(), find.count()), (None, None));
    }

    #[test]
    fn the_last_match_at_or_above_the_place_is_chosen_as_soon_as_it_is_found() {
        let mut find = searching();
        assert_eq!(read(&mut find, part([], Some(60))), None);
        assert_eq!(current(&find), None);
        assert_eq!(ask(&mut find, 2), Some(at(60)));
        let to = find.answered(2, Ok(part([50, 40], Some(30))));
        assert_eq!(to, Some(found(50)));
        assert_eq!(count(&find), "searching");
        // What is found later changes nothing.
        assert_eq!(read(&mut find, part([20], None)), None);
        assert_eq!(ask(&mut find, 3), None, "from the newest row");
        assert_eq!(find.answered(3, Ok(part([180, 150], None))), None);
        assert_eq!(current(&find), Some(50));
        assert_eq!(count(&find), "3 of 5");
    }

    #[test]
    fn with_none_above_nothing_is_chosen_before_every_row_below_has_been_read() {
        let mut find = searching();
        read(&mut find, part([], None));
        assert_eq!(read(&mut find, part([300, 250], Some(200))), None);
        assert_eq!(current(&find), None);
        assert_eq!((find.step(true), find.step(false)), (None, None));
        assert_eq!(count(&find), "searching");
        // This part goes on past the place, where the first pass has been.
        assert_eq!(read(&mut find, part([150, 90], Some(80))), Some(150));
        assert_eq!(count(&find), "1 of 3");
        assert_eq!(find.next_question(), None);
    }

    #[test]
    fn stepping_goes_both_ways_and_wraps() {
        let mut find = read_whole(&[90, 40], &[200, 150]);
        let mut step = |is_down| {
            let to = find.step(is_down).expect("a match").start.row.offset;
            (to, count(&find))
        };
        assert_eq!(step(true), (150, "3 of 4".to_owned()));
        assert_eq!(step(true), (200, "4 of 4".to_owned()));
        assert_eq!(step(true), (40, "1 of 4".to_owned()));
        assert_eq!(step(false), (200, "4 of 4".to_owned()));
        assert_eq!(step(false), (150, "3 of 4".to_owned()));
        assert_eq!(step(false), (90, "2 of 4".to_owned()));
    }

    #[test]
    fn before_everything_is_read_stepping_goes_among_those_found() {
        let mut find = searching();
        read(&mut find, part([90, 80], Some(70)));
        assert_eq!(find.step(false), Some(found(80)));
        assert_eq!(find.step(false), Some(found(90)));
        assert_eq!(count(&find), "searching");
    }

    #[test]
    fn a_text_found_nowhere_says_so_once_everything_is_read() {
        let mut find = searching();
        read(&mut find, part([], None));
        assert_eq!(count(&find), "searching");
        read(&mut find, part([], None));
        assert_eq!(count(&find), "no matches");
        assert_eq!(find.step(true), None);
    }

    #[test]
    fn the_nearest_thousand_on_each_side_are_kept() {
        let mut find = Find::new();
        find.enter(PaneId::from_raw(1), view(0, 5000));
        find.insert("a");
        assert_eq!(
            read(&mut find, part((4001..=5000).rev(), Some(4001))),
            Some(5000)
        );
        // Exactly a thousand so far, so whether any is left out is not known yet.
        assert_eq!(ask(&mut find, 1), Some(at(4001)));
        find.answered(1, Ok(part([3000], Some(3000))));
        assert_eq!(ask(&mut find, 1), None, "no more is asked for above");
        // More than a thousand below: the view does not go down to any.
        assert_eq!(
            find.answered(1, Ok(part((7001..=8000).rev(), Some(7001)))),
            None
        );
        assert_eq!(read(&mut find, part((6001..=6500).rev(), None)), None);
        assert_eq!(current(&find), Some(5000));
        assert_eq!(count(&find), "1000 of 2000+");
        assert_eq!(find.step(true), Some(found(6001)));
        find.step(false);
        assert_eq!(find.step(false), Some(found(4999)));
        for _ in 0..998 {
            find.step(false);
        }
        assert_eq!(
            (current(&find), count(&find)),
            (Some(4001), "1 of 2000+".to_owned())
        );
        assert_eq!(find.step(false), Some(found(7500)));
    }

    #[test]
    fn exactly_a_thousand_with_nothing_left_out_has_no_plus() {
        let mut find = Find::new();
        find.enter(PaneId::from_raw(1), view(0, 5000));
        find.insert("a");
        read(&mut find, part((4001..=5000).rev(), Some(4001)));
        read(&mut find, part([], None));
        read(&mut find, part([], None));
        assert_eq!(count(&find), "1000 of 1000");
    }

    #[test]
    fn a_match_stepped_to_and_then_left_out_gives_way_without_a_move() {
        let mut find = Find::new();
        find.enter(PaneId::from_raw(1), view(0, 100));
        find.insert("a");
        read(&mut find, part([50], None));
        read(&mut find, part((7001..=8000).rev(), Some(7001)));
        assert_eq!(find.step(false), Some(found(8000)));
        assert_eq!(read(&mut find, part([6000], None)), None);
        assert_eq!(current(&find), Some(7999));
    }

    #[test]
    fn another_letter_chooses_again_from_the_same_place() {
        let mut find = searching();
        read(&mut find, part([20], None));
        read(&mut find, part([], None));
        // The first has scrolled the view.
        find.screen_changed(view(0, 40));
        find.insert("b");
        assert_eq!(current(&find), None);
        assert_eq!(ask(&mut find, 1), Some(at(101)));
        assert_eq!(find.answered(1, Ok(part([95], None))), Some(found(95)));
    }

    #[test]
    fn an_answer_for_an_earlier_text_is_ignored() {
        let mut find = searching();
        ask(&mut find, 1);
        find.insert("b");
        assert_eq!(find.answered(1, Ok(part([50], None))), None);
        assert_eq!(
            (current(&find), count(&find)),
            (None, "searching".to_owned())
        );
        assert!(find.next_question().is_some());
    }

    #[test]
    fn a_place_pushed_out_during_a_search_is_replaced_and_the_search_starts_again() {
        let mut find = searching();
        ask(&mut find, 1);
        find.screen_changed(view(101, 700));
        assert_eq!(find.answered(1, Ok(part([90], None))), None);
        assert_eq!(ask(&mut find, 2), Some(at(701)));
    }

    #[test]
    fn a_place_pushed_out_after_a_search_leaves_what_is_still_kept() {
        let mut find = read_whole(&[90, 40], &[200, 150]);
        find.step(true);
        find.screen_changed(view(120, 700));
        assert_eq!(find.next_question(), None);
        assert_eq!(
            (current(&find), count(&find)),
            (Some(150), "1 of 2".to_owned())
        );
        // The next text is looked for from where the view was.
        find.insert("b");
        assert_eq!(ask(&mut find, 2), Some(at(701)));
    }

    #[test]
    fn a_current_match_no_longer_kept_gives_way_to_the_oldest_that_is() {
        let mut find = read_whole(&[90, 40], &[]);
        find.step(false);
        find.screen_changed(view(41, 100));
        assert_eq!(
            (current(&find), count(&find)),
            (Some(90), "1 of 1".to_owned())
        );
        // With none left it looks again rather than saying that there is none.
        find.screen_changed(view(91, 100));
        assert_eq!(count(&find), "searching");
        assert_eq!(ask(&mut find, 1), Some(at(101)));
    }

    #[test]
    fn a_change_of_width_searches_again_from_the_bottom_of_the_view() {
        let new = |offset| RowId {
            epoch: EPOCH + 1,
            offset,
        };
        let narrower = View {
            oldest: new(0),
            bottom: new(70),
            live_top: new(66),
            is_full_screen: false,
        };
        for mut find in [searching(), read_whole(&[90], &[]), read_whole(&[], &[])] {
            find.screen_changed(narrower);
            assert_eq!(
                (current(&find), count(&find)),
                (None, "searching".to_owned())
            );
            assert_eq!(ask(&mut find, 1).map(|before| before.row), Some(new(71)));
        }
    }

    #[test]
    fn a_place_the_server_says_is_gone_waits_for_the_update_that_says_so() {
        let mut find = searching();
        ask(&mut find, 1);
        assert_eq!(find.answered(1, Ok(Found::Gone)), None);
        assert_eq!(
            (find.next_question(), count(&find)),
            (None, "searching".to_owned())
        );
        find.screen_changed(view(300, 400));
        assert_eq!(ask(&mut find, 2), Some(at(401)));
    }

    #[test]
    fn rows_pushed_out_before_they_are_read_end_the_search_and_keep_a_step() {
        let mut find = searching();
        read(&mut find, part([90, 80], Some(70)));
        assert_eq!(find.step(false), Some(found(80)));
        find.screen_changed(view(75, 100));
        assert_eq!(read(&mut find, Found::Gone), None);
        assert_eq!(ask(&mut find, 1), None, "the rows below, from the newest");
        assert_eq!(find.answered(1, Ok(part([300], Some(250)))), None);
        assert_eq!(read(&mut find, Found::Gone), None);
        assert_eq!(count(&find), "1 of 3");
        assert_eq!(current(&find), Some(80));
    }

    #[test]
    fn a_search_ends_though_every_place_it_starts_from_is_pushed_out() {
        // Told by the server before the update, and by the update before the server.
        for is_refused in [true, false] {
            let mut find = searching();
            for oldest in [300, 600] {
                ask(&mut find, 1);
                if is_refused {
                    find.answered(1, Ok(Found::Gone));
                }
                find.screen_changed(view(oldest, oldest + 10));
            }
            assert_eq!(ask(&mut find, 2), None);
            find.answered(2, Ok(part([900], Some(850))));
            find.screen_changed(view(800, 810));
            assert_eq!(ask(&mut find, 3), Some(at(850)), "it goes on");
            assert_eq!(find.answered(3, Ok(part([820], None))), Some(found(820)));
            assert_eq!(count(&find), "1 of 2");
        }
    }

    /// The screen has changed, and the rest is over.
    fn printed(find: &mut Find, view: View) {
        find.screen_changed(view);
        find.end_rest();
    }

    #[test]
    fn output_that_adds_a_match_changes_only_the_count() {
        let mut find = read_whole(&[90, 40], &[]);
        assert!(find.is_up_to_date());
        printed(&mut find, view(0, 200));
        assert!(!find.is_up_to_date());
        assert_eq!(ask(&mut find, 1), None, "from the newest row");
        assert_eq!(find.answered(1, Ok(part([180, 150], Some(140)))), None);
        assert_eq!(count(&find), "2 of 2", "together, once all are read");
        assert_eq!(ask(&mut find, 1), Some(at(140)));
        // It ends at the top of the screen as first searched, row 96.
        assert_eq!(find.answered(1, Ok(part([98, 90], Some(85)))), None);
        assert_eq!(
            (current(&find), count(&find)),
            (Some(90), "2 of 5".to_owned())
        );
        assert_eq!(find.next_question(), None);
        assert!(find.is_up_to_date());
        // The next one begins at the top of the screen as this one found it.
        printed(&mut find, view(0, 210));
        assert_eq!(read(&mut find, part([199, 196], Some(196))), None);
        assert_eq!(find.next_question(), None);
        assert_eq!(count(&find), "2 of 7");
    }

    #[test]
    fn the_first_match_to_be_printed_is_counted_and_not_gone_to() {
        let mut find = read_whole(&[], &[]);
        printed(&mut find, view(0, 200));
        assert_eq!(count(&find), "no matches");
        assert_eq!(read(&mut find, part([180, 150], None)), None);
        assert_eq!(count(&find), "1 of 2");
        assert_eq!(find.step(true), Some(found(180)));
    }

    #[test]
    fn a_current_match_overwritten_gives_way_to_the_nearest_above_else_below() {
        let mut find = read_whole(&[99, 97, 40], &[]);
        printed(&mut find, view(0, 100));
        assert_eq!(read(&mut find, part([98, 97], None)), None);
        assert_eq!(
            (current(&find), count(&find)),
            (Some(98), "3 of 3".to_owned())
        );
        printed(&mut find, view(0, 100));
        assert_eq!(read(&mut find, part([100], None)), None);
        assert_eq!(
            (current(&find), count(&find)),
            (Some(40), "1 of 2".to_owned())
        );

        let mut find = read_whole(&[97], &[]);
        printed(&mut find, view(0, 100));
        assert_eq!(read(&mut find, part([99, 98], None)), None);
        assert_eq!(
            (current(&find), count(&find)),
            (Some(98), "1 of 2".to_owned())
        );
        printed(&mut find, view(0, 100));
        assert_eq!(read(&mut find, part([], None)), None);
        assert_eq!(
            (current(&find), count(&find)),
            (None, "no matches".to_owned())
        );
    }

    #[test]
    fn a_match_that_runs_on_into_the_screen_is_looked_at_again() {
        let mut find = Find::new();
        find.enter(PaneId::from_raw(1), view(0, 100));
        find.insert("abc");
        read(&mut find, part([95, 94, 93], None));
        read(&mut find, part([], None));
        printed(&mut find, view(0, 100));
        // Three characters reach over two rows more.
        read(&mut find, part([], None));
        assert_eq!(
            (current(&find), count(&find)),
            (Some(93), "1 of 1".to_owned())
        );
    }

    #[test]
    fn output_that_prunes_every_match_looks_again_without_a_move() {
        let mut find = read_whole(&[90, 40], &[]);
        printed(&mut find, view(200, 300));
        assert_eq!(ask(&mut find, 1), Some(at(301)));
        assert_eq!(find.answered(1, Ok(part([250], None))), None);
        assert_eq!(read(&mut find, part([], None)), None);
        assert_eq!(
            (current(&find), count(&find)),
            (Some(250), "1 of 1".to_owned())
        );
    }

    #[test]
    fn a_pass_that_changes_nothing_leaves_everything() {
        let mut find = read_whole(&[99, 40], &[150]);
        find.step(false);
        printed(&mut find, view(0, 100));
        assert_eq!(read(&mut find, part([150, 99], Some(90))), None);
        assert_eq!(
            (current(&find), count(&find)),
            (Some(40), "1 of 3".to_owned())
        );
        assert_eq!(find.next_question(), None);
    }

    #[test]
    fn a_pass_overtaken_by_the_output_ends_with_what_is_kept() {
        let mut find = read_whole(&[90], &[]);
        printed(&mut find, view(0, 5000));
        read(&mut find, part([4999], Some(4000)));
        find.screen_changed(view(4500, 14_500));
        // The one match had gone, so this is a search of everything, and quiet.
        assert_eq!(count(&find), "searching");
        let mut find = read_whole(&[90], &[]);
        printed(&mut find, view(0, 5000));
        read(&mut find, part([4999], Some(4000)));
        assert_eq!(read(&mut find, Found::Gone), None);
        assert_eq!(
            (current(&find), count(&find)),
            (Some(90), "1 of 2".to_owned())
        );
    }

    #[test]
    fn a_match_pushed_out_before_its_answer_comes_or_before_its_pass_ends_is_not_kept() {
        let mut find = searching();
        ask(&mut find, 1);
        find.screen_changed(view(50, 100));
        find.answered(1, Ok(part([90, 40], None)));
        read(&mut find, part([], None));
        assert_eq!(count(&find), "1 of 1");
        printed(&mut find, view(50, 300));
        read(&mut find, part([200, 97], Some(97)));
        ask(&mut find, 1);
        find.screen_changed(view(98, 300));
        // The one it had is gone, so all is read again.
        assert_eq!(count(&find), "searching");

        let mut find = read_whole(&[100, 97], &[]);
        printed(&mut find, view(0, 300));
        read(&mut find, part([200, 100, 98], Some(97)));
        ask(&mut find, 1);
        find.screen_changed(view(99, 300));
        find.answered(1, Ok(part([97], None)));
        assert_eq!(count(&find), "1 of 2");
    }

    #[test]
    fn a_busy_pane_has_one_request_out_and_a_rest_after_each_pass() {
        let mut find = read_whole(&[90], &[]);
        find.screen_changed(view(0, 110));
        assert_eq!(find.next_question(), None, "after a search too");
        assert!(find.takes_rest());
        assert!(!find.takes_rest(), "timed once");
        find.end_rest();
        for _ in 0..3 {
            ask(&mut find, 1);
            find.screen_changed(view(0, 120));
            assert_eq!(find.next_question(), None);
            find.answered(1, Ok(part([], None)));
            find.screen_changed(view(0, 130));
            assert_eq!(find.next_question(), None);
            assert!(find.takes_rest());
            assert_eq!(find.next_question(), None);
            find.end_rest();
        }
        // With nothing printed since, nothing is asked.
        read(&mut find, part([], None));
        find.end_rest();
        assert_eq!(find.next_question(), None);
    }

    #[test]
    fn another_letter_ends_a_pass_under_way() {
        let mut find = read_whole(&[90], &[]);
        printed(&mut find, view(0, 200));
        ask(&mut find, 1);
        find.insert("b");
        assert_eq!(find.answered(1, Ok(part([180], None))), None);
        assert_eq!(ask(&mut find, 2), Some(at(101)));
        assert_eq!(find.answered(2, Ok(part([80], None))), Some(found(80)));
    }

    #[test]
    fn passes_keep_the_nearest_thousand_on_each_side() {
        let mut find = read_whole(&[90], &[]);
        printed(&mut find, view(0, 3000));
        read(&mut find, part((2001..=3000).rev(), Some(2001)));
        read(&mut find, part((1001..=2000).rev(), None));
        assert_eq!(count(&find), "1 of 1001+");
        assert_eq!(find.step(false), Some(found(2000)));
        // Any newer are further off than those left out.
        printed(&mut find, view(0, 3010));
        read(&mut find, part((2990..=3010).rev(), None));
        assert_eq!(
            (current(&find), count(&find)),
            (Some(2000), "1001 of 1001+".to_owned())
        );
    }

    #[test]
    fn an_answer_from_after_a_change_of_width_waits_for_the_update_that_says_so() {
        let mut find = searching();
        read(&mut find, part([], None));
        ask(&mut find, 1);
        let newer = FindPosition {
            row: RowId {
                epoch: EPOCH + 1,
                offset: 5,
            },
            column: 0,
        };
        let matches = vec![FindMatch {
            start: newer,
            end: newer,
        }];
        let answer = Found::Matches {
            matches,
            next: None,
        };
        assert_eq!(find.answered(1, Ok(answer)), None);
        assert_eq!(
            (find.next_question(), count(&find)),
            (None, "searching".to_owned())
        );
    }

    #[test]
    fn a_full_screen_program_is_not_searched_and_the_pane_is_once_it_ends() {
        let full_screen = View {
            is_full_screen: true,
            ..view(0, 100)
        };
        let mut find = Find::new();
        find.enter(PaneId::from_raw(1), full_screen);
        find.insert("a");
        assert_eq!(count(&find), "not in full-screen programs");
        assert_eq!(find.step(true), None);
        assert_eq!(find.next_question(), None);
        find.screen_changed(view(0, 60));
        assert_eq!(ask(&mut find, 1), Some(at(61)));
        // One started meanwhile, as the server says before the window hears of it.
        find.answered(1, Ok(Found::AlternateScreen));
        assert_eq!(count(&find), "not in full-screen programs");
        find.screen_changed(full_screen);
        find.insert("b");
        assert_eq!(count(&find), "not in full-screen programs");
        assert_eq!(find.next_question(), None);
    }

    #[test]
    fn a_search_that_fails_says_so_and_is_tried_again_by_a_step() {
        let mut find = searching();
        for refusal in [Some(ErrorCode::EngineFailed), None] {
            ask(&mut find, 1);
            find.answered(1, Err(refusal));
            assert_eq!(count(&find), "search failed");
            assert_eq!(find.next_question(), None);
            assert_eq!(find.step(true), None);
            assert_eq!(count(&find), "searching");
        }
        assert_eq!(ask(&mut find, 2), Some(at(101)));
        find.answered(2, Err(Some(ErrorCode::BadRequest)));
        assert_eq!(count(&find), "needs a newer server");
        assert_eq!(find.step(true), None);
        assert_eq!(find.next_question(), None);
    }

    #[test]
    fn another_pane_is_searched_from_the_bottom_of_its_own_view() {
        let mut find = read_whole(&[90], &[]);
        find.enter(PaneId::from_raw(2), view(0, 30));
        assert_eq!((find.typed(), count(&find)), ("a", "searching".to_owned()));
        assert_eq!(ask(&mut find, 1), Some(at(31)));
        find.leave();
        assert_eq!(
            (find.next_question(), count(&find)),
            (None, "searching".to_owned())
        );
        assert_eq!(find.answered(1, Ok(part([20], None))), None);
    }

    #[test]
    fn what_is_typed_is_cut_to_what_the_server_takes() {
        let mut find = searching();
        find.clear();
        find.paste("\u{e9}\tb\nsecond line");
        assert_eq!(find.typed(), "\u{e9}b");
        find.paste(&"\u{e9}".repeat(300));
        assert_eq!(find.typed().chars().count(), MAX_FIND_TEXT);
        ask(&mut find, 1);
        find.insert("x");
        assert_eq!(find.typed().chars().count(), MAX_FIND_TEXT);
        assert_eq!(find.answered(1, Ok(part([5], None))), Some(found(5)));
    }

    #[test]
    fn the_matches_shown_are_those_with_a_cell_in_the_rows_drawn() {
        let mut find = searching();
        let wrapped = FindMatch {
            end: at(41),
            ..found(39)
        };
        ask(&mut find, 1);
        let matches = vec![found(60), found(50), wrapped, found(30)];
        find.answered(
            1,
            Ok(Found::Matches {
                matches,
                next: None,
            }),
        );
        let shown = find.shown(row(40), row(59));
        assert_eq!(shown, [(found(50), false), (wrapped, false)]);
        assert_eq!(find.shown(row(60), row(70)), [(found(60), true)]);
    }

    #[test]
    fn return_steps_and_steg_shortcuts_are_told_apart() {
        let key = |source: &'static str| Keystroke::parse(source).expect("a key");
        let means = |source, is_held| meaning(&key(source), is_held, false);
        let step = |is_down| Key::Step { is_down };
        assert_eq!(means("enter", false), step(true));
        assert_eq!(means("shift-enter", true), step(false));
        assert_eq!(means("cmd-enter", false), Key::Nothing);
        assert_eq!(means("cmd-t", false), Key::Shortcut(Action::NewTab));
        assert_eq!(means("escape", false), Key::Close);
        assert_eq!(means("escape", true), Key::Nothing);
        assert_eq!(meaning(&key("escape"), false, true), Key::EndComposition);
        for unused in ["tab", "up", "down", "ctrl-c", "cmd-k", "f5"] {
            assert_eq!(means(unused, false), Key::Nothing, "{unused}");
        }
    }
}
