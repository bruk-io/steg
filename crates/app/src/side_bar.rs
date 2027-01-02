//! The bar down the side of the window (`put-the-bar-on-the-side` R7, R9): every session, with
//! the open one's tabs under it. [`rows`] decides what is listed, without a window.
//!
//! The design: `App.dc.html`, `nav`, "Sessions and tabs".
//!
//! A list too long for the bar scrolls (R12): [`Column`] is where it has scrolled to. The buttons
//! and the header stay where they are. The whole bar is the strip that moves the window (R15).

use std::collections::HashMap;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, FocusHandle, IntoElement, MouseDownEvent, Pixels, Point,
    ScrollEvent, Size, Window, div, point, prelude::*, px, size,
};
use steg_sdk::{PaneId, PaneRecord, SessionId, SessionRecord, Status, TabId, TabRecord};
use steg_ui::atoms::icon::IconKind;
use steg_ui::atoms::icon_button;
use steg_ui::atoms::status::Motion;
use steg_ui::foundations::{self, Theme};
use steg_ui::molecules::{session_row, tab};
use steg_ui::organisms::bar;

use crate::bar_setting::BarPosition;
use crate::pointer::{Pointer, PointerChange, watched};
use crate::rename::Thing;
use crate::tabs::NameEdit;
use crate::tooltip::{self, Places};
use crate::{sessions, tabs};

/// One row under the "Sessions" header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Row {
    Session {
        id: SessionId,
        name: String,
        open: bool,
    },
    Tab {
        id: TabId,
        title: String,
        selected: bool,
        /// What its ring reports, and the pane that reported it.
        status: Option<(PaneId, Status)>,
    },
}

/// The sessions in the server's order, with `tabs`, which are the `open` one's, under that one.
/// `shown` is the tab that is selected.
pub(crate) fn rows(
    sessions: &[SessionRecord],
    open: Option<SessionId>,
    tabs: &[TabRecord],
    shown: Option<TabId>,
    records: &HashMap<PaneId, PaneRecord>,
) -> Vec<Row> {
    let mut rows = Vec::new();
    for session in sessions {
        let is_open = open == Some(session.id);
        rows.push(Row::Session {
            id: session.id,
            name: sessions::name(session),
            open: is_open,
        });
        if is_open {
            rows.extend(tabs.iter().map(|record| {
                Row::Tab {
                    id: record.id,
                    title: tabs::title(record, records.get(&record.current_pane)),
                    selected: shown == Some(record.id),
                    status: record
                        .shown_status
                        .and_then(|pane| Some((pane, records.get(&pane)?.status?))),
                }
            }));
        }
    }
    rows
}

/// The height of `count` rows, with the gaps between them.
fn rows_height(count: usize) -> Pixels {
    let count = u16::try_from(count).map_or(f32::from(u16::MAX), f32::from);
    let gaps = foundations::SPACE[0] * (count - 1.0).max(0.0);
    foundations::NAV_SIDE.row_height * count + gaps
}

/// How wide a row is: the bar less its padding at each side.
fn row_width() -> Pixels {
    foundations::NAV_SIDE.width - foundations::SPACE[4] * 2.0
}

/// The part of a window of size `viewport`, in full screen or not, that the rows are seen in.
fn rows_place(viewport: Size<Pixels>, is_full_screen: bool) -> Bounds<Pixels> {
    let start = point(
        foundations::SPACE[4],
        bar::side_above_rows(is_full_screen),
    );
    let width = row_width();
    let height = viewport.height - start.y - bar::SIDE_BELOW_ROWS;
    Bounds::new(start, size(width, height.max(px(0.0))))
}

/// The shown tab of a session.
type Shown = (SessionId, TabId);

/// Where the list of rows is, as [`tabs::Row`] is for the tabs of the top bar.
#[derive(Debug, Default)]
pub(crate) struct Column {
    /// How far it is moved up from where its first row is whole.
    scrolled: Pixels,
    /// What that was when the rows were last drawn.
    drawn: Pixels,
    /// The furthest it can be, which is nothing when the rows all fit.
    most: Pixels,
    /// The tab it was last brought to.
    brought: Option<Shown>,
    /// The row that had the name field when the rows were last laid.
    named: Option<tabs::Spot>,
    /// The part of the window the rows were last seen in.
    seen: Bounds<Pixels>,
    /// What each row drawn there was.
    laid: Vec<tabs::Spot>,
}

impl Column {
    /// Moves it with a scroll, and says whether it moved.
    pub(crate) fn scroll(&mut self, by: Point<Pixels>) -> bool {
        self.move_to(self.scrolled - by.y)
    }

    fn move_to(&mut self, to: Pixels) -> bool {
        let to = to.min(self.most).max(px(0.0));
        std::mem::replace(&mut self.scrolled, to) != to
    }

    /// Takes in how the rows are now: `count` of them in `room`, with the tab `shown` in the row
    /// at the place given. It is kept between the first row and the last, and the shown tab is
    /// brought whole into it by the shortest way when it is another than before, or the pointer
    /// is not over the bar. One not listed yet is brought in once it is.
    fn settle(&mut self, count: usize, room: Pixels, shown: Option<(Shown, usize)>, is_over: bool) {
        self.most = (rows_height(count) - room).max(px(0.0));
        let mut to = self.scrolled.min(self.most);
        if let Some((shown, place)) = shown
            && (!is_over || self.brought != Some(shown))
        {
            let end = rows_height(place + 1);
            to = to
                .max(end - room)
                .min(end - foundations::NAV_SIDE.row_height);
            self.brought = Some(shown);
        }
        self.move_to(to);
    }

    /// Takes in which row has the name field, and brings that whole into view by the shortest way
    /// when it has just got it, or the pointer is not over the bar.
    fn settle_named(&mut self, named: Option<tabs::Spot>, room: Pixels, is_over: bool) {
        let is_new = std::mem::replace(&mut self.named, named) != named;
        let place = named.and_then(|named| self.laid.iter().position(|spot| *spot == named));
        if let Some(place) = place
            && (is_new || !is_over)
        {
            let end = rows_height(place + 1);
            let to = self
                .scrolled
                .max(end - room)
                .min(end - foundations::NAV_SIDE.row_height);
            self.move_to(to);
        }
    }

    /// Takes in what is about to be drawn in a window of size `viewport`, in full screen or not,
    /// with the session `open` and the name field on the row `named`.
    /// Once the rows have moved, the pointer at `pointer_at`, which is over the bar with nothing
    /// covering it, is on the row that came under it.
    #[expect(
        clippy::too_many_arguments,
        reason = "what is drawn, in what room, and where the pointer and the name field are"
    )]
    pub(crate) fn lay(
        &mut self,
        rows: &[Row],
        open: SessionId,
        viewport: Size<Pixels>,
        is_full_screen: bool,
        is_over: bool,
        pointer: &mut Pointer<tabs::Spot>,
        pointer_at: Option<Point<Pixels>>,
        named: Option<&Thing>,
    ) {
        self.seen = rows_place(viewport, is_full_screen);
        self.laid = rows
            .iter()
            .map(|row| match row {
                Row::Session { id, .. } => tabs::Spot::Session(*id),
                Row::Tab { id, .. } => tabs::Spot::Tab(*id),
            })
            .collect();
        let shown = rows.iter().enumerate().find_map(|(place, row)| match row {
            Row::Tab {
                id, selected: true, ..
            } => Some(((open, *id), place)),
            Row::Tab { .. } | Row::Session { .. } => None,
        });
        let named = named.map(|thing| match *thing {
            Thing::Tab { tab, .. } => tabs::Spot::Tab(tab),
            Thing::Session(session) => tabs::Spot::Session(session),
        });
        // The row with the field is kept in view, and not the shown tab's.
        let shown = shown.filter(|_| named.is_none());
        self.settle(rows.len(), self.seen.size.height, shown, is_over);
        self.settle_named(named, self.seen.size.height, is_over);
        // GPUI finds this out by itself only while the pointer was used last, and not the
        // keyboard. A scroll has moved the rows before they are laid here.
        if std::mem::replace(&mut self.drawn, self.scrolled) != self.scrolled {
            let under = pointer_at.and_then(|at| self.spot_at(at));
            leave_other_rows(pointer, under);
            if let Some(under) = under {
                pointer.apply(under, PointerChange::Over(true));
            }
        }
    }

    /// The tab it was last brought to, which changes when the shown one does.
    pub(crate) fn brought(&self) -> Option<Shown> {
        self.brought
    }

    /// The row drawn at `position`.
    pub(crate) fn spot_at(&self, position: Point<Pixels>) -> Option<tabs::Spot> {
        if !self.seen.contains(&position) {
            return None;
        }
        let along = position.y - self.seen.top() + self.scrolled;
        let row = foundations::NAV_SIDE.row_height;
        let under = (0..self.laid.len()).find(|place| {
            let end = rows_height(place + 1);
            (end - row..end).contains(&along)
        })?;
        Some(self.laid[under])
    }
}

/// The pointer is on no row but `under`, if it is on that.
pub(crate) fn leave_other_rows(pointer: &mut Pointer<tabs::Spot>, under: Option<tabs::Spot>) {
    pointer.leave(|spot| {
        matches!(spot, tabs::Spot::Tab(_) | tabs::Spot::Session(_)) && Some(spot) != under
    });
}

/// How a tab's row stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TabLook {
    hovered: bool,
    pressed: bool,
    ring: Option<(PaneId, Status)>,
}

/// A tab at `spot`: neither the selected one nor one under the pointer has a ring (R8).
fn tab_look(
    spot: tabs::Spot,
    selected: bool,
    status: Option<(PaneId, Status)>,
    pointer: &Pointer<tabs::Spot>,
) -> TabLook {
    let hovered = pointer.is_over(spot);
    TabLook {
        hovered,
        pressed: pointer.is_held(spot),
        ring: status.filter(|_| !selected && !hovered),
    }
}

/// Draws the side bar in `strip`, which becomes as wide as the bar and as high as the window: a
/// press that no row or button takes is one on empty bar. The rows are moved up by `column`.
/// While the window is not connected it has no buttons, as the top strip has none, and their
/// places are kept. With `is_movable` there is a button that moves the bar to the top. Every
/// button drawn notes its place in `places`, for its tooltip. `motion` is asked how each ring
/// drawn moves. The field of `renaming` is drawn in place of the name it is on, in the open
/// session's row or a tab's; `on_session_name_press` and `on_name_press` hear of the left button
/// going down on those names.
#[expect(
    clippy::too_many_arguments,
    reason = "what the bar shows, how it moves, and the five things it reports"
)]
pub(crate) fn render<C, N, S, P>(
    strip: gpui::Div,
    rows: Vec<Row>,
    column: &Column,
    mut renaming: Option<NameEdit<'_>>,
    is_connected: bool,
    is_movable: bool,
    is_full_screen: bool,
    places: &Places,
    pointer: &Pointer<tabs::Spot>,
    focus_handle: &FocusHandle,
    theme: &Theme,
    motion: impl Fn(PaneId, Status) -> Motion,
    on_click: impl Fn(tabs::Click) -> C,
    on_name_press: impl Fn(TabId) -> N,
    on_session_name_press: impl Fn(SessionId) -> S,
    on_pointer: impl Fn(tabs::Spot) -> P,
    on_scroll: impl Fn(&ScrollEvent, &mut Window, &mut App) + 'static,
) -> AnyElement
where
    C: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    N: Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    S: Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    P: Fn(&PointerChange, &mut Window, &mut App) + 'static,
{
    let rows = rows
        .into_iter()
        .map(|row| {
            let field = renaming
                .take_if(|edit| match (&row, edit.thing) {
                    (Row::Session { id, .. }, Thing::Session(session)) => *id == session,
                    (Row::Tab { id, .. }, Thing::Tab { tab, .. }) => *id == tab,
                    (Row::Session { .. }, Thing::Tab { .. })
                    | (Row::Tab { .. }, Thing::Session(_)) => false,
                })
                .map(|edit| {
                    let width = match row {
                        Row::Session { .. } => session_row::field_width(row_width()),
                        Row::Tab { .. } => tab::side_field_width(row_width()),
                    };
                    edit.draw(width, theme)
                });
            draw(
                row,
                field,
                pointer,
                places,
                focus_handle,
                theme,
                &motion,
                &on_click,
                &on_name_press,
                &on_session_name_press,
                &on_pointer,
            )
        })
        .collect();
    let button = |name: &'static str, kind, size, spot, click, named| {
        if !is_connected {
            return div().flex_none().size(size).into_any_element();
        }
        let button = icon_button::render(
            name,
            kind,
            size,
            pointer.state(spot),
            theme,
            on_click(click),
        );
        div()
            .flex_none()
            .debug_selector(move || name.into())
            .child(watched(
                (name, 0_u64),
                on_pointer(spot),
                places.marked(named, button),
            ))
            .into_any_element()
    };
    let palette = button(
        "side-palette",
        IconKind::Command,
        bar::SIDE_BUTTON,
        tabs::Spot::Palette,
        tabs::Click::Palette,
        tooltip::Button::Palette,
    );
    let to_the_top = is_movable.then(|| {
        button(
            "side-move-bar",
            IconKind::BarOnTop,
            bar::SIDE_BUTTON,
            tabs::Spot::MoveBar,
            tabs::Click::MoveBar(BarPosition::Top),
            tooltip::Button::MoveBar(BarPosition::Top),
        )
    });
    let new_session = button(
        "side-new-session",
        IconKind::Plus,
        bar::SIDE_NEW_SESSION,
        tabs::Spot::NewSession,
        tabs::Click::NewSession,
        tooltip::Button::NewSession,
    );
    // As high as what is left, with the rows behind the buttons and the header.
    let list = div()
        .id("side-rows")
        .debug_selector(|| "side-rows".into())
        .flex_grow(1.0)
        .min_h(px(0.0))
        .overflow_hidden()
        .on_scroll(on_scroll)
        .child(bar::side_rows(rows).relative().top(-column.scrolled));
    let bar = div()
        .debug_selector(|| "side-bar".into())
        .size_full()
        .overflow_hidden()
        .child(bar::side(
            to_the_top.into_iter().chain([palette]).collect(),
            new_session,
            list,
            is_full_screen,
            theme,
        ));
    strip
        .w(foundations::NAV_SIDE.width)
        .h_full()
        .text_size(foundations::UI_BODY.size)
        .child(bar)
        .into_any_element()
}

#[expect(
    clippy::too_many_arguments,
    reason = "what a row is drawn with, and the four things it reports"
)]
fn draw<C, N, S, P>(
    row: Row,
    field: Option<AnyElement>,
    pointer: &Pointer<tabs::Spot>,
    places: &Places,
    focus_handle: &FocusHandle,
    theme: &Theme,
    motion: &impl Fn(PaneId, Status) -> Motion,
    on_click: &impl Fn(tabs::Click) -> C,
    on_name_press: &impl Fn(TabId) -> N,
    on_session_name_press: &impl Fn(SessionId) -> S,
    on_pointer: &impl Fn(tabs::Spot) -> P,
) -> AnyElement
where
    C: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    N: Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    S: Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    P: Fn(&PointerChange, &mut Window, &mut App) + 'static,
{
    match row {
        Row::Session { id, name, open } => {
            let spot = tabs::Spot::Session(id);
            // The open session's name renames it. A closed one's is no more than its row.
            let name_press = open.then(|| on_session_name_press(id));
            let is_named = field.is_none();
            let row = session_row::render(
                ("side-session", id.into_raw()),
                name,
                open,
                pointer.is_over(spot),
                pointer.is_held(spot),
                false,
                focus_handle.clone(),
                theme,
                on_click(tabs::Click::Session(id)),
                on_click(tabs::Click::New),
                Some(on_click(tabs::Click::EndSession(id))),
                [
                    (open && is_named).then(|| places.mark(tooltip::Button::NewTab)),
                    is_named.then(|| places.mark(tooltip::Button::EndSession(id))),
                ],
                move |event, window, cx| {
                    if let Some(name_press) = &name_press {
                        name_press(event, window, cx);
                    }
                },
                field,
            );
            div()
                .flex_none()
                .debug_selector(move || format!("side-session-{}", id.into_raw()))
                .child(watched(
                    ("side-session-pointer", id.into_raw()),
                    on_pointer(spot),
                    row,
                ))
                .into_any_element()
        }
        Row::Tab {
            id,
            title,
            selected,
            status,
        } => {
            let spot = tabs::Spot::Tab(id);
            let look = tab_look(spot, selected, status, pointer);
            let ring = look
                .ring
                .map(|(pane, status)| (tabs::ring(status), motion(pane, status)));
            // Says where the slot at its right end is.
            let slot = field.is_none().then(|| {
                div()
                    .absolute()
                    .inset_0()
                    .debug_selector(move || format!("side-slot-{}", id.into_raw()))
                    .child(places.mark(tooltip::Button::CloseTab(id)))
                    .into_any_element()
            });
            let tab = tab::render_side(
                ("side-tab", id.into_raw()),
                title,
                selected,
                look.hovered,
                look.pressed,
                false,
                ring,
                focus_handle.clone(),
                theme,
                on_click(tabs::Click::Show(id)),
                on_click(tabs::Click::Close(id)),
                on_name_press(id),
                slot,
                field,
            );
            div()
                .flex_none()
                .debug_selector(move || format!("side-tab-{}", id.into_raw()))
                .child(watched(
                    ("side-tab-pointer", id.into_raw()),
                    on_pointer(spot),
                    tab,
                ))
                .into_any_element()
        }
    }
}

#[cfg(test)]
mod tests {
    use steg_sdk::Layout;

    use super::*;
    use crate::sessions::tests::session;

    fn tab(id: u64, label: &str) -> TabRecord {
        TabRecord {
            id: TabId::from_raw(id),
            label: Some(label.to_owned()),
            title: None,
            position: 1,
            current_pane: PaneId::from_raw(id),
            layout: Layout::Pane(PaneId::from_raw(id)),
            shown_status: None,
            zoomed: None,
        }
    }

    #[test]
    fn every_session_is_listed_in_order_with_the_open_ones_tabs_under_it() {
        let sessions = [
            session(1, Some("api")),
            session(2, None),
            session(3, Some("web")),
        ];
        let tabs = [tab(4, "server"), tab(5, "logs")];
        let listed = rows(
            &sessions,
            Some(sessions[1].id),
            &tabs,
            Some(TabId::from_raw(5)),
            &HashMap::new(),
        );
        let session = |place: usize, name: &str, open| Row::Session {
            id: sessions[place].id,
            name: name.to_owned(),
            open,
        };
        let row = |id, title: &str, selected| Row::Tab {
            id: TabId::from_raw(id),
            title: title.to_owned(),
            selected,
            status: None,
        };
        let second = sessions[1].position.to_string();
        assert_eq!(
            listed,
            [
                session(0, "api", false),
                session(1, &second, true),
                row(4, "server", false),
                row(5, "logs", true),
                session(2, "web", false),
            ]
        );
    }

    fn record(pane: u64, status: Status) -> PaneRecord {
        PaneRecord {
            status: Some(status),
            ..crate::caption::tests::record(pane, "shell")
        }
    }

    /// R8: a tab's row carries what its ring reports, whichever the status; a session row has
    /// nowhere to carry one.
    #[test]
    fn a_tab_in_each_status_has_it_and_its_session_row_has_none() {
        let sessions = [session(1, Some("api"))];
        for status in [
            Status::Running,
            Status::Finished,
            Status::Failed { exit_code: 1 },
        ] {
            let mut shown = tab(4, "server");
            shown.shown_status = Some(PaneId::from_raw(4));
            let records = HashMap::from([(PaneId::from_raw(4), record(4, status))]);
            let listed = rows(&sessions, Some(sessions[0].id), &[shown], None, &records);
            assert_eq!(
                listed,
                [
                    Row::Session {
                        id: sessions[0].id,
                        name: "api".to_owned(),
                        open: true,
                    },
                    Row::Tab {
                        id: TabId::from_raw(4),
                        title: "server".to_owned(),
                        selected: false,
                        status: Some((PaneId::from_raw(4), status)),
                    },
                ]
            );
        }
    }

    #[test]
    fn a_tab_has_a_ring_only_when_neither_selected_nor_under_the_pointer() {
        let spot = tabs::Spot::Tab(TabId::from_raw(4));
        let status = Some((PaneId::from_raw(4), Status::Running));
        let mut pointer = Pointer::default();
        let look = |hovered, pressed, ring| TabLook {
            hovered,
            pressed,
            ring,
        };
        assert_eq!(
            tab_look(spot, false, status, &pointer),
            look(false, false, status)
        );
        assert_eq!(
            tab_look(spot, true, status, &pointer),
            look(false, false, None)
        );
        pointer.apply(spot, PointerChange::Over(true));
        assert_eq!(
            tab_look(spot, false, status, &pointer),
            look(true, false, None)
        );
        pointer.apply(spot, PointerChange::Held(true));
        assert_eq!(
            tab_look(spot, true, status, &pointer),
            look(true, true, None)
        );
    }

    const ROW: f32 = 30.0;
    const STEP: f32 = 32.0;

    fn settle(column: &mut Column, count: usize, room: f32, place: usize, is_over: bool) -> f32 {
        let id = u64::try_from(place).expect("a small place") + 1;
        let shown = (SessionId::from_raw(1), TabId::from_raw(id));
        column.settle(count, px(room), Some((shown, place)), is_over);
        column.scrolled.as_f32()
    }

    fn down(by: f32) -> Point<Pixels> {
        point(px(0.0), px(by))
    }

    #[test]
    fn rows_are_30px_high_and_2px_apart() {
        assert_eq!(rows_height(0), px(0.0));
        assert_eq!(rows_height(1), px(30.0));
        assert_eq!(rows_height(40), px(40.0 * STEP - 2.0));
    }

    /// R12: forty rows, at both ends.
    #[test]
    fn the_column_stops_at_its_first_row_and_at_its_last() {
        for (count, room, most) in [
            (40, 400.0, 40.0 * STEP - 2.0 - 400.0),
            (3, 400.0, 0.0),
            (40, 40.0 * STEP - 2.0, 0.0),
        ] {
            let mut column = Column::default();
            assert_eq!(settle(&mut column, count, room, 0, true), 0.0);
            assert!(!column.scroll(down(30.0)));
            assert_eq!(column.scroll(down(-5000.0)), most > 0.0);
            assert_eq!(column.scrolled, px(most));
            // It turns at once, with nothing of what went past the end to undo.
            assert_eq!(column.scroll(down(30.0)), most > 0.0);
            assert_eq!(column.scrolled, px((most - 30.0).max(0.0)));
        }
    }

    #[test]
    fn a_tab_that_becomes_current_is_brought_whole_into_view_by_the_shortest_way() {
        for is_over in [true, false] {
            let mut column = Column::default();
            let mut show = |place| settle(&mut column, 40, 400.0, place, is_over);
            assert_eq!(show(0), 0.0);
            assert_eq!(show(11), 0.0, "already whole");
            // Against the foot, then no move, then against the head, and the last row.
            assert_eq!(show(20), 20.0 * STEP + ROW - 400.0);
            assert_eq!(show(15), 20.0 * STEP + ROW - 400.0);
            assert_eq!(show(2), 2.0 * STEP);
            assert_eq!(show(39), 40.0 * STEP - 2.0 - 400.0);
            assert_eq!(show(0), 0.0);
        }
    }

    #[test]
    fn a_scroll_may_hide_the_current_tab_until_the_pointer_leaves_the_bar() {
        let mut column = Column::default();
        settle(&mut column, 40, 400.0, 2, true);
        column.scroll(down(-500.0));
        assert_eq!(settle(&mut column, 40, 400.0, 2, true), 500.0);
        // Rows that go leave it where it is, until it is too short for its place.
        assert_eq!(settle(&mut column, 30, 400.0, 2, true), 500.0);
        assert_eq!(
            settle(&mut column, 20, 400.0, 2, true),
            20.0 * STEP - 2.0 - 400.0
        );
        assert_eq!(settle(&mut column, 20, 400.0, 2, false), 2.0 * STEP);
    }

    #[test]
    fn the_same_tab_is_brought_in_again_for_another_session_and_once_it_is_listed() {
        let mut column = Column::default();
        settle(&mut column, 40, 400.0, 0, true);
        column.scroll(down(-500.0));
        column.settle(40, px(400.0), None, true);
        assert_eq!(column.scrolled, px(500.0));
        let shown = (SessionId::from_raw(2), TabId::from_raw(1));
        column.settle(40, px(400.0), Some((shown, 0)), true);
        assert_eq!(column.scrolled, px(0.0));
    }

    /// A window lower than one row shows the top of the current one.
    #[test]
    fn with_no_room_for_a_row_its_top_is_shown() {
        let mut column = Column::default();
        assert_eq!(settle(&mut column, 40, 10.0, 3, false), 3.0 * STEP);
    }

    #[test]
    fn with_no_session_open_there_are_no_tabs() {
        let sessions = [session(1, Some("api"))];
        let tabs = [tab(4, "server")];
        let listed = rows(&sessions, None, &tabs, None, &HashMap::new());
        assert_eq!(listed.len(), 1);
    }
}
