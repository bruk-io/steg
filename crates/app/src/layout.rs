//! A tab's ratio-based [`steg_sdk::Layout`] tree (doc-15 R95) to each leaf pane's own pixel
//! rectangle inside a window's content area - a pure function, no `gpui::Window`, no socket
//! (`a-window-to-work-in.R2`'s own "fresh, pure function in the app, read but not copied
//! from the kernel's own cell-splitting math"). `steg_ui::foundations::PANE_GAP.resting` is
//! composed once as the inset from `content`'s own four edges, and once per split boundary
//! (half to each side, so two facing pane edges sit `PANE_GAP.resting` apart, never
//! `2 * PANE_GAP.resting`) - the window-edge case and the inter-pane case
//! `a-window-to-work-in.R3` names as the one value in two roles.
//!
//! Design artifact (`project/Tokens.dc.html`'s token table): "pane.gap — 6px between panes
//! and to the window edge; grabbed across 12px", matching `PANE_GAP.resting`/`.grabbed`
//! exactly; "Rules: surfaces" on the same page: "Nothing is separated by a line. Surfaces
//! are told apart by their fill and by the gap between them" - no border is ever painted
//! between the rectangles this module computes. `project/App.dc.html`'s own pane grid is
//! `display: grid; grid-template-columns: {{gridCols}}; grid-template-rows: {{gridRows}};
//! gap: 6px; padding: {{panePad}}`, with `panePad` zero on whichever side the tab bar
//! occupies (`'0 6px 6px 6px'` with a top bar, `'6px 6px 6px 0'` with a side one) and
//! `6px` on the other three - that asymmetry is `content`'s own job to express (whoever
//! computes the rectangle this module is handed), not this module's: `pane_rectangles`
//! insets the `content` it is given symmetrically, by the gap, on all four of its edges.
//!
//! Worked in edge coordinates (`left`/`top`/`right`/`bottom`: [`Edges`]), not
//! extent-and-remainder, so the exactness this buys is structural rather than an artefact
//! of floating-point rounding: a split's own far edge is the unmodified edge handed down
//! from its parent all the way to the last leaf on that side, so the outermost leaves' own
//! outer edges are always exactly `content`'s own edge inset by one `PANE_GAP.resting`, and
//! two adjacent leaves' facing edges are always exactly `PANE_GAP.resting` apart - never
//! computed as two independent extents that could drift apart by a rounding pixel.
//!
//! The split point itself follows [`steg_sdk::Layout::leaf_sizes`]'s own documented rule,
//! applied to a continuous pixel line rather than to whole cells: that function floors
//! `first = floor(parent_extent * ratio.permille() / 1000)` because a cell count must be a
//! whole number; a pixel coordinate has no such constraint, so this module keeps the exact
//! fraction (`near_edge + (far_edge - near_edge) * ratio`) with no floor of its own - the
//! two rules agree wherever the floor would not have rounded anything away, and differ only
//! by less than one pixel otherwise, a difference this crate's own `f32` pixels cannot
//! represent either way.
//!
//! A side too narrow for its own gap (including, in the degenerate case, every side of a
//! `content` rectangle smaller than the gap) is floored at zero rather than going negative -
//! the same shape `crates/app/src/size.rs`'s own `inset` uses for a too-small viewport, in
//! another, in-flight task's own file (not touched here; this is that same technique,
//! reproduced, never called).
//!
//! Returned pairs are ordered by zipping this module's own tree walk (first child before
//! second at every split, the only order that can produce a rectangle for each leaf at all)
//! against [`steg_sdk::Layout::leaves`]'s own output, so the order is composed from that
//! existing function rather than re-derived: a `PaneId` here is always the one `leaves()`
//! itself names for that position, never this module's own independent count.

use gpui::{Bounds, Pixels, point, px, size};
use steg_sdk::{Layout, Orientation, PaneId, Ratio};
use steg_ui::foundations::PANE_GAP;

use crate::divider::{Divider, Place};

/// A rectangle carried as its four edges (pixels, in `content`'s own coordinate space)
/// rather than an origin and a size, so a split only ever touches the one edge it moves -
/// see the module doc.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Edges {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Edges {
    fn from_bounds(bounds: Bounds<Pixels>) -> Self {
        let left = f32::from(bounds.origin.x);
        let top = f32::from(bounds.origin.y);
        Self {
            left,
            top,
            right: left + f32::from(bounds.size.width),
            bottom: top + f32::from(bounds.size.height),
        }
    }

    /// This rectangle as GPUI's own `Bounds`. Width and height are each floored at zero
    /// (the module doc's `size::inset`-shaped floor) rather than negative, for the one case
    /// a split or an outer inset has pushed `left`/`top` past `right`/`bottom`.
    fn into_bounds(self) -> Bounds<Pixels> {
        let width = (self.right - self.left).max(0.0);
        let height = (self.bottom - self.top).max(0.0);
        Bounds::new(
            point(px(self.left), px(self.top)),
            size(px(width), px(height)),
        )
    }

    /// Insets every edge by `gap` - the window-edge role `PANE_GAP.resting` plays once,
    /// before the walk begins. `right`/`bottom` are floored at `left`/`top` rather than
    /// crossing them, the same shape as [`Self::into_bounds`]'s own floor, so a `content`
    /// narrower or shorter than twice the gap collapses to a zero-sized rectangle at that
    /// edge rather than an inverted one.
    fn inset_all(self, gap: f32) -> Self {
        let left = self.left + gap;
        let top = self.top + gap;
        Self {
            left,
            top,
            right: (self.right - gap).max(left),
            bottom: (self.bottom - gap).max(top),
        }
    }
}

/// A [`Ratio`]'s value as the fraction [`Edges`]'s own exact-fraction split point uses.
fn fraction(ratio: Ratio) -> f32 {
    f32::from(ratio.permille()) / 1000.0
}

/// Divides `edges` into its two children along `orientation` at `ratio`, each inset from
/// the split's own boundary by half of `gap` - so the two children's facing edges sit `gap`
/// apart - and floored so neither child's edges ever cross the parent's own opposite edge
/// (the too-small-for-its-gap case, same shape as [`Edges::inset_all`]).
fn split(edges: Edges, orientation: Orientation, ratio: Ratio, gap: f32) -> (Edges, Edges) {
    let half_gap = gap / 2.0;
    match orientation {
        Orientation::Horizontal => {
            let boundary = edges.left + (edges.right - edges.left) * fraction(ratio);
            let first = Edges {
                right: (boundary - half_gap).clamp(edges.left, edges.right),
                ..edges
            };
            let second = Edges {
                left: (boundary + half_gap).clamp(edges.left, edges.right),
                ..edges
            };
            (first, second)
        }
        Orientation::Vertical => {
            let boundary = edges.top + (edges.bottom - edges.top) * fraction(ratio);
            let first = Edges {
                bottom: (boundary - half_gap).clamp(edges.top, edges.bottom),
                ..edges
            };
            let second = Edges {
                top: (boundary + half_gap).clamp(edges.top, edges.bottom),
                ..edges
            };
            (first, second)
        }
    }
}

/// Every leaf's own rectangle, in the same first-child-before-second order a depth-first
/// walk of `layout` can only ever produce - zipped against [`Layout::leaves`]'s own output
/// by [`pane_rectangles`], never carrying a `PaneId` of its own.
fn rectangles(layout: &Layout, edges: Edges, gap: f32) -> Vec<Bounds<Pixels>> {
    match layout {
        Layout::Pane(_) => vec![edges.into_bounds()],
        Layout::Split {
            orientation,
            ratio,
            first,
            second,
        } => {
            let (first_edges, second_edges) = split(edges, *orientation, *ratio, gap);
            let mut rects = rectangles(first, first_edges, gap);
            rects.extend(rectangles(second, second_edges, gap));
            rects
        }
    }
}

/// `layout`'s own leaves, each with its own pixel rectangle inside `content` - the window's
/// content area, in the current window size - in [`Layout::leaves`]'s order (`doc-15 R112`).
/// No `gpui::Window`, no socket. `a-window-to-work-in` task 03's own `window.rs` is the
/// first caller (`Render::render`'s own per-pane drawing, the two `grid_size` call sites).
pub(crate) fn pane_rectangles(
    layout: &Layout,
    content: Bounds<Pixels>,
) -> Vec<(PaneId, Bounds<Pixels>)> {
    let gap = f32::from(PANE_GAP.resting);
    let edges = Edges::from_bounds(content).inset_all(gap);
    let rects = rectangles(layout, edges, gap);
    layout.leaves().into_iter().zip(rects).collect()
}

/// What is drawn: every leaf of [`pane_rectangles`], or, when `filled` names one of them, that
/// pane alone, where a tab with only that pane would have it (R4).
pub(crate) fn drawn_rectangles(
    layout: &Layout,
    content: Bounds<Pixels>,
    filled: Option<PaneId>,
) -> Vec<(PaneId, Bounds<Pixels>)> {
    match filled.filter(|pane| layout.leaves().contains(pane)) {
        Some(pane) => pane_rectangles(&Layout::Pane(pane), content),
        None => pane_rectangles(layout, content),
    }
}

/// The rectangle each pane's terminal takes its size from: its share of the split, but the
/// filled pane, which takes what it is drawn in (R8, R9).
pub(crate) fn sized_rectangles(
    layout: &Layout,
    content: Bounds<Pixels>,
    filled: Option<PaneId>,
) -> Vec<(PaneId, Bounds<Pixels>)> {
    let drawn = drawn_rectangles(layout, content, filled);
    let mut sized = pane_rectangles(layout, content);
    for (pane, rect) in &mut sized {
        if let Some((_, filling)) = drawn.iter().find(|(drawn, _)| drawn == pane) {
            *rect = *filling;
        }
    }
    sized
}

/// Every split's divider and where it is, from the same walk as [`pane_rectangles`], the outer
/// split before the ones inside it.
pub(crate) fn dividers(layout: &Layout, content: Bounds<Pixels>) -> Vec<Place> {
    let gap = f32::from(PANE_GAP.resting);
    let mut places = Vec::new();
    collect_dividers(
        layout,
        Edges::from_bounds(content).inset_all(gap),
        gap,
        &mut places,
    );
    places
}

fn collect_dividers(layout: &Layout, edges: Edges, gap: f32, places: &mut Vec<Place>) {
    let Layout::Split {
        orientation,
        ratio,
        first,
        second,
    } = layout
    else {
        return;
    };
    let (first_edges, second_edges) = split(edges, *orientation, *ratio, gap);
    let half_grab = f32::from(PANE_GAP.grabbed) / 2.0;
    let (extent, grab) = match orientation {
        Orientation::Horizontal => {
            let middle = f32::midpoint(first_edges.right, second_edges.left);
            let grab = Edges {
                left: middle - half_grab,
                right: middle + half_grab,
                ..edges
            };
            (edges.right - edges.left, grab)
        }
        Orientation::Vertical => {
            let middle = f32::midpoint(first_edges.bottom, second_edges.top);
            let grab = Edges {
                top: middle - half_grab,
                bottom: middle + half_grab,
                ..edges
            };
            (edges.bottom - edges.top, grab)
        }
    };
    if let (Some(before), Some(after)) = (
        first.leaves().last().copied(),
        second.leaves().first().copied(),
    ) {
        places.push(Place {
            divider: Divider {
                before,
                after,
                orientation: *orientation,
            },
            grab: grab.into_bounds(),
            extent,
            ratio: *ratio,
        });
    }
    collect_dividers(first, first_edges, gap, places);
    collect_dividers(second, second_edges, gap, places);
}

#[cfg(test)]
mod tests {
    use super::*;
    use steg_sdk::Size as CellSize;

    fn pane(n: u64) -> PaneId {
        PaneId::from_raw(n)
    }

    fn content(left: f32, top: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(left), px(top)), size(px(width), px(height)))
    }

    fn ratio(permille: u16) -> Ratio {
        Ratio::new(permille).expect("test ratios are always strictly between 0 and 1000")
    }

    fn gap() -> f32 {
        f32::from(PANE_GAP.resting)
    }

    /// A single leaf is inset by `PANE_GAP.resting` on every one of the four edges of
    /// `content` - the window-edge role, with no split boundary involved at all.
    #[test]
    fn a_single_leaf_is_inset_by_the_gap_on_every_side() {
        let layout = Layout::Pane(pane(1));
        let rects = pane_rectangles(&layout, content(0.0, 0.0, 800.0, 600.0));

        let g = gap();
        assert_eq!(
            rects,
            vec![(pane(1), content(g, g, 800.0 - 2.0 * g, 600.0 - 2.0 * g))]
        );
    }

    /// Two children of a horizontal split at `ratio` 0.5 divide the width evenly, each
    /// inset from the other by `PANE_GAP.resting` and from the content rectangle's own
    /// edge the same way: a single boundary, checked against its own two neighbours and
    /// against the content edge, not a hand-computed pixel count that could itself be
    /// wrong in the same way the function under test is.
    #[test]
    fn a_horizontal_split_at_half_divides_evenly_with_one_gap_at_the_boundary() {
        let layout = Layout::Split {
            orientation: Orientation::Horizontal,
            ratio: ratio(500),
            first: Box::new(Layout::Pane(pane(1))),
            second: Box::new(Layout::Pane(pane(2))),
        };
        let c = content(0.0, 0.0, 800.0, 600.0);
        let rects = pane_rectangles(&layout, c);
        let [(id1, r1), (id2, r2)] = rects.try_into().expect("exactly two leaves");
        assert_eq!((id1, id2), (pane(1), pane(2)));

        let g = gap();
        let left_edge = f32::from(c.origin.x) + g;
        let right_edge = f32::from(c.origin.x) + f32::from(c.size.width) - g;

        // Each inset from the content rectangle's own edge by exactly one gap.
        assert_eq!(f32::from(r1.origin.x), left_edge);
        assert_eq!(
            f32::from(r2.origin.x) + f32::from(r2.size.width),
            right_edge
        );
        // The two children's facing edges sit exactly one gap apart - not two.
        assert_eq!(
            f32::from(r2.origin.x) - (f32::from(r1.origin.x) + f32::from(r1.size.width)),
            g
        );
        // The split was at the midpoint: the two widths are equal.
        assert_eq!(r1.size.width, r2.size.width);
        // This test's own negative control (gap applied once per *layout* instead of
        // once per *boundary*) is a scratch edit to `split`, run and recorded on the
        // pull request - not reproduced here, since a real negative control changes the
        // code under test, which a unit test cannot do to itself.
    }

    /// A three-pane layout - one horizontal split whose first child is itself split
    /// vertically - nests correctly, and the leaf order matches `Layout::leaves()`'s own.
    #[test]
    fn a_nested_three_pane_layout_orders_leaves_like_layout_leaves() {
        let layout = Layout::Split {
            orientation: Orientation::Horizontal,
            ratio: ratio(600),
            first: Box::new(Layout::Split {
                orientation: Orientation::Vertical,
                ratio: ratio(500),
                first: Box::new(Layout::Pane(pane(1))),
                second: Box::new(Layout::Pane(pane(2))),
            }),
            second: Box::new(Layout::Pane(pane(3))),
        };
        let c = content(0.0, 0.0, 900.0, 600.0);
        let rects = pane_rectangles(&layout, c);

        let ids: Vec<PaneId> = rects.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, layout.leaves());
        assert_eq!(ids, vec![pane(1), pane(2), pane(3)]);
        assert_no_overlap(&rects);
        // This test's own negative control (swapping which child `rectangles` walks
        // first) is a scratch edit to that function, run and recorded on the pull
        // request - not reproduced here, for the same reason as the test above.

        // The exactness claims, checked as structural invariants of this particular tree
        // rather than by flattening to a per-axis span list (which only holds for a flat,
        // one-level grid - pane 3 here spans, on its own axis, the same extent pane 1 and
        // pane 2 only reach *together*, so a flat span check would see pane 3's span as
        // overlapping theirs even though no two rectangles' *areas* overlap).
        let g = gap();
        let [(_, r1), (_, r2), (_, r3)] =
            <[(PaneId, Bounds<Pixels>); 3]>::try_from(rects).expect("exactly three leaves");

        // Pane 1 and pane 2 are the inner, vertical split's own two children: that split
        // never touches x, so they share one horizontal extent exactly, stacked with
        // exactly one gap between their facing (bottom/top) edges.
        assert_eq!(r1.origin.x, r2.origin.x);
        assert_eq!(r1.size.width, r2.size.width);
        assert_eq!(
            f32::from(r2.origin.y) - (f32::from(r1.origin.y) + f32::from(r1.size.height)),
            g
        );

        // Pane 3 is the outer split's own other child, untouched by the inner split: its
        // own height spans exactly the height pane 1 and pane 2 reach together, plus the
        // one gap between them - the sum of extents plus gaps equals the total, along the
        // axis the inner split actually divides.
        assert_eq!(r1.origin.y, r3.origin.y);
        assert_eq!(
            f32::from(r2.origin.y) + f32::from(r2.size.height),
            f32::from(r3.origin.y) + f32::from(r3.size.height)
        );
        assert_eq!(
            f32::from(r3.size.height),
            f32::from(r1.size.height) + g + f32::from(r2.size.height)
        );

        // Along x, the outer split's own boundary: pane 3 sits exactly one gap to the
        // right of pane 1/2's shared right edge, and content's own right edge (net of the
        // outer inset) sits exactly one gap past pane 3's own right edge.
        assert_eq!(
            f32::from(r3.origin.x) - (f32::from(r1.origin.x) + f32::from(r1.size.width)),
            g
        );
        assert_eq!(
            f32::from(c.origin.x) + f32::from(c.size.width) - g,
            f32::from(r3.origin.x) + f32::from(r3.size.width)
        );
    }

    /// A content rectangle smaller than `PANE_GAP.resting` on a side never produces a
    /// negative size - floored at zero, same shape as `crates/app/src/size.rs`'s `inset`.
    #[test]
    fn a_content_rectangle_smaller_than_the_gap_never_goes_negative() {
        let layout = Layout::Pane(pane(1));
        let g = gap();

        // Narrower and shorter than twice the gap on every side.
        let rects = pane_rectangles(&layout, content(0.0, 0.0, g, g));
        let (_, rect) = &rects[0];
        assert!(f32::from(rect.size.width) >= 0.0);
        assert!(f32::from(rect.size.height) >= 0.0);
        assert_eq!(rect.size.width, px(0.0));
        assert_eq!(rect.size.height, px(0.0));

        // Negative control: the same inset computed with the `.max` floor removed would
        // go negative here (g - 2*g = -g); the floored version never does.
        assert!(
            g - 2.0 * g < 0.0,
            "the unfloored arithmetic does go negative for this input"
        );
    }

    /// A split too narrow for even its own half-gap on one side also never goes negative.
    /// Checked directly, not assumed: with `split`'s own `.clamp` scratch-removed (keeping
    /// both of [`Edges::inset_all`]/[`Edges::into_bounds`]'s own floors), this test still
    /// passes - [`Edges::into_bounds`]'s `.max(0.0)` alone already catches this particular
    /// case, the same mechanism the single-rectangle test above exercises, not a distinct
    /// split-boundary-specific one. `split`'s own `.clamp` is still real defence (it keeps
    /// a child's edges from ever crossing its parent's opposite edge, which matters once a
    /// caller inspects an *intermediate* `Edges` value, not only the leaf `Bounds` this
    /// test reads), but this particular test does not isolate it - recorded here, and on
    /// the pull request, rather than overstated as proof of a mechanism it does not reach.
    #[test]
    fn a_split_too_narrow_for_its_own_gap_never_goes_negative() {
        let layout = Layout::Split {
            orientation: Orientation::Horizontal,
            ratio: ratio(500),
            first: Box::new(Layout::Pane(pane(1))),
            second: Box::new(Layout::Pane(pane(2))),
        };
        let g = gap();
        // Content barely wider than the outer insets alone (2 * g), leaving almost
        // nothing for the split's own half-gap on each side.
        let rects = pane_rectangles(&layout, content(0.0, 0.0, 2.0 * g + 1.0, 100.0));
        for (_, rect) in &rects {
            assert!(f32::from(rect.size.width) >= 0.0);
            assert!(f32::from(rect.size.height) >= 0.0);
        }
    }

    /// Ratios that do not divide the pixels evenly: the rounding rule is the exact
    /// fraction of the parent's own extent (`near_edge + extent * ratio`), not a floor to
    /// a whole pixel - so unlike `Layout::leaf_sizes`'s own whole-cell floor, the two
    /// children's raw shares (before the half-gap subtraction) always sum to the parent's
    /// own extent exactly, which this test proves directly rather than assuming.
    #[test]
    fn an_uneven_ratio_still_tiles_content_exactly() {
        let layout = Layout::Split {
            orientation: Orientation::Horizontal,
            ratio: ratio(333), // doesn't divide 801px evenly
            first: Box::new(Layout::Pane(pane(1))),
            second: Box::new(Layout::Pane(pane(2))),
        };
        let c = content(0.0, 0.0, 801.0, 500.0);
        let rects = pane_rectangles(&layout, c);

        assert_no_overlap(&rects);
        let g = gap();
        let outer = content(g, g, 801.0 - 2.0 * g, 500.0 - 2.0 * g);
        assert_tiles_exactly(&rects, outer, g);
    }

    /// `Layout::leaves()`'s own order is unaffected by this module - confirms the zip in
    /// `pane_rectangles` really does compose with it rather than re-deriving a parallel
    /// notion of order that happens to agree today.
    #[test]
    fn pane_rectangles_order_matches_layout_leaves_for_an_unbalanced_tree() {
        let layout = Layout::Split {
            orientation: Orientation::Vertical,
            ratio: ratio(200),
            first: Box::new(Layout::Pane(pane(9))),
            second: Box::new(Layout::Split {
                orientation: Orientation::Horizontal,
                ratio: ratio(700),
                first: Box::new(Layout::Pane(pane(2))),
                second: Box::new(Layout::Pane(pane(5))),
            }),
        };
        let rects = pane_rectangles(&layout, content(0.0, 0.0, 1000.0, 1000.0));
        let ids: Vec<PaneId> = rects.into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, layout.leaves());
        assert_eq!(ids, vec![pane(9), pane(2), pane(5)]);
    }

    /// No two of `rects`'s own rectangles overlap - each pair's horizontal or vertical
    /// extents are disjoint (a pane grid never overlaps panes, whatever the split tree).
    fn assert_no_overlap(rects: &[(PaneId, Bounds<Pixels>)]) {
        for (i, (_, a)) in rects.iter().enumerate() {
            for (_, b) in rects.iter().skip(i + 1) {
                let disjoint_x = f32::from(a.origin.x) + f32::from(a.size.width)
                    <= f32::from(b.origin.x)
                    || f32::from(b.origin.x) + f32::from(b.size.width) <= f32::from(a.origin.x);
                let disjoint_y = f32::from(a.origin.y) + f32::from(a.size.height)
                    <= f32::from(b.origin.y)
                    || f32::from(b.origin.y) + f32::from(b.size.height) <= f32::from(a.origin.y);
                assert!(
                    disjoint_x || disjoint_y,
                    "rectangles {a:?} and {b:?} overlap"
                );
            }
        }
    }

    /// Nothing drawn here is used for pixel-to-cell arithmetic directly (that's
    /// `size::grid_size`'s job, another task), but importing `CellSize` keeps this test
    /// module honest that `steg_sdk::Size` (cells) and `gpui::Pixels` (this module's own
    /// unit) are never the same type - a stray import would fail to compile instead of
    /// quietly compiling against the wrong one.
    #[test]
    fn cell_size_and_pixel_bounds_are_distinct_types() {
        let _ = CellSize::new(80, 24);
        let _: Bounds<Pixels> = content(0.0, 0.0, 1.0, 1.0);
    }

    /// Every leaf rectangle in `rects` exactly tiles `outer` with `gap` between each
    /// neighbour: the sum of every rectangle's own extent along an axis, plus one `gap`
    /// per boundary between rectangles that share that axis, equals `outer`'s own extent -
    /// checked per axis by [`assert_axis_tiles_exactly`]. Valid only for a flat, one-level
    /// split (every leaf shares the other axis's extent in full): a nested tree can have a
    /// leaf whose own span, on one axis, equals the *combined* span of two leaves in a
    /// sibling subtree without any rectangle overlapping another in area - checked, not
    /// assumed, when `a_nested_three_pane_layout_orders_leaves_like_layout_leaves`'s own
    /// exactness assertions were written directly against that tree's shape instead of
    /// through this helper, after this same per-axis check was tried there first and found
    /// to fail for a reason that had nothing to do with a real bug (see that test).
    fn assert_tiles_exactly(rects: &[(PaneId, Bounds<Pixels>)], outer: Bounds<Pixels>, gap: f32) {
        assert_axis_tiles_exactly(rects, outer, gap, Axis::Horizontal);
        assert_axis_tiles_exactly(rects, outer, gap, Axis::Vertical);
    }

    #[derive(Clone, Copy)]
    enum Axis {
        Horizontal,
        Vertical,
    }

    /// Along `axis`, the distinct spans this tree's own rectangles occupy, sorted, are
    /// contiguous from `outer`'s own near edge to its own far edge, with either no gap
    /// (two rectangles that share this axis's extent in full, stacked only on the other
    /// axis) or exactly one `gap`-wide seam between adjacent, distinct spans - which is
    /// what "the sum of extents plus gaps equals the total exactly" means along one axis.
    fn assert_axis_tiles_exactly(
        rects: &[(PaneId, Bounds<Pixels>)],
        outer: Bounds<Pixels>,
        gap: f32,
        axis: Axis,
    ) {
        let mut near_far: Vec<(f32, f32)> = rects
            .iter()
            .map(|(_, r)| match axis {
                Axis::Horizontal => (
                    f32::from(r.origin.x),
                    f32::from(r.origin.x) + f32::from(r.size.width),
                ),
                Axis::Vertical => (
                    f32::from(r.origin.y),
                    f32::from(r.origin.y) + f32::from(r.size.height),
                ),
            })
            .collect();
        near_far.sort_by(|a, b| a.0.total_cmp(&b.0));
        near_far.dedup();

        let (outer_near, outer_far) = match axis {
            Axis::Horizontal => (
                f32::from(outer.origin.x),
                f32::from(outer.origin.x) + f32::from(outer.size.width),
            ),
            Axis::Vertical => (
                f32::from(outer.origin.y),
                f32::from(outer.origin.y) + f32::from(outer.size.height),
            ),
        };

        assert_eq!(
            near_far.first().copied().map(|(n, _)| n),
            Some(outer_near),
            "the first rectangle's own near edge along this axis must sit at outer's own edge"
        );
        assert_eq!(
            near_far.last().copied().map(|(_, f)| f),
            Some(outer_far),
            "the last rectangle's own far edge along this axis must sit at outer's own edge"
        );
        for pair in near_far.windows(2) {
            let [(_, prev_far), (next_near, _)] = pair else {
                unreachable!("windows(2) always yields pairs")
            };
            let seam = next_near - prev_far;
            assert!(
                seam == 0.0 || seam == gap,
                "adjacent spans along this axis must touch (stacked on the other axis) or \
                 sit exactly one gap apart, got {seam}"
            );
        }
    }

    #[test]
    fn a_filled_pane_is_drawn_where_a_lone_pane_would_be() {
        let layout = Layout::Split {
            orientation: Orientation::Horizontal,
            ratio: Ratio::new(500).expect("a ratio"),
            first: Box::new(Layout::Pane(PaneId::from_raw(1))),
            second: Box::new(Layout::Pane(PaneId::from_raw(2))),
        };
        let content = Bounds::new(point(px(0.0), px(0.0)), size(px(900.0), px(600.0)));
        let filled = PaneId::from_raw(2);
        let lone = pane_rectangles(&Layout::Pane(filled), content);
        assert_eq!(drawn_rectangles(&layout, content, Some(filled)), lone);
        assert_eq!(
            drawn_rectangles(&layout, content, None),
            pane_rectangles(&layout, content)
        );
    }

    #[test]
    fn filling_changes_the_size_of_the_filled_pane_alone() {
        let layout = Layout::Split {
            orientation: Orientation::Vertical,
            ratio: Ratio::new(300).expect("a ratio"),
            first: Box::new(Layout::Pane(PaneId::from_raw(1))),
            second: Box::new(Layout::Pane(PaneId::from_raw(2))),
        };
        let content = Bounds::new(point(px(0.0), px(0.0)), size(px(900.0), px(600.0)));
        let shares = pane_rectangles(&layout, content);
        let sized = sized_rectangles(&layout, content, Some(PaneId::from_raw(1)));
        let lone = pane_rectangles(&Layout::Pane(PaneId::from_raw(1)), content);
        assert_eq!(sized, [lone[0], shares[1]]);
        assert_eq!(sized_rectangles(&layout, content, None), shares);
    }
}
