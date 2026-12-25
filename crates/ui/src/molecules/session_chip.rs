//! Session chip: "One closed session in the top bar" (`project/Molecules.dc.html`, "Session
//! chip"). It has no status and no colour of its own. The caller says whether the pointer is on
//! it, as for [`crate::molecules::tab`].

use gpui::{
    App, ClickEvent, ElementId, FocusHandle, IntoElement, Pixels, SharedString, Window, div,
    prelude::*, px,
};

use crate::atoms::fill;
use crate::atoms::outline::{self, Around};
use crate::foundations::{self, Theme};

/// The space either side of the name (the same card: `padding: 0 12px`).
pub const PADDING: Pixels = px(12.0);

/// Draws `name`, whole or already shortened, in a chip `width` wide with [`PADDING`] in it.
#[expect(
    clippy::too_many_arguments,
    reason = "the chip's own props, and what a click on it does"
)]
pub fn render(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    hovered: bool,
    pressed: bool,
    width: Pixels,
    focus_handle: FocusHandle,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let (background, text_colour) = if pressed {
        (theme.fill_quiet(), theme.text())
    } else if hovered {
        (theme.fill_raised(), theme.text())
    } else {
        (theme.fill_pane(), theme.text_secondary())
    };
    let id = id.into();
    let chip = div()
        .id(id.clone())
        .track_focus(&focus_handle)
        .cursor_pointer()
        .on_click(on_click)
        .flex_none()
        // As high as the track beside it (34px).
        .h(foundations::NAV_TOP.tab_height + foundations::TRACK_LAYOUT.inset * 2.0)
        .w(width)
        .flex()
        .items_center()
        .px(PADDING)
        .rounded(foundations::RADIUS_TRACK)
        .text_color(text_colour)
        .focus_visible(|style| {
            style
                .border(foundations::FOCUS_RING.width)
                .border_color(theme.focus_ring_colour())
        })
        .child(
            div()
                .flex_grow(1.0)
                .min_w(px(0.0))
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(name.into()),
        )
        .children(outline::render(
            Around::Surface,
            foundations::RADIUS_TRACK,
            theme,
        ));
    fill::fading(id, chip, background)
}
