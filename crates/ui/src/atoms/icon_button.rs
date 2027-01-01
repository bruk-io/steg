//! Icon button (`project/Atoms.dc.html`, card 02): "A button that is only an icon." It has no
//! fill at rest, the hover fill under the pointer and the quiet fill while pressed, its icon
//! going from secondary to full-strength text with either. One that cannot be used "keeps its
//! place and goes muted".
//!
//! The state is given, not tracked here, for the reason [`crate::molecules::tab`] gives. The
//! card's keyboard focus is not drawn, since nothing needs it yet.

use gpui::{App, ClickEvent, ElementId, IntoElement, Pixels, Window, div, prelude::*};

use crate::atoms::fill;
use crate::atoms::icon::{self, IconKind};
use crate::foundations::{self, Theme};

/// How a button stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    AtRest,
    UnderPointer,
    Pressed,
    CannotBeUsed,
}

impl State {
    /// The state of a button that can be used.
    #[must_use]
    pub fn usable(hovered: bool, pressed: bool) -> Self {
        if pressed {
            Self::Pressed
        } else if hovered {
            Self::UnderPointer
        } else {
            Self::AtRest
        }
    }
}

/// The icon inside the button, at either of its sizes ("14px only for close", card 01).
fn icon_size(kind: IconKind) -> Pixels {
    match kind {
        IconKind::Close => foundations::ICON.close,
        IconKind::SplitVertical
        | IconKind::SplitHorizontal
        | IconKind::Expand
        | IconKind::Restore
        | IconKind::Plus
        | IconKind::Command
        | IconKind::Search
        | IconKind::Pane
        | IconKind::ChevronDown
        | IconKind::ChevronRight
        | IconKind::BarOnSide
        | IconKind::BarOnTop => foundations::ICON.usual,
    }
}

/// Draws `kind` as a button `size` square. One that cannot be used reports no click.
pub fn render(
    id: impl Into<ElementId>,
    kind: IconKind,
    size: Pixels,
    state: State,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let (background, colour) = match state {
        State::AtRest => (theme.transparent(), theme.text_secondary()),
        State::UnderPointer => (theme.fill_hover(), theme.text()),
        State::Pressed => (theme.fill_quiet(), theme.text()),
        State::CannotBeUsed => (theme.transparent(), theme.text_muted()),
    };
    let id = id.into();
    let button = div()
        .id(id.clone())
        .when(state != State::CannotBeUsed, |button| {
            button.cursor_pointer().on_click(on_click)
        })
        .flex_none()
        .size(size)
        .flex()
        .items_center()
        .justify_center()
        .rounded(foundations::RADIUS_INNER)
        .child(icon::render(kind, icon_size(kind), colour));
    fill::fading(id, button, background)
}
