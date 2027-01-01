//! The tooltip that names a button which is only an icon, decided without a window: which buttons
//! have one and what it says, when it is shown, and where.
//!
//! The design: `Atoms.dc.html` ("Tooltip", card 08): "Appears after half a second, beside the icon,
//! never over it." The rest is R53 and R54 of `a-window-to-work-in`.
//!
//! Which button the pointer is on is read from where the buttons were last drawn, not from GPUI's
//! hover: a press can end the hover of a button the pointer never left, and a frame drawn after
//! the pointer has left the window can start one.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, Bounds, IntoElement, Pixels, Point, Size, canvas, div, point, prelude::*, px,
};
use steg_sdk::{Direction, PaneId, SessionId, TabId};
use steg_ui::atoms::tooltip::{FADE, GAP, faded};

use crate::actions::{self, Action, PaneAction};
use crate::bar_setting::BarPosition;
use crate::palette;

/// A button that is only an icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Button {
    NewTab,
    CloseTab(TabId),
    NewSession,
    /// The x on a session's row in the side bar.
    EndSession(SessionId),
    /// The button that moves the bar to this position.
    MoveBar(BarPosition),
    Palette,
    SplitRight(PaneId),
    SplitDown(PaneId),
    Fill(PaneId),
    Restore(PaneId),
    ClosePane(PaneId),
    NextMatch,
    CloseSearch,
}

impl Button {
    /// What its tooltip says: its name, then two spaces and the shortcut if there is one.
    pub(crate) fn text(self) -> String {
        let bound = |action| actions::shortcut_of(action);
        let split = |direction| bound(Action::Pane(PaneAction::Split(direction)));
        let (name, shortcut) = match self {
            Self::NewTab => ("New tab", bound(Action::NewTab)),
            Self::CloseTab(_) => ("Close tab", bound(Action::CloseTab)),
            Self::NewSession => ("New session", bound(Action::NewSession)),
            Self::EndSession(_) => ("End session", None),
            Self::MoveBar(BarPosition::Side) => ("Move the bar to the side", None),
            Self::MoveBar(BarPosition::Top) => ("Move the bar to the top", None),
            Self::Palette => ("Command palette", Some(palette::KEYS.to_owned())),
            Self::SplitRight(_) => ("Split right", split(Direction::Right)),
            Self::SplitDown(_) => ("Split down", split(Direction::Down)),
            Self::Fill(_) => ("Fill the tab", None),
            Self::Restore(_) => ("Restore the split", None),
            Self::ClosePane(_) => ("Close pane", bound(Action::Pane(PaneAction::Close))),
            Self::NextMatch => ("Next match", Some("\u{21b5}".to_owned())),
            Self::CloseSearch => ("Close search", Some("esc".to_owned())),
        };
        shortcut.map_or_else(|| name.to_owned(), |keys| format!("{name}  {keys}"))
    }
}

/// Where the buttons are in the frame drawn last. Each says so itself as it is drawn.
#[derive(Debug, Clone, Default)]
pub(crate) struct Places(Rc<RefCell<Vec<Place>>>);

type Place = (Button, Bounds<Pixels>);

impl Places {
    /// Forgets them all, for the next frame to say.
    pub(crate) fn clear(&self) {
        self.0.borrow_mut().clear();
    }

    /// Something to lay over `button`, which notes where that is. It draws nothing, and the
    /// pointer does not see it.
    pub(crate) fn mark(&self, button: Button) -> AnyElement {
        let places = self.clone();
        canvas(
            move |bounds, window, _| {
                // Only what can be seen of one that is cut short.
                let bounds = bounds.intersect(&window.content_mask().bounds);
                if !bounds.is_empty() {
                    places.0.borrow_mut().push((button, bounds));
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
        .into_any_element()
    }

    /// Draws `content`, which is `button`, and notes where it is.
    pub(crate) fn marked(&self, button: Button, content: impl IntoElement) -> impl IntoElement {
        let mark = self.mark(button);
        div().flex_none().relative().child(content).child(mark)
    }

    pub(crate) fn of(&self, button: Button) -> Option<Bounds<Pixels>> {
        let places = self.0.borrow();
        let place = places.iter().find(|(drawn, _)| *drawn == button);
        place.map(|(_, bounds)| *bounds)
    }

    fn under(&self, position: Point<Pixels>) -> Option<Button> {
        let places = self.0.borrow();
        let place = places.iter().find(|(_, bounds)| bounds.contains(&position));
        place.map(|(button, _)| *button)
    }
}

/// How far the tooltip of the button the pointer is on has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The half second is not over.
    Waiting,
    Shown {
        since: Instant,
    },
    /// Something ended it. It waits for the pointer to leave the button.
    Spent,
}

/// A tooltip whose button the pointer has left.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Leaving {
    button: Button,
    /// How opaque it was as the pointer left.
    from: f32,
    since: Instant,
}

/// When something happens, and whether Reduce Motion is on, so that nothing fades.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Moment {
    pub(crate) now: Instant,
    pub(crate) is_still: bool,
}

/// The tooltip of the button the pointer is on, and one that may still be fading out.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Tooltips {
    /// `None` until the pointer moves, and once it has left the window: GPUI then goes on giving
    /// the last place it had inside.
    pointer: Option<Point<Pixels>>,
    on: Option<(Button, Stage)>,
    leaving: Option<Leaving>,
    /// Whether a mouse button is down. What a drag comes to is not what the pointer rests on, and
    /// has no tooltip until the pointer has left it and returned.
    is_held: bool,
}

impl Tooltips {
    pub(crate) fn pointer_moved(&mut self, to: Point<Pixels>, places: &Places, at: Moment) {
        self.pointer = Some(to);
        self.go_to(places.under(to), at);
    }

    /// Whether a mouse button is down, as of what is heard next.
    pub(crate) fn set_held(&mut self, is_held: bool) {
        self.is_held = is_held;
    }

    pub(crate) fn pointer_left_the_window(&mut self, at: Moment) {
        self.pointer = None;
        self.go_to(None, at);
    }

    /// A press, which may be the first that is heard of where the pointer is.
    pub(crate) fn pressed(&mut self, at: Point<Pixels>, places: &Places) {
        self.pointer = Some(at);
        self.on = places.under(at).map(|button| (button, Stage::Spent));
        self.leaving = None;
    }

    /// Ends the wait, and what is shown or fading, at once.
    pub(crate) fn end(&mut self) {
        self.leaving = None;
        if let Some((_, stage)) = &mut self.on {
            *stage = Stage::Spent;
        }
    }

    /// Takes in a new frame, whose buttons are at `places`. One that has come under a pointer at
    /// rest starts its wait only if `may_begin`.
    pub(crate) fn drawn(&mut self, places: &Places, may_begin: bool, at: Moment) {
        self.on = self.on.filter(|(button, _)| places.of(*button).is_some());
        self.leaving = self.leaving.filter(|leaving| {
            let is_over = at.now.saturating_duration_since(leaving.since) >= FADE;
            !at.is_still && !is_over && places.of(leaving.button).is_some()
        });
        let under = self.pointer.and_then(|pointer| places.under(pointer));
        let on = self.on.map(|(button, _)| button);
        self.go_to(under.filter(|under| may_begin || Some(*under) == on), at);
    }

    /// The half second is over.
    pub(crate) fn waited(&mut self, now: Instant) {
        if let Some((_, stage @ Stage::Waiting)) = &mut self.on {
            *stage = Stage::Shown { since: now };
        }
    }

    /// The button whose half second is running.
    pub(crate) fn waiting(&self) -> Option<Button> {
        let (button, stage) = self.on?;
        (stage == Stage::Waiting).then_some(button)
    }

    /// What there is to draw: each tooltip's button, where that is, and how opaque it is.
    pub(crate) fn shown(&self, places: &Places, at: Moment) -> Vec<(Button, Bounds<Pixels>, f32)> {
        let leaving = self.leaving.map(|leaving| {
            let passed = at.now.saturating_duration_since(leaving.since);
            (leaving.button, leaving.from * (1.0 - faded(passed)))
        });
        let on = self.on.and_then(|(button, stage)| match stage {
            Stage::Shown { since } => Some((button, opacity(since, at))),
            Stage::Waiting | Stage::Spent => None,
        });
        let drawn = leaving.into_iter().chain(on);
        drawn
            .filter_map(|(button, opacity)| Some((button, places.of(button)?, opacity)))
            .collect()
    }

    /// Whether the next frame will differ from this one, with nothing else happening.
    pub(crate) fn is_fading(&self, at: Moment) -> bool {
        let is_coming = |since: Instant| at.now.saturating_duration_since(since) < FADE;
        self.leaving.is_some()
            || matches!(self.on, Some((_, Stage::Shown { since })) if !at.is_still && is_coming(since))
    }

    /// Whether it would be drawn other than `before` was.
    pub(crate) fn looks_unlike(&self, before: &Self) -> bool {
        let shown = |tooltips: &Self| {
            let on = tooltips.on;
            on.filter(|(_, stage)| matches!(stage, Stage::Shown { .. }))
        };
        self.leaving != before.leaving || shown(self) != shown(before)
    }

    fn go_to(&mut self, under: Option<Button>, at: Moment) {
        if self.on.map(|(button, _)| button) == under {
            return;
        }
        if let Some((button, Stage::Shown { since })) = self.on
            && !at.is_still
        {
            self.leaving = Some(Leaving {
                button,
                from: opacity(since, at),
                since: at.now,
            });
        }
        let stage = if self.is_held {
            Stage::Spent
        } else {
            Stage::Waiting
        };
        self.on = under.map(|button| (button, stage));
    }
}

/// How opaque a tooltip shown at `since` is.
fn opacity(since: Instant, at: Moment) -> f32 {
    if at.is_still {
        1.0
    } else {
        faded(at.now.saturating_duration_since(since))
    }
}

/// Where a tooltip of `size` goes in a window of size `window`: beside `button` and centred on it,
/// to its right, or to its left where the right has no room. `None` where neither has, since it
/// covers no button and is never cut off. The smallest window has room for every one.
pub(crate) fn place(
    button: Bounds<Pixels>,
    size: Size<Pixels>,
    window: Size<Pixels>,
) -> Option<Point<Pixels>> {
    let right = button.right() + GAP;
    let left = button.left() - GAP - size.width;
    let x = if right + size.width <= window.width {
        right
    } else if left >= px(0.0) {
        left
    } else {
        return None;
    };
    let lowest = (window.height - size.height).max(px(0.0));
    let y = (button.center().y - size.height / 2.0).clamp(px(0.0), lowest);
    Some(point(x, y))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::size;

    use super::*;

    const PANE: PaneId = PaneId::from_raw(1);
    const TAB: TabId = TabId::from_raw(1);

    fn bounds(x: f32, y: f32, side: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(side), px(side)))
    }

    /// The new tab button at 100, and the palette's at 200.
    fn places() -> Places {
        let drawn = vec![
            (Button::NewTab, bounds(100.0, 5.0, 30.0)),
            (Button::Palette, bounds(200.0, 5.0, 30.0)),
        ];
        Places(Rc::new(RefCell::new(drawn)))
    }

    fn on(x: f32) -> Point<Pixels> {
        point(px(x), px(20.0))
    }

    fn after(start: Instant, millis: u64) -> Moment {
        Moment {
            now: start + Duration::from_millis(millis),
            is_still: false,
        }
    }

    /// The new tab button's tooltip, shown at `start` plus 500ms.
    fn shown(places: &Places, start: Instant) -> Tooltips {
        let mut tooltips = Tooltips::default();
        tooltips.pointer_moved(on(110.0), places, after(start, 0));
        assert_eq!(tooltips.waiting(), Some(Button::NewTab));
        assert!(tooltips.shown(places, after(start, 499)).is_empty());
        tooltips.waited(after(start, 500).now);
        tooltips
    }

    fn opacities(tooltips: &Tooltips, places: &Places, at: Moment) -> Vec<(Button, f32)> {
        let shown = tooltips.shown(places, at).into_iter();
        shown
            .map(|(button, _, opacity)| (button, opacity))
            .collect()
    }

    #[test]
    fn each_button_says_its_name_and_its_shortcut() {
        let expected = [
            (Button::NewTab, "New tab  ⌘T"),
            (Button::CloseTab(TAB), "Close tab"),
            (Button::NewSession, "New session  ⌘N"),
            (Button::Palette, "Command palette  ⌘P"),
            (Button::EndSession(SessionId::from_raw(1)), "End session"),
            (
                Button::MoveBar(BarPosition::Side),
                "Move the bar to the side",
            ),
            (Button::MoveBar(BarPosition::Top), "Move the bar to the top"),
            (Button::SplitRight(PANE), "Split right  ⌘D"),
            (Button::SplitDown(PANE), "Split down  ⇧⌘D"),
            (Button::Fill(PANE), "Fill the tab"),
            (Button::Restore(PANE), "Restore the split"),
            (Button::ClosePane(PANE), "Close pane  ⌘W"),
            (Button::NextMatch, "Next match  ↵"),
            (Button::CloseSearch, "Close search  esc"),
        ];
        for (button, text) in expected {
            assert_eq!(button.text(), text);
        }
    }

    #[test]
    fn it_goes_to_the_right_or_to_the_left_where_the_right_has_no_room() {
        let (tooltip, window) = (size(px(100.0), px(25.0)), size(px(400.0), px(200.0)));
        let button = |x, y| bounds(x, y, 30.0);
        let placed = |x, y| place(button(x, y), tooltip, window);
        assert_eq!(placed(50.0, 50.0), Some(point(px(90.0), px(52.5))));
        // It may touch the right edge, and no more.
        assert_eq!(placed(260.0, 50.0), Some(point(px(300.0), px(52.5))));
        assert_eq!(placed(261.0, 50.0), Some(point(px(151.0), px(52.5))));
        assert_eq!(placed(370.0, 50.0), Some(point(px(260.0), px(52.5))));
        // At the top and the bottom it is moved off the edge rather than cut.
        let short = bounds(50.0, 0.0, 10.0);
        assert_eq!(
            place(short, tooltip, window),
            Some(point(px(70.0), px(0.0)))
        );
        let low = bounds(50.0, 190.0, 10.0);
        let bottom = Some(point(px(70.0), px(175.0)));
        assert_eq!(place(low, tooltip, window), bottom);
    }

    /// The smallest window is 350px wide, and none of the texts is as wide as this.
    #[test]
    fn in_the_smallest_window_there_is_room_wherever_the_button_is() {
        let (tooltip, window) = (size(px(150.0), px(25.0)), size(px(350.0), px(156.0)));
        for x in 0..=320_u16 {
            let button = bounds(f32::from(x), 5.0, 30.0);
            let at = place(button, tooltip, window).expect("there is room");
            let drawn = Bounds::new(at, tooltip);
            assert_eq!(
                drawn.intersect(&Bounds::new(Point::default(), window)),
                drawn
            );
            assert!(!drawn.intersects(&button), "{x}");
        }
    }

    #[test]
    fn it_is_not_drawn_where_neither_side_has_room() {
        let tooltip = size(px(100.0), px(25.0));
        let window = size(px(200.0), px(200.0));
        assert_eq!(place(bounds(85.0, 50.0, 30.0), tooltip, window), None);
    }

    #[test]
    fn it_fades_in_over_120ms_and_out_from_what_it_had_reached() {
        let (places, start) = (places(), Instant::now());
        let mut tooltips = shown(&places, start);
        let reached = opacities(&tooltips, &places, after(start, 540));
        assert!(reached[0].1 > 0.0 && reached[0].1 < 1.0, "{reached:?}");
        assert!(tooltips.is_fading(after(start, 619)));
        assert!(!tooltips.is_fading(after(start, 620)));
        tooltips.pointer_moved(on(50.0), &places, after(start, 540));
        let turned = opacities(&tooltips, &places, after(start, 540));
        assert!((turned[0].1 - reached[0].1).abs() < 0.001, "{turned:?}");
        let later = opacities(&tooltips, &places, after(start, 600));
        assert!(later[0].1 < turned[0].1, "{later:?}");
        tooltips.drawn(&places, true, after(start, 659));
        assert_ne!(tooltips.leaving, None);
        tooltips.drawn(&places, true, after(start, 660));
        assert_eq!(tooltips.leaving, None);
    }

    #[test]
    fn with_reduce_motion_nothing_fades() {
        let (places, start) = (places(), Instant::now());
        let still = |millis| Moment {
            is_still: true,
            ..after(start, millis)
        };
        let mut tooltips = shown(&places, start);
        assert_eq!(
            opacities(&tooltips, &places, still(500)),
            [(Button::NewTab, 1.0)]
        );
        assert!(!tooltips.is_fading(still(500)));
        tooltips.pointer_moved(on(50.0), &places, still(510));
        assert_eq!(opacities(&tooltips, &places, still(510)), []);
        // Turned on during a fade, it ends that too.
        let mut tooltips = shown(&places, start);
        tooltips.pointer_moved(on(50.0), &places, after(start, 700));
        tooltips.drawn(&places, true, still(710));
        assert_eq!(opacities(&tooltips, &places, still(710)), []);
    }

    #[test]
    fn what_ends_it_leaves_it_ended_until_the_pointer_has_left_and_returned() {
        let (places, start) = (places(), Instant::now());
        let mut waiting = Tooltips::default();
        waiting.pointer_moved(on(110.0), &places, after(start, 0));
        for mut tooltips in [waiting, shown(&places, start)] {
            tooltips.end();
            tooltips.pointer_moved(on(111.0), &places, after(start, 600));
            tooltips.drawn(&places, true, after(start, 600));
            tooltips.waited(after(start, 1200).now);
            assert_eq!(tooltips.waiting(), None);
            assert_eq!(opacities(&tooltips, &places, after(start, 1200)), []);
            tooltips.pointer_moved(on(50.0), &places, after(start, 1300));
            tooltips.pointer_moved(on(110.0), &places, after(start, 1310));
            assert_eq!(tooltips.waiting(), Some(Button::NewTab));
        }
    }

    #[test]
    fn the_next_button_waits_while_the_last_tooltip_fades_and_a_press_ends_both() {
        let (places, start) = (places(), Instant::now());
        let mut tooltips = shown(&places, start);
        tooltips.pointer_moved(on(210.0), &places, after(start, 700));
        assert_eq!(tooltips.waiting(), Some(Button::Palette));
        assert_eq!(tooltips.shown(&places, after(start, 750)).len(), 1);
        tooltips.pressed(on(210.0), &places);
        assert_eq!(tooltips.waiting(), None);
        assert_eq!(opacities(&tooltips, &places, after(start, 750)), []);
    }

    /// The first press in a window can come with no move before it.
    #[test]
    fn a_press_is_not_followed_by_a_tooltip_though_the_pointer_had_not_moved() {
        let (places, start) = (places(), Instant::now());
        let mut tooltips = Tooltips::default();
        tooltips.pressed(on(110.0), &places);
        tooltips.pointer_moved(on(111.0), &places, after(start, 10));
        assert_eq!(tooltips.waiting(), None);
    }

    #[test]
    fn it_goes_with_its_button() {
        let (places, start) = (places(), Instant::now());
        let gone = Places::default();
        let mut resting = shown(&places, start);
        let mut fading = resting;
        fading.pointer_moved(on(50.0), &places, after(start, 700));
        for tooltips in [&mut resting, &mut fading] {
            tooltips.drawn(&gone, true, after(start, 710));
            tooltips.drawn(&places, false, after(start, 711));
            assert_eq!(opacities(tooltips, &places, after(start, 711)), []);
        }
    }

    /// As when the layout changes during a drag.
    #[test]
    fn a_button_that_comes_under_a_held_pointer_does_not_wait() {
        let (places, start) = (places(), Instant::now());
        let mut tooltips = Tooltips::default();
        tooltips.set_held(true);
        tooltips.pointer_moved(on(110.0), &Places::default(), after(start, 0));
        tooltips.drawn(&places, true, after(start, 10));
        tooltips.set_held(false);
        tooltips.drawn(&places, true, after(start, 20));
        assert_eq!(tooltips.waiting(), None);
        tooltips.pointer_moved(on(50.0), &places, after(start, 30));
        tooltips.pointer_moved(on(110.0), &places, after(start, 40));
        assert_eq!(tooltips.waiting(), Some(Button::NewTab));
    }

    #[test]
    fn a_button_that_comes_under_a_resting_pointer_waits_unless_a_key_brought_it() {
        let (places, start) = (places(), Instant::now());
        for (may_begin, expected) in [(true, Some(Button::NewTab)), (false, None)] {
            let mut tooltips = Tooltips::default();
            tooltips.pointer_moved(on(110.0), &Places::default(), after(start, 0));
            tooltips.drawn(&places, may_begin, after(start, 10));
            assert_eq!(tooltips.waiting(), expected);
        }
    }

    #[test]
    fn a_pointer_that_has_left_the_window_is_on_nothing_until_it_moves() {
        let (places, start) = (places(), Instant::now());
        let mut tooltips = Tooltips::default();
        tooltips.pointer_moved(on(110.0), &places, after(start, 0));
        tooltips.pointer_left_the_window(after(start, 10));
        tooltips.drawn(&places, true, after(start, 20));
        assert_eq!(tooltips.waiting(), None);
        tooltips.pointer_moved(on(110.0), &places, after(start, 30));
        assert_eq!(tooltips.waiting(), Some(Button::NewTab));
    }
}
