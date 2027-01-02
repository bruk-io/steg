//! A pane that keeps 50,000 lines of history (`keep-more-scrollback` R11, R13), with a server
//! that answers only when it is told to.

use super::*;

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
