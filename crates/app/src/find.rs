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

/// The open field, and the search for what is typed in it.
pub(crate) struct Find {
    typed: String,
    /// The pane it is in: `None` while the one it is for is on its way.
    pane: Option<PaneId>,
    /// The row at the bottom of the view as the field took the pane. Every search starts there.
    place: Option<RowId>,
    is_full_screen: bool,
    stage: Stage,
    /// The matches at or above the place, and those below it, both newest first.
    above: Vec<FindMatch>,
    below: Vec<FindMatch>,
    /// Whether some on either side were left out.
    is_cut: bool,
    current: Option<FindMatch>,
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
            place: None,
            is_full_screen: false,
            stage: Stage::Above(None),
            above: Vec::new(),
            below: Vec::new(),
            is_cut: false,
            current: None,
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

    /// Forgets what was found, and starts from the place again.
    fn start(&mut self) {
        self.above.clear();
        self.below.clear();
        self.is_cut = false;
        self.current = None;
        self.awaited = None;
        self.stage = if self.is_full_screen {
            Stage::FullScreen
        } else {
            Stage::Above(None)
        };
    }

    /// The field is in no pane: the one it is for is on its way.
    pub(crate) fn leave(&mut self) {
        if self.pane.take().is_some() {
            self.place = None;
            self.is_full_screen = false;
            self.start();
        }
    }

    /// The field is in `pane`, which it searches afresh if it was in another.
    pub(crate) fn enter(&mut self, pane: PaneId, view: View) {
        if self.pane == Some(pane) {
            return;
        }
        self.pane = Some(pane);
        self.is_full_screen = view.is_full_screen;
        self.place = (!view.is_full_screen).then_some(view.bottom);
        self.start();
    }

    /// Takes a change to the pane's screen. A place that is gone is replaced by the bottom of
    /// `view`: a search under way starts again from there, and one that has ended keeps what it
    /// found that is still there.
    pub(crate) fn screen_changed(&mut self, view: View) {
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
        if !is_place_kept {
            self.place = Some(view.bottom);
        }
        match self.stage {
            Stage::FullScreen | Stage::PlaceGone => self.start(),
            Stage::Above(_) | Stage::Below(_) if !is_place_kept => self.start(),
            Stage::Read if !is_same_epoch => self.start(),
            Stage::Above(_) | Stage::Below(_) | Stage::Read | Stage::Failed | Stage::TooOld => {
                self.drop_all_but(view);
            }
        }
    }

    /// Drops the matches no longer kept. The oldest left takes the place of a current one that
    /// was; with none left of some, they are looked for again.
    fn drop_all_but(&mut self, view: View) {
        let had_some = !self.above.is_empty() || !self.below.is_empty();
        let is_kept = |found: &FindMatch| view.keeps(found.start.row);
        self.above.retain(is_kept);
        self.below.retain(is_kept);
        if self.current.is_some_and(|current| !is_kept(&current)) {
            self.current = self.above.last().or(self.below.last()).copied();
        }
        let has_none = self.above.is_empty() && self.below.is_empty();
        if had_some && has_none && self.stage == Stage::Read {
            self.start();
        }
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
            Stage::Read | Stage::PlaceGone | Stage::Failed | Stage::TooOld | Stage::FullScreen => {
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
        let before = self.current;
        match answer {
            Err(Some(ErrorCode::BadRequest)) => self.stage = Stage::TooOld,
            Err(_) => self.stage = Stage::Failed,
            Ok(Found::AlternateScreen) => {
                self.start();
                self.stage = Stage::FullScreen;
            }
            Ok(Found::Gone) => {
                let is_place_gone = self.stage == Stage::Above(None);
                self.start();
                if is_place_gone {
                    self.stage = Stage::PlaceGone;
                }
            }
            Ok(Found::Matches { matches, next }) => match self.stage {
                Stage::Above(_) => self.read_above(matches, next),
                Stage::Below(_) => self.read_below(&matches, next),
                Stage::Read
                | Stage::PlaceGone
                | Stage::Failed
                | Stage::TooOld
                | Stage::FullScreen => {}
            },
        }
        // One dropped while the rows below were read has another in its place, not to go to.
        self.current.filter(|_| before.is_none())
    }

    fn read_above(&mut self, matches: Vec<FindMatch>, next: Option<FindPosition>) {
        self.above.extend(matches);
        let is_full = self.above.len() > MAX_MATCHES;
        self.above.truncate(MAX_MATCHES);
        self.is_cut |= is_full;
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
        let too_many = self.below.len().saturating_sub(MAX_MATCHES);
        let dropped = self.below.drain(..too_many);
        self.is_cut |= dropped.len() > 0;
        // Stepped to, and now too far from the place: the farthest kept is the nearest to it.
        if dropped.into_iter().any(|found| self.current == Some(found)) {
            self.current = self.below.first().copied();
        }
        self.stage = match next {
            Some(next) if next > after(place) => Stage::Below(Some(next)),
            Some(_) | None => Stage::Read,
        };
        if self.stage == Stage::Read {
            self.current = self.current.or(self.below.last().copied());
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
                        let more = if self.is_cut { "+" } else { "" };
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
        // Further on the place may still be there: the same search again.
        find.answered(2, Ok(part([], Some(350))));
        ask(&mut find, 3);
        find.answered(3, Ok(Found::Gone));
        assert_eq!(ask(&mut find, 4), Some(at(401)));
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
