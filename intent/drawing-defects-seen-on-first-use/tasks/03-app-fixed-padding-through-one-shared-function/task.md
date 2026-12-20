---
kind: task
step: 3
delivers: [R5, R6]
size: 5
---
# Task: app: a fixed padding around the grid, through one shared function

## What to build

**Do not start this task until `a-terminal-to-use-every-day`'s own task 10 (`10-app-mouse-
events`, mouse event handling, pull request 143) is merged to `main`.** As of this writing
task 10 is still being built: `crates/app/src/mouse.rs` has only the encoder
(`mouse_report_bytes` and friends) and no window-touching listener or pixel-to-cell
conversion yet. This task's own point 4, below, retrofits task 10's new conversion onto the
padded origin, and doing that is part of this task, not a follow-up to schedule later -
confirm task 10 is on `main` before touching any file here. This is a dependency in words,
not an `asdlc` task dependency, since task 10 belongs to a different intent and this plan
cannot name it under `depends`.

This task is sized 5, not split: points 1-3 (the shared padding function, the paint-side
inset, the two grid-size call sites) do not themselves need task 10's code to exist, but the
orchestrator's own sequencing decision (area of concern C3) gates the whole task, not just
point 4, on task 10 being on `main` first - deliberately, so that point 4's retrofit happens
in the same change that introduces the shared function, and so that task 11 (selection, not
yet built) is never written against today's unpadded origin only to be revisited once this
task merges. Splitting points 1-3 from point 4 would still leave both halves waiting on the
same gate and would split one requirement (R6: "every pixel-to-cell conversion... through one
shared function") across two pull requests that share the one new function point 1 builds,
for no reduction in risk. Deliver spec requirements R5 and R6
(`intent/drawing-defects-seen-on-first-use/spec.md`), plan step 3
(`intent/drawing-defects-seen-on-first-use/plan.md`).

1. `crates/app/src/size.rs`: add
   ```rust
   pub(crate) fn inset(dimension: f32, padding: f32) -> f32 {
       (dimension - 2.0 * padding).max(0.0)
   }
   ```
   beside `grid_size` - floored at zero rather than negative, for a window smaller than two
   paddings; `grid_size`'s own existing floor to one column and one row still applies on top
   of it. Add
   ```rust
   pub(crate) fn padded_bounds(
       bounds: gpui::Bounds<gpui::Pixels>,
       padding: gpui::Pixels,
   ) -> gpui::Bounds<gpui::Pixels> {
       gpui::Bounds::new(
           gpui::point(bounds.origin.x + padding, bounds.origin.y + padding),
           gpui::size(
               gpui::px(inset(f32::from(bounds.size.width), f32::from(padding))),
               gpui::px(inset(f32::from(bounds.size.height), f32::from(padding))),
           ),
       )
   }
   ```
   built from `inset`. **The accepted judgment call**: `padded_bounds` is the one function
   for the padded area - every place that needs the padded rectangle (painting, both places
   that declare the grid's own size, and, point 4 below, a pixel-to-cell conversion) builds
   it through this one function, so the origin is shifted and the size is inset by the exact
   same arithmetic everywhere, never by code written twice that could drift apart. This is a
   disclosed departure from the spec's own literal text, which has `window.rs`'s two call
   sites and the paint closure each call `inset` directly on plain floats; here both still
   do, just one layer down, inside this one additional function. Update this module's own
   doc comment (today: "Pure state and functions - no `gpui::Window`... Dimensions are plain
   pixel values") to note `padded_bounds` as the one exception, kept here beside `inset`
   because it is built directly from it. Three unit tests, all pure, no window:
   `inset_removes_padding_from_both_sides` (a viewport sized so the padding crosses at least
   one whole cell boundary; `grid_size` called with the inset-adjusted width/height reports
   one fewer column and one fewer row than `grid_size` called with the raw viewport);
   `inset_floors_at_zero_rather_than_going_negative` (a viewport narrower or shorter than
   twice the padding); `padded_bounds_shifts_the_origin_and_insets_the_size_together` (a
   `Bounds` with a non-zero origin; the result's origin moves by exactly `padding` in both
   axes and its size matches what `inset` alone gives each dimension).

2. `crates/app/src/terminal_element.rs`: add
   `pub(crate) const TERMINAL_PADDING: gpui::Pixels = steg_ui::foundations::SPACE[2];` - 6px,
   confirmed directly against `crates/ui/src/foundations/generated.rs`
   (`pub const SPACE: [Pixels; 7]`, documented "2px, 4px, 6px, 8px, 10px, 12px, 16px", so
   index 2 is 6px) and against `crates/ui/design/foundations.json`'s own `"pane.gap":
   { "resting": 6, ... }`. Decided by the orchestrator standing in for the owner (Q2); not
   yet confirmed against the design artifact itself (area of concern C1), so one constant is
   where Bruk changes it in one place once he has looked. Add `use crate::size;` to this
   file's imports. In `terminal`'s own canvas paint closure (the function `terminal`, from
   line 143; the closure's second argument, from line 158), shadow `bounds` at the very top
   with `let bounds = size::padded_bounds(bounds, TERMINAL_PADDING);`, before
   `window.handle_input(&focus_handle, ElementInputHandler::new(bounds, entity.clone()), cx)`
   (line 159 today - the closure's own first read of `bounds`). Every later read of `bounds`
   in the closure - `window.handle_input`, `last_bounds.set` (line 164),
   `metrics.visible_rows` (line 171), `paint_grid` (line 177), `paint_cursor` (line 185) - now
   reads the padded rectangle with no further change, including the IME's own hit region
   (`last_bounds` is what `AppWindow::bounds_for_range`, `window.rs` line 897, reads) and
   (point 4, below) whatever task 10's own pixel-to-cell conversion reads.

3. `crates/app/src/window.rs`: both call sites of `size::grid_size` - `declared_size` on
   attach (line 234) and `on_resize`'s `computed` (line 458) - build
   `gpui::Bounds::new(gpui::point(px(0.0), px(0.0)), window.viewport_size())`, pass it through
   `size::padded_bounds(..., crate::terminal_element::TERMINAL_PADDING)`, and read
   `.size.width`/`.size.height` off the result in place of the raw
   `window.viewport_size().width`/`.height` - the same one function point 2 uses, rather than
   the raw viewport values. Re-run `grep -rn "viewport_size\|grid_size" crates/app/src
   crates/app/examples` before changing anything, to re-confirm `window.rs`'s two call sites
   are still the only ones in the app crate (including `examples/capture_scenario/`, which
   opens a real `AppWindow` through gpui's headless context - the same window code this task
   changes, not a second, independent sizing path) - a new call site found here means this
   task's own file list is short one entry, and that should be said on the pull request.

4. Task 10's own new pixel-to-cell conversion does not exist in this repository as of this
   writing, and its own task text does not commit to a file ("in whatever file task 10's own
   conversion function lands in"). Once task 10 is on `main`, re-run
   `grep -rn "fn .*cell\|last_bounds\|viewport_size" crates/app/src crates/app/examples` -
   wider than `mouse.rs`/`window.rs` alone, since the point is to find every pixel-to-cell
   conversion task 10 actually added, wherever it landed, not to assume it stayed in the two
   files this task already touches. The conversion itself is the inverse of `cell_origin`:
   given a raw event position, it needs the padded rectangle to subtract the origin and
   floor-divide by cell width/line height. For every such conversion the grep finds, confirm
   its caller passes `state.last_bounds.get()` (already `size::padded_bounds`'s own output,
   from point 2) rather than `window.viewport_size()` or an un-padded `Bounds`, the same way
   `bounds_for_range` already does; change each one that does not. None of them needs a new
   call to `padded_bounds` itself: `last_bounds` already is that function's result, and
   calling it a second time on an already-padded rectangle would pad it twice. Also confirm
   `on_scroll` (`window.rs`) is still exactly the delta-only arithmetic it is today
   (`event.delta.pixel_delta(...).y / line_height`, unaffected by where the origin sits) -
   named so a reviewer does not read its absence from this grep as a miss; if the scroll view
   has grown an absolute-position pixel-to-cell conversion of its own by the time this task
   builds, route it through `last_bounds` the same way. Add two tests to the (or each, if the
   grep finds more than one) conversion's own module: a click at a pixel inside the padded
   grid area maps to the cell `cell_origin`'s own inverse arithmetic predicts; a click at a
   pixel inside the padding itself clamps to the nearest edge cell - the plain default this
   task commits to, matching the clamping `grid_size`'s own floor already applies at the
   grid's other edges - **unless** task 10's own actual, merged contract for a point past the
   grid answers `None` instead, in which case match that and state it on this task's own pull
   request as a departure from the clamping default, rather than introduce a second
   convention for "outside the grid." Either way, say on the pull request which of the two
   task 10's merged code actually does, and why this task's own click-inside-the-padding
   behaviour follows it.

5. None of the four scenario files' comments (`cursor-dissolve.toml`, `echoed-keys.toml`,
   `focus-change-dissolve.toml`, `scrollback.toml`) currently claims an unpadded origin as a
   fact that would now be wrong - no comment text needs editing for this task.

6. Capture evidence, published on this task's own pull request's `evidence/pr-<n>` branch,
   embedded in the pull request body by raw URLs pinned to that commit. The app is never
   launched in a window for this: every image comes from `just capture-scenario <name>`
   (headless), and every still is looked at before it is published, to confirm it shows only
   the scenario's own text, nothing else. This task changes every still in every one of the
   four scenario files - the origin moves for all of them - so this is disclosed as a
   visible, intentional change, not a silent diff: `evidence/pr-128` and every other already-
   published `evidence/pr-<n>` branch stay exactly as captured, pinned to their own commits;
   this task publishes a fresh, disclosed set of stills on its own `evidence/pr-<n>` branch,
   the comparison being against `main`'s current stills.
   - `just capture-scenario echoed-keys`: the discriminating measurement, in `evidence/
     pr-128`'s own style (pixel sampling, not by eye) - the leftmost dark pixel of the `S` in
     `Steg` moves right by exactly `TERMINAL_PADDING`, and the typed row's own topmost dark
     pixel moves down by the same amount. Both must move by exactly the padding and no more.
     A sample at the window's own corner is not a discriminating check (mostly `#FFFFFF`
     background either way) and should not be used as the proof.
   - `just capture-scenario cursor-dissolve`, `just capture-scenario focus-change-dissolve`
     and `just capture-scenario scrollback`: all re-captured and disclosed as changed, for
     the same reason - every still in every scenario file moves by the same padding.
   - `recording.gif` is known to vary from the capture tool's own `wait` step
     (nondeterministic); compare stills only, byte for byte - fixing the tool is not this
     task's job.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.
- The app is never launched in a window for this task either: every image this task needs
  comes only from `just capture-scenario <name>` (headless), never a real, on-screen run.
- Every still is looked at before it is published, to confirm it shows only the scenario's
  own text - nothing else changed by accident.
- Stills go on this task's own `evidence/pr-<n>` branch, embedded in the pull request by raw
  URLs pinned to that branch's commit, never edited in place afterward.

## Done when

- `a-terminal-to-use-every-day`'s task 10 is confirmed merged to `main` before any file here
  is changed, stated as such on the pull request.
- `size::inset` and `size::padded_bounds` exist, with `inset_removes_padding_from_both_sides`,
  `inset_floors_at_zero_rather_than_going_negative` and `padded_bounds_shifts_the_origin_
  and_insets_the_size_together` passing, pure, with no window.
- `terminal_element.rs`'s `TERMINAL_PADDING` constant is `steg_ui::foundations::SPACE[2]`
  (6px), and the canvas paint closure's very first read of `bounds` is the padded rectangle,
  reaching `window.handle_input`, `last_bounds`, `paint_grid` and `paint_cursor` alike.
- Both `window.rs` call sites of `size::grid_size` (`declared_size`, `on_resize`) compute the
  grid from `size::padded_bounds`'s output, not the raw viewport; the grep for every other
  `viewport_size`/`grid_size` call site in the app crate was re-run and its result (still
  just these two, or not) is stated on the pull request.
- The wider grep (`crates/app/src crates/app/examples`) was re-run once task 10 was on
  `main`, and every pixel-to-cell conversion it found - wherever task 10 actually put it -
  reads `last_bounds` for the padded origin, with passing tests for each (a click inside the
  grid; a click inside the padding), and the pull request states which convention a click
  inside the padding follows - this task's own clamp, or task 10's own merged contract for a
  point outside the grid - and why.
- `just capture-scenario echoed-keys` re-captured: the `S` in `Steg`'s own leftmost dark pixel
  and the typed row's own topmost dark pixel each move by exactly `TERMINAL_PADDING` and no
  more.
- `just capture-scenario cursor-dissolve`, `focus-change-dissolve` and `scrollback` are all
  re-captured and disclosed on the pull request as changed, for the same padding reason.
- Every re-captured still was looked at before publishing and shows only the scenario's own
  text; all stills are on this task's own `evidence/pr-<n>` branch, embedded in the pull
  request by raw URLs pinned to that commit, and every already-published `evidence/pr-<n>`
  branch (including `evidence/pr-128`) is left untouched. `recording.gif`'s own known
  nondeterminism in the capture tool's `wait` step is not treated as a failure - only the
  stills are compared.
- `just check` passes. `asdlc document check` and `asdlc branch check` pass on this task's own
  branch.
