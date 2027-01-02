//! A pane that fills the tab: it alone is drawn and reached, the others keep their streams and
//! their shares.

use super::*;
use crate::startup::{Attached, PaneAttachment};
use crate::tooltip;
use crate::window::{drawn_panes, tab_target};

/// What the server says after filling `zoomed`, or restoring: the same borders.
fn filled(zoomed: Option<u64>) -> TreeEvent {
    TreeEvent::TabLayoutChanged {
        tab: TabId::from_raw(1),
        layout: side_by_side(),
        zoomed: zoomed.map(pane),
    }
}

fn filled_tab(current: u64, zoomed: u64) -> TabRecord {
    TabRecord {
        zoomed: Some(pane(zoomed)),
        ..tab_record(1, side_by_side(), current)
    }
}

fn drawn(phase: &mut Phase) -> Vec<PaneId> {
    let rects = drawn_panes(attachment_of(phase));
    rects.into_iter().map(|(id, _)| id).collect()
}

/// The size of a grid in `rect`.
fn fits(state: &AttachedState, rect: gpui::Bounds<gpui::Pixels>) -> GridSize {
    let grid = caption::grid_bounds(rect);
    size::grid_size(
        f32::from(grid.size.width),
        f32::from(grid.size.height),
        f32::from(state.metrics.cell_width),
        f32::from(state.metrics.line_height),
    )
}

/// The declared size of panes 1 and 2.
fn declared(phase: &mut Phase) -> [GridSize; 2] {
    let panes = &attachment_of(phase).panes;
    [1, 2].map(|id| panes[&pane(id)].declared_size.get())
}

/// What each of panes 1 and 2 would declare with no fill, and what a pane alone in the tab would.
fn shares_and_whole(phase: &mut Phase) -> ([GridSize; 2], GridSize) {
    let attachment = attachment_of(phase);
    let content = attachment.content.get();
    let shares = crate::layout::pane_rectangles(&attachment.layout, content);
    let lone = crate::layout::pane_rectangles(&Layout::Pane(pane(1)), content);
    let shares = [0, 1].map(|at| fits(&attachment.panes[&shares[at].0], shares[at].1));
    (shares, fits(&attachment.panes[&pane(1)], lone[0].1))
}

/// The methods and targets called since the last look.
fn calls(phase: &mut Phase, server: &mut FakeServer) -> Vec<(String, String)> {
    mark(phase);
    server.calls_until_typed().0
}

fn report_the_mouse(phase: &mut Phase) {
    for id in [1, 2] {
        let state = attachment_of(phase).panes.get_mut(&pane(id));
        let mut screen = screen(0, vec![line(0)], None);
        screen.mouse = Some(reporting(MouseTracking::Normal));
        let update = ScreenUpdate::Full { screen, seq: 1 };
        apply_update(state.expect("a pane"), update);
    }
}

/// As painting does, for the panes that are drawn.
fn paint_drawn(phase: &mut Phase) {
    let attachment = attachment_of(phase);
    for (id, rect) in drawn_panes(attachment) {
        let bounds = caption::grid_bounds(rect);
        attachment.panes[&id].last_bounds.set(Some(bounds));
    }
}

fn hold_a_button(phase: &mut Phase, id: u64) {
    attachment_of(phase)
        .panes
        .get_mut(&pane(id))
        .expect("a pane")
        .pointer_capture
        .press(
            mouse::Button::Left,
            (10, 5),
            Some(reporting(MouseTracking::Normal)),
        );
}

/// Has another client fill pane `id`, which was not current, and reads it all.
fn fill_from_elsewhere(phase: &mut Phase, server: &mut FakeServer, id: u64) {
    phase.handle_tree_event(&filled(Some(id)));
    phase.handle_tree_event(&focused(id));
    while server.next() != list_sessions() {}
    server.list_all(phase, &[session_record(1, 1)]);
    while server.next() != list_tabs() {}
    server.list(phase, &[filled_tab(id, id)]);
}

#[gpui::test]
fn only_the_filled_pane_is_painted(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    let painted = |shown: &mut Shown, zoomed: Option<u64>| {
        shown.with(|window, _, cx| {
            window.phase.handle_tree_event(&filled(zoomed));
            for state in attachment_of(&mut window.phase).panes.values() {
                state.last_bounds.set(None);
            }
            cx.notify();
        });
        shown.with(|window, _, _| {
            let panes = &attachment_of(&mut window.phase).panes;
            [1, 2].map(|id| panes[&pane(id)].last_bounds.get().is_some())
        })
    };
    assert_eq!(painted(&mut shown, Some(1)), [true, false]);
    assert_eq!(painted(&mut shown, None), [true, true]);
}

#[test]
fn a_drag_where_the_border_was_sends_nothing() {
    let (mut phase, mut server) = two_sized_panes();
    phase.handle_tree_event(&filled(Some(1)));
    calls(&mut phase, &mut server);
    phase.press(&left_press(300.0, 200.0));
    assert!(phase.held_divider().is_none());
    assert_eq!(phase.drag_divider(point(px(350.0), px(200.0)), false), None);
    assert_eq!(calls(&mut phase, &mut server), []);
}

#[test]
fn a_fill_resizes_the_filled_pane_alone_and_a_resize_gives_hidden_panes_their_share() {
    let (mut phase, mut server) = two_sized_panes();
    let (shares, whole) = shares_and_whole(&mut phase);

    phase.handle_tree_event(&filled(Some(1)));
    assert_eq!(declared(&mut phase), [whole, shares[1]]);
    let sent = calls(&mut phase, &mut server);
    assert_eq!(sent, [call_of("pane.declare-size", pane_target(1, 1))]);

    enlarge(&mut phase);
    declare_drawn_sizes(attachment_of(&mut phase));
    let (larger, larger_whole) = shares_and_whole(&mut phase);
    assert_ne!(larger[1], shares[1]);
    assert_eq!(declared(&mut phase), [larger_whole, larger[1]]);

    phase.handle_tree_event(&filled(None));
    assert_eq!(declared(&mut phase), larger);
}

#[test]
fn a_hidden_pane_stays_attached_and_shows_what_it_printed_after_a_restore() {
    let (mut phase, mut server) = two_sized_panes();
    phase.handle_tree_event(&filled(Some(1)));
    let update = ScreenUpdate::Full {
        screen: screen(40, vec![line(40)], None),
        seq: 1,
    };
    assert!(phase.handle_update(8, update));
    phase.handle_tree_event(&filled(None));
    assert_eq!(drawn(&mut phase), [pane(1), pane(2)]);
    let state = &attachment_of(&mut phase).panes[&pane(2)];
    assert_eq!(state.model.borrow().top_row().offset, 40);
    let sent = calls(&mut phase, &mut server);
    assert!(
        sent.iter().all(|(method, _)| method != "pane.detach"),
        "{sent:?}"
    );
}

#[test]
fn keys_pastes_the_wheel_and_presses_reach_only_the_filled_pane() {
    let (mut phase, mut server) = window();
    report_the_mouse(&mut phase);
    phase.handle_tree_event(&filled(Some(1)));
    paint_drawn(&mut phase);
    phase.type_key(&key("a"));
    phase.paste(Some("b"));
    // Where pane 2 is in the split.
    phase.press(&left_press(450.0, 200.0));
    phase.scroll(&wheel(450.0, 3.0, TouchPhase::Moved));
    mark(&mut phase);
    let mut streams = Vec::new();
    loop {
        match server.next() {
            Sent::Typed { bytes, .. } if bytes == b"mark" => break,
            Sent::Typed { stream, .. } => streams.push(stream),
            Sent::Call(method, _) => assert_ne!(method, "pane.focus"),
        }
    }
    assert!(streams.len() >= 4, "{streams:?}");
    assert!(streams.iter().all(|stream| *stream == 7), "{streams:?}");
}

#[test]
fn a_fill_lets_go_of_a_button_held_in_a_pane_it_hides_and_of_a_border() {
    let (mut phase, mut server) = two_sized_panes();
    hold_a_button(&mut phase, 2);
    phase.handle_tree_event(&filled(Some(1)));
    let released = (8, "\x1b[<0;11;6m".to_owned());
    assert_eq!(reached(&mut phase, &mut server), [released]);
    assert!(phase.capturing_pane_and_writer_mut().is_none());

    let (mut phase, _server) = two_sized_panes();
    phase.press(&left_press(300.0, 200.0));
    assert!(phase.held_divider().is_some());
    phase.handle_tree_event(&filled(Some(1)));
    assert!(phase.held_divider().is_none());
}

#[test]
fn a_fill_of_another_pane_is_drawn_once_that_pane_is_current() {
    let (mut phase, mut server) = window();
    hold_a_button(&mut phase, 1);
    attachment_of(&mut phase).find = Some(crate::find::Find::new());
    phase.follow_find();

    phase.handle_tree_event(&filled(Some(2)));
    assert_eq!(drawn(&mut phase), [pane(1), pane(2)], "not current yet");
    assert!(phase.capturing_pane_and_writer_mut().is_some());
    assert!(phase.find().is_some());

    fill_from_elsewhere(&mut phase, &mut server, 2);
    assert_eq!(drawn(&mut phase), [pane(2)]);
    assert!(phase.capturing_pane_and_writer_mut().is_none());
    assert!(phase.find().is_none());
}

#[test]
fn a_focus_key_draws_the_split_at_once_and_a_refusal_the_fill_again() {
    let (mut phase, mut server) = two_sized_panes();
    let (shares, whole) = shares_and_whole(&mut phase);
    phase.handle_tree_event(&filled(Some(1)));
    assert!(phase.act(PaneAction::Focus(Direction::Right), false));
    assert_eq!(drawn(&mut phase), [pane(1), pane(2)]);
    assert_eq!(declared(&mut phase), shares);
    answer_next(&mut server, &mut phase, "pane.focus", refused());
    assert_eq!(drawn(&mut phase), [pane(1)]);
    assert_eq!(declared(&mut phase), [whole, shares[1]]);
}

#[test]
fn switching_to_a_filled_tab_draws_the_fill() {
    let fresh = TabRecord {
        zoomed: Some(pane(3)),
        ..second_tab()
    };
    let (mut phase, mut server) = switching_to(&fresh);
    server.attach_next(&mut phase, 3);
    server.attach_next(&mut phase, 4);
    assert_eq!(drawn(&mut phase), [pane(3)]);
}

#[gpui::test]
fn attaching_to_a_filled_tab_draws_the_fill(cx: &mut TestAppContext) {
    // The window's own thread reads the socket.
    cx.executor().allow_parking();
    let mut shown = Shown::new(cx);
    let (stream, _server) = std::os::unix::net::UnixStream::pair().expect("a socket pair");
    let clone = |stream: &std::os::unix::net::UnixStream| stream.try_clone().expect("a clone");
    let attached_pane = |id: u64| PaneAttachment {
        pane_id: pane(id),
        stream_id: u32::try_from(id).expect("a small id") + 6,
        snapshot: screen(0, vec![line(0)], None),
        run: None,
        pane_target: pane_target(1, id),
    };
    let attached = Attached {
        shutdown_handle: clone(&stream),
        write_handle: clone(&stream),
        stream,
        connection: steg_sdk::Connection::new(steg_sdk::WireRole::Client, steg_sdk::description()),
        tab_target: tab_target(session(1), TabId::from_raw(1)),
        sessions: both_sessions().to_vec(),
        session_id: session(1),
        tab_id: TabId::from_raw(1),
        current_pane: pane(2),
        layout: side_by_side(),
        zoomed: Some(pane(2)),
        panes: vec![attached_pane(1), attached_pane(2)],
        watching: true,
        pane_records: Vec::new(),
        theme_setting: ThemeSetting::Dark,
        bar_position: None,
        terminal_font: crate::font_setting::TerminalFont::default(),
        terminal_themes: crate::theme_colours::TerminalThemes::default(),
        cursor_animation_enabled: true,
        program_clipboard: None,
        option_key: crate::option_key::OptionKey::default(),
        scrollback_lines: None,
        pending_tree_events: Vec::new(),
    };
    shown.with(|window, gpui_window, cx| {
        window.apply_startup_result(Ok(Ok(attached)), gpui_window, cx);
    });
    shown.with(|window, _, _| {
        assert_eq!(drawn(&mut window.phase), [pane(2)]);
        let (shares, whole) = shares_and_whole(&mut window.phase);
        assert_eq!(declared(&mut window.phase), [shares[0], whole]);
        let panes = &attachment_of(&mut window.phase).panes;
        assert!(panes[&pane(1)].last_bounds.get().is_none());
        assert!(panes[&pane(2)].last_bounds.get().is_some());
    });
}

/// What every `pane.set` sent since the last look says of `zoomed`, and of which pane.
fn fills_sent(phase: &mut Phase, server: &mut FakeServer) -> Vec<(String, bool)> {
    mark(phase);
    let mut sent = Vec::new();
    loop {
        match server.next() {
            Sent::Typed { .. } => return sent,
            Sent::Call(method, params) if method == "pane.set" => {
                let target = params.get("target").and_then(Value::as_str);
                let zoomed = params.get("zoomed").and_then(Value::as_bool);
                let target = target.expect("a pane").to_owned();
                sent.push((target, zoomed.expect("whether")));
            }
            Sent::Call(..) => {}
        }
    }
}

fn click_the_button(shown: &mut Shown) {
    let middle = shown.cx.debug_bounds("fill-pane").expect("drawn").center();
    shown.click(f32::from(middle.x), f32::from(middle.y), 1);
}

fn fills_asked(shown: &mut Shown) -> Vec<(String, bool)> {
    let server = &mut shown.server;
    shown
        .window
        .update(shown.cx, |window, _| fills_sent(&mut window.phase, server))
}

/// Which of the button's two tooltips the frame drawn last has a place for.
fn named(shown: &mut Shown) -> [bool; 2] {
    shown.with(|window, _, _| {
        let names = [
            tooltip::Button::Fill(pane(1)),
            tooltip::Button::Restore(pane(1)),
        ];
        names.map(|name| window.tooltip_places.of(name).is_some())
    })
}

#[gpui::test]
fn the_button_is_between_split_down_and_close_and_dropped_from_a_narrow_caption(
    cx: &mut TestAppContext,
) {
    let lone = attached(Layout::Pane(pane(1)), 1);
    let shown = Shown::of(lone, cx);
    let names = ["split-down", "fill-pane", "close-pane"];
    let [down, fill, close] = names.map(|name| shown.cx.debug_bounds(name).expect("it is drawn"));
    assert_eq!(down.right(), fill.left());
    assert_eq!(fill.right(), close.left());

    shown.cx.simulate_resize(gpui::size(px(190.0), px(600.0)));
    shown.cx.run_until_parked();
    assert!(shown.cx.debug_bounds("close-pane").is_some());
    assert!(shown.cx.debug_bounds("fill-pane").is_none());
}

#[gpui::test]
fn the_button_fills_and_then_reads_restore_and_restores(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    assert_eq!(named(&mut shown), [true, false]);
    click_the_button(&mut shown);
    assert_eq!(fills_asked(&mut shown), [(pane_target(1, 1), true)]);

    shown.event(filled(Some(1)));
    assert_eq!(named(&mut shown), [false, true]);
    click_the_button(&mut shown);
    assert_eq!(fills_asked(&mut shown), [(pane_target(1, 1), false)]);
}

#[gpui::test]
fn the_palette_fills_and_restores_and_renames_the_action_while_open(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    let rows = |shown: &mut Shown| {
        shown.with(|window, _, _| window.phase.palette().expect("open").row_count())
    };
    let choose = |shown: &mut Shown, typed: [&'static str; 4]| {
        shown.press("cmd-shift-p", false);
        for letter in typed {
            shown.press(letter, false);
        }
        shown.press("enter", false);
    };
    choose(&mut shown, ["f", "i", "l", "l"]);
    assert_eq!(fills_asked(&mut shown), [(pane_target(1, 1), true)]);

    shown.press("cmd-shift-p", false);
    for letter in ["r", "e", "s", "t"] {
        shown.press(letter, false);
    }
    assert_eq!(rows(&mut shown), 0);
    shown.event(filled(Some(1)));
    assert_eq!(rows(&mut shown), 1);
    shown.press("enter", false);
    assert_eq!(fills_asked(&mut shown), [(pane_target(1, 1), false)]);

    choose(&mut shown, ["r", "e", "s", "t"]);
    assert_eq!(fills_asked(&mut shown), [(pane_target(1, 1), false)]);
}

#[test]
fn a_window_that_hears_no_events_asks_for_no_fill() {
    let (mut phase, mut server) = window();
    attachment_of(&mut phase).watching = false;
    phase.act(PaneAction::Fill, false);
    assert_eq!(fills_sent(&mut phase, &mut server), []);
}
