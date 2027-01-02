//! Selecting text with the mouse where it used not to be possible: in a pane whose program has
//! ended, and past the edge of what is drawn. It is with the palette's tests for their window,
//! which draws and dispatches for real.

use steg_sdk::Row;

use super::*;

/// Longer than the window waits between two scrolls of a held drag.
const A_WHILE: Duration = Duration::from_millis(60);

/// Pane 1, current, showing rows 100 to 104 with 100 rows of history, and pane 2 the same.
struct Drag<'a> {
    shown: Shown<'a>,
}

impl<'a> Drag<'a> {
    fn new(modes: [Option<MouseMode>; 2], cx: &'a mut TestAppContext) -> Self {
        let mut drag = Self {
            shown: Shown::of(two_panes_with_history(modes), cx),
        };
        // A window that is not active lets go of whatever is held in it.
        drag.shown.cx.update(|window, _| window.activate_window());
        drag.redraw();
        drag
    }

    fn phase<R>(&mut self, act: impl FnOnce(&mut Phase, &mut FakeServer) -> R) -> R {
        let server = &mut self.shown.server;
        let done = self.shown.window.update(self.shown.cx, |window, cx| {
            cx.notify();
            act(&mut window.phase, server)
        });
        self.shown.cx.run_until_parked();
        done
    }

    fn redraw(&mut self) {
        self.phase(|_, _| ());
    }

    fn end(&mut self, id: u64) {
        self.phase(|phase, _| {
            let stream = attachment_of(phase).panes[&pane(id)].stream;
            phase.handle_ended(stream, EndReason::ProgramExited { exit_code: 1 });
        });
    }

    fn update(&mut self, top: u64, rows: Vec<Row>) {
        self.phase(|phase, _| {
            let state = attachment_of(phase).panes.get_mut(&pane(1));
            let screen = screen(top, rows, None);
            let update = ScreenUpdate::Full { screen, seq: 1 };
            apply_update(state.expect("the pane"), update);
        });
    }

    /// The middle of a cell of a pane, as it is drawn now.
    fn cell(&mut self, id: u64, column: u16, row: u16) -> (f32, f32) {
        self.phase(|phase, _| {
            let state = &attachment_of(phase).panes[&pane(id)];
            let bounds = state.last_bounds.get().expect("it has been drawn");
            let x = bounds.origin.x + state.metrics.cell_width * (f32::from(column) + 0.5);
            let y = bounds.origin.y + state.metrics.line_height * (f32::from(row) + 0.5);
            (x.as_f32(), y.as_f32())
        })
    }

    /// The top and the bottom of pane 1 under its caption, and the height of a line.
    fn edges(&mut self) -> (f32, f32, f32) {
        self.phase(|phase, _| {
            let attachment = attachment_of(phase);
            let rects =
                crate::layout::pane_rectangles(&attachment.layout, attachment.content.get());
            let (_, rect) = rects[0];
            let area = caption::below_caption(rect);
            let line = attachment.panes[&pane(1)].metrics.line_height;
            (area.top().as_f32(), area.bottom().as_f32(), line.as_f32())
        })
    }

    fn press(&mut self, (x, y): (f32, f32), click_count: usize) {
        self.shown
            .dispatch(PlatformInput::MouseDown(MouseDownEvent {
                click_count,
                ..left_press(x, y)
            }));
    }

    fn drag(&mut self, (x, y): (f32, f32)) {
        self.shown
            .dispatch(PlatformInput::MouseMove(gpui::MouseMoveEvent {
                position: point(px(x), px(y)),
                pressed_button: Some(MouseButton::Left),
                ..gpui::MouseMoveEvent::default()
            }));
    }

    fn release(&mut self, (x, y): (f32, f32)) {
        self.shown.dispatch(PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position: point(px(x), px(y)),
            click_count: 1,
            ..MouseUpEvent::default()
        }));
    }

    /// Lets time pass, with the server answering whatever history is asked for in it.
    fn wait(&mut self, times: usize) {
        for _ in 0..times {
            self.shown.cx.executor().advance_clock(A_WHILE);
            self.shown.cx.run_until_parked();
            self.answer_pages();
        }
    }

    /// Answers each request for history with just the rows it asks for. Returns what was typed.
    fn answer_pages(&mut self) -> Vec<Vec<u8>> {
        self.phase(|phase, server| {
            let mut typed = Vec::new();
            loop {
                attachment_of(phase).writer.send_input(8, b"mark".to_vec());
                let before = typed.len();
                let mut pages = 0;
                loop {
                    match server.next() {
                        Sent::Typed { bytes, .. } if bytes == b"mark" => break,
                        Sent::Typed { bytes, .. } => typed.push(bytes),
                        Sent::Call(method, params) if method == "pane.page" => {
                            pages += 1;
                            let first = params["offset"].as_u64().expect("a row");
                            let count = params["rows"].as_u64().expect("a count");
                            let id = |offset| RowId { epoch: 0, offset };
                            let rows = (first..first + count).map(|row| (id(row), line(row)));
                            let page = Page {
                                wraps: Vec::new(),
                                rows: rows.collect(),
                            };
                            let page = serde_json::to_value(page).expect("a page serialises");
                            server.answer(phase, "pane.page", Response::Ok(page));
                        }
                        Sent::Call(..) => {}
                    }
                }
                if pages == 0 && typed.len() == before {
                    return typed;
                }
            }
        })
    }

    fn top(&mut self) -> u64 {
        self.phase(|phase, _| drawn_top(phase, 1))
    }

    /// What Cmd-C puts on the clipboard, which is a value in memory here.
    fn copied(&mut self) -> Option<String> {
        self.shown.with(|_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
        });
        self.shown.press("cmd-c", false);
        let copied = self
            .shown
            .with(|_, _, cx| cx.read_from_clipboard().and_then(|item| item.text()));
        copied.filter(|text| !text.is_empty())
    }
}

/// Rows `first` to `last` whole, as they are copied.
fn lines(first: u64, last: u64) -> String {
    let lines: Vec<String> = (first..=last).map(|row| format!("row {row} end")).collect();
    lines.join("\n")
}

// --- Wrapped lines ------------------------------------------------------------------------------

#[gpui::test]
fn a_drag_across_rows_the_server_says_wrap_is_copied_as_one_line(cx: &mut TestAppContext) {
    let mut drag = Drag::new([None, None], cx);
    // Rows 100 and 101 wrap, in a screen 20 wide; the delta carries no row.
    drag.phase(|phase, _| {
        let state = attachment_of(phase).panes.get_mut(&pane(1));
        let screen = screen(100, (100..105).map(line).collect(), None);
        let update = ScreenUpdate::Delta {
            rows: Vec::new(),
            wraps: vec![(0, 20), (1, 20)],
            cursor: screen.cursor,
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys: false,
            disambiguate_keys: false,
            alternate_screen: false,
            top_row: screen.top_row,
            oldest_row: screen.oldest_row,
            seq: 2,
        };
        apply_update(state.expect("the pane"), update);
    });
    let (from, to) = (drag.cell(1, 0, 0), drag.cell(1, 19, 3));
    drag.press(from, 1);
    drag.drag(to);
    drag.release(to);
    assert_eq!(
        drag.copied().as_deref(),
        Some("row 100 end         row 101 end         row 102 end\nrow 103 end")
    );
}

#[gpui::test]
fn what_else_writes_the_clipboard_leaves_the_selection_and_is_pasted(cx: &mut TestAppContext) {
    let mut drag = Drag::new([None, None], cx);
    let (from, to) = (drag.cell(1, 4, 1), drag.cell(1, 2, 2));
    drag.press(from, 1);
    drag.drag(to);
    drag.release(to);
    let selected = |drag: &mut Drag<'_>| {
        drag.phase(|phase, _| {
            let state = &attachment_of(phase).panes[&pane(1)];
            let selection = state.selection.borrow();
            let selection = selection.as_ref().expect("a selection");
            let columns = [101, 102].map(|offset| selection.columns_on(RowId { epoch: 0, offset }));
            (selection.text(), columns)
        })
    };
    let before = selected(&mut drag);
    assert_eq!(before.0.as_deref(), Some("101 end\nrow"));

    // A program in a pane copies, which the window writes for it.
    drag.shown.with(|window, _, cx| {
        let event = TreeEvent::PaneCopied {
            pane: pane(1),
            text: "a program's copy".to_owned(),
        };
        window.handle_client_event(ClientEvent::Tree(event), cx);
    });
    assert_eq!(selected(&mut drag), before);

    drag.shown.press("cmd-v", false);
    assert_eq!(drag.answer_pages(), vec![b"a program's copy".to_vec()]);
}

// --- A pane whose program has ended -------------------------------------------------------------

#[gpui::test]
fn text_in_an_ended_pane_is_selected_and_copied(cx: &mut TestAppContext) {
    // Its program left mouse reporting on, and can no longer be told of the mouse.
    let mut drag = Drag::new([Some(reporting(MouseTracking::Button)), None], cx);
    drag.end(1);
    let (from, to) = (drag.cell(1, 4, 1), drag.cell(1, 2, 2));
    drag.press(from, 1);
    drag.drag(to);
    drag.release(to);
    assert_eq!(drag.copied().as_deref(), Some("101 end\nrow"));
    assert_eq!(drag.answer_pages(), Vec::<Vec<u8>>::new());

    drag.press(from, 2);
    drag.release(from);
    assert_eq!(drag.copied().as_deref(), Some("101"));
    drag.press(from, 1);
    drag.release(from);
    assert_eq!(drag.copied(), None, "a plain click clears it");
}

#[gpui::test]
fn the_click_that_makes_an_ended_pane_current_selects_nothing(cx: &mut TestAppContext) {
    let mut drag = Drag::new([None, None], cx);
    drag.end(2);
    let (from, to) = (drag.cell(2, 4, 1), drag.cell(2, 2, 2));
    drag.press(from, 1);
    drag.drag(to);
    drag.release(to);
    let selects = drag.phase(|phase, _| {
        let state = &attachment_of(phase).panes[&pane(2)];
        state.selection.borrow().is_some()
    });
    assert!(!selects);
}

#[gpui::test]
fn a_drag_goes_on_when_the_program_ends_during_it(cx: &mut TestAppContext) {
    let mut drag = Drag::new([None, None], cx);
    let (from, to) = (drag.cell(1, 0, 0), drag.cell(1, 2, 1));
    drag.press(from, 1);
    drag.drag((from.0 + 16.0, from.1));
    drag.end(1);
    drag.drag(to);
    drag.release(to);
    assert_eq!(drag.copied().as_deref(), Some("row 100 end\nrow"));
}

// --- Past the edge ------------------------------------------------------------------------------

#[gpui::test]
fn a_drag_held_above_the_pane_scrolls_into_history_and_selects_it(cx: &mut TestAppContext) {
    let mut drag = Drag::new([None, None], cx);
    let from = drag.cell(1, 10, 2);
    let (top, _, line) = drag.edges();
    drag.press(from, 1);
    // Over the first column, so that whole lines are taken.
    let above = (drag.cell(1, 0, 0).0, top - 1.0);
    drag.drag(above);
    assert_eq!(drag.top(), 100, "nothing scrolls at once");
    drag.wait(6);
    let near = drag.top();
    assert!((94..100).contains(&near), "a row at a time: {near}");

    // Further out it is faster, with the pointer still.
    drag.drag((above.0, top - 3.5 * line));
    drag.wait(6);
    let far = drag.top();
    assert!(near - far > 12, "{near} to {far}");

    drag.release((above.0, top - 3.5 * line));
    let end = drag.top();
    drag.wait(6);
    assert_eq!(drag.top(), end, "it ends with the button");
    assert_eq!(drag.copied(), Some(lines(end, 102)));
}

#[gpui::test]
fn it_stops_at_the_oldest_row_and_comes_back_to_the_live_screen(cx: &mut TestAppContext) {
    let mut drag = Drag::new([None, None], cx);
    let (_, bottom, line) = drag.edges();
    let x = drag.cell(1, 10, 0).0;
    let from = drag.cell(1, 0, 0);
    drag.press(from, 1);
    drag.drag((x, -20.0 * line));
    drag.wait(60);
    assert_eq!(drag.top(), 0);
    drag.drag((x, bottom + 20.0 * line));
    drag.wait(60);
    assert_eq!(drag.top(), 100);
    drag.release((x, bottom + 20.0 * line));
    assert_eq!(drag.copied(), Some(lines(100, 104)));
}

#[gpui::test]
fn a_drag_in_an_ended_pane_scrolls_too(cx: &mut TestAppContext) {
    let mut drag = Drag::new([None, None], cx);
    drag.end(1);
    let (from, (top, ..)) = (drag.cell(1, 10, 2), drag.edges());
    let above = (drag.cell(1, 0, 0).0, top - 1.0);
    drag.press(from, 1);
    drag.drag(above);
    drag.wait(6);
    drag.release(above);
    let end = drag.top();
    assert!(end < 100);
    assert_eq!(drag.copied(), Some(lines(end, 102)));
}

/// Two rows of a full pane make room for what is said under the output, until it is scrolled.
#[gpui::test]
fn a_drag_in_a_full_ended_pane_takes_in_the_rows_hidden_there(cx: &mut TestAppContext) {
    let mut drag = Drag::new([None, None], cx);
    drag.update(100, (100..160).map(line).collect());
    drag.end(1);
    let (from, (top, ..)) = (drag.cell(1, 10, 50), drag.edges());
    let above = (drag.cell(1, 0, 0).0, top - 1.0);
    drag.press(from, 1);
    drag.drag(above);
    drag.wait(6);
    drag.release(above);
    let end = drag.top();
    assert!(end < 100);
    assert_eq!(drag.copied(), Some(lines(end, 150)));
}

/// The space around the text is still the pane, so a line can be selected from its edge.
#[gpui::test]
fn a_drag_inside_the_pane_scrolls_nothing(cx: &mut TestAppContext) {
    let mut drag = Drag::new([None, None], cx);
    let from = drag.cell(1, 0, 2);
    let (top, bottom, _) = drag.edges();
    drag.press(from, 1);
    for y in [top + 1.0, bottom - 1.0] {
        drag.drag((from.0, y));
        drag.wait(6);
        assert_eq!(drag.top(), 100);
    }
}

/// The program is told of the drag, and the view stays where it is.
#[gpui::test]
fn a_drag_the_program_gets_scrolls_nothing(cx: &mut TestAppContext) {
    let mut drag = Drag::new([Some(reporting(MouseTracking::Button)), None], cx);
    let (from, (top, ..)) = (drag.cell(1, 4, 2), drag.edges());
    drag.press(from, 1);
    drag.drag((from.0, top - 1.0));
    drag.wait(6);
    assert_eq!(drag.top(), 100);
    assert_eq!(drag.copied(), None);
}

/// Output that arrives meanwhile neither pulls the view along nor joins the selection.
#[gpui::test]
fn output_during_the_drag_leaves_it_alone(cx: &mut TestAppContext) {
    let mut drag = Drag::new([None, None], cx);
    let (from, (top, ..)) = (drag.cell(1, 10, 2), drag.edges());
    let above = (drag.cell(1, 0, 0).0, top - 1.0);
    drag.press(from, 1);
    drag.drag(above);
    drag.wait(4);
    drag.update(102, (102..107).map(line).collect());
    drag.wait(4);
    drag.release(above);
    let end = drag.top();
    assert!(end < 100);
    assert_eq!(drag.copied(), Some(lines(end, 102)));
}
