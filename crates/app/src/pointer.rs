//! What the pointer is doing to the parts of the window that show it: the bar's tabs and
//! buttons, and the buttons in a pane's caption.

use std::rc::Rc;

use gpui::{AnyElement, App, ElementId, IntoElement, MouseButton, Window, div, prelude::*};
use steg_ui::atoms::icon_button;

/// What the pointer did to a spot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PointerChange {
    Over(bool),
    Held(bool),
}

/// The spot under the pointer and the one a button is held on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pointer<S> {
    hovered: Option<S>,
    held: Option<S>,
}

impl<S> Default for Pointer<S> {
    fn default() -> Self {
        Self {
            hovered: None,
            held: None,
        }
    }
}

impl<S: Copy + PartialEq> Pointer<S> {
    /// Takes one change. Leaving a spot clears only that spot: the next one may be entered
    /// before the last is left.
    pub(crate) fn apply(&mut self, spot: S, change: PointerChange) {
        let (place, on) = match change {
            PointerChange::Over(on) => (&mut self.hovered, on),
            PointerChange::Held(on) => (&mut self.held, on),
        };
        if on {
            *place = Some(spot);
        } else if *place == Some(spot) {
            *place = None;
        }
    }

    /// Forgets the spots that are no longer drawn. Nothing says that the pointer left one
    /// which went away under it.
    pub(crate) fn retain(&mut self, is_drawn: impl Fn(S) -> bool) {
        self.hovered = self.hovered.filter(|spot| is_drawn(*spot));
        self.held = self.held.filter(|spot| is_drawn(*spot));
    }

    /// The pointer is on none of the spots that `is_left` names.
    pub(crate) fn leave(&mut self, is_left: impl Fn(S) -> bool) {
        self.hovered = self.hovered.filter(|spot| !is_left(*spot));
    }

    pub(crate) fn is_over(&self, spot: S) -> bool {
        self.hovered == Some(spot)
    }

    pub(crate) fn is_held(&self, spot: S) -> bool {
        self.held == Some(spot)
    }

    /// How a button at `spot` that can be used is drawn.
    pub(crate) fn state(&self, spot: S) -> icon_button::State {
        icon_button::State::usable(self.is_over(spot), self.is_held(spot))
    }
}

/// Wraps `content` so that what the pointer does to it is told to `report`.
pub(crate) fn watched(
    id: impl Into<ElementId>,
    report: impl Fn(&PointerChange, &mut Window, &mut App) + 'static,
    content: impl IntoElement,
) -> AnyElement {
    let report = Rc::new(report);
    let held = |on: bool| {
        let report = Rc::clone(&report);
        move |window: &mut Window, cx: &mut App| report(&PointerChange::Held(on), window, cx)
    };
    let (down, up, up_out) = (held(true), held(false), held(false));
    div()
        .id(id.into())
        .on_hover(move |on, window, cx| report(&PointerChange::Over(*on), window, cx))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| down(window, cx))
        .on_mouse_up(MouseButton::Left, move |_, window, cx| up(window, cx))
        .on_mouse_up_out(MouseButton::Left, move |_, window, cx| up_out(window, cx))
        .child(content)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Pointer, PointerChange};

    #[test]
    fn leaving_one_spot_after_entering_the_next_keeps_the_next_hovered() {
        let mut pointer = Pointer::default();
        pointer.apply(1, PointerChange::Over(true));
        pointer.apply(2, PointerChange::Over(true));
        pointer.apply(1, PointerChange::Over(false));
        assert!(pointer.is_over(2));
        pointer.apply(2, PointerChange::Held(true));
        pointer.apply(2, PointerChange::Held(false));
        assert!(!pointer.is_held(2));
    }

    #[test]
    fn a_spot_that_is_no_longer_drawn_is_forgotten() {
        let mut pointer = Pointer::default();
        pointer.apply(1, PointerChange::Over(true));
        pointer.apply(1, PointerChange::Held(true));
        pointer.retain(|spot| spot == 1);
        assert!(pointer.is_over(1) && pointer.is_held(1));
        pointer.retain(|spot| spot == 2);
        assert_eq!(pointer, Pointer::default());
    }
}
