//! The scrollback limit in the palette (`keep-more-scrollback` R7, R8). In a window that draws and
//! dispatches for real, over a server that answers only when it is told to.

use super::*;

/// The middle of the second row, from the top of the window.
const SECOND_ROW: f32 = 232.0;

/// A way to choose the second row.
type Way = (&'static str, fn(&mut Shown<'_>));

fn set_to(value: &str) -> Map<String, Value> {
    Map::from_iter([
        ("target".to_owned(), json!("scrollback-lines")),
        ("value".to_owned(), json!(value)),
    ])
}

fn step(rows: usize) -> Option<(String, usize)> {
    Some(("Settings: Scrollback".to_owned(), rows))
}

impl Shown<'_> {
    fn lines_are(&mut self, value: &str) {
        self.event(TreeEvent::SettingChanged {
            name: "scrollback-lines".to_owned(),
            value: value.to_owned(),
        });
    }

    /// What the scrollback's row says at its far end.
    fn row_says(&mut self) -> Option<String> {
        self.with(|window, _, _| Some(window.phase.palette()?.scrollback_words()))
    }

    /// Opens the palette at the scrollback's step, by way of its row.
    fn open_scrollback(&mut self) {
        self.press("cmd-shift-p", false);
        self.commit("Settings: Scrollback");
        self.press("enter", false);
        self.let_go("enter");
    }

    fn scrollback_step(&mut self) -> Option<(String, usize)> {
        self.with(|window, _, _| window.phase.palette()?.shown())
    }

    fn scrollback_is_closed(&mut self) -> bool {
        self.with(|window, _, _| !is_open(&window.phase))
    }

    /// Every `setting.set` sent and not read yet. Nothing may have been typed into a pane.
    fn lines_sent(&mut self) -> Vec<Map<String, Value>> {
        self.with(|window, _, _| mark(&mut window.phase));
        let mut sent = Vec::new();
        loop {
            match self.server.next() {
                Sent::Typed { bytes, .. } if bytes == b"mark" => return sent,
                Sent::Call(method, params) if method == "setting.set" => sent.push(params),
                Sent::Call(..) => {}
                typed @ Sent::Typed { .. } => panic!("{typed:?} reached a pane"),
            }
        }
    }

    fn answer_lines(&mut self, response: Response) {
        let event = self.server.answered("setting.set", response);
        self.with(|window, _, cx| {
            window.handle_client_event(event, cx);
        });
    }
}

#[gpui::test]
fn the_row_says_the_value_in_force_and_follows_a_change_from_another_client(
    cx: &mut TestAppContext,
) {
    let mut shown = Shown::new(cx);
    shown.lines_are("10000");
    // At Cmd-comma, and under ">settings" typed by hand.
    shown.press("cmd-,", false);
    assert_eq!(shown.typed().as_deref(), Some(">settings"));
    assert_eq!(shown.row_says().as_deref(), Some("10,000 lines"));
    shown.lines_are("500");
    assert_eq!(shown.row_says().as_deref(), Some("500 lines"));
    shown.press("escape", false);
    shown.let_go("escape");
    shown.press("cmd-shift-p", false);
    shown.commit("settings: scrollback");
    assert_eq!(shown.typed().as_deref(), Some(">settings: scrollback"));
    assert_eq!(shown.row_says().as_deref(), Some("500 lines"));
    shown.press("enter", false);
    assert_eq!(shown.scrollback_step(), step(5));
    // The step follows too: 25,000 is one of the four, so its own row goes.
    shown.lines_are("25000");
    assert_eq!(shown.scrollback_step(), step(4));
}

#[gpui::test]
fn the_row_is_there_and_works_with_no_session_open(cx: &mut TestAppContext) {
    let mut shown = Shown::of(first_session_ended(&[session_record(2, 2)]), cx);
    shown.lines_are("10000");
    shown.open_scrollback();
    assert_eq!(shown.scrollback_step(), step(4));
    shown.press("enter", false);
    while shown.server.next() != Sent::Call("setting.set".to_owned(), set_to("1000")) {}
    shown.answer_lines(done());
    assert!(shown.scrollback_is_closed());
}

#[gpui::test]
fn a_length_chosen_by_key_or_by_click_is_sent_once_and_closes(cx: &mut TestAppContext) {
    let ways: [Way; 2] = [
        ("arrows", |shown| {
            shown.press("down", false);
            shown.press("enter", false);
        }),
        ("a click", |shown| shown.click_at(SECOND_ROW, 1)),
    ];
    for (name, way) in ways {
        let mut shown = Shown::new(cx);
        shown.lines_are("25000");
        shown.open_scrollback();
        way(&mut shown);
        shown.press("enter", false);
        assert_eq!(shown.scrollback_step(), None, "{name}: it waits");
        assert_eq!(shown.lines_sent(), [set_to("10000")], "{name}");
        shown.answer_lines(done());
        assert!(shown.scrollback_is_closed(), "{name}");
        // No event came with the answer, which is taken for one.
        shown.press("cmd-,", false);
        assert_eq!(shown.row_says().as_deref(), Some("10,000 lines"), "{name}");
    }
}

#[gpui::test]
fn a_typed_number_is_sent_in_plain_digits(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.open_scrollback();
    shown.commit("0500");
    assert_eq!(
        shown.scrollback_step(),
        Some(("Settings: Scrollback 0500".to_owned(), 1))
    );
    shown.press("enter", false);
    assert_eq!(shown.lines_sent(), [set_to("500")]);
}

#[gpui::test]
fn a_refused_length_stays_and_says_so_and_sends_nothing_to_a_pane(cx: &mut TestAppContext) {
    for refusal in [refused, gone] {
        let mut shown = Shown::new(cx);
        shown.lines_are("10000");
        shown.open_scrollback();
        shown.press("enter", false);
        assert_eq!(shown.lines_sent(), [set_to("1000")]);
        shown.answer_lines(refusal());
        assert_eq!(shown.scrollback_step(), step(4));
        shown.press("x", false);
        shown.assert_nothing_reached_a_pane();
        shown.press("escape", false);
        shown.let_go("escape");
        shown.press("cmd-,", false);
        assert_eq!(shown.row_says().as_deref(), Some("10,000 lines"));
    }
}
