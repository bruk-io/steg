//! Key cap (`project/Atoms.dc.html`, card 04): "A keyboard shortcut, shown where the action is
//! listed." The caller gives the text, in "the macOS symbols in the macOS order: control, option,
//! shift, command".

use gpui::{IntoElement, SharedString, div, prelude::*, px};

use crate::foundations::{self, Theme};

/// Draws `keys` in a cap (the card: `padding: 2px 8px`).
pub fn render(keys: impl Into<SharedString>, theme: &Theme) -> impl IntoElement {
    div()
        .flex_none()
        .px(px(8.0))
        .py(px(2.0))
        .rounded(foundations::RADIUS_INNER)
        .bg(theme.fill_quiet())
        .text_size(foundations::UI_SMALL)
        .text_color(theme.text_secondary())
        .child(keys.into())
}
