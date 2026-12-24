//! A fill that fades from one colour to the next. The design gives it to every part that can be
//! pressed, and to the split handle's pill (`project/Molecules.dc.html:20`, `.lv{...
//! transition:background-color 80ms}`; `:67`, `.lv-pill`). Only the fill: what is drawn on it
//! changes at once.
//!
//! The caller gives the colour a part has now, as before. What it had before that is kept here,
//! under the part's id, and forgotten once a frame does not draw it, so a part that has just
//! appeared does not fade in.
//!
//! A frame asks for the next only while something in it is fading, so a window at rest is not
//! drawn. With Reduce Motion nothing fades: "the same meaning, nothing moving"
//! (`project/Molecules.dc.html:85`).

use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, Hsla, InspectorElementId,
    IntoElement, LayoutId, Pixels, Styled, Window,
};

use crate::foundations::mix;

/// How long a fill takes to change (`transition:background-color 80ms`).
const FADE: Duration = Duration::from_millis(80);

/// Draws `element` filled with `colour`, faded to from the last colour it had under this `id`.
pub fn fading<E: Styled + IntoElement + 'static>(
    id: impl Into<ElementId>,
    element: E,
    colour: Hsla,
) -> impl IntoElement {
    Fading {
        id: id.into(),
        element: Some(element),
        colour,
    }
}

/// A fill on its way from one colour to another.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fade {
    from: Hsla,
    to: Hsla,
    /// When it set out. `None` once there is nothing left to change.
    since: Option<Instant>,
}

impl Fade {
    fn still(colour: Hsla) -> Self {
        Self {
            from: colour,
            to: colour,
            since: None,
        }
    }

    /// Where the fill stands at `now`, if it is to be `colour`. One that has to turn back sets
    /// out from the colour it had reached.
    fn toward(self, colour: Hsla, now: Instant) -> Self {
        if colour != self.to {
            return Self {
                from: self.colour(now),
                to: colour,
                since: Some(now),
            };
        }
        let is_over = |since: &Instant| now.saturating_duration_since(*since) >= FADE;
        if self.since.as_ref().is_some_and(is_over) {
            Self::still(colour)
        } else {
            self
        }
    }

    fn colour(&self, now: Instant) -> Hsla {
        let Some(since) = self.since else {
            return self.to;
        };
        let passed = now.saturating_duration_since(since).div_duration_f32(FADE);
        if passed >= 1.0 {
            self.to
        } else {
            mix(self.from, self.to, ease(passed))
        }
    }
}

/// How far a change has come when `passed` of its time has. The design names no curve, which in
/// CSS is `ease`: `cubic-bezier(0.25, 0.1, 0.25, 1)`.
pub(crate) fn ease(passed: f32) -> f32 {
    let curve = |first: f32, second: f32, at: f32| {
        let left = 1.0 - at;
        3.0 * left * left * at * first + 3.0 * left * at * at * second + at * at * at
    };
    // The curve gives both time and distance for a point along it, and time only rises, so the
    // point for `passed` is found by halving. Twelve halvings are finer than a colour's steps.
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..12 {
        let middle = f32::midpoint(low, high);
        if curve(0.25, 0.25, middle) < passed {
            low = middle;
        } else {
            high = middle;
        }
    }
    curve(0.1, 1.0, f32::midpoint(low, high))
}

struct Fading<E> {
    id: ElementId,
    /// Taken when it is laid out.
    element: Option<E>,
    colour: Hsla,
}

impl<E: Styled + IntoElement + 'static> Element for Fading<E> {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        let id = id.expect("an element with an id is given its global one");
        let now = cx.background_executor().now();
        let target = self.colour;
        let fade = window.with_element_state(id, |before: Option<Fade>, _| {
            let fade = match before {
                Some(before) if !cx.reduce_motion() => before.toward(target, now),
                Some(_) | None => Fade::still(target),
            };
            (fade, fade)
        });
        if fade.since.is_some() {
            window.request_animation_frame();
        }
        let element = self.element.take().expect("an element is laid out once");
        let mut element = element.bg(fade.colour(now)).into_any_element();
        (element.request_layout(window, cx), element)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        element: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        element.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        element: &mut AnyElement,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Render, TestAppContext, WindowHandle, div};

    use super::*;
    use crate::foundations::{Appearance, Theme};

    fn theme() -> Theme {
        Theme::with_default_session(Appearance::Dark)
    }

    fn millis(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[test]
    fn the_curve_is_the_one_css_uses_when_none_is_named() {
        // Half way through its time, `ease` has come 80% of the way.
        assert!((ease(0.5) - 0.8024).abs() < 0.001, "{}", ease(0.5));
        assert!(ease(0.0) < 0.001 && ease(1.0) > 0.999);
    }

    #[test]
    fn a_fill_that_turns_back_sets_out_from_where_it_was() {
        let (rest, over) = (theme().transparent(), theme().surface_raised());
        let start = Instant::now();
        let going = Fade::still(rest).toward(over, start);
        let turned = start + millis(20);
        let reached = going.colour(turned);
        let back = going.toward(rest, turned);
        assert_eq!(back.colour(turned), mix(reached, rest, ease(0.0)));
        assert!(reached.a > 0.0 && reached.a < over.a);
        assert_eq!(back.toward(rest, turned + FADE), Fade::still(rest));
    }

    /// A window with one part in it, which counts its frames.
    struct Part {
        is_over: bool,
        frames: usize,
    }

    impl Render for Part {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.frames += 1;
            let theme = theme();
            let colour = if self.is_over {
                theme.fill_hover()
            } else {
                theme.transparent()
            };
            fading("part", div().size_full(), colour)
        }
    }

    fn open(cx: &mut TestAppContext) -> WindowHandle<Part> {
        let window = cx.add_window(|_, _| Part {
            is_over: false,
            frames: 0,
        });
        cx.run_until_parked();
        window
    }

    /// Puts the pointer on the part, and gives back how many frames that draws at 100 a second
    /// until none is asked for, a second at most.
    fn frames_once_over(window: WindowHandle<Part>, cx: &mut TestAppContext) -> usize {
        let before = window
            .update(cx, |part, _, cx| {
                part.is_over = true;
                cx.notify();
                part.frames
            })
            .expect("the window is open");
        cx.run_until_parked();
        for _ in 0..100 {
            cx.executor().advance_clock(millis(10));
            if asked_for(window, cx) == 0 {
                break;
            }
            cx.run_until_parked();
        }
        frames(window, cx) - before
    }

    /// Lets the next frame come, and says how many had asked for it.
    fn asked_for(window: WindowHandle<Part>, cx: &mut TestAppContext) -> usize {
        window
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .expect("the window is open")
    }

    fn frames(window: WindowHandle<Part>, cx: &mut TestAppContext) -> usize {
        window
            .update(cx, |part, _, _| part.frames)
            .expect("the window is open")
    }

    #[gpui::test]
    fn a_window_at_rest_asks_for_no_frame(cx: &mut TestAppContext) {
        let window = open(cx);
        assert_eq!(asked_for(window, cx), 0);
        assert_eq!(frames(window, cx), 1);
    }

    #[gpui::test]
    fn a_fade_draws_for_80ms_and_then_asks_for_no_more(cx: &mut TestAppContext) {
        let window = open(cx);
        // The one that starts it, and one every 10ms up to the one that ends it.
        assert_eq!(frames_once_over(window, cx), 9);
        let done = frames(window, cx);
        cx.executor().advance_clock(millis(5000));
        cx.run_until_parked();
        assert_eq!(asked_for(window, cx), 0);
        assert_eq!(frames(window, cx), done);
    }

    #[gpui::test]
    fn with_reduce_motion_a_fill_changes_in_one_frame(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let window = open(cx);
        assert_eq!(frames_once_over(window, cx), 1);
    }

    #[gpui::test]
    fn turning_reduce_motion_on_ends_a_fade_at_once(cx: &mut TestAppContext) {
        let window = open(cx);
        window
            .update(cx, |part, _, cx| {
                part.is_over = true;
                cx.notify();
            })
            .expect("the window is open");
        cx.run_until_parked();
        cx.update(|cx| cx.set_reduce_motion(true));
        cx.run_until_parked();
        // The frame the fade had asked for still comes, and asks for no other.
        assert_eq!(asked_for(window, cx), 1);
        cx.run_until_parked();
        assert_eq!(asked_for(window, cx), 0);
    }
}
