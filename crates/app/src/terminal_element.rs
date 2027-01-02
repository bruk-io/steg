//! Paints the fixed grid read-only (TASK-1.117's plan §2): a window's own background in
//! the terminal theme's own `bg`, the grid from its top-left origin at its natural pixel
//! size, letterboxed if the window is bigger, cropped if smaller. Written fresh for this
//! crate, from gpui's own `canvas`/`ShapedLine` API and rustdoc - no GPL code read or
//! copied (R59; `.claude/rules/licence.md`); the general shape (a per-row shaping cache,
//! painting runs at `origin + cell_width * column`, a cursor quad) follows steg's own
//! prior MIT spike, `spikes/task-1.1-terminal-library/probe-core/src/element.rs`, which
//! already proved this technique on this exact pinned gpui version (decision-3).
//!
//! **Every cell its own column (TASK-1.126's plan).** Shaping a whole run as one
//! `ShapedLine` and trusting the font's own advances to position every glyph after the
//! first is only safe when every glyph in it actually lands on its own column boundary -
//! true for plain ASCII in a genuinely monospace font, not guaranteed for anything that
//! can trigger a glyph-level fallback (`Font.fallbacks`, metrics.rs's module doc), a wide
//! character, or any font whose advance is not exactly the cell width. The invariant this
//! task's AC#3 names - a glyph narrower or wider than a cell cannot move what follows it -
//! holds unconditionally, not only in that common case: [`shape_and_check_run`] shapes the
//! run once, then checks every glyph `ShapedLine` exposes (it `#[deref]`s to
//! `Arc<LineLayout>`, confirmed in gpui's own `text_system/line.rs`/`line_layout.rs`)
//! against the column its own grapheme owns. If every glyph already sits where the grid
//! says it must, the single shaped line is painted as one call - an optimisation guarded
//! by a runtime check that the invariant already holds for that specific run, not a quiet
//! exception to it. If any glyph does not, the run is re-shaped and painted grapheme by
//! grapheme instead, each its own tiny shaped line at its own column's explicit origin -
//! correct, at the cost of one shape/paint call per grapheme rather than one per run;
//! [`RowCache`] caches whichever of the two a run actually needed, so a cache hit never
//! replays the wrong path for the wrong run.
//!
//! **A run's own column never enters this check (second review finding).** The check
//! compares each glyph's position against the column its own grapheme owns *within the
//! run*, never the run's absolute column on the row: `shape_and_check_run` shapes only the
//! run's own text, never the row, so gpui's own glyph positions are already relative to the
//! run's start (confirmed in gpui's `line_layout.rs`). The row's absolute column is
//! [`cell_origin`]'s job alone, applied separately when painting. A first version of this
//! mixed the two spaces in, so any run not starting at column 0 - an ordinary colour
//! change mid-line, say - always "failed" the check and took the slow path regardless of
//! whether it was actually safe; verified fixed with a scratch debug count on a real line
//! mixing several mid-row, differently-coloured ASCII runs with a wide CJK character and an
//! emoji sharing one run: every ASCII run, wherever it sat on the row, took the fast,
//! single-line path, and only the run needing the fallback took the slow one.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    App, AsyncWindowContext, Bounds, ContentMask, DispatchPhase, ElementInputHandler, Entity,
    FocusHandle, FontStyle, FontWeight, Hsla, IntoElement, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Pixels, Point, ShapedLine, SharedString, StrikethroughStyle, Styled as _,
    Task, TextAlign, TextRun, UnderlineStyle, Window, canvas, div, fill, point, px,
};
use steg_sdk::{
    BlinkRequest, CellStyle, Cursor, CursorShape, FindMatch, Rgb, Row, RowId, Run, Underline,
};
use steg_ui::foundations::{AnsiColours, FIND_MATCH, TERMINAL_PADDING, TerminalTheme};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::AppWindow;
use crate::clock::{Clock, SystemClock};
use crate::ended::Seen;
use crate::metrics::CellMetrics;
use crate::model::{Model, columns_per_grapheme, run_columns};
use crate::scrollback::Scrollback;
use crate::selection::Selection;
use crate::size;

fn rgb_to_hsla(rgb: Rgb) -> Hsla {
    gpui::rgb(u32::from(rgb.r) << 16 | u32::from(rgb.g) << 8 | u32::from(rgb.b)).into()
}

/// The pane's own content padding (`padding-the-design-draws.R1`). Horizontal (left/right).
pub(crate) const CONTENT_PADDING_HORIZONTAL: Pixels = TERMINAL_PADDING.horizontal;
/// Same source as [`CONTENT_PADDING_HORIZONTAL`], vertical (top/bottom).
pub(crate) const CONTENT_PADDING_VERTICAL: Pixels = TERMINAL_PADDING.vertical;

/// How a run was painted, kept exactly as painted - so a cache hit replays the same path,
/// never mixing the fast path's single line with the slow path's per-grapheme one (module
/// doc).
#[derive(Clone)]
enum CachedRun {
    /// Every glyph already sat on its own column - the whole run painted as one line.
    /// Boxed: `ShapedLine` itself is large (its own `SmallVec` of decoration runs), and
    /// this variant would otherwise force every `PerGrapheme` clone to carry that size too.
    Whole(Box<ShapedLine>),
    /// At least one glyph did not - one tiny shaped line per grapheme, in the run's own
    /// left-to-right order, each painted at its own column (module doc).
    PerGrapheme(Rc<[ShapedLine]>),
}

/// Shaped rows kept between frames, so a row that has not changed costs no reshaping even
/// though the whole grid repaints every frame (gpui 0.2.2 has no partial-repaint primitive
/// for a `canvas` element - TASK-1.117's plan §2).
#[derive(Default)]
pub(crate) struct RowCache {
    lines: HashMap<u64, CachedRun>,
}

impl RowCache {
    fn painted(&mut self, key: u64, build: impl FnOnce() -> CachedRun) -> CachedRun {
        if let Some(cached) = self.lines.get(&key) {
            return cached.clone();
        }
        if self.lines.len() > 4096 {
            self.lines.clear();
        }
        let cached = build();
        self.lines.insert(key, cached.clone());
        cached
    }
}

/// Renders the fixed grid as one element: the window's own background first, then
/// whichever rows the current anchor calls for, cropped to whatever of it fits `bounds`
/// (TASK-1.117's plan §2).
///
/// Which rows those are - the live screen's own, unchanged, or `Scrollback::rows_to_draw`'s
/// own join otherwise (08-app-scroll-view, R3, reworked after review) - is computed inside
/// the paint closure below, at the moment of painting, from `model` and `scrollback`
/// together: the decision itself (`rows_to_draw`) still lives in `scrollback.rs`, tested
/// there with no window and no `Writer` (`app.md`), only *where it is called from* moved -
/// item 7's own fix. `rows_to_draw` borrows rather than clones every row's own content, so
/// this element must call it from somewhere that borrow can live exactly as long as the
/// paint itself and no longer; a canvas closure painting from an owned `Vec<Row>` captured
/// by `move`, the shape this had before this rework, would have needed that `Vec` cloned
/// fresh on every single frame instead (a real per-frame heap allocation for what is, most
/// of the time, exactly the live screen already sitting in `model`).
///
/// `focus_handle`/`entity` are TASK-1.121's own addition, for the one call in this crate
/// that must run from inside a real paint phase: `window.handle_input` ("should only be
/// called as part of the paint phase of element drawing", `input.rs`'s own doc) registers
/// the `EntityInputHandler` `AppWindow` implements, which is what lets a dead key, the
/// emoji picker or any other IME composition reach the program at all (`main.rs`'s own
/// `EntityInputHandler` impl; `keys.rs`'s own doc comment on the dedup this and
/// `on_key_down` - registered declaratively, in `main.rs`'s `render`, not here - together
/// guarantee). `last_bounds` is this element's own last-painted bounds, read back by
/// `AppWindow::bounds_for_range` to anchor the IME's candidate window at the terminal's own
/// cursor cell - `None` only before the first paint.
/// `cursor_fade`/`ended` are TASK-1.127's own addition - `cursor_fade` is this window's own
/// fade state (below), `ended` is whether the pane has ended (TASK-1.129), one of the
/// fade's own gates. Whether `scrollback` is currently scrolled (`Scrollback::is_scrolled`)
/// is the other: the live cursor's own `(x, y)` only means anything against the live
/// screen's own rows, so it is never painted while the anchor is holding somewhere back in
/// history instead - painting it anyway would place a blinking cursor over the wrong row.
/// Task 10's own review round 3 (the second Important finding's own fix): this element's
/// own paint closure also registers two window-level mouse listeners afresh every frame,
/// `window.on_mouse_event::<MouseMoveEvent>`/`::<MouseUpEvent>` ("register a mouse event
/// listener on the window for the next frame... cleared" when the next one paints,
/// `gpui`'s own doc - confirmed directly against the pinned source, never adapted from
/// Zed's own `terminal_view` crate, which this module's own doc already disclaims reading
/// for the mechanism, not the code), calling straight into `AppWindow::on_mouse_move`/
/// `on_mouse_up` through `entity`. Round 2's own fix instead called `Window::
/// capture_pointer` with the `gpui::HitboxId` *this* element's own canvas inserted - but
/// `on_mouse_move`/`on_mouse_up` were registered on the outer container `div` in
/// `window.rs::render`, a *different* element with its own, separate hitbox, so capturing
/// this one never helped them at all, and would have gone stale after one repaint anyway
/// (`next_hitbox_id` mints a fresh id every single `insert_hitbox` call, confirmed
/// directly against the pinned source - the Important finding on this task's second pull
/// request). Window-level listeners need no hitbox at all: they run for every matching
/// event the window receives, regardless of where the pointer is, which is exactly why
/// gpui's own terminal and editor crates reach for this mechanism for a drag that leaves
/// an element's own bounds (read for the mechanism and the dispatch phase they use, never
/// copied - R59, `.claude/rules/licence.md`) - macOS keeps delivering `mouseDragged:`/
/// `mouseUp:` to the window that received the matching `mouseDown:` even once the pointer
/// has left it, so no capture is needed for that either. The press itself stays an
/// ordinary element-level listener on the outer container (`window.rs::render`'s own
/// doc) - it must still land on this element's own grid to mean anything at all.
/// The matches to draw over the grid, and in what colours (`project/States.dc.html`, "Search in a
/// pane").
pub(crate) struct Highlights {
    /// Each match, and whether it is the current one.
    pub(crate) matches: Vec<(FindMatch, bool)>,
    pub(crate) fill: Hsla,
    pub(crate) current_fill: Hsla,
    /// The colour of the current one's text.
    pub(crate) current_text: Hsla,
}

/// The part of a match that is on one row of what is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MatchSpan {
    row: u16,
    columns: Range<u16>,
    is_current: bool,
}

/// Where `matches` are in `row_count` rows drawn from `view_top` down, of a grid `columns` wide.
/// The current one is last, so that it is over any it overlaps.
fn match_spans(
    matches: &[(FindMatch, bool)],
    view_top: RowId,
    row_count: usize,
    columns: u16,
) -> Vec<MatchSpan> {
    let mut spans: Vec<MatchSpan> = Vec::new();
    for (index, offset) in (view_top.offset..).take(row_count).enumerate() {
        let id = RowId { offset, ..view_top };
        let Ok(row) = u16::try_from(index) else {
            break;
        };
        for (found, is_current) in matches {
            if id < found.start.row || id > found.end.row {
                continue;
            }
            let from = if id == found.start.row {
                found.start.column
            } else {
                0
            };
            let to = if id == found.end.row {
                found.end.column
            } else {
                columns
            };
            spans.extend(visible_span(from..to, columns).map(|columns| MatchSpan {
                row,
                columns,
                is_current: *is_current,
            }));
        }
    }
    spans.sort_by_key(|span| span.is_current);
    spans
}

#[expect(
    clippy::too_many_arguments,
    reason = "each argument is a distinct, named input the grid, the input handler and the \
              cursor fade each need; bundling them would not make any of them optional or \
              grouped by a real relationship between them"
)]
pub(crate) fn terminal(
    model: Rc<RefCell<Model>>,
    scrollback: Rc<RefCell<Scrollback>>,
    selection: Rc<RefCell<Option<Selection>>>,
    highlights: Option<Highlights>,
    metrics: CellMetrics,
    theme: TerminalTheme,
    unfocused_outline_colour: Hsla,
    row_cache: Rc<RefCell<RowCache>>,
    focus_handle: FocusHandle,
    entity: Entity<AppWindow>,
    last_bounds: Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    cursor_fade: Rc<RefCell<CursorFadeState>>,
    ended: bool,
    end_words: Option<EndWords>,
    // `a-window-to-work-in` task 05 (R6): is this the tab's own current pane, computed by
    // the caller's own per-pane loop (`window.rs`'s `current_pane_for_display`) - never
    // read from `focus_handle` here, which answers a different question (see its own use
    // a few lines below, and `paint_cursor`'s own doc on the one that used to stand in for
    // this before this task).
    pane_focused: bool,
    cursor_animation_enabled: bool,
) -> impl IntoElement {
    div()
        .size_full()
        // The pane's own fill is behind this. It is see-through, so it is not painted again here.
        .child(
            canvas(
                move |_bounds, _window, _cx| (),
                move |bounds, (), window, cx| {
                    // Composes `pane.gap` with this axis's own content padding (module-level
                    // doc on `CONTENT_PADDING_HORIZONTAL`/`VERTICAL`;
                    // `padding-the-design-draws.R1`/`.R2`), through the one function every
                    // caller that needs the padded rectangle builds it through (`size.rs`'s
                    // own doc) - shadowed here, before this closure's own first read of
                    // `bounds`, so every later read (`window.handle_input`, `last_bounds.set`,
                    // `metrics.visible_rows`, `paint_grid`, `paint_cursor`) sees the padded
                    // rectangle with no further change, including the IME's own hit region
                    // (`last_bounds` is what `AppWindow::bounds_for_range` reads) and every
                    // pixel-to-cell conversion already merged from task 10, which reads
                    // `last_bounds` the same way.
                    // `a-window-to-work-in` task 03: `bounds` is now this pane's own
                    // rectangle (`crate::layout::pane_rectangles`), already inset by `pane.
                    // gap` both at the window's own edge and at every split boundary (that
                    // module's own doc) - composing `PANE_GAP.resting` here too would double
                    // it for every pane, so this composes the content padding alone.
                    let bounds = size::padded_bounds(
                        bounds,
                        CONTENT_PADDING_HORIZONTAL,
                        CONTENT_PADDING_VERTICAL,
                    );
                    window.handle_input(
                        &focus_handle,
                        ElementInputHandler::new(bounds, entity.clone()),
                        cx,
                    );
                    // Window-level, re-registered every paint (this function's own doc) - the
                    // drag and the release a captured pointer used to exist for, now reached
                    // regardless of any hitbox at all.
                    window.on_mouse_event({
                        let entity = entity.clone();
                        move |event: &MouseMoveEvent, phase, _window, cx| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            entity.update(cx, |view, cx| view.on_mouse_move(event, cx));
                        }
                    });
                    window.on_mouse_event({
                        let entity = entity.clone();
                        move |event: &MouseUpEvent, phase, _window, cx| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            entity.update(cx, |view, cx| view.on_mouse_up(event, cx));
                        }
                    });
                    let model_ref = model.borrow();
                    let scrollback_ref = scrollback.borrow();
                    // The viewport's own row budget, read fresh from this exact frame's
                    // `bounds` rather than a previous frame's approximation - `u16::MAX` as
                    // `max_rows` since this call wants the raw fit, not `model.row_count()`'s
                    // own cap (`rows_to_draw` crops to whatever it actually has regardless).
                    let viewport_rows = metrics.visible_rows(bounds, u16::MAX);
                    let rows = scrollback_ref.rows_to_draw(
                        model_ref.top_row(),
                        model_ref.rows(),
                        viewport_rows,
                    );
                    // By absolute row, not by screen position, so the highlight stays on its
                    // text whether the view follows the live screen or is scrolled back.
                    let selected = selected_columns(
                        selection.borrow().as_ref(),
                        scrollback_ref.view_top(model_ref.top_row(), viewport_rows),
                        rows.len(),
                    );
                    let mut found = highlights.as_ref().map_or_else(Vec::new, |highlights| {
                        match_spans(
                            &highlights.matches,
                            scrollback_ref.view_top(model_ref.top_row(), viewport_rows),
                            rows.len(),
                            model_ref.size().columns(),
                        )
                    });
                    let scrolled = scrollback_ref.is_scrolled(model_ref.top_row(), viewport_rows);
                    let end = end_words
                        .as_ref()
                        .filter(|_| !scrolled && viewport_rows > 0)
                        .map(|words| {
                            let lines = 1 + u16::from(words.second.is_some());
                            let output = output_rows(&rows);
                            (words, place_end_words(output, viewport_rows, lines))
                        });
                    if let Some(words) = &end_words {
                        let is_offered = end.is_some_and(|(_, place)| place.lines > 1);
                        match words.now.filter(|_| is_offered) {
                            Some(now) => words.seen.is_drawn(now),
                            None => {
                                words.seen.start_over();
                            }
                        }
                    }
                    let hidden = end.map_or(0, |(_, place)| place.hidden_rows);
                    found.retain_mut(|span| {
                        let row = span.row.checked_sub(hidden);
                        span.row = row.unwrap_or_default();
                        row.is_some()
                    });
                    // Starts above the pane by the rows hidden there, so a point still maps to
                    // the row drawn under it.
                    let hidden_height = metrics.line_height * f32::from(hidden);
                    last_bounds.set(Some(Bounds::new(
                        point(bounds.origin.x, bounds.origin.y - hidden_height),
                        gpui::size(bounds.size.width, bounds.size.height + hidden_height),
                    )));
                    paint_grid(
                        &rows[usize::from(hidden)..],
                        &selected[usize::from(hidden)..],
                        highlights
                            .as_ref()
                            .map(|highlights| (highlights, &found[..])),
                        &metrics,
                        &theme,
                        &row_cache,
                        bounds,
                        window,
                        cx,
                    );
                    if let Some((words, place)) = end {
                        paint_end_words(words, place, &metrics, bounds, window, cx);
                    }
                    // `is_scrolled` recomputes `Scrollback::drawn_anchor` a second time here -
                    // `rows_to_draw`, just above, already did once. Both are an `O(log n)`
                    // map lookup plus an `O(visible_rows)` walk at worst (`drawn_anchor`'s own
                    // doc), nowhere near the per-frame row-cloning item 7 exists to avoid, so
                    // this keeps the two calls independent and simple rather than threading a
                    // shared result through for one saved lookup.
                    if !scrolled {
                        paint_cursor(
                            &model_ref,
                            &metrics,
                            &theme,
                            unfocused_outline_colour,
                            bounds,
                            window,
                            cx,
                            &row_cache,
                            &cursor_fade,
                            ended,
                            pane_focused,
                            cursor_animation_enabled,
                            &entity,
                        );
                    }
                },
            )
            // `Canvas` carries its own `StyleRefinement`, empty by default (confirmed from
            // gpui's own `elements/canvas.rs`) - the wrapping div's own `size_full` does not
            // propagate to it. Found by running the real app: the canvas's own bounds came
            // back `0px` tall until this was added, which is why nothing painted at all.
            .size_full(),
        )
}

/// A fresh, empty cache - one per window, created once (TASK-1.117's plan's own file list:
/// `terminal_element.rs` owns this cache's type).
pub fn row_cache() -> Rc<RefCell<RowCache>> {
    Rc::new(RefCell::new(RowCache::default()))
}

/// A fresh cursor-fade state - one per window, created once, alongside [`row_cache`].
/// `clock` is this task's own addition (R8): the shipped app passes [`SystemClock`]
/// (`main.rs`'s one call site), the wall clock, so the dissolve looks and behaves exactly
/// as it does today; a scenario passes a clock of its own instead, so the same phase
/// arithmetic reaches a scripted point deterministically.
pub fn cursor_fade_state(clock: Rc<dyn Clock>) -> Rc<RefCell<CursorFadeState>> {
    Rc::new(RefCell::new(CursorFadeState {
        cycle_started_at: clock.now(),
        scheduled_wake: None,
        was_in_focus: false,
        clock,
    }))
}

/// Draws `rows` - the live screen's own, or `Scrollback::rows_to_draw`'s joined result,
/// whichever the caller decided on (`terminal`'s own doc) - never reading a `Model`
/// itself (Task 08: "`paint_grid`'s own `model.rows().iter()` becomes a parameter the
/// caller supplies"). Each entry is a borrow, never an owned clone (item 7, this task's
/// own rework): `rows.len()` stands in for `model.row_count()`'s old role, exactly equal
/// to it when `rows` is the live screen unchanged, and already capped to at most
/// `visible_rows` otherwise (`Scrollback::rows_to_draw`'s own doc), so this crops to
/// whichever is smaller the same way it always has.
///
/// Not unit-tested directly, and could not be made so without changing what it is: it
/// needs a real `Window` for `shape_and_check_run` (the same reason `every_glyph_sits_on_
/// its_own_column`, below, is not unit-tested either). What rows end up in its `rows`
/// parameter - the live screen, while following it, or scrollback joined in front of
/// however much of it is still visible otherwise - is the decision this task moved out to
/// be testable without one:
/// `scrollback.rs`'s own `rows_to_draw` tests prove exactly that, with no `Window` and no
/// `Writer` in sight, which is what R3's own acceptance test actually asks for ("the app's
/// model, given rows behind the live screen, draws them in place of the current screen
/// with no call to the writer").
///
/// Painted in three passes over the whole grid: run backgrounds, then the highlight over
/// `selected` (each row's selected columns) and the matches `found`, then glyphs.
/// `theme.selection` is opaque, so it must cover a cell's own background and must not cover its
/// text. The current match goes over the glyphs, with its own text painted again in the colour
/// that is for it.
#[expect(
    clippy::too_many_arguments,
    reason = "the grid, what is selected on it and the window's own paint handles are \
              separate inputs with no relationship a struct would name"
)]
fn paint_grid(
    rows: &[&Row],
    selected: &[Option<Range<u16>>],
    found: Option<(&Highlights, &[MatchSpan])>,
    metrics: &CellMetrics,
    theme: &TerminalTheme,
    row_cache: &Rc<RefCell<RowCache>>,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a terminal's own row count never approaches u16::MAX"
    )]
    let row_count = rows.len() as u16;
    let visible_rows = metrics.visible_rows(bounds, row_count);
    let visible_columns = metrics.visible_columns(bounds);
    let mut runs: Vec<(CachedRun, RunPlacement)> = Vec::new();
    // Those with text in the current match, in its colour.
    let mut current_runs: Vec<(CachedRun, RunPlacement)> = Vec::new();
    let spans = found.map_or(&[][..], |(_, spans)| spans);

    for (index, row) in rows.iter().enumerate().take(usize::from(visible_rows)) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a row index on a terminal screen never approaches u16::MAX"
        )]
        let row_index = index as u16;

        let mut column: u16 = 0;
        for run in row.iter() {
            let width = run_columns(run);
            if column >= visible_columns {
                break;
            }
            let text_run = to_text_run(run, theme, metrics);
            if text_run.len != 0 {
                let is_in_current = spans.iter().any(|span| {
                    span.is_current
                        && span.row == row_index
                        && span.columns.start < column.saturating_add(width)
                        && column < span.columns.end
                });
                let recoloured = found
                    .filter(|_| is_in_current)
                    .map(|(highlights, _)| in_colour(&text_run, highlights.current_text));
                let key = run_key(index, column, run, &text_run);
                let per_grapheme_width = columns_per_grapheme(run);
                let cached = row_cache.borrow_mut().painted(key, || {
                    shape_and_check_run(window, &run.text, text_run, metrics, per_grapheme_width)
                });
                let place = || RunPlacement {
                    start_column: column,
                    columns_per_grapheme: per_grapheme_width,
                    row: row_index,
                };
                let placement = place();
                paint_cached_run(
                    &cached,
                    &placement,
                    bounds.origin,
                    metrics,
                    |line, origin| {
                        paint_background(line, origin, metrics.line_height, window, cx);
                    },
                );
                if let Some(text_run) = recoloured {
                    let key = run_key(index, column, run, &text_run);
                    let cached = row_cache.borrow_mut().painted(key, || {
                        shape_and_check_run(
                            window,
                            &run.text,
                            text_run,
                            metrics,
                            per_grapheme_width,
                        )
                    });
                    current_runs.push((cached, place()));
                }
                runs.push((cached, placement));
            }
            column = column.saturating_add(width);
        }
    }

    for (row, columns) in (0..visible_rows).zip(selected) {
        if let Some(span) = columns
            .clone()
            .and_then(|columns| visible_span(columns, visible_columns))
        {
            let origin = cell_origin(
                bounds.origin,
                metrics.cell_width,
                metrics.line_height,
                span.start,
                row,
            );
            let size = gpui::size(
                metrics.cell_width * f32::from(span.end - span.start),
                metrics.line_height,
            );
            window.paint_quad(fill(Bounds::new(origin, size), theme.selection));
        }
    }

    let cells = |span: &MatchSpan| {
        let columns = visible_span(span.columns.clone(), visible_columns)?;
        let origin = cell_origin(
            bounds.origin,
            metrics.cell_width,
            metrics.line_height,
            columns.start,
            span.row,
        );
        let width = metrics.cell_width * f32::from(columns.end - columns.start);
        (span.row < visible_rows)
            .then(|| Bounds::new(origin, gpui::size(width, metrics.line_height)))
    };
    if let Some((highlights, spans)) = found {
        let others = spans.iter().filter(|span| !span.is_current);
        for cells in others.filter_map(cells) {
            window.paint_quad(fill(cells, highlights.fill).corner_radii(FIND_MATCH));
        }
    }

    for (cached, placement) in &runs {
        paint_cached_run(cached, placement, bounds.origin, metrics, |line, origin| {
            paint_glyphs(line, origin, metrics.line_height, window, cx);
        });
    }

    if let Some((highlights, spans)) = found {
        let current = spans.iter().filter(|span| span.is_current);
        for (row, cells) in current.filter_map(|span| Some((span.row, cells(span)?))) {
            window.paint_quad(fill(cells, highlights.current_fill).corner_radii(FIND_MATCH));
            let on_row = current_runs.iter().filter(|(_, run)| run.row == row);
            window.with_content_mask(Some(ContentMask { bounds: cells }), |window| {
                for (cached, placement) in on_row {
                    paint_cached_run(cached, placement, bounds.origin, metrics, |line, origin| {
                        paint_glyphs(line, origin, metrics.line_height, window, cx);
                    });
                }
            });
        }
    }
}

/// `run` with its text and lines in `colour`. Text that is not to be seen stays so.
fn in_colour(run: &TextRun, colour: Hsla) -> TextRun {
    let colour = if run.color.a == 0.0 {
        run.color
    } else {
        colour
    };
    TextRun {
        color: colour,
        background_color: None,
        underline: run.underline.map(|line| UnderlineStyle {
            color: Some(colour),
            ..line
        }),
        strikethrough: run.strikethrough.map(|line| StrikethroughStyle {
            color: Some(colour),
            ..line
        }),
        ..run.clone()
    }
}

/// How many of `rows` reach down to the last one with something on it.
fn output_rows(rows: &[&Row]) -> u16 {
    let drawn =
        |run: &Run| !run.text.trim().is_empty() || run.style.bg.is_some() || run.style.inverse;
    let count = rows
        .iter()
        .rposition(|row| row.iter().any(drawn))
        .map_or(0, |last| last + 1);
    u16::try_from(count).unwrap_or(u16::MAX)
}

/// What to say under the output of a program that has ended.
pub(crate) struct EndWords {
    pub(crate) first: SharedString,
    /// What can be done with the pane, if anything can.
    pub(crate) second: Option<SharedString>,
    pub(crate) colour: Hsla,
    /// Told whether the second line is on screen.
    pub(crate) seen: Rc<Seen>,
    /// The time, or `None` while the keys are for something else.
    pub(crate) now: Option<Instant>,
}

/// Where the words of an ended program go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EndWordsPlace {
    /// Rows of the grid left off the top to make room.
    hidden_rows: u16,
    /// The row of the pane the first line is on.
    row: u16,
    /// How many lines are drawn.
    lines: u16,
}

/// Under the output with an empty line between (`project/States.dc.html`, card 02). A pane too
/// full for that loses the empty line first, then its top rows: the end of the output is
/// usually why it was run. One without room for both `lines` keeps the first.
fn place_end_words(output_rows: u16, viewport_rows: u16, lines: u16) -> EndWordsPlace {
    let lines = lines.min(viewport_rows);
    let has_room = output_rows.saturating_add(1 + lines) <= viewport_rows;
    let row = output_rows + u16::from(output_rows > 0 && has_room);
    let hidden_rows = row.saturating_add(lines).saturating_sub(viewport_rows);
    EndWordsPlace {
        hidden_rows,
        row: row.saturating_sub(hidden_rows),
        lines,
    }
}

/// Paints the words of an ended program in the terminal's own type. They are steg's words, so
/// they are never a row of the grid, which is what can be selected and copied.
fn paint_end_words(
    words: &EndWords,
    place: EndWordsPlace,
    metrics: &CellMetrics,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let lines = std::iter::once(&words.first).chain(&words.second);
    for (row, text) in (place.row..).zip(lines.take(usize::from(place.lines))) {
        let run = TextRun {
            len: text.len(),
            font: crate::metrics::terminal_font(metrics),
            color: words.colour,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = shape_text(window, text, run, metrics.font_size);
        let origin = cell_origin(
            bounds.origin,
            metrics.cell_width,
            metrics.line_height,
            0,
            row,
        );
        paint_glyphs(&line, origin, metrics.line_height, window, cx);
    }
}

/// The selected columns of each of the `row_count` rows drawn from `view_top` down.
fn selected_columns(
    selection: Option<&Selection>,
    view_top: RowId,
    row_count: usize,
) -> Vec<Option<Range<u16>>> {
    (view_top.offset..)
        .take(row_count)
        .map(|offset| selection?.columns_on(RowId { offset, ..view_top }))
        .collect()
}

/// `columns` cropped to the columns the pane shows. `None` if none of them are shown.
fn visible_span(columns: Range<u16>, visible_columns: u16) -> Option<Range<u16>> {
    let end = columns.end.min(visible_columns);
    (columns.start < end).then_some(columns.start..end)
}

/// The pixel origin of the cell at (`column`, `row`) - the one place that arithmetic is
/// done, shared by every caller that places something on the grid (module doc; TASK-1.126's
/// plan names this the seam TASK-1.127's own cursor-fade work builds on next, kept clean of
/// how anything is actually painted).
#[must_use]
fn cell_origin(
    origin: Point<Pixels>,
    cell_width: Pixels,
    line_height: Pixels,
    column: u16,
    row: u16,
) -> Point<Pixels> {
    point(
        origin.x + cell_width * f32::from(column),
        origin.y + line_height * f32::from(row),
    )
}

/// The state of one of the cursor's six cell pieces at a point in its fade cycle
/// (TASK-1.127's plan, "Painting"; the design's own Cursor atom, option 2B,
/// `steg_ui::foundations::MOTION_CURSOR_FADE_SHADED_DISSOLVE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PieceState {
    /// The cursor's own colour.
    Whole,
    /// The flat colour half way between the cursor colour and the ground (the engineer's
    /// own wording: "not a dither") - one step on the way out, one on the way back.
    Shade,
    /// Nothing painted for this piece - the character under it, if any, shows through in
    /// its own colour (module doc, "Painting").
    Empty,
}

/// The state of all six of the cursor's cell pieces at `fraction_through_cycle` (`0.0` to
/// `1.0`, already reduced mod 1 by the caller). Pieces are row-major, `0` top-left to `5`
/// bottom-right; `order` (`MOTION_CURSOR_FADE_SHADED_DISSOLVE.order`) names which piece
/// goes out at which rank, `0` first, and returns in the reverse order. Every boundary is
/// derived from `order`, `step_fraction`, `phase_whole` and `phase_returning` - never six
/// literal percentages written here - so a second variant (a different order, step or
/// phase) is new data, not a rewrite of this function (TASK-1.127's plan, "hold the
/// animation as data").
///
/// For the piece of rank `r` (`0` to `order.len() - 1`): whole until
/// `phase_whole + r*step_fraction`; shade for one `step_fraction`; empty until
/// `(1 - phase_returning) + (order.len() - 1 - r)*step_fraction`; shade for one more
/// `step_fraction`; whole again from there. Table-tested against the engineer's own
/// table (every boundary, both edges of each half-open interval).
#[must_use]
fn piece_states_at(
    fraction_through_cycle: f32,
    order: &[i32; 6],
    step_fraction: f32,
    phase_whole: f32,
    phase_returning: f32,
) -> [PieceState; 6] {
    #[expect(
        clippy::cast_precision_loss,
        reason = "six pieces, nowhere near f32's precision limit"
    )]
    let piece_count = order.len() as f32;
    let return_start = 1.0 - phase_returning;
    let mut states = [PieceState::Whole; 6];
    for piece in 0_i32..6 {
        // `order` not naming every piece from 0 to 5 exactly once is a data error outside
        // this function's own reach (the exported constant's own shape, not something it
        // re-validates) - left `Whole`, the least surprising default, rather than panic.
        let Some(rank) = order.iter().position(|&p| p == piece) else {
            continue;
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "rank is 0..=5, nowhere near f32's precision limit"
        )]
        let rank = rank as f32;
        let shade_out_start = phase_whole + rank * step_fraction;
        let shade_out_end = shade_out_start + step_fraction;
        let shade_back_start = return_start + (piece_count - 1.0 - rank) * step_fraction;
        let shade_back_end = return_start + (piece_count - rank) * step_fraction;
        let state = if fraction_through_cycle < shade_out_start {
            PieceState::Whole
        } else if fraction_through_cycle < shade_out_end {
            PieceState::Shade
        } else if fraction_through_cycle < shade_back_start {
            PieceState::Empty
        } else if fraction_through_cycle < shade_back_end {
            PieceState::Shade
        } else {
            PieceState::Whole
        };
        #[expect(
            clippy::cast_sign_loss,
            reason = "piece is always 0..6, built from that exact range above"
        )]
        let piece_index = piece as usize;
        states[piece_index] = state;
    }
    states
}

/// What [`paint_cursor`] paints for the cursor's own cell, decided once as plain data (R1,
/// R2, R3; this intent's own plan, step 1) - no `gpui` type, no `Window`, so a test drives
/// every row without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CursorPaint {
    /// `cursor.visible` is false, or the pane has ended - nothing paints.
    Hidden,
    /// The six-piece fade runs this frame ([`paint_cursor_fade`]).
    Dissolve,
    /// A focused block cursor not dissolving: paints solid, but still reveals the
    /// character under it (R1) - the defect this task fixes, since nothing today ever
    /// draws it this way.
    Steady,
    /// An unfocused block cursor, or an explicit `BlockHollow` request (R2): an outline,
    /// the character already drawn beneath it left showing through.
    Hollow,
    /// `CursorShape::Underline`, unaffected (R3).
    Underline,
    /// `CursorShape::Bar`, unaffected (R3).
    Bar,
}

/// The plan [`paint_cursor`] paints from, and the one decision `apply_fade_schedule_decision`
/// reads (`matches!(plan, CursorPaint::Dissolve)`) to arm or cancel the next wake - the same
/// "one decision, read twice" PR 101 already established for the fade gate alone, now
/// extended to the paint choice this task adds.
///
/// `window_active` and `pane_focused` stay two separate booleans here, never pre-ANDed by
/// the caller (the orchestrator's own instruction, given after this task was cut, over the
/// plan's single `focused: bool`): collapsing them before this call would lose the proof
/// that keyboard focus needs *both* true, not only their conjunction read once. `focused` -
/// `window_active && pane_focused`, `paint_cursor`'s own `now_in_focus` - is computed once,
/// here, inside the one pure function, so a table test can still assert the two ways of
/// being unfocused separately, exactly as `should_show_cursor_fade`'s own two now-deleted
/// tests did.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "each is one term of the gate, and the table test names them one by one"
)]
fn cursor_paint_plan(
    shape: CursorShape,
    visible: bool,
    window_active: bool,
    pane_focused: bool,
    steady_requested: bool,
    animation_enabled: bool,
    reduce_motion: bool,
    ended: bool,
) -> CursorPaint {
    let focused = window_active && pane_focused;
    // An ended pane is drawn with no cursor (`project/States.dc.html`, card 02).
    if !visible || ended {
        return CursorPaint::Hidden;
    }
    match shape {
        CursorShape::Underline => return CursorPaint::Underline,
        CursorShape::Bar => return CursorPaint::Bar,
        CursorShape::BlockHollow => return CursorPaint::Hollow,
        CursorShape::Block => {}
    }
    if focused && !steady_requested && animation_enabled && !reduce_motion {
        return CursorPaint::Dissolve;
    }
    if !focused {
        // C2: deliberate - an unfocused pane and an explicit hollow-block request (above)
        // draw identically; recorded as an area of concern (C2) rather than a defect,
        // since a later mode that wants to tell them apart would need a signal this
        // variant does not carry.
        return CursorPaint::Hollow;
    }
    CursorPaint::Steady
}

/// The one place that decides which colour a given `plan` paints with (review finding
/// against PR 156/task 01: the outline painted in the session colour, not the design's
/// `text.secondary` - Atoms.dc.html, card 07, "Filled in the session colour when active; a
/// hollow outline otherwise"). This changes no decision about *which* `CursorPaint` variant
/// is chosen - `cursor_paint_plan` above is untouched - only what colour `Hollow` paints
/// with once chosen. `Hollow` is shared between an unfocused pane (R2) and an explicit
/// `CursorShape::BlockHollow` request (C2, above): this function reads only `plan`, never
/// why it is `Hollow`, so `hollow_colour` reaches both causes alike, the same way the shape
/// already did before this fix.
#[must_use]
fn cursor_paint_colour(plan: CursorPaint, session_colour: Hsla, hollow_colour: Hsla) -> Hsla {
    match plan {
        CursorPaint::Hidden | CursorPaint::Dissolve => unreachable!(
            "Hidden is handled by the early return above, and Dissolve by the \
             should_run branch above - cursor_paint_plan never returns either of them past \
             that point"
        ),
        CursorPaint::Hollow => hollow_colour,
        CursorPaint::Steady | CursorPaint::Underline | CursorPaint::Bar => session_colour,
    }
}

/// The six rectangles the cursor's own cell is divided into for the fade (TASK-1.127's
/// plan, "Painting"): two columns, three rows, row-major `0` top-left to `5` bottom-right.
/// Every column/row edge is computed once and rounded once (`floor`, matching
/// [`cell_origin`]'s own convention of whole-pixel placement), and every rectangle is built
/// from two of those already-rounded, adjacent edges - never a rounded half-width or
/// third-height doubled or tripled, which is exactly the kind of arithmetic that leaves a
/// seam or a gap when `cell_width`/`line_height` do not divide evenly by 2 or 3 (true at
/// the design's own 20px line height: `20.0 / 3.0 = 6.667`).
#[must_use]
fn cursor_piece_bounds(
    origin: Point<Pixels>,
    cell_width: Pixels,
    line_height: Pixels,
) -> [Bounds<Pixels>; 6] {
    let x0 = origin.x;
    let x_mid = (origin.x + cell_width / 2.0).floor();
    let x1 = origin.x + cell_width;
    let y0 = origin.y;
    let y_third = (origin.y + line_height / 3.0).floor();
    let y_two_thirds = (origin.y + line_height * 2.0 / 3.0).floor();
    let y1 = origin.y + line_height;

    let rect = |left: Pixels, top: Pixels, right: Pixels, bottom: Pixels| {
        Bounds::new(point(left, top), gpui::size(right - left, bottom - top))
    };
    [
        rect(x0, y0, x_mid, y_third),           // 0: top-left
        rect(x_mid, y0, x1, y_third),           // 1: top-right
        rect(x0, y_third, x_mid, y_two_thirds), // 2: middle-left
        rect(x_mid, y_third, x1, y_two_thirds), // 3: middle-right
        rect(x0, y_two_thirds, x_mid, y1),      // 4: bottom-left
        rect(x_mid, y_two_thirds, x1, y1),      // 5: bottom-right
    ]
}

/// How far through the dissolve's own cycle `now` falls, given when the current cycle
/// started and the cycle's own length (`0.0` to `1.0`, reduced mod 1) - this task's own
/// addition (R8): the one place the phase arithmetic lives, pulled out of
/// [`paint_cursor_fade`] because `Instant::elapsed()` always calls the real
/// `Instant::now()` internally, no matter what `cycle_started_at` holds, so it can never be
/// made to read a clock the caller controls. A plain subtraction instead - `now` is read
/// once, by the caller, from whatever [`Clock`] `CursorFadeState` holds, so this function
/// itself takes no `Clock` and reads no time of its own; passing two plain `Instant`s a
/// known `Duration` apart proves it without one. Saturates rather than go negative if `now`
/// is somehow before `cycle_started_at` (`Instant::saturating_duration_since`) - the wall
/// clock cannot do that, but a fake or scenario-controlled one could.
#[must_use]
fn fraction_through_cycle(now: Instant, cycle_started_at: Instant, cycle: Duration) -> f32 {
    let elapsed_seconds = now
        .saturating_duration_since(cycle_started_at)
        .as_secs_f32();
    let cycle_seconds = cycle.as_secs_f32();
    if cycle_seconds > 0.0 {
        (elapsed_seconds / cycle_seconds).rem_euclid(1.0)
    } else {
        0.0
    }
}

/// The duration from `fraction_through_cycle` to the next of the cycle's own boundaries,
/// built generically from `order_len`/`step_fraction`/`phase_whole`/`phase_returning`,
/// never six (or fourteen) literals (TASK-1.127's plan, "The driver"): the going-out
/// steps, the all-empty plateau's own start and end, and the returning steps.
/// `2*order_len + 2` boundaries in all (14 at the design's own six pieces): `phase_whole`,
/// then `phase_whole + i*step_fraction` for `i` in `1..=order_len` (reaching the all-empty
/// plateau's own start); `1 - phase_returning`, then `1 - phase_returning +
/// i*step_fraction` for `i` in `1..=order_len` (reaching `1.0`, which wraps to the next
/// cycle's `0.0`).
///
/// Pure - no `Instant`, no gpui type - so the caller supplies `fraction_through_cycle`
/// freshly computed from elapsed time every time, never from accumulating this function's
/// own previous answer (so a late wake never drifts).
#[must_use]
fn next_wake(
    fraction_through_cycle: f32,
    order_len: usize,
    step_fraction: f32,
    phase_whole: f32,
    phase_returning: f32,
    cycle: Duration,
) -> Duration {
    let return_start = 1.0 - phase_returning;
    let mut boundaries: Vec<f32> = Vec::with_capacity(2 * order_len + 2);
    boundaries.push(phase_whole);
    for i in 1..=order_len {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a handful of pieces, nowhere near f32's precision limit"
        )]
        let i = i as f32;
        boundaries.push(phase_whole + i * step_fraction);
    }
    boundaries.push(return_start);
    for i in 1..=order_len {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a handful of pieces, nowhere near f32's precision limit"
        )]
        let i = i as f32;
        boundaries.push(return_start + i * step_fraction);
    }
    debug_assert_eq!(boundaries.len(), 2 * order_len + 2);

    let next_boundary = boundaries
        .iter()
        .copied()
        .filter(|&boundary| boundary > fraction_through_cycle)
        .fold(None, |closest: Option<f32>, boundary| {
            Some(closest.map_or(boundary, |closest| closest.min(boundary)))
        })
        // Nothing strictly ahead in this cycle - the next boundary is the first one of the
        // next cycle, one full turn away.
        .unwrap_or(boundaries[0] + 1.0);

    cycle.mul_f32(next_boundary - fraction_through_cycle)
}

/// A flat blend of `toward` into `base`, by `strength` (`0.0` leaves `base` unchanged,
/// `1.0` is `toward`) - reuses gpui's own `Hsla::blend` (`color.rs`'s own doc: blends
/// `other` on top of `self` based on `other`'s own alpha, converting through `Rgba` rather
/// than lerping across the hue wheel) by giving `toward` the requested `strength` as its
/// alpha. This is what makes "flat colour, not a dither" (the engineer's own wording for
/// medium shade) hold: one blended colour, painted as a single fill, never a two-colour
/// pattern.
#[must_use]
fn blend(base: Hsla, toward: Hsla, strength: f32) -> Hsla {
    base.blend(Hsla {
        a: strength,
        ..toward
    })
}

/// The grapheme sitting at `(column)` on `row`, if any, with its own style, the column its
/// own run starts at, and how many columns each of its graphemes spans - the same run-walk
/// [`paint_grid`]'s own loop already does, pulled out so the cursor's own ground-coloured
/// glyph reveal (AC#4) has one grapheme to shape, not a whole run. `None` past the last
/// character on the line (nothing to redraw there - the cursor's own pieces paint directly
/// over the background, already correct with no glyph beneath them).
#[must_use]
fn grapheme_at(row: &Row, column: u16) -> Option<(&str, &CellStyle, u16, u16)> {
    let mut run_start_column = 0_u16;
    for run in row {
        let width = run_columns(run);
        if column < run_start_column.saturating_add(width) {
            let per_grapheme = columns_per_grapheme(run);
            if per_grapheme == 0 {
                return None;
            }
            let grapheme_rank = (column - run_start_column) / per_grapheme;
            let grapheme = run.text.graphemes(true).nth(usize::from(grapheme_rank))?;
            return Some((grapheme, &run.style, run_start_column, per_grapheme));
        }
        run_start_column = run_start_column.saturating_add(width);
    }
    None
}

/// Shapes `text` once, then checks whether every glyph it produced already sits on the
/// column its own grapheme owns (module doc). `columns_per_grapheme` is
/// [`columns_per_grapheme`]'s own result for the run being shaped - this function takes no
/// row-column parameter at all: the row's absolute column is [`cell_origin`]'s job alone,
/// applied separately when painting (second review finding, TASK-1.126). Returns the
/// single shaped line when the check passes, or re-shapes `text` one grapheme at a time
/// and returns that instead.
fn shape_and_check_run(
    window: &mut Window,
    text: &str,
    text_run: TextRun,
    metrics: &CellMetrics,
    columns_per_grapheme: u16,
) -> CachedRun {
    let whole = shape_text(window, text, text_run.clone(), metrics.font_size);
    if every_glyph_sits_on_its_own_column(&whole, text, metrics.cell_width, columns_per_grapheme) {
        return CachedRun::Whole(Box::new(whole));
    }
    let per_grapheme = text
        .graphemes(true)
        .map(|grapheme| {
            let mut grapheme_run = text_run.clone();
            grapheme_run.len = grapheme.len();
            shape_text(window, grapheme, grapheme_run, metrics.font_size)
        })
        .collect();
    CachedRun::PerGrapheme(per_grapheme)
}

/// A small, fixed tolerance for floating-point shaping/rounding, not for a glyph that is
/// genuinely a fraction of a pixel off the grid - TASK-1.126's own build-time risk, settled
/// once a real run showed what a truly monospace resolved font actually does.
const GLYPH_POSITION_EPSILON: Pixels = px(0.5);

/// Whether every glyph `shaped` carries sits exactly on the column its own grapheme owns,
/// relative to the run's own start - collects each glyph's own `(byte index, x position)`
/// pair (`shaped` `#[deref]`s to `gpui::LineLayout`, whose `runs` and their `glyphs` carry
/// `position` and `index`, gpui's own `line_layout.rs`) and hands every decision to
/// [`every_glyph_position_is_safe`], the plain function over that data this delegates to -
/// no `gpui` type reaches past this one, thin, gpui-facing wrapper (review finding,
/// TASK-1.126: split out so the actual decision is testable with no window at all).
fn every_glyph_sits_on_its_own_column(
    shaped: &ShapedLine,
    text: &str,
    cell_width: Pixels,
    columns_per_grapheme: u16,
) -> bool {
    let glyph_positions: Vec<(usize, Pixels)> = shaped
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter())
        .map(|glyph| (glyph.index, glyph.position.x))
        .collect();
    every_glyph_position_is_safe(text, &glyph_positions, cell_width, columns_per_grapheme)
}

/// The pure core of the per-glyph safety check (module doc). `glyph_positions` are each a
/// shaped glyph's own byte index into `text` and its own `x` position - both **relative to
/// the run's own start**: `shape_and_check_run` shapes only the run's own text, never the
/// row it sits in (confirmed in gpui's own `line_layout.rs`: "the position of this glyph in
/// its containing line", where the "line" here is this one run, shaped alone), so a glyph's
/// `position.x` is never an absolute column on the row. A run's own absolute column
/// (`cell_origin`'s own job, applied separately when painting) must never enter this
/// comparison - review finding, TASK-1.126: the first version of this function added it in
/// here too, so any run not starting at column 0 always compared its own run-relative
/// positions against an absolute expectation and always "failed", silently taking the slow
/// path on every row with more than one styled run.
#[must_use]
fn every_glyph_position_is_safe(
    text: &str,
    glyph_positions: &[(usize, Pixels)],
    cell_width: Pixels,
    columns_per_grapheme: u16,
) -> bool {
    let grapheme_starts: Vec<usize> = text
        .grapheme_indices(true)
        .map(|(start, _)| start)
        .collect();
    for &(index, position_x) in glyph_positions {
        let Some(grapheme_rank) = grapheme_starts.iter().rposition(|&start| start <= index) else {
            // No grapheme starts at or before this glyph's own byte index - gpui shaped
            // something this function cannot account for; treat as unsafe rather than
            // assume it is fine.
            return false;
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a single run's own grapheme count never approaches u16::MAX"
        )]
        let grapheme_rank = grapheme_rank as u16;
        let expected_x = cell_width * f32::from(grapheme_rank * columns_per_grapheme);
        if (position_x - expected_x).abs() > GLYPH_POSITION_EPSILON {
            return false;
        }
    }
    true
}

/// Where one run sits on the grid - bundled so [`paint_cached_run`] takes one placement
/// argument rather than three separate column/row numbers.
struct RunPlacement {
    start_column: u16,
    columns_per_grapheme: u16,
    row: u16,
}

/// Calls `paint` for whichever path `cached` took: the single shaped line at its own run-start
/// origin, or one tiny shaped line per grapheme, each at its own column's explicit origin
/// (module doc) - a glyph belonging to one grapheme can never move where the next
/// grapheme's own shaped line is painted, since each is its own call with its own origin.
fn paint_cached_run(
    cached: &CachedRun,
    placement: &RunPlacement,
    bounds_origin: Point<Pixels>,
    metrics: &CellMetrics,
    mut paint: impl FnMut(&ShapedLine, Point<Pixels>),
) {
    let origin_of = |column| {
        cell_origin(
            bounds_origin,
            metrics.cell_width,
            metrics.line_height,
            column,
            placement.row,
        )
    };
    match cached {
        CachedRun::Whole(shaped) => paint(shaped, origin_of(placement.start_column)),
        CachedRun::PerGrapheme(lines) => {
            for (index, shaped) in lines.iter().enumerate() {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a single run's own grapheme count never approaches u16::MAX"
                )]
                let grapheme_rank = index as u16;
                let column =
                    placement.start_column + grapheme_rank * placement.columns_per_grapheme;
                paint(shaped, origin_of(column));
            }
        }
    }
}

/// One shaped line's cell backgrounds, without its text.
fn paint_background(
    shaped: &ShapedLine,
    origin: Point<Pixels>,
    line_height: Pixels,
    window: &mut Window,
    cx: &mut App,
) {
    // Alignment is a no-op with `align_width: None` (gpui's `paint_line`), which preserves
    // how this painted before.
    if let Err(error) =
        shaped.paint_background(origin, line_height, TextAlign::default(), None, window, cx)
    {
        eprintln!("painting a run's background failed: {error}");
    }
}

/// One shaped line's text, with its underline and strikethrough. Same no-op alignment as
/// [`paint_background`].
fn paint_glyphs(
    shaped: &ShapedLine,
    origin: Point<Pixels>,
    line_height: Pixels,
    window: &mut Window,
    cx: &mut App,
) {
    if let Err(error) = shaped.paint(origin, line_height, TextAlign::default(), None, window, cx) {
        eprintln!("painting a run's text failed: {error}");
    }
}

/// The colour to draw: the theme's own when it is one of the sixteen, which is what makes a
/// window follow light and dark, and otherwise the RGB the program chose. `None` is the
/// default colour.
fn drawn_colour(sent: Option<Rgb>, ansi: Option<u8>, theme: &TerminalTheme) -> Option<Hsla> {
    ansi.and_then(|number| ansi_colour(number, &theme.ansi))
        .or_else(|| sent.map(rgb_to_hsla))
}

/// `None` above 15, which no server sends.
fn ansi_colour(number: u8, ansi: &AnsiColours) -> Option<Hsla> {
    Some(match number {
        0 => ansi.black,
        1 => ansi.red,
        2 => ansi.green,
        3 => ansi.yellow,
        4 => ansi.blue,
        5 => ansi.magenta,
        6 => ansi.cyan,
        7 => ansi.white,
        8 => ansi.bright_black,
        9 => ansi.bright_red,
        10 => ansi.bright_green,
        11 => ansi.bright_yellow,
        12 => ansi.bright_blue,
        13 => ansi.bright_magenta,
        14 => ansi.bright_cyan,
        15 => ansi.bright_white,
        _ => return None,
    })
}

fn to_text_run(run: &Run, theme: &TerminalTheme, metrics: &CellMetrics) -> TextRun {
    let style = &run.style;
    let mut fg = drawn_colour(style.fg, style.fg_ansi, theme).unwrap_or(theme.fg);
    let mut bg = drawn_colour(style.bg, style.bg_ansi, theme);
    if style.inverse {
        let swapped_bg = fg;
        fg = bg.unwrap_or(theme.bg);
        bg = Some(swapped_bg);
    }
    if style.invisible {
        fg = fg.opacity(0.0);
    } else if style.faint {
        fg = fg.opacity(0.5);
    }
    let underline_colour =
        drawn_colour(style.underline_colour, style.underline_ansi, theme).unwrap_or(fg);
    let underline = match style.underline {
        Underline::None => None,
        Underline::Curly => Some(UnderlineStyle {
            color: Some(underline_colour),
            thickness: px(1.0),
            wavy: true,
        }),
        // gpui 0.2.2's `UnderlineStyle` only distinguishes solid/wavy
        // (`text_system.rs`'s own field list) - Single/Double/Dotted/Dashed all paint
        // solid, a stated approximation doc-9's acceptance set does not depend on
        // telling apart (TASK-1.117's plan §2).
        Underline::Single | Underline::Double | Underline::Dotted | Underline::Dashed => {
            Some(UnderlineStyle {
                color: Some(underline_colour),
                thickness: px(1.0),
                wavy: false,
            })
        }
    };
    let strikethrough = style.strikethrough.then(|| StrikethroughStyle {
        color: Some(fg),
        thickness: px(1.0),
    });
    TextRun {
        len: run.text.len(),
        font: terminal_font(style, metrics),
        color: fg,
        background_color: bg,
        underline,
        strikethrough,
    }
}

/// The font this run paints with: the one `metrics` was measured from, in the run's weight
/// and style.
fn terminal_font(style: &CellStyle, metrics: &CellMetrics) -> gpui::Font {
    gpui::Font {
        weight: if style.bold {
            FontWeight::BOLD
        } else {
            FontWeight::NORMAL
        },
        style: if style.italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        },
        ..crate::metrics::terminal_font(metrics)
    }
}

fn shape_text(window: &mut Window, text: &str, run: TextRun, font_size: Pixels) -> ShapedLine {
    let text: SharedString = text.to_owned().into();
    window
        .text_system()
        .shape_line(text, font_size, &[run], None)
}

/// `drawn` is `run` as [`to_text_run`] resolved it. Its colours are what is hashed, never the
/// RGB that was sent: a shaped line keeps the colours it was shaped with, so one shaped in a
/// light window must not be found again in a dark one.
fn run_key(row: usize, column: u16, run: &Run, drawn: &TextRun) -> u64 {
    let mut hasher = DefaultHasher::new();
    row.hash(&mut hasher);
    column.hash(&mut hasher);
    run.text.hash(&mut hasher);
    drawn.color.hash(&mut hasher);
    drawn.background_color.hash(&mut hasher);
    run.style.bold.hash(&mut hasher);
    run.style.italic.hash(&mut hasher);
    run.style.inverse.hash(&mut hasher);
    run.style.invisible.hash(&mut hasher);
    run.style.faint.hash(&mut hasher);
    run.style.strikethrough.hash(&mut hasher);
    run.style.underline.hash(&mut hasher);
    // Review nit, fixed: a real stale-cache bug without this - two runs identical except
    // for underline colour collided on the same key, and the first one shaped won on a
    // cache hit, painting the wrong colour.
    drawn
        .underline
        .and_then(|underline| underline.color)
        .hash(&mut hasher);
    // Review nit, fixed: without this, the key relied on an unstated invariant (identical
    // text always carries the same east-asian-width classification, so no two cache
    // entries sharing a key ever actually need a different columns_per_grapheme) - true in
    // practice, but a literal hash of the field removes the need to rely on it at all.
    run.style.wide.hash(&mut hasher);
    hasher.finish()
}

/// This window's own cursor-fade state (TASK-1.127's plan): when the current fade cycle
/// started, whatever wake is currently scheduled for it (dropping it cancels it outright -
/// "if you drop a task it will be cancelled immediately", `gpui-0.2.2/src/executor.rs:54`,
/// the doc comment directly on `Task`), whether the *previous* paint found the window
/// active and this pane focused - compared against the current paint so a transition into
/// focus can be told apart from an ordinary repaint while already focused, with no gpui
/// subscription at all (0.2.2 exposes no public one for window activation; TASK-1.127's
/// plan) - and the clock this task's own addition reads time from (R8), so the phase this
/// state drives can be read from something other than the wall clock. One per window, held
/// alongside [`RowCache`] for the same reason: it must survive across repaints, never
/// rebuilt per paint.
pub(crate) struct CursorFadeState {
    cycle_started_at: Instant,
    scheduled_wake: Option<Task<()>>,
    was_in_focus: bool,
    clock: Rc<dyn Clock>,
}

impl Default for CursorFadeState {
    /// Defaults to [`SystemClock`], the wall clock, so this file's own unit tests - built
    /// before this task's seam existed - keep working unchanged (this task's own `task.md`).
    fn default() -> Self {
        let clock: Rc<dyn Clock> = Rc::new(SystemClock);
        Self {
            cycle_started_at: clock.now(),
            scheduled_wake: None,
            was_in_focus: false,
            clock,
        }
    }
}

impl CursorFadeState {
    /// Test-only: whether a next frame of the dissolve is waited for.
    #[cfg(test)]
    pub(crate) fn is_waking(&self) -> bool {
        self.scheduled_wake.is_some()
    }

    /// A key press (or a committed IME composition) shows the cursor whole at once and
    /// restarts the cycle (AC#2) - drops whatever wake was pending (it was targeting a
    /// boundary of a cycle that no longer applies) and starts a fresh one from now; the
    /// next paint, triggered by the caller's own `cx.notify()`, re-arms a wake for the new
    /// cycle if the gate is still open.
    pub(crate) fn show_whole(&mut self) {
        self.cycle_started_at = self.clock.now();
        self.scheduled_wake = None;
    }
}

/// A transition into focus - the window regaining activation, or (once a later task adds
/// a second focusable pane) this one gaining it - restarts the cycle from whole: decided
/// by the orchestrator against the engineer's own "stops, whole, when the window loses
/// focus" (regained focus starts fresh, never resumes a frozen mid-fade phase). Seen by
/// comparing `now_in_focus` against the *previous* paint's own `was_in_focus`, not a gpui
/// subscription (`CursorFadeState`'s own doc) - so this is noticed on whichever paint
/// happens to run next, not at the exact instant of the OS event. Called from every paint
/// unconditionally, before any early return on the cursor's own visibility (review
/// finding, nit: calling this only when the cursor is visible left `was_in_focus` stale
/// across a focus change that happened while the cursor was hidden).
fn update_focus_tracking(fade: &Rc<RefCell<CursorFadeState>>, now_in_focus: bool) {
    let mut fade_state = fade.borrow_mut();
    // `fade_state`'s own `Clock` (R8), never `Instant::now()` directly, so a scenario
    // holding or advancing its own clock sees the same regain-restarts-the-cycle
    // behaviour a live run would, rather than this reading real wall time underneath it.
    if now_in_focus && !fade_state.was_in_focus {
        fade_state.cycle_started_at = fade_state.clock.now();
    }
    fade_state.was_in_focus = now_in_focus;
}

/// The scheduling decision [`paint_cursor`] itself acts on (review finding: AC#3's own
/// "a test proves each case schedules no further frame" had nothing behind it beyond
/// the old gate's own boolean - this is the seam that lets a test reach the actual
/// mutation the gate drives, not just the gate's own value).
/// `should_run` is `true` only when the fade is actually going to paint this frame
/// (`matches!(cursor_paint_plan(...), CursorPaint::Dissolve)`, this task's own
/// replacement for the old `cursor.shape == CursorShape::Block &&
/// should_show_cursor_fade(...)`); when it is
/// `false`, whatever wake was pending is cleared - dropping the `Task` (`CursorFadeState`'s
/// own doc: "if you drop a task it will be cancelled immediately") cancels it outright, so
/// nothing further wakes the app for this window's cursor. No gpui `Window`/`Task`
/// construction is needed to prove this from a test: `Task::ready(())` (gpui's own
/// context-free constructor) stands in for a real pending wake, and this function treats
/// it the same either way - only whether `scheduled_wake` ends up `None` is observed.
///
/// Returns `should_run` unchanged - review finding, continued: this is also what
/// [`paint_cursor`] branches on to decide whether to call [`paint_cursor_fade`], the one
/// function that ever calls [`schedule_fade_wake`] (the only place `scheduled_wake` is
/// ever set to `Some`). By making the branch use *this call's own return value*, rather
/// than a second, separately-computed `should_run` that merely happens to agree with it,
/// the two conditions cannot drift apart - there is exactly one decision, read twice, not
/// two decisions that could disagree. A test cannot drive `paint_cursor_fade`/
/// `schedule_fade_wake` themselves without a real gpui `Window` (the same limitation
/// `every_glyph_sits_on_its_own_column` already has, TASK-1.126) - verified by the live
/// run instead, not a unit test - but this return value, asserted on directly below, is
/// what makes "the arm-a-new-wake path is only reachable when this returns `true`" a
/// property of the code's own structure, not an argument about it.
#[must_use]
fn apply_fade_schedule_decision(fade: &Rc<RefCell<CursorFadeState>>, should_run: bool) -> bool {
    if !should_run {
        fade.borrow_mut().scheduled_wake = None;
    }
    should_run
}

/// Drives TASK-1.127's own cursor fade and paints the cursor - the six-piece dissolve for
/// a focused, visible, blinking block cursor with Reduce Motion off, or the steady shape
/// this function has always drawn otherwise (module doc, "Painting"). `fade`/`entity` are
/// this task's own addition: `fade` is this window's own state, above; `entity` is this
/// window's own handle, needed so the timer's own async task (`schedule_fade_wake`, below)
/// can notify it once it fires.
#[expect(
    clippy::too_many_arguments,
    reason = "each argument is a distinct, named input the fade's own gate and painting \
              need; bundling them into one struct would not make any of them optional or \
              grouped by a real relationship"
)]
fn paint_cursor(
    model: &Model,
    metrics: &CellMetrics,
    theme: &TerminalTheme,
    unfocused_outline_colour: Hsla,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
    row_cache: &Rc<RefCell<RowCache>>,
    fade: &Rc<RefCell<CursorFadeState>>,
    ended: bool,
    // `a-window-to-work-in` task 05 (R6): is this the tab's own current pane - passed in
    // by `terminal`'s own caller (`window.rs`'s per-pane loop), never read from a
    // `FocusHandle` here any more (review found: the one `FocusHandle` this window ever
    // creates is shared, identically, by every pane's own call - it could never have told
    // panes apart, only ever answered "does the window have GPUI focus", the same
    // question `window_active` below already answers).
    pane_focused: bool,
    // The server's `cursor-animation` setting, as the window last heard it.
    animation_enabled: bool,
    entity: &Entity<AppWindow>,
) {
    let cursor = model.cursor();

    // Review finding (nit): this ran only after the `!cursor.visible` early return
    // below, which meant a focus loss/regain while the cursor happened to be hidden
    // left `was_in_focus` stale - a cursor that later becomes visible again could then
    // skip the intended refocus-restarts-the-cycle behaviour. Read fresh and applied
    // here, before any early return, so every paint updates it regardless of whether
    // the cursor is visible this frame.
    //
    // `window_active`: does the window, at the OS level, currently have input focus -
    // unaffected by this task, still read straight from `Window::is_window_active()`,
    // never from the pane-level `FocusHandle` the task above found was never actually
    // telling panes apart. `pane_focused`: is *this* pane the tab's own current one
    // (`a-window-to-work-in` task 05, R6) - the new, genuinely per-pane half of the pair.
    let window_active = window.is_window_active();
    let now_in_focus = window_active && pane_focused;
    update_focus_tracking(fade, now_in_focus);

    if !cursor.visible || ended {
        let _ = apply_fade_schedule_decision(fade, false);
        return;
    }

    let origin = cell_origin(
        bounds.origin,
        metrics.cell_width,
        metrics.line_height,
        cursor.x,
        cursor.y,
    );
    let size = gpui::size(metrics.cell_width, metrics.line_height);
    let colour = theme.cursor;

    let plan = cursor_paint_plan(
        cursor.shape,
        cursor.visible,
        window_active,
        pane_focused,
        matches!(cursor.blink_request, BlinkRequest::Steady),
        animation_enabled,
        cx.reduce_motion(),
        ended,
    );
    // The one call that decides whether to arm a new wake - `paint_cursor_fade` (the
    // only function that ever calls `schedule_fade_wake`) is reached only through this
    // exact return value, below, never a second, separately-computed condition that
    // could disagree with it (`apply_fade_schedule_decision`'s own doc). `plan` is also
    // what the match below paints from - the wake-cancel decision and the paint decision
    // both come from this one plan, preserving PR 101's own "one decision, read twice".
    let should_run = apply_fade_schedule_decision(fade, matches!(plan, CursorPaint::Dissolve));

    if should_run {
        paint_cursor_fade(
            model, metrics, theme, origin, cursor, window, cx, row_cache, fade, entity,
        );
        return;
    }

    match plan {
        // The early return above already handles `Hidden`, and the
        // `should_run` branch above already handles `Dissolve` - neither reaches here.
        CursorPaint::Hidden | CursorPaint::Dissolve => {
            unreachable!(
                "Hidden is handled by the early return above, and Dissolve \
                          by the should_run branch above - cursor_paint_plan never returns \
                          either of them past that point"
            )
        }
        CursorPaint::Steady => {
            // The same opaque fill a focused, non-dissolving block has always drawn -
            // but, unlike before this task, followed by the same glyph reveal the fade
            // uses (R1), so the character under the cursor is never fully hidden.
            window.paint_quad(fill(Bounds::new(origin, size), colour));
            let piece_bounds = cursor_piece_bounds(origin, metrics.cell_width, metrics.line_height);
            paint_cursor_glyph_reveal(
                model,
                metrics,
                theme,
                origin,
                cursor,
                &[PieceState::Whole; 6],
                &piece_bounds,
                window,
                cx,
                row_cache,
            );
        }
        CursorPaint::Hollow => {
            window.paint_quad(gpui::outline(
                Bounds::new(origin, size),
                cursor_paint_colour(plan, colour, unfocused_outline_colour),
                gpui::BorderStyle::default(),
            ));
        }
        CursorPaint::Underline => {
            let bar_height = px(2.0);
            let bar_origin = point(origin.x, origin.y + size.height - bar_height);
            window.paint_quad(fill(
                Bounds::new(bar_origin, gpui::size(size.width, bar_height)),
                colour,
            ));
        }
        CursorPaint::Bar => {
            let bar_width = px(2.0);
            window.paint_quad(fill(
                Bounds::new(origin, gpui::size(bar_width, size.height)),
                colour,
            ));
        }
    }
}

/// The animation [`paint_cursor_fade`] actually paints with (review finding 3, continued):
/// a named indirection with exactly one production caller, so a test can assert against
/// *this function's own return value* and know it is asserting against what production
/// uses - not a second, independent read of the same constant that merely happens to
/// agree with it today. Still the real, generated `steg_ui::foundations::MOTION_CURSOR_
/// FADE_SHADED_DISSOLVE` (doc-17 R121; TASK-1.136's own export) - this adds no logic, only
/// one name both the production call site and the table test go through.
#[must_use]
fn active_cursor_fade_pattern() -> steg_ui::foundations::MotionCursorFadeShadedDissolve {
    steg_ui::foundations::MOTION_CURSOR_FADE_SHADED_DISSOLVE
}

/// The six-piece dissolve itself, once [`paint_cursor`] has decided the gate is open and
/// the shape is a block: computes the fraction through the cycle from elapsed time (the
/// clock read once, here, in the imperative shell - everything downstream is a plain
/// `f32`/`Duration` through the pure functions above), paints the six pieces, reveals the
/// character beneath them in the ground colour (AC#4), and schedules the next wake.
#[expect(
    clippy::too_many_arguments,
    reason = "each argument is a distinct, named input the pieces, the glyph reveal and \
              the schedule each need"
)]
fn paint_cursor_fade(
    model: &Model,
    metrics: &CellMetrics,
    theme: &TerminalTheme,
    origin: Point<Pixels>,
    cursor: Cursor,
    window: &mut Window,
    cx: &mut App,
    row_cache: &Rc<RefCell<RowCache>>,
    fade: &Rc<RefCell<CursorFadeState>>,
    entity: &Entity<AppWindow>,
) {
    let pattern = active_cursor_fade_pattern();
    // The clock read once, here, in the imperative shell (module doc) - this task's own
    // addition (R8): `fade`'s own `Clock` rather than `Instant::now()` directly, so a
    // scenario can hold or advance what this reads. Everything downstream of `now` is the
    // plain, pure `fraction_through_cycle`.
    let (now, cycle_started_at) = {
        let fade_state = fade.borrow();
        (fade_state.clock.now(), fade_state.cycle_started_at)
    };
    let fraction = fraction_through_cycle(now, cycle_started_at, pattern.cycle);

    let states = piece_states_at(
        fraction,
        &pattern.order,
        pattern.step_fraction,
        pattern.phase_whole,
        pattern.phase_returning,
    );
    let piece_bounds = cursor_piece_bounds(origin, metrics.cell_width, metrics.line_height);
    let shade_colour = blend(theme.cursor, theme.bg, pattern.medium_shade_strength);

    for (index, state) in states.iter().enumerate() {
        match state {
            PieceState::Empty => {}
            PieceState::Whole => window.paint_quad(fill(piece_bounds[index], theme.cursor)),
            PieceState::Shade => window.paint_quad(fill(piece_bounds[index], shade_colour)),
        }
    }

    paint_cursor_glyph_reveal(
        model,
        metrics,
        theme,
        origin,
        cursor,
        &states,
        &piece_bounds,
        window,
        cx,
        row_cache,
    );

    let next = next_wake(
        fraction,
        pattern.order.len(),
        pattern.step_fraction,
        pattern.phase_whole,
        pattern.phase_returning,
        pattern.cycle,
    );
    schedule_fade_wake(entity, window, cx, next, fade);
}

/// Over the cursor's own cell, the character is drawn in the ground colour where the
/// cursor's pieces cover it and in its own colour elsewhere (AC#4). The character under
/// the cursor, if any, was already painted in its own colour by [`paint_grid`]'s ordinary
/// pass; this only re-paints the covered portion, clipped to each covered (`Whole`/
/// `Shade`, never `Empty`) piece's own rectangle in turn, so every `Empty` piece leaves
/// what was already there showing through untouched. Shaped once into the shared
/// [`RowCache`] (keyed by [`cursor_glyph_key`], never [`run_key`]'s own key space), so the
/// many wakes within one unchanged character cost no reshaping - only the clipped paint
/// calls repeat.
#[expect(
    clippy::too_many_arguments,
    reason = "each argument is a distinct, named input this needs; bundling them would not \
              make any of them optional or grouped by a real relationship"
)]
fn paint_cursor_glyph_reveal(
    model: &Model,
    metrics: &CellMetrics,
    theme: &TerminalTheme,
    origin: Point<Pixels>,
    cursor: Cursor,
    states: &[PieceState; 6],
    piece_bounds: &[Bounds<Pixels>; 6],
    window: &mut Window,
    cx: &mut App,
    row_cache: &Rc<RefCell<RowCache>>,
) {
    let Some(row) = model.rows().get(usize::from(cursor.y)) else {
        return;
    };
    let Some((grapheme, style, _run_start_column, _columns_per_grapheme)) =
        grapheme_at(row, cursor.x)
    else {
        return;
    };

    let text_run = cursor_letter_run(grapheme, style, theme, metrics);
    let key = cursor_glyph_key(cursor.y, cursor.x, grapheme, theme.bg);
    let cached = row_cache.borrow_mut().painted(key, || {
        CachedRun::Whole(Box::new(shape_text(
            window,
            grapheme,
            text_run,
            metrics.font_size,
        )))
    });
    let CachedRun::Whole(shaped) = cached else {
        // `shape_and_check_run`'s own per-grapheme path never mints a key through
        // `cursor_glyph_key` - this function always builds `CachedRun::Whole` above, so
        // reaching here would mean a collision with an ordinary run's own key, the same
        // risk every entry in this shared, un-namespaced `u64` cache already accepts
        // (`run_key`'s own doc). Nothing to paint rather than painting the wrong thing.
        return;
    };

    for (index, state) in states.iter().enumerate() {
        if matches!(state, PieceState::Empty) {
            continue;
        }
        let mask = ContentMask {
            bounds: piece_bounds[index],
        };
        window.with_content_mask(Some(mask), |window| {
            // Same no-op alignment as `paint_background` above: the mask already confines
            // this piece, so there is no wider box for `TextAlign` to align within.
            let _ = shaped.paint(
                origin,
                metrics.line_height,
                TextAlign::default(),
                None,
                window,
                cx,
            );
        });
    }
}

/// The character under a filled or dissolving cursor, as [`paint_cursor_glyph_reveal`] draws
/// it: in the theme's background (`choose-terminal-colour-themes` R12).
fn cursor_letter_run(
    grapheme: &str,
    style: &CellStyle,
    theme: &TerminalTheme,
    metrics: &CellMetrics,
) -> TextRun {
    TextRun {
        len: grapheme.len(),
        font: terminal_font(style, metrics),
        color: theme.bg,
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

/// A cache key for the cursor's own ground-coloured glyph reveal (AC#4) - distinct from
/// [`run_key`]'s own hashing (no style fields: the colour painted here is always the
/// ground, never the run's own, and `ground` differs between light and dark), salted so it cannot land in the same part of the key
/// space as an ordinary run by construction, rather than by the same luck every other
/// entry in this shared cache already relies on.
fn cursor_glyph_key(row: u16, column: u16, grapheme: &str, ground: Hsla) -> u64 {
    let mut hasher = DefaultHasher::new();
    "cursor-glyph-reveal".hash(&mut hasher);
    row.hash(&mut hasher);
    column.hash(&mut hasher);
    grapheme.hash(&mut hasher);
    ground.hash(&mut hasher);
    hasher.finish()
}

/// Replaces whatever wake was pending with a fresh one targeting `duration` from now.
/// Dropping the old `Task` (by overwriting `fade`'s own field) cancels it outright
/// (`CursorFadeState`'s own doc), so a paint that re-targets the schedule - because it ran
/// for some other reason, such as a model update, while a wake was already pending - never
/// races a timer that was about to fire for the old phase. The timer itself is gpui's own
/// `BackgroundExecutor::timer` (`executor.rs:357`), not a display-frame request: it sleeps
/// for exactly `duration` and nothing in between, then notifies this window's own entity so
/// the next paint re-evaluates the gate and either re-arms or stops.
fn schedule_fade_wake(
    entity: &Entity<AppWindow>,
    window: &mut Window,
    cx: &mut App,
    duration: Duration,
    fade: &Rc<RefCell<CursorFadeState>>,
) {
    let weak = entity.downgrade();
    let task = window.spawn(cx, async move |cx: &mut AsyncWindowContext| {
        cx.background_executor().timer(duration).await;
        let _ = weak.update(cx, |_, cx| cx.notify());
    });
    fade.borrow_mut().scheduled_wake = Some(task);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn menlo() -> CellMetrics {
        CellMetrics {
            cell_width: px(8.0),
            line_height: px(16.0),
            family: "Menlo".into(),
            font_size: px(13.0),
            ligatures: false,
            fallbacks: [].into(),
        }
    }

    use steg_sdk::FindPosition;

    use crate::selection::{CellPoint, Granularity, ScreenRows};

    #[test]
    fn a_match_covers_its_cells_on_each_row_it_runs_over() {
        let at = |offset, column| FindPosition {
            row: RowId { epoch: 1, offset },
            column,
        };
        let matches = [
            (
                FindMatch {
                    start: at(11, 8),
                    end: at(13, 2),
                },
                true,
            ),
            (
                FindMatch {
                    start: at(12, 3),
                    end: at(12, 5),
                },
                false,
            ),
            // Begins above what is drawn, and ends at the very start of a row.
            (
                FindMatch {
                    start: at(9, 4),
                    end: at(10, 0),
                },
                false,
            ),
        ];
        let view_top = RowId {
            epoch: 1,
            offset: 10,
        };
        let spans = match_spans(&matches, view_top, 3, 10);
        let spans: Vec<_> = spans
            .into_iter()
            .map(|span| (span.row, span.columns, span.is_current))
            .collect();
        // The current one last, to be over the other; its last row is below the view.
        assert_eq!(
            spans,
            [(2, 3..5, false), (1, 8..10, true), (2, 0..10, true)]
        );
        let other_epoch = RowId {
            epoch: 2,
            ..view_top
        };
        assert_eq!(match_spans(&matches, other_epoch, 3, 10), []);
    }

    #[test]
    fn hidden_text_in_the_current_match_stays_hidden() {
        let theme = steg_ui::foundations::steg_dark(gpui::red());
        let ground = gpui::blue();
        let recoloured = |style| {
            let run = Run {
                text: "secret".to_owned(),
                style,
            };
            in_colour(&to_text_run(&run, &theme, &menlo()), ground).color
        };
        assert_eq!(recoloured(style()), ground);
        let invisible = CellStyle {
            invisible: true,
            ..style()
        };
        assert!(recoloured(invisible).a == 0.0);
    }

    // --- pane_fill / cursor_paint_plan together (`a-window-to-work-in` task 05,
    // --- R6): the per-pane paint-plan logic, with no window at all - the one place
    // --- `pane_focused` is decided (`pane_id == current pane`) and the one place it is
    // --- spent, both real functions this file's own real call sites use, never a second,
    // --- test-only formula re-deriving the same answer. ---------------------------------

    /// Negative control (task 05's own "Done when"): hardcoding `pane_focused: true` for
    /// every pane (the scratch edit, run against this exact test, recorded on the pull
    /// request rather than kept here) makes every pane's own fill agree with the current
    /// one's and every cursor stop being hollow - caught by this test's own
    /// `else` branch assertions above, which no longer have anything to assert against.
    #[test]
    fn only_the_current_pane_gets_the_focused_fill_and_a_moving_cursor() {
        let window = steg_ui::foundations::Theme::with_default_session(
            steg_ui::foundations::Appearance::Dark,
        );
        let current_pane = steg_sdk::PaneId::from_raw(2);
        let every_pane = [
            steg_sdk::PaneId::from_raw(1),
            current_pane,
            steg_sdk::PaneId::from_raw(3),
        ];

        for pane_id in every_pane {
            // The exact function `render`'s own per-pane loop calls
            // (`window::pane_is_current`) - not a second, differently-worded `==` that
            // could silently drift from it.
            let pane_focused = crate::window::pane_is_current(pane_id, current_pane);
            let fill = crate::window::pane_fill(pane_focused, &window);
            let plan = cursor_paint_plan(
                CursorShape::Block,
                true,
                true,
                pane_focused,
                false,
                true,
                false,
                false,
            );
            if pane_id == current_pane {
                assert_eq!(
                    fill,
                    window.fill_raised(),
                    "the current pane's own fill must be the active surface"
                );
                assert_ne!(
                    plan,
                    CursorPaint::Hollow,
                    "the current pane's own cursor must not be hollow"
                );
            } else {
                assert_eq!(
                    fill,
                    window.fill_pane(),
                    "every other pane's own fill must be the inactive surface"
                );
                assert_eq!(
                    plan,
                    CursorPaint::Hollow,
                    "every other pane's own cursor must be hollow"
                );
            }
        }
    }

    // --- cell_origin (AC#3): the placement function, with no window at all -------------

    #[test]
    fn the_cell_after_an_eighty_character_line_sits_at_column_eighty() {
        let origin = point(px(0.0), px(0.0));
        let cell_width = px(8.0);
        let line_height = px(20.0);
        // An 80-character line fills columns 0..=79; the cursor that follows it sits on
        // column 80 - exactly where the eighty-first cell starts, never drifted by however
        // the eighty characters themselves were shaped (TASK-1.126's own acceptance
        // criterion).
        let after_the_line = cell_origin(origin, cell_width, line_height, 80, 0);
        assert_eq!(after_the_line, point(px(640.0), px(0.0)));
    }

    #[test]
    fn a_cells_origin_moves_down_by_a_whole_line_height_per_row() {
        let origin = point(px(0.0), px(0.0));
        let cell_width = px(8.0);
        let line_height = px(20.0);
        assert_eq!(
            cell_origin(origin, cell_width, line_height, 0, 3),
            point(px(0.0), px(60.0))
        );
    }

    #[test]
    fn a_cells_origin_is_offset_from_a_non_zero_bounds_origin() {
        let origin = point(px(100.0), px(50.0));
        let cell_width = px(8.0);
        let line_height = px(20.0);
        assert_eq!(
            cell_origin(origin, cell_width, line_height, 2, 1),
            point(px(116.0), px(70.0))
        );
    }

    // --- every_glyph_position_is_safe (AC#3): the pure core of the per-glyph safety
    // --- check, with no `gpui` type and no window at all --------------------------------

    #[test]
    fn a_run_whose_glyphs_are_all_on_grid_is_safe() {
        // Three one-byte ASCII graphemes, each landing exactly on its own run-relative
        // column - the shape a genuinely monospace font actually produces.
        let positions = [(0, px(0.0)), (1, px(10.0)), (2, px(20.0))];
        assert!(every_glyph_position_is_safe("abc", &positions, px(10.0), 1));
    }

    #[test]
    fn a_glyph_off_by_more_than_the_tolerance_is_unsafe() {
        // The third glyph sits 2px off its own expected column - well past
        // GLYPH_POSITION_EPSILON (0.5px) - as a proportional font's own advances would
        // produce.
        let positions = [(0, px(0.0)), (1, px(10.0)), (2, px(22.0))];
        assert!(!every_glyph_position_is_safe(
            "abc",
            &positions,
            px(10.0),
            1
        ));
    }

    #[test]
    fn positions_relative_to_the_run_are_safe_even_when_the_run_starts_at_a_non_zero_column() {
        // Review finding, TASK-1.126: the first version of this check compared these same
        // run-relative positions against an *absolute* row column, so any run not starting
        // at column 0 always "failed" here, regardless of whether the glyphs were actually
        // safe. These positions are exactly what gpui reports for a run shaped on its own
        // (confirmed by reading gpui's own line_layout.rs: a glyph's own position is
        // relative to the shaped line it came from, never the row) - the function must
        // judge them safe purely on their own terms, with no column of the row entering
        // this comparison at all (there is no such parameter to pass one through any more).
        let positions = [(0, px(0.0)), (1, px(10.0)), (2, px(20.0))];
        assert!(every_glyph_position_is_safe("xyz", &positions, px(10.0), 1));
    }

    fn style() -> CellStyle {
        CellStyle {
            fg: None,
            bg: None,
            bold: false,
            italic: false,
            faint: false,
            blink: false,
            inverse: false,
            invisible: false,
            strikethrough: false,
            overline: false,
            underline: Underline::Single,
            underline_colour: None,
            wide: steg_sdk::Wide::Narrow,
            link: false,
            fg_ansi: None,
            bg_ansi: None,
            underline_ansi: None,
        }
    }

    fn light() -> TerminalTheme {
        steg_ui::foundations::steg_light(gpui::black())
    }

    fn dark() -> TerminalTheme {
        steg_ui::foundations::steg_dark(gpui::black())
    }

    fn drawn_in(run: &Run, theme: &TerminalTheme) -> TextRun {
        to_text_run(run, theme, &menlo())
    }

    fn key_in(run: &Run, theme: &TerminalTheme) -> u64 {
        run_key(0, 0, run, &drawn_in(run, theme))
    }

    // --- the sixteen terminal colours ---------------------------------------------------

    /// What an older app draws for a numbered colour. No theme holds it.
    const SENT: Rgb = Rgb { r: 1, g: 2, b: 3 };

    fn run_with(style: CellStyle) -> Run {
        Run {
            text: "hi".to_owned(),
            style,
        }
    }

    /// Text, background and underline all in one of the sixteen.
    fn numbered(number: u8) -> CellStyle {
        CellStyle {
            fg: Some(SENT),
            bg: Some(SENT),
            underline_colour: Some(SENT),
            fg_ansi: Some(number),
            bg_ansi: Some(number),
            underline_ansi: Some(number),
            ..style()
        }
    }

    /// `project/Details.dc.html`, boards 01 "steg dark" and 02 "steg light", in the order the
    /// boards give them.
    const DESIGN_DARK: [u32; 16] = [
        0x2c2a33, 0xff8a80, 0x6fd3a0, 0xffc25e, 0x6fb1ff, 0xf277b5, 0x6fd0e0, 0xb0aeb9, 0x6f6d7a,
        0xffb0a8, 0x9be5bf, 0xffd78f, 0xb6ceff, 0xf8a5cf, 0xa3e3ee, 0xecebee,
    ];
    const DESIGN_LIGHT: [u32; 16] = [
        0x1b1a1f, 0xbf2c27, 0x14734a, 0x8f5300, 0x2463c9, 0xd6408c, 0x0f6f80, 0x63616b, 0x4f4d57,
        0xd9443e, 0x1f8f5e, 0xa86a10, 0x3d6fe0, 0xe0559c, 0x1b8799, 0x8b8993,
    ];

    #[test]
    fn each_of_the_sixteen_is_drawn_in_the_designs_colour_for_the_appearance() {
        for (theme, design) in [(light(), DESIGN_LIGHT), (dark(), DESIGN_DARK)] {
            for (number, hex) in (0_u8..).zip(design) {
                let expected: Hsla = gpui::rgb(hex).into();
                let drawn = drawn_in(&run_with(numbered(number)), &theme);
                assert_eq!(drawn.color, expected, "text {number}");
                assert_eq!(
                    drawn.background_color,
                    Some(expected),
                    "background {number}"
                );
                assert_eq!(
                    drawn.underline.unwrap().color,
                    Some(expected),
                    "underline {number}"
                );
            }
        }
    }

    #[test]
    fn inverse_swaps_the_themes_own_colours() {
        for theme in [light(), dark()] {
            let inverse = CellStyle {
                inverse: true,
                bg_ansi: Some(4),
                ..numbered(1)
            };
            let drawn = drawn_in(&run_with(inverse), &theme);
            assert_eq!(drawn.color, theme.ansi.blue);
            assert_eq!(drawn.background_color, Some(theme.ansi.red));
        }
    }

    #[test]
    fn a_colour_with_no_number_is_drawn_as_it_was_sent() {
        let by_value = CellStyle {
            fg_ansi: None,
            bg_ansi: None,
            underline_ansi: None,
            ..numbered(0)
        };
        // A number above fifteen is not one of the sixteen.
        for style in [by_value, numbered(16)] {
            for theme in [light(), dark()] {
                let drawn = drawn_in(&run_with(style.clone()), &theme);
                assert_eq!(drawn.color, rgb_to_hsla(SENT));
                assert_eq!(drawn.background_color, Some(rgb_to_hsla(SENT)));
                assert_eq!(drawn.underline.unwrap().color, Some(rgb_to_hsla(SENT)));
            }
        }
    }

    /// A theme from a file, which shares no colour with steg's two.
    fn from_a_file() -> TerminalTheme {
        let colour = |value: u32| Hsla::from(gpui::rgb(value));
        let base = dark();
        TerminalTheme {
            bg: colour(0x10_2030),
            fg: colour(0xab_cdef),
            ansi: AnsiColours {
                red: colour(0xd0_4010),
                blue: colour(0x10_40d0),
                ..base.ansi
            },
            ..base
        }
    }

    /// `choose-the-terminal-colour-themes` R9.
    #[test]
    fn one_run_is_drawn_in_each_themes_colours_and_is_not_reused() {
        let themes = [dark(), from_a_file()];
        for style in [
            numbered(1),
            CellStyle {
                inverse: true,
                bg_ansi: Some(4),
                ..numbered(1)
            },
        ] {
            let run = run_with(style.clone());
            let [own, file] = themes.map(|theme| drawn_in(&run, &theme));
            let expected = |theme: &TerminalTheme| {
                if style.inverse {
                    (theme.ansi.blue, theme.ansi.red)
                } else {
                    (theme.ansi.red, theme.ansi.red)
                }
            };
            for (drawn, theme) in [(&own, &themes[0]), (&file, &themes[1])] {
                let (text, ground) = expected(theme);
                assert_eq!(drawn.color, text);
                assert_eq!(drawn.background_color, Some(ground));
            }
            assert_eq!(file.underline.unwrap().color, Some(themes[1].ansi.red));
            assert_ne!(key_in(&run, &themes[0]), key_in(&run, &themes[1]));
        }
        let plain = run_with(CellStyle {
            inverse: true,
            ..style()
        });
        let drawn = drawn_in(&plain, &from_a_file());
        assert_eq!(drawn.color, from_a_file().bg);
        assert_eq!(drawn.background_color, Some(from_a_file().fg));
    }

    /// `choose-terminal-colour-themes` R12. A filled cursor and a dissolving one both draw
    /// their letter through `cursor_letter_run`, whatever colour the letter itself has.
    #[test]
    fn the_letter_under_a_filled_and_a_dissolving_cursor_is_the_themes_background() {
        let theme = from_a_file();
        for (is_steady, expected) in [(true, CursorPaint::Steady), (false, CursorPaint::Dissolve)] {
            let plan = cursor_paint_plan(
                CursorShape::Block,
                true,
                true,
                true,
                is_steady,
                true,
                false,
                false,
            );
            assert_eq!(plan, expected);
            let letter = cursor_letter_run("h", &numbered(1), &theme, &menlo());
            assert_eq!(letter.color, theme.bg, "{plan:?}");
        }
    }

    /// R10: a 24-bit colour, one of the 240 and one changed with OSC 4 all arrive with no
    /// number; one put back with OSC 104 arrives with its number again.
    #[test]
    fn under_a_files_theme_a_programs_own_colour_is_its_own_until_it_is_put_back() {
        let theme = from_a_file();
        for own in [
            Rgb {
                r: 10,
                g: 20,
                b: 30,
            },
            Rgb { r: 0, g: 0, b: 95 },
        ] {
            let style = CellStyle {
                fg: Some(own),
                bg: Some(own),
                underline_colour: Some(own),
                ..style()
            };
            let drawn = drawn_in(&run_with(style), &theme);
            assert_eq!(drawn.color, rgb_to_hsla(own));
            assert_eq!(drawn.background_color, Some(rgb_to_hsla(own)));
            assert_eq!(drawn.underline.unwrap().color, Some(rgb_to_hsla(own)));
        }
        let put_back = drawn_in(&run_with(numbered(1)), &theme);
        assert_eq!(put_back.color, theme.ansi.red);
    }

    #[test]
    fn a_run_shaped_in_light_is_not_reused_in_dark() {
        let only = |change: fn(&mut CellStyle)| {
            // Text given by value and no underline, which would take the text's colour: only
            // the changed colour can then differ between the two.
            let mut style = CellStyle {
                fg: Some(SENT),
                underline: Underline::None,
                ..style()
            };
            change(&mut style);
            run_with(style)
        };
        for (what, run) in [
            ("text", only(|style| style.fg_ansi = Some(1))),
            ("background", only(|style| style.bg_ansi = Some(1))),
            (
                "underline",
                only(|style| {
                    style.underline = Underline::Single;
                    style.underline_ansi = Some(1);
                }),
            ),
            ("default text", only(|style| style.fg = None)),
        ] {
            assert_ne!(key_in(&run, &light()), key_in(&run, &dark()), "{what}");
        }
        let by_value = run_with(CellStyle {
            fg: Some(SENT),
            ..style()
        });
        assert_eq!(key_in(&by_value, &light()), key_in(&by_value, &dark()));
    }

    /// Review nit, fixed: two runs identical except for `underline_colour` must not share
    /// a cache key, or the first one shaped wins on a cache hit and paints the wrong
    /// underline colour.
    #[test]
    fn two_runs_differing_only_in_underline_colour_get_different_keys() {
        let red = Rgb { r: 255, g: 0, b: 0 };
        let blue = Rgb { r: 0, g: 0, b: 255 };
        let run_red = Run {
            text: "hi".to_owned(),
            style: CellStyle {
                underline_colour: Some(red),
                ..style()
            },
        };
        let run_blue = Run {
            text: "hi".to_owned(),
            style: CellStyle {
                underline_colour: Some(blue),
                ..style()
            },
        };
        assert_ne!(key_in(&run_red, &light()), key_in(&run_blue, &light()));
    }

    #[test]
    fn two_runs_with_the_same_underline_colour_share_a_key() {
        let red = Rgb { r: 255, g: 0, b: 0 };
        let run = Run {
            text: "hi".to_owned(),
            style: CellStyle {
                underline_colour: Some(red),
                ..style()
            },
        };
        assert_eq!(key_in(&run, &light()), key_in(&run.clone(), &light()));
    }

    // --- every_glyph_sits_on_its_own_column (AC#3): not unit-tested, and why ------------
    //
    // This needs a real `ShapedLine` to inspect - gpui's own headless `TestAppContext`
    // would give one with no real window, but it is only exported behind gpui's own
    // `test-support` feature (confirmed: `#[cfg(any(test, feature = "test-support"))]` on
    // its re-export in gpui's `app.rs`), which this crate does not enable - adding it
    // would pull in `rand`, `leak-detection`/`backtrace`, and gpui's own `wayland`/`x11`
    // features (new dependencies, a new licence surface to check, unrelated to this bug),
    // not something to add silently for one test. A hand-built fake `ShapedLine` was the
    // other option tried and also found closed: `ShapedGlyph.id` is a `GlyphId`, and
    // `GlyphId`'s own inner field is `pub(crate)` (`gpui-0.2.2/src/text_system.rs`) - not
    // constructible from outside gpui at all, feature flag or not.
    //
    // Per this task's own plan, the stated fallback: `resolve_family` and `cell_origin`
    // keep their unit tests above; `every_glyph_sits_on_its_own_column` itself is verified
    // by the live run instead - a real attached terminal's text actually lines up, and the
    // PR's own screenshots (AC#4) are the recorded evidence of it, not a unit test.

    // --- piece_states_at (AC#1, AC#5): the pure step function, against the engineer's
    // --- own table (TASK-1.127's plan, "The pure core") ---------------------------------

    use PieceState::{Empty as E, Shade as S, Whole as W};

    const ORDER: [i32; 6] = [3, 0, 4, 2, 1, 5];
    const STEP: f32 = 0.03;
    const PHASE_WHOLE: f32 = 0.43;
    const PHASE_RETURNING: f32 = 0.18;

    #[test]
    fn piece_states_at_matches_the_engineers_own_table() {
        // Review finding (Important): the approved plan's own proof design read
        // `steg_ui::foundations::MOTION_CURSOR_FADE_SHADED_DISSOLVE` directly, "not
        // literals in the test" - as first built this read the local `ORDER`/`STEP`/
        // `PHASE_WHOLE`/`PHASE_RETURNING` consts instead, so a wrong exported value
        // would animate incorrectly with this test still green. Fixed, and tightened
        // further at review: calling `active_cursor_fade_pattern()` - the one function
        // `paint_cursor_fade` itself calls for this - rather than re-reading the same
        // named constant independently. Two separate reads of one global would still
        // agree today by construction (there is only one constant), which proves the
        // table against *a* value, not against what production is actually wired to;
        // going through the one production call site instead means a corruption of
        // that call site is what this test would catch, not a second copy of it.
        let pattern = active_cursor_fade_pattern();

        // Each row is a fraction at one of the cycle's own 14 boundaries, and the state
        // of pieces 0 through 5 at that instant - worked out independently from the
        // engineer's own per-rank table (TASK-1.127's plan), not from this function's own
        // formula, so this is a real check against the design, not the function checking
        // itself.
        let cases: &[(f32, [PieceState; 6])] = &[
            (0.00, [W, W, W, W, W, W]),
            (0.43, [W, W, W, S, W, W]),
            (0.46, [S, W, W, E, W, W]),
            (0.49, [E, W, W, E, S, W]),
            (0.52, [E, W, S, E, E, W]),
            (0.55, [E, S, E, E, E, W]),
            (0.58, [E, E, E, E, E, S]),
            (0.61, [E, E, E, E, E, E]),
            (0.82, [E, E, E, E, E, S]),
            (0.85, [E, S, E, E, E, W]),
            (0.88, [E, W, S, E, E, W]),
            (0.91, [E, W, W, E, S, W]),
            (0.94, [S, W, W, E, W, W]),
            (0.97, [W, W, W, S, W, W]),
        ];
        for (fraction, expected) in cases {
            assert_eq!(
                piece_states_at(
                    *fraction,
                    &pattern.order,
                    pattern.step_fraction,
                    pattern.phase_whole,
                    pattern.phase_returning,
                ),
                *expected,
                "at fraction {fraction}"
            );
        }
    }

    #[test]
    fn piece_states_at_boundaries_move_with_phase_whole_not_with_a_fixed_literal() {
        // Control: at the real `PHASE_WHOLE` (0.43), piece 3 (rank 0) is already shading
        // by 0.43. A smaller `phase_whole` must move that boundary earlier, proving the
        // 0.43 in the table above came from the parameter, not a literal written into
        // this function.
        let real = piece_states_at(0.43, &ORDER, STEP, PHASE_WHOLE, PHASE_RETURNING);
        assert_eq!(real[3], S);

        let moved = piece_states_at(0.43, &ORDER, STEP, 0.40, PHASE_RETURNING);
        assert_eq!(
            moved[3], E,
            "with phase_whole moved to 0.40, piece 3 should already be empty by 0.43, not \
             still shading at the old boundary"
        );
    }

    // --- cursor_piece_bounds (AC#1): the six-piece geometry, no seam or gap -------------

    #[test]
    fn adjacent_pieces_share_an_exact_edge_at_an_odd_cell_size() {
        let origin = point(px(0.0), px(0.0));
        let cell_width = px(7.0);
        let line_height = px(19.0);
        let bounds = cursor_piece_bounds(origin, cell_width, line_height);

        for (left, right) in [(0, 1), (2, 3), (4, 5)] {
            assert_eq!(
                bounds[left].origin.x + bounds[left].size.width,
                bounds[right].origin.x,
                "piece {left} and piece {right} should share an exact column edge"
            );
        }
        for (top, bottom) in [(0, 2), (2, 4), (1, 3), (3, 5)] {
            assert_eq!(
                bounds[top].origin.y + bounds[top].size.height,
                bounds[bottom].origin.y,
                "piece {top} and piece {bottom} should share an exact row edge"
            );
        }

        // The six pieces' own total area equals the cell's own area exactly - no gap, no
        // overlap, even though 7px/19px divide unevenly by 2 and 3.
        let total_area: f32 = bounds
            .iter()
            .map(|b| f32::from(b.size.width) * f32::from(b.size.height))
            .sum();
        assert_eq!(total_area, f32::from(cell_width) * f32::from(line_height));
    }

    #[test]
    fn the_bottom_right_piece_reaches_the_cells_own_true_far_edge() {
        let origin = point(px(100.0), px(50.0));
        let cell_width = px(19.0);
        let line_height = px(20.0);
        let bounds = cursor_piece_bounds(origin, cell_width, line_height);
        let far_corner = point(
            bounds[5].origin.x + bounds[5].size.width,
            bounds[5].origin.y + bounds[5].size.height,
        );
        assert_eq!(
            far_corner,
            point(origin.x + cell_width, origin.y + line_height)
        );
    }

    #[test]
    fn independently_rounded_piece_sizes_would_leave_a_gap_at_the_cells_own_far_edge() {
        // The control `cursor_piece_bounds` itself avoids: if the bottom-right piece's own
        // far corner were built from `origin + rounded_size * index` rather than the
        // bounds' own true `x1`/`y1`, an odd cell size leaves a gap.
        let origin = point(px(0.0), px(0.0));
        let cell_width = px(19.0);
        let line_height = px(20.0);
        let half_width = (cell_width / 2.0).floor();
        let third_height = (line_height / 3.0).floor();
        let buggy_bottom_right_origin = point(origin.x + half_width, origin.y + third_height * 2.0);
        let buggy_far_corner = point(
            buggy_bottom_right_origin.x + half_width,
            buggy_bottom_right_origin.y + third_height,
        );
        assert_ne!(
            buggy_far_corner,
            point(origin.x + cell_width, origin.y + line_height),
            "this control should miss the cell's own true far edge - if it doesn't, it no \
             longer demonstrates the bug cursor_piece_bounds avoids"
        );
    }

    // --- cursor_paint_plan (R1, R2, R3): the pure plan, against the engineer's own table,
    // --- in the same style as piece_states_at_matches_the_engineers_own_table above ----

    const EVERY_COMBO_OF_FOUR: [(bool, bool, bool, bool); 16] = [
        (false, false, false, false),
        (false, false, false, true),
        (false, false, true, false),
        (false, false, true, true),
        (false, true, false, false),
        (false, true, false, true),
        (false, true, true, false),
        (false, true, true, true),
        (true, false, false, false),
        (true, false, false, true),
        (true, false, true, false),
        (true, false, true, true),
        (true, true, false, false),
        (true, true, false, true),
        (true, true, true, false),
        (true, true, true, true),
    ];

    #[test]
    fn cursor_paint_plan_matches_the_engineers_own_table() {
        // shape = Block, focused (window_active && pane_focused both true): R1/R5 - every
        // row reveals the character, either by Dissolve (the new default: no explicit
        // steady request, the setting on, Reduce Motion off) or Steady (an explicit steady
        // request, the setting off, or Reduce Motion). An ended pane has no cursor, whatever else is true.
        let unless_ended = |ended, plan| if ended { CursorPaint::Hidden } else { plan };
        for &(steady_requested, animation_enabled, reduce_motion, ended) in &EVERY_COMBO_OF_FOUR {
            let expected = if ended {
                CursorPaint::Hidden
            } else if !steady_requested && animation_enabled && !reduce_motion {
                CursorPaint::Dissolve
            } else {
                CursorPaint::Steady
            };
            assert_eq!(
                cursor_paint_plan(
                    CursorShape::Block,
                    true,
                    true,
                    true,
                    steady_requested,
                    animation_enabled,
                    reduce_motion,
                    ended,
                ),
                expected,
                "focused (true, true), steady_requested={steady_requested}, \
                 animation_enabled={animation_enabled}, reduce_motion={reduce_motion}, ended={ended}"
            );
        }

        // shape = Block, unfocused one of the two separate ways a window/pane can be
        // unfocused (R2; the orchestrator's own instruction that the table still prove the
        // gate needs BOTH booleans, the proof `should_show_cursor_fade`'s own two deleted
        // tests - "the window is not active" and "the pane is not focused" - each held
        // separately): the window inactive with the pane still focused, and the window
        // active with the pane not focused, plus both false together, each across every
        // other dimension, including reduce_motion = true (R2, Q4 - unfocused is hollow
        // either way).
        for &(window_active, pane_focused) in &[(false, true), (true, false), (false, false)] {
            for &(steady_requested, animation_enabled, reduce_motion, ended) in &EVERY_COMBO_OF_FOUR
            {
                assert_eq!(
                    cursor_paint_plan(
                        CursorShape::Block,
                        true,
                        window_active,
                        pane_focused,
                        steady_requested,
                        animation_enabled,
                        reduce_motion,
                        ended,
                    ),
                    unless_ended(ended, CursorPaint::Hollow),
                    "window_active={window_active}, pane_focused={pane_focused}, \
                     steady_requested={steady_requested}, \
                     animation_enabled={animation_enabled}, reduce_motion={reduce_motion}, \
                     ended={ended}"
                );
            }
        }

        // shape = BlockHollow: Hollow for every other input (unchanged) - every focus
        // combination crossed with every (steady_requested, animation_enabled, reduce_motion, ended) row.
        for &(window_active, pane_focused) in
            &[(true, true), (false, true), (true, false), (false, false)]
        {
            for &(steady_requested, animation_enabled, reduce_motion, ended) in &EVERY_COMBO_OF_FOUR
            {
                assert_eq!(
                    cursor_paint_plan(
                        CursorShape::BlockHollow,
                        true,
                        window_active,
                        pane_focused,
                        steady_requested,
                        animation_enabled,
                        reduce_motion,
                        ended,
                    ),
                    unless_ended(ended, CursorPaint::Hollow),
                    "BlockHollow, window_active={window_active}, pane_focused={pane_focused}, \
                     steady_requested={steady_requested}, \
                     animation_enabled={animation_enabled}, reduce_motion={reduce_motion}, \
                     ended={ended}"
                );
            }
        }

        // shape = Underline / Bar (R3): their own shape for every other input - never
        // covered the whole cell, so nothing here changes them.
        for &(window_active, pane_focused) in
            &[(true, true), (false, true), (true, false), (false, false)]
        {
            for &(steady_requested, animation_enabled, reduce_motion, ended) in &EVERY_COMBO_OF_FOUR
            {
                assert_eq!(
                    cursor_paint_plan(
                        CursorShape::Underline,
                        true,
                        window_active,
                        pane_focused,
                        steady_requested,
                        animation_enabled,
                        reduce_motion,
                        ended,
                    ),
                    unless_ended(ended, CursorPaint::Underline),
                );
                assert_eq!(
                    cursor_paint_plan(
                        CursorShape::Bar,
                        true,
                        window_active,
                        pane_focused,
                        steady_requested,
                        animation_enabled,
                        reduce_motion,
                        ended,
                    ),
                    unless_ended(ended, CursorPaint::Bar),
                );
            }
        }

        // visible = false: Hidden for every shape, regardless of anything else.
        for shape in [
            CursorShape::Block,
            CursorShape::BlockHollow,
            CursorShape::Underline,
            CursorShape::Bar,
        ] {
            assert_eq!(
                cursor_paint_plan(shape, false, true, true, true, true, false, false),
                CursorPaint::Hidden,
                "visible = false, shape = {shape:?}"
            );
        }
    }

    // --- the words of an ended program --------------------------------------------------

    fn text_row(text: &str, bg: Option<Rgb>) -> Row {
        let style = CellStyle { bg, ..style() };
        vec![Run {
            text: text.to_owned(),
            style,
        }]
    }

    #[test]
    fn output_reaches_down_to_the_last_row_with_something_on_it() {
        let black = Some(Rgb { r: 0, g: 0, b: 0 });
        let (blank, text) = (text_row("  ", None), text_row("ok", None));
        let filled = text_row("  ", black);

        assert_eq!(output_rows(&[]), 0);
        assert_eq!(output_rows(&[&blank, &Vec::new()]), 0);
        assert_eq!(output_rows(&[&text, &blank, &text, &blank]), 3);
        assert_eq!(output_rows(&[&text, &filled, &blank]), 2);
    }

    #[test]
    fn end_words_go_under_the_output_and_never_off_the_pane() {
        let place = |output, viewport| {
            let place = place_end_words(output, viewport, 1);
            assert_eq!(place.lines, 1);
            (place.hidden_rows, place.row)
        };
        assert_eq!(place(0, 24), (0, 0), "nothing was printed");
        assert_eq!(place(2, 24), (0, 3), "an empty line between");
        assert_eq!(place(22, 24), (0, 23), "the last fit with an empty line");
        assert_eq!(place(23, 24), (0, 23), "no room for the empty line");
        assert_eq!(place(24, 24), (1, 23), "a full pane gives up its top row");
        assert_eq!(place(40, 24), (17, 23), "a grid taller than the pane");
        assert_eq!(place(1, 1), (1, 0));
    }

    #[test]
    fn two_lines_of_end_words_push_a_full_pane_up_by_two() {
        let place = |output, viewport| {
            let place = place_end_words(output, viewport, 2);
            (place.hidden_rows, place.row, place.lines)
        };
        assert_eq!(place(0, 24), (0, 0, 2), "nothing was printed");
        assert_eq!(place(2, 24), (0, 3, 2), "an empty line between");
        assert_eq!(place(21, 24), (0, 22, 2), "the last fit with an empty line");
        assert_eq!(place(22, 24), (0, 22, 2), "no room for the empty line");
        assert_eq!(place(23, 24), (1, 22, 2), "one row short");
        assert_eq!(place(24, 24), (2, 22, 2), "a full pane gives up two rows");
        assert_eq!(place(40, 24), (18, 22, 2), "a grid taller than the pane");
        assert_eq!(place(2, 2), (2, 0, 2));
        assert_eq!(place(1, 1), (1, 0, 1), "the first line stays");
        assert_eq!(place(0, 1), (0, 0, 1));
    }

    // --- cursor_paint_colour: the one place that picks which colour a plan paints with --

    #[test]
    fn cursor_paint_colour_only_hollow_uses_the_hollow_colour() {
        let session: Hsla = gpui::rgb(0x00_ff_00).into();
        let hollow: Hsla = gpui::rgb(0xff_00_ff).into();

        assert_eq!(
            cursor_paint_colour(CursorPaint::Hollow, session, hollow),
            hollow,
            "Hollow paints with the colour its caller gave it for hollow, not the session \
             colour"
        );

        for plan in [
            CursorPaint::Steady,
            CursorPaint::Underline,
            CursorPaint::Bar,
        ] {
            assert_eq!(
                cursor_paint_colour(plan, session, hollow),
                session,
                "{plan:?} is unaffected by this fix and still paints the session colour"
            );
        }
    }

    // --- apply_fade_schedule_decision (AC#3): the mechanism behind "schedules no
    // --- further frame", one closed case per test, not just the boolean gate ----------
    //
    // Review finding (Important): AC#3's own "a test proves each case schedules no
    // further frame" had nothing behind it - only the old `should_show_cursor_fade`'s
    // own boolean-gate tests existed (now deleted - see this task's own pull request for
    // the mapping from each of its seven cases onto a row of
    // `cursor_paint_plan_matches_the_engineers_own_table` above). These chain the real
    // plan function into the real scheduling-decision function `paint_cursor` itself
    // calls, and check the thing that actually stops a further wake: `scheduled_wake`
    // ending up `None`.

    /// Seeds a fresh [`CursorFadeState`] with a wake already pending - `Task::ready(())`
    /// needs no window or executor (gpui's own public constructor, confirmed by reading
    /// `executor.rs`), standing in for a real one so clearing it is actually exercised.
    /// The wall clock (`SystemClock`) is fine here: this helper's own tests never read
    /// `cycle_started_at` back, only `scheduled_wake`.
    fn fade_state_with_a_pending_wake() -> Rc<RefCell<CursorFadeState>> {
        let fade = cursor_fade_state(Rc::new(SystemClock));
        fade.borrow_mut().scheduled_wake = Some(Task::ready(()));
        fade
    }

    #[test]
    fn a_closed_gate_clears_any_pending_wake_for_every_named_case() {
        // Each row isolates exactly one way the gate can be closed (window not active,
        // pane not focused, cursor hidden, an explicit steady request, the setting off,
        // Reduce Motion on, ended) - every other input in the row is left at the value that would
        // otherwise leave the gate open, so a row proves its own named term, not some
        // other one that happens to also be unfavourable.
        //
        // Departure from the plan/task text (neither names this test): this task
        // flips `cursor_paint_plan`'s fifth input from `blink_requested` to
        // `steady_requested` - the *opposite* polarity (the old default needed an
        // explicit blink request to dissolve; the new default dissolves unless an
        // explicit steady request closes it). The fourth row here used to be "no blink
        // requested" (`blink_requested = false`) closing the gate under the old
        // default; under the new default that same `false` value would leave the gate
        // *open*, so this row is rewritten as "an explicit steady request"
        // (`steady_requested = true`), and the reduce-motion/ended rows are rewritten
        // with `steady_requested = false` so each still isolates only its own term -
        // confirmed by running this test with the old tuples substituted back in: row 4
        // fails (asserts a now-open gate is closed), and rows 5/6 pass for the wrong
        // reason (closed by the stale `steady_requested = true` they'd carry, not by
        // reduce_motion/ended alone).
        let closed_gate_cases: &[(bool, bool, bool, bool, bool, bool, bool)] = &[
            (false, true, true, false, true, false, false),
            (true, false, true, false, true, false, false),
            (true, true, false, false, true, false, false),
            (true, true, true, true, true, false, false),
            (true, true, true, false, false, false, false),
            (true, true, true, false, true, true, false),
            (true, true, true, false, true, false, true),
        ];
        for &(
            window_active,
            pane_focused,
            cursor_visible,
            steady_requested,
            animation_enabled,
            reduce_motion,
            ended,
        ) in closed_gate_cases
        {
            let plan = cursor_paint_plan(
                CursorShape::Block,
                cursor_visible,
                window_active,
                pane_focused,
                steady_requested,
                animation_enabled,
                reduce_motion,
                ended,
            );
            let gate = matches!(plan, CursorPaint::Dissolve);
            assert!(!gate, "this case should be closed: {closed_gate_cases:?}");
            let fade = fade_state_with_a_pending_wake();
            let should_run = apply_fade_schedule_decision(&fade, gate);
            // The return value, not only the side effect: `paint_cursor` branches to
            // `paint_cursor_fade` (the only caller of `schedule_fade_wake`, the only
            // place that ever arms a new wake) on this exact value - asserting it is
            // `false` here is what proves that branch is not reachable for this case,
            // not merely that the field this call also touches ended up `None`.
            assert!(
                !should_run,
                "a closed gate must never decide to run, case {gate:?} \
                 ({window_active}, {pane_focused}, {cursor_visible}, {steady_requested}, \
                 {animation_enabled}, {reduce_motion}, {ended})"
            );
            assert!(
                fade.borrow().scheduled_wake.is_none(),
                "a closed gate must clear any pending wake, case {gate:?} \
                 ({window_active}, {pane_focused}, {cursor_visible}, {steady_requested}, \
                 {animation_enabled}, {reduce_motion}, {ended})"
            );
        }
    }

    #[test]
    fn an_open_gate_leaves_a_pending_wake_alone() {
        // The complement of the test above: `apply_fade_schedule_decision` only ever
        // clears, never arms (`schedule_fade_wake` is the one place that arms, and it is
        // not this function's job) - an open decision must leave whatever was already
        // pending untouched.
        let fade = fade_state_with_a_pending_wake();
        let should_run = apply_fade_schedule_decision(&fade, true);
        assert!(
            should_run,
            "an open decision must say so in its own return value"
        );
        assert!(fade.borrow().scheduled_wake.is_some());
    }

    // --- fraction_through_cycle (R8): the phase arithmetic, pure - no Clock, no window --

    #[test]
    fn fraction_through_cycle_at_the_moment_the_cycle_starts_is_zero() {
        let start = Instant::now();
        assert_eq!(
            fraction_through_cycle(start, start, Duration::from_secs(2)),
            0.0
        );
    }

    #[test]
    fn fraction_through_cycle_a_quarter_in_is_one_quarter() {
        let start = Instant::now();
        let now = start + Duration::from_millis(500);
        let fraction = fraction_through_cycle(now, start, Duration::from_secs(2));
        assert!((fraction - 0.25).abs() < 1e-6, "got {fraction}");
    }

    #[test]
    fn fraction_through_cycle_past_a_full_turn_wraps_mod_one() {
        let start = Instant::now();
        // 2500ms into a 2000ms cycle is 1.25 turns through - wraps to 0.25, the same
        // fraction a scenario holding the clock one full cycle later would see, so the
        // dissolve never drifts across cycle boundaries.
        let now = start + Duration::from_millis(2500);
        let fraction = fraction_through_cycle(now, start, Duration::from_secs(2));
        assert!((fraction - 0.25).abs() < 1e-6, "got {fraction}");
    }

    #[test]
    fn fraction_through_cycle_before_the_cycle_started_saturates_to_zero() {
        // Defensive, not reachable from the wall clock (time only ever moves forward
        // there): a fake or scenario-controlled clock could still report `now` earlier
        // than `cycle_started_at` was recorded. `saturating_duration_since` keeps this at
        // the cycle's own start rather than go negative or panic.
        let now = Instant::now();
        let cycle_started_at = now + Duration::from_millis(1);
        assert_eq!(
            fraction_through_cycle(now, cycle_started_at, Duration::from_secs(2)),
            0.0
        );
    }

    // --- next_wake (AC#3): the schedule itself, pure, no window -------------------------

    #[test]
    fn next_wake_lands_exactly_on_the_next_boundary() {
        let cycle = Duration::from_millis(1400);
        // From fraction 0.40 (within the whole region), the next boundary is
        // `PHASE_WHOLE` (0.43) - 0.03 of the cycle away.
        let duration = next_wake(0.40, 6, STEP, PHASE_WHOLE, PHASE_RETURNING, cycle);
        let expected_seconds = 0.03 * cycle.as_secs_f32();
        assert!(
            (duration.as_secs_f32() - expected_seconds).abs() < 1e-4,
            "expected ~{expected_seconds}s, got {}s",
            duration.as_secs_f32()
        );
    }

    #[test]
    fn next_wake_from_just_before_the_wrap_lands_on_the_cycles_own_last_boundary() {
        let cycle = Duration::from_millis(1400);
        // `1.0` itself is always in the boundary set (`return_start + order_len*step`,
        // 0.82 + 6*0.03 = 1.00 at the design's own values) - the wrap is already an
        // ordinary boundary, not a special case, so from 0.99 the next wake is simply
        // 0.01 of the cycle away, landing exactly on it.
        let duration = next_wake(0.99, 6, STEP, PHASE_WHOLE, PHASE_RETURNING, cycle);
        let expected_seconds = 0.01 * cycle.as_secs_f32();
        assert!(
            (duration.as_secs_f32() - expected_seconds).abs() < 1e-3,
            "expected ~{expected_seconds}s, got {}s",
            duration.as_secs_f32()
        );
    }

    #[test]
    fn next_wake_falls_back_to_one_full_turn_when_nothing_is_strictly_ahead() {
        // Defensive, not expected from real elapsed-time input (always reduced into
        // `0.0..1.0` by `rem_euclid`, so always strictly below the cycle's own `1.0`
        // boundary): a `fraction_through_cycle` already at or past every real boundary
        // still returns a sane, forward-only answer - one full turn to the first
        // boundary of the cycle after this one - rather than panicking or returning a
        // non-positive duration.
        let cycle = Duration::from_millis(1400);
        let duration = next_wake(1.0, 6, STEP, PHASE_WHOLE, PHASE_RETURNING, cycle);
        let expected_seconds = PHASE_WHOLE * cycle.as_secs_f32();
        assert!(
            (duration.as_secs_f32() - expected_seconds).abs() < 1e-3,
            "expected ~{expected_seconds}s, got {}s",
            duration.as_secs_f32()
        );
    }

    /// Walks a full cycle by repeatedly calling `next_wake` from wherever the previous
    /// wake landed, counting how many wakes it takes to reach the cycle's own end -
    /// `next_wake`'s own schedule, not an assumed constant. `phase_returning` is taken as
    /// a parameter, not fixed at the real `PHASE_RETURNING`: a self-consistent cycle needs
    /// `phase_returning == order_len * step_fraction` (the returning region's own total
    /// width), which only holds for `order_len = 6` at the design's own `PHASE_RETURNING`
    /// (0.18 = 6*0.03) - the control below uses a different, still self-consistent, pair.
    fn count_wakes_across_a_full_cycle(
        order_len: usize,
        phase_returning: f32,
        cycle: Duration,
    ) -> u32 {
        let mut fraction = 0.0_f32;
        let mut wakes = 0_u32;
        loop {
            let duration = next_wake(
                fraction,
                order_len,
                STEP,
                PHASE_WHOLE,
                phase_returning,
                cycle,
            );
            fraction += duration.as_secs_f32() / cycle.as_secs_f32();
            wakes += 1;
            if fraction >= 1.0 - 1e-6 {
                break;
            }
            assert!(
                wakes <= 100,
                "did not converge - next_wake is not landing on real boundaries"
            );
        }
        wakes
    }

    #[test]
    fn a_full_traversal_of_the_cycle_yields_exactly_the_expected_number_of_wakes() {
        let cycle = Duration::from_millis(1400);
        assert_eq!(
            count_wakes_across_a_full_cycle(6, PHASE_RETURNING, cycle),
            2 * 6 + 2
        );
    }

    #[test]
    fn the_wake_count_follows_order_len_not_a_fixed_constant() {
        // Control: a different (still self-consistent: phase_returning = order_len*step)
        // piece count must change the boundary count too, proving `2*order_len + 2` is
        // not a hardcoded "14" this function happens to return.
        let cycle = Duration::from_millis(1400);
        let order_len = 5;
        #[expect(
            clippy::cast_precision_loss,
            reason = "a handful of pieces, nowhere near f32's precision limit"
        )]
        let phase_returning = order_len as f32 * STEP;
        assert_eq!(
            count_wakes_across_a_full_cycle(order_len, phase_returning, cycle),
            2 * order_len as u32 + 2
        );
    }

    // --- blend (AC#1): a flat colour, never a dither ------------------------------------

    #[test]
    fn blend_at_half_strength_is_the_rgb_midpoint() {
        let red: Hsla = gpui::rgb(0xff_00_00).into();
        let blue: Hsla = gpui::rgb(0x00_00_ff).into();
        let result = blend(red, blue, 0.5);
        let rgba = gpui::Rgba::from(result);
        assert!((rgba.r - 0.5).abs() < 1e-3, "r was {}", rgba.r);
        assert!((rgba.g - 0.0).abs() < 1e-3, "g was {}", rgba.g);
        assert!((rgba.b - 0.5).abs() < 1e-3, "b was {}", rgba.b);
    }

    #[test]
    fn blend_at_zero_strength_leaves_the_base_colour_unchanged() {
        let base: Hsla = gpui::rgb(0x33_66_99).into();
        let toward: Hsla = gpui::rgb(0xff_ff_ff).into();
        assert_eq!(blend(base, toward, 0.0), base);
    }

    // --- grapheme_at (AC#4): the cursor's own ground-coloured glyph reveal -------------

    fn narrow_run(text: &str) -> Run {
        Run {
            text: text.to_owned(),
            style: style(),
        }
    }

    fn wide_run(text: &str) -> Run {
        Run {
            text: text.to_owned(),
            style: CellStyle {
                wide: steg_sdk::Wide::Wide,
                ..style()
            },
        }
    }

    #[test]
    fn grapheme_at_finds_the_grapheme_in_a_single_run_row() {
        let row: Row = vec![narrow_run("hello")];
        let (grapheme, _style, run_start_column, per_grapheme) = grapheme_at(&row, 1).unwrap();
        assert_eq!(grapheme, "e");
        assert_eq!(run_start_column, 0);
        assert_eq!(per_grapheme, 1);
    }

    #[test]
    fn grapheme_at_finds_a_grapheme_at_a_non_zero_run_start_column() {
        // Two runs, same style shape: the second run's own grapheme must be found at its
        // own column, never the first run's (the same coordinate-space care TASK-1.126's
        // own review round took for `every_glyph_position_is_safe`).
        let row: Row = vec![narrow_run("abc"), narrow_run("xyz")];
        let (grapheme, _style, run_start_column, per_grapheme) = grapheme_at(&row, 4).unwrap();
        assert_eq!(grapheme, "y");
        assert_eq!(run_start_column, 3);
        assert_eq!(per_grapheme, 1);
    }

    #[test]
    fn grapheme_at_a_wide_character_reports_two_columns_per_grapheme() {
        let row: Row = vec![wide_run("\u{4f60}\u{597d}")];
        let (grapheme, _style, run_start_column, per_grapheme) = grapheme_at(&row, 0).unwrap();
        assert_eq!(grapheme, "\u{4f60}");
        assert_eq!(run_start_column, 0);
        assert_eq!(per_grapheme, 2);
    }

    #[test]
    fn grapheme_at_past_the_lines_own_end_is_none() {
        let row: Row = vec![narrow_run("hi")];
        assert!(grapheme_at(&row, 5).is_none());
    }

    #[test]
    fn grapheme_at_an_empty_row_is_none() {
        let row: Row = Vec::new();
        assert!(grapheme_at(&row, 0).is_none());
    }

    // --- cursor_glyph_key (AC#4): distinct from run_key's own key space -----------------

    #[test]
    fn cursor_glyph_key_differs_from_an_ordinary_runs_key_for_the_same_text() {
        let run = Run {
            text: "e".to_owned(),
            style: style(),
        };
        let theme = light();
        assert_ne!(
            cursor_glyph_key(0, 1, "e", theme.bg),
            run_key(0, 1, &run, &to_text_run(&run, &theme, &menlo()))
        );
    }

    #[test]
    fn a_cursor_glyph_shaped_in_light_is_not_reused_in_dark() {
        assert_ne!(
            cursor_glyph_key(0, 1, "e", light().bg),
            cursor_glyph_key(0, 1, "e", dark().bg)
        );
    }

    // --- CursorFadeState::show_whole (AC#2): no window at all ---------------------------

    #[test]
    fn show_whole_resets_the_cycle_and_drops_any_pending_wake() {
        let mut state = CursorFadeState::default();
        let before = state.cycle_started_at;
        // `Task::ready` needs no window or executor (gpui's own public constructor) -
        // standing in for a real wake that was pending, so clearing it is actually
        // exercised, not merely still `None` from `default()`.
        state.scheduled_wake = Some(Task::ready(()));
        state.show_whole();
        assert!(
            state.cycle_started_at >= before,
            "the cycle's own origin should move forward (or stay, on a low-resolution \
             clock), never backward"
        );
        assert!(state.scheduled_wake.is_none());
    }

    // --- update_focus_tracking (review nit): a stale `was_in_focus` across a hidden
    // --- cursor is fixed structurally (called unconditionally, before any early return
    // --- on the cursor's own visibility) - this is what proves the function itself
    // --- carries no notion of "hidden" to go stale on in the first place.

    #[test]
    fn update_focus_tracking_resets_the_cycle_only_on_the_false_to_true_transition() {
        let fade = cursor_fade_state(Rc::new(SystemClock));
        // A fresh `CursorFadeState` starts with `was_in_focus: false` (its own
        // `Default`), so this first call is itself a false-to-true transition - this
        // establishes the baseline the rest of the test builds on, rather than
        // asserting anything about it.
        update_focus_tracking(&fade, true);
        let baseline = fade.borrow().cycle_started_at;

        // Already in focus, called again with no transition: no reset.
        update_focus_tracking(&fade, true);
        assert_eq!(fade.borrow().cycle_started_at, baseline);
        assert!(fade.borrow().was_in_focus);

        // Loses focus: no reset (losing focus is handled by the schedule stopping, not
        // by moving the cycle's own origin).
        update_focus_tracking(&fade, false);
        assert_eq!(fade.borrow().cycle_started_at, baseline);
        assert!(!fade.borrow().was_in_focus);

        // Regains focus - the one transition that resets the cycle to whole, per the
        // orchestrator's own decision against "stops, whole, when the window loses
        // focus" (module doc).
        update_focus_tracking(&fade, true);
        assert!(fade.borrow().cycle_started_at >= baseline);
        assert!(fade.borrow().was_in_focus);
    }

    // --- CursorFadeState reads its own clock, not the wall clock (R8) -------------------

    /// A `Clock` the test sets directly - a `Cell<Instant>`, since there is never more
    /// than one outstanding access: the test only ever gets or sets the one instant it
    /// holds (this task's own `task.md`).
    struct FakeClock(Cell<Instant>);

    impl Clock for FakeClock {
        fn now(&self) -> Instant {
            self.0.get()
        }
    }

    #[test]
    fn show_whole_reads_the_states_own_clock() {
        let first = Instant::now();
        let fake: Rc<FakeClock> = Rc::new(FakeClock(Cell::new(first)));
        let clock: Rc<dyn Clock> = fake.clone();
        let mut state = CursorFadeState {
            cycle_started_at: first,
            scheduled_wake: Some(Task::ready(())),
            was_in_focus: false,
            clock,
        };

        // Advance the fake clock by an hour - real wall time has not moved anywhere
        // close to that in the time this test takes to run, so `cycle_started_at`
        // landing on this exact instant (not merely "close to now") shows `show_whole`
        // read the fake, not `Instant::now()`.
        let an_hour_later = first + Duration::from_secs(60 * 60);
        fake.0.set(an_hour_later);
        state.show_whole();
        assert_eq!(state.cycle_started_at, an_hour_later);
        assert!(state.scheduled_wake.is_none());
    }

    // `update_focus_tracking`'s own focus-regain re-target (`fade_state.cycle_started_at
    // = fade_state.clock.now();`) becomes reachable from a test once pull request 101's
    // own `update_focus_tracking(fade, now_in_focus)` gives that branch a function of its
    // own with no `Window` parameter to call through `paint_cursor` for (named, not
    // built, by R8's own task - task 08 in this intent's plan carries the merge that
    // brings the two together). `paint_cursor_fade`'s own clock read (just above its call
    // to `fraction_through_cycle`) is still unreached by any test in this file: reaching
    // that branch needs a real gpui `Window` and `FocusHandle` (`paint_cursor`'s own
    // parameters), which `main.rs` cannot open in a test run (`.claude/rules/app.md`).

    #[test]
    fn update_focus_tracking_reads_the_states_own_clock_on_regaining_focus() {
        let first = Instant::now();
        let fake: Rc<FakeClock> = Rc::new(FakeClock(Cell::new(first)));
        let clock: Rc<dyn Clock> = fake.clone();
        let fade = Rc::new(RefCell::new(CursorFadeState {
            cycle_started_at: first,
            scheduled_wake: None,
            was_in_focus: false,
            clock,
        }));

        // Advance the fake clock by an hour - real wall time has not moved anywhere
        // close to that in the time this test takes to run, so `cycle_started_at`
        // landing on this exact instant (not merely "close to now") shows the
        // false-to-true transition read the fake, not `Instant::now()`.
        let an_hour_later = first + Duration::from_secs(60 * 60);
        fake.0.set(an_hour_later);
        update_focus_tracking(&fade, true);
        assert_eq!(fade.borrow().cycle_started_at, an_hour_later);
    }

    // --- The highlight -------------------------------------------------------------------

    #[test]
    fn a_highlight_is_cropped_to_the_columns_the_pane_shows() {
        assert_eq!(visible_span(3..u16::MAX, 80), Some(3..80));
        assert_eq!(visible_span(3..5, 80), Some(3..5));
        assert_eq!(visible_span(80..90, 80), None, "past the edge");
        assert_eq!(visible_span(3..3, 80), None, "empty");
    }

    #[test]
    fn each_drawn_row_gets_the_columns_selected_on_it_wherever_the_view_starts() {
        let row = |offset| RowId { epoch: 0, offset };
        let live = vec![Row::new(), Row::new(), Row::new()];
        let mut held = Scrollback::new();
        held.observe_screen(row(10), row(0), false);
        let screen = ScreenRows {
            top_row: row(10),
            oldest_row: row(0),
            alternate_screen: false,
            live: &live,
            live_wraps: &[],
            held: &held,
        };
        let at = |offset, column| CellPoint {
            row: row(offset),
            column,
        };
        let mut selection =
            Selection::begin(at(10, 4), Granularity::Cell, &screen).expect("row 10 is live");
        selection.extend(at(11, 2), &screen);

        let (first, last) = (Some(4..u16::MAX), Some(0..3));
        assert_eq!(
            selected_columns(Some(&selection), row(10), 3),
            [first.clone(), last.clone(), None]
        );
        assert_eq!(
            selected_columns(Some(&selection), row(8), 4),
            [None, None, first, last],
            "scrolled back by two"
        );
        assert_eq!(selected_columns(None, row(10), 2), [None, None]);
    }
}
