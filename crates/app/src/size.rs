//! Pixels to a terminal grid, with a floor, and the coalescing that keeps a window drag from
//! flooding `tab.declare-size` calls (TASK-1.121 plan, section 4). Pure state and functions -
//! no `gpui::Window`, no socket. Dimensions are plain pixel values (`f32`, matching
//! `gpui::Pixels`'s own representation, `geometry.rs:2573`); the real call site converts via
//! `f32::from(pixels)`. One exception: [`padded_bounds`] takes and returns a real
//! `gpui::Bounds<gpui::Pixels>` rather than plain floats, because it is the one function
//! every caller that needs the padded rectangle - painting, both places that declare the
//! grid's own size, and every pixel-to-cell conversion - builds it through, so the origin is
//! shifted and the size is inset by the exact same arithmetic everywhere rather than by code
//! written twice that could drift apart (`padding-the-design-draws.R1`/`.R2`). It is built
//! directly from [`inset`], kept here beside it for that reason.

use steg_sdk::{Direction, Layout, Orientation, PaneId, Size};

/// A terminal's size in whole cells. Never zero in either dimension - `grid_size`'s own
/// floor is what guarantees that, upstream of the server's own refusal of a zero size
/// (TASK-1.114's plan, "For the engineer" point 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GridSize {
    pub(crate) columns: u16,
    pub(crate) rows: u16,
}

/// How many whole cells fit a viewport of `width` by `height` pixels, given a cell
/// `cell_width` by `line_height` pixels. Floors to one column and one row even when the
/// viewport is smaller than a single cell - a terminal always has at least one cell to draw
/// into, and the floor is what keeps a degenerate layout from ever computing the zero
/// dimension the server refuses.
///
/// # Panics
///
/// Panics if `cell_width` or `line_height` is not a finite, positive number. Both come from
/// a font's own shaped metrics, never from a person or the network, so a non-positive value
/// here is a bug in the caller, not an input this function is asked to handle.
pub(crate) fn grid_size(width: f32, height: f32, cell_width: f32, line_height: f32) -> GridSize {
    assert!(
        cell_width > 0.0 && cell_width.is_finite(),
        "cell_width must be a positive, finite number of pixels, got {cell_width}",
    );
    assert!(
        line_height > 0.0 && line_height.is_finite(),
        "line_height must be a positive, finite number of pixels, got {line_height}",
    );
    GridSize {
        columns: (width / cell_width).floor().max(1.0) as u16,
        rows: (height / line_height).floor().max(1.0) as u16,
    }
}

/// Shrinks `dimension` by `padding` on each of its two sides, floored at zero rather than
/// going negative for a window narrower or shorter than twice this one axis's own padding -
/// `grid_size`'s own existing floor to one column and one row still applies on top of this,
/// for the degenerate case where even one whole cell no longer fits.
pub(crate) fn inset(dimension: f32, padding: f32) -> f32 {
    (dimension - 2.0 * padding).max(0.0)
}

/// The one function every caller that needs the padded rectangle - painting, both places
/// that declare the grid's own size, and every pixel-to-cell conversion - builds it through
/// (module doc; `padding-the-design-draws.R1`/`.R2`), so the origin is shifted and the size
/// is inset by the exact same arithmetic everywhere. `horizontal` and `vertical` are each
/// that axis's own already-composed inset - **updated, `a-window-to-work-in` task 03**: that
/// used to mean `pane.gap` plus that axis's own content padding, composed in one step at
/// `terminal_element.rs`'s one call site, back when a lone pane always filled the whole
/// window; `pane.gap` is now consumed earlier instead, by `layout::pane_rectangles`'s own
/// [`inset`] call on every pane's rectangle (window edge and inter-pane alike), so each of
/// today's three call sites (`terminal_element.rs`'s paint, and `window.rs`'s two
/// size-declaring ones) hands this function that axis's own *content* padding alone, never
/// assumed equal between axes: the result's origin moves by exactly `horizontal` on `x` and
/// `vertical` on `y`, and each dimension of its size is [`inset`] given that same axis's own
/// padding.
pub(crate) fn padded_bounds(
    bounds: gpui::Bounds<gpui::Pixels>,
    horizontal: gpui::Pixels,
    vertical: gpui::Pixels,
) -> gpui::Bounds<gpui::Pixels> {
    gpui::Bounds::new(
        gpui::point(bounds.origin.x + horizontal, bounds.origin.y + vertical),
        gpui::size(
            gpui::px(inset(f32::from(bounds.size.width), f32::from(horizontal))),
            gpui::px(inset(f32::from(bounds.size.height), f32::from(vertical))),
        ),
    )
}

/// Whether the server has room to split `pane`, on `direction`'s side, in a tab declared to be
/// `tab` large: it refuses when either half would be under the smallest pane. A tab not
/// declared yet has room, as it does there.
pub(crate) fn split_fits(
    layout: &Layout,
    tab: GridSize,
    pane: PaneId,
    direction: Direction,
) -> bool {
    if tab.columns == 0 || tab.rows == 0 {
        return true;
    }
    let sizes = layout.leaf_sizes(Size::new(tab.columns, tab.rows));
    let Some((_, size)) = sizes.into_iter().find(|(leaf, _)| *leaf == pane) else {
        return true;
    };
    // The smaller half: an odd cell goes to the other.
    let (columns, rows) = match direction.orientation() {
        Orientation::Horizontal => (size.columns() / 2, size.rows()),
        Orientation::Vertical => (size.columns(), size.rows() / 2),
    };
    columns >= MIN_COLUMNS && rows >= MIN_ROWS
}

/// One step of the resize coalescer: given the size last actually declared and a freshly
/// computed size, decides whether a new `tab.declare-size` call is due. A pure state
/// transition driven only by the caller feeding it each resize event as it happens - no
/// timer, no debounce. `Some(computed)` exactly when `computed != declared`, which is what
/// keeps a drag within one cell's width or height from sending anything at all.
pub(crate) fn declare_if_changed(declared: GridSize, computed: GridSize) -> Option<GridSize> {
    if computed == declared {
        None
    } else {
        Some(computed)
    }
}

/// doc-15 R100's own floor, 20 columns by 4 rows - duplicated here, not imported, because
/// the kernel's own matching constants (`MIN_COLUMNS`/`MIN_ROWS`, `crates/kernel/src/
/// tab.rs`) are private, and `.claude/rules/architecture.md` forbids this crate depending
/// on the kernel at all even if they were not. Keep this pair equal to the kernel's own by
/// hand; this task's own design artifact states a related but distinct pixel floor for a
/// split (200 by 110px, the Layout page's own Split card) - a different quantity, in
/// different units, for a different moment (split time, enforced in the kernel already);
/// these two cells are the one this function enforces, for the one case this task's own
/// requirement (R5) adds: a whole-window shrink, never a split or a border drag (both
/// already the kernel's own job, unaffected by this file).
pub(crate) const MIN_COLUMNS: u16 = 20;
pub(crate) const MIN_ROWS: u16 = 4;

/// The per-pane half of the resize coalescer (`a-window-to-work-in` task 04) - the same
/// decision [`declare_if_changed`] makes, with two cases checked first, both decided here
/// rather than at the call site so a test can drive them with no `gpui::Window` at all
/// (`.claude/rules/testing.md`): `ended` (a pane nothing will ever read a declaration for
/// again, TASK-1.129 - `window.rs`'s own `on_resize` also skips the computation that would
/// lead to one, as a cheap skip, but this is the one place that actually decides it), then
/// the floor - once a pane's own rectangle would compute a grid narrower than
/// [`MIN_COLUMNS`] or shorter than [`MIN_ROWS`], this returns `None` and `declared` is
/// never replaced, however much smaller `computed` has become since - doc-15 R100, read
/// literally ("cropped"), not a new mechanism: the render path
/// (`metrics::CellMetrics::visible_rows`/`visible_columns`, driven by the pane's own
/// current, real rectangle, never by what was last declared) already draws only the
/// portion of a grid bigger than its own bounds that fits - exactly what happens here once
/// a redeclaration is skipped and the model stays at its last, floor-or-above size while
/// the rectangle keeps shrinking underneath it.
///
/// Applies only to a pane's own declaration, never the tab-wide one: the tab-wide size is
/// the window's whole content area, never any one pane's rectangle
/// (`window.rs`'s own module doc on why it is computed once, not per pane), so
/// [`grid_size`]'s own 1x1 floor is the only limit it ever needs - an ended pane still
/// skips the tab-wide call too, but by `window.rs`'s own key choice (a live pane's stream),
/// not by anything in this file.
pub(crate) fn declare_pane_size_if_due(
    ended: bool,
    declared: GridSize,
    computed: GridSize,
) -> Option<GridSize> {
    if ended || computed.columns < MIN_COLUMNS || computed.rows < MIN_ROWS {
        return None;
    }
    declare_if_changed(declared, computed)
}

/// Runs the coalescer over a whole sequence of computed sizes, starting from `initial` (the
/// size already declared before this sequence began), returning the sizes it would actually
/// send, in order. A pure simulation of the real resize-driven loop (`AppWindow::on_resize`,
/// `main.rs`, which feeds `declare_if_changed` one size at a time and updates its own
/// `declared` state the same way) - this is that same logic run over a whole sequence, test
/// code only, which is what makes "bounded, and always ends on the sequence's own last
/// distinct value" a single, direct assertion rather than one step replayed by hand.
#[cfg(test)]
pub(crate) fn coalesce(
    initial: GridSize,
    computed: impl IntoIterator<Item = GridSize>,
) -> Vec<GridSize> {
    let mut declared = initial;
    let mut sent = Vec::new();
    for size in computed {
        if let Some(next) = declare_if_changed(declared, size) {
            declared = next;
            sent.push(next);
        }
    }
    sent
}

#[cfg(test)]
mod tests {
    use steg_sdk::Ratio;

    use super::*;

    #[test]
    fn a_split_fits_while_both_halves_are_at_least_the_smallest_pane() {
        let (left, right) = (PaneId::from_raw(1), PaneId::from_raw(2));
        let layout = Layout::Split {
            orientation: Orientation::Horizontal,
            ratio: Ratio::new(500).expect("a half"),
            first: Box::new(Layout::Pane(left)),
            second: Box::new(Layout::Pane(right)),
        };
        let fits = |tab, direction| split_fits(&layout, tab, right, direction);
        assert!(fits(size(80, 8), Direction::Right));
        assert!(fits(size(80, 8), Direction::Down));
        assert!(!fits(size(78, 8), Direction::Right));
        assert!(!fits(size(80, 7), Direction::Down));
        // Too short already, whichever way it is split.
        assert!(!fits(size(80, 3), Direction::Right));
        assert!(fits(size(0, 0), Direction::Right), "not declared yet");
    }

    fn size(columns: u16, rows: u16) -> GridSize {
        GridSize { columns, rows }
    }

    #[test]
    fn a_viewport_many_cells_wide_and_tall_divides_evenly() {
        assert_eq!(grid_size(800.0, 480.0, 8.0, 16.0), size(100, 30));
    }

    #[test]
    fn a_viewport_that_does_not_divide_evenly_floors_the_remainder() {
        assert_eq!(grid_size(805.0, 487.0, 8.0, 16.0), size(100, 30));
    }

    #[test]
    fn a_viewport_smaller_than_one_cell_floors_to_one_column_and_one_row_not_zero() {
        assert_eq!(grid_size(3.0, 4.0, 8.0, 16.0), size(1, 1));
    }

    #[test]
    #[should_panic(expected = "cell_width must be a positive, finite number")]
    fn a_zero_cell_width_is_a_caller_bug_not_a_zero_grid() {
        grid_size(800.0, 480.0, 0.0, 16.0);
    }

    // --- inset / padded_bounds (padding-the-design-draws.R1/.R2) -----------------

    #[test]
    fn inset_removes_padding_from_both_sides() {
        // A cell 8px wide, 16px tall; a padding of 4px horizontally and 8px vertically -
        // each exactly half a cell, so the *total* inset (both sides) crosses exactly one
        // whole column and one whole row.
        let raw = grid_size(800.0, 480.0, 8.0, 16.0);
        let padded = grid_size(inset(800.0, 4.0), inset(480.0, 8.0), 8.0, 16.0);
        assert_eq!(raw, size(100, 30));
        assert_eq!(padded, size(99, 29));
    }

    #[test]
    fn inset_floors_at_zero_rather_than_going_negative() {
        // Narrower, and shorter, than twice that axis's own padding - would go negative
        // (10.0 - 2.0 * 20.0 = -30.0) without the floor.
        assert_eq!(inset(10.0, 20.0), 0.0);
        assert_eq!(inset(5.0, 10.0), 0.0);
    }

    #[test]
    fn padded_bounds_shifts_the_origin_and_insets_the_size_together() {
        let bounds = gpui::Bounds::new(
            gpui::point(gpui::px(50.0), gpui::px(30.0)),
            gpui::size(gpui::px(800.0), gpui::px(480.0)),
        );
        // Deliberately unequal insets - proves the function never assumes the two axes
        // agree, which a test built from equal insets could not (module doc).
        let result = padded_bounds(bounds, gpui::px(14.0), gpui::px(8.0));
        assert_eq!(
            result,
            gpui::Bounds::new(
                gpui::point(gpui::px(64.0), gpui::px(38.0)),
                gpui::size(gpui::px(inset(800.0, 14.0)), gpui::px(inset(480.0, 8.0)),),
            )
        );
    }

    #[test]
    fn an_unchanged_computed_size_declares_nothing() {
        assert_eq!(declare_if_changed(size(80, 24), size(80, 24)), None);
    }

    #[test]
    fn a_changed_computed_size_declares_itself() {
        assert_eq!(
            declare_if_changed(size(80, 24), size(81, 24)),
            Some(size(81, 24))
        );
    }

    // --- declare_pane_size_if_due (a-window-to-work-in task 04, doc-15 R100) -----------

    #[test]
    fn a_computed_size_at_or_above_the_floor_behaves_exactly_like_declare_if_changed() {
        assert_eq!(
            declare_pane_size_if_due(false, size(80, 24), size(MIN_COLUMNS, MIN_ROWS)),
            Some(size(MIN_COLUMNS, MIN_ROWS)),
            "exactly at the floor in both dimensions is still declared"
        );
        assert_eq!(
            declare_pane_size_if_due(false, size(80, 24), size(80, 24)),
            None,
            "unchanged, above the floor: still deduplicated the same as declare_if_changed"
        );
    }

    #[test]
    fn a_computed_size_narrower_than_the_floor_keeps_the_last_declared_size() {
        assert_eq!(
            declare_pane_size_if_due(false, size(80, 24), size(MIN_COLUMNS - 1, 24)),
            None,
            "one column under the floor - no smaller size is declared"
        );
    }

    #[test]
    fn a_computed_size_shorter_than_the_floor_keeps_the_last_declared_size() {
        assert_eq!(
            declare_pane_size_if_due(false, size(80, 24), size(80, MIN_ROWS - 1)),
            None,
            "one row under the floor - no smaller size is declared"
        );
    }

    #[test]
    fn below_the_floor_in_both_dimensions_at_once_still_keeps_the_last_declared_size() {
        assert_eq!(
            declare_pane_size_if_due(false, size(80, 24), size(1, 1)),
            None,
            "a rectangle that has nearly vanished is held at the last floor-or-above size, \
             not declared at its own degenerate 1x1 floor"
        );
    }

    #[test]
    fn an_ended_pane_is_never_sent_a_declaration_even_above_the_floor() {
        assert_eq!(
            declare_pane_size_if_due(true, size(80, 24), size(100, 30)),
            None,
            "ended wins over every other case - a real, above-the-floor, genuinely changed \
             size is still refused"
        );
    }

    /// The bounded-declarations proof: a drag that passes through several viewport sizes
    /// rounding to the same cell pair, then crosses into a new one, then settles on its own
    /// final size - the coalescer emits exactly the distinct sizes actually crossed, never
    /// one per input, and always ends on the sequence's own last value.
    #[test]
    fn a_drag_emits_only_the_distinct_sizes_it_crosses_and_always_ends_on_the_last_one() {
        let drag = [
            size(80, 24),
            size(80, 24),
            size(80, 24), // sub-cell jitter: no new size yet
            size(81, 24), // crosses one column
            size(81, 24), // settles there briefly
            size(81, 25), // crosses one row too - the final size
        ];
        let sent = coalesce(size(80, 24), drag);
        assert_eq!(sent, vec![size(81, 24), size(81, 25)]);
        assert_eq!(sent.last(), Some(&size(81, 25)));
    }
}
