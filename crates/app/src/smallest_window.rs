//! How small the window may be made (`Organisms.dc.html`, "Pane layout"): "The window cannot be
//! made smaller than its panes at their smallest sizes laid out as they are."

use gpui::{Pixels, Size, px, size};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSWindow, NSWindowButton};
use steg_sdk::{Layout, Orientation};
use steg_ui::foundations::{NAV_SIDE, NAV_TOP, PANE_GAP};
use steg_ui::organisms::bar;

use crate::bar_setting::BarPosition;
use crate::divider::SMALLEST_PANE;
use crate::tabs;

/// The smallest window with one pane or none, with the bar at `position`.
pub(crate) fn with_one_pane(position: BarPosition) -> Size<Pixels> {
    around(SMALLEST_PANE, position)
}

/// The smallest window with room for every pane of `layout` at `pane`'s size.
///
/// A pane's share counts for nothing here. A window that kept a narrow pane's share as well
/// could not be made any smaller at all once that pane had been dragged to its smallest.
pub(crate) fn with_panes(
    layout: &Layout,
    pane: Size<Pixels>,
    position: BarPosition,
) -> Size<Pixels> {
    around(panes(layout, pane), position)
}

/// The gap round the panes and the bar, and no narrower than the top bar can be, or no lower
/// than the side bar can be (`put-the-bar-on-the-side` R17).
fn around(panes: Size<Pixels>, position: BarPosition) -> Size<Pixels> {
    let gap = PANE_GAP.resting;
    match position {
        BarPosition::Top => size(
            (panes.width + gap * 2.0).max(tabs::smallest_width()),
            NAV_TOP.height + panes.height + gap,
        ),
        BarPosition::Side => size(
            NAV_SIDE.width + panes.width.max(SMALLEST_PANE.width) + gap,
            (gap * 2.0 + panes.height).max(bar::SIDE_SMALLEST_HEIGHT),
        ),
    }
}

fn panes(layout: &Layout, pane: Size<Pixels>) -> Size<Pixels> {
    match layout {
        Layout::Pane(_) => pane,
        Layout::Split {
            orientation,
            first,
            second,
            ..
        } => {
            let first = panes(first, pane);
            let second = panes(second, pane);
            let gap = PANE_GAP.resting;
            match orientation {
                Orientation::Horizontal => size(
                    first.width + gap + second.width,
                    first.height.max(second.height),
                ),
                Orientation::Vertical => size(
                    first.width.max(second.width),
                    first.height + gap + second.height,
                ),
            }
        }
    }
}

/// The size macOS is told to stop at: room for the panes, but no more than the screen has.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limit {
    /// What the panes need.
    needed: Size<Pixels>,
    /// What the window's screen had room for when it was last asked, if it was on one.
    screen: Option<Size<Pixels>>,
    read_screen: fn() -> Option<Size<Pixels>>,
    told: Size<Pixels>,
}

impl Limit {
    /// Of a window opened with the top bar's [`with_one_pane`] as its smallest size.
    pub(crate) fn new(read_screen: fn() -> Option<Size<Pixels>>) -> Self {
        Self {
            needed: with_one_pane(BarPosition::Top),
            screen: None,
            read_screen,
            told: with_one_pane(BarPosition::Top),
        }
    }

    /// Asks again what the screen has room for: the window may be on another one, or the screen
    /// may have changed.
    pub(crate) fn check_screen(&mut self) {
        self.screen = (self.read_screen)();
    }

    /// The size to tell macOS of now that the panes need `needed`, if it is not the last one.
    pub(crate) fn follow(&mut self, needed: Size<Pixels>) -> Option<Size<Pixels>> {
        if needed != self.needed {
            self.needed = needed;
            self.check_screen();
        }
        let limit = self.screen.map_or(needed, |screen| needed.min(&screen));
        let is_new = limit != self.told;
        self.told = limit;
        is_new.then_some(limit)
    }

    /// The size a window of size `now` is made so that it holds `needed`, if it is to change: no
    /// side gets shorter, and none longer than the screen has room for (R18).
    pub(crate) fn grown(
        &mut self,
        needed: Size<Pixels>,
        now: Size<Pixels>,
    ) -> Option<Size<Pixels>> {
        self.check_screen();
        let fits = self.screen.map_or(needed, |screen| needed.min(&screen));
        let grown = now.max(&fits);
        (grown != now).then_some(grown)
    }

    #[cfg(test)]
    pub(crate) fn told(&self) -> Size<Pixels> {
        self.told
    }

    /// Puts the window on another screen, which it is not told of.
    #[cfg(test)]
    pub(crate) fn set_screen(&mut self, read_screen: fn() -> Option<Size<Pixels>>) {
        self.read_screen = read_screen;
    }
}

/// The app's own window: the one with a close button, as `traffic_lights` finds it.
fn our_window() -> Option<Retained<NSWindow>> {
    let windows = NSApplication::sharedApplication(MainThreadMarker::new()?).windows();
    windows.iter().find(|window| {
        window
            .standardWindowButton(NSWindowButton::CloseButton)
            .is_some()
    })
}

/// How large a window can be on the screen this one is on, clear of the menu bar and the Dock.
pub(crate) fn room_on_screen() -> Option<Size<Pixels>> {
    let room = our_window()?.screen()?.visibleFrame().size;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a screen's size in points, a small number"
    )]
    let side = |points: f64| px(points as f32);
    Some(size(side(room.width), side(room.height)))
}

/// Has macOS stop at `smallest` from now on. A window already smaller stays as it is until it is
/// next resized. Nothing happens where there is no window of macOS's own.
pub(crate) fn tell_macos(smallest: Size<Pixels>) {
    if let Some(window) = our_window() {
        let mut least = window.contentMinSize();
        least.width = smallest.width.to_f64();
        least.height = smallest.height.to_f64();
        window.setContentMinSize(least);
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, px, size};
    use steg_sdk::{Layout, Orientation, PaneId, Ratio};
    use steg_ui::foundations::{NAV_SIDE, SPACE};
    use steg_ui::organisms::bar;

    use super::{Limit, with_one_pane, with_panes};
    use crate::bar_setting::BarPosition::{self, Side, Top};
    use crate::layout::pane_rectangles;
    use crate::tabs::pane_area;

    const ACROSS: Orientation = Orientation::Horizontal;
    const DOWN: Orientation = Orientation::Vertical;

    fn split(orientation: Orientation, permille: u16, first: Layout, second: Layout) -> Layout {
        Layout::Split {
            orientation,
            ratio: Ratio::new(permille).expect("a valid ratio"),
            first: Box::new(first),
            second: Box::new(second),
        }
    }

    fn pane(id: u64) -> Layout {
        Layout::Pane(PaneId::from_raw(id))
    }

    #[test]
    fn it_has_room_for_each_pane_the_gaps_and_the_bar() {
        let smallest = |layout| with_panes(&layout, size(px(200.0), px(110.0)), Top);
        // One pane is narrower than the bar.
        assert_eq!(smallest(pane(1)), size(px(386.0), px(156.0)));
        assert_eq!(smallest(pane(1)), with_one_pane(Top));
        let two = |orientation, first| split(orientation, 500, pane(first), pane(first + 1));
        assert_eq!(smallest(two(ACROSS, 1)), size(px(418.0), px(156.0)));
        assert_eq!(smallest(two(DOWN, 1)), size(px(386.0), px(272.0)));
        // One beside two, and each of those nested the other way.
        let beside = split(ACROSS, 500, pane(1), two(ACROSS, 2));
        assert_eq!(smallest(beside), size(px(624.0), px(156.0)));
        let over = split(ACROSS, 500, pane(1), two(DOWN, 2));
        assert_eq!(smallest(over), size(px(418.0), px(272.0)));
    }

    #[test]
    fn beside_the_bar_it_has_room_for_the_bar_and_the_panes() {
        let smallest = |layout| with_panes(&layout, size(px(200.0), px(110.0)), Side);
        // One pane is lower than the bar.
        assert_eq!(smallest(pane(1)), size(px(438.0), px(174.0)));
        assert_eq!(smallest(pane(1)), with_one_pane(Side));
        let two = |orientation| split(orientation, 500, pane(1), pane(2));
        assert_eq!(smallest(two(ACROSS)), size(px(644.0), px(174.0)));
        assert_eq!(smallest(two(DOWN)), size(px(438.0), px(238.0)));
    }

    #[test]
    fn the_height_of_the_side_bar_holds_a_session_and_one_tab() {
        let rows = NAV_SIDE.row_height * 2.0 + SPACE[0];
        let all = bar::SIDE_ABOVE_ROWS + rows + bar::SIDE_BELOW_ROWS;
        assert_eq!(bar::SIDE_SMALLEST_HEIGHT, all);
    }

    #[test]
    fn a_window_grows_to_what_it_needs_and_the_screen_has_and_never_shrinks() {
        let mut limit = Limit::new(|| Some(size(px(600.0), px(900.0))));
        let needed = size(px(644.0), px(174.0));
        assert_eq!(
            limit.grown(needed, size(px(386.0), px(156.0))),
            Some(size(px(600.0), px(174.0)))
        );
        assert_eq!(
            limit.grown(needed, size(px(386.0), px(700.0))),
            Some(size(px(600.0), px(700.0)))
        );
        assert_eq!(limit.grown(needed, size(px(900.0), px(700.0))), None);
    }

    #[test]
    fn eight_panes_across_ask_for_no_more_than_a_laptops_screen() {
        let row = (2..=8).fold(pane(1), |row, id| split(ACROSS, 500, row, pane(id)));
        let needed = with_panes(&row, size(px(200.0), px(110.0)), Top);
        assert_eq!(needed.width, px(1654.0));
        let laptop = size(px(1512.0), px(900.0));
        let mut limit = Limit::new(|| Some(size(px(1512.0), px(900.0))));
        assert_eq!(
            limit.follow(needed),
            Some(size(laptop.width, needed.height))
        );
        assert_eq!(limit.follow(needed), None);
        // On a larger screen, once it is asked again.
        limit.set_screen(|| Some(size(px(2560.0), px(1400.0))));
        assert_eq!(limit.follow(needed), None);
        limit.check_screen();
        assert_eq!(limit.follow(needed), Some(needed));
    }

    #[test]
    fn a_share_does_not_make_it_larger() {
        let smallest = |share| {
            let layout = split(ACROSS, share, pane(1), pane(2));
            with_panes(&layout, size(px(200.0), px(110.0)), Top)
        };
        assert_eq!(smallest(100), smallest(500));
    }

    #[test]
    fn panes_that_share_it_equally_are_each_drawn_at_their_smallest() {
        let least = size(px(230.0), px(130.0));
        let row = |first| split(ACROSS, 500, pane(first), pane(first + 1));
        let four = split(DOWN, 500, row(1), row(3));
        for position in [BarPosition::Top, BarPosition::Side] {
            let content = pane_area(with_panes(&four, least, position), position);
            let drawn = pane_rectangles(&four, content);
            assert_eq!(drawn.len(), 4);
            for (_, Bounds { size, .. }) in drawn {
                assert_eq!(size, least);
            }
        }
    }
}
