//! Renaming a tab where its name is: what opens the field, that nothing typed reaches a program
//! while it is open or the keyboard is held, and what closes it.

use gpui::{Modifiers, MouseMoveEvent, PlatformInput, TestAppContext, point, px};

use super::palette::Shown;
use super::*;
use crate::actions::Action;
use crate::client::ClientEvent;
use crate::rename::Renaming;
use crate::window::ClipboardItem;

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
