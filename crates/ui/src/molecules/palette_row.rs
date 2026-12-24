//! Palette row: "One result in the command palette" (`project/Molecules.dc.html`, card 05). Every
//! row starts with an icon, so that none is out of line with the others.
//!
//! The state is given, for the reason [`crate::molecules::tab`] gives. The card's shortcut, in
//! place of the text at the right, is not drawn, since nothing needs it yet.

use gpui::{App, ClickEvent, ElementId, FontWeight, SharedString, Window};
use gpui::{div, prelude::*, px};

use crate::atoms::icon::{self, IconKind};
use crate::atoms::status::{self, Motion, Status};
use crate::foundations::{self, Theme};

/// How a row stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    AtRest,
    Selected,
    Pressed,
}

/// What a row says: its `title`, `sub` after it, and `right` at its far end.
pub struct Words {
    pub title: SharedString,
    pub sub: SharedString,
    pub right: SharedString,
}

/// Draws a row, starting with the ring for `status`, or the pane icon without one.
pub fn render(
    id: impl Into<ElementId>,
    status: Option<(Status, Motion)>,
    words: Words,
    state: State,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let background = match state {
        State::AtRest => theme.transparent(),
        State::Selected => theme.tint().0.opacity(theme.tint().1),
        State::Pressed => theme.fill_quiet(),
    };
    let lead = match status {
        Some((status, motion)) => status::ring(status, motion, theme).into_any_element(),
        None => icon::render(IconKind::Pane, px(16.0), theme.text_muted()).into_any_element(),
    };
    div()
        .id(id.into())
        .cursor_pointer()
        .on_click(on_click)
        .flex_none()
        .w_full()
        .h(foundations::PALETTE.row_height)
        .flex()
        .items_center()
        .gap(foundations::ROW_GAP.palette_row)
        // The card: `padding: 0 10px`.
        .px(px(10.0))
        .rounded(foundations::RADIUS_INNER)
        .bg(background)
        .text_color(theme.text())
        .child(div().flex_none().child(lead))
        .child(
            div()
                .min_w(px(0.0))
                .truncate()
                .font_weight(FontWeight(foundations::UI_BODY.weight_selected))
                .child(words.title),
        )
        .child(
            div()
                .flex_grow(1.0)
                .min_w(px(0.0))
                .truncate()
                .text_color(theme.text_secondary())
                .child(words.sub),
        )
        .child(
            div()
                .min_w(px(0.0))
                .truncate()
                .text_size(foundations::UI_SMALL)
                .text_color(theme.text_secondary())
                .child(words.right),
        )
}
