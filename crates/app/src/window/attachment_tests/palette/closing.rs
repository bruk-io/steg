//! Asking before something that is running is closed (R37), or a session is ended (R38): what opens the question, what answers
//! it, and what is then sent. All of it in a window that draws and dispatches for real, over a
//! server that answers only when it is told to.

use steg_sdk::PaneRecord;

use super::*;

/// The middle of each answer, from the top of the window.
const KEEP: f32 = 190.0;
const CLOSE_ANYWAY: f32 = 232.0;

fn running() -> Response {
    Response::Error(ApiError::new(ErrorCode::ProgramRunning, "running"))
}

/// A shell with `title` in front of it, which blocks a close, or an idle one.
fn shell(id: u64, title: Option<&str>) -> PaneRecord {
    PaneRecord {
        title: Some(title.unwrap_or("zsh").to_owned()),
        blocks_close: Some(title.is_some()),
        restored: None,
        scrollback_limit: None,
        ..caption::tests::record(id, "shell")
    }
}

/// The parameters of a close of `target`, by force or not.
fn close_of(method: &str, target: String, is_forced: bool) -> Sent {
    let mut params = Map::from_iter([("target".to_owned(), json!(target))]);
    if is_forced {
        params.insert("force".to_owned(), json!(true));
    }
    Sent::Call(method.to_owned(), params)
}

impl Shown<'_> {
    /// The server answers the oldest call to `method`, and the window draws what came of it.
    pub(super) fn answer(&mut self, method: &str, response: Response) {
        let server = &mut self.server;
        self.window.update(self.cx, |window, cx| {
            answer_next(server, &mut window.phase, method, response);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    /// The server refuses the close sent, and says what is in the tab.
    fn refuse(&mut self, method: &str, panes: &[PaneRecord]) {
        self.answer(method, running());
        self.read(panes);
    }

    pub(super) fn read(&mut self, panes: &[PaneRecord]) {
        let panes = serde_json::to_value(panes).expect("records encode");
        self.answer("pane.list", Response::Ok(panes));
    }

    /// Lets a second pass, long enough for what is drawn to be read.
    pub(super) fn later(&mut self) {
        let clock = &self.clock.0;
        clock.set(clock.get() + Duration::from_secs(1));
    }

    /// The title of the question, if one is asked.
    pub(super) fn question(&mut self) -> Option<String> {
        self.with(|window, _, _| window.phase.palette()?.asks())
    }

    /// Every close sent and not read yet.
    pub(super) fn closes(&mut self) -> Vec<Sent> {
        self.with(|window, _, _| mark(&mut window.phase));
        let mut closes = Vec::new();
        loop {
            match self.server.next() {
                Sent::Typed { bytes, .. } if bytes == b"mark" => return closes,
                Sent::Call(method, params) if method.ends_with(".close") => {
                    closes.push(Sent::Call(method, params));
                }
                Sent::Call(..) => {}
                typed @ Sent::Typed { .. } => panic!("{typed:?} reached a pane"),
            }
        }
    }

    pub(super) fn click_at(&mut self, y: f32, click_count: usize) {
        let width = self.cx.update(|window, _| window.viewport_size().width);
        self.click(width.as_f32() / 2.0, y, click_count);
    }

    pub(super) fn event(&mut self, event: TreeEvent) {
        self.with(|window, _, cx| {
            window.handle_client_event(ClientEvent::Tree(event), cx);
        });
    }
}

/// The question about pane 1, in which `make` runs, or about tab 1, drawn and read.
fn asked<'a>(is_tab: bool, cx: &'a mut TestAppContext) -> Shown<'a> {
    let mut shown = Shown::new(cx);
    if is_tab {
        shown.with(|window, _, _| window.phase.close_shown_tab());
    } else {
        shown.press("cmd-w", false);
    }
    let method = if is_tab { "tab.close" } else { "pane.close" };
    assert_eq!(shown.question(), None);
    shown.refuse(method, &[shell(1, Some("make")), shell(2, Some("vim"))]);
    let title = if is_tab {
        "Close tab: tab 1"
    } else {
        "Close pane: shell"
    };
    assert_eq!(shown.question().as_deref(), Some(title));
    assert_eq!(shown.closes(), [], "nothing is closed by asking");
    shown.later();
    shown
}

/// A way to answer.
type Way = (&'static str, fn(&mut Shown<'_>));

#[gpui::test]
fn every_way_of_keeping_it_sends_nothing(cx: &mut TestAppContext) {
    let ways: [Way; 6] = [
        ("Return", |shown| shown.press("enter", false)),
        ("Escape", |shown| shown.press("escape", false)),
        ("a click outside", |shown| shown.click(20.0, 300.0, 1)),
        ("a click on it", |shown| shown.click_at(KEEP, 1)),
        ("down, up and Return", |shown| {
            for key in ["down", "up", "enter"] {
                shown.press(key, false);
            }
        }),
        ("typing first", |shown| {
            shown.press("y", false);
            shown.press("`", false);
            shown.press("cmd-v", false);
            shown.commit("yes");
            assert!(shown.question().is_some());
            shown.press("enter", false);
        }),
    ];
    for is_tab in [false, true] {
        for (name, way) in ways {
            let mut shown = asked(is_tab, cx);
            shown.with(|_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string("y".to_owned()));
            });
            way(&mut shown);
            assert_eq!(shown.typed(), None, "{name}");
            assert_eq!(shown.closes(), [], "{name}");
        }
    }
}

#[gpui::test]
fn close_anyway_sends_one_forced_close_of_what_was_asked_about(cx: &mut TestAppContext) {
    let ways: [Way; 2] = [
        ("keys", |shown| {
            shown.press("down", false);
            shown.press("enter", false);
            shown.press("enter", true);
        }),
        ("a double click", |shown| {
            shown.click_at(CLOSE_ANYWAY, 1);
            shown.click_at(CLOSE_ANYWAY, 2);
        }),
    ];
    for (is_tab, method, target) in [
        (false, "pane.close", pane_target(1, 1)),
        (true, "tab.close", target_of(1)),
    ] {
        for (name, way) in ways {
            let mut shown = asked(is_tab, cx);
            way(&mut shown);
            assert_eq!(shown.typed(), None, "{name}");
            let expected = close_of(method, target.clone(), true);
            assert_eq!(shown.closes(), [expected], "{name}");
        }
    }
}

/// Cmd-W, Cmd-P, and only then the refusal: Down and Return are for the list.
#[gpui::test]
fn a_refusal_that_comes_while_the_palette_is_open_asks_nothing(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-w", false);
    shown.press("cmd-p", false);
    shown.answer("pane.close", running());
    let server = &mut shown.server;
    shown.window.update(shown.cx, |window, _| {
        read_palette(&mut window.phase, server);
    });
    shown.later();
    assert_eq!(shown.question(), None);
    // Pane 5 is first, and then pane 2.
    shown.press("down", false);
    shown.press("enter", false);
    let (sent, ..) = done_in(&mut shown);
    assert_eq!(sent, [call_on("pane.focus", 2)]);
    assert_eq!(shown.question(), None, "nor later");

    // Opened between the refusal and the reading.
    let mut shown = Shown::new(cx);
    shown.press("cmd-w", false);
    shown.answer("pane.close", running());
    shown.press("cmd-shift-p", false);
    shown.read(&[shell(1, Some("make"))]);
    assert_eq!(shown.typed().as_deref(), Some(">"));
    shown.press("escape", false);
    assert_eq!(shown.question(), None);
    assert_eq!(shown.closes(), []);
}

/// Cmd-W, Cmd-F, and only then the refusal, or between it and the reading: only an open palette
/// keeps the question away (R37). What was being typed into the field answers nothing.
#[gpui::test]
fn a_refusal_that_comes_while_find_is_open_closes_it_and_asks(cx: &mut TestAppContext) {
    for is_found_late in [false, true] {
        let mut shown = Shown::new(cx);
        shown.press("cmd-w", false);
        if is_found_late {
            shown.answer("pane.close", running());
        }
        shown.press("cmd-f", false);
        shown.press("a", false);
        if !is_found_late {
            shown.answer("pane.close", running());
        }
        shown.read(&[shell(1, Some("make"))]);
        let question = shown.question().expect("it asks");
        assert!(question.starts_with("Close pane: "), "{question}");
        assert!(shown.with(|window, _, _| window.phase.find().is_none()));
        shown.press("b", false);
        assert_eq!(shown.question(), Some(question));
        shown.later();
        shown.press("enter", false);
        assert_eq!(shown.question(), None, "Return keeps it running");
        assert_eq!(shown.closes(), []);
    }
}

/// The Return that ran "Pane: Close" is still down as the question comes.
#[gpui::test]
fn a_return_held_through_the_refusal_leaves_the_question_open(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-shift-p", false);
    shown.commit("pane: close");
    shown.press("enter", false);
    assert_eq!(shown.typed(), None);
    shown.press("enter", true);
    shown.refuse("pane.close", &[shell(1, Some("make"))]);
    for _ in 0..3 {
        shown.later();
        shown.press("enter", true);
        assert!(shown.question().is_some());
    }
    // Not even once the other answer is selected.
    shown.press("down", false);
    shown.press("enter", true);
    assert!(shown.question().is_some());
    assert_eq!(shown.closes(), []);
    shown.let_go("enter");
    shown.press("enter", false);
    let expected = close_of("pane.close", pane_target(1, 1), true);
    assert_eq!(shown.closes(), [expected]);
}

/// macOS repeats an arrow as if pressed anew, so it must not move to the other answer.
#[gpui::test]
fn an_arrow_held_as_the_question_comes_selects_nothing(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-w", false);
    shown.press("down", false);
    assert_eq!(shown.reached(), [(7, "\u{1b}[B".to_owned())]);
    shown
        .server
        .unanswered
        .retain(|(_, method)| method == "pane.close");
    shown.refuse("pane.close", &[shell(1, Some("make"))]);
    shown.later();
    shown.press("down", false);
    shown.press("enter", false);
    assert_eq!(shown.question(), None);
    assert_eq!(shown.closes(), []);
}

#[gpui::test]
fn a_close_after_nothing_is_running_is_not_forced_and_a_refusal_asks_again(
    cx: &mut TestAppContext,
) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-w", false);
    shown.refuse("pane.close", &[shell(1, None)]);
    shown.later();
    assert!(shown.question().is_some());
    shown.press("down", false);
    shown.press("enter", false);
    let unforced = close_of("pane.close", pane_target(1, 1), false);
    assert_eq!(shown.closes(), [unforced]);

    // Something has started since. The Return is still down, and "Keep it running" selected.
    shown.refuse("pane.close", &[shell(1, Some("b"))]);
    shown.later();
    shown.press("enter", true);
    assert!(shown.question().is_some());
    shown.let_go("enter");
    shown.press("enter", false);
    assert_eq!(shown.question(), None);
    assert_eq!(shown.closes(), [], "kept");

    // Asked once more, and confirmed this time.
    shown.press("cmd-w", false);
    shown.refuse("pane.close", &[shell(1, None)]);
    shown.later();
    shown.click_at(CLOSE_ANYWAY, 1);
    shown.refuse("pane.close", &[shell(1, Some("b"))]);
    // The rest of a double click on the first question.
    shown.click_at(CLOSE_ANYWAY, 2);
    assert!(shown.question().is_some());
    assert_eq!(shown.closes(), []);
    shown.later();
    shown.click_at(CLOSE_ANYWAY, 1);
    let forced = close_of("pane.close", pane_target(1, 1), true);
    assert_eq!(shown.closes(), [forced]);
}

#[gpui::test]
fn nothing_is_asked_about_what_has_gone(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-w", false);
    shown.refuse("pane.close", &[shell(2, Some("vim"))]);
    assert_eq!(shown.typed(), None, "the reading does not have it");
    shown.press("cmd-w", false);
    shown.answer("pane.close", running());
    shown.answer("pane.list", gone());
    assert_eq!(shown.typed(), None);
    // And any other refusal of a close is no question.
    shown.press("cmd-w", false);
    shown.answer("pane.close", gone());
    assert_eq!(shown.closes(), []);
    assert_eq!(shown.typed(), None);
    assert!(shown.with(|window, _, _| attachment_of(&mut window.phase).closes.is_empty()));
}

#[gpui::test]
fn a_reading_that_fails_still_asks_and_the_close_is_forced(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-w", false);
    shown.answer("pane.close", running());
    shown.answer("pane.list", refused());
    shown.later();
    assert!(shown.question().is_some());
    shown.press("down", false);
    shown.press("enter", false);
    let forced = close_of("pane.close", pane_target(1, 1), true);
    assert_eq!(shown.closes(), [forced]);
}

/// The question opens between the two clicks on a close button.
#[gpui::test]
fn the_second_press_of_a_double_click_answers_nothing(cx: &mut TestAppContext) {
    for y in [CLOSE_ANYWAY, KEEP, 380.0] {
        let mut shown = asked(true, cx);
        shown.click_at(y, 2);
        shown.click_at(y, 3);
        assert!(shown.question().is_some(), "{y}");
        assert_eq!(shown.closes(), [], "{y}");
        shown.click_at(CLOSE_ANYWAY, 1);
        assert_eq!(shown.closes(), [close_of("tab.close", target_of(1), true)]);
    }
}

/// Pressed before it was drawn, or so soon after that it cannot have been in answer to it.
#[gpui::test]
fn what_was_already_on_its_way_answers_nothing(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-w", false);
    shown.refuse("pane.close", &[shell(1, Some("make"))]);
    for key in ["down", "enter", "escape", "cmd-p", "backspace"] {
        shown.press(key, false);
        assert!(shown.question().is_some(), "{key}");
    }
    shown.click_at(CLOSE_ANYWAY, 1);
    shown.click(20.0, 300.0, 1);
    assert!(shown.question().is_some());

    // An arrow that went down then, and is held on.
    shown.press("down", false);
    shown.later();
    shown.press("down", false);
    shown.press("enter", false);
    assert_eq!(shown.question(), None);
    assert_eq!(shown.closes(), []);

    // A press then, let go of when the question has long been there.
    shown.press("cmd-w", false);
    shown.refuse("pane.close", &[shell(1, Some("make"))]);
    let width = shown.cx.update(|window, _| window.viewport_size().width);
    let position = point(width / 2.0, px(CLOSE_ANYWAY));
    shown.dispatch(PlatformInput::MouseDown(MouseDownEvent {
        button: MouseButton::Left,
        position,
        click_count: 1,
        ..MouseDownEvent::default()
    }));
    shown.later();
    shown.dispatch(PlatformInput::MouseUp(MouseUpEvent {
        button: MouseButton::Left,
        position,
        click_count: 1,
        ..MouseUpEvent::default()
    }));
    assert!(shown.question().is_some());
    assert_eq!(shown.closes(), []);
}

#[gpui::test]
fn the_question_goes_when_what_it_is_about_does(cx: &mut TestAppContext) {
    let tab = TabId::from_raw(1);
    let session = SessionId::from_raw(1);
    for (is_tab, other, event) in [
        (
            false,
            TreeEvent::PaneClosed { id: pane(2) },
            TreeEvent::PaneClosed { id: pane(1) },
        ),
        (
            true,
            TreeEvent::PaneClosed { id: pane(1) },
            TreeEvent::TabClosed { id: tab },
        ),
        (
            true,
            TreeEvent::TabClosed {
                id: TabId::from_raw(5),
            },
            TreeEvent::SessionClosed { id: session },
        ),
    ] {
        let mut shown = asked(is_tab, cx);
        shown.event(other);
        assert!(shown.question().is_some());
        shown.event(event.clone());
        assert_eq!(shown.typed(), None, "{event:?}");
        assert_eq!(shown.closes(), []);
    }
    // Gone before the refusal is read.
    let mut shown = Shown::new(cx);
    shown.press("cmd-w", false);
    shown.event(TreeEvent::PaneClosed { id: pane(1) });
    shown.answer("pane.close", running());
    assert!(shown.with(|window, _, _| attachment_of(&mut window.phase).closes.is_empty()));
    assert_eq!(shown.question(), None);
}

/// Neither closes anything, and what is then listed is read from the server.
#[gpui::test]
fn backspace_goes_to_the_actions_and_cmd_p_to_the_panes(cx: &mut TestAppContext) {
    for (key, typed) in [("backspace", ">"), ("cmd-shift-p", ">"), ("cmd-p", "")] {
        let mut shown = asked(false, cx);
        shown.press(key, false);
        assert_eq!(shown.question(), None);
        assert_eq!(shown.typed().as_deref(), Some(typed));
        let server = &mut shown.server;
        shown.window.update(shown.cx, |window, _| {
            read_palette(&mut window.phase, server);
        });
        shown.press("escape", false);
        assert_eq!(shown.closes(), []);
    }
}

/// "Session: End" run with Return, which is let go of. Session 1 has tab 1 (panes 1 and 2) and
/// tab 5 (pane 5).
fn asked_to_end(cx: &mut TestAppContext) -> Shown<'_> {
    let mut shown = Shown::new(cx);
    shown.run_end();
    shown.let_go("enter");
    assert_eq!(shown.question().as_deref(), Some(END_SESSION));
    assert_eq!(shown.closes(), [], "nothing is ended by asking");
    shown.later();
    shown
}

const END_SESSION: &str = "End session: session 1";

fn end_of_session(is_forced: bool) -> Sent {
    close_of("session.close", session(1).to_string(), is_forced)
}

impl Shown<'_> {
    fn run_end(&mut self) {
        self.press("cmd-shift-p", false);
        self.commit("session: end");
        self.press("enter", false);
    }

    /// The server says what is in session 1, by its two tabs. What it is asked for the list
    /// behind the question is not sent.
    fn read_session(&mut self, first: &[PaneRecord], second: &[PaneRecord]) {
        self.forget_the_lists();
        let tabs = [tab_record(1, side_by_side(), 1), other_tab()];
        let tabs = serde_json::to_value(tabs).expect("tabs serialise");
        self.answer("tab.list", Response::Ok(tabs));
        self.read(first);
        self.read(second);
        let is_over = |palette: &Palette| palette.shown().is_some();
        assert!(self.with(|window, _, _| window.phase.palette().is_some_and(is_over)));
    }

    /// Leaves unanswered whatever was asked but the last `tab.list`, which is the question's.
    pub(super) fn forget_the_lists(&mut self) {
        self.with(|window, _, _| mark(&mut window.phase));
        while !matches!(self.server.next(), Sent::Typed { .. }) {}
        let unanswered = &mut self.server.unanswered;
        let last = unanswered.iter().rposition(|(_, sent)| sent == "tab.list");
        let last = unanswered.remove(last.expect("the session's tabs are asked for"));
        unanswered.clear();
        unanswered.push(last);
    }
}

#[gpui::test]
fn ending_a_session_asks_with_nothing_running_and_every_way_of_keeping_it_sends_nothing(
    cx: &mut TestAppContext,
) {
    let ways: [Way; 5] = [
        ("Return", |shown| shown.press("enter", false)),
        ("Escape", |shown| shown.press("escape", false)),
        ("a click outside", |shown| shown.click(20.0, 300.0, 1)),
        ("a click on it", |shown| shown.click_at(KEEP, 1)),
        ("Backspace, then Escape", |shown| {
            shown.press("backspace", false);
            assert_eq!(shown.question(), None);
            assert_eq!(shown.typed().as_deref(), Some(">"));
            shown.press("escape", false);
        }),
    ];
    for is_read in [false, true] {
        for (name, way) in ways {
            let mut shown = asked_to_end(cx);
            if is_read {
                shown.read_session(&[shell(1, None), shell(2, None)], &[shell(5, None)]);
            }
            assert!(shown.question().is_some(), "{name}");
            way(&mut shown);
            assert_eq!(shown.typed(), None, "{name}");
            assert_eq!(shown.closes(), [], "{name}");
        }
    }
}

/// The question is in the place of the list at once, under the same Return and the same click.
#[gpui::test]
fn what_chose_the_end_of_a_session_does_not_answer_it(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.run_end();
    for _ in 0..3 {
        shown.press("enter", true);
        assert!(shown.question().is_some());
        shown.later();
    }
    // Not even once the other answer is selected.
    shown.press("down", false);
    shown.press("enter", true);
    assert!(shown.question().is_some());
    assert_eq!(shown.closes(), []);

    // By a double click, wherever its second press lands.
    let mut shown = Shown::new(cx);
    shown.press("cmd-shift-p", false);
    shown.commit("session: end");
    shown.click_at(KEEP, 1);
    assert_eq!(shown.question().as_deref(), Some(END_SESSION));
    shown.later();
    for y in [KEEP, CLOSE_ANYWAY] {
        shown.click_at(y, 2);
        assert!(shown.question().is_some());
    }
    assert_eq!(shown.closes(), []);
}

/// Before the reading is in, or once part of it has failed, the question says that programs may
/// be running.
#[gpui::test]
fn ending_a_session_that_may_have_programs_running_is_forced_once(cx: &mut TestAppContext) {
    let ways: [Way; 4] = [
        ("before the reading", |_| {}),
        ("a tab short", |shown| {
            shown.forget_the_lists();
            let tabs = [tab_record(1, side_by_side(), 1), other_tab()];
            let tabs = serde_json::to_value(tabs).expect("tabs serialise");
            shown.answer("tab.list", Response::Ok(tabs));
            shown.read(&[shell(1, None), shell(2, None)]);
        }),
        ("it failed", |shown| {
            shown.forget_the_lists();
            shown.answer("tab.list", refused());
        }),
        ("one is", |shown| {
            shown.read_session(&[shell(1, None)], &[shell(5, Some("vim"))]);
        }),
    ];
    for (name, way) in ways {
        let mut shown = asked_to_end(cx);
        way(&mut shown);
        shown.press("down", false);
        shown.press("enter", false);
        shown.press("enter", true);
        assert_eq!(shown.typed(), None, "{name}");
        assert_eq!(shown.closes(), [end_of_session(true)], "{name}");
    }
}

#[gpui::test]
fn ending_a_session_after_nothing_is_running_is_not_forced_and_a_refusal_asks_again(
    cx: &mut TestAppContext,
) {
    let mut shown = asked_to_end(cx);
    shown.read_session(&[shell(1, None), shell(2, None)], &[shell(5, None)]);
    shown.press("down", false);
    shown.press("enter", false);
    assert_eq!(shown.closes(), [end_of_session(false)]);

    // Something has started since. The Return is still down, and "Keep the session" selected.
    shown.answer("session.close", running());
    assert_eq!(shown.question().as_deref(), Some(END_SESSION));
    shown.later();
    shown.press("enter", true);
    shown.read_session(&[shell(1, Some("b")), shell(2, None)], &[shell(5, None)]);
    shown.press("enter", true);
    assert!(shown.question().is_some());
    assert_eq!(shown.closes(), [], "still running until that is confirmed");
    shown.let_go("enter");
    shown.press("down", false);
    shown.press("enter", false);
    assert_eq!(shown.closes(), [end_of_session(true)]);
    // That one is not waited on: whatever it answers asks nothing.
    shown.answer("session.close", running());
    assert_eq!(shown.typed(), None);
}

/// A list opened after the close was sent keeps its keys.
#[gpui::test]
fn a_refused_end_asks_nothing_while_the_palette_is_open(cx: &mut TestAppContext) {
    let mut shown = asked_to_end(cx);
    shown.read_session(&[shell(1, None), shell(2, None)], &[shell(5, None)]);
    shown.press("down", false);
    shown.press("enter", false);
    shown.press("cmd-shift-p", false);
    shown.answer("session.close", running());
    assert_eq!(shown.question(), None);
    assert_eq!(shown.typed().as_deref(), Some(">"));
    shown.press("escape", false);
    assert_eq!(shown.question(), None, "nor later");
    assert_eq!(shown.closes(), []);
}

#[gpui::test]
fn the_end_of_a_session_is_asked_only_of_the_one_open(cx: &mut TestAppContext) {
    // Another is on its way.
    let mut shown = Shown::new(cx);
    shown.with(|window, _, _| window.phase.show_session(session(2)));
    shown.run_end();
    assert_eq!(shown.typed(), None);
    assert_eq!(shown.closes(), []);
    // None is open.
    let mut shown = Shown::of(first_session_ended(&[session_record(2, 2)]), cx);
    shown.run_end();
    assert_eq!(shown.typed(), None);
    // It ends by itself while it is asked about.
    let mut shown = asked_to_end(cx);
    shown.event(TreeEvent::SessionClosed { id: session(2) });
    assert!(shown.question().is_some());
    shown.event(TreeEvent::SessionClosed { id: session(1) });
    assert_eq!(shown.typed(), None);
    assert_eq!(shown.closes(), []);
}
