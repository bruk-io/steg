//! The command palette, with a server that answers only when it is told to: what reaches a pane
//! while the palette is open, what closing it leaves behind, and where choosing a pane goes.

use std::sync::{Arc, Mutex};

use gpui::{
    Entity, EntityInputHandler as _, KeyDownEvent, KeyUpEvent, MouseUpEvent, PlatformInput,
    TestAppContext, VisualContext as _, VisualTestContext,
};

use super::*;
use crate::accessibility::Accessibility;
use crate::actions::TABLE;
use crate::caption;
use crate::ime::ImeState;
use crate::palette::{Choice, Click, Key};
use crate::pointer::Pointer;
use crate::scrolls::Scrolls;
use crate::smallest_window;
use crate::startup::Slot;
use crate::status_motion::StatusMotion;
use crate::strip::{Strip, TitleBarAction};
use crate::theme_setting::ThemeSetting;
use crate::tooltip::{Places, Tooltips};
use crate::window::{AppWindow, ClipboardItem, Palette, wanted_session};

mod clipboard_setting;
mod closing;
mod colour;
mod contrast;
mod cursor_setting;
mod drag_select;
mod ended;
mod fill_tab;
mod fills;
mod find;
mod font;
mod keyboard;
mod move_border;
mod option_key;
mod scroll_keys;
mod scrollback_setting;
mod side_bar;
mod smallest;
mod strip;
mod tabs_scroll;
mod terminal_theme;
mod theme;
mod tooltip;

/// Session 1 with tabs 1 (panes 1 and 2, shown) and 5 (pane 5, failed), and session 2 with tab 2
/// (panes 3 and 4).
fn window() -> (Phase, FakeServer) {
    let (mut phase, server) = two_sessions();
    let attachment = attachment_of(&mut phase);
    attachment.tabs.push(other_tab());
    attachment.recent = vec![pane(1)];
    (phase, server)
}

fn other_tab() -> TabRecord {
    tab_record(5, Layout::Pane(pane(5)), 5)
}

fn is_open(phase: &Phase) -> bool {
    phase.palette().is_some()
}

fn panes_of(ids: &[u64]) -> Value {
    let record = |id: &u64| steg_sdk::PaneRecord {
        status: (*id == 5).then_some(Status::Failed { exit_code: 1 }),
        ..caption::tests::record(*id, "shell")
    };
    let records: Vec<_> = ids.iter().map(record).collect();
    serde_json::to_value(records).expect("panes serialise")
}

/// Answers the five questions an open palette asks.
fn read_palette(phase: &mut Phase, server: &mut FakeServer) {
    let first = tab_record(1, side_by_side(), 1);
    for tabs in [vec![first, other_tab()], vec![second_tab()]] {
        let tabs = serde_json::to_value(tabs).expect("tabs serialise");
        answer_next(server, phase, "tab.list", Response::Ok(tabs));
    }
    for ids in [&[1, 2][..], &[5], &[3, 4]] {
        answer_next(server, phase, "pane.list", Response::Ok(panes_of(ids)));
    }
    let palette = phase.palette().expect("it is open");
    assert!(palette.is_read());
}

/// Opens the palette, reads it, and types `text`.
fn open_with(phase: &mut Phase, server: &mut FakeServer, text: &str) {
    phase.open_palette();
    read_palette(phase, server);
    phase.press_palette_key(Key::Text(text.to_owned()));
}

/// What is typed to list one pane alone: "tab 5" is in its tab's name.
fn choose(phase: &mut Phase, server: &mut FakeServer, id: u64) {
    phase.open_palette();
    read_palette(phase, server);
    phase.click_in_palette(Click::Row(Choice::Pane(pane(id))), 1);
    assert!(!is_open(phase));
}

/// A way input could reach a pane, and its name.
type Way = (&'static str, fn(&mut Phase));

#[test]
fn every_way_of_reaching_a_pane_reaches_none_while_the_palette_is_open() {
    let ways: [Way; 16] = [
        ("a key", |phase| {
            assert!(phase.type_key(&key("a")), "kept from the input method");
        }),
        ("Return", |phase| {
            phase.type_key(&key("enter"));
        }),
        ("a paste", |phase| phase.paste(Some("a"))),
        ("text", |phase| phase.send_typed(b"a".to_vec())),
        ("close a pane", |phase| {
            phase.act(PaneAction::Close, false);
        }),
        ("move", |phase| {
            phase.act(PaneAction::Focus(Direction::Right), true);
        }),
        ("a tab", |phase| phase.act_on_tabs(TabAction::Next, false)),
        ("a session", |phase| {
            phase.act_on_sessions(SessionAction::Next, false);
        }),
        ("a new tab", Phase::new_tab),
        ("close the tab", Phase::close_shown_tab),
        ("a new session", Phase::new_session),
        ("a click in the bar", |phase| {
            phase.click_in_bar(tabs::Click::Close(TabId::from_raw(1)), 1);
        }),
        ("a click in a caption", |phase| {
            click(phase, 1, PaneAction::Close, 1);
        }),
        ("a press in a pane", |phase| {
            phase.press(&left_press(100.0, 200.0));
        }),
        ("a press in the other", |phase| {
            phase.press(&left_press(450.0, 200.0));
        }),
        ("a wheel", |phase| {
            phase.scroll(&wheel(100.0, 3.0, TouchPhase::Moved));
        }),
    ];
    for (name, way) in ways {
        let (mut phase, mut server) = window();
        for id in [1, 2] {
            paint(&mut phase, id);
            let mode = reporting(MouseTracking::Normal);
            let state = attachment_of(&mut phase).panes.get_mut(&pane(id));
            let mut reporting = screen(0, vec![line(0)], None);
            reporting.mouse = Some(mode);
            let update = ScreenUpdate::Full {
                screen: reporting,
                seq: 1,
            };
            apply_update(state.expect("a pane"), update);
        }
        phase.open_palette();
        way(&mut phase);
        assert!(is_open(&phase), "{name}");
        phase.close_palette();
        mark(&mut phase);
        let (calls, first) = server.calls_until_typed();
        assert_eq!(first, typed(7, b"mark"), "{name}");
        let is_question = |method: &str| ["tab.list", "pane.list"].contains(&method);
        assert!(
            calls.iter().all(|(method, _)| is_question(method)),
            "{name}: {calls:?}"
        );
        // The same thing does something once the palette has closed.
        way(&mut phase);
        mark(&mut phase);
        let (calls, first) = server.calls_until_typed();
        assert!(
            !calls.is_empty() || first != typed(7, b"mark"),
            "{name} does nothing in any case"
        );
    }
}

#[test]
fn nothing_is_copied_while_the_palette_is_open() {
    let (mut phase, _server) = two_panes_with_history([None, None]);
    // The press is on the top row, which waits for a page if there may be rows above it.
    history_from(&mut phase, 100);
    phase.press(&MouseDownEvent {
        click_count: 3,
        ..left_press(100.0, 50.0)
    });
    assert!(phase.text_to_copy().is_some());
    phase.open_palette();
    assert_eq!(phase.text_to_copy(), None);
    phase.close_palette();
    assert!(phase.text_to_copy().is_some());
}

#[test]
fn opening_lets_go_of_a_button_and_of_a_border() {
    let (mut phase, mut server) = two_sized_panes();
    let mode = reporting(MouseTracking::Normal);
    attachment_of(&mut phase)
        .panes
        .get_mut(&pane(2))
        .expect("pane 2")
        .pointer_capture
        .press(mouse::Button::Left, (10, 5), Some(mode));
    phase.open_palette();
    let released = (8, "\x1b[<0;11;6m".to_owned());
    assert_eq!(reached(&mut phase, &mut server), [released]);
    assert!(phase.capturing_pane_and_writer_mut().is_none());

    let (mut phase, _server) = two_sized_panes();
    phase.press(&left_press(300.0, 200.0));
    assert!(phase.held_divider().is_some());
    phase.open_palette();
    assert_eq!(phase.drag_divider(point(px(350.0), px(200.0)), true), None);
}

/// What was typed for a tab on its way when the palette opened still goes there.
#[test]
fn what_was_typed_before_it_opened_still_arrives() {
    let (mut phase, mut server) = two_tabs();
    phase.focus_tab(TabId::from_raw(1));
    phase.type_key(&key("a"));
    phase.open_palette();
    phase.type_key(&key("b"));
    phase.handle_tree_event(&tab_focused(1));
    while server.next() != list_sessions() {}
    // The palette's own `tab.list` is before the cycle's.
    server.list_all(&mut phase, &[session_record(1, 1)]);
    server.list(&mut phase, &both_tabs(second_tab()));
    while server.next() != list_tabs() {}
    server.list(&mut phase, &both_tabs(second_tab()));
    assert!(is_open(&phase));
    assert_eq!(reached(&mut phase, &mut server), [(7, "a".to_owned())]);
}

/// At rest, typed into, with nothing matching, and with no answer from the server.
#[test]
fn escape_and_a_click_outside_close_it_in_every_state() {
    let states: [fn(&mut Phase, &mut FakeServer); 4] = [
        |phase, server| open_with(phase, server, ""),
        |phase, server| open_with(phase, server, "session 2"),
        |phase, server| open_with(phase, server, "zz"),
        |phase, _| phase.open_palette(),
    ];
    let ways: [fn(&mut Phase); 2] = [
        |phase| {
            phase.press_palette_key(Key::Close);
        },
        |phase| {
            phase.click_in_palette(Click::Outside, 1);
        },
    ];
    for state in states {
        for way in ways {
            let (mut phase, mut server) = window();
            state(&mut phase, &mut server);
            way(&mut phase);
            assert!(!is_open(&phase));
            // An answer that comes now is dropped, and typing goes on where it was.
            while server.unanswered.iter().any(|(_, call)| call == "tab.list") {
                server.answer(&mut phase, "tab.list", refused());
            }
            phase.type_key(&key("a"));
            assert_eq!(reached(&mut phase, &mut server), [(7, "a".to_owned())]);
        }
    }
}

#[test]
fn return_does_nothing_when_nothing_matches() {
    let (mut phase, mut server) = window();
    open_with(&mut phase, &mut server, "zz");
    phase.press_palette_key(Key::Choose);
    assert!(is_open(&phase));
    phase.press_palette_key(Key::Clear);
    let palette = phase.palette().expect("it is open");
    assert_eq!((palette.typed(), palette.listing().rows().count()), ("", 5));
}

#[test]
fn a_lost_connection_closes_it_and_it_does_not_open_again() {
    let (mut phase, _server) = window();
    phase.open_palette();
    attachment_of(&mut phase).session_ended = true;
    phase.close_palette();
    phase.open_palette();
    assert!(!is_open(&phase));
    let mut phase = Phase::Connecting;
    phase.open_palette();
    assert!(!is_open(&phase));
}

#[test]
fn choosing_a_pane_of_the_shown_tab_focuses_it_and_the_current_one_only_closes() {
    for (id, stream) in [(1, 7), (2, 8)] {
        let (mut phase, mut server) = window();
        choose(&mut phase, &mut server, id);
        phase.type_key(&key("a"));
        let (calls, first) = server.calls_until_typed();
        assert_eq!(first, typed(stream, b"a"));
        let focused = call_of("pane.focus", pane_target(1, 2));
        let expected = if id == 2 { vec![focused] } else { vec![] };
        assert_eq!(calls, expected);
    }
}

/// Answers the `pane.focus` for pane `id` and the re-read of session `of` the window starts
/// itself, up to its `tab.list`.
fn answer_the_choice(phase: &mut Phase, server: &mut FakeServer, of: u64, sessions: Value) {
    answer_next(server, phase, "pane.focus", done());
    answer_next(server, phase, "session.list", Response::Ok(sessions));
    let target = json!(session(of).to_string());
    let params = Map::from_iter([("target".to_owned(), target)]);
    assert_eq!(server.next(), Sent::Call("tab.list".to_owned(), params));
}

fn sessions_with(first: u64, second: u64) -> Value {
    serde_json::to_value([session_record(1, first), session_record(2, second)])
        .expect("sessions serialise")
}

#[test]
fn typing_right_after_choosing_a_pane_in_another_tab_or_session_reaches_it() {
    for watching in [true, false] {
        // Pane 5, in another tab of the session shown.
        let (mut phase, mut server) = window();
        attachment_of(&mut phase).watching = watching;
        choose(&mut phase, &mut server, 5);
        phase.type_key(&key("a"));
        phase.paste(Some("b"));
        answer_the_choice(&mut phase, &mut server, 1, sessions_with(5, 2));
        let tabs = [tab_record(1, side_by_side(), 1), other_tab()];
        server.list(&mut phase, &tabs);
        server.attach_next(&mut phase, 5);
        phase.type_key(&key("c"));
        assert_eq!(shown(&phase).0, 5);
        let expected = [(11, "ab".to_owned()), (11, "c".to_owned())];
        assert_eq!(reached(&mut phase, &mut server), expected);

        // Pane 4, in another session, beside the pane that was current there.
        let (mut phase, mut server) = window();
        attachment_of(&mut phase).watching = watching;
        choose(&mut phase, &mut server, 4);
        phase.type_key(&key("a"));
        answer_the_choice(&mut phase, &mut server, 2, sessions_with(1, 2));
        let layout = second_tab().layout;
        server.list(&mut phase, &[tab_record(2, layout, 4)]);
        server.attach_next(&mut phase, 3);
        server.attach_next(&mut phase, 4);
        assert_eq!(shown_session(&mut phase), 2);
        let expected = [(10, "a".to_owned())];
        assert_eq!(reached(&mut phase, &mut server), expected);
        assert_eq!(attachment_of(&mut phase).recent, [pane(4), pane(1)]);
    }
}

/// Another client moved on before the window had read it.
#[test]
fn typing_for_a_chosen_pane_that_is_not_current_by_then_is_dropped() {
    let (mut phase, mut server) = window();
    choose(&mut phase, &mut server, 4);
    phase.type_key(&key("a"));
    answer_the_choice(&mut phase, &mut server, 2, sessions_with(1, 2));
    server.list(&mut phase, &[second_tab()]);
    server.attach_next(&mut phase, 3);
    server.attach_next(&mut phase, 4);
    assert_eq!(shown_session(&mut phase), 2);
    assert!(phase.hold_mut().is_none());
    assert_eq!(reached(&mut phase, &mut server), []);
}

#[test]
fn choosing_a_pane_that_has_gone_drops_what_was_typed_and_stays() {
    for id in [4, 5] {
        let (mut phase, mut server) = window();
        choose(&mut phase, &mut server, id);
        phase.type_key(&key("a"));
        answer_next(&mut server, &mut phase, "pane.focus", gone());
        assert_still_on_the_old_session(&mut phase, &mut server);
    }
}

#[test]
fn a_choice_whose_re_read_goes_on_failing_leaves_the_keyboard_alive() {
    for id in [4, 5] {
        let (mut phase, mut server) = window();
        choose(&mut phase, &mut server, id);
        phase.type_key(&key("a"));
        answer_next(&mut server, &mut phase, "pane.focus", done());
        for attempt in 1..=3 {
            assert!(phase.hold_mut().is_some(), "{attempt}");
            answer_next(&mut server, &mut phase, "session.list", refused());
        }
        assert_still_on_the_old_session(&mut phase, &mut server);
    }
}

/// The re-read that was under way knows nothing of the choice, so one more follows it.
#[test]
fn a_choice_made_during_a_re_read_waits_for_the_next() {
    let (mut phase, mut server) = window();
    phase.open_palette();
    read_palette(&mut phase, &mut server);
    phase.handle_tree_event(&tab_focused(1));
    phase.click_in_palette(Click::Row(Choice::Pane(pane(5))), 1);
    phase.type_key(&key("a"));
    while server.next() != list_sessions() {}
    let tabs = [tab_record(1, side_by_side(), 1), other_tab()];
    server.list_all(&mut phase, &both_sessions());
    while server.next() != list_tabs() {}
    server.list(&mut phase, &tabs);
    assert_eq!(shown(&phase).0, 1);
    assert!(phase.hold_mut().is_some());
    while server.next() != list_sessions() {}
    let sessions = [session_record(1, 5), session_record(2, 2)];
    server.list_all(&mut phase, &sessions);
    while server.next() != list_tabs() {}
    server.list(&mut phase, &tabs);
    server.attach_next(&mut phase, 5);
    assert_eq!(reached(&mut phase, &mut server), [(11, "a".to_owned())]);
}

/// Another client has gone to tab 5, and the window has all but shown it when a pane of the tab
/// it still shows is chosen, the current one or the other.
#[test]
fn a_pane_of_a_tab_about_to_be_left_is_asked_for_and_typing_waits_for_it() {
    for (id, stream) in [(1, 21), (2, 22)] {
        let (mut phase, mut server) = window();
        phase.open_palette();
        read_palette(&mut phase, &mut server);
        phase.handle_tree_event(&tab_focused(5));
        while server.next() != list_sessions() {}
        let sessions = [session_record(1, 5), session_record(2, 2)];
        server.list_all(&mut phase, &sessions);
        while server.next() != list_tabs() {}
        let tabs = |current| [tab_record(1, side_by_side(), current), other_tab()];
        server.list(&mut phase, &tabs(1));
        phase.click_in_palette(Click::Row(Choice::Pane(pane(id))), 1);
        phase.type_key(&key("a"));
        server.attach_next(&mut phase, 5);
        assert_eq!(shown(&phase).0, 5);
        assert!(phase.hold_mut().is_some());
        let answers = [
            ("pane.focus", done()),
            ("session.list", Response::Ok(sessions_with(1, 2))),
            ("tab.list", Response::Ok(json!(tabs(id)))),
        ];
        for (method, answer) in answers {
            answer_next(&mut server, &mut phase, method, answer);
        }
        // Its two panes were let go of as tab 5 was shown, and are asked for again.
        for _ in [1, 2] {
            answer_next(&mut server, &mut phase, "pane.detach", done());
        }
        let mut asked_for = Vec::new();
        while asked_for.len() < 2 {
            if let Sent::Call(method, params) = server.next()
                && method == "pane.attach"
            {
                asked_for.push(params["target"].clone());
            }
        }
        for target in asked_for {
            let is_first = target == pane_target(1, 1);
            server.attach_on(&mut phase, if is_first { 21 } else { 22 });
        }
        assert_eq!(
            current_pane_for_display(attachment_of(&mut phase)),
            pane(id)
        );
        assert_eq!(reached(&mut phase, &mut server), [(stream, "a".to_owned())]);
    }
}

/// A split not drawn yet would take the typing from the pane chosen.
#[test]
fn the_current_pane_is_asked_for_while_a_split_is_on_its_way() {
    let (mut phase, mut server) = window();
    enlarge(&mut phase);
    phase.act(PaneAction::Split(Direction::Right), false);
    phase.open_palette();
    read_palette(&mut phase, &mut server);
    phase.click_in_palette(Click::Row(Choice::Pane(pane(1))), 1);
    assert!(phase.hold_mut().is_some());
}

#[test]
fn a_pane_can_be_chosen_with_no_session_open() {
    let (mut phase, mut server) = first_session_ended(&[session_record(2, 2)]);
    phase.open_palette();
    answer_next(
        &mut server,
        &mut phase,
        "tab.list",
        Response::Ok(json!([second_tab()])),
    );
    answer_next(
        &mut server,
        &mut phase,
        "pane.list",
        Response::Ok(panes_of(&[3, 4])),
    );
    phase.click_in_palette(Click::Row(Choice::Pane(pane(3))), 1);
    phase.type_key(&key("a"));
    let sessions = json!([session_record(2, 2)]);
    answer_the_choice(&mut phase, &mut server, 2, sessions);
    server.list(&mut phase, &[second_tab()]);
    server.attach_next(&mut phase, 3);
    server.attach_next(&mut phase, 4);
    assert_eq!(shown_session(&mut phase), 2);
    assert_eq!(attachment_of(&mut phase).ended_name, None);
    assert_eq!(reached(&mut phase, &mut server), [(9, "a".to_owned())]);
}

#[test]
fn many_sessions_are_asked_about_a_few_at_a_time() {
    let (mut phase, mut server) = window();
    let sessions = (1..=30).map(|id| session_record(id, id)).collect();
    attachment_of(&mut phase).sessions = sessions;
    phase.open_palette();
    for _ in 0..8 {
        server.next();
    }
    assert_eq!(server.unanswered.len(), 8);
    for id in 1..=30 {
        let tabs = json!([tab_record(id, Layout::Pane(pane(id)), id)]);
        answer_next(&mut server, &mut phase, "tab.list", Response::Ok(tabs));
        assert!(server.unanswered.len() <= 8);
    }
    for id in 1..=30 {
        let panes = Response::Ok(panes_of(&[id]));
        answer_next(&mut server, &mut phase, "pane.list", panes);
    }
    let palette = phase.palette().expect("it is open");
    assert!(palette.is_read());
    assert_eq!(palette.listing().rows().count(), 30);
}

/// Cmd-2 and then "Tab: Close" at once: the tab still shown is not the one meant.
#[test]
fn the_shown_tab_is_not_closed_while_another_is_on_its_way() {
    let (mut phase, mut server) = window();
    phase.focus_tab(TabId::from_raw(5));
    phase.close_shown_tab();
    mark(&mut phase);
    let (calls, _) = server.calls_until_typed();
    assert_eq!(calls, [call_of("tab.focus", target_of(5))]);
}

/// Text half composed in a pane is not the palette's, nor the other way round. What happens
/// behind the palette leaves alone what is composed in it.
#[test]
fn text_being_composed_stays_on_its_own_side_of_the_palette() {
    let (mut phase, _server) = window();
    let in_a_pane = phase.typing_target();
    phase.open_palette();
    let in_the_palette = phase.typing_target();
    assert!(!in_a_pane.is_still(in_the_palette));
    attachment_of(&mut phase).tab_id = TabId::from_raw(5);
    assert!(in_the_palette.is_still(phase.typing_target()));
    phase.close_palette();
    assert!(!in_the_palette.is_still(phase.typing_target()));
}

struct TestClock(Cell<Instant>);

impl Clock for TestClock {
    fn now(&self) -> Instant {
        self.0.get()
    }
}

/// An `AppWindow` attached to the fake server, in a window that draws and dispatches for real.
pub(super) struct Shown<'a> {
    pub(super) window: Entity<AppWindow>,
    pub(super) server: FakeServer,
    clock: Rc<TestClock>,
    /// What macOS was asked to do with the window.
    pub(super) asked: Rc<RefCell<Vec<TitleBarAction>>>,
    pub(super) cx: &'a mut VisualTestContext,
}

impl<'a> Shown<'a> {
    pub(super) fn new(cx: &'a mut TestAppContext) -> Self {
        Self::of(window(), cx)
    }

    pub(super) fn of((mut phase, server): (Phase, FakeServer), cx: &'a mut TestAppContext) -> Self {
        // A test window starts without the keyboard. Taken as already said, so that only what a
        // test does is among the calls it reads.
        if let Phase::Attached(attachment) = &mut phase {
            attachment.declared_keyboard = Some((attachment.session_id, false));
            // Its colours too: the window starts dark.
            attachment.declared_theme_colours = Some((
                attachment.session_id,
                // Neither colour depends on the session's.
                crate::window::theme_colours_of(&steg_ui::foundations::steg_dark(
                    gpui::Hsla::default(),
                )),
            ));
        }
        let test_clock = Rc::new(TestClock(Cell::new(Instant::now())));
        let clock = Rc::clone(&test_clock);
        let asked = Rc::new(RefCell::new(Vec::new()));
        let record = Rc::clone(&asked);
        let (window, cx) = cx.add_window_view(|window, cx| {
            let focus_handle = cx.focus_handle();
            window.focus(&focus_handle, cx);
            let clock: Rc<dyn Clock> = Rc::clone(&test_clock) as Rc<dyn Clock>;
            AppWindow {
                phase,
                focus_handle,
                tab_focus: cx.focus_handle(),
                macos: steg_ui::foundations::Appearance::Dark,
                theme_setting: ThemeSetting::default(),
                terminal_themes: crate::theme_colours::TerminalThemes::default(),
                bar_position: crate::bar_setting::remembered(cx),
                laid_bar: crate::bar_setting::remembered(cx).unwrap_or_default(),
                terminal_font: crate::font_setting::TerminalFont::default(),
                cursor_animation_enabled: true,
                startup_thread: None,
                startup_shutdown: Arc::new(Mutex::new(Slot::Pending)),
                _startup_task: Task::ready(()),
                _appearance_subscription: Subscription::new(|| {}),
                _activation_subscription: Subscription::new(|| {}),
                ime: ImeState::default(),
                renaming: crate::rename::Renaming::default(),
                left_rename: crate::rename::Left::default(),
                rename_drawn: Rc::default(),
                tab_pointer: Pointer::default(),
                held_tabs: tabs::HeldWidth::default(),
                tab_row: tabs::Row::default(),
                side_column: crate::side_bar::Column::default(),
                empty_pointer: Pointer::default(),
                caption_pointer: Pointer::default(),
                divider_pointer: Pointer::default(),
                palette_pointer: Pointer::default(),
                find_pointer: Pointer::default(),
                find_rest: None,
                drag_position: gpui::Point::default(),
                drag_scroll: None,
                tooltips: Tooltips::default(),
                tooltip_places: Places::default(),
                tooltip_wait: None,
                composition_dropped: false,
                scrolls: Scrolls::default(),
                status_motion: StatusMotion::new(Rc::clone(&clock)),
                clock,
                accessibility: Accessibility {
                    reduce_motion: || true,
                    increase_contrast: || false,
                },
                strip: Strip::default(),
                act_as_title_bar: Rc::new(move |action, _| record.borrow_mut().push(action)),
                last_shown: crate::last_session::LastShown::default(),
                drawn_full_screen: false,
                smallest: smallest_window::Limit::new(|| None),
                full_screen_watch: None,
                _accessibility_watch: Task::ready(()),
                _bounds_subscription: AppWindow::watch_bounds(window, cx),
                _screen_subscriptions: AppWindow::watch_screens(window, cx),
            }
        });
        cx.update_window_entity(&window, |window, gpui_window, _| {
            window.on_resize(gpui_window)
        });
        cx.run_until_parked();
        Self {
            window,
            server,
            clock,
            asked,
            cx,
        }
    }

    /// A key as macOS gives it: to the window's key handler, and then, unless that stops it, as
    /// text to the input handler. A held one goes the same way.
    pub(super) fn press(&mut self, source: &'static str, is_held: bool) {
        self.press_key(key(source), is_held);
    }

    pub(super) fn press_key(&mut self, keystroke: Keystroke, is_held: bool) {
        let window = self.window.clone();
        self.cx.update(|gpui_window, cx| {
            if !is_held {
                gpui_window.dispatch_keystroke(keystroke, cx);
                return;
            }
            let event = KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held,
                prefer_character_input: false,
            };
            let is_passed_on = gpui_window
                .dispatch_event(PlatformInput::KeyDown(event), cx)
                .propagate;
            if is_passed_on && let Some(text) = keystroke.key_char {
                window.update(cx, |this, cx| {
                    this.replace_text_in_range(None, &text, gpui_window, cx);
                });
            }
        });
        self.cx.run_until_parked();
    }

    /// Whether the window lets a key go on to the input method.
    pub(super) fn is_passed_on(&mut self, source: &'static str, is_held: bool) -> bool {
        let event = KeyDownEvent {
            keystroke: key(source),
            is_held,
            prefer_character_input: false,
        };
        self.cx.update(|window, cx| {
            window
                .dispatch_event(PlatformInput::KeyDown(event), cx)
                .propagate
        })
    }

    /// Scrolls over the first pane, some time after the last thing that happened.
    fn scroll(&mut self, touch_phase: TouchPhase, after: Duration) {
        let clock = &self.clock.0;
        clock.set(clock.get() + after);
        self.dispatch(PlatformInput::Scroll(wheel(20.0, 3.0, touch_phase)));
    }

    pub(super) fn let_go(&mut self, source: &'static str) {
        let event = KeyUpEvent {
            keystroke: key(source),
        };
        self.dispatch(PlatformInput::KeyUp(event));
    }

    pub(super) fn dispatch(&mut self, event: PlatformInput) {
        self.cx.update(|window, cx| {
            window.dispatch_event(event, cx);
        });
        self.cx.run_until_parked();
    }

    pub(super) fn click(&mut self, x: f32, y: f32, click_count: usize) {
        let position = point(px(x), px(y));
        self.dispatch(PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position,
            click_count,
            ..MouseDownEvent::default()
        }));
        self.dispatch(PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position,
            click_count,
            ..MouseUpEvent::default()
        }));
    }

    /// Composes `text` in an input method, without committing it.
    pub(super) fn compose(&mut self, text: &str) {
        self.with(|window, gpui_window, cx| {
            window.replace_and_mark_text_in_range(None, text, None, gpui_window, cx);
        });
    }

    pub(super) fn commit(&mut self, text: &str) {
        self.with(|window, gpui_window, cx| {
            window.replace_text_in_range(None, text, gpui_window, cx);
        });
    }

    pub(super) fn with<R>(
        &mut self,
        act: impl FnOnce(&mut AppWindow, &mut gpui::Window, &mut gpui::Context<AppWindow>) -> R,
    ) -> R {
        let done = self.cx.update_window_entity(&self.window, act);
        self.cx.run_until_parked();
        done
    }

    /// What is typed in the palette, or `None` when it is closed.
    fn typed(&mut self) -> Option<String> {
        self.with(|window, _, _| Some(window.phase.palette()?.typed().to_owned()))
    }

    pub(super) fn reached(&mut self) -> Vec<(u32, String)> {
        let server = &mut self.server;
        self.window
            .update(self.cx, |window, _| reached(&mut window.phase, server))
    }

    pub(super) fn assert_nothing_reached_a_pane(&mut self) {
        assert_eq!(self.reached(), []);
    }

    pub(super) fn assert_the_next_key_reaches_the_pane(&mut self) {
        self.press("x", false);
        assert_eq!(self.reached(), [(7, "x".to_owned())]);
    }
}

/// A key it ignores, a repeat of the Return and of the Escape that closed it, and a held letter:
/// each goes through the key handler and the input handler, as it would on macOS.
#[gpui::test]
fn no_key_reaches_a_pane_as_a_key_or_as_text(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-p", false);
    for ignored in ["tab", "ctrl-c", "left", "cmd-w", "cmd-t", "cmd-k", "f5"] {
        for is_held in [false, true] {
            assert!(!shown.is_passed_on(ignored, is_held), "{ignored}");
        }
    }
    assert_eq!(shown.typed().as_deref(), Some(""));
    shown.press("a", false);
    for _ in 0..3 {
        shown.press("a", true);
    }
    assert_eq!(shown.typed().as_deref(), Some("aaaa"));
    shown.press("cmd-p", false);
    assert_eq!(shown.typed().as_deref(), Some(""));

    // Closed by Escape, which macOS repeats as if pressed anew.
    shown.press("escape", false);
    assert_eq!(shown.typed(), None);
    for is_held in [true, false, false] {
        shown.press("escape", is_held);
    }
    shown.assert_nothing_reached_a_pane();
    shown.let_go("escape");
    shown.press("escape", false);
    assert_eq!(shown.reached(), [(7, "\u{1b}".to_owned())]);

    // Closed by a click with a letter held.
    shown.press("cmd-p", false);
    shown.press("a", false);
    shown.click(20.0, 300.0, 1);
    assert_eq!(shown.typed(), None);
    shown.press("a", true);
    shown.press("a", true);
    shown.assert_nothing_reached_a_pane();
    shown.assert_the_next_key_reaches_the_pane();
}

/// Return chooses the pane the window is in, so that whatever leaked would reach it.
#[gpui::test]
fn return_held_after_choosing_types_nothing(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-p", false);
    let server = &mut shown.server;
    shown.window.update(shown.cx, |window, _| {
        read_palette(&mut window.phase, server);
    });
    for _ in 0..4 {
        shown.press("down", false);
    }
    shown.press("enter", false);
    assert_eq!(shown.typed(), None);
    shown.press("enter", true);
    shown.press("enter", true);
    shown.assert_nothing_reached_a_pane();
    shown.press("enter", false);
    assert_eq!(shown.reached(), [(7, "\r".to_owned())]);
}

/// Held since before it opened: Cmd-P itself, and a Return typed to a program.
#[gpui::test]
fn a_key_held_as_the_palette_opens_does_nothing_to_it(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-p", false);
    shown.press("cmd-p", true);
    shown.press("enter", true);
    shown.press("a", true);
    assert_eq!(shown.typed().as_deref(), Some(""));
    shown.assert_nothing_reached_a_pane();
}

#[gpui::test]
fn text_from_an_input_method_goes_to_the_palette(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-p", false);
    // A dead key is the input method's, which gives back what it makes of it.
    shown.press("`", false);
    assert_eq!(shown.typed().as_deref(), Some("`"));
    shown.press("cmd-p", false);
    shown.compose("ka");
    shown.commit("\u{304b}");
    assert_eq!(shown.typed().as_deref(), Some("\u{304b}"));
    // The first Escape ends the composition, and the next closes.
    shown.compose("ka");
    shown.press("escape", false);
    assert!(shown.with(|window, _, _| window.ime.marked_range_utf16().is_none()));
    assert_eq!(shown.typed().as_deref(), Some("\u{304b}"));
    shown.press("escape", false);
    assert_eq!(shown.typed(), None);
    shown.assert_nothing_reached_a_pane();
    shown.commit("e");
    assert_eq!(shown.reached(), [(7, "e".to_owned())]);
}

#[gpui::test]
fn what_is_being_composed_is_dropped_as_the_palette_opens_and_closes(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    let is_composing =
        |shown: &mut Shown| shown.with(|window, _, _| window.ime.marked_range_utf16().is_some());
    shown.compose("ka");
    shown.press("cmd-p", false);
    assert!(!is_composing(&mut shown));
    shown.compose("ka");
    assert!(is_composing(&mut shown));
    shown.click(20.0, 300.0, 1);
    assert_eq!(shown.typed(), None);
    assert!(!is_composing(&mut shown));
}

/// Through the scrim that is really drawn, over a tab, the panes and a caption's buttons.
#[gpui::test]
fn no_click_or_wheel_reaches_what_is_behind_the_palette(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    let viewport = shown.cx.update(|window, _| window.viewport_size());
    let (width, height) = (viewport.width.as_f32(), viewport.height.as_f32());
    // The button at the bar's right end, twice: the second click must not close it again.
    shown.click(width - 21.0, 20.0, 1);
    shown.click(width - 21.0, 20.0, 2);
    assert_eq!(shown.typed().as_deref(), Some(""));
    shown.dispatch(PlatformInput::Scroll(ScrollEvent {
        position: point(px(20.0), px(height - 20.0)),
        delta: ScrollDelta::Lines(point(0.0, 3.0)),
        ..ScrollEvent::default()
    }));
    // The box itself is not outside.
    shown.click(width / 2.0, 140.0, 1);
    assert!(shown.typed().is_some());
    // Over the second pane, which a press would focus, and twice.
    shown.click(width - 40.0, height - 40.0, 1);
    assert_eq!(shown.typed(), None);
    shown.click(width - 40.0, height - 40.0, 2);
    let current_pane =
        |window: &mut AppWindow| current_pane_for_display(attachment_of(&mut window.phase));
    assert_eq!(shown.with(|window, _, _| current_pane(window)), pane(1));
    shown.assert_nothing_reached_a_pane();
    // A click of its own reaches it.
    shown.click(width - 40.0, height - 40.0, 1);
    assert_eq!(shown.with(|window, _, _| current_pane(window)), pane(2));
    // Opened by the key this time, so only the click that closes it is there to be doubled.
    shown.press("cmd-p", false);
    shown.click(40.0, height - 40.0, 1);
    assert_eq!(shown.typed(), None);
    shown.click(40.0, height - 40.0, 2);
    assert_eq!(shown.with(|window, _, _| current_pane(window)), pane(2));
}

/// A flick of the palette's list goes on by itself after Escape. It is the pane's again after a
/// pause, or as soon as another begins.
#[gpui::test]
fn a_scroll_that_began_over_the_palette_does_not_go_on_in_a_pane(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.with(|window, _, _| {
        let state = attachment_of(&mut window.phase).panes.get_mut(&pane(1));
        let mut reporting_screen = screen(0, vec![line(0)], None);
        reporting_screen.mouse = Some(reporting(MouseTracking::Normal));
        let update = ScreenUpdate::Full {
            screen: reporting_screen,
            seq: 1,
        };
        apply_update(state.expect("a pane"), update);
    });
    let frame = Duration::from_millis(16);
    for (next, after) in [
        (TouchPhase::Started, frame),
        (TouchPhase::Moved, Duration::from_secs(1)),
    ] {
        shown.press("cmd-p", false);
        shown.scroll(TouchPhase::Started, frame);
        shown.scroll(TouchPhase::Moved, frame);
        shown.press("escape", false);
        shown.let_go("escape");
        for _ in 0..20 {
            shown.scroll(TouchPhase::Moved, frame);
        }
        shown.assert_nothing_reached_a_pane();
        shown.scroll(next, after);
        assert_eq!(shown.reached().len(), 1, "{next:?}");
    }
}

/// A connection lost with every pane already ended leaves them drawn, and no palette over them.
#[gpui::test]
fn the_palette_closes_when_the_connection_is_lost(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-p", false);
    shown.with(|window, _, cx| {
        for stream in [7, 8] {
            window.phase.handle_ended(stream, EndReason::Closed);
        }
        window.handle_client_event(ClientEvent::Disconnected, cx);
    });
    assert!(shown.with(|window, _, _| matches!(window.phase, Phase::Attached(_))));
    assert_eq!(shown.typed(), None);
}

/// Pane 1 with another on each side of it, in the first of three tabs and the first of three
/// sessions, so that no two actions do the same. Pane 1 has a line selected, and the clipboard
/// has "clip".
fn shown_among_many(cx: &mut TestAppContext) -> Shown<'_> {
    let leaf = |id| Layout::Pane(pane(id));
    let beside = |first, second| split(Orientation::Horizontal, first, second);
    let over = |first, second| split(Orientation::Vertical, first, second);
    let column = over(leaf(4), over(leaf(1), leaf(5)));
    let layout = beside(leaf(3), beside(column, leaf(2)));
    let (mut phase, server) = attached(layout.clone(), 1);
    let attachment = attachment_of(&mut phase);
    attachment.sessions = (1..=3).map(|id| session_record(id, id)).collect();
    attachment.tabs = vec![
        tab_record(1, layout, 1),
        tab_record(2, leaf(6), 6),
        tab_record(3, leaf(7), 7),
    ];
    let state = attachment.panes.get_mut(&pane(1)).expect("pane 1");
    let update = ScreenUpdate::Full {
        screen: screen(0, vec![line(0)], None),
        seq: 1,
    };
    apply_update(state, update);
    let mut shown = Shown::of((phase, server), cx);
    shown.with(|window, _, cx| {
        let bounds = window
            .phase
            .current_pane()
            .expect("pane 1")
            .last_bounds
            .get();
        let at = bounds.expect("it is drawn").origin;
        window.phase.press(&MouseDownEvent {
            click_count: 3,
            ..left_press(at.x.as_f32() + 5.0, at.y.as_f32() + 5.0)
        });
        assert!(window.phase.text_to_copy().is_some());
        cx.write_to_clipboard(ClipboardItem::new_string("clip".to_owned()));
    });
    shown
}

/// What an action did: everything sent but the palette's own questions and the sizes of what is
/// drawn, what is on the clipboard, and the session asked for, which no call names.
type Done = (Vec<Sent>, Option<String>, SessionId);

fn done_in(shown: &mut Shown<'_>) -> Done {
    let (clipboard, wanted) = shown.with(|window, _, cx| {
        mark(&mut window.phase);
        let clipboard = cx.read_from_clipboard().and_then(|item| item.text());
        (clipboard, wanted_session(attachment_of(&mut window.phase)))
    });
    let mut sent = Vec::new();
    loop {
        match shown.server.next() {
            Sent::Typed { bytes, .. } if bytes == b"mark" => return (sent, clipboard, wanted),
            Sent::Call(method, _)
                if ["tab.list", "pane.list"].contains(&method.as_str())
                    || method.ends_with(".declare-size") => {}
            other @ (Sent::Call(..) | Sent::Typed { .. }) => sent.push(other),
        }
    }
}

#[gpui::test]
fn each_action_does_from_the_palette_what_its_key_or_button_does(cx: &mut TestAppContext) {
    // "Tab: Close" has no key, and is compared with the tab's own button.
    let rows = [
        ("Pane: Split right", "cmd-d"),
        ("Pane: Split down", "cmd-shift-d"),
        ("Pane: Close", "cmd-w"),
        ("Pane: Go left", "cmd-alt-left"),
        ("Pane: Go right", "cmd-alt-right"),
        ("Pane: Go up", "cmd-alt-up"),
        ("Pane: Go down", "cmd-alt-down"),
        ("Pane: Copy", "cmd-c"),
        ("Pane: Paste", "cmd-v"),
        ("Tab: New", "cmd-t"),
        ("Tab: Close", ""),
        ("Tab: Previous", "cmd-{"),
        ("Tab: Next", "cmd-}"),
        ("Session: New", "cmd-n"),
        ("Session: Previous", "cmd-ctrl-up"),
        ("Session: Next", "cmd-ctrl-down"),
        ("Text: Larger", "cmd-="),
        ("Text: Smaller", "cmd--"),
        ("Text: Default size", "cmd-0"),
    ];
    // "Session: End", "Session: Set colour…" and "Settings: Theme…" have neither, and ask before
    // they do anything: `closing.rs`, `colour.rs` and `theme.rs` here. "Pane: Find…" and the four
    // that move the view type nothing: `find.rs` and `scroll_keys.rs` here. The rows that move a
    // border have neither key nor button: `move_border.rs` here, with those that split left or up
    // and those that swap. The other two settings ask too: `option_key.rs`. "Tab: Rename" and
    // "Session: Rename" have neither: `rename.rs` here. The bar's rows, which are listed only
    // with the server's setting: `side_bar.rs`.
    let titles = TABLE.iter().filter_map(|entry| entry.title);
    let titles: Vec<_> = titles
        .filter(|title| {
            let elsewhere = [
                "Session: End",
                "Session: Set colour\u{2026}",
                "Settings: Theme\u{2026}",
                "Settings: Scrollback\u{2026}",
                "Pane: Fill the tab",
                "Pane: Find\u{2026}",
                "Pane: Page up",
                "Pane: Page down",
                "Pane: Scroll to top",
                "Pane: Scroll to bottom",
                "Pane: Move border left",
                "Pane: Move border right",
                "Pane: Move border up",
                "Pane: Move border down",
                "Pane: Split left",
                "Pane: Split up",
                "Pane: Swap left",
                "Pane: Swap right",
                "Pane: Swap up",
                "Pane: Swap down",
                "Settings: Light terminal theme\u{2026}",
                "Settings: Dark terminal theme\u{2026}",
                "Settings: Option key\u{2026}",
                "Settings: Cursor animation\u{2026}",
                "Tab: Rename",
                "Session: Rename",
                "Bar: Move to the side",
                "Bar: Move to the top",
                "Settings: Bar position\u{2026}",
                "Settings: Copy from programs\u{2026}",
            ];
            !elsewhere.contains(title)
        })
        .collect();
    assert_eq!(rows.map(|(title, _)| title).to_vec(), titles);
    // Starts with what doing nothing leaves, so a row that does nothing is found too.
    let mut all = vec![done_in(&mut shown_among_many(cx))];
    for (title, key) in rows {
        let mut shown = shown_among_many(cx);
        if key.is_empty() {
            shown.with(|window, _, _| {
                let close = tabs::Click::Close(TabId::from_raw(1));
                window.phase.click_in_bar(close, 1);
            });
        } else {
            shown.press(key, false);
        }
        let expected = done_in(&mut shown);

        let mut shown = shown_among_many(cx);
        shown.press("cmd-shift-p", false);
        shown.commit(title);
        shown.press("enter", false);
        assert_eq!(shown.typed(), None, "{title}");
        shown.press("enter", true);
        assert_eq!(done_in(&mut shown), expected, "{title}");
        assert!(!all.contains(&expected), "{title} does what another does");
        all.push(expected);
    }
}

#[gpui::test]
fn the_actions_are_listed_by_their_key_or_by_typing_the_sign_first(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    let count = |shown: &mut Shown<'_>| {
        shown.with(|window, _, _| window.phase.palette().map(Palette::row_count))
    };
    shown.press("cmd-shift-p", false);
    // Held, it does not start again.
    shown.press("t", false);
    shown.press("cmd-shift-p", true);
    assert_eq!(shown.typed().as_deref(), Some(">t"));
    shown.press("cmd-shift-p", false);
    assert_eq!(shown.typed().as_deref(), Some(">"));
    assert_eq!(count(&mut shown), Some(46));
    shown.press("backspace", false);
    assert_eq!(shown.typed().as_deref(), Some(""));
    assert_eq!(count(&mut shown), Some(0), "no pane has been read yet");
    shown.press(">", false);
    assert_eq!(count(&mut shown), Some(46));
    shown.press("cmd-p", false);
    assert_eq!(shown.typed().as_deref(), Some(""));
    shown.assert_nothing_reached_a_pane();
}

/// Return held, and the rest of a double click, choose nothing in the list a row leads to.
#[gpui::test]
fn each_row_of_the_help_puts_the_palette_in_that_mode(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-p", false);
    for (downs, typed) in [(0, ""), (1, ">"), (2, "?")] {
        shown.press("cmd-p", false);
        shown.press("?", false);
        for _ in 0..downs {
            shown.press("down", false);
        }
        shown.press("enter", false);
        shown.press("enter", true);
        assert_eq!(shown.typed().as_deref(), Some(typed));
    }
    let width = shown.cx.update(|window, _| window.viewport_size().width);
    for (y, typed) in [(190.0, ""), (232.0, ">"), (274.0, "?")] {
        shown.press("cmd-p", false);
        shown.press("?", false);
        for click_count in [1, 2] {
            shown.click(width.as_f32() / 2.0, y, click_count);
            assert_eq!(shown.typed().as_deref(), Some(typed));
        }
    }
    shown.assert_nothing_reached_a_pane();
    shown.press("escape", false);
    shown.assert_the_next_key_reaches_the_pane();
}

/// The second click of a double click lands on the pane behind the row.
#[gpui::test]
fn an_action_clicked_is_done_once(cx: &mut TestAppContext) {
    let mut shown = shown_among_many(cx);
    let width = shown.cx.update(|window, _| window.viewport_size().width);
    shown.press("cmd-shift-p", false);
    shown.commit("go left");
    // Over pane 4, clear of the border in the middle.
    let x = width.as_f32() / 2.0 + 60.0;
    for click_count in [1, 2] {
        shown.click(x, 190.0, click_count);
        assert_eq!(shown.typed(), None);
    }
    let (sent, ..) = done_in(&mut shown);
    assert_eq!(sent, [call_on("pane.focus", 3)]);
}

/// `restore-layout-after-restart` R17: what the window records is the session it shows, not one
/// asked for and not yet drawn.
#[gpui::test]
fn the_session_shown_is_recorded_when_first_shown_and_each_time_another_is(
    cx: &mut TestAppContext,
) {
    let folder = std::env::temp_dir().join(format!("steg-app-shown-{}", std::process::id()));
    let record = folder.join("last-session.json");
    let mut sessions = both_sessions();
    (sessions[0].key, sessions[1].key) = (Some(11), Some(22));
    let mut shown = Shown::new(cx);
    shown.with(|window, _, _| {
        window.last_shown = crate::last_session::LastShown::new(Some(record.clone()));
        attachment_of(&mut window.phase).sessions = sessions.to_vec();
    });
    // Anything the server says: the window records what it shows as it hears it.
    let heard = |shown: &mut Shown| {
        shown.event(TreeEvent::PaneBell { pane: pane(1) });
        crate::last_session::read(&record)
    };
    assert_eq!(heard(&mut shown), Some(11));

    shown.with(|window, _, _| window.phase.show_session(session(2)));
    assert_eq!(heard(&mut shown), Some(11), "not drawn yet");

    let server = &mut shown.server;
    shown.window.update(shown.cx, |window, _| {
        let phase = &mut window.phase;
        read_to_a_re_read(server);
        server.list_all(phase, &sessions);
        assert!(matches!(server.next(), Sent::Call(method, _) if method == "tab.list"));
        server.list(phase, &[second_tab()]);
        server.attach_next(phase, 3);
        server.attach_next(phase, 4);
    });
    assert_eq!(heard(&mut shown), Some(22));
    std::fs::remove_dir_all(folder).expect("the record's folder");
}
