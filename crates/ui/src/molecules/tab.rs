//! Tab (doc-10's own page table: "The tab... under `DesignSystem.Molecules`";
//! `project/Molecules.dc.html`'s own "Tab" story, whose own first line names it exactly:
//! "One tab of the open session. The same part is used in the top bar and, indented, in the
//! side bar."). Built from [`crate::atoms::icon`] and [`crate::atoms::status`], holding no
//! state beyond the passing kind doc-17's molecule test allows (R119): `hovered`, `pressed`
//! and `selected` are explicit props here, not GPUI's own native `.hover()`/`.active()`
//! pseudo-states - this module's own doc below, "Why explicit state, not pointer tracking",
//! says why, and is this crate's own first interactive component, so the convention it
//! sets here is the one later components follow (the coordinator's own answer to this
//! task's question 1).
//!
//! # Why explicit state, not pointer tracking
//!
//! A real window can track a live pointer; a still picture cannot. R124 requires the
//! gallery to show every state "in light and in dark" - a fixed set of pictures, not a
//! recording of someone moving a mouse - so `hovered`/`pressed`/`selected` are ordinary
//! `bool` props a caller sets however it likes: a real entity's own `on_hover`/
//! `on_mouse_down` callback feeding its own `cx.notify()`-driven re-render (the pattern
//! this crate's first consumer, whenever it wires a live tab, follows), or the gallery
//! simply calling [`render`] once per state with the bool already decided. `focus_handle`
//! still drives GPUI's own real, native keyboard-focus tracking (`track_focus`,
//! `focus_visible`) - unlike hover and press, a keyboard-visible focus ring is something
//! GPUI itself distinguishes correctly from an ordinary click already (real keyboard
//! navigation works the moment this molecule is given a focus handle), so there is no
//! reason to re-derive it as a second, caller-tracked boolean the way hover and press are.

use gpui::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, IntoElement, MouseButton, MouseDownEvent,
    Pixels, SharedString, Window, div, prelude::*, px,
};

use crate::atoms::fill;
use crate::atoms::status::{self, Motion, Status};
use crate::foundations::{self, Theme};
use crate::molecules::name_field;

/// The right-end slot's own fixed width (`project/Molecules.dc.html`'s own "Tab" story,
/// Rules: "The right end of every tab is one slot, 22px wide, so nothing ever moves
/// sideways").
const SLOT: Pixels = foundations::TAB_SLOT;

/// Before the title, and after the slot (`project/App.dc.html`, the top bar's tabs:
/// `padding: 0 4px 0 12px`).
const PADDING_START: Pixels = foundations::SPACE[5];
const PADDING_END: Pixels = foundations::SPACE[1];

/// What a tab holds beside its title: a tab this much wider than its title shows all of it.
#[must_use]
pub fn around_title() -> Pixels {
    PADDING_START + foundations::ROW_GAP.tab + SLOT + PADDING_END
}

/// How wide the field is that takes the title's place in a tab `width` wide: the rest of the tab,
/// with no slot (`project/States.dc.html`, card "Renaming a tab or a session", "a tab, in the top
/// bar"). It starts the field's own padding before the title, so the text stays where it was.
#[must_use]
pub fn field_width(width: Pixels) -> Pixels {
    width - (PADDING_START - name_field::PADDING) - PADDING_END
}

/// [`field_width`] for a tab of the side bar, `width` wide, whose title starts further in (the
/// same card, "a tab, in the side bar").
#[must_use]
pub fn side_field_width(width: Pixels) -> Pixels {
    width - (foundations::NAV_SIDE.tab_indent - name_field::PADDING) - PADDING_END
}

/// Which bar a tab is drawn in.
#[derive(Clone, Copy)]
enum Form {
    /// In the top bar's track, this wide.
    Top(Pixels),
    /// A row of the side bar (`project/Organisms.dc.html`, "Bar, on the side"): as wide as the
    /// bar's rows, its title set in under the open session.
    Side,
}

/// Draws the tab in the top bar. `on_title_press` hears of the left button going down on the title, which is all
/// of the tab's height from where the title starts to where the slot does. `over_slot` is laid over the slot at its right end, where the close button is
/// drawn, for a caller that needs to know where that is. A `field`, [`field_width`] wide, takes
/// the place of the title and the slot while the tab is renamed.
#[expect(
    clippy::too_many_arguments,
    reason = "each argument is this molecule's own distinct prop, named in the artifact's \
              own prop table (`project/Molecules.dc.html`'s own \"Tab\" story) - the same \
              shape `terminal_element::terminal` already has precedent for in this \
              workspace"
)]
pub fn render(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    selected: bool,
    hovered: bool,
    pressed: bool,
    focus_ring: bool,
    status: Option<(Status, Motion)>,
    width: Pixels,
    focus_handle: FocusHandle,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_title_press: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    over_slot: Option<AnyElement>,
    field: Option<AnyElement>,
) -> impl IntoElement {
    draw(
        id.into(),
        title.into(),
        selected,
        hovered,
        pressed,
        focus_ring,
        status,
        Form::Top(width),
        focus_handle,
        theme,
        on_click,
        on_close,
        on_title_press,
        over_slot,
        field,
    )
}

/// Draws the tab in the side bar: as [`render`] does, with the same single slot at its right end,
/// but as wide as it is given room for, as high as a row of the side bar, and with
/// `nav.side`'s indent before the title. A `field` is [`side_field_width`] wide.
#[expect(
    clippy::too_many_arguments,
    reason = "the props of the top bar's tab, but for its width"
)]
pub fn render_side(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    selected: bool,
    hovered: bool,
    pressed: bool,
    focus_ring: bool,
    status: Option<(Status, Motion)>,
    focus_handle: FocusHandle,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_title_press: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    over_slot: Option<AnyElement>,
    field: Option<AnyElement>,
) -> impl IntoElement {
    draw(
        id.into(),
        title.into(),
        selected,
        hovered,
        pressed,
        focus_ring,
        status,
        Form::Side,
        focus_handle,
        theme,
        on_click,
        on_close,
        on_title_press,
        over_slot,
        field,
    )
}

#[expect(clippy::too_many_arguments, reason = "the two forms' shared props")]
fn draw(
    id: ElementId,
    title: SharedString,
    selected: bool,
    hovered: bool,
    pressed: bool,
    focus_ring: bool,
    status: Option<(Status, Motion)>,
    form: Form,
    focus_handle: FocusHandle,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_title_press: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    over_slot: Option<AnyElement>,
    field: Option<AnyElement>,
) -> impl IntoElement {
    let padding_start = match form {
        Form::Top(_) => PADDING_START,
        Form::Side => foundations::NAV_SIDE.tab_indent,
    };
    let (background, text_colour, weight) = if selected {
        (
            theme.fill_raised(),
            theme.text(),
            foundations::UI_BODY.weight_selected,
        )
    } else if pressed {
        (
            theme.fill_quiet(),
            theme.text_secondary(),
            foundations::UI_BODY.weight,
        )
    } else if hovered {
        (
            theme.fill_hover(),
            theme.text(),
            foundations::UI_BODY.weight,
        )
    } else {
        (
            theme.transparent(),
            theme.text_secondary(),
            foundations::UI_BODY.weight,
        )
    };
    // "A selected tab shows no ring. Its panes are in view and their headers already
    // carry the status. It has no permanent close button either: the pointer is on it
    // when you select it, and Cmd+W closes it." (same story, Rules) - so a selected tab's
    // slot is empty until the pointer is on it ("selected, under the pointer" draws the
    // close button).
    let slot: gpui::AnyElement = if hovered {
        icon::slot_close(theme.text_muted())
            .id("close")
            .cursor_pointer()
            // The button is inside the tab: a press on it neither presses nor selects the tab.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |event, window, cx| {
                cx.stop_propagation();
                on_close(event, window, cx);
            })
            .into_any_element()
    } else if let Some((status, motion)) = status.filter(|_| !selected) {
        // The ring is smaller than the slot it sits in.
        div()
            .w(SLOT)
            .h(SLOT)
            .flex()
            .items_center()
            .justify_center()
            .child(status::ring(status, motion, theme))
            .into_any_element()
    } else {
        div().w(SLOT).h(SLOT).into_any_element()
    };
    // Whether or not the close button is drawn in it, so its place is always the same.
    let slot = div().flex_none().relative().child(slot).children(over_slot);
    let tab = div()
        .id(id.clone())
        .track_focus(&focus_handle)
        .cursor_pointer()
        .on_click(on_click)
        .map(|tab| match form {
            Form::Top(width) => tab.h(foundations::NAV_TOP.tab_height).w(width),
            // A column short of room does not squeeze it, as it does not a session row.
            Form::Side => tab.flex_none().h(foundations::NAV_SIDE.row_height).w_full(),
        })
        .flex()
        .items_center()
        .gap(foundations::ROW_GAP.tab)
        .pl(if field.is_some() {
            padding_start - name_field::PADDING
        } else {
            padding_start
        })
        .pr(PADDING_END)
        .rounded(foundations::RADIUS_INNER)
        .text_color(text_colour)
        .font_weight(gpui::FontWeight(weight))
        // The real, live keyboard-focus ring: a border drawn on the tab's own box, no
        // offset wrapper - this module's own doc below (next comment) on why the
        // explicit `focus_ring` prop below draws the design's own offset form instead,
        // and this native path is a deliberate, simpler approximation of it for a real
        // window rather than the exact shape.
        .focus_visible(|style| {
            style
                .border(foundations::FOCUS_RING.width)
                .border_color(theme.focus_ring_colour())
        });
    let tab = match field {
        Some(field) => tab.child(field),
        None => tab
            .child(
                div()
                    .flex_grow(1.0)
                    .min_w(px(0.0))
                    .h_full()
                    .flex()
                    .items_center()
                    .on_mouse_down(MouseButton::Left, on_title_press)
                    .child(
                        div()
                            .flex_grow(1.0)
                            .min_w(px(0.0))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(title),
                    ),
            )
            .child(slot),
    };
    let tab = fill::fading(id, tab, background);
    // The still picture's own keyboard-focus ring (`foundations::FOCUS_RING`): a padded,
    // bordered wrapper outside the tab's own box, matching the artifact's own "keyboard
    // focus" story exactly (padding `focus_ring.offset`, a `focus_ring.width`-wide border
    // in the accent colour, corner radius widened by `focus_ring.corner_radius_addition`)
    // - drawn from the explicit `focus_ring` prop (this module's own top-level doc on why
    // a still picture needs one), since GPUI's own tree cannot grow an extra wrapping
    // parent from inside a style callback the way `.focus_visible()` above can only vary
    // this element's own style.
    if focus_ring {
        div()
            .p(foundations::FOCUS_RING.offset)
            .rounded(px(foundations::RADIUS_INNER.as_f32()
                + foundations::FOCUS_RING.corner_radius_addition.as_f32()))
            .border(foundations::FOCUS_RING.width)
            .border_color(theme.focus_ring_colour())
            .child(tab)
            .into_any_element()
    } else {
        tab.into_any_element()
    }
}

mod icon {
    use super::*;
    use crate::atoms::icon::{self as icons, IconKind};

    /// The close glyph the Tab's own slot shows once hovered or keyboard-focused, 14px -
    /// the same icon the Pane caption's own fourth control uses (`crate::atoms::icon`'s
    /// own doc on why it is one shape, reused).
    pub(super) fn slot_close(colour: gpui::Hsla) -> gpui::Div {
        div()
            .w(super::SLOT)
            .h(super::SLOT)
            .flex()
            .items_center()
            .justify_center()
            .child(icons::render(
                IconKind::Close,
                foundations::ICON.close,
                colour,
            ))
    }
}
