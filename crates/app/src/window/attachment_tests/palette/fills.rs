//! That each see-through fill is painted once (R59): twice over the ground, it would be twice as
//! strong.

use super::*;
use crate::layout::pane_rectangles;

#[gpui::test]
fn a_panes_fill_is_painted_once_current_or_not(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    let current =
        shown.with(|window, _, _| current_pane_for_display(attachment_of(&mut window.phase)));
    let (rectangles, scale, quads, whole) = shown.with(|_, window, _| {
        let content = tabs::pane_area(window.viewport_size(), crate::bar_setting::BarPosition::Top);
        let scale = window.scale_factor();
        (
            pane_rectangles(&side_by_side(), content),
            scale,
            window.painted_quads(),
            window.viewport_size().scale(scale),
        )
    });
    assert_eq!(rectangles.len(), 2);
    for (id, bounds) in rectangles {
        let caption = point(bounds.center().x, bounds.top() + px(3.0));
        for (place, at) in [("the terminal", bounds.center()), ("the caption", caption)] {
            let at = at.scale(scale);
            // The ground is as large as the window, and the current caption's ramp is no solid.
            let fills: Vec<_> = quads
                .iter()
                .filter(|quad| quad.bounds.size != whole && quad.bounds.contains(&at))
                .filter_map(|quad| quad.background.as_solid())
                .filter(|fill| fill.a > 0.0)
                .collect();
            let is_current = id == current;
            assert_eq!(
                fills.len(),
                1,
                "{place} of pane {id}, current: {is_current}: {fills:?}"
            );
        }
    }
}
