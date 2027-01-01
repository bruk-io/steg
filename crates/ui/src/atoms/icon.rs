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

use crate::foundations::ICON_QUIET;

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
    /// The two corners of [`IconKind::Expand`] turned inwards: "Back to the split layout."
    /// (`project/IconSet.dc.html`, "Restore").
    Restore,
    /// An X, two crossing strokes - the caption's own fourth control, and the Tab's own
    /// close glyph (`lv-b` in the artifact's markup): one shape, reused wherever the
    /// artifact reuses it.
    Close,
    /// Two crossed strokes: "New tab, new session." (`project/IconSet.dc.html`).
    Plus,
    /// A square with a loop at each corner, the command key's own sign: "Command palette" (the
    /// same page, as are the two below).
    Command,
    /// A circle and a handle.
    Search,
    /// A pane at 35% strength with a prompt in it.
    Pane,
    /// Two strokes pointing down: "Open" (the same page), and "Next match"
    /// (`project/States.dc.html`, "Search in a pane").
    ChevronDown,
    /// A chevron pointing right: a closed session's row (`project/Molecules.dc.html`, "Session
    /// row", whose path this is).
    ChevronRight,
    /// A window with its left part filled: "Bar on the side" (`project/IconSet.dc.html`).
    BarOnSide,
    /// A window with its top part filled: "Bar on top" (the same page).
    BarOnTop,
}

/// A rounded rectangle at the glyph's own 16-unit coordinates, scaled by `scale` (the
/// caller's own pixel size divided by 16) - the two bars of [`IconKind::SplitVertical`] and
/// [`IconKind::SplitHorizontal`] are each one of these, nothing more.
fn bar(x: f32, y: f32, w: f32, h: f32, scale: f32, colour: Hsla, dim: bool) -> gpui::Div {
    div()
        .absolute()
        .left(px(x * scale))
        .top(px(y * scale))
        .w(px(w * scale))
        .h(px(h * scale))
        .rounded(px(2.5 * scale))
        .bg(colour)
        .when(dim, |this| this.opacity(ICON_QUIET))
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

/// A handful of straight strokes `width` thick, painted through
/// `canvas` the same way `terminal_element::terminal` already paints this crate's one other
/// vector shape (that function's own doc on why `canvas` and not a styled `div`) - round
/// caps and joins, matching the artifact's own `stroke-linecap="round" stroke-linejoin=
/// "round"`, `width` in the glyph's own 16-unit space. GPUI strokes a path with square
/// ends and exports no way to ask for round ones, so each end gets a disc as wide as the line.
fn stroked(size: Pixels, colour: Hsla, width: f32, segments: Vec<[(f32, f32); 2]>) -> gpui::Div {
    div().w(size).h(size).child(canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, (), window, _cx| {
            let scale = bounds.size.width.as_f32() / 16.0;
            let to_point = |(x, y): (f32, f32)| bounds.origin + point(px(x * scale), px(y * scale));
            let mut builder = gpui::PathBuilder::stroke(px(width * scale));
            for [from, to] in &segments {
                builder.move_to(to_point(*from));
                builder.line_to(to_point(*to));
            }
            if let Ok(path) = builder.build() {
                window.paint_path(path, colour);
            }
            let radius = px(width * scale / 2.0);
            for end in segments.iter().flatten() {
                let corner = to_point(*end) - point(radius, radius);
                let disc = Bounds::new(corner, gpui::size(radius * 2.0, radius * 2.0));
                window.paint_quad(fill(disc, colour).corner_radii(radius));
            }
        },
    ))
}

/// [`IconKind::Command`]: `M6 6h4v4H6z` and, at each corner, a loop of radius 1.5 from one side
/// of the square round to the other, all 1.5 thick. Each part is closed, so it has no ends to
/// round.
fn command(size: Pixels, colour: Hsla) -> gpui::Div {
    // Where each loop starts at a corner, and where its arc runs from and to.
    const LOOPS: [[(f32, f32); 3]; 4] = [
        [(6.0, 6.0), (4.5, 6.0), (6.0, 4.5)],
        [(10.0, 6.0), (10.0, 4.5), (11.5, 6.0)],
        [(10.0, 10.0), (11.5, 10.0), (10.0, 11.5)],
        [(6.0, 10.0), (6.0, 11.5), (4.5, 10.0)],
    ];
    div().w(size).h(size).child(canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let scale = bounds.size.width.as_f32() / 16.0;
            let at = |(x, y): (f32, f32)| bounds.origin + point(px(x * scale), px(y * scale));
            let mut builder = gpui::PathBuilder::stroke(px(1.5 * scale));
            builder.move_to(at((6.0, 6.0)));
            for corner in [(10.0, 6.0), (10.0, 10.0), (6.0, 10.0)] {
                builder.line_to(at(corner));
            }
            builder.close();
            let radius = px(1.5 * scale);
            for [corner, from, to] in LOOPS {
                builder.move_to(at(corner));
                builder.line_to(at(from));
                builder.arc_to(point(radius, radius), px(0.0), true, true, at(to));
                builder.close();
            }
            if let Ok(path) = builder.build() {
                window.paint_path(path, colour);
            }
        },
    ))
}

/// [`IconKind::Search`]: a circle of radius 4 about (7, 7) and a handle, both 2 thick.
fn search(size: Pixels, colour: Hsla) -> gpui::Div {
    let scale = size.as_f32() / 16.0;
    let handle = stroked(size, colour, 2.0, vec![[(10.2, 10.2), (13.5, 13.5)]]);
    div()
        .relative()
        .w(size)
        .h(size)
        .child(
            div()
                .absolute()
                .left(px(2.0 * scale))
                .top(px(2.0 * scale))
                .size(px(10.0 * scale))
                .rounded_full()
                .border(px(2.0 * scale))
                .border_color(colour),
        )
        .child(handle.absolute())
}

/// [`IconKind::Pane`]: a rounded rectangle at 35% strength, and a prompt 1.75 thick over it.
fn pane(size: Pixels, colour: Hsla) -> gpui::Div {
    let scale = size.as_f32() / 16.0;
    let prompt = vec![
        [(4.5, 6.0), (7.0, 8.0)],
        [(7.0, 8.0), (4.5, 10.0)],
        [(8.75, 10.25), (11.5, 10.25)],
    ];
    div()
        .relative()
        .w(size)
        .h(size)
        .child(bar(1.5, 2.5, 13.0, 11.0, scale, colour, true).rounded(px(3.0 * scale)))
        .child(stroked(size, colour, 1.75, prompt).absolute())
}

/// Draws the outline of a part of a glyph, given where a point of the 16-unit space is and how
/// round its corners are.
type Outline = fn(&mut gpui::PathBuilder, &dyn Fn(f32, f32) -> gpui::Point<Pixels>, Pixels);

/// [`IconKind::BarOnSide`] and [`IconKind::BarOnTop`]: a window (`rect x=1.5 y=2.5 width=13
/// height=11 rx=3`) at 35% strength, and over it the part the bar takes, drawn by `outline`. Its
/// corners are 3, more than half its shorter side, which a styled `div` would cut down.
fn window_with_bar(size: Pixels, colour: Hsla, outline: Outline) -> gpui::Div {
    let scale = size.as_f32() / 16.0;
    let filled = canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let scale = bounds.size.width.as_f32() / 16.0;
            let at = |x: f32, y: f32| bounds.origin + point(px(x * scale), px(y * scale));
            let mut builder = gpui::PathBuilder::fill();
            outline(&mut builder, &at, px(3.0 * scale));
            if let Ok(path) = builder.build() {
                window.paint_path(path, colour);
            }
        },
    );
    div()
        .relative()
        .w(size)
        .h(size)
        .child(bar(1.5, 2.5, 13.0, 11.0, scale, colour, true).rounded(px(3.0 * scale)))
        .child(filled.absolute().size_full())
}

/// `M4.5 2.5h1.75v11H4.5a3 3 0 0 1-3-3v-5a3 3 0 0 1 3-3z`
fn side_part(
    path: &mut gpui::PathBuilder,
    at: &dyn Fn(f32, f32) -> gpui::Point<Pixels>,
    radius: Pixels,
) {
    let radii = point(radius, radius);
    path.move_to(at(4.5, 2.5));
    path.line_to(at(6.25, 2.5));
    path.line_to(at(6.25, 13.5));
    path.line_to(at(4.5, 13.5));
    path.arc_to(radii, px(0.0), false, true, at(1.5, 10.5));
    path.line_to(at(1.5, 5.5));
    path.arc_to(radii, px(0.0), false, true, at(4.5, 2.5));
    path.close();
}

/// `M4.5 2.5h7a3 3 0 0 1 3 3v1h-13v-1a3 3 0 0 1 3-3z`
fn top_part(
    path: &mut gpui::PathBuilder,
    at: &dyn Fn(f32, f32) -> gpui::Point<Pixels>,
    radius: Pixels,
) {
    let radii = point(radius, radius);
    path.move_to(at(4.5, 2.5));
    path.line_to(at(11.5, 2.5));
    path.arc_to(radii, px(0.0), false, true, at(14.5, 5.5));
    path.line_to(at(14.5, 6.5));
    path.line_to(at(1.5, 6.5));
    path.line_to(at(1.5, 5.5));
    path.arc_to(radii, px(0.0), false, true, at(4.5, 2.5));
    path.close();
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
            2.0,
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
        IconKind::Restore => stroked(
            size,
            colour,
            2.0,
            vec![
                [(13.0, 3.0), (9.5, 6.5)],
                [(9.5, 3.5), (9.5, 6.5)],
                [(9.5, 6.5), (12.5, 6.5)],
                [(3.0, 13.0), (6.5, 9.5)],
                [(6.5, 12.5), (6.5, 9.5)],
                [(6.5, 9.5), (3.5, 9.5)],
            ],
        )
        .into_any_element(),
        IconKind::Close => stroked(
            size,
            colour,
            2.0,
            vec![[(4.5, 4.5), (11.5, 11.5)], [(11.5, 4.5), (4.5, 11.5)]],
        )
        .into_any_element(),
        IconKind::Plus => stroked(
            size,
            colour,
            2.0,
            vec![[(8.0, 3.5), (8.0, 12.5)], [(3.5, 8.0), (12.5, 8.0)]],
        )
        .into_any_element(),
        IconKind::Command => command(size, colour).into_any_element(),
        IconKind::Search => search(size, colour).into_any_element(),
        IconKind::Pane => pane(size, colour).into_any_element(),
        IconKind::ChevronDown => stroked(
            size,
            colour,
            2.0,
            vec![[(3.5, 6.0), (8.0, 10.5)], [(8.0, 10.5), (12.5, 6.0)]],
        )
        .into_any_element(),
        IconKind::ChevronRight => stroked(
            size,
            colour,
            2.0,
            vec![[(6.0, 3.5), (10.5, 8.0)], [(10.5, 8.0), (6.0, 12.5)]],
        )
        .into_any_element(),
        IconKind::BarOnSide => window_with_bar(size, colour, side_part).into_any_element(),
        IconKind::BarOnTop => window_with_bar(size, colour, top_part).into_any_element(),
    }
}
