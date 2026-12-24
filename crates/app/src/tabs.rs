//! The bar of tabs along the top of the window, and what is decided about it without one.
//!
//! The design: `Tokens.dc.html` names `nav.top` (40px high, 30px tabs in a track inset by
//! 2px), `tab.width` (120 usual, 240 at most, 72 at least) and, under "Rules: sessions and
//! tabs", that a tab is called what the person named it, otherwise the program in its active
//! pane. `App.dc.html`'s top bar holds the tabs in one track, and leaves no gap between the
//! bar and the panes beyond the bar's own height (`panePad` `0 6px 6px 6px`). Neither says
//! how far in the track starts under a native title bar: it takes the panes' own gap.

use std::collections::HashMap;

use gpui::{
    App, Bounds, ClickEvent, FocusHandle, IntoElement, Pixels, Size, Window, div, point,
    prelude::*, px, size,
};
use steg_sdk::{PaneId, TabId, TabRecord};
use steg_ui::foundations::{self, Theme};
use steg_ui::molecules::tab;
use steg_ui::organisms::bar;

use crate::actions::TabAction;

/// The area the panes are laid out in. It starts one gap short of the bar's foot, since
/// `layout::pane_rectangles` insets the panes by that gap: the top pane starts where the
/// bar ends.
pub(crate) fn pane_area(viewport: Size<Pixels>) -> Bounds<Pixels> {
    let top = foundations::NAV_TOP.height - foundations::PANE_GAP.resting;
    Bounds::new(
        point(px(0.0), top),
        size(viewport.width, (viewport.height - top).max(px(0.0))),
    )
}

/// The width of each of `count` tabs in a window `viewport` wide: the usual width, or an
/// equal share of less, down to the least a tab may be.
pub(crate) fn tab_width(viewport: Pixels, count: usize) -> Pixels {
    let track = foundations::TRACK_LAYOUT;
    let widths = foundations::TAB_WIDTH;
    let count = u16::try_from(count.max(1)).map_or(f32::from(u16::MAX), f32::from);
    let room = viewport
        - foundations::PANE_GAP.resting * 2.0
        - track.inset * 2.0
        - track.gap * (count - 1.0);
    (room / count).max(widths.min).min(widths.usual)
}

/// What a tab is called: its label, else the program of its current pane. Empty until that
/// program has been read.
pub(crate) fn title(tab: &TabRecord, programs: &HashMap<PaneId, String>) -> String {
    tab.label
        .clone()
        .or_else(|| programs.get(&tab.current_pane).cloned())
        .unwrap_or_default()
}

/// The tab `action` asks for while `shown` is shown, if there is one.
pub(crate) fn chosen(tabs: &[TabRecord], shown: TabId, action: TabAction) -> Option<TabId> {
    let step = match action {
        TabAction::At(place) => return tabs.get(place).map(|tab| tab.id),
        TabAction::Previous => tabs.len().checked_sub(1)?,
        TabAction::Next => 1,
    };
    let from = tabs.iter().position(|tab| tab.id == shown)?;
    tabs.get((from + step) % tabs.len()).map(|tab| tab.id)
}

/// Draws the bar over the top of the window, `viewport` wide, with `shown` selected. A press
/// on it takes no keyboard focus, and neither it nor a scroll reaches what is behind.
pub(crate) fn render<H>(
    tabs: &[TabRecord],
    shown: TabId,
    programs: &HashMap<PaneId, String>,
    viewport: Pixels,
    focus_handle: &FocusHandle,
    theme: &Theme,
    on_click: impl Fn(TabId) -> H,
) -> impl IntoElement
where
    H: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let width = tab_width(viewport, tabs.len());
    let tabs = tabs
        .iter()
        .map(|record| {
            tab::render(
                ("tab", record.id.into_raw()),
                title(record, programs),
                record.id == shown,
                false,
                false,
                false,
                None,
                width,
                focus_handle.clone(),
                theme,
                on_click(record.id),
            )
            .into_any_element()
        })
        .collect();
    let mut wrapper = div()
        .absolute()
        .top_0()
        .left_0()
        .w(viewport)
        .h(foundations::NAV_TOP.height)
        .flex()
        .items_center()
        .pl(foundations::PANE_GAP.resting)
        .text_size(foundations::UI_BODY.size)
        // Before the tabs see it, or the one pressed would take the keyboard.
        .capture_any_mouse_down(|_, window, _| window.prevent_default())
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .child(bar::render(tabs, theme));
    wrapper
        .interactivity()
        .on_any_mouse_down(|_, _, cx| cx.stop_propagation());
    wrapper
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use gpui::{point, px, size};
    use steg_sdk::{Layout, PaneId, TabId, TabRecord};

    use super::{chosen, pane_area, tab_width, title};
    use crate::actions::TabAction;
    use crate::layout::pane_rectangles;

    fn record(label: Option<&str>) -> TabRecord {
        TabRecord {
            id: TabId::from_raw(1),
            label: label.map(str::to_owned),
            title: None,
            position: 1,
            current_pane: PaneId::from_raw(2),
            layout: Layout::Pane(PaneId::from_raw(2)),
            shown_status: None,
        }
    }

    #[test]
    fn the_top_pane_starts_where_the_bar_ends_and_the_bottom_keeps_its_gap() {
        let area = pane_area(size(px(600.0), px(400.0)));
        let rects = pane_rectangles(&Layout::Pane(PaneId::from_raw(1)), area);
        let (_, pane) = rects[0];
        assert_eq!(pane.origin, point(px(6.0), px(40.0)));
        assert_eq!(pane.bottom_right(), point(px(594.0), px(394.0)));
    }

    #[test]
    fn a_window_shorter_than_the_bar_leaves_no_negative_height() {
        assert_eq!(pane_area(size(px(600.0), px(10.0))).size.height, px(0.0));
    }

    #[test]
    fn tabs_take_the_usual_width_until_there_is_no_room_and_never_less_than_the_least() {
        assert_eq!(tab_width(px(900.0), 1), px(120.0));
        assert_eq!(tab_width(px(900.0), 7), px(120.0));
        // 900 less the two gaps, the two insets and nine spaces, shared by ten.
        assert_eq!(tab_width(px(900.0), 10), px(86.6));
        assert_eq!(tab_width(px(900.0), 20), px(72.0));
    }

    #[test]
    fn previous_and_next_go_round_and_a_place_past_the_last_is_no_tab() {
        let tabs: Vec<TabRecord> = (1..=3)
            .map(|id| TabRecord {
                id: TabId::from_raw(id),
                ..record(None)
            })
            .collect();
        let of = |shown, action| chosen(&tabs, TabId::from_raw(shown), action);
        for (shown, action, wanted) in [
            (1, TabAction::Previous, Some(3)),
            (2, TabAction::Previous, Some(1)),
            (3, TabAction::Next, Some(1)),
            (1, TabAction::Next, Some(2)),
            (2, TabAction::At(1), Some(2)),
            (1, TabAction::At(2), Some(3)),
            (1, TabAction::At(3), None),
        ] {
            assert_eq!(of(shown, action), wanted.map(TabId::from_raw), "{action:?}");
        }
        assert_eq!(chosen(&[], TabId::from_raw(1), TabAction::Previous), None);
    }

    #[test]
    fn a_tab_is_called_its_label_else_its_current_panes_program() {
        let programs = HashMap::from([(PaneId::from_raw(2), "shell".to_owned())]);
        assert_eq!(title(&record(Some("build")), &programs), "build");
        assert_eq!(title(&record(None), &programs), "shell");
        assert_eq!(title(&record(None), &HashMap::new()), "");
    }
}
