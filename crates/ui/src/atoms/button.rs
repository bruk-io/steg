//! Button (`project/Atoms.dc.html`, card 03): "A button with a word on it", after an icon and
//! before the [`key_cap`] of the key that does the same, if there is one. It has the raised fill
//! at rest, the quiet one under the pointer and the outline colour while pressed.
//!
//! The state is given, as for [`icon_button`](crate::atoms::icon_button). The card's keyboard
//! focus is not drawn, since nothing needs it yet.

use gpui::{App, ClickEvent, ElementId, IntoElement, SharedString, Window, div, prelude::*, px};

use crate::atoms::fill;
use crate::atoms::icon::{self, IconKind};
use crate::atoms::icon_button::State;
use crate::atoms::key_cap;
use crate::foundations::{self, Theme};

/// Draws a button that says `label`. One that cannot be used reports no click.
pub fn render(
    id: impl Into<ElementId>,
    kind: IconKind,
    label: impl Into<SharedString>,
    keys: Option<SharedString>,
    state: State,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let (background, colour) = match state {
        State::AtRest => (theme.surface_raised(), theme.text_secondary()),
        State::UnderPointer => (theme.fill_quiet(), theme.text()),
        State::Pressed => (theme.outline(), theme.text()),
        State::CannotBeUsed => (theme.surface_raised(), theme.text_muted()),
    };
    let id = id.into();
    let button = div()
        .id(id.clone())
        .when(state != State::CannotBeUsed, |button| {
            button.cursor_pointer().on_click(on_click)
        })
        .flex_none()
        .flex()
        .items_center()
        // The card: `gap: 8px; padding: 8px 12px 8px 8px`, and a 16px icon.
        .gap(px(8.0))
        .p(px(8.0))
        .pr(px(12.0))
        .rounded(foundations::RADIUS_INNER)
        .text_size(foundations::UI_BODY.size)
        .text_color(colour)
        .child(icon::render(kind, foundations::ICON.usual, colour))
        .child(label.into())
        .children(keys.map(|keys| key_cap::render(keys, theme)));
    fill::fading(id, button, background)
}
