//! The terminal's own cell grid, measured from the font steg-ui's foundations name, at the
//! size and line height the server keeps ([`TerminalFont`])
//! (TASK-1.117's plan §2) - plain data, no `gpui::Window`/`Context` parameter, so this is
//! testable without a window.
//!
//! **The font family, resolved once (TASK-1.126's plan).** gpui 0.2.2's own
//! `TextSystem::resolve_font` (`gpui-0.2.2/src/text_system.rs`, read directly, not
//! guessed) tries the requested `Font.family`, and on failure tries gpui's *own* hardcoded
//! fallback stack (".ZedMono", "Helvetica", "Arial", ...) - never a `Font`'s own
//! `fallbacks` field, which is consulted only for a missing *glyph* inside an
//! already-resolved family. Asking for a family nobody has installed (TASK-1.126's own
//! bug: "JetBrains Mono" on a machine that only has Menlo) silently falls through to
//! whichever of gpui's own stack happens to be present - Helvetica on macOS, a
//! proportional font - which is why the cell width measured below drifted from every
//! glyph actually painted. [`resolve_family`] picks the first of `foundations::FONT_TERMINAL`
//! that `TextSystem::all_font_names()` (public, confirmed in the same file) reports as
//! installed, *before* asking gpui for it at all, so what is measured here and what
//! `terminal_element.rs` paints are resolved from the exact same name - resolving it twice,
//! independently, is the same bug class reintroduced at the next font change.

use std::sync::Arc;

use gpui::{Bounds, Pixels, Point, SharedString, Window, px};
use steg_ui::foundations;

use crate::font_setting::TerminalFont;

/// A terminal font's own metrics, measured again when a font setting changes, and what they
/// were measured from - carried alongside them so `terminal_element.rs` paints with the exact
/// family, size, features and fallbacks `cell_width` was measured from, never a second,
/// independently resolved one (module doc).
#[derive(Debug, Clone)]
pub struct CellMetrics {
    pub cell_width: Pixels,
    pub line_height: Pixels,
    pub family: SharedString,
    pub font_size: Pixels,
    pub ligatures: bool,
    /// The families tried, in order, for a character `family` has no glyph for.
    pub fallbacks: Arc<[String]>,
}

impl CellMetrics {
    /// Shapes ten `'M'`s in the chosen font and divides by ten -
    /// `spikes/task-1.1-terminal-library/probe-core/src/element.rs`'s own
    /// `Metrics::cell_width` technique (steg's own prior MIT code, written fresh here for
    /// this crate, not copied), with `line_height` taken from `chosen`, which with nothing
    /// chosen is the design's own value. A family that cannot be used leaves the one of
    /// `before`, or steg's own where there are no metrics yet.
    #[must_use]
    pub fn measure(window: &mut Window, chosen: &TerminalFont, before: Option<&Self>) -> Self {
        let text_system = window.text_system();
        let installed = text_system.all_font_names();
        let font_size = px(f32::from(chosen.size()));
        // A family that does not load is answered with another of gpui's own, without a word.
        let font_id = |name: &str| text_system.resolve_font(&gpui::font(name.to_owned()));
        let family = choose_family(
            chosen.family(),
            before.map(|metrics| metrics.family.as_ref()),
            &installed,
            |name| {
                let font = text_system.get_font_for_id(font_id(name))?;
                Some(font.family.to_string())
            },
            |name, character| {
                let advance = text_system.advance(font_id(name), font_size, character);
                advance.ok().map(|advance| advance.width)
            },
        );
        let mut metrics = Self {
            cell_width: px(0.0),
            line_height: px(f32::from(chosen.line_height())),
            fallbacks: fallback_order(chosen.fallbacks(), &family, &installed).into(),
            family: family.into(),
            font_size,
            ligatures: chosen.ligatures(),
        };
        let probe: gpui::SharedString = "MMMMMMMMMM".into();
        let run = gpui::TextRun {
            len: probe.len(),
            font: terminal_font(&metrics),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window
            .text_system()
            .shape_line(probe, font_size, &[run], None);
        metrics.cell_width = line.width / 10.0;
        metrics
    }

    /// How many whole rows of the grid fit inside `bounds` (the crop rule, when the
    /// window is smaller than the fixed grid) - never more than `max_rows`, since part 1
    /// never asks the grid to be taller than its own fixed row count. There is no
    /// equivalent `max_columns` here: a row's own column count is not reliably known on
    /// this branch (`model::Model`'s own doc), so how many columns of a row's own content
    /// are drawn is bounded only by the window's own pixel width, below.
    #[must_use]
    pub fn visible_rows(&self, bounds: Bounds<Pixels>, max_rows: u16) -> u16 {
        columns_that_fit(bounds.size.height, self.line_height).min(max_rows)
    }

    /// How many whole columns fit inside `bounds` - the one bound a row's own content is
    /// cropped to (module doc).
    #[must_use]
    pub fn visible_columns(&self, bounds: Bounds<Pixels>) -> u16 {
        columns_that_fit(bounds.size.width, self.cell_width)
    }
}

/// The first of `candidates` that `installed` names, or `candidates`'s own first entry if
/// none do (module doc) - pure, no `gpui` type in its signature, so a test can drive it
/// with a fake `installed` list and no window at all.
#[must_use]
pub fn resolve_family<'a>(candidates: &[&'a str], installed: &[String]) -> &'a str {
    candidates
        .iter()
        .find(|candidate| installed.iter().any(|name| name == *candidate))
        .or_else(|| candidates.first())
        .copied()
        .expect("foundations::FONT_TERMINAL always names at least one family")
}

/// The family to draw: steg's own with none chosen, the chosen one if it can be used, and
/// otherwise the one drawn before, or steg's own where nothing was.
fn choose_family(
    chosen: Option<&str>,
    before: Option<&str>,
    installed: &[String],
    resolved: impl Fn(&str) -> Option<String>,
    advance: impl Fn(&str, char) -> Option<Pixels>,
) -> String {
    let own = || resolve_family(foundations::FONT_TERMINAL, installed).to_owned();
    match chosen {
        None => own(),
        Some(name) if is_usable(name, installed, resolved, advance) => name.to_owned(),
        Some(_) => before.map_or_else(own, str::to_owned),
    }
}

/// Whether `name` is an installed family that loads as itself and is monospaced, judged by
/// measuring it. Nothing is asked of a name that is not installed, so a path is never read.
fn is_usable(
    name: &str,
    installed: &[String],
    resolved: impl Fn(&str) -> Option<String>,
    advance: impl Fn(&str, char) -> Option<Pixels>,
) -> bool {
    if !installed.iter().any(|family| family == name) || resolved(name).as_deref() != Some(name) {
        return false;
    }
    let widths = ['i', 'M', 'W', '.', ' '].map(|character| advance(name, character));
    widths[0].is_some() && widths.iter().all(|width| *width == widths[0])
}

/// The chosen fallbacks that are installed, in order, then steg's own list, each once and
/// none of them `family`.
fn fallback_order(chosen: &[String], family: &str, installed: &[String]) -> Vec<String> {
    let chosen = chosen.iter().filter(|name| installed.contains(name));
    let mut order: Vec<String> = Vec::new();
    for name in chosen
        .map(String::as_str)
        .chain(foundations::FONT_TERMINAL.iter().copied())
    {
        if name != family && !order.iter().any(|listed| listed == name) {
            order.push(name.to_owned());
        }
    }
    order
}

/// The regular font of `metrics`. The one description of the font that is measured and that
/// every run is painted with, so that the two cannot differ.
pub(crate) fn terminal_font(metrics: &CellMetrics) -> gpui::Font {
    let features = if metrics.ligatures {
        gpui::FontFeatures::default()
    } else {
        terminal_font_features()
    };
    gpui::Font {
        family: metrics.family.clone(),
        features,
        fallbacks: Some(gpui::FontFallbacks::from_fonts(metrics.fallbacks.to_vec())),
        weight: gpui::FontWeight::NORMAL,
        style: gpui::FontStyle::Normal,
    }
}

/// What turns `=>`-style operator ligatures off (R4), which they are unless turned on: an empty
/// feature list leaves the font's own default substitution, which is what draws `=>` as one
/// joined arrow glyph. A terminal font may key that substitution on `calt` (contextual
/// alternates) or `liga` (standard ligatures), so both are disabled -
/// `gpui::FontFeatures::disable_ligatures()` sets only `calt`, which is not enough on its own.
fn terminal_font_features() -> gpui::FontFeatures {
    gpui::FontFeatures(Arc::new(vec![
        ("calt".to_owned(), 0),
        ("liga".to_owned(), 0),
    ]))
}

/// The 0-based cell `(column, row)` that pixel point `point` falls in, inside `bounds` -
/// the exact inverse of `terminal_element::cell_origin` ("the one place that arithmetic is
/// done" for placing a cell, that function's own doc), used by task 10's mouse-event
/// handlers (`window.rs`) to turn a gesture's own pixel position into the column/row both
/// [`crate::mouse::mouse_report_bytes`] and the decision function's window-touching glue
/// want. `None` if `point` falls outside `bounds` altogether (`gpui::Bounds::contains`'s
/// own half-open convention: the grid's own letterboxed margin, or anywhere at or past its
/// last painted row/column) - a gesture this task has nowhere on the grid to place at all.
#[must_use]
pub fn cell_at_point(
    point: Point<Pixels>,
    bounds: Bounds<Pixels>,
    cell_width: Pixels,
    line_height: Pixels,
) -> Option<(u16, u16)> {
    if !bounds.contains(&point) {
        return None;
    }
    let column = columns_that_fit(point.x - bounds.origin.x, cell_width);
    let row = columns_that_fit(point.y - bounds.origin.y, line_height);
    Some((column, row))
}

/// The 0-based cell `(column, row)` pixel point `point` maps to, clamped to the nearest
/// cell still on a `max_columns` x `max_rows` grid instead of refusing it the way
/// [`cell_at_point`] does - task 10's second pull request, the Important finding's own
/// fix: once a button is captured (`window.rs`'s own `Window::capture_pointer`), a drag
/// or a release can report a real position anywhere on screen, even outside this
/// window's own bounds entirely (negative, or past its far edge) - xterm's own published
/// convention is to clamp such a gesture to the nearest edge cell, never to drop it, so
/// this is the one case [`cell_at_point`]'s own "nowhere to report" answer would be
/// wrong. `max_columns`/`max_rows` of `0` clamp to column/row `0` - there is no cell on a
/// grid with no columns or no rows at all, and `0` is the least wrong single answer.
#[must_use]
pub fn cell_at_point_clamped(
    point: Point<Pixels>,
    bounds: Bounds<Pixels>,
    cell_width: Pixels,
    line_height: Pixels,
    max_columns: u16,
    max_rows: u16,
) -> (u16, u16) {
    (
        clamped_cell_index(point.x - bounds.origin.x, cell_width, max_columns),
        clamped_cell_index(point.y - bounds.origin.y, line_height, max_rows),
    )
}

/// How many rows `y` is past the top (positive) or the bottom (negative) edge of `area`, counting
/// a part of one as a whole. Zero inside.
pub(crate) fn rows_past_edge(y: Pixels, area: Bounds<Pixels>, line_height: Pixels) -> i64 {
    let past = if y < area.top() {
        area.top() - y
    } else if y > area.bottom() {
        area.bottom() - y
    } else {
        return 0;
    };
    let rows = past / line_height;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a pointer is never near i64::MAX rows away, and the cast saturates"
    )]
    let whole = (rows.abs().ceil() * rows.signum()) as i64;
    whole
}

/// One axis of [`cell_at_point_clamped`] - floors `offset / cell_size` the same way
/// [`columns_that_fit`] does, but signed (`offset` can be negative: the point is before
/// `bounds`'s own origin on this axis) and clamped into `0..max` instead of letting a
/// negative or an overflowing value reach an unsigned cast at all.
fn clamped_cell_index(offset: Pixels, cell_size: Pixels, max: u16) -> u16 {
    if cell_size <= px(0.0) || max == 0 {
        return 0;
    }
    let index = (offset / cell_size).floor();
    if index <= 0.0 {
        return 0;
    }
    let last = f32::from(max - 1);
    if index >= last {
        return max - 1;
    }
    // SAFETY-free: `index` is checked above to sit strictly inside `0.0..last`, and
    // `last` is itself `max - 1` cast up from `u16`, so this cast back down can neither
    // truncate nor wrap.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "index is already clamped into 0..=max-1, a valid u16 range, just above"
    )]
    let clamped = index as u16;
    clamped
}

/// How many whole cells of `cell_size` fit in `available` - the pure arithmetic half of
/// `CellMetrics::visible_grid`, pulled out so it has its own tests with no `Window` at all.
#[must_use]
pub fn columns_that_fit(available: Pixels, cell_size: Pixels) -> u16 {
    if cell_size <= px(0.0) {
        return 0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a window's own pixel size divided by a cell's never approaches u16::MAX"
    )]
    let fit = (available / cell_size).floor() as u16;
    fit
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- resolve_family (AC#1/AC#2): the first candidate actually installed ------------

    #[test]
    fn the_first_installed_candidate_is_chosen_even_when_it_is_not_first_in_the_list() {
        let candidates = ["JetBrains Mono", "SF Mono", "Menlo"];
        let installed = ["Menlo".to_owned(), "Helvetica".to_owned()];
        assert_eq!(resolve_family(&candidates, &installed), "Menlo");
    }

    #[test]
    fn the_lists_own_first_candidate_is_chosen_when_it_is_installed() {
        let candidates = ["JetBrains Mono", "SF Mono", "Menlo"];
        let installed = ["JetBrains Mono".to_owned(), "Menlo".to_owned()];
        assert_eq!(resolve_family(&candidates, &installed), "JetBrains Mono");
    }

    #[test]
    fn falls_back_to_the_lists_own_first_candidate_when_none_are_installed() {
        let candidates = ["JetBrains Mono", "SF Mono", "Menlo"];
        let installed = ["Helvetica".to_owned(), "Arial".to_owned()];
        assert_eq!(resolve_family(&candidates, &installed), "JetBrains Mono");
    }

    #[test]
    fn a_pixel_size_that_divides_evenly_fits_exactly() {
        assert_eq!(columns_that_fit(px(100.0), px(10.0)), 10);
    }

    #[test]
    fn a_pixel_size_that_does_not_divide_evenly_floors_not_rounds() {
        // 109px at 10px a cell is 10.9 cells - floors to 10, never rounds up to 11 (a cell
        // that does not fully fit is not drawn, TASK-1.117's plan §2's own crop rule).
        assert_eq!(columns_that_fit(px(109.0), px(10.0)), 10);
    }

    #[test]
    fn zero_available_space_fits_nothing() {
        assert_eq!(columns_that_fit(px(0.0), px(10.0)), 0);
    }

    #[test]
    fn a_zero_sized_cell_fits_nothing_rather_than_dividing_by_zero() {
        assert_eq!(columns_that_fit(px(100.0), px(0.0)), 0);
    }

    // --- cell_at_point (task 10): the pixel-to-cell conversion, at cell edges and
    // outside the grid -------------------------------------------------------------

    fn grid() -> Bounds<Pixels> {
        Bounds::new(
            gpui::point(px(10.0), px(20.0)),
            gpui::size(px(80.0), px(60.0)),
        )
    }

    #[test]
    fn the_grids_own_top_left_corner_is_cell_zero_zero() {
        assert_eq!(
            cell_at_point(gpui::point(px(10.0), px(20.0)), grid(), px(8.0), px(10.0)),
            Some((0, 0))
        );
    }

    #[test]
    fn a_point_just_short_of_the_next_cell_still_belongs_to_the_first() {
        // One pixel inside the first cell's own right/bottom edge (8px wide, 10px tall)
        // still floors to (0, 0) - the same floor, never round, rule `columns_that_fit`
        // already proves.
        assert_eq!(
            cell_at_point(gpui::point(px(17.9), px(29.9)), grid(), px(8.0), px(10.0)),
            Some((0, 0))
        );
    }

    #[test]
    fn a_point_exactly_on_a_cell_boundary_belongs_to_the_next_cell() {
        // Exactly one cell width/height past the origin - the boundary itself belongs to
        // cell (1, 1), not (0, 0): `columns_that_fit`'s own floor rule applied at the
        // point a whole cell's worth of pixels has already been crossed.
        assert_eq!(
            cell_at_point(gpui::point(px(18.0), px(30.0)), grid(), px(8.0), px(10.0)),
            Some((1, 1))
        );
    }

    #[test]
    fn a_point_before_the_grids_own_origin_is_outside_it() {
        assert_eq!(
            cell_at_point(gpui::point(px(9.0), px(20.0)), grid(), px(8.0), px(10.0)),
            None
        );
        assert_eq!(
            cell_at_point(gpui::point(px(10.0), px(19.0)), grid(), px(8.0), px(10.0)),
            None
        );
    }

    #[test]
    fn a_point_one_pixel_inside_the_grids_own_far_edge_is_the_last_cell() {
        // `grid()` is 80x60 at an 8x10 cell, so its last cell is (9, 5); one pixel inside
        // its own far corner (89, 79) must still land there.
        assert_eq!(
            cell_at_point(gpui::point(px(89.0), px(79.0)), grid(), px(8.0), px(10.0)),
            Some((9, 5))
        );
    }

    #[test]
    fn a_point_at_or_past_the_grids_own_far_edge_is_outside_it() {
        // `Bounds::contains`'s own half-open convention (gpui's own doc on that method):
        // the far edge itself (origin + size, 90x80 here) is already outside.
        assert_eq!(
            cell_at_point(gpui::point(px(90.0), px(50.0)), grid(), px(8.0), px(10.0)),
            None
        );
        assert_eq!(
            cell_at_point(gpui::point(px(50.0), px(80.0)), grid(), px(8.0), px(10.0)),
            None
        );
        assert_eq!(
            cell_at_point(gpui::point(px(200.0), px(200.0)), grid(), px(8.0), px(10.0)),
            None
        );
    }

    // --- cell_at_point_clamped (task 10's second pull request): the clamp a captured
    // drag/release reads once the pointer has left the window entirely - never `None`
    // the way `cell_at_point` answers, always the nearest cell still on the grid. -------

    #[test]
    fn inside_the_grid_clamped_answers_the_same_as_the_refusing_version() {
        assert_eq!(
            cell_at_point_clamped(
                gpui::point(px(18.0), px(30.0)),
                grid(),
                px(8.0),
                px(10.0),
                10,
                6
            ),
            (1, 1)
        );
    }

    #[test]
    fn before_the_grids_own_origin_clamps_to_column_and_row_zero() {
        assert_eq!(
            cell_at_point_clamped(
                gpui::point(px(-500.0), px(-500.0)),
                grid(),
                px(8.0),
                px(10.0),
                10,
                6
            ),
            (0, 0)
        );
    }

    #[test]
    fn past_the_grids_own_far_edge_clamps_to_the_last_cell() {
        // `grid()` is 80x60 at an 8x10 cell: 10 columns, 6 rows, so the last cell is
        // (9, 5) - a point far past the far edge still lands there, never refused and
        // never wrapped past it.
        assert_eq!(
            cell_at_point_clamped(
                gpui::point(px(5000.0), px(5000.0)),
                grid(),
                px(8.0),
                px(10.0),
                10,
                6
            ),
            (9, 5)
        );
    }

    #[test]
    fn one_axis_outside_and_the_other_inside_clamp_independently() {
        // Far to the right, but a real row inside the grid (origin.y=20, offset 15,
        // floors to row 1) - each axis answers on its own, never both clamped just
        // because one of them was.
        assert_eq!(
            cell_at_point_clamped(
                gpui::point(px(5000.0), px(35.0)),
                grid(),
                px(8.0),
                px(10.0),
                10,
                6
            ),
            (9, 1)
        );
    }

    #[test]
    fn a_grid_with_no_columns_or_no_rows_clamps_to_zero_rather_than_underflowing() {
        assert_eq!(
            cell_at_point_clamped(
                gpui::point(px(18.0), px(30.0)),
                grid(),
                px(8.0),
                px(10.0),
                0,
                6
            ),
            (0, 1)
        );
        assert_eq!(
            cell_at_point_clamped(
                gpui::point(px(18.0), px(30.0)),
                grid(),
                px(8.0),
                px(10.0),
                10,
                0
            ),
            (1, 0)
        );
    }

    #[test]
    fn a_zero_sized_cell_clamps_to_zero_rather_than_dividing_by_zero() {
        assert_eq!(
            cell_at_point_clamped(
                gpui::point(px(18.0), px(30.0)),
                grid(),
                px(0.0),
                px(10.0),
                10,
                6
            ),
            (0, 1)
        );
    }

    // --- CellMetrics::visible_rows feeding cell_at_point_clamped (task 10's review round
    // 3, nit 2): a captured event's own row clamp must read the viewport's own visible
    // rows, never a model's row count directly - `CellMetrics`'s own fields are public
    // (this module's own doc), so this needs no `Window` at all, only `grid()`'s own
    // fixture bounds. The model can carry far more rows than the window currently shows
    // (history, or a resize the model has not caught up to yet); clamping to its own,
    // higher count instead of what is actually painted could clamp a release below the
    // bottom of the real viewport - the bug the review named. ---------------------------

    #[test]
    fn visible_rows_caps_a_captured_events_own_row_clamp_to_what_the_viewport_actually_shows() {
        let metrics = CellMetrics {
            cell_width: px(8.0),
            line_height: px(10.0),
            family: "test".into(),
            font_size: px(13.0),
            ligatures: false,
            fallbacks: [].into(),
        };
        // `grid()` is 60px tall at a 10px line height - 6 rows actually fit on screen,
        // whatever the model itself claims to hold.
        let model_row_count = 500;
        let max_rows = metrics.visible_rows(grid(), model_row_count);
        assert_eq!(
            max_rows, 6,
            "the viewport's own fit must win, not the model's own row count"
        );

        // A release reported far below the grid clamps to the viewport's own last row (5,
        // 0-based) when `max_rows` comes from `visible_rows` - clamping to
        // `model_row_count` directly instead (what `cell_for_captured_event` did before
        // this fix) would have answered row 499 instead, well past the real viewport.
        assert_eq!(
            cell_at_point_clamped(
                gpui::point(px(18.0), px(5000.0)),
                grid(),
                px(8.0),
                px(10.0),
                10,
                max_rows
            ),
            (1, 5)
        );
    }

    // --- a-window-to-work-in task 04, doc-15 R100: a pane held at the floor is drawn
    // --- cropped, through the same bounds-driven mechanism the test above already
    // --- proves - no new mechanism, the task's own words, confirmed directly for this
    // --- exact scenario: `size::declare_pane_size_if_due` stops redeclaring once a
    // --- pane's own rectangle would go under the 20x4 floor, so the model stays at its
    // --- last, floor-or-above size (20 columns, 4 rows here) while the pane's own real
    // --- rectangle keeps shrinking underneath it - `visible_rows`/`visible_columns`
    // --- read that real, current rectangle directly, never what was last declared,
    // --- so they report fewer than the model's own 20x4 the moment the rectangle is
    // --- smaller than that, with no further code of this task's own needed. -----------

    #[test]
    fn a_pane_held_at_the_floor_is_drawn_cropped_once_its_own_rectangle_shrinks_further() {
        let metrics = CellMetrics {
            cell_width: px(8.0),
            line_height: px(10.0),
            family: "test".into(),
            font_size: px(13.0),
            ligatures: false,
            fallbacks: [].into(),
        };
        let model_row_count = 4; // the held-at-the-floor model: MIN_ROWS rows exactly.
        let model_column_count = 20; // MIN_COLUMNS, the other half of the same floor.

        // The pane's own rectangle has shrunk well under what either dimension of the
        // floor needs in pixels (20 columns * 8px = 160px, 4 rows * 10px = 40px) - exactly
        // the state `declare_pane_size_if_due` would now refuse to redeclare for.
        let shrunk_rect = Bounds::new(
            gpui::point(px(0.0), px(0.0)),
            gpui::size(px(56.0), px(25.0)),
        );

        let visible_rows = metrics.visible_rows(shrunk_rect, model_row_count);
        let visible_columns = metrics.visible_columns(shrunk_rect);

        assert!(
            visible_rows < model_row_count,
            "fewer rows must fit than the floor-held model has: got {visible_rows}"
        );
        assert!(
            visible_columns < model_column_count,
            "fewer columns must fit than the floor-held model has: got {visible_columns}"
        );
        assert_eq!((visible_columns, visible_rows), (7, 2));
    }

    #[test]
    fn rows_past_an_edge_grow_with_the_distance_and_are_none_inside() {
        let area = Bounds::new(
            gpui::point(px(0.0), px(100.0)),
            gpui::size(px(50.0), px(200.0)),
        );
        let rows = |y| rows_past_edge(px(y), area, px(16.0));
        assert_eq!([rows(100.0), rows(200.0), rows(300.0)], [0; 3]);
        assert_eq!(
            [rows(99.0), rows(84.0), rows(83.0), rows(20.0)],
            [1, 1, 2, 5]
        );
        assert_eq!([rows(301.0), rows(316.0), rows(317.0)], [-1, -1, -2]);
    }

    // --- terminal_font_features (R4): operator ligatures off by default ----------------

    #[test]
    fn terminal_font_features_disables_calt_and_liga() {
        let features = terminal_font_features();
        let tags = features.tag_value_list();
        assert!(tags.contains(&("calt".to_string(), 0)));
        assert!(tags.contains(&("liga".to_string(), 0)));
    }

    // --- the chosen family and fallbacks (`choose-the-terminal-font-and-text-size` R5, R8),
    // --- over fake installed, resolved and advance answers ------------------------------

    fn installed() -> Vec<String> {
        ["Menlo", "Monaco", "Helvetica", "Symbols", "Broken"]
            .map(str::to_owned)
            .to_vec()
    }

    /// "Broken" loads as another family, and "Helvetica" is proportional.
    fn chosen_over(name: Option<&str>, before: Option<&str>) -> String {
        choose_family(
            name,
            before,
            &installed(),
            |name| Some(if name == "Broken" { "Helvetica" } else { name }.to_owned()),
            |name, character| {
                let is_narrow = name == "Helvetica" && character == 'i';
                Some(px(if is_narrow { 3.0 } else { 8.0 }))
            },
        )
    }

    #[test]
    fn an_installed_monospaced_family_is_chosen() {
        assert_eq!(chosen_over(Some("Monaco"), Some("Menlo")), "Monaco");
    }

    #[test]
    fn with_none_chosen_the_family_is_stegs_own() {
        assert_eq!(chosen_over(None, Some("Monaco")), "Menlo");
    }

    #[test]
    fn a_family_not_installed_keeps_the_one_before() {
        assert_eq!(chosen_over(Some("Nowhere"), Some("Monaco")), "Monaco");
    }

    #[test]
    fn a_family_that_cannot_be_used_on_opening_gives_stegs_own() {
        assert_eq!(chosen_over(Some("Nowhere"), None), "Menlo");
    }

    #[test]
    fn a_proportional_family_is_refused() {
        assert_eq!(chosen_over(Some("Helvetica"), Some("Monaco")), "Monaco");
    }

    #[test]
    fn a_family_that_loads_as_another_is_refused() {
        assert_eq!(chosen_over(Some("Broken"), Some("Monaco")), "Monaco");
    }

    #[test]
    fn a_path_given_as_a_name_is_refused_and_never_asked_for() {
        let usable = is_usable(
            "/System/Library/Fonts/Monaco.ttf",
            &installed(),
            |name| panic!("{name} was loaded"),
            |name, _| panic!("{name} was measured"),
        );
        assert!(!usable);
    }

    #[test]
    fn a_family_with_no_advance_for_a_character_is_refused() {
        let usable = is_usable(
            "Monaco",
            &installed(),
            |name| Some(name.to_owned()),
            |_, character| (character != 'W').then(|| px(8.0)),
        );
        assert!(!usable);
    }

    #[test]
    fn fallbacks_are_the_installed_chosen_ones_in_order_and_then_stegs_own() {
        let chosen = ["Symbols", "Nowhere", "Helvetica", "Menlo", "Symbols"].map(str::to_owned);
        assert_eq!(
            fallback_order(&chosen, "Monaco", &installed()),
            ["Symbols", "Helvetica", "Menlo", "JetBrains Mono", "SF Mono"]
        );
    }

    #[test]
    fn the_family_drawn_is_not_its_own_fallback() {
        assert_eq!(
            fallback_order(&["Monaco".to_owned()], "Monaco", &installed()),
            ["JetBrains Mono", "SF Mono", "Menlo"]
        );
    }
}
