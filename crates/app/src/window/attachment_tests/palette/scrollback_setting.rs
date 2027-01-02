//! The scrollback limit in the palette (`keep-more-scrollback` R7, R8). In a window that draws and
//! dispatches for real, over a server that answers only when it is told to.
//!
//! A pane that keeps 50,000 lines of history (`keep-more-scrollback` R11, R13), with a server
//! that answers only when it is told to.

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

    /// The first of what is said along the palette's foot.
    fn footer_says(&mut self) -> Option<String> {
        self.with(|window, _, _| window.phase.palette()?.footer_words().into_iter().next())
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
        assert_eq!(shown.footer_says().as_deref(), Some("needs a newer server"));
        shown.press("x", false);
        shown.assert_nothing_reached_a_pane();
        shown.press("escape", false);
        shown.let_go("escape");
        shown.press("cmd-,", false);
        assert_eq!(shown.row_says().as_deref(), Some("10,000 lines"));
    }
}

/// The first row of the live screen: everything a pane keeping 50,000 lines can hold above it.
const LIVE: u64 = 50_000;

/// Pane 1, current, showing five rows with [`LIVE`] rows of history.
fn long_history(cx: &mut TestAppContext) -> Shown<'_> {
    let (mut phase, server) = two_panes_with_history([None, None]);
    for state in attachment_of(&mut phase).panes.values_mut() {
        let screen = screen(LIVE, (LIVE..LIVE + 5).map(line).collect(), None);
        apply_update(state, ScreenUpdate::Full { screen, seq: 2 });
    }
    let shown = Shown::of((phase, server), cx);
    shown.cx.update(|window, _| window.activate_window());
    shown.cx.run_until_parked();
    shown
}

/// The first row and the count of the next page the window asks for.
fn page_asked(shown: &mut Shown) -> (u64, u64) {
    loop {
        if let Sent::Call(method, params) = shown.server.next()
            && method == "pane.page"
        {
            let first = params["offset"].as_u64().expect("a row");
            return (first, params["rows"].as_u64().expect("a count"));
        }
    }
}

fn answer(shown: &mut Shown, (first, count): (u64, u64)) {
    let id = |offset| RowId { epoch: 0, offset };
    let page = Page {
        wraps: Vec::new(),
        rows: (first..first + count)
            .map(|row| (id(row), line(row)))
            .collect(),
    };
    let page = serde_json::to_value(page).expect("a page serialises");
    let event = shown.server.answered("pane.page", Response::Ok(page));
    shown.with(|window, _, cx| {
        window.handle_client_event(event, cx);
    });
    shown.cx.run_until_parked();
}

fn top(shown: &mut Shown) -> u64 {
    shown.with(|window, _, _| drawn_top(&mut window.phase, 1))
}

/// Cmd-Home, with the rows it asks for answered.
fn go_to_the_oldest_row(shown: &mut Shown) {
    shown.press("cmd-home", false);
    let asked = page_asked(shown);
    assert_eq!(asked.0, 0);
    answer(shown, asked);
}

#[gpui::test]
fn the_view_scrolls_to_the_oldest_of_fifty_thousand_rows(cx: &mut TestAppContext) {
    let mut shown = long_history(cx);
    go_to_the_oldest_row(&mut shown);
    assert_eq!(top(&mut shown), 0);
}

#[gpui::test]
fn a_selection_including_the_oldest_row_copies_its_text(cx: &mut TestAppContext) {
    let mut shown = long_history(cx);
    go_to_the_oldest_row(&mut shown);
    let y = shown.with(|window, _, _| {
        let state = &attachment_of(&mut window.phase).panes[&pane(1)];
        let bounds = state.last_bounds.get().expect("it has been drawn");
        (bounds.origin.y + state.metrics.line_height * 0.5).as_f32()
    });
    // A triple click takes the whole of the row under it, which is the first.
    shown.dispatch(PlatformInput::MouseDown(MouseDownEvent {
        click_count: 3,
        ..left_press(OVER_PANE_1, y)
    }));
    shown.dispatch(PlatformInput::MouseUp(MouseUpEvent {
        button: MouseButton::Left,
        position: point(px(OVER_PANE_1), px(y)),
        click_count: 3,
        ..MouseUpEvent::default()
    }));
    let copied = shown.with(|window, _, _| window.phase.text_to_copy());
    assert_eq!(copied.as_deref(), Some("row 0 end"));
}

#[gpui::test]
fn a_key_is_taken_while_a_page_is_not_yet_answered(cx: &mut TestAppContext) {
    let mut shown = long_history(cx);
    shown.press("cmd-home", false);
    let asked = page_asked(&mut shown);
    assert_eq!(top(&mut shown), LIVE, "drawn as it was while it waits");

    shown.press("a", false);
    assert_eq!(shown.reached(), [(7, "a".to_owned())]);

    // The key returned the view to the live screen, and the late rows do not take it back.
    answer(&mut shown, asked);
    assert_eq!(top(&mut shown), LIVE);
}
