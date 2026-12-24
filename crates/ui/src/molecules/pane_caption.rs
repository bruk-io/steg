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
//! # The one state the design does not draw
//!
//! Decided by the orchestrator standing in for the owner, on this task's own pull request:
//! the artifact's own "Pane caption" story never draws an active caption with its four
//! controls hidden - `.lv-cap.on .lv-ctl{display:flex}` ties them to `active` unconditionally,
//! and every row of the Sizes table draws them down to Compact's own close-only form. But
//! plan step 11 ("Each drawn pane's caption shows its title, directory and status, without
//! its control buttons") needs exactly that combination until step 17 wires the controls for
//! real ("no control is drawn before it works"). So `show_controls` below is an explicit prop
//! the artifact's own markup never names - **this is the one state this molecule draws that
//! the design itself does not**, labelled as such in the gallery rather than presented as
//! something the artifact shows.

use gpui::{IntoElement, Pixels, SharedString, div, prelude::*, px};

use crate::atoms::icon::{self, IconKind};
use crate::atoms::status::{self, Motion, Status};
use crate::foundations::{self, Theme};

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

/// The status bar's own fixed width (`status::bar`'s own module doc on why this is a
/// literal, not yet an exported foundations value).
const STATUS_BAR_WIDTH: Pixels = px(120.0);

/// Whether a caption this wide has room for its status.
#[must_use]
pub fn shows_status(width: Pixels) -> bool {
    matches!(breakpoint(width), Breakpoint::Full | Breakpoint::Regular)
}

pub fn render(
    title: impl Into<SharedString>,
    directory: Option<SharedString>,
    active: bool,
    status: Option<(Status, Motion)>,
    show_controls: bool,
    width: Pixels,
    theme: &Theme,
) -> impl IntoElement {
    let breakpoint = breakpoint(width);
    let controls_shown = active && show_controls;
    let (left_pad, right_pad) = if controls_shown {
        (14.0, 8.0)
    } else {
        (14.0, 14.0)
    };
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
    let mut row = div()
        .relative()
        .h(foundations::PANE_CAPTION)
        .w(width)
        .flex()
        .items_center()
        .gap(px(8.0))
        .pl(px(left_pad))
        .pr(px(right_pad))
        .text_size(foundations::UI_SMALL)
        .child(backdrop)
        .child(
            div()
                .text_color(theme.text())
                .font_weight(gpui::FontWeight(foundations::UI_BODY.weight_selected))
                .min_w(px(0.0))
                .truncate()
                .child(title.into()),
        );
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
    if controls_shown {
        let shown: &[IconKind] = if matches!(breakpoint, Breakpoint::Compact) {
            // "Dropped first: the directory, then the status bar, then split and fill.
            // Never the title or close." - compact keeps only the last control (close).
            &CONTROLS[3..]
        } else {
            &CONTROLS
        };
        for kind in shown {
            // Every control's own icon is 16px *except* close, which the artifact draws
            // at 14px inside the same 24px slot in every row this story shows it (the
            // "Try it" demo, every "Stories" example, and every row of the Sizes table) -
            // `tab.rs`'s own `slot_close` already reads this the same way for the
            // identical glyph; this function's own earlier version wrongly drew all four
            // at 16px.
            let icon_size = if matches!(kind, IconKind::Close) {
                px(14.0)
            } else {
                px(16.0)
            };
            row = row.child(
                div()
                    .flex_none()
                    .w(px(24.0))
                    .h(px(24.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon::render(*kind, icon_size, theme.text_secondary())),
            );
        }
    }
    row
}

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
}
