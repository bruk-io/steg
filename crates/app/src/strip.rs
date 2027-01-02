//! The strip at the top of the window stands in for macOS's title bar: what a press on it has
//! begun, decided without a window. It also knows
//! a double click on a tab's name or the open session's, which takes both presses to be on that
//! name. Along the top the session's name is still empty bar for a drag; in the side bar it is
//! part of its row.
//!
//! Every press is judged afresh. The window records it first, before anything can stop it, and
//! only the bar's own listener, last in the same press, can make it one on empty bar.

use steg_sdk::{SessionId, TabId};

/// What macOS is asked to do with the window, as its own title bar would.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleBarAction {
    /// Move it with the pointer until the button comes up.
    Move,
    /// Whatever System Settings has for a double click on a title bar.
    DoubleClick,
}

/// Where a press began.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Place {
    #[default]
    Elsewhere,
    /// A tab, a chip or a button in the bar.
    Control,
    /// A tab's name, which is part of that control.
    TabName(TabId),
    /// The open session's name, which is part of the empty bar for a drag only.
    SessionName,
    /// The name in the open session's row of the side bar, which is part of that control.
    RowName(SessionId),
    EmptyBar,
}

/// The last two presses, and whether the last may still move the window.
#[derive(Debug, Default)]
pub(crate) struct Strip {
    latest: Place,
    before: Place,
    may_move: bool,
}

impl Strip {
    /// A button went down somewhere in the window. Heard before anything else hears it.
    pub(crate) fn press(&mut self) {
        self.before = self.latest;
        self.latest = Place::Elsewhere;
        self.may_move = false;
    }

    /// The press is on a control in the bar. Heard before [`Self::press_on_bar`].
    pub(crate) fn press_on_control(&mut self) {
        // The tab around a name hears of the press after the name has.
        if !matches!(self.latest, Place::TabName(_) | Place::RowName(_)) {
            self.latest = Place::Control;
        }
    }

    /// The left button went down on the name of `tab`. Returns whether this is the second press
    /// of a double click whose first was on that name too.
    pub(crate) fn press_on_tab_name(&mut self, tab: TabId, click_count: usize) -> bool {
        self.latest = Place::TabName(tab);
        click_count == 2 && self.before == self.latest
    }

    /// The left button went down on the open session's name. Returns whether this is the second
    /// press of a double click whose first was on the name too.
    pub(crate) fn press_on_session_name(&mut self, click_count: usize) -> bool {
        self.latest = Place::SessionName;
        click_count == 2 && self.before == self.latest
    }

    /// The left button went down on the name in the side bar's row of `session`, which is the
    /// open one. Returns whether this is the second press of a double click whose first was on
    /// that name too.
    pub(crate) fn press_on_row_name(&mut self, session: SessionId, click_count: usize) -> bool {
        self.latest = Place::RowName(session);
        click_count == 2 && self.before == self.latest
    }

    /// The left button went down on the bar, on a control or not.
    pub(crate) fn press_on_bar(&mut self, click_count: usize) -> Option<TitleBarAction> {
        match self.latest {
            Place::Control | Place::TabName(_) | Place::RowName(_) => return None,
            // The second press of a double click there renames, and the field is under the
            // pointer from then on.
            Place::SessionName => {
                self.may_move = !(click_count == 2 && self.before == Place::SessionName);
                return None;
            }
            Place::Elsewhere | Place::EmptyBar => {}
        }
        self.latest = Place::EmptyBar;
        if click_count == 2 && self.before == Place::EmptyBar {
            return Some(TitleBarAction::DoubleClick);
        }
        self.may_move = true;
        None
    }

    /// The pointer moved anywhere, with the left button down or not. A move is asked for once:
    /// macOS keeps the mouse up that ends it for itself.
    pub(crate) fn movement(&mut self, is_left_down: bool) -> Option<TitleBarAction> {
        let may_move = std::mem::take(&mut self.may_move);
        (may_move && is_left_down).then_some(TitleBarAction::Move)
    }

    /// Any button came up.
    pub(crate) fn release(&mut self) {
        self.may_move = false;
    }
}

#[cfg(test)]
mod tests {
    use steg_sdk::{SessionId, TabId};

    use super::{Strip, TitleBarAction};

    fn press_empty(strip: &mut Strip, click_count: usize) -> Option<TitleBarAction> {
        strip.press();
        strip.press_on_bar(click_count)
    }

    fn press_control(strip: &mut Strip, click_count: usize) -> Option<TitleBarAction> {
        strip.press();
        strip.press_on_control();
        strip.press_on_bar(click_count)
    }

    #[test]
    fn a_drag_from_empty_bar_asks_for_one_move() {
        let mut strip = Strip::default();
        assert_eq!(press_empty(&mut strip, 1), None);
        assert_eq!(strip.movement(true), Some(TitleBarAction::Move));
        assert_eq!(strip.movement(true), None);
        // Its mouse up was macOS's. The next drag moves the window again.
        assert_eq!(press_empty(&mut strip, 1), None);
        assert_eq!(strip.movement(true), Some(TitleBarAction::Move));
    }

    #[test]
    fn no_move_after_a_mouse_up_a_press_elsewhere_or_a_movement_with_no_button() {
        let endings: [fn(&mut Strip); 3] = [Strip::release, Strip::press, |strip| {
            assert_eq!(strip.movement(false), None);
        }];
        for end in endings {
            let mut strip = Strip::default();
            press_empty(&mut strip, 1);
            end(&mut strip);
            assert_eq!(strip.movement(true), None);
        }
    }

    #[test]
    fn a_press_on_a_control_never_moves_the_window() {
        let mut strip = Strip::default();
        press_control(&mut strip, 1);
        assert_eq!(strip.movement(true), None);
    }

    fn press_name(strip: &mut Strip, tab: u64, click_count: usize) -> bool {
        strip.press();
        let is_double = strip.press_on_tab_name(TabId::from_raw(tab), click_count);
        strip.press_on_control();
        assert_eq!(strip.press_on_bar(click_count), None);
        assert_eq!(strip.movement(true), None);
        is_double
    }

    #[test]
    fn a_double_click_on_a_name_takes_both_presses_on_the_name_of_one_tab() {
        let mut strip = Strip::default();
        assert!(!press_name(&mut strip, 1, 1));
        assert!(press_name(&mut strip, 1, 2));
        assert!(!press_name(&mut strip, 1, 3));
        assert!(!press_name(&mut strip, 2, 2));
        press_control(&mut strip, 1);
        assert!(!press_name(&mut strip, 1, 2));
        press_empty(&mut strip, 1);
        assert!(!press_name(&mut strip, 1, 2));
    }

    fn press_session_name(strip: &mut Strip, click_count: usize) -> bool {
        strip.press();
        let is_double = strip.press_on_session_name(click_count);
        assert_eq!(strip.press_on_bar(click_count), None);
        is_double
    }

    #[test]
    fn a_drag_from_the_sessions_name_moves_the_window_and_a_double_click_renames() {
        let mut strip = Strip::default();
        assert!(!press_session_name(&mut strip, 1));
        assert_eq!(strip.movement(true), Some(TitleBarAction::Move));
        assert!(press_session_name(&mut strip, 2));
        assert_eq!(strip.movement(true), None);
        assert!(!press_session_name(&mut strip, 3));
    }

    #[test]
    fn a_press_on_the_sessions_name_and_one_elsewhere_ask_for_nothing() {
        // Empty bar, then the name.
        let mut strip = Strip::default();
        press_empty(&mut strip, 1);
        assert!(!press_session_name(&mut strip, 2));
        // The name, then empty bar.
        let mut strip = Strip::default();
        press_session_name(&mut strip, 1);
        assert_eq!(press_empty(&mut strip, 2), None);
        // A control or a tab's name, then the session's.
        press_control(&mut strip, 1);
        assert!(!press_session_name(&mut strip, 2));
        press_name(&mut strip, 1, 1);
        assert!(!press_session_name(&mut strip, 2));
        // The session's name, then a tab's.
        press_session_name(&mut strip, 1);
        assert!(!press_name(&mut strip, 1, 2));
    }

    fn press_row_name(strip: &mut Strip, click_count: usize) -> bool {
        strip.press();
        let is_double = strip.press_on_row_name(SessionId::from_raw(1), click_count);
        strip.press_on_control();
        assert_eq!(strip.press_on_bar(click_count), None);
        assert_eq!(strip.movement(true), None);
        is_double
    }

    #[test]
    fn a_rows_name_never_moves_the_window_and_takes_both_presses_of_a_double_click() {
        let mut strip = Strip::default();
        assert!(!press_row_name(&mut strip, 1));
        assert!(press_row_name(&mut strip, 2));
        // The rest of a double click that began on the row before it was the open one.
        press_control(&mut strip, 1);
        assert!(!press_row_name(&mut strip, 2));
        press_empty(&mut strip, 1);
        assert!(!press_row_name(&mut strip, 2));
    }

    #[test]
    fn a_double_click_counts_only_when_both_presses_began_on_empty_bar() {
        let double = Some(TitleBarAction::DoubleClick);
        type Press = fn(&mut Strip, usize) -> Option<TitleBarAction>;
        // As a tab's close button does: neither the control nor the bar hears of it.
        let unheard: Press = |strip, _| {
            strip.press();
            None
        };
        for (first, second, wanted) in [
            (press_empty as Press, press_empty as Press, double),
            (press_control, press_empty, None),
            (press_empty, press_control, None),
            (unheard, press_empty, None),
        ] {
            let mut strip = Strip::default();
            assert_eq!(first(&mut strip, 1), None);
            strip.release();
            assert_eq!(second(&mut strip, 2), wanted);
        }
    }

    #[test]
    fn a_third_click_asks_for_nothing_more() {
        let mut strip = Strip::default();
        press_empty(&mut strip, 1);
        press_empty(&mut strip, 2);
        assert_eq!(press_empty(&mut strip, 3), None);
    }
}
