//! Tooltips, in a window that draws and dispatches for real: when one comes, everything that ends
//! it, and that it is never in the way.

use gpui::{Bounds, MouseExitEvent, MouseMoveEvent, Pixels, Point};

use super::*;
use crate::tooltip::Button;

/// In milliseconds, as the design has them.
const HALF_SECOND: u64 = 500;
const FADE: u64 = 120;

/// How far an ending finds the tooltip of the palette's button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reached {
    Waiting,
    Shown,
    Fading,
}

const EACH: [Reached; 3] = [Reached::Waiting, Reached::Shown, Reached::Fading];

/// The window of the palette's tests, active, with fades on. One for each test: whether Reduce
/// Motion is on is asked of every window for the whole app.
fn open(cx: &mut TestAppContext) -> Shown<'_> {
    let mut shown = Shown::new(cx);
    shown.with(|window, _, _| window.accessibility.reduce_motion = || false);
    shown.with(|_, window, _| window.activate_window());
    shown.with(|_, window, _| window.refresh());
    shown
}

impl Shown<'_> {
    fn place(&mut self, button: Button) -> Bounds<Pixels> {
        let drawn = self.with(|window, _, _| window.tooltip_places.of(button));
        drawn.unwrap_or_else(|| panic!("{button:?} is not drawn"))
    }

    fn point_at(&mut self, position: Point<Pixels>) {
        self.dispatch(PlatformInput::MouseMove(MouseMoveEvent {
            position,
            ..MouseMoveEvent::default()
        }));
    }

    fn rest_on(&mut self, button: Button) {
        let center = self.place(button).center();
        self.point_at(center);
    }

    /// Off every button, in the middle of the first pane.
    fn point_elsewhere(&mut self) {
        self.point_at(point(px(100.0), px(300.0)));
    }

    fn leave_the_window(&mut self) {
        let position = self.cx.update(|window, _| window.mouse_position());
        self.dispatch(PlatformInput::MouseExited(MouseExitEvent {
            position,
            ..MouseExitEvent::default()
        }));
    }

    /// Lets time pass, drawing as the display would, and returns how many frames were asked for.
    fn pass(&mut self, millis: u64) -> usize {
        let mut asked = 0;
        for _ in 0..millis / 10 {
            self.cx.executor().advance_clock(Duration::from_millis(10));
            self.cx.run_until_parked();
            asked += self.cx.update(|window, cx| window.simulate_next_frame(cx));
            self.cx.run_until_parked();
        }
        asked
    }

    fn draw_again(&mut self) {
        self.with(|_, _, cx| cx.notify());
    }

    /// The texts of the tooltips drawn, one fading out first.
    fn tooltips(&mut self) -> Vec<String> {
        self.with(|window, _, cx| {
            let at = crate::window::tooltip_moment(cx);
            let shown = window.tooltips.shown(&window.tooltip_places, at);
            shown.iter().map(|(button, _, _)| button.text()).collect()
        })
    }

    /// Where the last tooltip was painted, in the last frame.
    fn painted(&mut self) -> Option<Bounds<Pixels>> {
        self.cx.debug_bounds("tooltip")
    }

    fn bring_to(&mut self, reached: Reached) {
        self.point_elsewhere();
        self.pass(FADE);
        self.rest_on(Button::Palette);
        match reached {
            Reached::Waiting => {
                self.pass(HALF_SECOND - 10);
                assert_eq!(self.painted(), None);
            }
            Reached::Shown => {
                self.pass(HALF_SECOND + FADE);
                assert!(self.painted().is_some());
            }
            Reached::Fading => {
                self.pass(HALF_SECOND + FADE);
                self.point_elsewhere();
                self.pass(50);
                assert!(self.painted().is_some());
            }
        }
    }

    /// Nothing is drawn, now or once half a second more has gone by with the pointer at rest.
    fn assert_ended(&mut self, how: &str) {
        self.draw_again();
        assert_eq!((self.painted(), self.tooltips()), (None, vec![]), "{how}");
        self.pass(HALF_SECOND * 2);
        self.draw_again();
        assert_eq!((self.painted(), self.tooltips()), (None, vec![]), "{how}");
    }

    /// It comes again once the pointer has left and returned.
    fn assert_it_returns(&mut self, how: &str) {
        self.point_elsewhere();
        self.rest_on(Button::Palette);
        self.pass(HALF_SECOND);
        assert_eq!(self.tooltips(), ["Command palette  \u{2318}P"], "{how}");
    }
}

#[gpui::test]
fn it_comes_after_half_a_second_beside_its_button(cx: &mut TestAppContext) {
    let mut shown = open(cx);
    shown.rest_on(Button::NewTab);
    shown.pass(490);
    assert_eq!(shown.painted(), None);
    shown.pass(10);
    assert_eq!(shown.tooltips(), ["New tab  \u{2318}T"]);
    let (button, tooltip) = (shown.place(Button::NewTab), shown.painted());
    let tooltip = tooltip.expect("it is drawn");
    assert_eq!(tooltip.left(), button.right() + px(10.0));
    let off_centre = tooltip.center().y - button.center().y;
    assert!(off_centre.abs() < px(0.51), "{off_centre:?}");
}

#[gpui::test]
fn every_button_has_one_that_covers_no_edge_and_not_itself(cx: &mut TestAppContext) {
    let mut shown = open(cx);
    let smallest = smallest_window::with_one_pane(crate::bar_setting::BarPosition::Top);
    let sizes = [smallest, gpui::size(px(1000.0), px(600.0))];
    let pane = pane(1);
    let buttons = [
        Button::NewTab,
        Button::CloseTab(TabId::from_raw(1)),
        Button::NewSession,
        Button::Palette,
        Button::SplitRight(pane),
        Button::SplitDown(pane),
        Button::ClosePane(pane),
        Button::NextMatch,
        Button::CloseSearch,
    ];
    for size in sizes {
        // One pane, or its header has no room for its buttons at the smallest.
        shown.with(|window, _, _| {
            attachment_of(&mut window.phase).layout = Layout::Pane(pane);
        });
        shown.cx.simulate_resize(size);
        for button in buttons {
            let is_finds = matches!(button, Button::NextMatch | Button::CloseSearch);
            shown.with(|window, _, cx| {
                if is_finds != window.phase.find().is_some() {
                    if is_finds {
                        window.phase.open_find();
                    } else {
                        window.phase.press_find_key(&crate::find::Key::Close, false);
                    }
                }
                cx.notify();
            });
            shown.point_at(point(px(5.0), size.height - px(5.0)));
            shown.pass(FADE);
            shown.rest_on(button);
            shown.pass(HALF_SECOND);
            assert_eq!(shown.tooltips(), [button.text()], "{size:?}");
            let tooltip = shown.painted().expect("it is drawn");
            let window = Bounds::new(Point::default(), size);
            assert_eq!(tooltip.intersect(&window), tooltip, "{button:?} {size:?}");
            assert!(!tooltip.intersects(&shown.place(button)), "{button:?}");
        }
    }
}

/// Something that ends a tooltip at once, and its name.
type Ending = (&'static str, fn(&mut Shown));

#[gpui::test]
fn each_ending_ends_it_at_once_and_until_the_pointer_returns(cx: &mut TestAppContext) {
    let endings: [Ending; 5] = [
        ("a press", |shown| {
            let at = shown.cx.update(|window, _| window.mouse_position());
            shown.dispatch(PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Right,
                position: at,
                click_count: 1,
                ..MouseDownEvent::default()
            }));
        }),
        ("a scroll", |shown| {
            let at = shown.cx.update(|window, _| window.mouse_position());
            shown.dispatch(PlatformInput::Scroll(ScrollEvent {
                position: at,
                ..wheel(20.0, 3.0, TouchPhase::Moved)
            }));
        }),
        ("a key press", |shown| shown.press("x", false)),
        ("another window", |shown| {
            shown.cx.deactivate_window();
            shown.draw_again();
            assert_eq!(shown.painted(), None);
            shown.with(|_, window, _| window.activate_window());
        }),
        ("the palette", |shown| {
            shown.with(|window, _, cx| {
                window.phase.open_palette();
                cx.notify();
            });
            assert_eq!(shown.painted(), None);
            shown.with(|window, _, _| window.phase.close_palette());
        }),
    ];
    let mut shown = open(cx);
    for (name, ending) in endings {
        for reached in EACH {
            let how = format!("{name}, {reached:?}");
            shown.bring_to(reached);
            ending(&mut shown);
            shown.assert_ended(&how);
            shown.assert_it_returns(&how);
        }
    }
}

#[gpui::test]
fn it_goes_when_its_button_does(cx: &mut TestAppContext) {
    let mut shown = open(cx);
    let close = Button::CloseTab(TabId::from_raw(5));
    for reached in EACH {
        shown.point_elsewhere();
        shown.with(|window, _, cx| {
            let attachment = attachment_of(&mut window.phase);
            attachment.tabs = vec![tab_record(1, side_by_side(), 1), other_tab()];
            cx.notify();
        });
        shown.pass(FADE);
        shown.rest_on(close);
        match reached {
            Reached::Waiting => shown.pass(HALF_SECOND - 10),
            Reached::Shown => shown.pass(HALF_SECOND + FADE),
            Reached::Fading => {
                shown.pass(HALF_SECOND + FADE);
                shown.point_elsewhere();
                shown.pass(50)
            }
        };
        assert_eq!(shown.painted().is_some(), reached != Reached::Waiting);
        shown.with(|window, _, cx| {
            attachment_of(&mut window.phase).tabs.pop();
            cx.notify();
        });
        assert_eq!(shown.painted(), None, "{reached:?}");
        assert!(!shown.tooltips().contains(&close.text()), "{reached:?}");
    }
}

#[gpui::test]
fn leaving_ends_the_wait_and_fades_it_out_over_120ms(cx: &mut TestAppContext) {
    let mut shown = open(cx);
    shown.bring_to(Reached::Waiting);
    shown.point_elsewhere();
    shown.assert_ended("left while waiting");
    shown.bring_to(Reached::Shown);
    shown.point_elsewhere();
    shown.pass(110);
    assert!(shown.painted().is_some());
    shown.pass(10);
    assert_eq!(shown.painted(), None);
    shown.assert_ended("faded");
}

/// The close button is gone from the tab as soon as the pointer is off the tab.
#[gpui::test]
fn a_tabs_tooltip_fades_too_when_the_pointer_leaves_the_whole_tab(cx: &mut TestAppContext) {
    let mut shown = open(cx);
    shown.rest_on(Button::CloseTab(TabId::from_raw(1)));
    shown.pass(HALF_SECOND + FADE);
    assert_eq!(shown.tooltips(), ["Close tab"]);
    shown.point_elsewhere();
    shown.pass(50);
    assert!(shown.painted().is_some());
    shown.pass(70);
    assert_eq!(shown.painted(), None);
}

#[gpui::test]
fn with_reduce_motion_it_comes_and_goes_in_one_frame(cx: &mut TestAppContext) {
    let mut shown = open(cx);
    shown.with(|window, _, cx| {
        window.accessibility.reduce_motion = || true;
        cx.notify();
    });
    shown.rest_on(Button::Palette);
    shown.pass(490);
    assert_eq!(shown.painted(), None);
    shown.pass(10);
    assert!(shown.painted().is_some());
    assert_eq!(shown.pass(FADE), 0, "no frame is asked for");
    shown.point_elsewhere();
    assert_eq!(shown.painted(), None);
}

/// A drag that comes to rest on a button is not a pointer resting there (`project/Atoms.dc.html`,
/// card 08).
#[gpui::test]
fn none_comes_while_a_mouse_button_is_held(cx: &mut TestAppContext) {
    let mut shown = open(cx);
    shown.point_elsewhere();
    let from = point(px(100.0), px(300.0));
    let to = shown.place(Button::Palette).center();
    shown.dispatch(PlatformInput::MouseDown(MouseDownEvent {
        position: from,
        click_count: 1,
        ..MouseDownEvent::default()
    }));
    shown.dispatch(PlatformInput::MouseMove(MouseMoveEvent {
        position: to,
        pressed_button: Some(MouseButton::Left),
        ..MouseMoveEvent::default()
    }));
    shown.assert_ended("held");
    shown.dispatch(PlatformInput::MouseUp(MouseUpEvent {
        position: to,
        click_count: 1,
        ..MouseUpEvent::default()
    }));
    shown.assert_ended("let go where it was dragged to");
    shown.assert_it_returns("let go");
}

/// What moves starts and stops as the setting is switched, though nothing else is drawn.
#[gpui::test]
fn reduce_motion_is_read_again_as_soon_as_it_is_switched(cx: &mut TestAppContext) {
    let mut shown = open(cx);
    let (switched, changes) = futures::channel::mpsc::unbounded();
    shown.with(|window, _, cx| {
        window._accessibility_watch = AppWindow::redraw_at(changes, cx);
    });
    for is_on in [true, false] {
        shown.with(|window, _, _| {
            window.accessibility.reduce_motion = if is_on { || true } else { || false };
        });
        shown.pass(100);
        assert_eq!(shown.with(|_, _, cx| cx.reduce_motion()), !is_on);
        switched.unbounded_send(()).expect("the window is open");
        shown.cx.run_until_parked();
        assert_eq!(shown.with(|_, _, cx| cx.reduce_motion()), is_on);
    }
}

/// A fast pointer leaves with no last move, and GPUI goes on giving its last place inside.
#[gpui::test]
fn leaving_the_window_with_no_last_move_is_leaving(cx: &mut TestAppContext) {
    let mut shown = open(cx);
    shown.bring_to(Reached::Waiting);
    shown.leave_the_window();
    shown.assert_ended("left while waiting");
    shown.assert_it_returns("left while waiting");
    shown.bring_to(Reached::Shown);
    shown.leave_the_window();
    shown.pass(110);
    assert!(shown.painted().is_some());
    shown.pass(10);
    assert_eq!(shown.painted(), None);
    shown.assert_ended("left while shown");
    shown.bring_to(Reached::Fading);
    shown.leave_the_window();
    shown.pass(70);
    shown.assert_ended("left while fading");
}

#[gpui::test]
fn none_comes_after_a_click_until_the_pointer_has_left_and_returned(cx: &mut TestAppContext) {
    let mut shown = open(cx);
    // Muted or not, a split keeps its place when the server says nothing.
    let split = Button::SplitRight(pane(1));
    let at = shown.place(split).center();
    shown.point_at(at);
    shown.pass(HALF_SECOND + FADE);
    shown.click(at.x.as_f32(), at.y.as_f32(), 1);
    shown.assert_ended("clicked");
    shown.point_at(at + point(px(1.0), px(1.0)));
    shown.assert_ended("moved on the button");
    shown.point_elsewhere();
    shown.point_at(at);
    shown.pass(HALF_SECOND);
    assert_eq!(shown.tooltips(), ["Split right  \u{2318}D"]);
}

#[gpui::test]
fn the_next_buttons_wait_starts_at_once_while_the_last_fades(cx: &mut TestAppContext) {
    let mut shown = open(cx);
    shown.rest_on(Button::NewTab);
    shown.pass(HALF_SECOND + FADE);
    shown.rest_on(Button::NewSession);
    shown.pass(50);
    assert_eq!(shown.tooltips(), ["New tab  \u{2318}T"]);
    shown.pass(440);
    assert_eq!(shown.painted(), None);
    shown.pass(10);
    assert_eq!(shown.tooltips(), ["New session  \u{2318}N"]);
}

/// Split right's tooltip lies over the two buttons after it, and close's over the pane beside it.
fn click_through(cx: &mut TestAppContext, reached: Reached) {
    let mut shown = open(cx);
    let (split, close) = (Button::SplitRight(pane(1)), Button::ClosePane(pane(1)));
    shown.rest_on(split);
    shown.pass(HALF_SECOND + FADE);
    let under = shown.place(close).center();
    if reached == Reached::Fading {
        shown.point_at(under);
        shown.pass(50);
    }
    let tooltip = shown.painted().expect("it is drawn");
    assert!(tooltip.contains(&under), "{tooltip:?} {under:?}");
    shown.click(under.x.as_f32(), under.y.as_f32(), 1);
    shown.press("x", false);
    let closes = shown.with(|window, _, _| {
        let attachment = attachment_of(&mut window.phase);
        attachment.closes.len()
    });
    assert_eq!(closes, 1, "{reached:?}");
}

#[gpui::test]
fn a_click_through_a_shown_one_reaches_what_is_under_it(cx: &mut TestAppContext) {
    click_through(cx, Reached::Shown);
}

#[gpui::test]
fn a_click_through_a_fading_one_reaches_what_is_under_it(cx: &mut TestAppContext) {
    click_through(cx, Reached::Fading);
}

fn press_through(cx: &mut TestAppContext, reached: Reached) {
    let mut shown = open(cx);
    shown.rest_on(Button::ClosePane(pane(1)));
    shown.pass(HALF_SECOND + FADE);
    if reached == Reached::Fading {
        shown.point_elsewhere();
        shown.pass(50);
    }
    let under = shown.painted().expect("it is drawn").center();
    let second = shown.with(|window, gpui_window, _| {
        let attachment = attachment_of(&mut window.phase);
        let area = tabs::pane_area(
            gpui_window.viewport_size(),
            crate::bar_setting::BarPosition::Top,
        );
        let places = crate::layout::pane_rectangles(&attachment.layout, area);
        places.into_iter().find(|(id, _)| *id == pane(2))
    });
    assert!(second.expect("pane 2").1.contains(&under));
    shown.click(under.x.as_f32(), under.y.as_f32(), 1);
    let current =
        shown.with(|window, _, _| current_pane_for_display(attachment_of(&mut window.phase)));
    assert_eq!(current, pane(2), "{reached:?}");
}

#[gpui::test]
fn a_press_through_a_shown_one_reaches_the_pane_under_it(cx: &mut TestAppContext) {
    press_through(cx, Reached::Shown);
}

#[gpui::test]
fn a_press_through_a_fading_one_reaches_the_pane_under_it(cx: &mut TestAppContext) {
    press_through(cx, Reached::Fading);
}

/// A key and a wheel each reach the pane, and end the tooltip.
#[gpui::test]
fn a_key_and_a_scroll_reach_the_pane_while_it_is_shown(cx: &mut TestAppContext) {
    let mut shown = open(cx);
    shown.with(|window, _, _| {
        let state = attachment_of(&mut window.phase).panes.get_mut(&pane(1));
        let mut reporting_screen = screen(0, vec![line(0)], None);
        reporting_screen.mouse = Some(reporting(MouseTracking::Normal));
        let update = ScreenUpdate::Full {
            screen: reporting_screen,
            seq: 1,
        };
        apply_update(state.expect("a pane"), update);
    });
    shown.bring_to(Reached::Shown);
    shown.assert_the_next_key_reaches_the_pane();
    assert_eq!(shown.painted(), None);
    shown.bring_to(Reached::Shown);
    shown.scroll(TouchPhase::Started, Duration::ZERO);
    assert_eq!(shown.reached().len(), 1);
    assert_eq!(shown.painted(), None);
}

#[gpui::test]
fn a_window_at_rest_asks_for_no_frame_with_one_shown(cx: &mut TestAppContext) {
    let mut shown = open(cx);
    shown.rest_on(Button::Palette);
    shown.pass(HALF_SECOND + FADE);
    assert_eq!(shown.pass(1000), 0);
    assert!(shown.painted().is_some());
    // Nor while one is only waited for, once the button's own fill has faded.
    shown.rest_on(Button::NewTab);
    shown.pass(FADE);
    assert_eq!(shown.pass(300), 0);
    // Nor after one has gone.
    shown.press("x", false);
    shown.pass(FADE);
    assert_eq!(shown.pass(1000), 0);
}

/// `put-the-bar-on-the-side` R13: every button of the side bar has its place, and one says its
/// name.
#[gpui::test]
fn a_button_of_the_side_bar_says_its_name(cx: &mut TestAppContext) {
    let mut shown = open(cx);
    shown.event(TreeEvent::SettingChanged {
        name: crate::bar_setting::NAME.to_owned(),
        value: "side".to_owned(),
    });
    let to_the_top = Button::MoveBar(crate::bar_setting::BarPosition::Top);
    let session = attachment_session(&mut shown);
    for button in [
        to_the_top,
        Button::Palette,
        Button::NewSession,
        Button::NewTab,
        Button::CloseTab(TabId::from_raw(1)),
        Button::EndSession(session),
    ] {
        shown.place(button);
    }
    shown.rest_on(to_the_top);
    shown.pass(HALF_SECOND + FADE);
    assert_eq!(shown.tooltips(), ["Move the bar to the top"]);
    assert!(shown.painted().is_some());
}

fn attachment_session(shown: &mut Shown) -> steg_sdk::SessionId {
    shown.with(|window, _, _| attachment_of(&mut window.phase).session_id)
}
