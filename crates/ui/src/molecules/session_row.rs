//! Session row: "One session in the side bar" (`project/Molecules.dc.html`, card "Session row").
//! A chevron, the name, and two slots at the right end, "so names never shift": the first for
//! the new tab button, on the open session only, and the second for the x that ends the session,
//! shown under the pointer or with keyboard focus. A row never shows a status. The caller says
//! how it stands, as for [`crate::molecules::tab`]. While the session is renamed its name field
//! takes the place of the name and of both slots.

use gpui::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, FontWeight, Hsla, IntoElement,
    MouseButton, MouseDownEvent, Pixels, SharedString, Window, div, prelude::*, px,
};

use crate::atoms::fill;
use crate::atoms::icon::{self, IconKind};
use crate::foundations::{self, Theme};
use crate::molecules::name_field;

/// Each of the two places at the right end (the card: `width: 22px; height: 22px`).
const SLOT: Pixels = px(22.0);

/// The chevron (the card: a 12px glyph, then `padding-right: 6px`).
const CHEVRON: Pixels = px(12.0);
const AFTER_CHEVRON: Pixels = foundations::SPACE[2];

/// The name of a closed session is this heavy, the open one's
/// `ui.body`'s selected weight (the card: `font-weight: 500` and `600`).
const CLOSED_WEIGHT: f32 = 500.0;

/// How wide the field is that takes the name's place in a row `width` wide: the rest of the row,
/// with no slot (`project/States.dc.html`, card "Renaming a tab or a session", "a session"). It
/// starts the field's own padding before the name, so the text stays where it was.
#[must_use]
pub fn field_width(width: Pixels) -> Pixels {
    let before_name = foundations::SPACE[3] + CHEVRON + AFTER_CHEVRON + foundations::SPACE[0];
    width - (before_name - name_field::PADDING) - foundations::SPACE[1]
}

/// Draws the row of the session `name`. The open session's row has the tint of the session's
/// colour, which is `theme`'s. `focus_ring` draws the ring outside the row and shows the x, as
/// keyboard focus does. With no `on_end` there is no x, and its place stays empty.
/// `over_slots` is laid over the two places, the new tab button's and the x's, whatever is in them.
/// `on_name_press` hears of the left button going down on the name, which is all of the row's
/// height from where the name starts to where the slots do. A `field`, [`field_width`] wide,
/// takes the place of the name and the slots.
#[expect(
    clippy::too_many_arguments,
    reason = "the row's own props, and what each of its three places to press does"
)]
pub fn render(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    open: bool,
    hovered: bool,
    pressed: bool,
    focus_ring: bool,
    focus_handle: FocusHandle,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_new_tab: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_end: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
    over_slots: [Option<AnyElement>; 2],
    on_name_press: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    field: Option<AnyElement>,
) -> impl IntoElement {
    // The open row keeps its tint under the pointer and while pressed: the card's `.lv-srow.on`
    // comes after `:hover` and `:active`.
    let background = if open {
        let (colour, opacity) = theme.tint();
        colour.opacity(opacity)
    } else if pressed {
        theme.fill_quiet()
    } else if hovered {
        theme.fill_hover()
    } else {
        theme.transparent()
    };
    let (chevron, weight) = if open {
        (IconKind::ChevronDown, foundations::UI_BODY.weight_selected)
    } else {
        (IconKind::ChevronRight, CLOSED_WEIGHT)
    };
    let new_tab = open.then(|| {
        let colour = if hovered {
            theme.text()
        } else {
            theme.text_muted()
        };
        control(
            "new-tab",
            IconKind::Plus,
            foundations::ICON.usual,
            colour,
            on_new_tab,
        )
    });
    let end = on_end.filter(|_| hovered || focus_ring).map(|on_end| {
        control(
            "end-session",
            IconKind::Close,
            foundations::ICON.close,
            theme.text_muted(),
            on_end,
        )
    });
    let [over_new_tab, over_end] = over_slots;
    let id = id.into();
    let row = div()
        .id(id.clone())
        .track_focus(&focus_handle)
        .cursor_pointer()
        .on_click(on_click)
        .flex_none()
        .h(foundations::NAV_SIDE.row_height)
        .w_full()
        .flex()
        .items_center()
        // The card: `gap: 2px; padding: 0 4px 0 8px`.
        .gap(foundations::SPACE[0])
        .pl(foundations::SPACE[3])
        .pr(foundations::SPACE[1])
        .rounded(foundations::RADIUS_INNER)
        .text_color(theme.text())
        .font_weight(FontWeight(weight))
        .focus_visible(|style| {
            style
                .border(foundations::FOCUS_RING.width)
                .border_color(theme.focus_ring_colour())
        })
        .child(
            div()
                .flex_none()
                // The field starts its own padding before where the name did.
                .pr(if field.is_some() {
                    AFTER_CHEVRON - name_field::PADDING
                } else {
                    AFTER_CHEVRON
                })
                .child(icon::render(chevron, CHEVRON, theme.text_muted())),
        );
    let row = match field {
        Some(field) => row.child(field),
        None => row
            .child(
                div()
                    .flex_grow(1.0)
                    .min_w(px(0.0))
                    .h_full()
                    .flex()
                    .items_center()
                    .on_mouse_down(MouseButton::Left, on_name_press)
                    .child(
                        div()
                            .flex_grow(1.0)
                            .min_w(px(0.0))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(name.into()),
                    ),
            )
            .child(slot(new_tab, over_new_tab))
            .child(slot(end, over_end)),
    };
    let row = fill::fading(id, row, background);
    if focus_ring {
        div()
            .p(foundations::FOCUS_RING.offset)
            .rounded(px(foundations::RADIUS_INNER.as_f32()
                + foundations::FOCUS_RING.corner_radius_addition.as_f32()))
            .border(foundations::FOCUS_RING.width)
            .border_color(theme.focus_ring_colour())
            .child(row)
            .into_any_element()
    } else {
        row.into_any_element()
    }
}

/// One of the two places at the right end, which keeps its room with nothing in it.
fn slot(control: Option<AnyElement>, over: Option<AnyElement>) -> gpui::Div {
    div()
        .flex_none()
        .relative()
        .size(SLOT)
        .children(control)
        .children(over)
}

/// A button inside the row: a press on it neither presses nor chooses the row.
fn control(
    id: &'static str,
    kind: IconKind,
    size: Pixels,
    colour: Hsla,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            on_click(event, window, cx);
        })
        .child(icon::render(kind, size, colour))
        .into_any_element()
}
