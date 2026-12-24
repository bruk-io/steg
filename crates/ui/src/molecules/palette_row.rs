//! Palette row: "One result in the command palette" (`project/Molecules.dc.html`, card 05). A
//! place starts with an icon and an action with its title, so that no row is out of line with the
//! others of its list.
//!
//! The state is given, for the reason [`crate::molecules::tab`] gives. The card's
//! action from a plugin is not drawn, since nothing needs it yet.

use gpui::{App, ClickEvent, ElementId, FontWeight, Hsla, IntoElement, SharedString, Window};
use gpui::{div, prelude::*, px};

use crate::atoms::fill;
use crate::atoms::icon::{self, IconKind};
use crate::atoms::key_cap;
use crate::atoms::status::{self, Motion, Status};
use crate::atoms::swatch;
use crate::foundations::{self, Theme};

/// How a row stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    AtRest,
    Selected,
    Pressed,
}

/// What a row stands for, and what it says beside its title.
pub enum Kind {
    /// It starts with the ring for `status`, or the pane icon without one. `place` is after the
    /// title, and `folder` at the far end.
    Place {
        status: Option<(Status, Motion)>,
        place: SharedString,
        folder: SharedString,
    },
    /// Its shortcut, if it has one, is in a cap at the far end, and `hint` after that.
    Action {
        keys: Option<SharedString>,
        hint: SharedString,
    },
    /// Something to choose at a follow-up step, in the weight of a place, and `note` at the far end
    /// (`project/Organisms.dc.html`, card 05, "follow-up step"). A colour starts with its swatch.
    Choice {
        swatch: Option<Hsla>,
        note: SharedString,
    },
    /// An answer to a question. What it does is at the far end. Only the safe one is in the weight
    /// of a place, selected or not (`project/App.dc.html`, `app.pal.step === 'close'`).
    Answer {
        is_safe: bool,
        consequence: SharedString,
    },
}

/// Draws a row called `title`.
pub fn render(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    kind: Kind,
    state: State,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let background = match state {
        State::AtRest => theme.transparent(),
        State::Selected => theme.tint().0.opacity(theme.tint().1),
        State::Pressed => theme.fill_quiet(),
    };
    let weights = foundations::UI_BODY;
    let (lead, weight, sub, keys, right) = match kind {
        Kind::Place {
            status,
            place,
            folder,
        } => {
            let lead = match status {
                Some((status, motion)) => status::ring(status, motion, theme).into_any_element(),
                None => icon::render(IconKind::Pane, foundations::ICON.usual, theme.text_muted())
                    .into_any_element(),
            };
            (Some(lead), weights.weight_selected, place, None, folder)
        }
        // The card gives an action the weight of plain text.
        Kind::Action { keys, hint } => (None, weights.weight, SharedString::default(), keys, hint),
        Kind::Choice { swatch, note } => {
            let lead = swatch.map(|colour| swatch::render(colour).into_any_element());
            let weight = weights.weight_selected;
            (lead, weight, SharedString::default(), None, note)
        }
        Kind::Answer {
            is_safe,
            consequence,
        } => {
            let weight = if is_safe {
                weights.weight_selected
            } else {
                weights.weight
            };
            (None, weight, SharedString::default(), None, consequence)
        }
    };
    let id = id.into();
    let row = div()
        .id(id.clone())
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
        .text_color(theme.text())
        .children(lead.map(|lead| div().flex_none().child(lead)))
        .child(
            div()
                .min_w(px(0.0))
                .truncate()
                .font_weight(FontWeight(weight))
                .child(title.into()),
        )
        .child(
            div()
                .flex_grow(1.0)
                .min_w(px(0.0))
                .truncate()
                .text_color(theme.text_secondary())
                .child(sub),
        )
        .children(keys.map(|keys| key_cap::render(keys, theme)))
        // Drawn with nothing in it too, as the card does: the gap before it is part of the row.
        .child(
            div()
                .min_w(px(0.0))
                .truncate()
                .text_size(foundations::UI_SMALL)
                .text_color(theme.text_secondary())
                .child(right),
        );
    fill::fading(id, row, background)
}
