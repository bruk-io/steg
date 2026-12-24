//! The bar of tabs along the top of the window, and what is decided about it without one.
//!
//! The design: `Tokens.dc.html` names `nav.top` (40px high, 30px tabs in a track inset by
//! 2px), `tab.width` (120 usual, 240 at most, 72 at least) and, under "Rules: sessions and
//! tabs", that a tab is called what the person named it, otherwise the program in its active
//! pane. `App.dc.html`'s top bar holds the tabs in one track, and leaves no gap between the
//! bar and the panes beyond the bar's own height (`panePad` `0 6px 6px 6px`). Neither says
//! how far in the track starts under a native title bar: it takes the panes' own gap.
//!
//! A new tab is the "+" "at the end of its track along the top" (the same rules), a tab's
//! height square (`App.dc.html`, `aria-label="New tab"`).
//!
//! The open session's name, which that track draws ahead of the tabs (`App.dc.html`
//! `{{openName}}`), is not here. More tabs than fit at 72px are drawn a barful at a time, the
//! one holding the shown tab, so that no tab moves when one beside it is clicked.
//! `Molecules.dc.html` ("Tab", rules) has the track scroll instead, which is not built.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, ElementId, FocusHandle, IntoElement, MouseButton, Pixels,
    Size, Window, div, point, prelude::*, px, size,
};
use steg_sdk::{PaneId, PaneRecord, Status, TabId, TabRecord};
use steg_ui::atoms::icon::IconKind;
use steg_ui::atoms::status::Motion;
use steg_ui::atoms::{icon_button, status};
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

/// The width the tabs share: the window's, less the track's margins and insets and the new
/// tab button at its end.
fn track_room(viewport: Pixels) -> Pixels {
    let track = foundations::TRACK_LAYOUT;
    let button = foundations::NAV_TOP.tab_height + track.gap;
    viewport - foundations::PANE_GAP.resting * 2.0 - track.inset * 2.0 - button
}

/// The places of the tabs drawn out of `count`: all of them, or when they do not fit, the
/// barful holding the one at `shown`.
pub(crate) fn barful(viewport: Pixels, count: usize, shown: usize) -> Range<usize> {
    let gap = foundations::TRACK_LAYOUT.gap;
    let each = foundations::TAB_WIDTH.min + gap;
    let fit = ((track_room(viewport) + gap) / each).floor().max(1.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a whole number of tabs, at least one, that fit across a window"
    )]
    let fit = fit as usize;
    let start = shown / fit * fit;
    start..count.min(start + fit)
}

/// Something in the bar the pointer can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spot {
    Tab(TabId),
    NewTab,
}

/// What a click in the bar asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Click {
    Show(TabId),
    Close(TabId),
    New,
}

/// What the pointer did to a spot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PointerChange {
    Over(bool),
    Held(bool),
}

/// The spot under the pointer and the one a button is held on.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pointer {
    hovered: Option<Spot>,
    held: Option<Spot>,
}

impl Pointer {
    /// Takes one change. Leaving a spot clears only that spot: the next one may be entered
    /// before the last is left.
    pub(crate) fn apply(&mut self, spot: Spot, change: PointerChange) {
        let (place, on) = match change {
            PointerChange::Over(on) => (&mut self.hovered, on),
            PointerChange::Held(on) => (&mut self.held, on),
        };
        if on {
            *place = Some(spot);
        } else if *place == Some(spot) {
            *place = None;
        }
    }
}

/// How a status is drawn in a ring. A program's status carries no progress, and
/// `App.dc.html`'s ring takes unknown progress as the whole circle when it has ended.
pub(crate) fn ring(status: Status) -> status::Status {
    match status {
        Status::Running => status::Status::RunningUnknown,
        Status::Finished => status::Status::Done,
        Status::Failed { .. } => status::Status::Error { progress: 100.0 },
    }
}

/// The width of each of `count` tabs in a window `viewport` wide: the usual width, or an
/// equal share of less, down to the least a tab may be.
pub(crate) fn tab_width(viewport: Pixels, count: usize) -> Pixels {
    let track = foundations::TRACK_LAYOUT;
    let widths = foundations::TAB_WIDTH;
    let count = u16::try_from(count.max(1)).map_or(f32::from(u16::MAX), f32::from);
    let room = track_room(viewport) - track.gap * (count - 1.0);
    (room / count).max(widths.min).min(widths.usual)
}

/// What a tab is called: its label, else the program of its current pane. Empty until that
/// program has been read.
pub(crate) fn title(tab: &TabRecord, records: &HashMap<PaneId, PaneRecord>) -> String {
    tab.label
        .clone()
        .or_else(|| {
            let pane = records.get(&tab.current_pane)?;
            Some(pane.program.clone())
        })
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
/// on it takes no keyboard focus, and neither it nor a scroll reaches what is behind. `motion`
/// is asked how each ring drawn moves.
#[expect(
    clippy::too_many_arguments,
    reason = "what the bar shows, how it moves, and the two things it reports"
)]
pub(crate) fn render<C, P>(
    tabs: &[TabRecord],
    shown: TabId,
    records: &HashMap<PaneId, PaneRecord>,
    pointer: Pointer,
    viewport: Pixels,
    focus_handle: &FocusHandle,
    theme: &Theme,
    motion: impl Fn(PaneId, Status) -> Motion,
    on_click: impl Fn(Click) -> C,
    on_pointer: impl Fn(Spot) -> P,
) -> impl IntoElement
where
    C: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    P: Fn(&PointerChange, &mut Window, &mut App) + 'static,
{
    let place = tabs.iter().position(|tab| tab.id == shown).unwrap_or(0);
    let drawn = barful(viewport, tabs.len(), place);
    // Of a full barful even when the last one is not, so the widths hold still.
    let width = tab_width(viewport, barful(viewport, tabs.len(), 0).len());
    let mut items: Vec<_> = tabs[drawn]
        .iter()
        .map(|record| {
            let id = record.id;
            let spot = Spot::Tab(id);
            let hovered = pointer.hovered == Some(spot);
            // Neither a shown tab nor one under the pointer has a ring.
            let reported = record.shown_status.filter(|_| id != shown && !hovered);
            let ring = reported.and_then(|pane| {
                let status = records.get(&pane)?.status?;
                Some((ring(status), motion(pane, status)))
            });
            watched(
                ("tab-pointer", id.into_raw()),
                on_pointer(spot),
                tab::render(
                    ("tab", id.into_raw()),
                    title(record, records),
                    id == shown,
                    hovered,
                    pointer.held == Some(spot),
                    false,
                    ring,
                    width,
                    focus_handle.clone(),
                    theme,
                    on_click(Click::Show(id)),
                    on_click(Click::Close(id)),
                ),
            )
        })
        .collect();
    items.push(watched(
        "new-tab-pointer",
        on_pointer(Spot::NewTab),
        icon_button::render(
            "new-tab",
            IconKind::Plus,
            foundations::NAV_TOP.tab_height,
            pointer.hovered == Some(Spot::NewTab),
            pointer.held == Some(Spot::NewTab),
            theme,
            on_click(Click::New),
        ),
    ));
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
        .child(bar::render(items, theme));
    wrapper
        .interactivity()
        .on_any_mouse_down(|_, _, cx| cx.stop_propagation());
    wrapper
}

/// Wraps something in the bar so that what the pointer does to it is told to `report`.
fn watched(
    id: impl Into<ElementId>,
    report: impl Fn(&PointerChange, &mut Window, &mut App) + 'static,
    content: impl IntoElement,
) -> AnyElement {
    let report = Rc::new(report);
    let held = |on: bool| {
        let report = Rc::clone(&report);
        move |window: &mut Window, cx: &mut App| report(&PointerChange::Held(on), window, cx)
    };
    let (down, up, up_out) = (held(true), held(false), held(false));
    div()
        .id(id.into())
        .on_hover(move |on, window, cx| report(&PointerChange::Over(*on), window, cx))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| down(window, cx))
        .on_mouse_up(MouseButton::Left, move |_, window, cx| up(window, cx))
        .on_mouse_up_out(MouseButton::Left, move |_, window, cx| up_out(window, cx))
        .child(content)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use gpui::{point, px, size};
    use steg_sdk::{Layout, PaneId, Status, TabId, TabRecord};
    use steg_ui::atoms::status;

    use super::{Pointer, PointerChange, Spot, barful, chosen, pane_area, ring, tab_width, title};
    use crate::actions::TabAction;
    use crate::caption::tests::record as pane_record;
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
        assert_eq!(tab_width(px(900.0), 6), px(120.0));
        // 900 less the two gaps, the two insets, the new tab button and its space, and nine
        // spaces, shared by ten.
        assert_eq!(tab_width(px(900.0), 10), px(83.4));
        assert_eq!(tab_width(px(900.0), 20), px(72.0));
    }

    #[test]
    fn more_tabs_than_fit_are_drawn_a_barful_at_a_time_holding_the_shown_one() {
        // Eleven tabs of 72px fit in 900px; twelve do not.
        assert_eq!(barful(px(900.0), 3, 2), 0..3);
        assert_eq!(barful(px(900.0), 13, 0), 0..11);
        assert_eq!(barful(px(900.0), 13, 10), 0..11);
        assert_eq!(barful(px(900.0), 13, 11), 11..13);
        assert_eq!(barful(px(10.0), 3, 1), 1..2);
        assert_eq!(barful(px(900.0), 0, 0), 0..0);
    }

    #[test]
    fn leaving_one_spot_after_entering_the_next_keeps_the_next_hovered() {
        let (first, second) = (Spot::Tab(TabId::from_raw(1)), Spot::NewTab);
        let mut pointer = Pointer::default();
        pointer.apply(first, PointerChange::Over(true));
        pointer.apply(second, PointerChange::Over(true));
        pointer.apply(first, PointerChange::Over(false));
        assert_eq!(pointer.hovered, Some(second));
        pointer.apply(second, PointerChange::Held(true));
        pointer.apply(second, PointerChange::Held(false));
        assert_eq!(pointer.held, None);
    }

    #[test]
    fn an_ended_commands_ring_is_whole_and_a_running_ones_progress_is_unknown() {
        assert_eq!(ring(Status::Running), status::Status::RunningUnknown);
        assert_eq!(ring(Status::Finished), status::Status::Done);
        let failed = ring(Status::Failed { exit_code: 1 });
        assert_eq!(failed, status::Status::Error { progress: 100.0 });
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
        let records = HashMap::from([(PaneId::from_raw(2), pane_record(2, "shell"))]);
        assert_eq!(title(&record(Some("build")), &records), "build");
        assert_eq!(title(&record(None), &records), "shell");
        assert_eq!(title(&record(None), &HashMap::new()), "");
    }
}
