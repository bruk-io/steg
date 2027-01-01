//! The strip that stands in for the title bar: which presses ask macOS to move the window or to
//! act on a double click, in a window that draws and dispatches for real.

use gpui::MouseMoveEvent;

use super::*;
use crate::sessions::Measured;
use crate::tabs::Spot;

const MIDDLE: f32 = 20.0;

/// Where the parts of the bar are, along it.
struct Bar {
    name: f32,
    tab: f32,
    close: f32,
    new_tab: f32,
    chip: f32,
    new_session: f32,
    empty: f32,
    palette: f32,
}

fn move_to(shown: &mut Shown, x: f32, y: f32, pressed_button: Option<MouseButton>) {
    shown.dispatch(PlatformInput::MouseMove(MouseMoveEvent {
        position: point(px(x), px(y)),
        pressed_button,
        ..MouseMoveEvent::default()
    }));
}

fn press(shown: &mut Shown, x: f32, click_count: usize) {
    shown.dispatch(PlatformInput::MouseDown(MouseDownEvent {
        button: MouseButton::Left,
        position: point(px(x), px(MIDDLE)),
        click_count,
        ..MouseDownEvent::default()
    }));
}

/// Presses at `x` and drags to the middle of the window in one movement, off the strip.
fn drag(shown: &mut Shown, x: f32) {
    press(shown, x, 1);
    move_to(shown, 300.0, 300.0, Some(MouseButton::Left));
}

fn let_go(shown: &mut Shown) {
    shown.dispatch(PlatformInput::MouseUp(MouseUpEvent {
        button: MouseButton::Left,
        position: point(px(300.0), px(300.0)),
        ..MouseUpEvent::default()
    }));
}

fn asked(shown: &Shown) -> Vec<TitleBarAction> {
    shown.asked.take()
}

/// Both tabs of the first session, the second session's chip, and where they are drawn.
fn with_two_tabs(cx: &mut TestAppContext) -> (Shown<'_>, Bar) {
    let (mut phase, server) = window();
    let first = tab_record(1, side_by_side(), 1);
    attachment_of(&mut phase).tabs = vec![first, other_tab()];
    let mut shown = Shown::of((phase, server), cx);
    let bar = shown.with(|window, gpui_window, _| {
        let attachment = attachment_of(&mut window.phase);
        let measured = Measured::of(&attachment.sessions, attachment.session_id, gpui_window);
        let (_, chip) = measured.chips[0].at(false);
        let tabs = 88.0 + measured.open_width.as_f32() + 2.0;
        let new_tab = tabs + 122.0 * 2.0;
        let chips = new_tab + 30.0 + 2.0 + 6.0;
        let new_session = chips + chip.as_f32() + 6.0;
        let width = gpui_window.viewport_size().width.as_f32();
        Bar {
            name: 95.0,
            tab: tabs + 10.0,
            close: tabs + 105.0,
            new_tab: new_tab + 15.0,
            chip: chips + 5.0,
            new_session: new_session + 15.0,
            empty: new_session + 60.0,
            palette: width - 21.0,
        }
    });
    (shown, bar)
}

#[gpui::test]
fn empty_bar_moves_the_window_and_takes_a_double_click(cx: &mut TestAppContext) {
    let (mut shown, bar) = with_two_tabs(cx);
    // The lights' own room is macOS's only where the lights are.
    for x in [bar.empty, 80.0] {
        drag(&mut shown, x);
        move_to(&mut shown, 310.0, 300.0, Some(MouseButton::Left));
        assert_eq!(asked(&shown), [TitleBarAction::Move], "{x}");
        // Its mouse up is macOS's, and is never heard.
        shown.click(x, MIDDLE, 1);
        shown.click(x, MIDDLE, 2);
        assert_eq!(asked(&shown), [TitleBarAction::DoubleClick], "{x}");
        move_to(&mut shown, 300.0, MIDDLE, Some(MouseButton::Left));
        assert_eq!(asked(&shown), [], "let go of");
    }
    shown.assert_nothing_reached_a_pane();
    shown.assert_the_next_key_reaches_the_pane();
}

/// R2 of `rename-tabs-and-sessions-in-the-window`: the name is empty bar for a drag only.
#[gpui::test]
fn the_sessions_name_moves_the_window_and_is_renamed_by_a_double_click(cx: &mut TestAppContext) {
    let (mut shown, bar) = with_two_tabs(cx);
    drag(&mut shown, bar.name);
    assert_eq!(asked(&shown), [TitleBarAction::Move]);
    // The name and then empty bar, and the other way round, ask for nothing.
    for (first, second) in [(bar.name, bar.empty), (bar.empty, bar.name)] {
        press(&mut shown, first, 1);
        let_go(&mut shown);
        press(&mut shown, second, 2);
        let_go(&mut shown);
        assert_eq!(asked(&shown), [], "{first} then {second}");
        assert!(shown.with(|window, _, _| window.renaming.is_closed()));
    }
    shown.click(bar.name, MIDDLE, 1);
    press(&mut shown, bar.name, 2);
    // The field is under the pointer now, and a drag from it moves nothing.
    move_to(&mut shown, 300.0, 300.0, Some(MouseButton::Left));
    let_go(&mut shown);
    assert_eq!(asked(&shown), []);
    assert!(shown.with(|window, _, _| window.renaming.field().is_some()));
    // Nor does a drag or a double click that begins on the field.
    let field = shown.cx.debug_bounds("name-field").expect("the field");
    let x = field.center().x.as_f32();
    drag(&mut shown, x);
    let_go(&mut shown);
    shown.click(x, MIDDLE, 1);
    shown.click(x, MIDDLE, 2);
    assert_eq!(asked(&shown), []);
    shown.assert_nothing_reached_a_pane();
}

#[gpui::test]
fn a_press_on_a_control_neither_moves_the_window_nor_zooms_it(cx: &mut TestAppContext) {
    let (mut shown, bar) = with_two_tabs(cx);
    for x in [bar.tab, bar.new_tab, bar.chip, bar.new_session, bar.palette] {
        drag(&mut shown, x);
        move_to(&mut shown, bar.empty, MIDDLE, Some(MouseButton::Left));
        let_go(&mut shown);
        press(&mut shown, x, 1);
        press(&mut shown, x, 2);
        let_go(&mut shown);
        // What the first click closed or opened can leave the second on empty bar.
        press(&mut shown, bar.empty, 2);
        let_go(&mut shown);
        assert_eq!(asked(&shown), [], "{x}");
    }
}

#[gpui::test]
fn a_press_on_a_tabs_close_button_neither_moves_nor_zooms(cx: &mut TestAppContext) {
    let (mut shown, bar) = with_two_tabs(cx);
    // Drawn only once the pointer is on the tab. The press before it was on empty bar.
    shown.click(bar.empty, MIDDLE, 1);
    move_to(&mut shown, bar.close, MIDDLE, None);
    drag(&mut shown, bar.close);
    assert!(
        shown.with(|window, _, _| !window.tab_pointer.is_held(Spot::Tab(TabId::from_raw(1)))),
        "the press was on the button, which keeps it from the tab"
    );
    let_go(&mut shown);
    assert_eq!(asked(&shown), []);
    move_to(&mut shown, bar.close, MIDDLE, None);
    press(&mut shown, bar.close, 1);
    let_go(&mut shown);
    press(&mut shown, bar.empty, 2);
    assert_eq!(asked(&shown), []);
}

/// A tab's name changes while the pointer is on the bar, and then the pointer leaves it.
#[gpui::test]
fn tabs_change_width_only_once_the_pointer_has_left_the_bar(cx: &mut TestAppContext) {
    let (mut shown, bar) = with_two_tabs(cx);
    let widths = |shown: &mut Shown| {
        ["tab-1", "tab-5"].map(|tab| Some(shown.cx.debug_bounds(tab)?.size.width.as_f32()))
    };
    assert_eq!(widths(&mut shown), [Some(120.0); 2]);
    let rename = |shown: &mut Shown, name: &str| {
        shown.with(|window, _, cx| {
            attachment_of(&mut window.phase).tabs[0].label = Some(name.to_owned());
            cx.notify();
        });
    };
    move_to(&mut shown, bar.close, MIDDLE, None);
    rename(&mut shown, &"l".repeat(100));
    assert_eq!(widths(&mut shown), [Some(120.0); 2]);
    move_to(&mut shown, bar.close, 300.0, None);
    assert_eq!(widths(&mut shown), [Some(240.0); 2]);

    // Held wide too, when what made them so has gone.
    move_to(&mut shown, bar.close, MIDDLE, None);
    rename(&mut shown, "zsh");
    assert_eq!(widths(&mut shown), [Some(240.0); 2]);
    shown.dispatch(PlatformInput::MouseExited(gpui::MouseExitEvent::default()));
    assert_eq!(widths(&mut shown), [Some(120.0); 2]);
}

/// The tab goes as it does when a key closes it: the next read of the tabs is without it.
#[gpui::test]
fn a_tab_closed_while_it_is_pressed_does_not_stop_the_next_drag(cx: &mut TestAppContext) {
    let (mut shown, bar) = with_two_tabs(cx);
    press(&mut shown, bar.tab, 1);
    shown.with(|window, _, cx| {
        attachment_of(&mut window.phase).tabs.remove(0);
        cx.notify();
    });
    let is_held =
        shown.with(|window, _, _| window.tab_pointer.is_held(Spot::Tab(TabId::from_raw(1))));
    assert!(is_held, "nothing said that the button came up");
    drag(&mut shown, bar.empty);
    assert_eq!(asked(&shown), [TitleBarAction::Move]);
}

#[gpui::test]
fn a_press_that_closes_the_palette_is_not_one_on_empty_bar(cx: &mut TestAppContext) {
    let (mut shown, bar) = with_two_tabs(cx);
    shown.press("cmd-p", false);
    drag(&mut shown, bar.empty);
    let_go(&mut shown);
    assert_eq!(shown.typed(), None);
    press(&mut shown, bar.empty, 2);
    assert_eq!(asked(&shown), []);
    // Nor is it one on the session's name.
    shown.press("cmd-p", false);
    press(&mut shown, bar.name, 1);
    let_go(&mut shown);
    press(&mut shown, bar.name, 2);
    assert_eq!(asked(&shown), []);
    assert!(shown.with(|window, _, _| window.renaming.is_closed()));
}

#[gpui::test]
fn the_other_buttons_do_not_move_the_window(cx: &mut TestAppContext) {
    let (mut shown, bar) = with_two_tabs(cx);
    shown.dispatch(PlatformInput::MouseDown(MouseDownEvent {
        button: MouseButton::Right,
        position: point(px(bar.empty), px(MIDDLE)),
        click_count: 1,
        ..MouseDownEvent::default()
    }));
    move_to(&mut shown, 300.0, 300.0, Some(MouseButton::Right));
    move_to(&mut shown, 300.0, 300.0, Some(MouseButton::Left));
    assert_eq!(asked(&shown), []);
}

fn assert_moves_and_zooms(phase: Phase, cx: &mut TestAppContext) {
    let (_, server) = window();
    let mut shown = Shown::of((phase, server), cx);
    drag(&mut shown, 200.0);
    shown.click(200.0, MIDDLE, 1);
    shown.click(200.0, MIDDLE, 2);
    let both = [TitleBarAction::Move, TitleBarAction::DoubleClick];
    assert_eq!(asked(&shown), both);
    // Below the strip there is nothing to move it by.
    shown.dispatch(PlatformInput::MouseDown(left_press(200.0, 60.0)));
    move_to(&mut shown, 300.0, 300.0, Some(MouseButton::Left));
    assert_eq!(asked(&shown), []);
}

#[gpui::test]
fn the_window_can_be_moved_while_it_is_connecting(cx: &mut TestAppContext) {
    assert_moves_and_zooms(Phase::Connecting, cx);
}

#[gpui::test]
fn the_window_can_be_moved_once_it_is_disconnected(cx: &mut TestAppContext) {
    assert_moves_and_zooms(Phase::Disconnected("gone".to_owned()), cx);
}

/// Whether the bar is drawn from the window's edge: the "+" for a session is then further left,
/// and empty bar is where it is otherwise.
fn is_drawn_without_lights(shown: &mut Shown, bar: &Bar) -> bool {
    drag(shown, bar.new_session);
    let_go(shown);
    asked(shown) == [TitleBarAction::Move]
}

#[gpui::test]
fn a_full_screen_that_ends_after_the_last_change_of_size_is_drawn_again(cx: &mut TestAppContext) {
    let (mut shown, bar) = with_two_tabs(cx);
    let resize = |shown: &mut Shown, width: f32| {
        shown.cx.simulate_resize(gpui::size(px(width), px(700.0)));
        shown.cx.run_until_parked();
    };
    let toggle = |shown: &mut Shown| shown.cx.update(|window, _| window.toggle_fullscreen());
    let wait = |shown: &mut Shown, millis| {
        shown
            .cx
            .executor()
            .advance_clock(Duration::from_millis(millis));
        shown.cx.run_until_parked();
    };
    assert!(!is_drawn_without_lights(&mut shown, &bar));
    toggle(&mut shown);
    resize(&mut shown, 1200.0);
    assert!(is_drawn_without_lights(&mut shown, &bar));
    resize(&mut shown, 1000.0);
    toggle(&mut shown);
    wait(&mut shown, 150);
    let drawn = shown.with(|window, _, _| window.drawn_full_screen);
    assert!(!drawn, "drawn again with no event to say so");
    assert!(!is_drawn_without_lights(&mut shown, &bar));

    // At rest nothing is looking any more.
    for _ in 0..30 {
        wait(&mut shown, 100);
    }
    toggle(&mut shown);
    wait(&mut shown, 500);
    let drawn = shown
        .window
        .read_with(shown.cx, |window, _| window.drawn_full_screen);
    assert!(!drawn);
}

#[gpui::test]
fn the_palettes_button_keeps_its_margin_in_the_smallest_window(cx: &mut TestAppContext) {
    let (mut phase, server) = window();
    let attachment = attachment_of(&mut phase);
    attachment.sessions = (1..=6).map(|id| session_record(id, id)).collect();
    let shown = Shown::of((phase, server), cx);
    for width in [350.0, 400.0, 900.0] {
        shown.cx.simulate_resize(gpui::size(px(width), px(600.0)));
        shown.cx.run_until_parked();
        let button = shown
            .cx
            .debug_bounds("palette-button")
            .expect("it is drawn");
        assert_eq!(button.right(), px(width - 10.0));
        assert_eq!(button.size.width, px(30.0));
    }
}

#[gpui::test]
fn the_buttons_of_a_panes_caption_touch(cx: &mut TestAppContext) {
    let (phase, server) = window();
    let shown = Shown::of((phase, server), cx);
    shown.cx.simulate_resize(gpui::size(px(900.0), px(600.0)));
    shown.cx.run_until_parked();
    let names = ["split-right", "split-down", "fill-pane", "close-pane"];
    let [right, down, fill, close] =
        names.map(|name| shown.cx.debug_bounds(name).expect("it is drawn"));
    assert_eq!(right.right(), down.left());
    assert_eq!(down.right(), fill.left());
    assert_eq!(fill.right(), close.left());
    // The left of two panes: half of their gap, and the caption's own padding.
    assert_eq!(close.right(), px(900.0 / 2.0 - 3.0 - 8.0));
}

/// Whoever renamed it: the window reads its tabs again and draws what they are.
#[gpui::test]
fn a_changed_tab_is_read_again(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    assert_eq!(shown.server.unanswered, []);
    let mut now = [tab_record(1, side_by_side(), 1), other_tab()];
    now[1].label = Some("renamed".to_owned());
    shown.event(TreeEvent::TabChanged {
        id: now[1].id,
        label: now[1].label.clone(),
        position: 2,
    });
    let sessions = serde_json::to_value(both_sessions()).expect("sessions serialise");
    shown.answer("session.list", Response::Ok(sessions));
    let tabs = serde_json::to_value(&now).expect("tabs serialise");
    shown.answer("tab.list", Response::Ok(tabs));
    shown.with(|window, _, _| {
        assert_eq!(attachment_of(&mut window.phase).tabs, now);
    });
}
