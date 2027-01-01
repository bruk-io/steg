//! The bar down the side of the window (`put-the-bar-on-the-side` R7, R9): every session, with
//! the open one's tabs under it. [`rows`] decides what is listed, without a window.
//!
//! The design: `App.dc.html`, `nav`, "Sessions and tabs". A session row has no x yet.

use std::collections::HashMap;

use gpui::{
    AnyElement, App, ClickEvent, FocusHandle, IntoElement, MouseDownEvent, Window, div, prelude::*,
};
use steg_sdk::{PaneId, PaneRecord, SessionId, SessionRecord, Status, TabId, TabRecord};
use steg_ui::atoms::icon::IconKind;
use steg_ui::atoms::icon_button;
use steg_ui::atoms::status::Motion;
use steg_ui::foundations::{self, Theme};
use steg_ui::molecules::{session_row, tab};
use steg_ui::organisms::bar;

use crate::pointer::{Pointer, PointerChange, watched};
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

/// Draws the side bar at the window's left edge. No press on it takes the keyboard, and neither
/// a press nor a scroll reaches what is behind. While the window is not connected it has no
/// buttons, as the top strip has none, and their places are kept. `motion` is asked how each
/// ring drawn moves.
#[expect(
    clippy::too_many_arguments,
    reason = "what the bar shows, how it moves, and the two things it reports"
)]
pub(crate) fn render<C, P>(
    rows: Vec<Row>,
    is_connected: bool,
    pointer: &Pointer<tabs::Spot>,
    focus_handle: &FocusHandle,
    theme: &Theme,
    motion: impl Fn(PaneId, Status) -> Motion,
    on_click: impl Fn(tabs::Click) -> C,
    on_pointer: impl Fn(tabs::Spot) -> P,
) -> AnyElement
where
    C: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    P: Fn(&PointerChange, &mut Window, &mut App) + 'static,
{
    let rows = rows
        .into_iter()
        .map(|row| {
            draw(
                row,
                pointer,
                focus_handle,
                theme,
                &motion,
                &on_click,
                &on_pointer,
            )
        })
        .collect();
    let button = |name: &'static str, kind, size, spot, click| {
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
            .child(watched((name, 0_u64), on_pointer(spot), button))
            .into_any_element()
    };
    let palette = button(
        "side-palette",
        IconKind::Command,
        bar::SIDE_BUTTON,
        tabs::Spot::Palette,
        tabs::Click::Palette,
    );
    let new_session = button(
        "side-new-session",
        IconKind::Plus,
        bar::SIDE_NEW_SESSION,
        tabs::Spot::NewSession,
        tabs::Click::NewSession,
    );
    let mut bar = div()
        .id("side-bar")
        .debug_selector(|| "side-bar".into())
        .absolute()
        .top_0()
        .bottom_0()
        .left_0()
        .overflow_hidden()
        .text_size(foundations::UI_BODY.size)
        // Before a row sees it, or the one pressed would take the keyboard.
        .capture_any_mouse_down(|_, window, _| window.prevent_default())
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .child(bar::side(vec![palette], new_session, rows, theme));
    bar.interactivity()
        .on_any_mouse_down(|_: &MouseDownEvent, _, cx| cx.stop_propagation());
    bar.into_any_element()
}

fn draw<C, P>(
    row: Row,
    pointer: &Pointer<tabs::Spot>,
    focus_handle: &FocusHandle,
    theme: &Theme,
    motion: &impl Fn(PaneId, Status) -> Motion,
    on_click: &impl Fn(tabs::Click) -> C,
    on_pointer: &impl Fn(tabs::Spot) -> P,
) -> AnyElement
where
    C: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    P: Fn(&PointerChange, &mut Window, &mut App) + 'static,
{
    match row {
        Row::Session { id, name, open } => {
            let spot = tabs::Spot::Session(id);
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
                None::<fn(&ClickEvent, &mut Window, &mut App)>,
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
            let slot = div()
                .absolute()
                .inset_0()
                .debug_selector(move || format!("side-slot-{}", id.into_raw()));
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
                |_, _, _| {},
                Some(slot.into_any_element()),
                None,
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

    #[test]
    fn with_no_session_open_there_are_no_tabs() {
        let sessions = [session(1, Some("api"))];
        let tabs = [tab(4, "server")];
        let listed = rows(&sessions, None, &tabs, None, &HashMap::new());
        assert_eq!(listed.len(), 1);
    }
}
