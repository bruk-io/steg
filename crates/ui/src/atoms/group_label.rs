//! Group label: the small heading over a group of rows in the palette (`project/App.dc.html`,
//! `{{r.isLabel}}`). GPUI cannot space letters out, so the design's `letter-spacing: 0.06em` is
//! left out.

use gpui::{FontWeight, div, prelude::*, px};

use crate::foundations::{self, Theme};

/// Draws `text`, in capitals, with the space a row under it lines up with.
pub fn render(text: &str, theme: &Theme) -> gpui::Div {
    let label = foundations::UI_LABEL;
    div()
        .flex_none()
        // The same passage: `padding: 8px 10px 4px 10px`.
        .pt(px(8.0))
        .px(px(10.0))
        .pb(px(4.0))
        .text_size(label.size)
        .font_weight(FontWeight(label.weight))
        .text_color(theme.text_muted())
        .child(text.to_uppercase())
}
