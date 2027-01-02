//! Renaming a tab where its name is: what opens the field, that nothing typed reaches a program
//! while it is open or the keyboard is held, and what closes it.

use gpui::{
    Modifiers, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, TestAppContext, point,
    px,
};

use super::palette::Shown;
use super::*;
use crate::actions::Action;
use crate::client::ClientEvent;
use crate::rename::{Renaming, Thing};
use crate::strip::TitleBarAction;
use crate::window::{ClipboardItem, tab_target};

/// Session 1 with its two panes side by side in tab 1, shown, and tab 5.
fn window() -> (Phase, FakeServer) {
    let (mut phase, server) = two_sessions();
    attachment_of(&mut phase)
        .tabs
        .push(tab_record(5, Layout::Pane(pane(5)), 5));
    (phase, server)
}

/// Opens the field as a person does, with "Tab: Rename" in the palette.
fn open(shown: &mut Shown) {
    shown.press("cmd-shift-p", false);
    for letter in ["r", "e", "n", "a", "m"] {
        shown.press(letter, false);
    }
    shown.press("enter", false);
    shown.let_go("enter");
    assert_eq!(name(shown).as_deref(), Some("tab 1"));
}

fn opened(cx: &mut TestAppContext) -> Shown<'_> {
    let mut shown = Shown::of(window(), cx);
    open(&mut shown);
    shown
}

/// What the field holds, if it is open.
fn name(shown: &mut Shown) -> Option<String> {
    shown.with(|window, _, _| window.renaming.field().map(|field| field.text().to_owned()))
}

fn is_closed(shown: &mut Shown) -> bool {
    shown.with(|window, _, _| window.renaming.is_closed())
}

fn is_held(shown: &mut Shown) -> bool {
    shown.with(|window, _, _| matches!(window.renaming, Renaming::KeyboardHeld { .. }))
}

/// The calls sent since they were last read.
fn calls(shown: &mut Shown) -> Vec<String> {
    let server = &mut shown.server;
    shown.window.update(shown.cx, |window, _| {
        mark(&mut window.phase);
        let (calls, _) = server.calls_until_typed();
        calls.into_iter().map(|(method, _)| method).collect()
    })
}

fn hear(shown: &mut Shown, event: ClientEvent) {
    shown.with(|window, _, cx| window.handle_client_event(event, cx));
}

fn paste(shown: &mut Shown, text: &str) {
    shown
        .cx
        .write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
    shown.press("cmd-v", false);
}

#[gpui::test]
fn the_palette_opens_the_field_on_the_current_tab_with_its_name_selected(cx: &mut TestAppContext) {
    let mut shown = opened(cx);
    let selection = shown.with(|window, _, _| {
        window
            .renaming
            .field()
            .map(|field| (field.selection(), field.text().len()))
    });
    assert_eq!(selection, Some((0..5, 5)));
    let tab = shown.cx.debug_bounds("tab-1").expect("the tab is drawn");
    let field = shown
        .cx
        .debug_bounds("name-field")
        .expect("the field is drawn");
    assert!(tab.contains(&field.center()), "{field:?} in {tab:?}");
}

#[gpui::test]
fn a_tab_keeps_its_width_while_a_long_name_is_typed(cx: &mut TestAppContext) {
    let mut shown = Shown::of(window(), cx);
    let before = shown.cx.debug_bounds("tab-1").expect("the tab is drawn");
    open(&mut shown);
    let field = shown.cx.debug_bounds("name-field").expect("the field");
    for _ in 0..20 {
        shown.commit("a long name ");
    }
    assert_eq!(shown.cx.debug_bounds("tab-1"), Some(before));
    assert_eq!(shown.cx.debug_bounds("name-field"), Some(field));
}

#[gpui::test]
fn with_no_session_open_the_action_does_nothing(cx: &mut TestAppContext) {
    let mut shown = Shown::of(window(), cx);
    shown.with(|window, _, cx| {
        attachment_of(&mut window.phase).ended_name = Some("session 1".to_owned());
        window.run(Action::RenameTab, false, cx);
    });
    assert!(is_closed(&mut shown));
}

/// What is typed then is held for the tab on its way, and the one still shown is not the one meant.
#[gpui::test]
fn while_another_tab_is_on_its_way_the_action_does_nothing(cx: &mut TestAppContext) {
    let mut shown = Shown::of(window(), cx);
    shown.with(|window, _, cx| {
        window.phase.focus_tab(TabId::from_raw(5));
        window.run(Action::RenameTab, false, cx);
    });
    assert!(is_closed(&mut shown));
}

#[gpui::test]
fn a_tab_scrolled_away_is_brought_into_view(cx: &mut TestAppContext) {
    let (mut phase, server) = two_sessions();
    let tabs = &mut attachment_of(&mut phase).tabs;
    tabs.extend((2..30).map(|id| tab_record(id, Layout::Pane(pane(id)), id)));
    let mut shown = Shown::of((phase, server), cx);
    // The pointer stays over the bar, where the row does not move by itself.
    shown.dispatch(PlatformInput::MouseMove(MouseMoveEvent {
        position: point(px(300.0), px(20.0)),
        pressed_button: None,
        modifiers: Modifiers::none(),
    }));
    let is_seen = |shown: &mut Shown| {
        let row = shown.cx.debug_bounds("tabs").expect("the row");
        let tab = shown.cx.debug_bounds("tab-1").expect("the tab");
        row.contains(&tab.center())
    };
    shown.with(|window, _, cx| {
        window.tab_row.scroll(point(px(-600.0), px(0.0)));
        cx.notify();
    });
    assert!(!is_seen(&mut shown));
    shown.with(|window, _, cx| window.run(Action::RenameTab, false, cx));
    assert!(is_seen(&mut shown));
}

#[gpui::test]
fn nothing_typed_into_the_open_field_reaches_a_pane(cx: &mut TestAppContext) {
    let mut shown = opened(cx);
    calls(&mut shown);
    shown.press("a", false);
    shown.commit("b");
    assert_eq!(name(&mut shown).as_deref(), Some("ab"));
    shown.compose("ni");
    assert_eq!(name(&mut shown).as_deref(), Some("abni"));
    // The first Escape and the first Return end the composition only.
    for key in ["escape", "enter"] {
        shown.compose("ni");
        shown.press(key, false);
        shown.press(key, true);
        shown.let_go(key);
        assert!(name(&mut shown).is_some(), "{key}");
    }
    paste(&mut shown, " clip\nrm -rf /\n");
    assert!(name(&mut shown).is_some_and(|name| name.ends_with(" clip")));
    for key in ["cmd-w", "cmd-d", "cmd-t", "cmd-p", "ctrl-c", "tab", "up"] {
        shown.press(key, false);
        assert!(!shown.is_passed_on(key, false), "{key}");
    }
    for key in ["enter", "escape"] {
        shown.press(key, true);
    }
    assert!(name(&mut shown).is_some());
    assert_eq!(calls(&mut shown), Vec::<String>::new());
    shown.assert_nothing_reached_a_pane();
}

#[gpui::test]
fn an_unchanged_return_and_escape_close_it_send_nothing_and_are_spent(cx: &mut TestAppContext) {
    for key in ["enter", "escape"] {
        let mut shown = opened(cx);
        calls(&mut shown);
        if key == "escape" {
            shown.press("a", false);
        }
        shown.press(key, false);
        assert!(is_closed(&mut shown), "{key}");
        for _ in 0..3 {
            shown.press(key, true);
        }
        assert_eq!(calls(&mut shown), Vec::<String>::new(), "{key}");
        shown.assert_nothing_reached_a_pane();
        shown.let_go(key);
        shown.assert_the_next_key_reaches_the_pane();
    }
}

#[gpui::test]
fn what_is_renamed_going_away_holds_the_keyboard(cx: &mut TestAppContext) {
    let gone = [
        TreeEvent::TabClosed {
            id: TabId::from_raw(1),
        },
        TreeEvent::SessionClosed { id: session(1) },
    ];
    for event in gone {
        for release in ["enter", "escape", "press"] {
            let mut shown = opened(cx);
            shown.press("a", false);
            hear(&mut shown, ClientEvent::Tree(event.clone()));
            assert!(is_held(&mut shown));
            shown.press("b", false);
            shown.commit("c");
            shown.compose("d");
            paste(&mut shown, "e");
            shown.press("cmd-w", false);
            shown.press("enter", true);
            assert!(is_held(&mut shown));
            shown.assert_nothing_reached_a_pane();
            if release == "press" {
                shown.click(20.0, 100.0, 1);
            } else {
                // Return and Escape end a composition first.
                shown.press(release, false);
                shown.let_go(release);
                shown.press(release, false);
                shown.press(release, true);
            }
            assert!(is_closed(&mut shown), "{release}");
            shown.assert_nothing_reached_a_pane();
        }
    }
}

#[gpui::test]
fn a_lost_connection_holds_the_keyboard_until_the_person_acts(cx: &mut TestAppContext) {
    for release in ["enter", "escape", "press"] {
        let mut shown = opened(cx);
        hear(&mut shown, ClientEvent::Disconnected);
        assert!(is_held(&mut shown));
        shown.press("b", false);
        assert!(is_held(&mut shown));
        if release == "press" {
            shown.click(20.0, 100.0, 1);
        } else {
            shown.press(release, false);
        }
        assert!(is_closed(&mut shown), "{release}");
    }
}

#[gpui::test]
fn a_press_elsewhere_closes_the_field_and_goes_on(cx: &mut TestAppContext) {
    let mut shown = opened(cx);
    calls(&mut shown);
    shown.click(1400.0, 200.0, 1);
    assert!(is_closed(&mut shown));
    assert_eq!(calls(&mut shown), ["pane.focus"]);
}

#[gpui::test]
fn a_press_and_drag_on_the_field_leaves_it_open_and_the_window_where_it_is(
    cx: &mut TestAppContext,
) {
    let mut shown = opened(cx);
    calls(&mut shown);
    let field = shown.cx.debug_bounds("name-field").expect("the field");
    let at = field.center();
    let (x, y) = (f32::from(at.x), f32::from(at.y));
    shown.click(x, y, 1);
    shown.click(x, y, 2);
    shown.dispatch(PlatformInput::MouseDown(left_press(x, y)));
    shown.dispatch(PlatformInput::MouseMove(MouseMoveEvent {
        position: point(px(x + 100.0), px(y)),
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::none(),
    }));
    assert!(name(&mut shown).is_some());
    assert_eq!(*shown.asked.borrow(), []);
    assert_eq!(calls(&mut shown), Vec::<String>::new());
}

#[gpui::test]
fn a_change_of_tab_underneath_leaves_a_composition_alone(cx: &mut TestAppContext) {
    let mut shown = opened(cx);
    shown.compose("ni");
    shown.with(|window, _, cx| {
        window.minding_composition(|this| {
            attachment_of(&mut this.phase).tab_id = TabId::from_raw(5);
        });
        cx.notify();
    });
    assert!(shown.with(|window, _, _| window.ime.marked_range_utf16().is_some()));
}

#[gpui::test]
fn a_close_refused_while_the_field_is_open_asks_nothing(cx: &mut TestAppContext) {
    let mut shown = Shown::of(window(), cx);
    shown.with(|window, _, _| window.phase.close_tab(TabId::from_raw(5)));
    calls(&mut shown);
    open(&mut shown);
    let refused = Response::Error(steg_sdk::ApiError::new(
        steg_sdk::ErrorCode::ProgramRunning,
        "running",
    ));
    let event = shown.server.answered("tab.close", refused);
    hear(&mut shown, event);
    assert!(name(&mut shown).is_some());
    assert!(shown.with(|window, _, _| window.phase.palette().is_none()));
}

/// The calls sent since they were last read, with their parameters.
fn sent(shown: &mut Shown) -> Vec<(String, Value)> {
    let server = &mut shown.server;
    shown.window.update(shown.cx, |window, _| {
        mark(&mut window.phase);
        let mut calls = Vec::new();
        while let Sent::Call(method, params) = server.next() {
            calls.push((method, Value::Object(params)));
        }
        calls
    })
}

fn answer(shown: &mut Shown, method: &str, response: Response) {
    let event = shown.server.answered(method, response);
    hear(shown, event);
}

fn refused() -> Response {
    Response::Error(steg_sdk::ApiError::new(
        steg_sdk::ErrorCode::BadRequest,
        "a label may not hold '.'",
    ))
}

fn label_tab(shown: &mut Shown, label: &str) {
    shown.with(|window, _, _| {
        attachment_of(&mut window.phase).tabs[0].label = Some(label.to_owned());
    });
}

/// Opens the field on tab 1 labelled "build".
fn opened_labelled(cx: &mut TestAppContext) -> Shown<'_> {
    let mut shown = Shown::of(window(), cx);
    label_tab(&mut shown, "build");
    shown.with(|window, _, cx| window.run(Action::RenameTab, false, cx));
    calls(&mut shown);
    shown
}

#[gpui::test]
fn return_sends_the_name_for_the_tab_the_field_opened_on(cx: &mut TestAppContext) {
    let mut shown = opened_labelled(cx);
    shown.commit("  logs ");
    shown.with(|window, _, _| attachment_of(&mut window.phase).tab_id = TabId::from_raw(5));
    shown.press("enter", false);
    let target = format!("{}:{}", session(1), TabId::from_raw(1));
    let params = serde_json::json!({ "target": target, "label": "logs" });
    assert_eq!(sent(&mut shown), [("tab.set".to_owned(), params)]);
    assert!(!is_closed(&mut shown), "it waits for the answer");
    assert!(shown.cx.debug_bounds("name-field").is_some());
    answer(&mut shown, "tab.set", Response::Ok(Value::Null));
    assert!(is_closed(&mut shown));
}

#[gpui::test]
fn an_emptied_name_unsets_the_label(cx: &mut TestAppContext) {
    let mut shown = opened_labelled(cx);
    shown.press("backspace", false);
    shown.press("enter", false);
    let target = format!("{}:{}", session(1), TabId::from_raw(1));
    let params = serde_json::json!({ "target": target, "label": true });
    assert_eq!(sent(&mut shown), [("tab.unset".to_owned(), params)]);
}

#[gpui::test]
fn a_refused_name_stays_in_its_field_and_escape_leaves_it(cx: &mut TestAppContext) {
    let mut shown = opened_labelled(cx);
    shown.commit("main.rs");
    shown.press("enter", false);
    assert_eq!(calls(&mut shown), ["tab.set"]);
    answer(&mut shown, "tab.set", refused());
    assert_eq!(name(&mut shown).as_deref(), Some("main.rs"));
    let reason = shown.with(|window, _, _| match &window.renaming {
        Renaming::Editing { refusal, .. } => refusal.clone(),
        Renaming::Closed | Renaming::Sent { .. } | Renaming::KeyboardHeld { .. } => None,
    });
    assert_eq!(reason.as_deref(), Some("a label may not hold '.'"));
    // Return held since it was sent does not send again.
    shown.press("enter", true);
    shown.let_go("enter");
    assert_eq!(calls(&mut shown), Vec::<String>::new());
    shown.press("escape", false);
    assert!(is_closed(&mut shown));
    assert_eq!(calls(&mut shown), Vec::<String>::new());
    shown.assert_nothing_reached_a_pane();
}

#[gpui::test]
fn a_composition_begun_while_waiting_is_dropped_by_a_refusal(cx: &mut TestAppContext) {
    let mut shown = opened_labelled(cx);
    shown.commit("main.rs");
    shown.press("enter", false);
    shown.let_go("enter");
    assert_eq!(calls(&mut shown), ["tab.set"]);
    shown.compose("ka");
    answer(&mut shown, "tab.set", refused());
    assert_eq!(name(&mut shown).as_deref(), Some("main.rs"));
    // One press closes the field: there is no composition left for it to end.
    shown.press("escape", false);
    assert!(is_closed(&mut shown));
    shown.assert_nothing_reached_a_pane();
}

#[gpui::test]
fn after_return_nothing_typed_reaches_a_pane_until_the_answer(cx: &mut TestAppContext) {
    let mut shown = opened_labelled(cx);
    shown.commit("logs");
    shown.press("enter", false);
    assert_eq!(calls(&mut shown), ["tab.set"]);
    for _ in 0..3 {
        shown.press("enter", true);
    }
    shown.press("a", false);
    shown.commit("b");
    shown.compose("c");
    paste(&mut shown, "d");
    for key in ["escape", "cmd-w", "cmd-d"] {
        shown.press(key, false);
        assert!(!shown.is_passed_on(key, false), "{key}");
    }
    assert!(!is_closed(&mut shown));
    assert_eq!(calls(&mut shown), Vec::<String>::new());
    shown.assert_nothing_reached_a_pane();
    shown.press("enter", false);
    answer(&mut shown, "tab.set", Response::Ok(Value::Null));
    assert!(is_closed(&mut shown));
    // Held on past the answer, it is still spent.
    shown.press("enter", true);
    shown.assert_nothing_reached_a_pane();
    shown.let_go("enter");
    shown.assert_the_next_key_reaches_the_pane();
}

#[gpui::test]
fn what_is_renamed_going_away_while_the_answer_is_awaited_holds_the_keyboard(
    cx: &mut TestAppContext,
) {
    let gone = [
        ClientEvent::Tree(TreeEvent::TabClosed {
            id: TabId::from_raw(1),
        }),
        ClientEvent::Disconnected,
    ];
    for event in gone {
        let mut shown = opened_labelled(cx);
        shown.commit("logs");
        shown.press("enter", false);
        shown.let_go("enter");
        hear(&mut shown, event);
        assert!(is_held(&mut shown));
        shown.press("a", false);
        assert!(is_held(&mut shown));
    }
}

#[gpui::test]
fn a_change_of_the_tab_leaves_an_open_fields_text_alone(cx: &mut TestAppContext) {
    let mut shown = opened_labelled(cx);
    shown.commit("half ty");
    hear(
        &mut shown,
        ClientEvent::Tree(TreeEvent::TabChanged {
            id: TabId::from_raw(1),
            label: Some("elsewhere".to_owned()),
            position: 0,
        }),
    );
    label_tab(&mut shown, "elsewhere");
    assert_eq!(name(&mut shown).as_deref(), Some("half ty"));
}

#[gpui::test]
fn select_all_cut_and_paste_end_a_composition(cx: &mut TestAppContext) {
    for key in ["cmd-a", "cmd-x", "cmd-v"] {
        let mut shown = opened(cx);
        shown
            .cx
            .write_to_clipboard(ClipboardItem::new_string("clip".to_owned()));
        shown.compose("ni");
        if key == "cmd-x" {
            // With nothing selected there is nothing to cut, and the composition goes on.
            shown.press(key, false);
            assert!(shown.with(|window, _, _| window.ime.marked_range_utf16().is_some()));
            shown.press("cmd-a", false);
            shown.compose("ni");
            shown.with(|window, _, _| {
                if let Some(field) = window.renaming.field_mut() {
                    field.mark(None, "ni", Some(0..2));
                }
            });
        }
        shown.press(key, false);
        assert!(
            shown.with(|window, _, _| window.ime.marked_range_utf16().is_none()),
            "{key}"
        );
    }
}

/// A point on the name of the tab drawn as `tab`: just inside where its title starts.
fn name_of(shown: &mut Shown, tab: &'static str) -> (f32, f32) {
    let bounds = shown.cx.debug_bounds(tab).expect("the tab is drawn");
    (
        f32::from(bounds.left()) + 16.0,
        f32::from(bounds.center().y),
    )
}

fn move_to(shown: &mut Shown, (x, y): (f32, f32)) {
    shown.dispatch(PlatformInput::MouseMove(MouseMoveEvent {
        position: point(px(x), px(y)),
        pressed_button: None,
        modifiers: Modifiers::none(),
    }));
}

fn double_click(shown: &mut Shown, (x, y): (f32, f32)) {
    shown.click(x, y, 1);
    shown.click(x, y, 2);
}

/// The tab the open field is on.
fn renamed(shown: &mut Shown) -> Option<TabId> {
    shown.with(|window, _, _| match window.renaming.thing() {
        Some(Thing::Tab { tab, .. }) => Some(tab),
        Some(Thing::Session(_)) | None => None,
    })
}

#[gpui::test]
fn a_double_click_on_the_shown_tabs_name_opens_the_field_as_the_button_goes_down(
    cx: &mut TestAppContext,
) {
    let mut shown = Shown::of(window(), cx);
    let (x, y) = name_of(&mut shown, "tab-1");
    shown.click(x, y, 1);
    assert!(is_closed(&mut shown));
    shown.dispatch(PlatformInput::MouseDown(MouseDownEvent {
        click_count: 2,
        ..left_press(x, y)
    }));
    assert_eq!(renamed(&mut shown), Some(TabId::from_raw(1)));
    shown.press("a", false);
    assert_eq!(name(&mut shown).as_deref(), Some("a"));
    shown.dispatch(PlatformInput::MouseUp(MouseUpEvent {
        button: MouseButton::Left,
        position: point(px(x), px(y)),
        click_count: 2,
        ..MouseUpEvent::default()
    }));
    assert_eq!(name(&mut shown).as_deref(), Some("a"));
    shown.assert_nothing_reached_a_pane();
}

/// The first click asks for the tab, which is not shown yet when the second press arrives.
#[gpui::test]
fn a_double_click_on_the_name_of_a_tab_not_shown_opens_the_field_on_it(cx: &mut TestAppContext) {
    let mut shown = Shown::of(window(), cx);
    label_tab(&mut shown, "build");
    shown.with(|window, _, cx| {
        attachment_of(&mut window.phase).tabs[1].label = Some("logs".to_owned());
        cx.notify();
    });
    let at = name_of(&mut shown, "tab-5");
    double_click(&mut shown, at);
    assert_eq!(renamed(&mut shown), Some(TabId::from_raw(5)));
    assert_eq!(name(&mut shown).as_deref(), Some("logs"));
    shown.press("a", false);
    shown.assert_nothing_reached_a_pane();
}

#[gpui::test]
fn two_presses_that_are_not_both_on_one_tabs_name_open_nothing(cx: &mut TestAppContext) {
    let mut shown = Shown::of(window(), cx);
    let first = name_of(&mut shown, "tab-1");
    let second = name_of(&mut shown, "tab-5");
    for (one, two) in [(first, second), (second, first)] {
        shown.click(one.0, one.1, 1);
        shown.click(two.0, two.1, 2);
        assert!(is_closed(&mut shown));
    }
    // From a pane to the name.
    shown.click(1400.0, 200.0, 1);
    shown.click(first.0, first.1, 2);
    assert!(is_closed(&mut shown));
}

#[gpui::test]
fn a_double_click_on_a_close_button_opens_nothing(cx: &mut TestAppContext) {
    for tab in ["tab-1", "tab-5"] {
        let mut shown = Shown::of(window(), cx);
        let bounds = shown.cx.debug_bounds(tab).expect("the tab is drawn");
        let close = (
            f32::from(bounds.right()) - 15.0,
            f32::from(bounds.center().y),
        );
        move_to(&mut shown, close);
        calls(&mut shown);
        double_click(&mut shown, close);
        assert!(is_closed(&mut shown), "{tab}");
        assert_eq!(calls(&mut shown), ["tab.close"], "{tab}");
        // Nor does a press on the name that follows one on the button.
        let on_name = name_of(&mut shown, tab);
        shown.click(close.0, close.1, 1);
        shown.click(on_name.0, on_name.1, 2);
        assert!(is_closed(&mut shown), "{tab}");
    }
}

/// A row with one of its tabs cut off by `over` pixels at its right edge, the pointer over the
/// bar, and the point on that tab's name.
fn cut_off(cx: &mut TestAppContext, over: f32) -> (Shown<'_>, (f32, f32), TabId) {
    let (mut phase, server) = two_sessions();
    let tabs = &mut attachment_of(&mut phase).tabs;
    tabs.extend((2..30).map(|id| tab_record(id, Layout::Pane(pane(id)), id)));
    let mut shown = Shown::of((phase, server), cx);
    move_to(&mut shown, (300.0, 20.0));
    let row = shown.cx.debug_bounds("tabs").expect("the row");
    let tab = shown
        .cx
        .debug_bounds("tab-28")
        .expect("the tab is laid out");
    let by = f32::from(tab.right() - row.right()) - over;
    assert!(by > 0.0, "the tab starts out past the row");
    shown.with(|window, _, cx| {
        window.tab_row.scroll(point(px(-by), px(0.0)));
        cx.notify();
    });
    let at = name_of(&mut shown, "tab-28");
    (shown, at, TabId::from_raw(28))
}

/// What the first click asks for arrives, and the row moves the tab into view.
fn show(shown: &mut Shown, tab: TabId) {
    shown.with(|window, _, cx| {
        attachment_of(&mut window.phase).tab_id = tab;
        cx.notify();
    });
}

#[gpui::test]
fn a_cut_off_tab_moves_into_view_and_the_second_press_on_its_name_opens_the_field(
    cx: &mut TestAppContext,
) {
    let (mut shown, at, tab) = cut_off(cx, 10.0);
    let before = shown.cx.debug_bounds("tab-28");
    shown.click(at.0, at.1, 1);
    show(&mut shown, tab);
    assert_ne!(shown.cx.debug_bounds("tab-28"), before, "the row moved");
    shown.click(at.0, at.1, 2);
    assert_eq!(renamed(&mut shown), Some(tab));
}

#[gpui::test]
fn a_cut_off_tab_moved_from_under_the_pointer_opens_nothing(cx: &mut TestAppContext) {
    let (mut shown, at, tab) = cut_off(cx, 50.0);
    shown.click(at.0, at.1, 1);
    show(&mut shown, tab);
    shown.click(at.0, at.1, 2);
    assert!(is_closed(&mut shown));
}

#[gpui::test]
fn a_press_inside_the_field_places_the_caret(cx: &mut TestAppContext) {
    let mut shown = opened(cx);
    calls(&mut shown);
    let field = shown.cx.debug_bounds("name-field").expect("the field");
    let y = f32::from(field.center().y);
    let selection = |shown: &mut Shown| {
        shown.with(|window, _, _| window.renaming.field().map(|field| field.selection()))
    };
    // Before the first character, and past the last.
    shown.click(f32::from(field.left()) + 7.0, y, 1);
    assert_eq!(selection(&mut shown), Some(0..0));
    shown.click(f32::from(field.right()) - 7.0, y, 1);
    assert_eq!(selection(&mut shown), Some(5..5));
    shown.compose("ni");
    shown.click(f32::from(field.left()) + 7.0, y, 1);
    assert!(shown.with(|window, _, _| window.ime.marked_range_utf16().is_none()));
    shown.press("a", false);
    assert_eq!(name(&mut shown).as_deref(), Some("atab 1ni"));
    assert_eq!(calls(&mut shown), Vec::<String>::new());
}

/// The parameters of the `tab.set` that names tab 1.
fn set_tab_1(label: &str) -> (String, Value) {
    let target = format!("{}:{}", session(1), TabId::from_raw(1));
    let params = serde_json::json!({ "target": target, "label": label });
    ("tab.set".to_owned(), params)
}

#[gpui::test]
fn a_press_on_a_pane_or_another_tab_sends_the_name_and_still_acts(cx: &mut TestAppContext) {
    for (elsewhere, then) in [("pane", "pane.focus"), ("tab", "tab.focus")] {
        let mut shown = opened_labelled(cx);
        shown.commit("logs");
        let (x, y) = if elsewhere == "tab" {
            name_of(&mut shown, "tab-5")
        } else {
            (1400.0, 200.0)
        };
        shown.click(x, y, 1);
        assert!(is_closed(&mut shown), "{elsewhere}");
        let calls = sent(&mut shown);
        assert_eq!(calls[0], set_tab_1("logs"), "{elsewhere}");
        assert_eq!(calls[1].0, then, "{elsewhere}");
        assert_eq!(calls.len(), 2, "{elsewhere}");
    }
}

#[gpui::test]
fn a_press_on_empty_bar_sends_the_name_and_still_moves_the_window(cx: &mut TestAppContext) {
    let mut shown = opened_labelled(cx);
    shown.commit("logs");
    let button = shown.cx.debug_bounds("palette-button").expect("the button");
    let at = point(button.left() - px(40.0), button.center().y);
    shown.dispatch(PlatformInput::MouseDown(left_press(
        f32::from(at.x),
        f32::from(at.y),
    )));
    assert!(is_closed(&mut shown));
    shown.dispatch(PlatformInput::MouseMove(MouseMoveEvent {
        position: at,
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::none(),
    }));
    assert_eq!(sent(&mut shown), [set_tab_1("logs")]);
    assert_eq!(*shown.asked.borrow(), [TitleBarAction::Move]);
}

#[gpui::test]
fn a_name_refused_after_a_press_elsewhere_goes_back_to_the_old_one(cx: &mut TestAppContext) {
    for is_returned_first in [false, true] {
        let mut shown = opened_labelled(cx);
        shown.commit("main.rs");
        if is_returned_first {
            shown.press("enter", false);
            shown.let_go("enter");
        }
        shown.click(1400.0, 200.0, 1);
        assert!(is_closed(&mut shown));
        assert_eq!(calls(&mut shown), ["tab.set", "pane.focus"]);
        answer(&mut shown, "tab.set", refused());
        assert!(is_closed(&mut shown));
        assert!(shown.cx.debug_bounds("name-field").is_none());
        let (label, reason) = shown.with(|window, _, _| {
            let label = attachment_of(&mut window.phase).tabs[0].label.clone();
            (label, window.left_rename.refusal.clone())
        });
        assert_eq!(label.as_deref(), Some("build"));
        assert_eq!(reason.as_deref(), Some("a label may not hold '.'"));
        assert_eq!(calls(&mut shown), Vec::<String>::new());
        // The press made the second pane current.
        shown.press("x", false);
        assert_eq!(shown.reached(), [(8, "x".to_owned())]);
    }
}

// --- the open session ----------------------------------------------------------------

/// The field open on session 1, labelled `label`, by "Session: Rename".
fn opened_session<'a>(label: Option<&str>, cx: &'a mut TestAppContext) -> Shown<'a> {
    let mut shown = Shown::of(window(), cx);
    shown.with(|window, _, cx| {
        attachment_of(&mut window.phase).sessions[0].label = label.map(str::to_owned);
        window.run(Action::RenameSession, false, cx);
    });
    calls(&mut shown);
    shown
}

/// The call that gives or removes session 1's label.
fn session_call(verb: &str, label: impl Into<Value>) -> (String, Value) {
    let params = serde_json::json!({ "target": session(1).to_string(), "label": label.into() });
    (format!("session.{verb}"), params)
}

#[gpui::test]
fn the_palette_and_a_double_click_open_the_field_on_the_sessions_name(cx: &mut TestAppContext) {
    let mut shown = Shown::of(window(), cx);
    shown.with(|window, _, cx| {
        attachment_of(&mut window.phase).sessions[0].label = None;
        cx.notify();
    });
    let place = shown.cx.debug_bounds("open-name").expect("the name");
    shown.press("cmd-shift-p", false);
    for letter in "session: rename".chars() {
        shown.commit(&letter.to_string());
    }
    shown.press("enter", false);
    shown.let_go("enter");
    // A session with no label is called by its position.
    assert_eq!(name(&mut shown).as_deref(), Some("1"));
    let field = shown.cx.debug_bounds("name-field").expect("the field");
    assert!(place.contains(&field.center()), "{field:?} in {place:?}");
    assert_eq!(shown.cx.debug_bounds("open-name"), Some(place));
    // The text stays where it was: 12px in, less the field's own 6px.
    assert_eq!(field.left(), place.left() + px(6.0));
    assert_eq!(field.right(), place.right() - px(6.0));
    shown.press("escape", false);
    assert!(is_closed(&mut shown));

    double_click(&mut shown, (95.0, 20.0));
    assert_eq!(name(&mut shown).as_deref(), Some("1"));
    assert_eq!(*shown.asked.borrow(), []);
}

#[gpui::test]
fn with_no_session_open_neither_way_opens_a_sessions_field(cx: &mut TestAppContext) {
    let mut shown = Shown::of(window(), cx);
    shown.with(|window, _, cx| {
        attachment_of(&mut window.phase).ended_name = Some("session 1".to_owned());
        window.run(Action::RenameSession, false, cx);
    });
    assert!(is_closed(&mut shown));
    assert!(shown.cx.debug_bounds("name-field").is_none());
    double_click(&mut shown, (95.0, 20.0));
    assert!(is_closed(&mut shown));
}

#[gpui::test]
fn nothing_typed_into_a_sessions_field_reaches_a_pane(cx: &mut TestAppContext) {
    let mut shown = opened_session(None, cx);
    shown.press("a", false);
    shown.commit("b");
    paste(&mut shown, "c\nrm -rf /\n");
    shown.compose("ni");
    shown.press("enter", false);
    shown.let_go("enter");
    for key in ["cmd-w", "cmd-d", "cmd-t", "ctrl-c", "tab", "up"] {
        shown.press(key, false);
        assert!(!shown.is_passed_on(key, false), "{key}");
    }
    assert_eq!(name(&mut shown).as_deref(), Some("abcni"));
    assert_eq!(calls(&mut shown), Vec::<String>::new());
    shown.assert_nothing_reached_a_pane();
}

#[gpui::test]
fn return_and_a_press_elsewhere_send_the_name_for_the_session(cx: &mut TestAppContext) {
    for is_pressed in [false, true] {
        let mut shown = opened_session(None, cx);
        shown.commit("  work ");
        if is_pressed {
            shown.click(1400.0, 200.0, 1);
            assert!(is_closed(&mut shown));
        } else {
            shown.press("enter", false);
            assert!(!is_closed(&mut shown), "it waits for the answer");
        }
        assert_eq!(sent(&mut shown)[0], session_call("set", "work"));
        answer(&mut shown, "session.set", Response::Ok(Value::Null));
        assert!(is_closed(&mut shown));
    }
}

#[gpui::test]
fn an_emptied_session_name_unsets_the_label_and_an_unchanged_one_sends_nothing(
    cx: &mut TestAppContext,
) {
    let mut shown = opened_session(Some("work"), cx);
    shown.press("backspace", false);
    shown.press("enter", false);
    assert_eq!(sent(&mut shown), [session_call("unset", true)]);

    for label in [None, Some("work")] {
        let mut shown = opened_session(label, cx);
        shown.press("enter", false);
        assert!(is_closed(&mut shown), "{label:?}");
        assert_eq!(calls(&mut shown), Vec::<String>::new(), "{label:?}");
    }
}

#[gpui::test]
fn a_refused_session_name_is_not_kept(cx: &mut TestAppContext) {
    for is_pressed in [false, true] {
        let mut shown = opened_session(Some("work"), cx);
        shown.commit("a.b");
        if is_pressed {
            shown.click(1400.0, 200.0, 1);
        } else {
            shown.press("enter", false);
            shown.let_go("enter");
        }
        assert_eq!(calls(&mut shown)[0], "session.set");
        answer(&mut shown, "session.set", refused());
        if is_pressed {
            assert!(is_closed(&mut shown));
            assert!(shown.cx.debug_bounds("name-field").is_none());
        } else {
            assert_eq!(name(&mut shown).as_deref(), Some("a.b"));
            shown.press("escape", false);
            assert!(is_closed(&mut shown));
        }
        let label =
            shown.with(|window, _, _| attachment_of(&mut window.phase).sessions[0].label.clone());
        assert_eq!(label.as_deref(), Some("work"));
    }
}

#[gpui::test]
fn a_session_going_away_holds_the_keyboard(cx: &mut TestAppContext) {
    let mut shown = opened_session(None, cx);
    shown.press("a", false);
    hear(
        &mut shown,
        ClientEvent::Tree(TreeEvent::SessionClosed { id: session(1) }),
    );
    assert!(is_held(&mut shown));
    shown.press("b", false);
    paste(&mut shown, "c");
    shown.assert_nothing_reached_a_pane();
    shown.press("enter", false);
    assert!(is_closed(&mut shown));
    let calls = calls(&mut shown);
    assert!(
        !calls.iter().any(|call| call.starts_with("session.s")),
        "{calls:?}"
    );
    shown.assert_nothing_reached_a_pane();

    // A lost connection too. Nothing is left to send on, or to read a pane from.
    let mut shown = opened_session(None, cx);
    shown.press("a", false);
    hear(&mut shown, ClientEvent::Disconnected);
    assert!(is_held(&mut shown));
    shown.press("b", false);
    assert!(is_held(&mut shown));
    shown.press("enter", false);
    assert!(is_closed(&mut shown));
}

#[gpui::test]
fn a_change_of_the_session_leaves_an_open_fields_text_alone(cx: &mut TestAppContext) {
    let mut shown = opened_session(Some("work"), cx);
    shown.commit("half ty");
    hear(
        &mut shown,
        ClientEvent::Tree(TreeEvent::SessionChanged {
            id: session(1),
            label: Some("elsewhere".to_owned()),
            colour: steg_sdk::Colour::Violet,
            position: Some(1),
        }),
    );
    shown.with(|window, _, cx| {
        attachment_of(&mut window.phase).sessions[0].label = Some("elsewhere".to_owned());
        cx.notify();
    });
    assert_eq!(name(&mut shown).as_deref(), Some("half ty"));
}

// --- the side bar (`put-the-bar-on-the-side` R20) -------------------------------------

/// With the bar told to be at the side.
fn beside(cx: &mut TestAppContext) -> Shown<'_> {
    let mut shown = Shown::of(window(), cx);
    let told = TreeEvent::SettingChanged {
        name: crate::bar_setting::NAME.to_owned(),
        value: "side".to_owned(),
    };
    hear(&mut shown, ClientEvent::Tree(told));
    calls(&mut shown);
    shown
}

fn drawn(shown: &mut Shown, selector: &'static str) -> gpui::Bounds<gpui::Pixels> {
    shown.cx.debug_bounds(selector).expect(selector)
}

/// A point on the name in the row drawn as `row`, whose title starts `indent` in.
fn on_name(shown: &mut Shown, row: &'static str, indent: f32) -> (f32, f32) {
    let bounds = drawn(shown, row);
    (
        f32::from(bounds.left()) + indent + 4.0,
        f32::from(bounds.center().y),
    )
}

#[derive(Debug, Clone, Copy)]
enum Way {
    TabName,
    SessionName,
    TabAction,
    SessionAction,
}

fn open_by(shown: &mut Shown, way: Way) {
    match way {
        Way::TabName => {
            let at = on_name(shown, "side-tab-1", 28.0);
            double_click(shown, at);
        }
        Way::SessionName => {
            let at = on_name(shown, "side-session-1", 28.0);
            double_click(shown, at);
        }
        Way::TabAction | Way::SessionAction => {
            let row = match way {
                Way::TabAction => "tab: rename",
                Way::TabName | Way::SessionName | Way::SessionAction => "session: rename",
            };
            shown.press("cmd-shift-p", false);
            for letter in row.chars() {
                shown.commit(&letter.to_string());
            }
            shown.press("enter", false);
            shown.let_go("enter");
        }
    }
}

/// R20: each way in, kept with Return and left with Escape, with the field in the row it is on.
#[gpui::test]
fn each_way_in_opens_the_field_in_its_row_of_the_side_bar(cx: &mut TestAppContext) {
    let tab = tab_target(session(1), TabId::from_raw(1));
    for (way, row, method, target) in [
        (Way::TabName, "side-tab-1", "tab.set", tab.clone()),
        (Way::TabAction, "side-tab-1", "tab.set", tab),
        (
            Way::SessionName,
            "side-session-1",
            "session.set",
            session(1).to_string(),
        ),
        (
            Way::SessionAction,
            "side-session-1",
            "session.set",
            session(1).to_string(),
        ),
    ] {
        let mut shown = beside(cx);
        let place = drawn(&mut shown, row);
        open_by(&mut shown, way);
        calls(&mut shown);
        let field = drawn(&mut shown, "name-field");
        // The text stays where it was, 28px in, less the field's own 6px; no slot is left.
        assert_eq!(field.left(), place.left() + px(22.0), "{way:?}");
        assert_eq!(field.right(), place.right() - px(4.0), "{way:?}");
        assert!(place.contains(&field.center()), "{way:?}");
        assert_eq!(drawn(&mut shown, row), place, "{way:?}");
        shown.press("a", false);
        shown.press("escape", false);
        shown.let_go("escape");
        assert!(is_closed(&mut shown), "{way:?}");
        assert_eq!(sent(&mut shown), [], "{way:?}");

        open_by(&mut shown, way);
        calls(&mut shown);
        shown.commit("web");
        shown.press("enter", false);
        shown.let_go("enter");
        let params = serde_json::json!({ "target": target, "label": "web" });
        assert_eq!(sent(&mut shown), [(method.to_owned(), params)], "{way:?}");
        answer(&mut shown, method, Response::Ok(Value::Null));
        assert!(is_closed(&mut shown), "{way:?}");
        shown.assert_nothing_reached_a_pane();
        assert_eq!(*shown.asked.borrow(), [], "{way:?}");
    }
}

/// R15: a name in the side bar is part of its row, so a drag from it moves nothing, and one click
/// on it or a double click across it and another opens nothing.
#[gpui::test]
fn a_name_in_the_side_bar_is_part_of_its_row(cx: &mut TestAppContext) {
    let mut shown = beside(cx);
    let session_name = on_name(&mut shown, "side-session-1", 28.0);
    let tab_name = on_name(&mut shown, "side-tab-1", 28.0);
    for (x, y) in [session_name, tab_name] {
        shown.dispatch(PlatformInput::MouseDown(left_press(x, y)));
        shown.dispatch(PlatformInput::MouseMove(MouseMoveEvent {
            position: point(px(x + 40.0), px(y)),
            pressed_button: Some(gpui::MouseButton::Left),
            modifiers: Modifiers::none(),
        }));
        shown.dispatch(PlatformInput::MouseUp(MouseUpEvent {
            button: gpui::MouseButton::Left,
            position: point(px(x + 40.0), px(y)),
            ..MouseUpEvent::default()
        }));
        assert!(is_closed(&mut shown));
    }
    shown.click(session_name.0, session_name.1, 1);
    shown.click(tab_name.0, tab_name.1, 2);
    assert!(is_closed(&mut shown));
    assert_eq!(*shown.asked.borrow(), []);
}

/// A list scrolled so that the open session's row is out of view brings it back for its field.
#[gpui::test]
fn the_open_sessions_row_is_brought_into_view_for_its_field(cx: &mut TestAppContext) {
    let mut shown = beside(cx);
    shown.with(|window, _, cx| {
        let attachment = attachment_of(&mut window.phase);
        let more = (10..50).map(|id| tab_record(id, Layout::Pane(pane(id)), 10));
        attachment.tabs.extend(more);
        attachment.tab_id = TabId::from_raw(49);
        cx.notify();
    });
    let rows = drawn(&mut shown, "side-rows");
    assert!(drawn(&mut shown, "side-session-1").bottom() < rows.top());
    shown.with(|window, _, cx| window.run(Action::RenameSession, false, cx));
    shown.cx.run_until_parked();
    let field = drawn(&mut shown, "name-field");
    assert!(
        field.top() >= rows.top() && field.bottom() <= rows.bottom(),
        "{field:?}"
    );
}

/// An open field goes with its name when the bar moves, and still takes every key.
#[gpui::test]
fn an_open_field_moves_with_its_name_to_the_other_bar(cx: &mut TestAppContext) {
    let mut shown = opened(cx);
    for (value, row) in [("side", "side-tab-1"), ("top", "tab-1")] {
        let told = TreeEvent::SettingChanged {
            name: crate::bar_setting::NAME.to_owned(),
            value: value.to_owned(),
        };
        hear(&mut shown, ClientEvent::Tree(told));
        let field = drawn(&mut shown, "name-field");
        assert!(drawn(&mut shown, row).contains(&field.center()), "{value}");
        shown.press("x", false);
        shown.assert_nothing_reached_a_pane();
    }
    assert_eq!(name(&mut shown).as_deref(), Some("xx"));
}
