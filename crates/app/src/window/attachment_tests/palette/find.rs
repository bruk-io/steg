//! The find field, with a server that answers only when it is told to: that nothing typed for it
//! reaches a pane, that it can always be closed, which pane it is in, and what it asks. It is with
//! the palette's tests for their window, which draws and dispatches for real.

use steg_sdk::{FindMatch, FindPosition, Found, MAX_FIND_TEXT};

use super::*;
use crate::find;

/// Two panes side by side, each with rows 100 to 104 live over 100 rows of history.
fn window() -> (Phase, FakeServer) {
    let (mut phase, server) = two_panes_with_history([None, None]);
    let attachment = attachment_of(&mut phase);
    attachment.sessions = both_sessions().to_vec();
    attachment.tabs = both_tabs(second_tab()).to_vec();
    (phase, server)
}

/// What is typed in the field, or `None` while it is closed.
fn typed_in(phase: &Phase) -> Option<&str> {
    Some(phase.find()?.typed())
}

fn count(phase: &Phase) -> String {
    let find = phase.find().expect("it is open");
    find.count().unwrap_or_default()
}

fn type_in(phase: &mut Phase, text: &str) {
    phase.press_find_key(&find::Key::Text(text.to_owned()), false);
}

/// One match on each of these rows, newest first.
fn matches_on(rows: &[u64]) -> Response {
    let at = |row, column| FindPosition {
        row: RowId {
            epoch: 0,
            offset: row,
        },
        column,
    };
    let found = |row: &u64| FindMatch {
        start: at(*row, 0),
        end: at(*row, 3),
    };
    let found = Found::Matches {
        matches: rows.iter().map(found).collect(),
        next: None,
    };
    Response::Ok(serde_json::to_value(found).expect("matches serialise"))
}

/// Reads up to the next `pane.find`, and returns its pane and text.
fn next_find(server: &mut FakeServer) -> (String, String) {
    loop {
        if let Sent::Call(method, params) = server.next()
            && method == "pane.find"
        {
            let text = |name: &str| params[name].as_str().expect("text").to_owned();
            return (text("target"), text("text"));
        }
    }
}

/// Answers both parts of a search: the rows above, and those below.
fn answer_search(phase: &mut Phase, server: &mut FakeServer, above: &[u64], below: &[u64]) {
    for rows in [above, below] {
        answer_next(server, phase, "pane.find", matches_on(rows));
    }
}

/// How many `pane.find` calls were sent, and that nothing was typed anywhere.
fn finds_sent(phase: &mut Phase, server: &mut FakeServer) -> usize {
    mark(phase);
    let mut count = 0;
    loop {
        match server.next() {
            Sent::Call(method, _) => count += usize::from(method == "pane.find"),
            Sent::Typed { bytes, .. } => {
                assert_eq!(bytes, b"mark");
                return count;
            }
        }
    }
}

#[test]
fn every_kind_of_input_is_the_fields_or_nobodys() {
    let ways: [Way; 7] = [
        ("a key", |phase| {
            assert!(phase.type_key(&key("a")), "kept from the input method");
        }),
        ("Return", |phase| {
            phase.type_key(&key("enter"));
            phase.press_find_key(&find::Key::Step { is_down: true }, false);
        }),
        ("a paste", |phase| phase.paste(Some("b\nrm -rf"))),
        ("bytes", |phase| phase.send_typed(b"a".to_vec())),
        ("composed text", |phase| {
            assert!(phase.type_text_in_overlay("\u{304b}"));
        }),
        ("Backspace", |phase| {
            phase.press_find_key(&find::Key::Backspace, false);
        }),
        ("Cmd-F again", Phase::open_find),
    ];
    for (name, way) in ways {
        let (mut phase, mut server) = window();
        phase.open_find();
        type_in(&mut phase, "x");
        way(&mut phase);
        assert!(typed_in(&phase).is_some(), "{name}");
        assert_eq!(reached(&mut phase, &mut server), [], "{name}");
    }
}

/// Its name, what it does, and the first call it sends.
type Shortcut = (&'static str, fn(&mut Phase), &'static str);

#[test]
fn a_shortcut_or_a_click_elsewhere_closes_it_and_does_what_it_does() {
    let ways: [Shortcut; 10] = [
        (
            "split",
            |phase| {
                phase.act(PaneAction::Split(Direction::Right), false);
            },
            "pane.split",
        ),
        (
            "move",
            |phase| {
                phase.act(PaneAction::Focus(Direction::Right), false);
            },
            "pane.focus",
        ),
        (
            "close",
            |phase| {
                phase.act(PaneAction::Close, false);
            },
            "pane.close",
        ),
        (
            "a tab",
            |phase| phase.act_on_tabs(TabAction::Next, false),
            "tab.focus",
        ),
        (
            "a session",
            |phase| phase.act_on_sessions(SessionAction::Next, false),
            "session.list",
        ),
        ("a new tab", Phase::new_tab, "tab.new"),
        ("a new session", Phase::new_session, "session.new"),
        ("the palette", Phase::open_palette, "tab.list"),
        (
            "a click in the other pane",
            |phase| {
                phase.press(&left_press(OVER_PANE_2, 200.0));
            },
            "pane.focus",
        ),
        (
            "a click in the bar",
            |phase| {
                phase.click_in_bar(tabs::Click::Close(TabId::from_raw(1)), 1);
            },
            "tab.close",
        ),
    ];
    for (name, way, expected) in ways {
        let (mut phase, mut server) = window();
        phase.open_find();
        way(&mut phase);
        assert_eq!(typed_in(&phase), None, "{name}");
        let Sent::Call(method, _) = server.next() else {
            panic!("{name} typed something");
        };
        assert_eq!(method, expected, "{name}");
    }
}

#[test]
fn copying_selecting_and_the_wheel_in_its_own_pane_leave_it_open() {
    let (mut phase, mut server) = window();
    phase.open_find();
    let press = left_press(OVER_PANE_1, 200.0);
    assert!(phase.press(&press).handled);
    assert!(selecting_cell(&phase, 1).is_some());
    assert_eq!(
        phase.scroll(&wheel(OVER_PANE_1, 3.0, TouchPhase::Moved)),
        Some(true)
    );
    type_in(&mut phase, "a");
    assert_eq!(
        scrolled_to(&mut phase),
        [Some(97), None],
        "typing moves nothing"
    );
    assert_eq!(typed_in(&phase), Some("a"));
    assert_eq!(reached(&mut phase, &mut server), []);
}

/// Each thing the count can say, and a server that has made it say so.
fn in_each_state() -> Vec<(&'static str, Phase, FakeServer)> {
    let answers: [(&str, Vec<Response>); 7] = [
        ("searching", vec![]),
        ("1 of 1", vec![matches_on(&[50]), matches_on(&[])]),
        ("no matches", vec![matches_on(&[]), matches_on(&[])]),
        (
            "not in full-screen programs",
            vec![Response::Ok(json!("AlternateScreen"))],
        ),
        ("needs a newer server", vec![refused()]),
        ("search failed", vec![gone()]),
        ("search failed", vec![Response::Ok(json!("nonsense"))]),
    ];
    answers
        .into_iter()
        .map(|(says, answers)| {
            let (mut phase, mut server) = window();
            phase.open_find();
            type_in(&mut phase, "row");
            for answer in answers {
                answer_next(&mut server, &mut phase, "pane.find", answer);
            }
            assert_eq!(count(&phase), says);
            (says, phase, server)
        })
        .collect()
}

#[test]
fn it_can_be_closed_whatever_it_says() {
    let ways: [Way; 3] = [
        ("Escape", |phase| {
            phase.press_find_key(&find::Key::Close, false)
        }),
        ("its button", |phase| {
            phase.click_in_find(find::Button::Close)
        }),
        ("the other pane", |phase| {
            phase.press(&left_press(OVER_PANE_2, 200.0));
        }),
    ];
    for (name, way) in ways {
        for (says, mut phase, mut server) in in_each_state() {
            let view = drawn_top(&mut phase, 1);
            let wanted = scrolled_to(&mut phase);
            way(&mut phase);
            assert_eq!(typed_in(&phase), None, "{name}: {says}");
            assert_eq!(drawn_top(&mut phase, 1), view, "{name}: {says}");
            assert_eq!(scrolled_to(&mut phase), wanted, "{name}: {says}");
            phase.type_key(&key("a"));
            let stream = if name == "the other pane" { 8 } else { 7 };
            assert_eq!(server.next_typed(), typed(stream, b"a"), "{name}: {says}");
        }
    }
}

#[test]
fn a_match_far_back_is_drawn_after_one_answer_and_steps_go_both_ways() {
    let (mut phase, mut server) = window();
    phase.open_find();
    type_in(&mut phase, "row");
    assert_eq!(
        next_find(&mut server),
        (pane_target(1, 1), "row".to_owned())
    );
    answer_search(&mut phase, &mut server, &[103, 70, 20], &[]);
    assert_eq!(count(&phase), "3 of 3");
    assert_eq!(scrolled_to(&mut phase), [None, None], "in view already");
    phase.press_find_key(&find::Key::Step { is_down: true }, false);
    assert_eq!(count(&phase), "1 of 3");
    assert_eq!(drawn_top(&mut phase, 1), 100, "until the rows come");
    while !matches!(server.next(), Sent::Call(method, _) if method == "pane.page") {}
    answer_page(&mut phase, &mut server);
    let top = drawn_top(&mut phase, 1);
    assert!((1..20).contains(&top), "{top}");
    phase.click_in_find(find::Button::Next);
    assert_eq!(count(&phase), "2 of 3");
    phase.press_find_key(&find::Key::Step { is_down: false }, false);
    assert_eq!(count(&phase), "1 of 3");
    assert_eq!(reached(&mut phase, &mut server), []);
}

#[test]
fn typing_quickly_leaves_one_request_out_and_a_late_answer_is_ignored() {
    let (mut phase, mut server) = window();
    phase.open_find();
    for letter in ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"] {
        type_in(&mut phase, letter);
    }
    // Closing does not stop it either, so a field opened again waits for the same one.
    phase.press_find_key(&find::Key::Close, false);
    phase.open_find();
    type_in(&mut phase, "row");
    assert_eq!(finds_sent(&mut phase, &mut server), 1);
    server.answer(&mut phase, "pane.find", matches_on(&[50]));
    assert_eq!(count(&phase), "searching");
    assert_eq!(scrolled_to(&mut phase), [None, None]);
    assert_eq!(next_find(&mut server).1, "row");
    // Emptied, it asks for nothing more.
    phase.open_find();
    server.answer(&mut phase, "pane.find", matches_on(&[50]));
    assert_eq!(finds_sent(&mut phase, &mut server), 0);
}

#[test]
fn text_longer_than_the_server_takes_is_cut_and_searched() {
    let long = "\u{e9}".repeat(MAX_FIND_TEXT);
    let ways: [fn(&mut Phase, &str); 3] = [
        |phase, text| phase.paste(Some(text)),
        |phase, text| {
            for c in text.chars() {
                type_in(phase, &c.to_string());
            }
        },
        |phase, text| {
            phase.type_text_in_overlay(text);
        },
    ];
    for way in ways {
        let (mut phase, mut server) = window();
        phase.open_find();
        way(&mut phase, &format!("{long}abc"));
        assert_eq!(typed_in(&phase), Some(&long[..]));
        let (_, first) = next_find(&mut server);
        server.answer(&mut phase, "pane.find", matches_on(&[]));
        if first != long {
            assert_eq!(next_find(&mut server).1, long);
        }
        assert_eq!(count(&phase), "searching");
    }
}

#[test]
fn opened_while_a_tab_is_on_its_way_it_is_in_that_ones_pane() {
    for (ask, method, answer) in ways_to_ask() {
        let (mut phase, mut server) = window();
        ask(&mut phase);
        phase.type_key(&key("a"));
        phase.open_find();
        type_in(&mut phase, "row");
        phase.paste(Some("s"));
        assert_eq!(count(&phase), "searching");
        assert_eq!(finds_sent(&mut phase, &mut server), 0, "in no pane yet");
        server.answer(&mut phase, method, Response::Ok(answer));
        while server.next() != list_sessions() {}
        server.fetch(&mut phase, 2);
        server.list(&mut phase, &both_tabs(second_tab()));
        server.attach_next(&mut phase, 3);
        server.attach_next(&mut phase, 4);
        assert_eq!(typed_in(&phase), Some("rows"));
        // What was typed before Cmd-F was for the program.
        assert_eq!(server.next_typed(), typed(9, b"a"));
        assert_eq!(
            next_find(&mut server),
            (pane_target(2, 3), "rows".to_owned())
        );
        assert_eq!(reached(&mut phase, &mut server), []);
    }
}

#[test]
fn opened_while_a_session_is_on_its_way_it_is_in_that_ones_pane() {
    let (mut phase, mut server) = window();
    phase.show_session(session(2));
    phase.type_key(&key("a"));
    phase.open_find();
    type_in(&mut phase, "row");
    // Not for what is held for the program either.
    phase.type_key(&key("z"));
    phase.send_typed(b"z".to_vec());
    read_second_session(&mut phase, &mut server);
    assert_eq!(shown_session(&mut phase), 2);
    assert_eq!(server.next_typed(), typed(9, b"a"));
    let (target, text) = next_find(&mut server);
    assert!(target.ends_with(&format!(".{}", pane(3))), "{target}");
    assert_eq!(text, "row");
    assert_eq!(typed_in(&phase), Some("row"));
    assert_eq!(reached(&mut phase, &mut server), []);
}

/// By a session that has gone, one that cannot be read, and one that cannot be made.
#[test]
fn a_switch_that_fails_leaves_it_in_the_old_pane_with_its_text() {
    let ways: [fn(&mut Phase, &mut FakeServer); 3] = [
        |phase, server| {
            read_to_a_re_read(server);
            server.list_all(phase, &[session_record(1, 1)]);
        },
        |phase, server| {
            for _ in 0..3 {
                answer_next(server, phase, "session.list", refused());
            }
        },
        |phase, server| answer_next(server, phase, "session.new", refused()),
    ];
    for (index, fail) in ways.into_iter().enumerate() {
        let (mut phase, mut server) = window();
        if index == 2 {
            phase.new_session();
        } else {
            phase.show_session(session(2));
        }
        phase.type_key(&key("a"));
        phase.open_find();
        type_in(&mut phase, "row");
        fail(&mut phase, &mut server);
        assert!(phase.hold_mut().is_none(), "{index}");
        type_in(&mut phase, "s");
        assert_eq!(typed_in(&phase), Some("rows"), "{index}");
        let (target, _) = next_find(&mut server);
        assert_eq!(target, pane_target(1, 1), "{index}");
        assert_eq!(reached(&mut phase, &mut server), [], "{index}");
    }
}

/// The current pane closes, and another client moves the focus.
#[test]
fn it_goes_with_the_focus_when_that_moves_by_itself() {
    let changes: [(TreeEvent, Layout); 2] = [
        (TreeEvent::PaneClosed { id: pane(1) }, Layout::Pane(pane(2))),
        (focused(2), side_by_side()),
    ];
    for (event, layout) in changes {
        let (mut phase, mut server) = window();
        phase.open_find();
        type_in(&mut phase, "row");
        assert_eq!(next_find(&mut server).0, pane_target(1, 1));
        if layout != side_by_side() {
            phase.handle_ended(7, EndReason::Closed);
        }
        phase.handle_tree_event(&event);
        assert_eq!(server.next(), list_sessions());
        server.show(&mut phase, layout, 2);
        type_in(&mut phase, "s");
        assert_eq!(typed_in(&phase), Some("rows"));
        // The answer for the old pane is no use to this one.
        server.answer(&mut phase, "pane.find", matches_on(&[50]));
        assert_eq!(count(&phase), "searching");
        assert_eq!(
            next_find(&mut server),
            (pane_target(1, 2), "rows".to_owned())
        );
        answer_search(&mut phase, &mut server, &[60], &[]);
        assert_eq!(count(&phase), "1 of 1");
        assert!(drawn_top(&mut phase, 2) <= 100);
        assert_eq!(reached(&mut phase, &mut server), []);
    }
}

#[test]
fn with_no_pane_left_it_closes_and_typing_goes_nowhere() {
    let (mut phase, mut server) = window();
    phase.open_find();
    type_in(&mut phase, "row");
    phase.handle_ended(7, EndReason::Closed);
    phase.handle_tree_event(&TreeEvent::SessionClosed { id: session(1) });
    answer_next(
        &mut server,
        &mut phase,
        "session.list",
        Response::Ok(json!([])),
    );
    assert_eq!(typed_in(&phase), None);
    assert_says_it_ended(&mut phase, &mut server);
    phase.open_find();
    assert_eq!(typed_in(&phase), None, "nowhere to find anything");
}

#[test]
fn a_place_pushed_out_of_the_scrollback_is_searched_for_again_from_the_view() {
    let (mut phase, mut server) = window();
    phase.open_find();
    type_in(&mut phase, "row");
    assert_eq!(next_find(&mut server).1, "row");
    let mut later = screen(900, (900..905).map(line).collect(), None);
    later.oldest_row = RowId {
        epoch: 0,
        offset: 500,
    };
    let update = ScreenUpdate::Full {
        screen: later,
        seq: 2,
    };
    assert!(phase.handle_update(7, update));
    server.answer(&mut phase, "pane.find", matches_on(&[]));
    let Sent::Call(method, params) = server.next() else {
        panic!("a call");
    };
    assert_eq!((&method[..], &params["offset"]), ("pane.find", &json!(905)));
}

/// Output in pane 1, whose live screen is then rows `top` to `top + 4` and which keeps the rows
/// from `oldest`.
fn output(oldest: u64, top: u64) -> ScreenUpdate {
    let mut screen = screen(top, (top..top + 5).map(line).collect(), None);
    screen.oldest_row.offset = oldest;
    ScreenUpdate::Full { screen, seq: 2 }
}

/// By output that adds a match, overwrites the current one, prunes it, prunes all of them, and
/// changes nothing. The view is scrolled back, and it is at the bottom.
#[test]
fn searching_what_was_printed_since_moves_no_view() {
    let cases: [(&str, u64, u64, &[u64], &str); 5] = [
        ("adds one", 0, 110, &[112, 103, 102], "3 of 4"),
        ("overwrites", 0, 100, &[102], "2 of 2"),
        ("prunes", 103, 110, &[103], "1 of 1"),
        ("prunes all", 105, 110, &[112], "1 of 1"),
        ("changes nothing", 0, 100, &[103, 102], "3 of 3"),
    ];
    for is_scrolled in [false, true] {
        for (name, oldest, top, since, says) in cases {
            let (mut phase, mut server) = window();
            phase.open_find();
            type_in(&mut phase, "row");
            answer_search(&mut phase, &mut server, &[103, 102, 20], &[]);
            if is_scrolled {
                phase.scroll(&wheel(OVER_PANE_1, 3.0, TouchPhase::Moved));
            }
            assert!(phase.handle_update(7, output(oldest, top)), "{name}");
            let views = |phase: &mut Phase| (drawn_top(phase, 1), scrolled_to(phase));
            let before = views(&mut phase);
            phase.change_find(find::Find::end_rest);
            answer_next(&mut server, &mut phase, "pane.find", matches_on(since));
            if name == "prunes all" {
                answer_next(&mut server, &mut phase, "pane.find", matches_on(&[]));
            }
            assert_eq!(count(&phase), says, "{name}");
            assert_eq!(views(&mut phase), before, "{name}");
            assert_eq!(reached(&mut phase, &mut server), [], "{name}");
        }
    }
}

/// By the window's own timer, in a pane that prints all the while.
#[gpui::test]
fn a_busy_pane_is_asked_once_at_a_time_and_100_ms_after_the_last_answer(cx: &mut TestAppContext) {
    let mut shown = Shown::of(window(), cx);
    shown.press("cmd-f", false);
    shown.press("a", false);
    let print = |shown: &mut Shown| {
        shown.with(|window, _, cx| {
            let update = output(0, 110);
            window.handle_client_event(ClientEvent::Update { stream: 7, update }, cx);
        });
    };
    let sent = |shown: &mut Shown| {
        let server = &mut shown.server;
        shown
            .window
            .update(shown.cx, |window, _| finds_sent(&mut window.phase, server))
    };
    let answer = |shown: &mut Shown| {
        let event = shown.server.answered("pane.find", matches_on(&[]));
        shown.with(|window, _, cx| {
            window.handle_client_event(event, cx);
        });
    };
    let pass = |shown: &mut Shown, millis| {
        shown
            .cx
            .executor()
            .advance_clock(Duration::from_millis(millis));
        shown.cx.run_until_parked();
    };
    // The search has two parts, with no rest between them.
    for _ in 0..2 {
        assert_eq!(sent(&mut shown), 1);
        answer(&mut shown);
    }
    for _ in 0..3 {
        print(&mut shown);
        pass(&mut shown, 99);
        print(&mut shown);
        assert_eq!(sent(&mut shown), 0, "it rests");
        pass(&mut shown, 1);
        assert_eq!(sent(&mut shown), 1);
        // However long the answer takes.
        print(&mut shown);
        pass(&mut shown, 500);
        assert_eq!(sent(&mut shown), 0, "one is out");
        answer(&mut shown);
    }
    // What came during the last one is asked about too, and then there is nothing more.
    pass(&mut shown, 100);
    assert_eq!(sent(&mut shown), 1);
    answer(&mut shown);
    pass(&mut shown, 500);
    assert_eq!(sent(&mut shown), 0);
    // Printed after a rest, it is asked about at once.
    print(&mut shown);
    assert_eq!(sent(&mut shown), 1);
}

/// It would take the keys of whoever is typing in the field.
#[test]
fn a_close_refused_while_it_is_open_asks_nothing() {
    let (mut phase, mut server) = window();
    phase.act(PaneAction::Close, false);
    phase.open_find();
    let running = Response::Error(ApiError::new(ErrorCode::ProgramRunning, "running"));
    answer_next(&mut server, &mut phase, "pane.close", running);
    assert!(!is_open(&phase));
    mark(&mut phase);
    let (calls, _) = server.calls_until_typed();
    assert_eq!(calls, [], "nor is what to say in the question read");
    assert_eq!(typed_in(&phase), Some(""));
}

fn shown_text(shown: &mut Shown) -> Option<String> {
    shown.with(|window, _, _| typed_in(&window.phase).map(ToOwned::to_owned))
}

/// Through the key handler and the input handler, as on macOS.
#[gpui::test]
fn no_key_reaches_a_pane_held_or_not(cx: &mut TestAppContext) {
    let mut shown = Shown::of(window(), cx);
    shown.press("x", false);
    assert_eq!(shown.reached(), [(7, "x".to_owned())]);
    // The letter is still down, and so is Cmd-F.
    shown.press("cmd-f", false);
    shown.press("x", true);
    shown.press("cmd-f", true);
    assert_eq!(shown_text(&mut shown).as_deref(), Some(""));
    for ignored in [
        "tab",
        "ctrl-c",
        "left",
        "cmd-k",
        "f5",
        "enter",
        "shift-enter",
    ] {
        for is_held in [false, true] {
            assert!(!shown.is_passed_on(ignored, is_held), "{ignored}");
        }
    }
    shown.press("a", false);
    shown.press("a", true);
    shown.press("shift-b", false);
    assert_eq!(shown_text(&mut shown).as_deref(), Some("aaB"));
    shown.press("backspace", false);
    shown.press("enter", false);
    shown.press("enter", true);
    assert_eq!(shown_text(&mut shown).as_deref(), Some("aa"));

    // Escape, which macOS repeats as if pressed anew.
    shown.press("escape", false);
    assert_eq!(shown_text(&mut shown), None);
    for is_held in [true, false, false] {
        shown.press("escape", is_held);
    }
    shown.assert_nothing_reached_a_pane();
    shown.let_go("escape");
    shown.assert_the_next_key_reaches_the_pane();

    // Closed by a click in the other pane with a letter held.
    shown.press("cmd-f", false);
    shown.press("a", false);
    let width = shown.cx.update(|window, _| window.viewport_size().width);
    shown.click(width.as_f32() - 40.0, 300.0, 1);
    assert_eq!(shown_text(&mut shown), None);
    shown.press("a", true);
    shown.assert_nothing_reached_a_pane();
    shown.press("x", false);
    assert_eq!(shown.reached(), [(8, "x".to_owned())]);
}

#[gpui::test]
fn the_palette_closes_it_and_its_row_opens_it_with_return_spent(cx: &mut TestAppContext) {
    let mut shown = Shown::of(window(), cx);
    shown.press("cmd-f", false);
    shown.press("cmd-shift-p", false);
    assert_eq!(shown_text(&mut shown), None);
    for letter in ["f", "i", "n", "d"] {
        shown.press(letter, false);
    }
    shown.press("enter", false);
    assert_eq!(shown.typed(), None);
    assert_eq!(shown_text(&mut shown).as_deref(), Some(""));
    shown.press("enter", true);
    shown.assert_nothing_reached_a_pane();
}

#[gpui::test]
fn text_from_an_input_method_goes_to_the_field(cx: &mut TestAppContext) {
    let mut shown = Shown::of(window(), cx);
    let is_composing =
        |shown: &mut Shown| shown.with(|window, _, _| window.ime.marked_range_utf16().is_some());
    // Begun in the pane, it is not the field's.
    shown.compose("ka");
    shown.press("cmd-f", false);
    assert!(!is_composing(&mut shown));
    shown.compose("ka");
    shown.commit("\u{304b}");
    assert_eq!(shown_text(&mut shown).as_deref(), Some("\u{304b}"));
    // The first Escape ends the composition, and the next closes.
    shown.compose("ka");
    shown.press("escape", false);
    assert!(!is_composing(&mut shown));
    assert_eq!(shown_text(&mut shown).as_deref(), Some("\u{304b}"));
    shown.compose("ka");
    shown.press("escape", false);
    shown.press("escape", false);
    assert_eq!(shown_text(&mut shown), None);
    shown.assert_nothing_reached_a_pane();
    shown.commit("e");
    assert_eq!(shown.reached(), [(7, "e".to_owned())]);
}

/// The two buttons that are really drawn, at the right of the pane's caption.
#[gpui::test]
fn its_buttons_step_and_close(cx: &mut TestAppContext) {
    let mut shown = Shown::of(window(), cx);
    shown.press("cmd-f", false);
    shown.press("a", false);
    let server = &mut shown.server;
    shown.window.update(shown.cx, |window, _| {
        answer_search(&mut window.phase, server, &[103, 101], &[]);
    });
    let says = |shown: &mut Shown| shown.with(|window, _, _| count(&window.phase));
    assert_eq!(says(&mut shown), "2 of 2");
    let content = shown
        .cx
        .update(|window, _| tabs::pane_area(window.viewport_size()));
    let rects = crate::layout::pane_rectangles(&side_by_side(), content);
    let caption = rects[0].1;
    let (right, y) = (caption.right().as_f32(), caption.top().as_f32() + 15.0);
    let (close, next) = (right - 20.0, right - 52.0);
    shown.click(next, y, 1);
    assert_eq!(says(&mut shown), "1 of 2");
    shown.click(close, y, 1);
    assert_eq!(shown_text(&mut shown), None);
    // The pane's own close button is under the pointer now.
    shown.click(close, y, 2);
    assert_eq!(shown.reached(), []);
    assert!(
        !shown
            .server
            .unanswered
            .iter()
            .any(|(_, call)| call == "pane.close")
    );
}

#[gpui::test]
fn a_lost_connection_closes_it(cx: &mut TestAppContext) {
    let mut shown = Shown::of(window(), cx);
    shown.press("cmd-f", false);
    shown.with(|window, _, cx| {
        for stream in [7, 8] {
            let reason = EndReason::ProgramExited { exit_code: 0 };
            window.handle_client_event(ClientEvent::Ended { stream, reason }, cx);
        }
        assert_eq!(
            typed_in(&window.phase),
            Some(""),
            "an ended pane is searched too"
        );
        window.handle_client_event(ClientEvent::Disconnected, cx);
        assert_eq!(typed_in(&window.phase), None);
        window.phase.open_find();
        assert_eq!(typed_in(&window.phase), None);
    });
}
