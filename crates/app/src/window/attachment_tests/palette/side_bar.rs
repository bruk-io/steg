//! The bar down the side (`put-the-bar-on-the-side` R2, R7, R9 and R19), in a window that draws
//! and dispatches for real, over a server that answers only when it is told to.

use gpui::{Bounds, Pixels};

use super::*;
use crate::bar_setting::{self, BarPosition};
use crate::side_bar::{self, Row};

impl Shown<'_> {
    fn bar_is(&mut self, value: &str) {
        self.event(TreeEvent::SettingChanged {
            name: bar_setting::NAME.to_owned(),
            value: value.to_owned(),
        });
    }

    fn content(&mut self) -> Bounds<Pixels> {
        self.with(|window, _, _| attachment_of(&mut window.phase).content.get())
    }

    fn drawn_at(&mut self, selector: &'static str) -> Option<Bounds<Pixels>> {
        self.cx.debug_bounds(selector)
    }

    fn click_on(&mut self, selector: &'static str) {
        let middle = self.drawn_at(selector).expect(selector).center();
        self.click(middle.x.as_f32(), middle.y.as_f32(), 1);
    }

    /// Every call sent and not read yet, by its method.
    fn methods(&mut self) -> Vec<String> {
        self.with(|window, _, _| mark(&mut window.phase));
        let mut methods = Vec::new();
        loop {
            match self.server.next() {
                Sent::Typed { bytes, .. } if bytes == b"mark" => return methods,
                Sent::Call(method, _) => methods.push(method),
                typed @ Sent::Typed { .. } => panic!("{typed:?} reached a pane"),
            }
        }
    }

    fn rows(&mut self) -> Vec<Row> {
        self.with(|window, _, _| {
            let attachment = attachment_of(&mut window.phase);
            side_bar::rows(
                &attachment.sessions,
                Some(attachment.session_id),
                &attachment.tabs,
                Some(attachment.tab_id),
                &attachment.records,
            )
        })
    }
}

/// R2, R3 and R19: told from outside, the bar moves both ways, and all that is sent for it is
/// the panes' sizes.
#[gpui::test]
fn a_setting_changed_elsewhere_moves_the_bar_both_ways(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    let along_the_top = shown.content();
    assert_eq!(shown.drawn_at("side-bar"), None);
    assert!(shown.drawn_at("tabs").is_some());
    let before = shown.with(|window, _, _| {
        let pane = current_pane_for_display(attachment_of(&mut window.phase));
        (pane, attachment_of(&mut window.phase).layout.clone())
    });
    shown.methods();

    shown.bar_is("side");
    let bar = shown.drawn_at("side-bar").expect("the side bar");
    assert_eq!(
        (bar.left(), bar.top(), bar.size.width),
        (px(0.0), px(0.0), px(232.0))
    );
    assert_eq!(shown.drawn_at("tabs"), None);
    let beside = shown.content();
    assert_eq!((beside.left(), beside.top()), (px(226.0), px(0.0)));
    assert_eq!(beside.right(), along_the_top.right());
    assert_eq!(beside.bottom(), along_the_top.bottom());
    let sent = shown.methods();
    assert!(
        !sent.is_empty() && sent.iter().all(|method| method.ends_with(".declare-size")),
        "{sent:?}"
    );

    shown.bar_is("top");
    assert_eq!(shown.content(), along_the_top);
    assert!(shown.drawn_at("tabs").is_some());
    let sent = shown.methods();
    assert!(
        !sent.is_empty() && sent.iter().all(|method| method.ends_with(".declare-size")),
        "{sent:?}"
    );
    let after = shown.with(|window, _, _| {
        let pane = current_pane_for_display(attachment_of(&mut window.phase));
        (pane, attachment_of(&mut window.phase).layout.clone())
    });
    assert_eq!(after, before);
    shown.assert_the_next_key_reaches_the_pane();
}

/// R7: what another client does to sessions and tabs is in the rows.
#[gpui::test]
fn sessions_and_tabs_changed_elsewhere_are_listed(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.bar_is("side");
    assert!(shown.drawn_at("side-tab-5").is_some());
    assert!(shown.drawn_at("side-session-3").is_none());

    let mut tabs = [tab_record(1, side_by_side(), 1), other_tab()];
    tabs[1].label = Some("renamed".to_owned());
    shown.event(TreeEvent::TabChanged {
        id: tabs[1].id,
        label: tabs[1].label.clone(),
        position: 2,
    });
    let mut sessions = both_sessions().to_vec();
    sessions.push(session_record(3, 7));
    sessions[1].label = Some("web".to_owned());
    let listed = serde_json::to_value(&sessions).expect("sessions serialise");
    shown.answer("session.list", Response::Ok(listed));
    let listed = serde_json::to_value(&tabs).expect("tabs serialise");
    shown.answer("tab.list", Response::Ok(listed));

    assert!(shown.drawn_at("side-session-3").is_some());
    let rows = shown.rows();
    assert!(
        rows.iter()
            .any(|row| matches!(row, Row::Tab { title, .. } if title == "renamed")),
        "{rows:?}"
    );
    assert!(
        rows.iter()
            .any(|row| matches!(row, Row::Session { name, .. } if name == "web")),
        "{rows:?}"
    );
    // Rows are as high as the design's, 2px apart, and a tab is under the open session.
    let open = shown.drawn_at("side-session-1").expect("the open session");
    let first = shown.drawn_at("side-tab-1").expect("its first tab");
    assert_eq!(open.size.height, px(30.0));
    assert_eq!(first.size.height, px(30.0));
    assert_eq!(first.top(), open.bottom() + px(2.0));
}

/// R9.
#[gpui::test]
fn a_click_on_a_row_shows_what_it_names(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.bar_is("side");
    shown.methods();

    shown.click_on("side-session-1");
    assert_eq!(shown.methods(), Vec::<String>::new(), "the open session");

    shown.click_on("side-tab-5");
    assert!(shown.methods().contains(&"tab.focus".to_owned()));

    shown.click_on("side-session-2");
    assert!(shown.methods().contains(&"session.list".to_owned()));
}

/// R2: a window opened later in the same run has the side bar while it connects.
#[gpui::test]
fn a_later_window_still_connecting_has_the_side_bar(cx: &mut TestAppContext) {
    {
        let mut first = Shown::new(cx);
        first.bar_is("side");
    }
    let (_, server) = window();
    let mut later = Shown::of((Phase::Connecting, server), cx);
    assert!(later.drawn_at("side-bar").is_some());
    assert_eq!(later.drawn_at("side-session-1"), None);
    assert_eq!(
        later.with(|window, _, _| window.bar_position),
        Some(BarPosition::Side)
    );
}

/// The side bar has no name field yet (R20), and one out of sight would take every key.
#[gpui::test]
fn no_name_field_is_open_with_the_side_bar(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.with(|window, _, cx| {
        window.open_rename();
        cx.notify();
    });
    assert!(shown.drawn_at("name-field").is_some());
    shown.bar_is("side");
    // The rest of the name being typed runs nowhere, until Escape.
    shown.press("x", false);
    shown.assert_nothing_reached_a_pane();
    shown.press("escape", false);
    shown.let_go("escape");
    shown.assert_the_next_key_reaches_the_pane();

    shown.with(|window, _, _| window.open_session_rename());
    shown.assert_the_next_key_reaches_the_pane();
}
