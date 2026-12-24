//! Empty result: "What the palette shows when nothing matches" (`project/Molecules.dc.html`,
//! card 08).

use gpui::{FontWeight, SharedString, div, prelude::*, px};

use crate::foundations::{self, Theme};

/// Draws `title`, and `hint` under it if there is something else to try.
pub fn render(
    title: impl Into<SharedString>,
    hint: Option<SharedString>,
    theme: &Theme,
) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .text_center()
        // `project/App.dc.html`, `{{pal.empty}}`: `gap: 4px; padding: 24px 16px`.
        .gap(px(4.0))
        .px(px(16.0))
        .py(px(24.0))
        .child(
            div()
                .max_w_full()
                .font_weight(FontWeight(foundations::UI_BODY.weight_selected))
                .child(title.into()),
        )
        .children(hint.map(|hint| div().text_color(theme.text_secondary()).child(hint)))
}
