//! Split handle (`project/Molecules.dc.html`, card 07): "The gap between two panes, which is
//! also how they are resized." Nothing is drawn at rest; a short pill shows under the pointer,
//! and takes the session's colour while held.
//!
//! The state is given, not tracked here, for the reason [`crate::molecules::tab`] gives. The
//! card's keyboard focus is not drawn, since nothing needs it yet.

use gpui::{ElementId, IntoElement, Pixels, div, prelude::*, px, relative};

use crate::atoms::fill;
use crate::foundations::Theme;

/// The pill's thickness and length (`.lv-pill{width:4px;height:28px;border-radius:999px}`).
const PILL: (Pixels, Pixels) = (px(4.0), px(28.0));

/// Which way the two areas sit (the card's own `direction`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Side by side, so the pill stands up.
    Across,
    /// One above the other, so it lies down.
    Down,
}

/// How the handle stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    AtRest,
    UnderPointer,
    Dragged,
}

/// Draws the pill in the middle of whatever space it is given.
pub fn render(
    id: impl Into<ElementId>,
    direction: Direction,
    state: State,
    theme: &Theme,
) -> impl IntoElement {
    let colour = match state {
        State::AtRest => theme.transparent(),
        State::UnderPointer => theme.outline(),
        State::Dragged => theme.session(),
    };
    let (thickness, length) = PILL;
    let (width, height) = match direction {
        Direction::Across => (thickness, length),
        Direction::Down => (length, thickness),
    };
    div()
        .size(relative(1.0))
        .flex()
        .items_center()
        .justify_center()
        .child(fill::fading(
            id,
            div().flex_none().w(width).h(height).rounded_full(),
            colour,
        ))
}
