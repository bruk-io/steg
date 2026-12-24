//! Icon button (`project/Atoms.dc.html`, card 02): "A button that is only an icon." It has no
//! fill at rest, the hover fill under the pointer and the quiet fill while pressed, its icon
//! going from secondary to full-strength text with either.
//!
//! `hovered` and `pressed` are given, not tracked here, for the reason
//! [`crate::molecules::tab`] gives. Two of the card's states are not drawn, since nothing
//! needs them yet: keyboard focus, and a button that cannot be used.

use gpui::{App, ClickEvent, ElementId, IntoElement, Pixels, Window, div, prelude::*, px};

use crate::atoms::icon::{self, IconKind};
use crate::foundations::{self, Theme};

/// The icon inside the button, at either of its sizes ("14px only for close", card 01).
const ICON: Pixels = px(16.0);

/// Draws `kind` as a button `size` square.
pub fn render(
    id: impl Into<ElementId>,
    kind: IconKind,
    size: Pixels,
    hovered: bool,
    pressed: bool,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let (background, colour) = if pressed {
        (theme.fill_quiet(), theme.text())
    } else if hovered {
        (theme.fill_hover(), theme.text())
    } else {
        (theme.transparent(), theme.text_secondary())
    };
    div()
        .id(id.into())
        .cursor_pointer()
        .on_click(on_click)
        .flex_none()
        .size(size)
        .flex()
        .items_center()
        .justify_center()
        .rounded(foundations::RADIUS_INNER)
        .bg(background)
        .child(icon::render(kind, ICON, colour))
}
