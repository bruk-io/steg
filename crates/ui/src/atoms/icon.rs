//! Icons (doc-10's own `DesignSystem.Atoms` row: "The icons") - one glyph each, drawn at a
//! fixed 16-unit viewBox scaled to whatever pixel size the caller asks for, taking only a
//! colour and that size: no state, no say in where it is placed (doc-17's own atom test).
//!
//! Every shape below is the artifact's own SVG path data (`project/Molecules.dc.html`'s
//! "Pane caption" and "Tab" stories), transcribed stroke-for-stroke or rect-for-rect -
//! never invented (this repository's own `CLAUDE.md`: "a value taken from the artifact's
//! markup is cited to the passage it came from"). This crate knows nothing of what a control
//! *does* (R118) - [`IconKind`] names each glyph the way the artifact's own markup does
//! ("the two-bar split shape"), never by an action ("split the pane"), since which action a
//! caption's own control triggers is the app's business, decided when it is wired (plan step
//! 17), not this atom's.

use gpui::{Bounds, Hsla, IntoElement, Pixels, canvas, div, fill, point, prelude::*, px};

/// The glyphs this crate draws. The first four are what its first two molecules need. `a-window-to-work-in` task 12's
/// own departure: plan step 17 confirms at minimum a split and a close are among the pane
/// caption's own four controls "before assuming the other two" - this names all four the
/// artifact's own "Pane caption" story already draws, since the molecule draws what the
/// design draws (the orchestrator's own answer, this task's pull request), not only the two
/// the plan was already sure of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    /// Two rounded bars side by side, the left at 35% strength - the caption's own first
    /// control.
    SplitVertical,
    /// Two rounded bars stacked, the top at 35% strength - the caption's own second
    /// control.
    SplitHorizontal,
    /// Two right-angle corner strokes pointing away from each other - the caption's own
    /// third control.
    Expand,
    /// An X, two crossing strokes - the caption's own fourth control, and the Tab's own
    /// close glyph (`lv-b` in the artifact's markup): one shape, reused wherever the
    /// artifact reuses it.
    Close,
    /// Two crossed strokes: "New tab, new session." (`project/IconSet.dc.html`).
    Plus,
}

/// A rounded rectangle at the glyph's own 16-unit coordinates, scaled by `scale` (the
/// caller's own pixel size divided by 16) - the two bars of [`IconKind::SplitVertical`] and
/// [`IconKind::SplitHorizontal`] are each one of these, nothing more.
fn bar(x: f32, y: f32, w: f32, h: f32, scale: f32, colour: Hsla, dim: bool) -> impl IntoElement {
    div()
        .absolute()
        .left(px(x * scale))
        .top(px(y * scale))
        .w(px(w * scale))
        .h(px(h * scale))
        .rounded(px(2.5 * scale))
        .bg(colour)
        .when(dim, |this| this.opacity(0.35))
}

/// [`IconKind::SplitVertical`]/[`IconKind::SplitHorizontal`]: two bars, one dim - a plain
/// pair of positioned `div`s, never `canvas`, since both shapes are axis-aligned rectangles
/// with no diagonal or curved stroke to paint.
fn split(size: Pixels, colour: Hsla, vertical: bool) -> impl IntoElement {
    let scale = size.as_f32() / 16.0;
    let (dim, solid) = if vertical {
        (
            bar(1.5, 2.5, 6.0, 11.0, scale, colour, true),
            bar(8.5, 2.5, 6.0, 11.0, scale, colour, false),
        )
    } else {
        (
            bar(1.5, 2.0, 13.0, 5.5, scale, colour, true),
            bar(1.5, 8.5, 13.0, 5.5, scale, colour, false),
        )
    };
    div().relative().w(size).h(size).child(dim).child(solid)
}

/// [`IconKind::Close`]/[`IconKind::Expand`]/[`IconKind::Plus`]: a handful of straight strokes, painted through
/// `canvas` the same way `terminal_element::terminal` already paints this crate's one other
/// vector shape (that function's own doc on why `canvas` and not a styled `div`) - round
/// caps and joins, matching the artifact's own `stroke-linecap="round" stroke-linejoin=
/// "round"`, stroke width 2 in the glyph's own 16-unit space. GPUI strokes a path with square
/// ends and exports no way to ask for round ones, so each end gets a disc as wide as the line.
fn stroked(size: Pixels, colour: Hsla, segments: Vec<[(f32, f32); 2]>) -> impl IntoElement {
    div().w(size).h(size).child(canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, (), window, _cx| {
            let scale = bounds.size.width.as_f32() / 16.0;
            let to_point = |(x, y): (f32, f32)| bounds.origin + point(px(x * scale), px(y * scale));
            let mut builder = gpui::PathBuilder::stroke(px(2.0 * scale));
            for [from, to] in &segments {
                builder.move_to(to_point(*from));
                builder.line_to(to_point(*to));
            }
            if let Ok(path) = builder.build() {
                window.paint_path(path, colour);
            }
            let radius = px(scale);
            for end in segments.iter().flatten() {
                let corner = to_point(*end) - point(radius, radius);
                let disc = Bounds::new(corner, gpui::size(radius * 2.0, radius * 2.0));
                window.paint_quad(fill(disc, colour).corner_radii(radius));
            }
        },
    ))
}

/// Draws `kind` at `size` (square) in `colour` - the one entry point every caller of this
/// atom uses, `IconKind`'s own variants each reading their colour from the theme in
/// force the same way the rest of this crate does (R123), through whatever the caller
/// already resolved, since this atom is given a plain `Hsla`, not a `Theme` (R118: a
/// component decides nothing of its own, including which of a theme's named colours a
/// control's icon takes - callers differ: a caption's controls are always `ink2`, a tab's
/// close glyph is `muted` at rest and `ink2`/`ink` once the slot shows it, per the Tab
/// story's own states).
pub fn render(kind: IconKind, size: Pixels, colour: Hsla) -> impl IntoElement {
    match kind {
        IconKind::SplitVertical => split(size, colour, true).into_any_element(),
        IconKind::SplitHorizontal => split(size, colour, false).into_any_element(),
        IconKind::Expand => stroked(
            size,
            colour,
            vec![
                [(9.5, 3.5), (12.5, 3.5)],
                [(12.5, 3.5), (12.5, 6.5)],
                [(12.5, 3.5), (9.0, 7.0)],
                [(6.5, 12.5), (3.5, 12.5)],
                [(3.5, 12.5), (3.5, 9.5)],
                [(3.5, 12.5), (7.0, 9.0)],
            ],
        )
        .into_any_element(),
        IconKind::Close => stroked(
            size,
            colour,
            vec![[(4.5, 4.5), (11.5, 11.5)], [(11.5, 4.5), (4.5, 11.5)]],
        )
        .into_any_element(),
        IconKind::Plus => stroked(
            size,
            colour,
            vec![[(8.0, 3.5), (8.0, 12.5)], [(3.5, 8.0), (12.5, 8.0)]],
        )
        .into_any_element(),
    }
}
