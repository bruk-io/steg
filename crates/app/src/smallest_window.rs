//! How small the window may be made (`Organisms.dc.html`, "Pane layout"): "The window cannot be
//! made smaller than its panes at their smallest sizes laid out as they are."

use gpui::{Pixels, Size, size};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSWindowButton};
use steg_sdk::{Layout, Orientation};
use steg_ui::foundations::{NAV_TOP, PANE_GAP};

use crate::divider::SMALLEST_PANE;
use crate::tabs;

/// The smallest window with one pane or none.
pub(crate) fn with_one_pane() -> Size<Pixels> {
    around(SMALLEST_PANE)
}

/// The smallest window with room for every pane of `layout` at `pane`'s size.
///
/// A pane's share counts for nothing here. A window that kept a narrow pane's share as well
/// could not be made any smaller at all once that pane had been dragged to its smallest.
pub(crate) fn with_panes(layout: &Layout, pane: Size<Pixels>) -> Size<Pixels> {
    around(panes(layout, pane))
}

/// The gap round the panes and the bar, and no narrower than the bar can be.
fn around(panes: Size<Pixels>) -> Size<Pixels> {
    let gap = PANE_GAP.resting;
    size(
        (panes.width + gap * 2.0).max(tabs::smallest_width()),
        NAV_TOP.height + panes.height + gap,
    )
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

/// Has macOS stop at `smallest` from now on. A window already smaller stays as it is until it is
/// next resized. Nothing happens where there is no window of macOS's own.
pub(crate) fn tell_macos(smallest: Size<Pixels>) {
    let Some(on_main) = MainThreadMarker::new() else {
        return;
    };
    let windows = NSApplication::sharedApplication(on_main).windows();
    // The app's own window is the one with a close button, as `traffic_lights` finds it.
    let ours = windows.iter().find(|window| {
        window
            .standardWindowButton(NSWindowButton::CloseButton)
            .is_some()
    });
    if let Some(window) = ours {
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

    use super::{with_one_pane, with_panes};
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
        let smallest = |layout| with_panes(&layout, size(px(200.0), px(110.0)));
        // One pane is narrower than the bar.
        assert_eq!(smallest(pane(1)), size(px(350.0), px(156.0)));
        assert_eq!(smallest(pane(1)), with_one_pane());
        let two = |orientation, first| split(orientation, 500, pane(first), pane(first + 1));
        assert_eq!(smallest(two(ACROSS, 1)), size(px(418.0), px(156.0)));
        assert_eq!(smallest(two(DOWN, 1)), size(px(350.0), px(272.0)));
        // One beside two, and each of those nested the other way.
        let beside = split(ACROSS, 500, pane(1), two(ACROSS, 2));
        assert_eq!(smallest(beside), size(px(624.0), px(156.0)));
        let over = split(ACROSS, 500, pane(1), two(DOWN, 2));
        assert_eq!(smallest(over), size(px(418.0), px(272.0)));
    }

    #[test]
    fn a_share_does_not_make_it_larger() {
        let smallest = |share| {
            let layout = split(ACROSS, share, pane(1), pane(2));
            with_panes(&layout, size(px(200.0), px(110.0)))
        };
        assert_eq!(smallest(100), smallest(500));
    }

    #[test]
    fn panes_that_share_it_equally_are_each_drawn_at_their_smallest() {
        let least = size(px(230.0), px(130.0));
        let row = |first| split(ACROSS, 500, pane(first), pane(first + 1));
        let four = split(DOWN, 500, row(1), row(3));
        let content = pane_area(with_panes(&four, least));
        let drawn = pane_rectangles(&four, content);
        assert_eq!(drawn.len(), 4);
        for (_, Bounds { size, .. }) in drawn {
            assert_eq!(size, least);
        }
    }
}
