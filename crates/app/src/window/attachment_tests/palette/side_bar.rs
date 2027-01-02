//! The bar down the side (`put-the-bar-on-the-side` R2, R7, R9 and R19), in a window that draws
//! and dispatches for real, over a server that answers only when it is told to.

use gpui::{Bounds, Pixels};
use steg_sdk::{ApiError, ErrorCode};

use super::tabs_scroll::{FRAME, JUST_GOING_ON, PAUSE, report_the_wheel, target};
use super::*;
use crate::bar_setting::{self, BarPosition};
use crate::rename::Thing;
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

/// Where a row's x is: the last of its two places.
fn end_place(shown: &mut Shown, row: &'static str) -> gpui::Point<Pixels> {
    let row = shown.drawn_at(row).expect(row);
    gpui::point(row.right() - px(15.0), row.center().y)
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

/// R20: an open field goes with its name to the side bar, and "Session: Rename" opens one there.
#[gpui::test]
fn a_name_field_stays_open_and_opens_with_the_side_bar(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.with(|window, _, cx| {
        window.open_rename();
        cx.notify();
    });
    shown.bar_is("side");
    let field = shown.drawn_at("name-field").expect("the field");
    let tab = shown.drawn_at("side-tab-1").expect("its tab");
    assert!(tab.contains(&field.center()), "{field:?} in {tab:?}");
    // It still takes every key, until Escape.
    shown.press("x", false);
    shown.assert_nothing_reached_a_pane();
    shown.press("escape", false);
    shown.let_go("escape");
    assert_eq!(shown.drawn_at("name-field"), None);
    shown.assert_the_next_key_reaches_the_pane();

    shown.with(|window, _, cx| {
        window.open_session_rename();
        cx.notify();
    });
    let field = shown.drawn_at("name-field").expect("the field");
    let row = shown.drawn_at("side-session-1").expect("the open session");
    assert!(row.contains(&field.center()), "{field:?} in {row:?}");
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
        // Below the lights' strip too: the whole of it is empty bar (R15).
        later.drag(100.0, 300.0);
        assert_eq!(later.asked.take(), [TitleBarAction::Move]);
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

fn closed(method: &str, target: String, is_forced: bool) -> Sent {
    let mut params = Map::from_iter([("target".to_owned(), json!(target))]);
    if is_forced {
        params.insert("force".to_owned(), json!(true));
    }
    Sent::Call(method.to_owned(), params)
}

/// With the side bar, the x of `row` clicked and the question it brings long enough there to be
/// answered.
fn asked_by_the_x<'a>(row: &'static str, cx: &'a mut TestAppContext) -> Shown<'a> {
    let mut shown = with_side_bar(cx);
    let x = end_place(&mut shown, row);
    shown.point_and_click(x);
    shown.later();
    shown
}

const ROWS: [(&str, u64, &str); 2] = [
    ("side-session-1", 1, "End session: session 1"),
    ("side-session-2", 2, "End session: session 2"),
];

/// R11: the open session and another, kept and then ended.
#[gpui::test]
fn the_x_of_a_row_asks_and_ends_that_session_alone(cx: &mut TestAppContext) {
    for (row, id, title) in ROWS {
        let mut shown = asked_by_the_x(row, cx);
        assert_eq!(shown.question().as_deref(), Some(title));
        // "Keep the session" is selected.
        shown.press("enter", false);
        assert_eq!(shown.question(), None);
        assert_eq!(shown.closes(), [], "{row}");

        let x = end_place(&mut shown, row);
        shown.point_and_click(x);
        assert_eq!(shown.question().as_deref(), Some(title));
        assert_eq!(shown.closes(), [], "nothing is ended by asking");
        shown.later();
        shown.press("down", false);
        shown.press("enter", false);
        let ended = closed("session.close", session(id).to_string(), true);
        assert_eq!(shown.closes(), [ended], "{row}");
        let open = shown.with(|window, _, _| attachment_of(&mut window.phase).session_id);
        assert_eq!(open, session(1));
    }
}

/// The question reads the row's own session, and its count is what goes to the server.
#[gpui::test]
fn the_question_about_another_session_counts_that_sessions_programs(cx: &mut TestAppContext) {
    let mut shown = asked_by_the_x("side-session-2", cx);
    shown.forget_the_lists();
    let mut tab = tab_record(1, side_by_side(), 1);
    tab.id = TabId::from_raw(9);
    let tabs = serde_json::to_value([tab]).expect("tabs serialise");
    shown.answer("tab.list", Response::Ok(tabs));
    let panes = [caption::tests::record(1, "shell")].map(|record| steg_sdk::PaneRecord {
        blocks_close: Some(false),
        ..record
    });
    shown.read(&panes);
    shown.press("down", false);
    shown.press("enter", false);
    let ended = closed("session.close", session(2).to_string(), false);
    assert_eq!(shown.closes(), [ended]);
}

#[gpui::test]
fn the_question_goes_when_its_session_ends_by_itself(cx: &mut TestAppContext) {
    for (row, id, _) in ROWS {
        let mut shown = asked_by_the_x(row, cx);
        shown.event(TreeEvent::SessionClosed { id: session(id) });
        assert_eq!(shown.question(), None, "{row}");
        assert_eq!(shown.closes(), [], "{row}");
    }
}

#[gpui::test]
fn a_double_click_on_an_x_and_a_held_return_answer_nothing(cx: &mut TestAppContext) {
    let mut shown = with_side_bar(cx);
    let x = end_place(&mut shown, "side-session-2");
    shown.point_and_click(x);
    shown.later();
    shown.click(x.x.as_f32(), x.y.as_f32(), 2);
    shown.press("enter", true);
    assert!(shown.question().is_some());
    assert_eq!(shown.closes(), []);
}

/// The open session has ended and none is open: the other rows still ask.
#[gpui::test]
fn with_no_session_open_the_x_of_a_row_still_asks(cx: &mut TestAppContext) {
    let mut shown = Shown::of(first_session_ended(&[session_record(2, 2)]), cx);
    shown.bar_is("side");
    let x = end_place(&mut shown, "side-session-2");
    shown.point_and_click(x);
    assert_eq!(shown.question().as_deref(), Some("End session: session 2"));
    shown.later();
    shown.press("down", false);
    shown.press("enter", false);
    // No pane is left to type a mark at, so the calls are read up to the close.
    let ended = closed("session.close", session(2).to_string(), true);
    loop {
        let sent = shown.server.next();
        if matches!(&sent, Sent::Call(method, _) if method == "session.close") {
            assert_eq!(sent, ended);
            break;
        }
    }
}

/// The rows stay as they are until the new session's tabs have come, so a second press lands on
/// what the first did.
#[gpui::test]
fn the_rows_do_not_move_before_the_new_sessions_tabs_arrive(cx: &mut TestAppContext) {
    let mut shown = with_side_bar(cx);
    let places = |shown: &mut Shown| {
        [
            "side-session-1",
            "side-tab-1",
            "side-tab-5",
            "side-session-2",
        ]
        .map(|row| shown.drawn_at(row))
    };
    let before = places(&mut shown);
    shown.click_on("side-session-2");
    assert_eq!(places(&mut shown), before);
    shown.methods();
    shown.click_on("side-session-2");
    assert_eq!(shown.methods(), Vec::<String>::new());
}

/// R10: every key and palette action for sessions and tabs sends the same from either bar.
#[gpui::test]
fn each_session_and_tab_key_does_the_same_with_either_bar(cx: &mut TestAppContext) {
    let keys = [
        "cmd-t",
        "cmd-n",
        "cmd-w",
        "cmd-1",
        "cmd-2",
        "cmd-shift-[",
        "cmd-shift-]",
        "cmd-ctrl-up",
        "cmd-ctrl-down",
    ];
    let rows = [
        "tab: new",
        "tab: close",
        "session: new",
        "session: end",
        "session: rename",
        "session: set colour",
    ];
    let done = |shown: &mut Shown| {
        let asks = shown.with(|window, _, _| window.phase.palette()?.asks());
        let (sent, _, wanted) = done_in(shown);
        (sent, wanted, asks)
    };
    for key in keys {
        let [top, side] = ["top", "side"].map(|bar| {
            let mut shown = Shown::new(cx);
            shown.bar_is(bar);
            shown.methods();
            shown.press(key, false);
            done(&mut shown)
        });
        assert_eq!(side, top, "{key}");
    }
    for row in rows {
        let [top, side] = ["top", "side"].map(|bar| {
            let mut shown = Shown::new(cx);
            shown.bar_is(bar);
            shown.methods();
            shown.press("cmd-shift-p", false);
            shown.commit(row);
            shown.press("enter", false);
            done(&mut shown)
        });
        assert_eq!(side, top, "{row}");
    }
}

/// R10: a double click does on a button of the side bar what it does on the top bar's.
#[gpui::test]
fn the_rest_of_a_double_click_does_nothing_on_the_side_bars_buttons(cx: &mut TestAppContext) {
    for (control, method) in [
        ("side-new-session", "session.new"),
        ("side-slot-1", "tab.close"),
    ] {
        let mut shown = with_side_bar(cx);
        let at = shown.drawn_at(control).expect(control).center();
        shown.point_and_click(at);
        shown.click(at.x.as_f32(), at.y.as_f32(), 2);
        assert_eq!(shown.methods(), [method], "{control}");
    }
}

/// R10: a refused close of a tab asks, as from the top bar, and Close anyway forces it.
#[gpui::test]
fn closing_a_running_tab_from_its_row_asks_first(cx: &mut TestAppContext) {
    let mut shown = with_side_bar(cx);
    let slot = shown.drawn_at("side-slot-1").expect("the slot").center();
    shown.point_and_click(slot);
    shown.answer(
        "tab.close",
        Response::Error(ApiError::new(ErrorCode::ProgramRunning, "running")),
    );
    let running = steg_sdk::PaneRecord {
        blocks_close: Some(true),
        ..caption::tests::record(1, "make")
    };
    shown.read(&[running]);
    shown.later();
    shown.methods();
    shown.press("down", false);
    shown.press("enter", false);
    assert_eq!(shown.closes(), [closed("tab.close", target_of(1), true)]);
}

/// Twelve sessions and the first one's twenty tabs, in a window 400px high: forty rows would not
/// fit, and these thirty-two do not either.
fn a_long_list(cx: &mut TestAppContext) -> Shown<'_> {
    let (mut phase, server) = attached(Layout::Pane(pane(1)), 1);
    let attachment = attachment_of(&mut phase);
    attachment.sessions = (1..=12).map(|id| session_record(id, id)).collect();
    attachment.tabs = (1..=20)
        .map(|tab| tab_record(tab, Layout::Pane(pane(1)), 1))
        .collect();
    let mut shown = Shown::of((phase, server), cx);
    shown.cx.simulate_resize(gpui::size(px(900.0), px(400.0)));
    shown.with(|window, gpui_window, _| window.on_resize(gpui_window));
    shown.bar_is("side");
    shown.methods();
    shown
}

impl Shown<'_> {
    fn scroll_rows(&mut self, by: f32) {
        self.dispatch(PlatformInput::Scroll(ScrollEvent {
            position: gpui::point(px(100.0), px(200.0)),
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(by))),
            ..ScrollEvent::default()
        }));
    }

    fn assert_row_is_whole(&mut self, row: &'static str) {
        let seen = self.drawn_at("side-rows").expect("the rows");
        let row = self.drawn_at(row).expect(row);
        assert!(
            row.top() >= seen.top() && row.bottom() <= seen.bottom(),
            "{row:?} in {seen:?}"
        );
    }
}

/// R12: the rows scroll under the buttons and header, which stay, and none shrinks.
#[gpui::test]
fn a_scroll_moves_the_rows_and_leaves_the_buttons(cx: &mut TestAppContext) {
    let mut shown = a_long_list(cx);
    let seen = shown.drawn_at("side-rows").expect("the rows");
    assert_eq!(
        (seen.top(), seen.bottom()),
        (px(102.0), px(390.0)),
        "the room the column is told it has"
    );
    let buttons = shown.drawn_at("side-palette");
    let first = shown.drawn_at("side-session-1").expect("the first row");
    assert_eq!(first.top(), seen.top());
    shown.point_to(gpui::point(px(100.0), px(200.0)));
    shown.scroll_rows(-100.0);
    let moved = shown.drawn_at("side-session-1").expect("the first row");
    assert_eq!(moved.top(), seen.top() - px(100.0));
    assert_eq!(moved.size.height, px(30.0));
    assert_eq!(shown.drawn_at("side-palette"), buttons);

    // To the end, and no further.
    shown.scroll_rows(-9000.0);
    let last = shown.drawn_at("side-session-12").expect("the last row");
    assert_eq!(last.bottom(), seen.bottom());

    // What cannot be seen cannot be clicked: the first row is behind the header.
    shown.click(100.0, 80.0, 1);
    assert_eq!(shown.methods(), Vec::<String>::new());

    // Once the pointer leaves the bar the current tab is brought back.
    shown.point_to(gpui::point(px(500.0), px(200.0)));
    shown.assert_row_is_whole("side-tab-1");
}

/// A point over the fifth row seen, and over the pane at the same height.
const OVER_ROW: (f32, f32) = (100.0, 245.0);
const BESIDE_ROW: (f32, f32) = (500.0, 245.0);

fn at((x, y): (f32, f32)) -> gpui::Point<Pixels> {
    gpui::point(px(x), px(y))
}

impl Shown<'_> {
    fn side_tab(&mut self, tab: u64) -> Bounds<Pixels> {
        let name: &'static str = format!("side-tab-{tab}").leak();
        self.drawn_at(name).expect(name)
    }

    fn assert_tab_is_whole(&mut self, tab: u64) {
        let name: &'static str = format!("side-tab-{tab}").leak();
        self.assert_row_is_whole(name);
    }

    fn tab_is_out_of_view(&mut self, tab: u64) -> bool {
        let seen = self.drawn_at("side-rows").expect("the rows");
        let row = self.side_tab(tab);
        row.bottom() <= seen.top() || row.top() >= seen.bottom()
    }

    fn wheel_rows(&mut self, x: f32, by: f32, phase: TouchPhase, after: Duration) {
        let clock = &self.clock.0;
        clock.set(clock.get() + after);
        self.dispatch(PlatformInput::Scroll(ScrollEvent {
            position: at((x, OVER_ROW.1)),
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(by))),
            touch_phase: phase,
            ..ScrollEvent::default()
        }));
    }

    /// The server says that `tab` is current, of `count` there are in the long list.
    fn long_list_becomes_current(&mut self, tab: u64, count: u64) {
        let server = &mut self.server;
        self.window.update(self.cx, |window, cx| {
            window.phase.handle_tree_event(&TreeEvent::TabFocused {
                session: session(1),
                tab: TabId::from_raw(tab),
                pane: pane(1),
            });
            while server.next() != list_sessions() {}
            let sessions: Vec<_> = (1..=12).map(|id| session_record(id, id)).collect();
            let mut sessions = serde_json::to_value(sessions).expect("sessions");
            sessions[0]["current_tab"] = json!(TabId::from_raw(tab));
            server.answer(&mut window.phase, "session.list", Response::Ok(sessions));
            assert_eq!(server.next(), list_tabs());
            let tabs: Vec<_> = (1..=count)
                .map(|tab| tab_record(tab, Layout::Pane(pane(1)), 1))
                .collect();
            server.list(&mut window.phase, &tabs);
            assert_eq!(
                attachment_of(&mut window.phase).tab_id,
                TabId::from_raw(tab)
            );
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    /// The tabs drawn as under the pointer, of the long list's twenty.
    fn highlighted_rows(&mut self) -> Vec<u64> {
        self.with(|window, _, _| {
            let is_over = |tab: &u64| {
                let spot = crate::tabs::Spot::Tab(TabId::from_raw(*tab));
                window.tab_pointer.is_over(spot)
            };
            (1..=20).filter(is_over).collect()
        })
    }
}

/// R12: the pointer is still over the bar, which holds back only the tab already brought in.
#[gpui::test]
fn a_tab_chosen_by_key_while_out_of_view_is_brought_into_it(cx: &mut TestAppContext) {
    let mut shown = a_long_list(cx);
    shown.point_to(at(OVER_ROW));
    shown.scroll_rows(-9000.0);
    assert!(shown.tab_is_out_of_view(5));
    shown.press("cmd-5", false);
    assert_eq!(shown.asked_for(), target(5));
    shown.long_list_becomes_current(5, 20);
    shown.assert_tab_is_whole(5);
}

/// R10: by a key and by the server alone, with the pointer on a pane and on the bar.
#[gpui::test]
fn whatever_makes_a_tab_current_shows_its_row_whole(cx: &mut TestAppContext) {
    let mut shown = a_long_list(cx);
    for pointer in [BESIDE_ROW, OVER_ROW] {
        shown.point_to(at(pointer));
        shown.press("cmd-{", false);
        assert_eq!(shown.asked_for(), target(20));
        shown.long_list_becomes_current(20, 20);
        shown.assert_tab_is_whole(20);
        shown.long_list_becomes_current(3, 20);
        shown.assert_tab_is_whole(3);
        // A new one, at the end.
        shown.long_list_becomes_current(21, 21);
        shown.assert_tab_is_whole(21);
        shown.long_list_becomes_current(1, 20);
        shown.assert_tab_is_whole(1);
    }
}

/// R10: a key moves the rows under the pointer, which then leaves the one it never seemed to
/// enter.
#[gpui::test]
fn a_row_a_key_brought_under_the_pointer_is_left_like_any_other(cx: &mut TestAppContext) {
    let mut shown = a_long_list(cx);
    let (x, y) = OVER_ROW;
    shown.point_to(at(OVER_ROW));
    shown.press("cmd-{", false);
    shown.long_list_becomes_current(20, 20);
    let under = shown.highlighted_rows();
    assert_eq!(under.len(), 1);
    assert!(shown.side_tab(under[0]).contains(&at(OVER_ROW)));
    // Straight to the header, which is on no row.
    shown.point_to(at((x, 90.0)));
    assert!(shown.highlighted_rows().is_empty());

    shown.point_to(at(OVER_ROW));
    shown.press("cmd-}", false);
    shown.long_list_becomes_current(1, 20);
    shown.press("cmd-{", false);
    shown.long_list_becomes_current(20, 20);
    let under = shown.highlighted_rows();
    assert_eq!(under.len(), 1);
    shown.point_to(at((x + 1.0, y)));
    assert_eq!(shown.highlighted_rows(), under);
    shown.point_to(at((x, y + 32.0)));
    assert_eq!(shown.highlighted_rows(), [under[0] + 1]);

    shown.press("cmd-}", false);
    shown.long_list_becomes_current(1, 20);
    let under = shown.highlighted_rows();
    assert_eq!(under.len(), 1);
    assert!(shown.side_tab(under[0]).contains(&at((x, y + 32.0))));
    shown.point_to(at(BESIDE_ROW));
    assert!(shown.highlighted_rows().is_empty());
}

/// R10: once with the pointer used last, and once with the keyboard, after which GPUI itself
/// says nothing of what the pointer is on.
#[gpui::test]
fn the_row_that_comes_under_a_resting_pointer_is_highlighted_and_closes(cx: &mut TestAppContext) {
    for key in [None, Some("x")] {
        let mut shown = a_long_list(cx);
        let slot = shown.drawn_at("side-slot-4").expect("the slot").center();
        shown.point_to(slot);
        assert_eq!(shown.highlighted_rows(), [4]);
        if let Some(key) = key {
            shown.press(key, false);
        }
        shown.wheel_rows(slot.x.as_f32(), -64.0, TouchPhase::Started, FRAME);
        assert_eq!(shown.highlighted_rows(), [6], "{key:?}");
        // The gap between two rows comes under it, and then the row again.
        shown.wheel_rows(slot.x.as_f32(), -15.0, TouchPhase::Started, FRAME);
        assert!(shown.highlighted_rows().is_empty(), "{key:?}");
        shown.wheel_rows(slot.x.as_f32(), 15.0, TouchPhase::Started, FRAME);
        assert_eq!(shown.highlighted_rows(), [6], "{key:?}");
        shown.click(slot.x.as_f32(), slot.y.as_f32(), 1);
        let closed = loop {
            if let Sent::Call(method, params) = shown.server.next()
                && method == "tab.close"
            {
                break params["target"].clone();
            }
        };
        assert_eq!(closed, json!(target_of(6)), "{key:?}");
        shown.point_to(at((500.0, slot.y.as_f32())));
        assert!(shown.highlighted_rows().is_empty(), "{key:?}");
    }
}

/// R10.
#[gpui::test]
fn the_rest_of_a_scroll_does_not_hide_a_row_that_has_just_become_current(cx: &mut TestAppContext) {
    let mut shown = a_long_list(cx);
    let x = OVER_ROW.0;
    shown.point_to(at(OVER_ROW));
    shown.wheel_rows(x, -300.0, TouchPhase::Started, FRAME);
    shown.long_list_becomes_current(2, 20);
    shown.assert_tab_is_whole(2);
    let row = shown.side_tab(2);
    for _ in 0..5 {
        shown.wheel_rows(x, -30.0, TouchPhase::Moved, JUST_GOING_ON);
        assert_eq!(shown.side_tab(2), row);
    }
    shown.wheel_rows(x, -300.0, TouchPhase::Moved, PAUSE);
    assert!(
        shown.tab_is_out_of_view(2),
        "a scroll of its own moves them"
    );
}

/// R15: where there is no row or button, a drag moves the window and a double click is a title
/// bar's.
#[gpui::test]
fn empty_side_bar_moves_the_window_and_takes_a_double_click(cx: &mut TestAppContext) {
    let mut shown = with_side_bar(cx);
    for (x, y) in [
        (150.0, 20.0),  // the lights' strip
        (40.0, 52.0),   // beside the buttons
        (60.0, 90.0),   // the header's word
        (100.0, 600.0), // below the rows
        (5.0, 120.0),   // the padding beside a row
    ] {
        shown.drag(x, y);
        assert_eq!(shown.asked.take(), [TitleBarAction::Move], "{x}, {y}");
        shown.click(x, y, 1);
        shown.click(x, y, 2);
        assert_eq!(
            shown.asked.take(),
            [TitleBarAction::DoubleClick],
            "{x}, {y}"
        );
    }
    shown.assert_nothing_reached_a_pane();
    shown.assert_the_next_key_reaches_the_pane();
}

impl Shown<'_> {
    fn drag(&mut self, x: f32, y: f32) {
        self.dispatch(PlatformInput::MouseDown(left_press(x, y)));
        self.dispatch(PlatformInput::MouseMove(gpui::MouseMoveEvent {
            position: gpui::point(px(500.0), px(300.0)),
            pressed_button: Some(MouseButton::Left),
            ..gpui::MouseMoveEvent::default()
        }));
        self.dispatch(PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position: gpui::point(px(500.0), px(300.0)),
            ..MouseUpEvent::default()
        }));
    }
}

#[gpui::test]
fn no_row_or_button_of_the_side_bar_moves_the_window(cx: &mut TestAppContext) {
    type Place = fn(&mut Shown<'_>) -> gpui::Point<Pixels>;
    fn middle(shown: &mut Shown<'_>, control: &'static str) -> gpui::Point<Pixels> {
        shown.drawn_at(control).expect(control).center()
    }
    let places: [(&str, Place); 9] = [
        ("the palette's button", |shown| {
            middle(shown, "side-palette")
        }),
        ("new session", |shown| middle(shown, "side-new-session")),
        ("the open row's name", |shown| {
            middle(shown, "side-session-1")
        }),
        ("a closed row", |shown| middle(shown, "side-session-2")),
        ("new tab", |shown| shown.new_tab_place("side-session-1")),
        ("the open row's x", |shown| {
            end_place(shown, "side-session-1")
        }),
        ("a closed row's x", |shown| {
            end_place(shown, "side-session-2")
        }),
        ("a tab's name", |shown| middle(shown, "side-tab-5")),
        ("a tab's close button", |shown| middle(shown, "side-slot-5")),
    ];
    for (name, place) in places {
        let mut shown = with_side_bar(cx);
        let at = place(&mut shown);
        shown.point_to(at);
        shown.drag(at.x.as_f32(), at.y.as_f32());
        assert_eq!(shown.asked.take(), [], "{name}");
        shown.click(at.x.as_f32(), at.y.as_f32(), 1);
        shown.click(at.x.as_f32(), at.y.as_f32(), 2);
        assert_eq!(shown.asked.take(), [], "{name}");
    }
}

/// Empty side bar below the rows, outside the palette's box.
const EMPTY: (f32, f32) = (100.0, 600.0);

/// R15: a press on the scrim over empty side bar closes the palette, and neither moves the window
/// nor is the first half of a double click.
#[gpui::test]
fn a_press_that_closes_the_palette_is_not_one_on_empty_side_bar(cx: &mut TestAppContext) {
    let mut shown = with_side_bar(cx);
    let (x, y) = EMPTY;
    shown.press("cmd-p", false);
    shown.drag(x, y);
    assert_eq!(shown.typed(), None);
    shown.dispatch(PlatformInput::MouseDown(MouseDownEvent {
        click_count: 2,
        ..left_press(x, y)
    }));
    assert_eq!(shown.asked.take(), []);
}

/// R10 and R15: the tab goes as it does when a key closes it, and nothing says the button came up.
#[gpui::test]
fn a_tab_closed_while_its_row_is_pressed_does_not_stop_the_next_drag(cx: &mut TestAppContext) {
    let mut shown = with_side_bar(cx);
    let row = shown.drawn_at("side-tab-1").expect("the tab").center();
    shown.point_to(row);
    shown.dispatch(PlatformInput::MouseDown(left_press(
        row.x.as_f32(),
        row.y.as_f32(),
    )));
    shown.with(|window, _, cx| {
        attachment_of(&mut window.phase).tabs.remove(0);
        cx.notify();
    });
    assert_eq!(shown.drawn_at("side-tab-1"), None);
    let spot = crate::tabs::Spot::Tab(TabId::from_raw(1));
    assert!(shown.with(|window, _, _| window.tab_pointer.is_held(spot)));
    shown.drag(EMPTY.0, EMPTY.1);
    assert_eq!(shown.asked.take(), [TitleBarAction::Move]);
}

/// R10: the first click brings a cut row into view, with its close button or its name under the
/// pointer. The second click renames the tab if it is on the name (R20), and opens nothing on the
/// button.
#[gpui::test]
fn a_double_click_on_a_cut_row_closes_nothing(cx: &mut TestAppContext) {
    for on_close in [true, false] {
        let mut shown = a_long_list(cx);
        let seen = shown.drawn_at("side-rows").expect("the rows");
        // Of tab 12 only its first 15 pixels are seen, and then all 30.
        let by = shown.side_tab(12).top() + px(15.0) - seen.bottom();
        shown.point_to(at(OVER_ROW));
        shown.scroll_rows(-by.as_f32());
        let x = if on_close {
            shown.drawn_at("side-slot-12").expect("the slot").center().x
        } else {
            px(OVER_ROW.0)
        };
        let point = gpui::point(x, seen.bottom() - px(13.0));
        shown.point_and_click(point);
        assert_eq!(shown.asked_for(), target(12));
        shown.long_list_becomes_current(12, 20);
        shown.assert_tab_is_whole(12);
        assert!(shown.side_tab(12).contains(&point), "{on_close}");
        if on_close {
            let slot = shown.drawn_at("side-slot-12").expect("the slot");
            assert!(slot.contains(&point), "the button is under the pointer");
        }
        shown.click(point.x.as_f32(), point.y.as_f32(), 2);
        let sent = shown.methods();
        assert!(
            !sent.contains(&"tab.close".to_owned()),
            "{on_close}: {sent:?}"
        );
        let named = (!on_close).then(|| Thing::Tab {
            session: session(1),
            tab: TabId::from_raw(12),
        });
        let open = shown.with(|window, _, _| window.renaming.thing());
        assert_eq!(open, named, "{on_close}");
    }
}

/// The long list, with the program in its pane told of the wheel.
fn a_long_list_with_the_wheel_reported(cx: &mut TestAppContext) -> Shown<'_> {
    let mut shown = a_long_list(cx);
    shown.with(|window, _, _| report_the_wheel(&mut window.phase, 1));
    shown
}

/// R10: over the rows, and over the empty side bar around them, where nothing moves.
#[gpui::test]
fn a_scroll_that_began_over_the_side_bar_does_not_go_on_in_a_pane(cx: &mut TestAppContext) {
    for y in [OVER_ROW.1, 20.0, 90.0, 395.0] {
        for (next, after) in [(TouchPhase::Started, FRAME), (TouchPhase::Moved, PAUSE)] {
            let mut shown = a_long_list_with_the_wheel_reported(cx);
            shown.dispatch(PlatformInput::Scroll(ScrollEvent {
                position: at((OVER_ROW.0, y)),
                delta: gpui::ScrollDelta::Pixels(at((0.0, -30.0))),
                touch_phase: TouchPhase::Started,
                ..ScrollEvent::default()
            }));
            for _ in 0..5 {
                shown.wheel_rows(BESIDE_ROW.0, -30.0, TouchPhase::Moved, JUST_GOING_ON);
                shown.assert_nothing_reached_a_pane();
            }
            shown.wheel_rows(BESIDE_ROW.0, -30.0, next, after);
            assert_ne!(shown.reached(), [], "{y} {next:?}");
        }
    }
}

/// R10.
#[gpui::test]
fn a_scroll_that_began_over_a_pane_does_not_go_on_in_the_side_bar(cx: &mut TestAppContext) {
    for (next, after) in [(TouchPhase::Started, FRAME), (TouchPhase::Moved, PAUSE)] {
        let mut shown = a_long_list_with_the_wheel_reported(cx);
        let first = shown.side_tab(1);
        shown.wheel_rows(BESIDE_ROW.0, -30.0, TouchPhase::Started, FRAME);
        assert_ne!(shown.reached(), []);
        for _ in 0..5 {
            shown.wheel_rows(OVER_ROW.0, -30.0, TouchPhase::Moved, JUST_GOING_ON);
            assert_eq!(shown.side_tab(1), first);
        }
        shown.wheel_rows(OVER_ROW.0, -30.0, next, after);
        assert_eq!(shown.side_tab(1).top(), first.top() - px(30.0), "{next:?}");
    }
}

impl Shown<'_> {
    /// The value of every `setting.set` of the bar's position sent and not read yet.
    fn positions_sent(&mut self) -> Vec<Value> {
        self.with(|window, _, _| mark(&mut window.phase));
        let mut values = Vec::new();
        loop {
            match self.server.next() {
                Sent::Typed { bytes, .. } if bytes == b"mark" => return values,
                Sent::Call(method, params) => {
                    assert_eq!(method, "setting.set");
                    assert_eq!(params["target"], json!(bar_setting::NAME));
                    values.push(params["value"].clone());
                }
                typed @ Sent::Typed { .. } => panic!("{typed:?} reached a pane"),
            }
        }
    }

    fn type_into_the_palette(&mut self, text: &str) {
        self.with(|window, _, cx| {
            window.phase.palette_mut().expect("a palette").insert(text);
            cx.notify();
        });
    }
}

/// A window whose server has the setting, at `value`, with nothing unread.
fn with_bar_at<'a>(value: &str, cx: &'a mut TestAppContext) -> Shown<'a> {
    let mut shown = Shown::new(cx);
    shown.bar_is(value);
    shown.methods();
    shown
}

const POSITIONS: [(&str, &str, &str); 2] = [
    ("top", "move-bar-button", "side"),
    ("side", "side-move-bar", "top"),
];

/// R4: the button asks for the other position, and the bar waits for the server to say so.
#[gpui::test]
fn a_click_on_the_bars_button_asks_to_move_it(cx: &mut TestAppContext) {
    for (at, button, other) in POSITIONS {
        let mut shown = with_bar_at(at, cx);
        shown.click_on(button);
        assert_eq!(shown.positions_sent(), [json!(other)], "{at}");
        assert!(shown.drawn_at(button).is_some(), "not before the event");
    }
}

/// R4 and R5: just before the palette's button in each bar, 30px and 24px square.
#[gpui::test]
fn the_button_is_just_before_the_palettes(cx: &mut TestAppContext) {
    for (at, button, palette, size, gap) in [
        ("top", "move-bar-button", "palette-button", 30.0, 6.0),
        ("side", "side-move-bar", "side-palette", 24.0, 4.0),
    ] {
        let mut shown = with_bar_at(at, cx);
        let button = shown.drawn_at(button).expect(button);
        let palette = shown.drawn_at(palette).expect(palette);
        assert_eq!(button.size, gpui::size(px(size), px(size)), "{at}");
        assert_eq!(palette.left(), button.right() + px(gap), "{at}");
    }
}

/// R5: the action, and the step after the settings row.
#[gpui::test]
fn the_palette_moves_the_bar_by_its_action_and_by_its_step(cx: &mut TestAppContext) {
    for (at, _, other) in POSITIONS {
        let mut shown = with_bar_at(at, cx);
        shown.press("cmd-shift-p", false);
        shown.methods();
        shown.type_into_the_palette("bar: move");
        shown.press("enter", false);
        assert!(!shown.with(|window, _, _| is_open(&window.phase)));
        assert_eq!(shown.positions_sent(), [json!(other)], "{at}");

        // The step, choosing the one that is not in force.
        shown.press("cmd-shift-p", false);
        shown.methods();
        shown.type_into_the_palette("bar position");
        shown.press("enter", false);
        if other == "side" {
            shown.press("down", false);
        }
        shown.press("enter", false);
        assert_eq!(shown.positions_sent(), [json!(other)], "{at}");
    }
}

/// R6: `startup.rs` gives no position for a server whose `setting.list` has no `bar-position`,
/// which is what this window has.
#[gpui::test]
fn without_the_setting_there_is_the_top_bar_and_nothing_to_move_it_with(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    assert!(shown.drawn_at("tabs").is_some());
    assert!(shown.drawn_at("palette-button").is_some());
    assert_eq!(shown.drawn_at("move-bar-button"), None);
    assert_eq!(shown.drawn_at("side-bar"), None);
    shown.press("cmd-shift-p", false);
    shown.type_into_the_palette("bar");
    let rows = shown.with(|window, _, _| window.phase.palette().map(Palette::row_count));
    assert_eq!(rows, Some(0));
}
