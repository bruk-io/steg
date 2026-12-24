//! The strip at the top of the window stands in for macOS's title bar: what a press on it has
//! begun, decided without a window.
//!
//! Every press is judged afresh. The window records it first, before anything can stop it, and
//! only the bar's own listener, last in the same press, can make it one on empty bar.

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
        self.latest = Place::Control;
    }

    /// The left button went down on the bar, on a control or not.
    pub(crate) fn press_on_bar(&mut self, click_count: usize) -> Option<TitleBarAction> {
        if self.latest == Place::Control {
            return None;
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
