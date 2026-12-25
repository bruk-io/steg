//! Choosing the open session's colour (R58): what is sent, when the palette closes, and what the
//! window does when a session changes (R57). All of it in a window that draws and dispatches for
//! real, over a server that answers only when it is told to.

use super::*;

/// A way to choose pink, and its name.
type Way = (&'static str, fn(&mut Shown<'_>));

/// The middle of the second row, from the top of the window.
const PINK: f32 = 232.0;

fn set_to(colour: &str) -> Sent {
    let params = [
        ("target".to_owned(), json!(session(1).to_string())),
        ("colour".to_owned(), json!(colour)),
    ];
    Sent::Call("session.set".to_owned(), Map::from_iter(params))
}

fn failed() -> Response {
    Response::Error(ApiError::new(ErrorCode::EngineFailed, "failed"))
}

impl Shown<'_> {
    fn run_set_colour(&mut self) {
        self.press("cmd-shift-p", false);
        self.commit("set colour");
        self.press("enter", false);
        self.let_go("enter");
    }

    /// What the input says and how many rows there are, or `None` when the palette is closed or
    /// waits for an answer.
    fn says(&mut self) -> Option<(String, usize)> {
        self.with(|window, _, _| window.phase.palette()?.shown())
    }

    fn is_open(&mut self) -> bool {
        self.with(|window, _, _| is_open(&window.phase))
    }

    /// Every colour sent and not read yet. Nothing may have been typed into a pane.
    fn colours(&mut self) -> Vec<Sent> {
        self.with(|window, _, _| mark(&mut window.phase));
        let mut colours = Vec::new();
        loop {
            match self.server.next() {
                Sent::Typed { bytes, .. } if bytes == b"mark" => return colours,
                Sent::Call(method, params) if method == "session.set" => {
                    colours.push(Sent::Call(method, params));
                }
                Sent::Call(..) => {}
                typed @ Sent::Typed { .. } => panic!("{typed:?} reached a pane"),
            }
        }
    }
}

fn at_the_step(cx: &mut TestAppContext) -> Shown<'_> {
    let mut shown = Shown::new(cx);
    shown.run_set_colour();
    assert_eq!(shown.says(), Some(("Session: Set colour".to_owned(), 5)));
    shown
}

#[gpui::test]
fn a_colour_chosen_by_key_or_by_click_is_sent_once_and_the_answer_closes_the_palette(
    cx: &mut TestAppContext,
) {
    let ways: [Way; 4] = [
        ("arrows", |shown| {
            shown.press("down", false);
            shown.press("enter", false);
        }),
        ("typing", |shown| {
            shown.press("p", false);
            shown.commit("ink");
            shown.press("enter", false);
        }),
        ("a click", |shown| shown.click_at(PINK, 1)),
        ("a double click", |shown| {
            shown.click_at(PINK, 1);
            shown.click_at(PINK, 2);
        }),
    ];
    for (name, way) in ways {
        let mut shown = at_the_step(cx);
        way(&mut shown);
        // Again before the answer, held and pressed anew, and another colour.
        shown.press("enter", true);
        shown.let_go("enter");
        shown.press("enter", false);
        shown.press("down", false);
        shown.press("enter", false);
        shown.click_at(PINK, 1);
        assert!(shown.is_open(), "{name}");
        assert_eq!(shown.colours(), [set_to("pink")], "{name}");

        shown.answer("session.set", done());
        assert!(!shown.is_open(), "{name}");
        // The Return is still down.
        shown.press("enter", true);
        shown.assert_nothing_reached_a_pane();
        shown.assert_the_next_key_reaches_the_pane();
    }
}

/// The first is what a server from before `session.set` took a colour answers.
#[gpui::test]
fn a_refusal_leaves_the_palette_open_for_another_try(cx: &mut TestAppContext) {
    for refusal in [refused(), failed()] {
        let mut shown = at_the_step(cx);
        shown.press("enter", false);
        assert_eq!(shown.says(), None, "it waits");
        assert_eq!(shown.colours(), [set_to("violet")]);
        shown.answer("session.set", refusal);
        assert_eq!(shown.says(), Some(("Session: Set colour".to_owned(), 5)));
        shown.press("g", false);
        shown.press("r", false);
        shown.press("enter", false);
        assert_eq!(shown.colours(), [set_to("green")]);
        shown.answer("session.set", done());
        assert!(!shown.is_open());
    }
}

/// An answer that comes after that is for no palette, not even one at the same step.
#[gpui::test]
fn escape_and_a_click_outside_close_it_while_it_waits(cx: &mut TestAppContext) {
    let ways: [fn(&mut Shown<'_>); 2] = [
        |shown| shown.press("escape", false),
        |shown| shown.click(20.0, 300.0, 1),
    ];
    for way in ways {
        for answer in [done, refused, gone] {
            let mut shown = at_the_step(cx);
            shown.press("enter", false);
            assert_eq!(shown.colours(), [set_to("violet")]);
            way(&mut shown);
            assert!(!shown.is_open());
            shown.let_go("escape");
            shown.run_set_colour();
            shown.answer("session.set", answer());
            assert_eq!(shown.says(), Some(("Session: Set colour".to_owned(), 5)));
            assert_eq!(shown.colours(), []);
        }
    }
}

#[gpui::test]
fn the_end_of_its_session_closes_it(cx: &mut TestAppContext) {
    for is_waiting in [false, true] {
        let mut shown = at_the_step(cx);
        if is_waiting {
            shown.press("enter", false);
        }
        shown.event(TreeEvent::SessionClosed { id: session(2) });
        assert!(shown.is_open());
        shown.event(TreeEvent::SessionClosed { id: session(1) });
        assert!(!shown.is_open());
    }
    // The server says so before the event does.
    let mut shown = at_the_step(cx);
    shown.press("enter", false);
    shown.answer("session.set", gone());
    assert!(!shown.is_open());
}

#[gpui::test]
fn with_no_session_open_or_another_on_its_way_nothing_is_asked(cx: &mut TestAppContext) {
    let mut shown = Shown::of(first_session_ended(&[session_record(2, 2)]), cx);
    shown.run_set_colour();
    assert!(!shown.is_open());
    let mut shown = Shown::new(cx);
    shown.with(|window, _, _| window.phase.show_session(session(2)));
    shown.run_set_colour();
    assert!(!shown.is_open());
    assert_eq!(shown.colours(), []);
}

#[gpui::test]
fn nothing_typed_at_the_step_reaches_a_pane(cx: &mut TestAppContext) {
    let mut shown = at_the_step(cx);
    for is_waiting in [false, true] {
        for key in ["x", "tab", "ctrl-c", "cmd-w", "cmd-t", "left"] {
            assert!(!shown.is_passed_on(key, false), "{key}");
            shown.press(key, true);
        }
        // What an input method would compose is its own, until it waits.
        assert_eq!(shown.is_passed_on("`", false), !is_waiting);
        shown.commit("x");
        for _ in 0..3 {
            shown.press("backspace", true);
        }
        shown.with(|window, _, _| window.phase.paste(Some("x")));
        if !is_waiting {
            shown.press("backspace", false);
            assert_eq!(shown.typed().as_deref(), Some(""));
            shown.press("enter", false);
        }
    }
    assert!(shown.is_open());
    assert_eq!(shown.colours(), [set_to("violet")]);
}

/// Whoever changed it: the window reads its sessions again and draws what they are.
#[gpui::test]
fn a_changed_session_is_drawn_as_it_now_is(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    assert_eq!(shown.server.unanswered, []);
    let mut now = both_sessions();
    now[0].colour = Colour::Green;
    now[1].label = Some("renamed".to_owned());
    for changed in &now {
        shown.event(TreeEvent::SessionChanged {
            id: changed.id,
            label: changed.label.clone(),
            colour: changed.colour,
            position: Some(changed.position),
        });
    }
    let sessions = serde_json::to_value(&now).expect("sessions serialise");
    let tabs = [tab_record(1, side_by_side(), 1), other_tab()];
    let tabs = serde_json::to_value(tabs).expect("tabs serialise");
    for _ in 0..2 {
        shown.answer("session.list", Response::Ok(sessions.clone()));
        shown.answer("tab.list", Response::Ok(tabs.clone()));
    }
    shown.with(|window, _, _| {
        assert_eq!(attachment_of(&mut window.phase).sessions, now);
    });
}

/// The step says which colour the session has, as the server last told of it.
#[gpui::test]
fn another_clients_change_is_seen_at_the_step(cx: &mut TestAppContext) {
    let mut shown = at_the_step(cx);
    let event = TreeEvent::SessionChanged {
        id: session(1),
        label: None,
        colour: Colour::Blue,
        position: Some(1),
    };
    let is_drawn = shown.with(|window, _, _| window.phase.handle_tree_event(&event));
    assert!(is_drawn);
    assert_eq!(shown.says(), Some(("Session: Set colour".to_owned(), 5)));
}
