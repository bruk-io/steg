//! Swatch (`project/Atoms.dc.html`, card 06): "One colour a person can choose." It is "a rounded
//! square, never a circle, so it cannot be mistaken for a status ring".

use gpui::{Hsla, IntoElement, div, prelude::*, px};

/// Draws `colour` in a swatch (the card: `width: 16px; height: 16px; border-radius: 5px`).
pub fn render(colour: Hsla) -> impl IntoElement {
    div().flex_none().size(px(16.0)).rounded(px(5.0)).bg(colour)
}
