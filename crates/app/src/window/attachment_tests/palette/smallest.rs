//! The smallest size the window asks macOS for, in a window that draws for real. That macOS then
//! stops there is only seen by hand.

use super::*;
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
            smallest_window::with_panes(layout, pane)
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
    assert_eq!(shown.smallest(), smallest_window::with_one_pane());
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
