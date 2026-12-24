//! Palette input: "Where the palette is typed into" (`project/Molecules.dc.html`, card 06). It
//! draws what has been typed and takes no input itself: the caller has the keyboard. The caret is
//! always at the end, and does not blink. In a follow-up step it says, in a chip, what is asked about.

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
pub const ICON: (Pixels, Pixels) = (foundations::ICON.usual, px(10.0));

/// Draws `typed`, or `placeholder` when nothing is. A `mark` typed before it, which chooses what is
/// listed, is muted (the card's "actions": the ">" in `{{c.muted}}`).
pub fn render(
    mark: Option<SharedString>,
    typed: impl Into<SharedString>,
    placeholder: impl Into<SharedString>,
    theme: &Theme,
) -> gpui::Div {
    let typed: SharedString = typed.into();
    let text = if typed.is_empty() && mark.is_none() {
        let placeholder = div()
            .ml(px(4.0))
            .text_color(theme.text_muted())
            .child(placeholder.into());
        div().child(caret(theme)).child(placeholder)
    } else {
        let mark = mark.map(|mark| div().flex_none().text_color(theme.text_muted()).child(mark));
        div()
            .children(mark)
            .child(being_typed(typed))
            .child(caret(theme))
    };
    around(None, text, theme)
}

/// What has been typed. The end is what is being typed, so it is the start that gives way.
fn being_typed(typed: SharedString) -> gpui::Div {
    div()
        .min_w(px(0.0))
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis_start()
        .child(typed)
}

/// Draws the input of a follow-up step, which asks about `step`, with `typed` after that.
pub fn render_step(
    step: impl Into<SharedString>,
    typed: impl Into<SharedString>,
    theme: &Theme,
) -> gpui::Div {
    // The card's "follow-up step": `padding: 3px 10px; white-space: nowrap`.
    let chip = div()
        .min_w(px(0.0))
        .truncate()
        .px(px(10.0))
        .py(px(3.0))
        .rounded(foundations::RADIUS_INNER)
        .bg(theme.fill_quiet())
        .text_size(foundations::UI_BODY.size)
        .text_color(theme.text_secondary())
        .child(step.into());
    let text = div().child(being_typed(typed.into())).child(caret(theme));
    around(Some(chip), text, theme)
}

pub(super) fn caret(theme: &Theme) -> gpui::Div {
    div()
        .flex_none()
        .w(CARET.0)
        .h(CARET.1)
        .ml(px(1.0))
        .bg(theme.session())
}

/// The icon, `chip` and `text`, and the key that closes the palette.
fn around(chip: Option<gpui::Div>, text: gpui::Div, theme: &Theme) -> gpui::Div {
    let (icon_size, gap) = ICON;
    let (around, below) = PADDING;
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
        .children(chip)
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
