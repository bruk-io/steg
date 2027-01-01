//! More tabs than fit the bar, in a window that draws and dispatches for real: where the row is,
//! what a click on it reaches, and whose a scroll is that goes on as the pointer moves.

use gpui::{Bounds, MouseMoveEvent, Pixels};

use super::*;
use crate::tabs::Spot;
use crate::window::tab_target;

const BAR: f32 = 20.0;
const OVER_PANE: f32 = 300.0;
pub(super) const FRAME: Duration = Duration::from_millis(16);
/// The longest a scroll can go without a word and still be the same one.
pub(super) const JUST_GOING_ON: Duration = Duration::from_millis(149);
pub(super) const PAUSE: Duration = Duration::from_millis(150);

/// Tabs 1 to `count`. Every one has the pane the window holds, so that no switch waits for another.
fn tabs(count: u64) -> Vec<TabRecord> {
    (1..=count)
        .map(|id| tab_record(id, Layout::Pane(pane(1)), 1))
        .collect()
}

fn id(tab: u64) -> TabId {
    TabId::from_raw(tab)
}

/// Twenty tabs, of which some eight fit, with the first shown. The program in its pane is told of
/// the wheel.
fn twenty_tabs(cx: &mut TestAppContext) -> Shown<'_> {
    let (mut phase, server) = attached(Layout::Pane(pane(1)), 1);
    let attachment = attachment_of(&mut phase);
    attachment.sessions = both_sessions().to_vec();
    attachment.tabs = tabs(20);
    report_the_wheel(&mut phase, 1);
    let mut shown = Shown::of((phase, server), cx);
    shown.resize(900.0);
    shown
}

pub(super) fn report_the_wheel(phase: &mut Phase, id: u64) {
    let mut reporting_screen = screen(0, vec![line(0)], None);
    reporting_screen.mouse = Some(reporting(MouseTracking::Normal));
    let update = ScreenUpdate::Full {
        screen: reporting_screen,
        seq: 1,
    };
    let state = attachment_of(phase).panes.get_mut(&pane(id));
    apply_update(state.expect("a pane"), update);
}

impl Shown<'_> {
    fn resize(&mut self, width: f32) {
        self.cx.simulate_resize(gpui::size(px(width), px(600.0)));
        self.with(|window, gpui_window, _| window.on_resize(gpui_window));
    }

    /// Where the tabs can be seen.
    fn seen(&mut self) -> Bounds<Pixels> {
        self.cx.debug_bounds("tabs").expect("it is drawn")
    }

    /// Where `tab` is, seen or not.
    fn tab(&mut self, tab: u64) -> Bounds<Pixels> {
        let name: &'static str = format!("tab-{tab}").leak();
        self.cx.debug_bounds(name).expect("it is drawn")
    }

    fn assert_whole(&mut self, tab: u64) {
        let (seen, tab) = (self.seen(), self.tab(tab));
        let is_whole =
            tab.left() >= seen.left() - px(0.01) && tab.right() <= seen.right() + px(0.01);
        assert!(is_whole, "{tab:?} in {seen:?}");
    }

    fn is_out_of_view(&mut self, tab: u64) -> bool {
        let (seen, tab) = (self.seen(), self.tab(tab));
        tab.right() <= seen.left() || tab.left() >= seen.right()
    }

    fn wheel_at(&mut self, at: (f32, f32), by: (f32, f32), phase: TouchPhase, after: Duration) {
        let clock = &self.clock.0;
        clock.set(clock.get() + after);
        self.dispatch(PlatformInput::Scroll(ScrollEvent {
            position: point(px(at.0), px(at.1)),
            delta: ScrollDelta::Pixels(point(px(by.0), px(by.1))),
            touch_phase: phase,
            ..ScrollEvent::default()
        }));
    }

    /// Scrolls the tabs on by `by`, in one new scroll with the pointer in their middle.
    fn scroll_tabs(&mut self, by: f32) {
        let x = self.seen().center().x.as_f32();
        self.wheel_at((x, BAR), (-by, 0.0), TouchPhase::Started, FRAME);
    }

    fn go_on(&mut self, x: f32, y: f32) {
        self.wheel_at((x, y), (-30.0, -30.0), TouchPhase::Moved, JUST_GOING_ON);
    }

    fn move_to(&mut self, x: f32, y: f32) {
        self.dispatch(PlatformInput::MouseMove(MouseMoveEvent {
            position: point(px(x), px(y)),
            ..MouseMoveEvent::default()
        }));
    }

    /// The tab the window last asked the server for.
    pub(super) fn asked_for(&mut self) -> Value {
        loop {
            if let Sent::Call(method, params) = self.server.next()
                && method == "tab.focus"
            {
                return params["target"].clone();
            }
        }
    }

    /// The server says that `tab` is current, of `count` there are.
    fn becomes_current(&mut self, tab: u64, count: u64) {
        let server = &mut self.server;
        self.window.update(self.cx, |window, cx| {
            window.phase.handle_tree_event(&TreeEvent::TabFocused {
                session: session(1),
                tab: id(tab),
                pane: pane(1),
            });
            while server.next() != list_sessions() {}
            let sessions = Response::Ok(sessions_with(tab, 2));
            server.answer(&mut window.phase, "session.list", sessions);
            assert_eq!(server.next(), list_tabs());
            server.list(&mut window.phase, &tabs(count));
            assert_eq!(attachment_of(&mut window.phase).tab_id, id(tab));
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn close(&mut self, tab: u64) {
        self.with(|window, _, cx| {
            let tabs = &mut attachment_of(&mut window.phase).tabs;
            tabs.retain(|record| record.id != id(tab));
            cx.notify();
        });
    }

    /// The tab drawn as under the pointer.
    fn highlighted(&mut self) -> Vec<u64> {
        self.with(|window, _, _| {
            let is_over = |tab: &u64| window.tab_pointer.is_over(Spot::Tab(id(*tab)));
            (1..=20).filter(is_over).collect()
        })
    }
}

pub(super) fn target(tab: u64) -> Value {
    json!(tab_target(session(1), id(tab)))
}

#[gpui::test]
fn the_tabs_follow_a_scroll_and_stop_at_each_end(cx: &mut TestAppContext) {
    let mut shown = twenty_tabs(cx);
    let (seen, first) = (shown.seen(), shown.tab(1));
    assert_eq!(first.left(), seen.left());
    assert_eq!(first.size.width, px(72.0));
    shown.scroll_tabs(-50.0);
    assert_eq!(shown.tab(1).left(), seen.left(), "it is at its first");
    shown.scroll_tabs(100.0);
    assert_eq!(shown.tab(1).left(), seen.left() - px(100.0));
    // With an ordinary wheel, three lines on and one back.
    let x = seen.center().x.as_f32();
    let before = shown.tab(1).left();
    shown.wheel_at((x, BAR), (0.0, -60.0), TouchPhase::Moved, PAUSE);
    assert_eq!(shown.tab(1).left(), before - px(60.0));
    shown.wheel_at((x, BAR), (0.0, 20.0), TouchPhase::Moved, PAUSE);
    assert_eq!(shown.tab(1).left(), before - px(40.0));
    shown.scroll_tabs(9000.0);
    assert_eq!(shown.tab(20).right(), seen.right(), "it is at its last");
    assert_eq!(shown.seen(), seen, "what holds them stays");
    shown.assert_nothing_reached_a_pane();
}

#[gpui::test]
fn tabs_that_all_fit_do_not_move(cx: &mut TestAppContext) {
    let mut shown = twenty_tabs(cx);
    shown.with(|window, _, cx| {
        attachment_of(&mut window.phase).tabs.truncate(3);
        cx.notify();
    });
    let first = shown.tab(1);
    assert_eq!(shown.seen().size.width, px(3.0 * 122.0 - 2.0));
    shown.scroll_tabs(100.0);
    assert_eq!(shown.tab(1), first);
}

#[gpui::test]
fn a_tab_that_was_out_of_view_and_one_that_is_cut_can_be_clicked(cx: &mut TestAppContext) {
    let mut shown = twenty_tabs(cx);
    assert!(shown.is_out_of_view(20));
    shown.scroll_tabs(9000.0);
    let last = shown.tab(20).center();
    shown.click(last.x.as_f32(), BAR, 1);
    assert_eq!(shown.asked_for(), target(20));
    shown.becomes_current(20, 20);

    // Ten pixels of tab 5 are left at the left edge.
    let by = shown.tab(5).right() - shown.seen().left() - px(10.0);
    shown.scroll_tabs(by.as_f32());
    let left = shown.seen().left().as_f32();
    assert_eq!(shown.tab(5).right().as_f32(), left + 10.0);
    shown.click(left + 5.0, BAR, 1);
    assert_eq!(shown.asked_for(), target(5));
    shown.becomes_current(5, 20);
    assert_eq!(shown.tab(5).left().as_f32(), left);
}

/// What is hidden of a tab is behind the name and the "+", which are pressed there and not it.
#[gpui::test]
fn what_cannot_be_seen_of_a_tab_cannot_be_clicked(cx: &mut TestAppContext) {
    let mut shown = twenty_tabs(cx);
    shown.scroll_tabs(30.0);
    let name = shown.seen().left().as_f32() - 10.0;
    assert!(shown.tab(1).contains(&point(px(name), px(BAR))));
    shown.click(name, BAR, 1);
    shown.with(|window, _, _| mark(&mut window.phase));
    let (calls, _) = shown.server.calls_until_typed();
    assert!(calls.iter().all(|(method, _)| method != "tab.focus"));
}

/// By a key, by a click and by the server alone, with the pointer on a pane and on the bar.
#[gpui::test]
fn whatever_makes_a_tab_current_shows_it_whole(cx: &mut TestAppContext) {
    let mut shown = twenty_tabs(cx);
    for y in [OVER_PANE, BAR] {
        shown.move_to(500.0, y);
        shown.press("cmd-{", false);
        assert_eq!(shown.asked_for(), target(20));
        shown.becomes_current(20, 20);
        shown.assert_whole(20);
        shown.becomes_current(3, 20);
        shown.assert_whole(3);
        // A new one, at the end.
        shown.becomes_current(21, 21);
        shown.assert_whole(21);
        shown.becomes_current(1, 20);
        shown.assert_whole(1);
    }
}

#[gpui::test]
fn the_rest_of_a_scroll_does_not_hide_a_tab_that_has_just_become_current(cx: &mut TestAppContext) {
    let mut shown = twenty_tabs(cx);
    let x = shown.seen().center().x.as_f32();
    shown.scroll_tabs(300.0);
    shown.becomes_current(2, 20);
    shown.assert_whole(2);
    let at = shown.tab(2);
    for _ in 0..5 {
        shown.go_on(x, BAR);
        assert_eq!(shown.tab(2), at);
    }
    shown.wheel_at((x, BAR), (-300.0, 0.0), TouchPhase::Moved, PAUSE);
    assert!(shown.is_out_of_view(2), "a scroll of its own moves them");
}

#[gpui::test]
fn closing_tabs_after_a_scroll_leaves_the_row_until_the_pointer_leaves(cx: &mut TestAppContext) {
    let mut shown = twenty_tabs(cx);
    shown.scroll_tabs(6.0 * 74.0);
    let left = shown.seen().left();
    assert_eq!(shown.tab(7).left(), left);
    shown.close(8);
    shown.close(9);
    assert_eq!(shown.tab(7).left(), left);
    assert_eq!(shown.tab(10).left(), left + px(74.0));
    assert!(shown.is_out_of_view(1));
    shown.move_to(500.0, OVER_PANE);
    shown.assert_whole(1);

    shown.scroll_tabs(6.0 * 74.0);
    assert!(shown.is_out_of_view(1));
    shown.dispatch(PlatformInput::MouseExited(gpui::MouseExitEvent::default()));
    shown.assert_whole(1);
}

#[gpui::test]
fn a_narrower_window_still_shows_the_current_tab(cx: &mut TestAppContext) {
    let mut shown = twenty_tabs(cx);
    shown.move_to(500.0, OVER_PANE);
    shown.becomes_current(8, 20);
    for width in [900.0, 600.0, 350.0, 700.0] {
        shown.resize(width);
        shown.assert_whole(8);
    }
}

/// Once with the pointer used last, and once with the keyboard, after which GPUI itself says
/// nothing of what the pointer is on.
#[gpui::test]
fn the_tab_that_comes_under_a_resting_pointer_is_highlighted_and_closes(cx: &mut TestAppContext) {
    let mut shown = twenty_tabs(cx);
    for key in [None, Some("x")] {
        shown.move_to(500.0, OVER_PANE);
        let slot = shown.tab(4).right().as_f32() - 15.0;
        shown.move_to(slot, BAR);
        assert_eq!(shown.highlighted(), [4]);
        if let Some(key) = key {
            shown.press(key, false);
        }
        shown.wheel_at((slot, BAR), (-148.0, 0.0), TouchPhase::Started, FRAME);
        assert_eq!(shown.highlighted(), [6], "{key:?}");
        shown.click(slot, BAR, 1);
        let closes = |sent| matches!(sent, Sent::Call(method, _) if method == "tab.close");
        while !closes(shown.server.next()) {}
        shown.move_to(slot, OVER_PANE);
        assert!(shown.highlighted().is_empty(), "{key:?}");
    }
}

/// A key moves the row under the pointer, which then leaves the tab it never seemed to enter.
#[gpui::test]
fn a_tab_a_key_brought_under_the_pointer_is_left_like_any_other(cx: &mut TestAppContext) {
    let mut shown = twenty_tabs(cx);
    let x = shown.tab(1).left().as_f32() + 20.0;
    shown.move_to(x, BAR);
    shown.press("cmd-{", false);
    shown.becomes_current(20, 20);
    let under = shown.highlighted();
    assert_eq!(under.len(), 1);
    assert!(shown.tab(under[0]).contains(&point(px(x), px(BAR))));
    shown.move_to(x + 1.0, BAR);
    assert_eq!(shown.highlighted(), under);
    shown.move_to(x + 74.0, BAR);
    assert_eq!(shown.highlighted(), [under[0] + 1]);

    shown.press("cmd-}", false);
    shown.becomes_current(1, 20);
    assert_eq!(shown.highlighted(), [2]);
    shown.move_to(x, OVER_PANE);
    assert!(shown.highlighted().is_empty());
}

/// The first click brings the whole tab into view, with its close button under the pointer.
#[gpui::test]
fn a_double_click_on_a_cut_tab_closes_nothing(cx: &mut TestAppContext) {
    let mut shown = twenty_tabs(cx);
    // Of tab 12 only its first 40 pixels are seen, and then all 72.
    let by = shown.tab(12).left() + px(40.0) - shown.seen().right();
    shown.scroll_tabs(by.as_f32());
    let x = shown.seen().right().as_f32() - 10.0;
    shown.move_to(x, BAR);
    shown.click(x, BAR, 1);
    assert_eq!(shown.asked_for(), target(12));
    shown.becomes_current(12, 20);
    let slot = shown.tab(12).right().as_f32() - 7.0 - 22.0;
    assert!(x > slot, "the button is under the pointer");
    shown.click(x, BAR, 2);
    shown.with(|window, _, _| mark(&mut window.phase));
    let (calls, _) = shown.server.calls_until_typed();
    assert!(calls.iter().all(|(method, _)| method != "tab.close"));
}

#[gpui::test]
fn a_scroll_that_began_over_the_bar_does_not_go_on_in_a_pane(cx: &mut TestAppContext) {
    let mut shown = twenty_tabs(cx);
    for (next, after) in [(TouchPhase::Started, FRAME), (TouchPhase::Moved, PAUSE)] {
        shown.scroll_tabs(100.0);
        for _ in 0..5 {
            shown.go_on(500.0, OVER_PANE);
            shown.assert_nothing_reached_a_pane();
        }
        shown.wheel_at((500.0, OVER_PANE), (0.0, -30.0), next, after);
        assert_ne!(shown.reached(), [], "{next:?}");
    }
}

/// The name and the "+" are the bar too, though a scroll there moves nothing.
#[gpui::test]
fn a_scroll_that_began_over_empty_bar_is_the_bars(cx: &mut TestAppContext) {
    let mut shown = twenty_tabs(cx);
    let first = shown.tab(1);
    shown.wheel_at((40.0, BAR), (-30.0, 0.0), TouchPhase::Started, FRAME);
    assert_eq!(shown.tab(1), first);
    shown.go_on(500.0, OVER_PANE);
    shown.assert_nothing_reached_a_pane();
}

#[gpui::test]
fn a_scroll_that_began_over_a_pane_does_not_go_on_in_the_bar(cx: &mut TestAppContext) {
    let mut shown = twenty_tabs(cx);
    for (next, after) in [(TouchPhase::Started, FRAME), (TouchPhase::Moved, PAUSE)] {
        shown.move_to(500.0, OVER_PANE);
        let first = shown.tab(1);
        let x = shown.seen().center().x.as_f32();
        let begun = (0.0, -30.0);
        shown.wheel_at((x, OVER_PANE), begun, TouchPhase::Started, FRAME);
        for _ in 0..5 {
            shown.go_on(x, BAR);
            assert_eq!(shown.tab(1), first);
        }
        shown.wheel_at((x, BAR), (-30.0, 0.0), next, after);
        assert_eq!(shown.tab(1).left(), first.left() - px(30.0), "{next:?}");
    }
}

/// As it was before the tabs could scroll: at once, with neither a pause nor a new start.
#[gpui::test]
fn a_scroll_goes_on_from_one_pane_to_another(cx: &mut TestAppContext) {
    let (mut phase, server) = window();
    for id in [1, 2] {
        report_the_wheel(&mut phase, id);
    }
    let mut shown = Shown::of((phase, server), cx);
    shown.resize(900.0);
    let mut streams = Vec::new();
    for (x, phase) in [
        (200.0, TouchPhase::Started),
        (200.0, TouchPhase::Moved),
        (700.0, TouchPhase::Moved),
        (700.0, TouchPhase::Ended),
        (200.0, TouchPhase::Moved),
    ] {
        shown.wheel_at((x, OVER_PANE), (0.0, -60.0), phase, FRAME);
        let reached = shown.reached();
        assert_ne!(reached, [], "{x} {phase:?}");
        streams.extend(reached.into_iter().map(|(stream, _)| stream));
    }
    streams.dedup();
    assert_eq!(streams, [7, 8, 7]);
}
