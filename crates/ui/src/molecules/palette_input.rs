//! Palette input: "Where the palette is typed into" (`project/Molecules.dc.html`, card 06). It
//! draws what has been typed and takes no input itself: the caller has the keyboard. The caret is
//! always at the end, and does not blink. The card's chip for a follow-up step is not drawn, since
//! nothing needs it yet.

use gpui::{Pixels, SharedString, div, prelude::*, px};

use crate::atoms::icon::{self, IconKind};
use crate::atoms::key_cap;
use crate::foundations::{self, Theme};

/// The caret's width and height (the card: `width: 1.5px; height: 17px`).
pub const CARET: (Pixels, Pixels) = (px(1.5), px(17.0));

/// The space round the input (`project/App.dc.html`, `{{pal.on}}`: `padding: 16px 16px 10px
/// 16px`): at its sides and over it, and under it.
pub const PADDING: (Pixels, Pixels) = (px(16.0), px(10.0));

/// The icon's size, and the space after it (the same passage).
pub const ICON: (Pixels, Pixels) = (px(16.0), px(10.0));

/// Draws `typed`, or `placeholder` when nothing is.
pub fn render(
    typed: impl Into<SharedString>,
    placeholder: impl Into<SharedString>,
    theme: &Theme,
) -> gpui::Div {
    let typed: SharedString = typed.into();
    let (icon_size, gap) = ICON;
    let (around, below) = PADDING;
    let caret = div()
        .flex_none()
        .w(CARET.0)
        .h(CARET.1)
        .ml(px(1.0))
        .bg(theme.session());
    let text = if typed.is_empty() {
        let placeholder = div()
            .ml(px(4.0))
            .text_color(theme.text_muted())
            .child(placeholder.into());
        div().child(caret).child(placeholder)
    } else {
        // The end is what is being typed, so it is the start that gives way.
        let typed = div()
            .min_w(px(0.0))
            .whitespace_nowrap()
            .overflow_hidden()
            .text_ellipsis_start()
            .child(typed);
        div().child(typed).child(caret)
    };
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(gap)
        .pt(around)
        .px(around)
        .pb(below)
        .child(icon::render(
            IconKind::Search,
            icon_size,
            theme.text_muted(),
        ))
        .child(
            text.flex_1()
                .min_w(px(0.0))
                .flex()
                .items_center()
                .text_size(foundations::PALETTE_INPUT)
                .text_color(theme.text()),
        )
        .child(key_cap::render("esc", theme))
}
