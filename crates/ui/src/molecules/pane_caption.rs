//! Pane caption (doc-10's own page table: "pane header"; `project/Molecules.dc.html`'s own
//! "Pane caption" story: "The strip along the top of a pane."). Built from
//! [`crate::atoms::icon`] and [`crate::atoms::status`], the same way [`crate::molecules::tab`]
//! is, and following that module's own convention for passing state where the design
//! actually draws one (`tab`'s own doc on why a caller-tracked `bool` prop, not GPUI's
//! native pointer tracking, is this crate's own choice for that).
//!
//! # What this molecule does not take, stated rather than invented
//!
//! No `hovered` prop: the artifact's own "Pane caption" story draws no hover state for the
//! caption at all (unlike the Tab, whose own "under the pointer" row is explicit) - adding
//! one anyway, with a value this crate invented, is exactly what this repository's own
//! `CLAUDE.md` warns against ("nothing visual is invented"). An earlier version of this
//! file did add one (`opacity(0.9)` on hover); removed once that cost was named on this
//! task's own pull request. If the design later draws a caption hover state, the prop
//! belongs here then, built from what the design actually shows.
//!
//! It takes no click and no focus either: the pane it belongs to is what a press focuses, the
//! caption included (`project/App.dc.html`, the `onClick` of the pane's own `section`).
//!
//! Its top corners are the pane's (`project/IconSet.dc.html`, "In place": `border-radius: 14px
//! 14px 0 0`), and its bottom ones square. The pages that draw it in a pane leave the rounding
//! to the pane, which clips it; GPUI's rounding does not clip a child, so the strip draws its
//! own.
//!
//! # Its controls
//!
//! "Four buttons", on the active caption only (`.lv-cap.on .lv-ctl{display:flex}`). This part
//! decides which of them there is room for; the caller draws each, as a
//! [`crate::atoms::icon_button`] of [`CONTROL_SIZE`], since it holds what the pointer is doing
//! to it. A control the caller has no action for is left out: none is drawn before it works.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{AnyElement, Bounds, IntoElement, Pixels, SharedString, canvas, div, prelude::*, px};

use crate::atoms::icon::{self, IconKind};
use crate::atoms::status::{self, Motion, Status};
use crate::foundations::{self, Theme};
use crate::molecules::palette_input;

/// The breakpoints `project/Molecules.dc.html`'s own "Pane caption" story names in its own
/// Sizes table, read directly rather than guessed. Computed from the caller's own available
/// width (`width`, this molecule's own prop) - never from a `div`'s own resolved layout size,
/// which this crate cannot read before paint (R118: a component is given plain values).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Breakpoint {
    /// "360px or wider": title, directory, status bar, four buttons.
    Full,
    /// "Under 360px": title, status bar, four buttons - drops the directory.
    Regular,
    /// "Under 260px": title and four buttons - drops the status bar too.
    Narrow,
    /// "Under 200px": title and close - drops split and fill.
    Compact,
}

/// The story's own four breakpoint widths, as a pure function of `width` - this task's own
/// unit tests exercise every branch below directly.
fn breakpoint(width: Pixels) -> Breakpoint {
    let width = width.as_f32();
    if width >= 360.0 {
        Breakpoint::Full
    } else if width >= 260.0 {
        Breakpoint::Regular
    } else if width >= 200.0 {
        Breakpoint::Narrow
    } else {
        Breakpoint::Compact
    }
}

/// The caption's own four controls, in the artifact's own left-to-right order
/// (`project/Molecules.dc.html`'s own "Pane caption" story markup) - `crate::atoms::icon`'s
/// own doc on why these are named for their shape, not an action this crate does not know.
const CONTROLS: [IconKind; 4] = [
    IconKind::SplitVertical,
    IconKind::SplitHorizontal,
    IconKind::Expand,
    IconKind::Close,
];

/// The side of a control ("24px in a pane caption", `project/Atoms.dc.html`, card 02).
pub const CONTROL_SIZE: Pixels = px(24.0);

/// The controls a caption this wide has room for: "Dropped first: the directory, then the
/// status bar, then split and fill. Never the title or close."
fn controls(breakpoint: Breakpoint) -> &'static [IconKind] {
    match breakpoint {
        Breakpoint::Full | Breakpoint::Regular | Breakpoint::Narrow => &CONTROLS,
        Breakpoint::Compact => &[IconKind::Close],
    }
}

/// The status bar's own fixed width (`status::bar`'s own module doc on why this is a
/// literal, not yet an exported foundations value).
const STATUS_BAR_WIDTH: Pixels = px(120.0);

/// Whether a caption this wide has room for its status.
#[must_use]
pub fn shows_status(width: Pixels) -> bool {
    matches!(breakpoint(width), Breakpoint::Full | Breakpoint::Regular)
}

/// Draws the caption. `control` is asked for each button an active one has room for.
pub fn render(
    title: impl Into<SharedString>,
    directory: Option<SharedString>,
    active: bool,
    status: Option<(Status, Motion)>,
    control: impl Fn(IconKind) -> Option<AnyElement>,
    width: Pixels,
    theme: &Theme,
) -> impl IntoElement {
    let breakpoint = breakpoint(width);
    let controls: Vec<AnyElement> = if active {
        let shown = controls(breakpoint).iter().copied();
        shown.filter_map(control).collect()
    } else {
        Vec::new()
    };
    let (left_pad, right_pad) = if controls.is_empty() {
        (14.0, 14.0)
    } else {
        (14.0, 8.0)
    };
    let mut row = strip(active, width, theme)
        .gap(GAP)
        .pl(px(left_pad))
        .pr(px(right_pad))
        .child(name(title.into(), theme));
    if matches!(breakpoint, Breakpoint::Full) {
        if let Some(directory) = directory {
            row = row.child(
                div()
                    // Takes only what the title leaves: "Dropped first: the directory".
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .text_color(theme.text_secondary())
                    .child(directory),
            );
        } else {
            row = row.child(div().flex_grow(1.0));
        }
    } else {
        row = row.child(div().flex_grow(1.0));
    }
    if let Some((status, motion)) = status.filter(|_| shows_status(width)) {
        row = row.child(div().flex_none().child(status::bar(
            status,
            motion,
            theme,
            STATUS_BAR_WIDTH,
        )));
    }
    // One group, its buttons touching (`project/App.dc.html`, the `span` round "Split right" to
    // "Close pane": `display: flex; align-items: center`, with no gap).
    row.when(!controls.is_empty(), |row| {
        row.child(div().flex_none().flex().items_center().children(controls))
    })
}

/// The empty strip and what is behind it.
fn strip(active: bool, width: Pixels, theme: &Theme) -> gpui::Div {
    // "The strip itself only ever says one thing: the active pane carries the ramp at
    // half strength." (same story, Rules) - `Theme::ramp`'s own `caption_opacity` (dark
    // 0.5, light 0.4) is exactly this "half strength", confirmed against the artifact's
    // own `ramp50` token (`project/Organisms.dc.html`'s own colour table: dark
    // `#a98cff80` = alpha `0x80`/255 ≈ 0.50; light `#7b5cf066` = `0x66`/255 ≈ 0.40 - the
    // same two numbers `Theme::ramp` already names). GPUI's own `Background` holds at
    // most two colour stops (`gpui::color::Background`'s own `colors: [LinearColorStop;
    // 2]`), so the ramp's own three stops (violet, pink, orange) are two adjacent
    // two-stop gradients, half the width each, not one three-stop gradient GPUI cannot
    // represent - the same band-by-band technique `status::bar`'s own running fill uses.
    let backdrop: gpui::AnyElement = if active {
        let ramp = theme.ramp();
        let half = |from: gpui::Hsla, to: gpui::Hsla| {
            div().flex_grow(1.0).h_full().bg(gpui::linear_gradient(
                90.0,
                gpui::linear_color_stop(from, 0.0).opacity(ramp.caption_opacity),
                gpui::linear_color_stop(to, 1.0).opacity(ramp.caption_opacity),
            ))
        };
        div()
            .absolute()
            .inset_0()
            .flex()
            .child(half(ramp.stops[0].1, ramp.stops[1].1).rounded_tl(foundations::RADIUS_SURFACE))
            .child(half(ramp.stops[1].1, ramp.stops[2].1).rounded_tr(foundations::RADIUS_SURFACE))
            .into_any_element()
    } else {
        div()
            .absolute()
            .inset_0()
            .rounded_t(foundations::RADIUS_SURFACE)
            .bg(theme.surface_pane())
            .into_any_element()
    };
    div()
        .relative()
        .h(foundations::PANE_CAPTION)
        .w(width)
        .flex()
        .items_center()
        .text_size(foundations::UI_SMALL)
        .child(backdrop)
}

/// The caption's title.
fn name(title: SharedString, theme: &Theme) -> gpui::Div {
    div()
        .text_color(theme.text())
        .font_weight(gpui::FontWeight(foundations::UI_BODY.weight_selected))
        .min_w(px(0.0))
        .truncate()
        .child(title)
}

/// The space at the strip's left, between its parts, and at its right with controls there
/// (`project/States.dc.html`, "Search in a pane": `gap: 8px; padding: 0 8px 0 14px`).
const GAP: Pixels = px(8.0);
const LEFT: Pixels = px(14.0);
const RIGHT: Pixels = px(8.0);

/// The search icon in the field (the same card: `width="14"`).
const FIELD_ICON: Pixels = px(14.0);

/// The least a field is, for its icon, its padding and a few letters. A caption with no room for
/// that and both buttons has only the one that closes it. The design draws none so narrow.
const NARROWEST_FIELD: Pixels = px(72.0);

/// What is said while nothing is typed (`project/App.dc.html`, "Find in this pane").
const PLACEHOLDER: &str = "Find";

/// Whether the next match button is drawn. The one that closes the field always is.
fn has_room_for_next(width: Pixels) -> bool {
    width >= LEFT + NARROWEST_FIELD + (GAP + CONTROL_SIZE) * 2.0 + RIGHT
}

/// Whether the title is drawn beside the field. It gives way first.
fn has_room_for_title(width: Pixels) -> bool {
    matches!(breakpoint(width), Breakpoint::Full)
}

/// Draws the caption of a pane that is being searched (`project/States.dc.html`, "Search in a
/// pane"): what is `typed`, the `count` of what it found, and the buttons for the next match and
/// for closing it. The directory, the status bar and the split buttons step aside. `place` is
/// given where the text is drawn, for an input method to put its own window by.
#[expect(
    clippy::too_many_arguments,
    reason = "each is a separate part of the strip, as `render`'s are"
)]
pub fn searching(
    title: impl Into<SharedString>,
    typed: impl Into<SharedString>,
    count: Option<SharedString>,
    next: AnyElement,
    close: AnyElement,
    place: Rc<Cell<Option<Bounds<Pixels>>>>,
    width: Pixels,
    theme: &Theme,
) -> impl IntoElement {
    let typed = typed.into();
    let caret = palette_input::caret(theme).h(FIELD_CARET);
    let text = if typed.is_empty() {
        let placeholder = div()
            .ml(px(4.0))
            .text_color(theme.text_muted())
            .child(PLACEHOLDER);
        div().child(caret).child(placeholder)
    } else {
        // The end is what is being typed, so it is the start that gives way.
        let typed = div()
            .min_w(px(0.0))
            .whitespace_nowrap()
            .overflow_hidden()
            .text_ellipsis_start()
            .child(typed);
        div().child(typed).child(caret)
    };
    let field = div()
        .flex_1()
        .min_w(px(0.0))
        .h(FIELD_HEIGHT)
        .flex()
        .items_center()
        .gap(GAP)
        .px(GAP)
        .rounded(foundations::RADIUS_INNER)
        .bg(theme.surface_ground())
        .text_color(theme.text())
        .child(div().flex_none().child(icon::render(
            IconKind::Search,
            FIELD_ICON,
            theme.text_muted(),
        )))
        .child(
            text.relative()
                .flex_1()
                .min_w(px(24.0))
                .flex()
                .items_center()
                .child(
                    canvas(
                        move |bounds, _, _| place.set(Some(bounds)),
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                ),
        )
        .children(count.map(|count| {
            div()
                .min_w(px(0.0))
                .truncate()
                .text_color(theme.text_muted())
                .child(count)
        }));
    strip(true, width, theme)
        .gap(GAP)
        .pl(LEFT)
        .pr(RIGHT)
        .overflow_hidden()
        .children(has_room_for_title(width).then(|| name(title.into(), theme).max_w(width / 3.0)))
        .child(field)
        .children(has_room_for_next(width).then_some(next))
        .child(close)
}

/// The field's height (the same card: `height: 22px`).
const FIELD_HEIGHT: Pixels = px(22.0);
/// Its caret's. The card draws none.
const FIELD_CARET: Pixels = px(14.0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_at_the_storys_own_threshold() {
        assert_eq!(breakpoint(px(360.0)), Breakpoint::Full);
        assert_eq!(breakpoint(px(500.0)), Breakpoint::Full);
    }

    #[test]
    fn regular_just_under_full() {
        assert_eq!(breakpoint(px(359.0)), Breakpoint::Regular);
        assert_eq!(breakpoint(px(260.0)), Breakpoint::Regular);
    }

    #[test]
    fn narrow_just_under_regular() {
        assert_eq!(breakpoint(px(259.0)), Breakpoint::Narrow);
        assert_eq!(breakpoint(px(200.0)), Breakpoint::Narrow);
    }

    #[test]
    fn compact_below_narrow() {
        assert_eq!(breakpoint(px(199.0)), Breakpoint::Compact);
        assert_eq!(breakpoint(px(0.0)), Breakpoint::Compact);
    }

    #[test]
    fn only_a_compact_caption_drops_controls_and_it_keeps_close() {
        assert_eq!(controls(Breakpoint::Narrow), CONTROLS);
        assert_eq!(controls(Breakpoint::Compact), [IconKind::Close]);
    }

    #[test]
    fn the_title_gives_way_to_the_field_before_the_next_button_does() {
        assert!(has_room_for_title(px(360.0)) && has_room_for_next(px(360.0)));
        assert!(!has_room_for_title(px(359.0)) && has_room_for_next(px(359.0)));
        assert!(!has_room_for_next(px(150.0)));
    }
}
