//! The bar down the side (`put-the-bar-on-the-side` R2, R7, R9 and R19), in a window that draws
//! and dispatches for real, over a server that answers only when it is told to.

use gpui::{Bounds, Pixels};
use steg_sdk::{ApiError, ErrorCode};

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

impl Shown<'_> {
    fn point_to(&mut self, position: gpui::Point<Pixels>) {
        self.dispatch(PlatformInput::MouseMove(gpui::MouseMoveEvent {
            position,
            ..gpui::MouseMoveEvent::default()
        }));
    }

    /// Where the open session's row has its new tab button: the first of its two places.
    fn new_tab_place(&mut self, selector: &'static str) -> gpui::Point<Pixels> {
        let row = self.drawn_at(selector).expect(selector);
        gpui::point(row.right() - px(39.0), row.center().y)
    }

    fn point_and_click(&mut self, position: gpui::Point<Pixels>) {
        self.point_to(position);
        self.click(position.x.as_f32(), position.y.as_f32(), 1);
    }

    fn tab_is_hovered(&mut self, tab: u64) -> bool {
        self.with(|window, _, _| {
            let spot = crate::tabs::Spot::Tab(TabId::from_raw(tab));
            window.tab_pointer.is_over(spot)
        })
    }
}

fn with_side_bar(cx: &mut TestAppContext) -> Shown<'_> {
    let mut shown = Shown::new(cx);
    shown.bar_is("side");
    shown.methods();
    shown
}

#[gpui::test]
fn the_open_rows_plus_asks_for_a_tab_and_a_closed_row_has_none(cx: &mut TestAppContext) {
    let mut shown = with_side_bar(cx);
    let closed = shown.new_tab_place("side-session-2");
    shown.point_and_click(closed);
    let sent = shown.methods();
    assert!(!sent.contains(&"tab.new".to_owned()), "{sent:?}");
    assert!(sent.contains(&"session.list".to_owned()), "{sent:?}");

    let mut shown = with_side_bar(cx);
    let open = shown.new_tab_place("side-session-1");
    shown.point_and_click(open);
    assert_eq!(shown.methods(), ["tab.new"]);
}

#[gpui::test]
fn the_plus_above_the_rows_asks_for_a_session(cx: &mut TestAppContext) {
    let mut shown = with_side_bar(cx);
    shown.click_on("side-new-session");
    assert_eq!(shown.methods(), ["session.new"]);
}

#[gpui::test]
fn the_side_bars_palette_button_opens_the_palette(cx: &mut TestAppContext) {
    let mut shown = with_side_bar(cx);
    shown.click_on("side-palette");
    assert!(shown.with(|window, _, _| is_open(&window.phase)));
}

/// The close button is there under the pointer, on the selected tab too, and stays as the
/// pointer moves within its row.
#[gpui::test]
fn a_tabs_close_under_the_pointer_asks_for_it_and_asks_first_when_refused(cx: &mut TestAppContext) {
    for (tab, slot) in [(1, "side-slot-1"), (5, "side-slot-5")] {
        let mut shown = with_side_bar(cx);
        let slot = shown.drawn_at(slot).expect(slot).center();
        shown.point_to(slot - gpui::point(px(100.0), px(0.0)));
        shown.point_to(slot - gpui::point(px(50.0), px(0.0)));
        assert!(shown.tab_is_hovered(tab));
        shown.point_and_click(slot);
        assert_eq!(shown.methods(), ["tab.close"]);
    }

    let mut shown = with_side_bar(cx);
    let slot = shown.drawn_at("side-slot-1").expect("the slot").center();
    shown.point_and_click(slot);
    shown.answer(
        "tab.close",
        Response::Error(ApiError::new(ErrorCode::ProgramRunning, "running")),
    );
    let panes = serde_json::to_value([caption::tests::record(1, "make")]).expect("records");
    shown.answer("pane.list", Response::Ok(panes));
    let asks = shown.with(|window, _, _| window.phase.palette()?.asks());
    assert_eq!(asks.as_deref(), Some("Close tab: tab 1"));
}

#[gpui::test]
fn a_row_is_hovered_and_pressed_until_the_pointer_leaves_the_bar(cx: &mut TestAppContext) {
    let mut shown = with_side_bar(cx);
    let tab = shown.drawn_at("side-tab-5").expect("the tab").center();
    let spot = crate::tabs::Spot::Tab(TabId::from_raw(5));
    shown.point_to(tab);
    assert!(shown.tab_is_hovered(5));
    shown.dispatch(PlatformInput::MouseDown(MouseDownEvent {
        button: MouseButton::Left,
        position: tab,
        click_count: 1,
        ..MouseDownEvent::default()
    }));
    assert!(shown.with(|window, _, _| window.tab_pointer.is_held(spot)));
    shown.point_to(gpui::point(px(500.0), px(300.0)));
    assert!(!shown.tab_is_hovered(5));

    // The open session's row, which is no chip to be forgotten.
    let row = shown.drawn_at("side-session-1").expect("the row").center();
    shown.point_to(row);
    shown.with(|_, _, cx| cx.notify());
    let open = shown.with(|window, _, _| {
        let id = attachment_of(&mut window.phase).session_id;
        window.tab_pointer.is_over(crate::tabs::Spot::Session(id))
    });
    assert!(open);
}

/// R14: with `side` remembered, the side bar with nothing to press and no rows.
#[gpui::test]
fn connecting_or_disconnected_with_side_remembered_is_an_empty_side_bar(cx: &mut TestAppContext) {
    {
        let mut first = Shown::new(cx);
        first.bar_is("side");
    }
    for phase in [Phase::Connecting, Phase::Disconnected("gone".to_owned())] {
        let (_, server) = window();
        let mut later = Shown::of((phase, server), cx);
        assert!(later.drawn_at("side-bar").is_some());
        for control in ["side-palette", "side-new-session", "side-session-1"] {
            assert_eq!(later.drawn_at(control), None, "{control}");
        }
    }
}

/// R14: before a server has said where the bar is, and with `top`, the strip with no tabs,
/// which still moves the window.
#[gpui::test]
fn connecting_with_top_or_nothing_remembered_is_the_strip_alone(cx: &mut TestAppContext) {
    for remembered in [None, Some("top")] {
        if let Some(value) = remembered {
            let mut first = Shown::new(cx);
            first.bar_is(value);
        }
        let (_, server) = window();
        let mut later = Shown::of((Phase::Connecting, server), cx);
        assert_eq!(later.drawn_at("side-bar"), None);
        assert_eq!(later.drawn_at("tabs"), None);
        later.dispatch(PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position: gpui::point(px(300.0), px(20.0)),
            click_count: 1,
            ..MouseDownEvent::default()
        }));
        later.dispatch(PlatformInput::MouseMove(gpui::MouseMoveEvent {
            position: gpui::point(px(320.0), px(30.0)),
            pressed_button: Some(MouseButton::Left),
            ..gpui::MouseMoveEvent::default()
        }));
        assert_eq!(later.asked.take(), [TitleBarAction::Move]);
    }
}

/// R14: where the first control is: after the lights' room in the top bar, below their strip
/// in the side bar.
#[gpui::test]
fn the_first_control_is_clear_of_the_lights_in_each_position(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    let name = shown.drawn_at("open-name").expect("the session's name");
    assert_eq!(name.left(), px(88.0));
    shown.bar_is("side");
    let palette = shown
        .drawn_at("side-palette")
        .expect("the palette's button");
    assert_eq!((palette.top(), palette.right()), (px(40.0), px(222.0)));
}

/// The frame that moves the bar drops a composition, and may be the last for a while.
#[gpui::test]
fn a_composition_dropped_as_the_bar_moves_is_told_in_that_frame(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.with(|window, _, cx| {
        window.open_rename();
        cx.notify();
    });
    shown.compose("ni");
    shown.bar_is("side");
    shown.with(|window, _, _| {
        assert!(window.ime.marked_range_utf16().is_none());
        assert!(!window.composition_dropped);
    });
}
