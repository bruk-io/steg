//! The smallest size the window asks macOS for, in a window that draws for real. That macOS then
//! stops there is only seen by hand.

use super::*;
use crate::bar_setting::{self, BarPosition};
use crate::window::smallest_pane;

impl Shown<'_> {
    fn smallest(&mut self) -> gpui::Size<gpui::Pixels> {
        self.with(|_, _, cx| cx.notify());
        self.with(|window, _, _| window.smallest.told())
    }

    fn laid_out(&mut self, layout: Layout) {
        self.with(|window, _, _| attachment_of(&mut window.phase).layout = layout);
    }
}

#[gpui::test]
fn it_follows_the_panes_as_they_are_laid_out(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    let expected = |shown: &mut Shown<'_>, layout: &Layout| {
        shown.with(|window, _, _| {
            let pane = smallest_pane(attachment_of(&mut window.phase));
            smallest_window::with_panes(layout, pane, BarPosition::Top)
        })
    };
    let two = expected(&mut shown, &side_by_side());
    assert_eq!(shown.smallest(), two);

    let one = Layout::Pane(pane(1));
    shown.laid_out(one.clone());
    let for_one = expected(&mut shown, &one);
    assert!(for_one.width < two.width);
    assert_eq!(shown.smallest(), for_one);

    shown.laid_out(side_by_side());
    assert_eq!(shown.smallest(), two);
}

#[gpui::test]
fn with_no_session_open_it_is_the_smallest_of_all(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.with(|window, _, _| {
        attachment_of(&mut window.phase).ended_name = Some("work".to_owned());
    });
    assert_eq!(
        shown.smallest(),
        smallest_window::with_one_pane(BarPosition::Top)
    );
}

/// Too small for two panes side by side, and as high as they need.
fn small_screen() -> Option<gpui::Size<gpui::Pixels>> {
    Some(gpui::size(px(380.0), px(900.0)))
}

#[gpui::test]
fn it_is_never_larger_than_the_screen_the_window_is_on(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    let needed = shown.smallest();
    assert!(needed.width > px(380.0) && needed.height < px(900.0));

    // A move to a small screen is heard as a change of the window's bounds, and nothing else
    // about the panes changes. The way back is the same.
    shown.with(|window, _, _| window.smallest.set_screen(small_screen));
    shown.cx.update(|window, cx| window.bounds_changed(cx));
    shown.cx.run_until_parked();
    let told = shown.with(|window, _, _| window.smallest.told());
    assert_eq!(told, gpui::size(px(380.0), needed.height));

    shown.with(|window, _, _| window.smallest.set_screen(|| None));
    shown.with(|window, _, cx| window.check_screen(cx));
    let told = shown.with(|window, _, _| window.smallest.told());
    assert_eq!(told, needed);
}

impl Shown<'_> {
    fn move_the_bar(&mut self, to: &str) {
        self.event(TreeEvent::SettingChanged {
            name: bar_setting::NAME.to_owned(),
            value: to.to_owned(),
        });
        // macOS tells the window of its new size, and the test platform does not.
        self.cx.update(|window, cx| window.bounds_changed(cx));
        self.cx.run_until_parked();
    }

    fn resize_to(&mut self, size: gpui::Size<gpui::Pixels>) {
        self.cx.simulate_resize(size);
        self.with(|window, gpui_window, cx| {
            window.on_resize(gpui_window);
            cx.notify();
        });
    }

    fn window_size(&mut self) -> gpui::Size<gpui::Pixels> {
        self.cx.update(|window, _| window.bounds().size)
    }

    fn full_screen(&mut self) {
        self.cx.update(|window, _| window.toggle_fullscreen());
        self.cx.run_until_parked();
        self.with(|_, _, cx| cx.notify());
    }

    /// The smallest window for the panes laid out now, with the bar at `position`.
    fn needed(&mut self, position: BarPosition) -> gpui::Size<gpui::Pixels> {
        self.with(|window, _, _| {
            let attachment = attachment_of(&mut window.phase);
            let pane = smallest_pane(attachment);
            smallest_window::with_panes(&attachment.layout, pane, position)
        })
    }

    fn assert_no_pane_is_too_small(&mut self) {
        let (rects, least) = self.with(|window, _, _| {
            let attachment = attachment_of(&mut window.phase);
            let rects =
                crate::layout::pane_rectangles(&attachment.layout, attachment.content.get());
            (rects, smallest_pane(attachment))
        });
        assert_eq!(rects.len(), 2);
        for (_, rect) in rects {
            assert!(
                rect.size.width >= least.width && rect.size.height >= least.height,
                "{rect:?} {least:?}"
            );
        }
    }
}

/// R18: at its smallest the window grows as the bar moves to the side, and does not shrink as it
/// moves back.
#[gpui::test]
fn a_window_too_small_grows_as_the_bar_moves_and_never_shrinks(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    let (top, side) = (
        shown.needed(BarPosition::Top),
        shown.needed(BarPosition::Side),
    );
    shown.resize_to(top);
    shown.assert_no_pane_is_too_small();

    shown.move_the_bar("side");
    let grown = top.max(&side);
    assert!(grown.width > top.width && grown.height > top.height);
    assert_eq!(shown.window_size(), grown);
    shown.assert_no_pane_is_too_small();
    assert_eq!(shown.smallest(), side);

    shown.move_the_bar("top");
    assert_eq!(shown.window_size(), grown);
    shown.assert_no_pane_is_too_small();
    assert_eq!(shown.smallest(), top);

    // Large enough already, so nothing changes.
    let large = gpui::size(px(1000.0), px(700.0));
    shown.resize_to(large);
    shown.move_the_bar("side");
    assert_eq!(shown.window_size(), large);
}

#[gpui::test]
fn it_grows_no_larger_than_the_screen_has_room_for(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    let top = shown.needed(BarPosition::Top);
    shown.resize_to(top);
    shown.with(|window, _, _| window.smallest.set_screen(small_screen));
    shown.move_the_bar("side");
    let side = shown.needed(BarPosition::Side);
    // The screen is narrower than the window already is, which stays as wide as that.
    assert_eq!(shown.window_size(), gpui::size(top.width, side.height));
}

#[gpui::test]
fn in_full_screen_the_window_keeps_its_size(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    let top = shown.needed(BarPosition::Top);
    shown.resize_to(top);
    shown.full_screen();
    shown.move_the_bar("side");
    assert_eq!(shown.window_size(), top);
}

/// R16: the side bar leaves the lights no room in full screen, and gives it back on leaving.
#[gpui::test]
fn in_full_screen_the_side_bar_starts_at_the_top(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.move_the_bar("side");
    let tops = |shown: &mut Shown<'_>| {
        ["side-palette", "side-rows"].map(|name| shown.cx.debug_bounds(name).expect(name).top())
    };
    assert_eq!(tops(&mut shown), [px(40.0), px(102.0)]);
    shown.full_screen();
    assert_eq!(tops(&mut shown), [px(6.0), px(68.0)]);
    shown.full_screen();
    assert_eq!(tops(&mut shown), [px(40.0), px(102.0)]);
}

/// R17: at its smallest window nothing of either bar passes an edge of it.
#[gpui::test]
fn nothing_in_either_bar_passes_the_edge_of_the_smallest_window(cx: &mut TestAppContext) {
    const TOP: &[&str] = &[
        "open-name",
        "tabs",
        "tab-1",
        "new-tab-button",
        "new-session-button",
        "move-bar-button",
        "palette-button",
    ];
    // A chip is drawn only if there is room for it, so none need be.
    const CHIPS: &[&str] = &["session-chip-1", "session-chip-2", "session-chip-3"];
    const SIDE: &[&str] = &[
        "side-bar",
        "side-move-bar",
        "side-palette",
        "side-new-session",
        "side-rows",
        "side-session-1",
        "side-tab-1",
    ];
    let long = "a name far too long for its row".repeat(4);
    for (position, drawn) in [(BarPosition::Top, TOP), (BarPosition::Side, SIDE)] {
        for (name, tabs) in [
            ("web", 1),
            ("web", 20),
            (long.as_str(), 1),
            (long.as_str(), 20),
        ] {
            let (mut phase, server) = attached(Layout::Pane(pane(1)), 1);
            let attachment = attachment_of(&mut phase);
            attachment.sessions = (1..=3).map(|id| session_record(id, id)).collect();
            attachment.tabs = (1..=tabs)
                .map(|tab| tab_record(tab, Layout::Pane(pane(1)), 1))
                .collect();
            for session in &mut attachment.sessions {
                session.label = Some(name.to_owned());
            }
            for tab in &mut attachment.tabs {
                tab.label = Some(name.to_owned());
            }
            let mut shown = Shown::of((phase, server), &mut *cx);
            shown.move_the_bar(position.to_wire());
            let smallest = smallest_window::with_one_pane(position);
            shown.resize_to(smallest);
            for is_full_screen in [false, true] {
                let chips = if position == BarPosition::Top {
                    CHIPS
                } else {
                    &[]
                };
                let chips = chips
                    .iter()
                    .filter_map(|name| shown.cx.debug_bounds(name).map(|at| (name, at)))
                    .collect::<Vec<_>>();
                let drawn = drawn
                    .iter()
                    .map(|name| (name, shown.cx.debug_bounds(name).expect(name)))
                    .chain(chips);
                for (selector, at) in drawn {
                    assert!(
                        at.left() >= px(0.0)
                            && at.top() >= px(0.0)
                            && at.right() <= smallest.width
                            && at.bottom() <= smallest.height,
                        "{position:?} {selector} {tabs} {name} full screen {is_full_screen}: {at:?}"
                    );
                }
                shown.full_screen();
            }
        }
    }
}
