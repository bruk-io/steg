//! The bar down the side of the window (`put-the-bar-on-the-side` R7, R9): every session, with
//! the open one's tabs under it. [`rows`] decides what is listed, without a window.
//!
//! The design: `App.dc.html`, `nav`, "Sessions and tabs". Its buttons do nothing yet, and so
//! their places are left empty: the + that makes a session, and the buttons above the header.
//! The open row's own + is drawn by its component and does nothing either.

use std::collections::HashMap;

use gpui::{
    AnyElement, App, ClickEvent, FocusHandle, IntoElement, MouseDownEvent, Window, div, prelude::*,
};
use steg_sdk::{PaneId, PaneRecord, SessionId, SessionRecord, TabId, TabRecord};
use steg_ui::foundations::{self, Theme};
use steg_ui::molecules::{session_row, tab};
use steg_ui::organisms::bar;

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
            rows.extend(tabs.iter().map(|record| Row::Tab {
                id: record.id,
                title: tabs::title(record, records.get(&record.current_pane)),
                selected: shown == Some(record.id),
            }));
        }
    }
    rows
}

/// Draws the side bar at the window's left edge. No press on it takes the keyboard, and neither
/// a press nor a scroll reaches what is behind.
pub(crate) fn render<C>(
    rows: Vec<Row>,
    focus_handle: &FocusHandle,
    theme: &Theme,
    on_click: impl Fn(tabs::Click) -> C,
) -> impl IntoElement
where
    C: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let rows = rows
        .into_iter()
        .map(|row| draw(row, focus_handle, theme, &on_click))
        .collect();
    let room = |size| div().flex_none().size(size).into_any_element();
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
        .child(bar::side(
            vec![room(bar::SIDE_BUTTON)],
            room(bar::SIDE_NEW_SESSION),
            rows,
            theme,
        ));
    bar.interactivity()
        .on_any_mouse_down(|_: &MouseDownEvent, _, cx| cx.stop_propagation());
    bar
}

fn draw<C>(
    row: Row,
    focus_handle: &FocusHandle,
    theme: &Theme,
    on_click: &impl Fn(tabs::Click) -> C,
) -> AnyElement
where
    C: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let nothing = |_: &ClickEvent, _: &mut Window, _: &mut App| {};
    match row {
        Row::Session { id, name, open } => div()
            .flex_none()
            .debug_selector(move || format!("side-session-{}", id.into_raw()))
            .child(session_row::render(
                ("side-session", id.into_raw()),
                name,
                open,
                false,
                false,
                false,
                focus_handle.clone(),
                theme,
                on_click(tabs::Click::Session(id)),
                nothing,
                nothing,
            ))
            .into_any_element(),
        Row::Tab {
            id,
            title,
            selected,
        } => div()
            .flex_none()
            .debug_selector(move || format!("side-tab-{}", id.into_raw()))
            .child(tab::render_side(
                ("side-tab", id.into_raw()),
                title,
                selected,
                false,
                false,
                false,
                None,
                focus_handle.clone(),
                theme,
                on_click(tabs::Click::Show(id)),
                on_click(tabs::Click::Close(id)),
                |_, _, _| {},
                None,
                None,
            ))
            .into_any_element(),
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

    #[test]
    fn with_no_session_open_there_are_no_tabs() {
        let sessions = [session(1, Some("api"))];
        let tabs = [tab(4, "server")];
        let listed = rows(&sessions, None, &tabs, None, &HashMap::new());
        assert_eq!(listed.len(), 1);
    }
}
