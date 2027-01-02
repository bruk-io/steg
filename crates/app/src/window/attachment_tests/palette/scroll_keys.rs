//! The keys that move a pane's view through its history, with a server that answers only when it
//! is told to: where each goes, which pane it moves, and that none of it reaches a program. It is
//! with the palette's tests for their window, which draws and dispatches for real.

use super::*;
use crate::actions::{Action, ScrollAction};
use crate::window::viewport_rows;

const PAGE_UP: &str = "cmd-pageup";
const PAGE_DOWN: &str = "cmd-pagedown";
const TOP: &str = "cmd-home";
const BOTTOM: &str = "cmd-end";
const ALL: [&str; 4] = [PAGE_UP, PAGE_DOWN, TOP, BOTTOM];

/// What the window has sent since it was last read.
#[derive(Debug, Default)]
struct Heard {
    typed: Vec<(u32, String)>,
    /// The first row and the count of each page asked for.
    pages: Vec<(u64, u64)>,
}

/// The first row of each live screen, with far more history than a pane shows.
const LIVE: u64 = 1000;

/// Pane 1, current, and pane 2, each showing five rows with [`LIVE`] rows of history.
struct Keys<'a>(Shown<'a>);

impl<'a> Keys<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        let (mut phase, server) = two_panes_with_history([None, None]);
        let attachment = attachment_of(&mut phase);
        attachment.sessions = both_sessions().to_vec();
        attachment.tabs = vec![tab_record(1, side_by_side(), 1), other_tab()];
        for state in attachment.panes.values_mut() {
            let rows = (LIVE..LIVE + 5).map(line).collect();
            let screen = screen(LIVE, rows, None);
            apply_update(state, ScreenUpdate::Full { screen, seq: 2 });
        }
        let mut keys = Self(Shown::of((phase, server), cx));
        keys.0.cx.update(|window, _| window.activate_window());
        keys.phase(|_, _| ());
        keys
    }

    fn phase<R>(&mut self, act: impl FnOnce(&mut Phase, &mut FakeServer) -> R) -> R {
        let server = &mut self.0.server;
        let done = self.0.window.update(self.0.cx, |window, cx| {
            cx.notify();
            act(&mut window.phase, server)
        });
        self.0.cx.run_until_parked();
        done
    }

    fn press(&mut self, source: &'static str) {
        self.0.press(source, false);
    }

    fn hold(&mut self, source: &'static str) {
        self.0.press(source, true);
    }

    /// Reads what has been sent, and answers each page asked for when `answer` is given.
    fn hear(&mut self, answer: bool) -> Heard {
        self.phase(|phase, server| {
            let mut heard = Heard::default();
            loop {
                attachment_of(phase).writer.send_input(8, b"mark".to_vec());
                let mut pages = 0;
                loop {
                    match server.next() {
                        Sent::Typed { bytes, .. } if bytes == b"mark" => break,
                        Sent::Typed { stream, bytes } => {
                            let text = String::from_utf8(bytes).expect("text");
                            heard.typed.push((stream, text));
                        }
                        Sent::Call(method, params) if method == "pane.page" => {
                            let first = params["offset"].as_u64().expect("a row");
                            let count = params["rows"].as_u64().expect("a count");
                            heard.pages.push((first, count));
                            if answer {
                                pages += 1;
                                server.answer(phase, "pane.page", Response::Ok(page(first, count)));
                            }
                        }
                        Sent::Call(..) => {}
                    }
                }
                if pages == 0 {
                    return heard;
                }
            }
        })
    }

    /// Presses `source` and answers for the history it needs. Nothing is typed by it.
    #[track_caller]
    fn go(&mut self, source: &'static str) -> u64 {
        self.press(source);
        let heard = self.hear(true);
        assert_eq!(heard.typed, [], "{source}");
        self.top(1)
    }

    fn top(&mut self, id: u64) -> u64 {
        self.phase(|phase, _| drawn_top(phase, id))
    }

    fn page_rows(&mut self) -> u64 {
        self.phase(|phase, _| u64::from(viewport_rows(&attachment_of(phase).panes[&pane(1)])))
    }

    /// New output: the live screen now starts at `top`.
    fn output(&mut self, top: u64) {
        self.phase(|phase, _| {
            let state = attachment_of(phase).panes.get_mut(&pane(1));
            let screen = screen(top, (top..top + 5).map(line).collect(), None);
            let update = ScreenUpdate::Full { screen, seq: 3 };
            apply_update(state.expect("the pane"), update);
        });
    }

    fn alternate_screen(&mut self) {
        self.phase(|phase, _| {
            let state = attachment_of(phase).panes.get_mut(&pane(1));
            let mut screen = screen(LIVE, (LIVE..LIVE + 5).map(line).collect(), None);
            screen.alternate_screen = true;
            let update = ScreenUpdate::Full { screen, seq: 3 };
            apply_update(state.expect("the pane"), update);
        });
    }

    /// Opens the palette, types `title`, and presses Return on the one row left.
    fn choose(&mut self, title: &str) {
        self.phase(|phase, server| {
            open_with(phase, server, &format!(">{title}"));
        });
        let clock = &self.0.clock.0;
        clock.set(clock.get() + Duration::from_secs(1));
        self.press("enter");
    }
}

fn page(first: u64, count: u64) -> Value {
    let id = |offset| RowId { epoch: 0, offset };
    let rows = (first..first + count).map(|row| (id(row), line(row)));
    let page = Page {
        wraps: Vec::new(),
        rows: rows.collect(),
    };
    serde_json::to_value(page).expect("a page serialises")
}

#[gpui::test]
fn a_page_key_moves_by_the_rows_shown_and_stops_at_the_oldest(cx: &mut TestAppContext) {
    let mut keys = Keys::new(cx);
    let page = keys.page_rows();
    assert!(page > 1 && page < 300, "{page}");
    assert_eq!(keys.go(PAGE_UP), LIVE - page);
    assert_eq!(keys.go(PAGE_UP), LIVE - 2 * page);
    for _ in 0..40 {
        keys.go(PAGE_UP);
    }
    assert_eq!(keys.top(1), 0);
    assert_eq!(keys.go(PAGE_DOWN), page);
    for _ in 0..40 {
        keys.go(PAGE_DOWN);
    }
    assert_eq!(keys.top(1), LIVE);
    keys.output(LIVE + 1);
    assert_eq!(keys.top(1), LIVE + 1, "it follows the live screen again");
}

#[gpui::test]
fn home_shows_the_oldest_row_at_the_top_and_end_returns_to_live(cx: &mut TestAppContext) {
    let mut keys = Keys::new(cx);
    keys.press(TOP);
    let heard = keys.hear(false);
    assert_eq!(heard.typed, []);
    assert!(
        matches!(heard.pages[..], [(0, _)]),
        "the rows at the top are asked for, not all those between: {:?}",
        heard.pages
    );
    assert_eq!(keys.top(1), LIVE, "drawn where it was until they come");
    let (first, count) = heard.pages[0];
    keys.phase(|phase, server| {
        server.answer(phase, "pane.page", Response::Ok(page(first, count)));
    });
    assert_eq!(keys.top(1), 0);
    assert_eq!(keys.go(TOP), 0);
    keys.output(LIVE + 1);
    assert_eq!(keys.top(1), 0, "output does not move it");
    assert_eq!(keys.go(BOTTOM), LIVE + 1);
    keys.output(LIVE + 2);
    assert_eq!(keys.top(1), LIVE + 2);
}

#[gpui::test]
fn a_held_page_key_waits_for_the_rows_asked_for(cx: &mut TestAppContext) {
    let mut keys = Keys::new(cx);
    let page_rows = keys.page_rows();
    keys.press(PAGE_UP);
    keys.hold(PAGE_UP);
    keys.hold(PAGE_UP);
    keys.hear(true);
    assert_eq!(keys.top(1), LIVE - page_rows, "one page, not three");
    keys.hold(PAGE_UP);
    keys.hear(true);
    assert_eq!(keys.top(1), LIVE - 2 * page_rows);
}

#[gpui::test]
fn only_the_current_pane_moves_and_an_ended_one_does(cx: &mut TestAppContext) {
    let mut keys = Keys::new(cx);
    keys.go(TOP);
    assert_eq!(keys.top(2), LIVE);
    keys.go(BOTTOM);
    keys.phase(|phase, _| {
        let stream = attachment_of(phase).panes[&pane(1)].stream;
        phase.handle_ended(stream, EndReason::ProgramExited { exit_code: 1 });
    });
    assert_eq!(keys.go(TOP), 0);
    assert_eq!(keys.go(BOTTOM), LIVE);
}

#[gpui::test]
fn no_key_does_anything_with_the_palette_open(cx: &mut TestAppContext) {
    let mut keys = Keys::new(cx);
    keys.go(PAGE_UP);
    let before = keys.top(1);
    keys.phase(|phase, _| phase.open_palette());
    for source in ALL {
        keys.press(source);
        let heard = keys.hear(false);
        assert_eq!((heard.typed, heard.pages), (vec![], vec![]), "{source}");
        assert_eq!(keys.top(1), before, "{source}");
        assert!(keys.phase(|phase, _| phase.palette().is_some()), "{source}");
    }
}

#[gpui::test]
fn on_the_alternate_screen_nothing_moves_and_nothing_is_sent(cx: &mut TestAppContext) {
    let mut keys = Keys::new(cx);
    keys.alternate_screen();
    for source in ALL {
        keys.press(source);
        keys.hold(source);
        let heard = keys.hear(false);
        assert_eq!((heard.typed, heard.pages), (vec![], vec![]), "{source}");
        assert_eq!(keys.top(1), LIVE, "{source}");
    }
}

#[gpui::test]
fn a_key_closes_the_find_field_and_moves(cx: &mut TestAppContext) {
    let mut keys = Keys::new(cx);
    keys.phase(|phase, _| phase.open_find());
    assert_eq!(keys.go(TOP), 0);
    assert!(keys.phase(|phase, _| phase.find().is_none()));
}

#[gpui::test]
fn typing_and_paste_return_to_live_and_the_wheel_goes_on(cx: &mut TestAppContext) {
    let mut keys = Keys::new(cx);
    keys.go(TOP);
    keys.press("a");
    assert_eq!(keys.hear(true).typed, [(7, "a".to_owned())]);
    assert_eq!(keys.top(1), LIVE);

    keys.go(TOP);
    keys.phase(|phase, _| phase.paste(Some("b")));
    assert_eq!(keys.hear(true).typed, [(7, "b".to_owned())]);
    assert_eq!(keys.top(1), LIVE);

    let top = keys.go(PAGE_UP);
    keys.phase(|phase, _| {
        phase.scroll(&wheel(OVER_PANE_1, 3.0, TouchPhase::Moved));
    });
    keys.hear(true);
    assert_eq!(keys.top(1), top - 3);
}

#[gpui::test]
fn a_selection_copies_the_same_text_after_a_key_moves_the_view(cx: &mut TestAppContext) {
    let mut keys = Keys::new(cx);
    let y = keys.phase(|phase, _| {
        let state = &attachment_of(phase).panes[&pane(1)];
        let bounds = state.last_bounds.get().expect("it has been drawn");
        (bounds.origin.y + state.metrics.line_height * 1.5).as_f32()
    });
    keys.0.dispatch(PlatformInput::MouseDown(MouseDownEvent {
        click_count: 3,
        ..left_press(OVER_PANE_1, y)
    }));
    keys.0.dispatch(PlatformInput::MouseUp(MouseUpEvent {
        button: MouseButton::Left,
        position: point(px(OVER_PANE_1), px(y)),
        click_count: 3,
        ..MouseUpEvent::default()
    }));
    let copied = keys.phase(|phase, _| phase.text_to_copy());
    assert!(copied.is_some());
    for source in [PAGE_UP, TOP, PAGE_DOWN, BOTTOM] {
        keys.go(source);
        assert_eq!(keys.phase(|phase, _| phase.text_to_copy()), copied);
    }
}

#[gpui::test]
fn return_on_each_palette_row_does_what_its_key_does(cx: &mut TestAppContext) {
    let mut keys = Keys::new(cx);
    let page_rows = keys.page_rows();
    let rows = [
        ("page up", ScrollAction::PageUp, LIVE - page_rows),
        ("scroll to top", ScrollAction::Top, 0),
        ("page down", ScrollAction::PageDown, page_rows),
        ("scroll to bottom", ScrollAction::Bottom, LIVE),
    ];
    for (title, action, top) in rows {
        let listed = TABLE
            .iter()
            .find(|entry| entry.action == Action::Scroll(action));
        let listed = listed.and_then(|entry| entry.title).expect("a title");
        assert_eq!(listed.to_lowercase(), format!("pane: {title}"));
        keys.choose(title);
        keys.hear(true);
        assert!(keys.phase(|phase, _| phase.palette().is_none()), "{title}");
        assert_eq!(keys.top(1), top, "{title}");
    }
}

#[gpui::test]
fn cmd_left_and_right_are_typed_for_the_screen_the_pane_shows(cx: &mut TestAppContext) {
    let mut keys = Keys::new(cx);
    let typed = |keys: &mut Keys<'_>| {
        keys.press("cmd-left");
        keys.press("cmd-right");
        keys.hear(true).typed
    };
    let sent = |start: &str, end: &str| [(7, start.to_owned()), (7, end.to_owned())];
    assert_eq!(typed(&mut keys), sent("\x01", "\x05"));
    keys.alternate_screen();
    assert_eq!(typed(&mut keys), sent("\x1b[H", "\x1b[F"));
}

#[gpui::test]
fn cmd_left_and_right_reach_no_pane_with_the_palette_or_the_find_field_open(
    cx: &mut TestAppContext,
) {
    let mut keys = Keys::new(cx);
    for open in [Phase::open_find, Phase::open_palette] {
        keys.phase(|phase, _| open(phase));
        for source in ["cmd-left", "cmd-right"] {
            keys.press(source);
            assert_eq!(keys.hear(false).typed, [], "{source}");
        }
    }
    assert!(keys.phase(|phase, _| phase.palette().is_some()));
}

#[gpui::test]
fn cmd_backspace_is_typed_on_the_main_screen_only(cx: &mut TestAppContext) {
    let mut keys = Keys::new(cx);
    keys.press("cmd-backspace");
    assert_eq!(keys.hear(true).typed, [(7, "\x18\x7f".to_owned())]);
    keys.alternate_screen();
    keys.press("cmd-backspace");
    assert_eq!(keys.hear(true).typed, []);
}

#[gpui::test]
fn cmd_backspace_reaches_no_pane_with_the_palette_or_the_find_field_open(cx: &mut TestAppContext) {
    let mut keys = Keys::new(cx);
    for open in [Phase::open_find, Phase::open_palette] {
        keys.phase(|phase, _| open(phase));
        keys.press("cmd-backspace");
        assert_eq!(keys.hear(false).typed, []);
    }
    assert!(keys.phase(|phase, _| phase.palette().is_some()));
}
