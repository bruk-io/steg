//! Double-click and triple-click over lines that wrap into rows the window does not hold
//! (`copy-a-wrapped-line-as-one-line` R4 to R6), with a server that answers only when told to.

use gpui::{Modifiers, MouseMoveEvent, MouseUpEvent};
use steg_sdk::{CellStyle, Row, Run, Screen, Underline, Wide};

use super::*;

const PATH: &str = "/usr/local/share/doc/steg/a-very-long-name.txt";
const LINE: &str = "see /usr/local/share/doc/steg/a-very-long-name.txt and more";

fn row(text: &str) -> Row {
    vec![Run {
        text: text.to_owned(),
        style: CellStyle {
            fg: None,
            bg: None,
            bold: false,
            italic: false,
            faint: false,
            blink: false,
            inverse: false,
            invisible: false,
            strikethrough: false,
            overline: false,
            underline: Underline::None,
            underline_colour: None,
            wide: Wide::Narrow,
            link: false,
            fg_ansi: None,
            bg_ansi: None,
            underline_ansi: None,
        },
    }]
}

/// Rows 100 to 104: the end of a line begun two rows up, a line of its own, and a short word
/// on a row that wraps.
fn wrapped_screen() -> Screen {
    let rows = ["g-name.txt and more", "other words", "abc", "def", "last"];
    let mut screen = screen(100, rows.map(row).to_vec(), None);
    screen.wraps = vec![(2, 20)];
    screen
}

fn history() -> Page {
    let id = |offset| RowId { epoch: 0, offset };
    let rows = [
        (97, "before"),
        (98, "see /usr/local/share"),
        (99, "/doc/steg/a-very-lon"),
    ];
    Page {
        wraps: vec![(id(98), 20), (id(99), 20)],
        rows: rows.map(|(offset, text)| (id(offset), row(text))).to_vec(),
    }
}

fn shown() -> (Phase, FakeServer) {
    let (mut phase, server) = attached(Layout::Pane(pane(1)), 1);
    paint(&mut phase, 1);
    update(&mut phase, wrapped_screen());
    (phase, server)
}

fn update(phase: &mut Phase, screen: Screen) {
    assert!(phase.handle_update(7, ScreenUpdate::Full { screen, seq: 1 }));
}

/// The middle of a cell of the pane.
fn at(phase: &mut Phase, column: u16, row: u16) -> gpui::Point<gpui::Pixels> {
    let state = &attachment_of(phase).panes[&pane(1)];
    let bounds = state.last_bounds.get().expect("painted");
    point(
        bounds.origin.x + state.metrics.cell_width * (f32::from(column) + 0.5),
        bounds.origin.y + state.metrics.line_height * (f32::from(row) + 0.5),
    )
}

fn click(phase: &mut Phase, column: u16, row: u16, clicks: usize) {
    let position = at(phase, column, row);
    phase.press(&MouseDownEvent {
        button: MouseButton::Left,
        position,
        click_count: clicks,
        ..MouseDownEvent::default()
    });
}

fn drag_to(phase: &mut Phase, column: u16, row: u16) {
    let position = at(phase, column, row);
    phase.move_pointer(&MouseMoveEvent {
        position,
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::default(),
    });
}

fn release(phase: &mut Phase, column: u16, row: u16) {
    let position = at(phase, column, row);
    phase.release_pointer(&MouseUpEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::default(),
        click_count: 1,
    });
}

/// The request for rows the window sent, as its first row and how many.
fn asked(server: &mut FakeServer) -> (u64, u64) {
    let Sent::Call(method, params) = server.next() else {
        panic!("expected a request for rows");
    };
    assert_eq!(method, "pane.page");
    assert_eq!(params["target"], json!(pane_target(1, 1)));
    let number = |name: &str| params[name].as_u64().expect("a number");
    (number("offset"), number("rows"))
}

fn answer(phase: &mut Phase, server: &mut FakeServer, page: Page) {
    let page = serde_json::to_value(page).expect("a page serialises");
    server.answer(phase, "pane.page", Response::Ok(page));
}

fn is_highlighted(phase: &mut Phase) -> bool {
    let selection = attachment_of(phase).panes[&pane(1)].selection.borrow();
    selection.as_ref().is_some_and(|selection| {
        (97..105).any(|offset| selection.columns_on(RowId { epoch: 0, offset }).is_some())
    })
}

/// Neither highlighted nor, so, anything for Cmd-C to put on the clipboard.
fn assert_nothing_is_selected(phase: &mut Phase) {
    assert!(!is_highlighted(phase));
    assert_eq!(phase.text_to_copy(), None);
}

#[test]
fn a_triple_click_selects_nothing_until_the_rows_above_land_and_then_the_whole_line() {
    let (mut phase, mut server) = shown();
    click(&mut phase, 2, 0, 3);
    assert_nothing_is_selected(&mut phase);
    assert_eq!(asked(&mut server), (0, 100), "ending at the row above");
    assert_nothing_is_selected(&mut phase);
    release(&mut phase, 2, 0);
    assert_nothing_is_selected(&mut phase);
    answer(&mut phase, &mut server, history());
    assert_eq!(phase.text_to_copy().as_deref(), Some(LINE));
    assert!(is_highlighted(&mut phase));
}

#[test]
fn a_double_click_takes_an_address_over_three_rows_once_they_are_held() {
    let (mut phase, mut server) = shown();
    click(&mut phase, 2, 0, 2);
    release(&mut phase, 2, 0);
    assert_nothing_is_selected(&mut phase);
    asked(&mut server);
    answer(&mut phase, &mut server, history());
    assert_eq!(phase.text_to_copy().as_deref(), Some(PATH));
}

#[test]
fn a_word_that_ends_at_the_filled_blanks_of_a_wrapping_row_stops_there() {
    let (mut phase, _server) = shown();
    click(&mut phase, 1, 2, 2);
    assert_eq!(phase.text_to_copy().as_deref(), Some("abc"));
    click(&mut phase, 1, 2, 3);
    assert_eq!(
        phase.text_to_copy().as_deref(),
        Some("abc                 def")
    );
}

#[test]
fn a_refused_request_selects_nothing() {
    let (mut phase, mut server) = shown();
    click(&mut phase, 2, 0, 3);
    asked(&mut server);
    server.answer(&mut phase, "pane.page", refused());
    release(&mut phase, 2, 0);
    assert_nothing_is_selected(&mut phase);
    update(&mut phase, wrapped_screen());
    assert_nothing_is_selected(&mut phase);
}

#[test]
fn a_reply_to_a_press_that_no_longer_stands_selects_nothing() {
    type Change = fn(&mut Phase);
    let cases: [(&str, Change); 5] = [
        ("a new left press", |phase| click(phase, 3, 4, 1)),
        ("a new epoch", |phase| {
            let mut screen = wrapped_screen();
            screen.top_row.epoch = 1;
            screen.oldest_row.epoch = 1;
            update(phase, screen);
        }),
        ("the alternate screen", |phase| {
            let mut screen = wrapped_screen();
            screen.alternate_screen = true;
            update(phase, screen);
        }),
        ("the pane going", |phase| {
            crate::window::drop_panes(attachment_of(phase), &[pane(1)]);
        }),
        ("the pressed row's text", |phase| {
            let mut screen = wrapped_screen();
            screen.rows[0] = row("something else");
            update(phase, screen);
        }),
    ];
    for (what, change) in cases {
        let (mut phase, mut server) = shown();
        click(&mut phase, 2, 0, 3);
        asked(&mut server);
        change(&mut phase);
        // The same screen again, so only what was done to the press can count.
        if attachment_of(&mut phase).panes.contains_key(&pane(1)) {
            answer(&mut phase, &mut server, history());
            let text = phase.text_to_copy();
            assert_eq!(text, None, "{what}");
            assert!(!is_highlighted(&mut phase), "{what}");
        } else {
            answer(&mut phase, &mut server, history());
            assert_eq!(phase.text_to_copy(), None, "{what}");
        }
    }
}

#[test]
fn a_word_or_line_drag_onto_rows_not_held_stays_until_they_arrive() {
    for (clicks, before, after) in [
        (
            2,
            "other",
            "/usr/local/share/doc/steg/a-very-long-name.txt and more\nother",
        ),
        (3, "other words", ""),
    ] {
        for let_go_first in [false, true] {
            let (mut phase, mut server) = shown();
            click(&mut phase, 1, 1, clicks);
            assert_eq!(phase.text_to_copy().as_deref(), Some(before));
            drag_to(&mut phase, 2, 0);
            assert_eq!(phase.text_to_copy().as_deref(), Some(before), "{clicks}");
            asked(&mut server);
            if let_go_first {
                release(&mut phase, 2, 0);
                assert_eq!(phase.text_to_copy().as_deref(), Some(before));
            }
            answer(&mut phase, &mut server, history());
            let whole = if after.is_empty() {
                format!("{LINE}\nother words")
            } else {
                after.to_owned()
            };
            assert_eq!(phase.text_to_copy(), Some(whole), "{clicks} {let_go_first}");
        }
    }
}
