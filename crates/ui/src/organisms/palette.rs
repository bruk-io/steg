//! Command palette: "One box for going somewhere, running an action, and answering what an action
//! asks" (`project/Organisms.dc.html`, card 05), over a scrim that covers the window.
//!
//! It owns where the box is, how it gives way in a small window, and that nothing under it hears
//! the pointer. What is in the list is the caller's.

use gpui::{
    AnyElement, App, Bounds, ClickEvent, IntoElement, Pixels, ScrollHandle, SharedString, Size,
    Window, div, point, prelude::*, px, relative, size,
};

use crate::atoms::outline::{self, Around};
use crate::foundations::{self, Theme};

/// The space kept clear at each side in a window too narrow for the box, and the most of the
/// window's height it takes (`docs/spec/doc-10`, "not yet confirmed").
const CLEAR: Pixels = px(40.0);
const MOST_OF_THE_HEIGHT: f32 = 0.6;

/// Where the box may be in a window `viewport` large. It is only as high as what it holds.
#[must_use]
pub fn area(viewport: Size<Pixels>) -> Bounds<Pixels> {
    let layout = foundations::OVERLAY_LAYOUT;
    let width = layout.width.min(viewport.width - CLEAR * 2.0).max(px(0.0));
    Bounds::new(
        point((viewport.width - width) / 2.0, layout.top_offset),
        size(width, viewport.height * MOST_OF_THE_HEIGHT),
    )
}

/// Draws `input` over `list` over `footer`. `scroll` is the list's own, and counts each item of
/// it. The first part of `footer` takes the room the others leave. `on_outside` hears a click on the scrim.
pub fn render(
    input: impl IntoElement,
    list: Vec<AnyElement>,
    scroll: &ScrollHandle,
    footer: impl IntoIterator<Item = SharedString>,
    viewport: Size<Pixels>,
    theme: &Theme,
    on_outside: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Div {
    let area = area(viewport);
    let scrim = theme.scrim();
    let list = div()
        .id("palette-list")
        .min_h(px(0.0))
        .overflow_y_scroll()
        .track_scroll(scroll)
        .flex()
        .flex_col()
        // `project/App.dc.html`, `{{pal.on}}`: `gap: 2px; padding: 6px`.
        .gap(px(2.0))
        .p(px(6.0))
        .children(list);
    let footer = footer.into_iter().enumerate();
    let footer = footer.map(|(place, part)| {
        div()
            // A sentence too long for one line goes on to the next, and the hints stay whole.
            .when(place == 0, |part| part.flex_1().min_w(px(0.0)))
            .when(place > 0, |part| part.flex_none().whitespace_nowrap())
            .child(part)
    });
    let footer = div()
        .flex_none()
        .flex()
        .items_center()
        // The same passage: `gap: 14px; padding: 6px 16px 12px 16px`.
        .gap(px(14.0))
        .pt(px(6.0))
        .px(px(16.0))
        .pb(px(12.0))
        .text_size(foundations::UI_SMALL)
        .text_color(theme.text_muted())
        .children(footer);
    let palette = div()
        .absolute()
        .left(area.origin.x)
        .top(area.origin.y)
        .w(area.size.width)
        .max_h(area.size.height)
        .occlude()
        .overflow_hidden()
        .flex()
        .flex_col()
        .rounded(foundations::RADIUS_SURFACE)
        .bg(theme.surface_overlay())
        .text_size(foundations::UI_BODY.size)
        // `project/App.dc.html`, the page's own `line-height: 1.4`, which nothing in the box changes.
        .line_height(relative(1.4))
        .text_color(theme.text())
        .child(input)
        .child(list)
        .child(footer)
        .children(outline::render(
            Around::Surface,
            foundations::RADIUS_SURFACE,
            theme,
        ));
    div()
        .absolute()
        .top_0()
        .left_0()
        .w(viewport.width)
        .h(viewport.height)
        .child(
            div()
                .id("palette-scrim")
                .absolute()
                .size_full()
                .occlude()
                .bg(scrim.colour.opacity(scrim.opacity))
                .on_click(on_outside),
        )
        .child(palette)
}

#[cfg(test)]
mod tests {
    use gpui::{px, size};

    use super::area;

    #[test]
    fn the_box_is_centred_and_keeps_clear_of_a_narrow_windows_sides() {
        let wide = area(size(px(1440.0), px(900.0)));
        assert_eq!(
            (wide.origin.x, wide.size),
            (px(400.0), size(px(640.0), px(540.0)))
        );
        let narrow = area(size(px(600.0), px(900.0)));
        assert_eq!((narrow.origin.x, narrow.size.width), (px(40.0), px(520.0)));
    }
}
