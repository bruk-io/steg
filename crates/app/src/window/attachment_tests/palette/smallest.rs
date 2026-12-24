//! The smallest size the window asks macOS for, in a window that draws for real. That macOS then
//! stops there is only seen by hand.

use super::*;
use crate::window::smallest_pane;

impl Shown<'_> {
    fn smallest(&mut self) -> gpui::Size<gpui::Pixels> {
        self.with(|window, _, cx| {
            window.smallest = gpui::Size::default();
            cx.notify();
        });
        self.with(|window, _, _| window.smallest)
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
