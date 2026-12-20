---
kind: task
step: 3
delivers: [padding-the-design-draws.R1, padding-the-design-draws.R2]
size: 5
---
# Task: app: a fixed padding around the grid, through one shared function

## What to build

**See "Amended 2026-12-20" at the end of this file before reading any further.** This task
now delivers `padding-the-design-draws.R1` and `padding-the-design-draws.R2`
(`intent/padding-the-design-draws/spec.md`), which replace this intent's own R5 and R6
(`asdlc requirement show drawing-defects-seen-on-first-use.R5`/`.R6` show `state: replaced`,
`replaced-by: padding-the-design-draws.R1`/`.R2`) - R5's own premise, that the design artifact
names no terminal-content inset, was found false before any code here was written. Everything
below is reworded to the replacement requirements; this task's own frontmatter now reads
`delivers: [padding-the-design-draws.R1, padding-the-design-draws.R2]`, changed from
`[R5, R6]` by this amendment, as the Amended section explains.

`a-terminal-to-use-every-day`'s own task 10 (`10-app-mouse-events`, mouse event handling) has
already merged to `main` as pull request 143 - the gate this task's own area of concern C3
named is already satisfied, and the retrofit point 4 originally described (re-running a grep
once task 10 landed, to find and redirect its then-unbuilt pixel-to-cell conversion onto the
padded origin) already happened, as part of writing `padding-the-design-draws`'s own spec:
every pixel-to-cell and cell-to-pixel conversion task 10 actually added already reads
`state.last_bounds.get()` (confirmed directly, point 4 below), so nothing there needs
changing - only proving, which is now this task's own point 4's job instead of a retrofit.

This task stays sized 5, not split: points 1-3 (the shared padding function, the paint-side
inset, the two grid-size call sites) and point 4 (proving the already-merged conversions need
no change) are one change, for the same reason the ended R6 already gave - splitting them
would split one requirement (R2: "every pixel-to-cell conversion... through one shared
function") across two pull requests that share the one new function point 1 builds, for no
reduction in risk. Deliver spec requirements `padding-the-design-draws.R1` and `.R2`
(`intent/padding-the-design-draws/spec.md`); that spec names no plan of its own (the design
is reused as-is from `drawing-defects-seen-on-first-use`'s own plan step 3, which already
gated this task on task 10, now satisfied).

1. `crates/app/src/size.rs`: add
   ```rust
   pub(crate) fn inset(dimension: f32, padding: f32) -> f32 {
       (dimension - 2.0 * padding).max(0.0)
   }
   ```
   beside `grid_size` - floored at zero rather than negative, for a window smaller than two
   paddings on that one axis; `grid_size`'s own existing floor to one column and one row
   still applies on top of it. Add (reworded, see Amended section - `padded_bounds` now takes
   two insets, not one):
   ```rust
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
   ```
   built from `inset`, called once per axis with whichever inset that axis composes
   (`padding-the-design-draws.R2`'s own design). **The accepted judgment call, carried over
   unchanged by the amendment**: `padded_bounds` is the one function for the padded area -
   every place that needs the padded rectangle (painting, both places that declare the
   grid's own size, and, point 4 below, every pixel-to-cell conversion) builds it through
   this one function, so the origin is shifted and the size is inset by the exact same
   arithmetic everywhere, never by code written twice that could drift apart; only its own
   signature grew a second parameter, not this judgment call itself. Update this module's own
   doc comment (today: "Pure state and functions - no `gpui::Window`... Dimensions are plain
   pixel values") to note `padded_bounds` as the one exception, kept here beside `inset`
   because it is built directly from it. Three unit tests, all pure, no window:
   `inset_removes_padding_from_both_sides` (a viewport sized so the padding crosses at least
   one whole cell boundary; `grid_size` called with the inset-adjusted width/height reports
   one fewer column and one fewer row than `grid_size` called with the raw viewport);
   `inset_floors_at_zero_rather_than_going_negative` (a viewport narrower or shorter than
   twice the padding on that one axis); `padded_bounds_shifts_the_origin_and_insets_the_
   size_together` (a `Bounds` with a non-zero origin, and *different* horizontal and vertical
   insets, not equal ones - proving the function never assumes the two axes agree, which an
   equal-insets test could not): the result's origin moves by exactly `horizontal` on `x` and
   `vertical` on `y`, and its size matches what `inset` alone gives each dimension with its
   own inset.

2. `crates/app/src/terminal_element.rs` (reworded, see Amended section - the single
   `TERMINAL_PADDING` below is replaced by `pane.gap` read by its own name plus two cited
   literals, not one renamed constant): no new constant for `pane.gap` - it is already a
   named value in the design data, generated as `pub const PANE_GAP: PaneGap` with a
   `resting` field (`crates/ui/src/foundations/generated.rs`, from `crates/ui/design/
   foundations.json`'s own `"pane.gap": { "resting": 6, "grabbed": 12, ... }`) - so read
   `steg_ui::foundations::PANE_GAP.resting` directly at each call site below, never
   re-derived from the spacing ramp by index the way this point originally read the same
   6px (`foundations::SPACE[2]`) - exactly the habit `padding-the-design-draws` exists to
   correct. Add two new `pub(crate) const`s instead, each a literal cited to the artifact
   (`padding-the-design-draws`'s own R1, area of concern C2 - these are not yet a
   `foundations` export, since the content padding has no row of its own in the artifact's
   sizes table; that stays Bruk's to decide):
   ```rust
   /// Organisms.dc.html's Pane stories; App.dc.html line 184: `padding: 8px 14px` on the
   /// terminal's own text. Horizontal (left/right).
   pub(crate) const CONTENT_PADDING_HORIZONTAL: gpui::Pixels = gpui::px(14.0);
   /// Same source, vertical (top/bottom).
   pub(crate) const CONTENT_PADDING_VERTICAL: gpui::Pixels = gpui::px(8.0);
   ```
   Add `use crate::size;` to this file's imports. In `terminal`'s own canvas paint closure
   (the function `terminal`, from line 166; the closure is the `canvas` call's second
   argument, from line 182), shadow `bounds` at the very top with
   ```rust
   let bounds = size::padded_bounds(
       bounds,
       steg_ui::foundations::PANE_GAP.resting + CONTENT_PADDING_HORIZONTAL,
       steg_ui::foundations::PANE_GAP.resting + CONTENT_PADDING_VERTICAL,
   );
   ```
   before `window.handle_input(&focus_handle, ElementInputHandler::new(bounds,
   entity.clone()), cx)` (line 183 today - the closure's own first read of `bounds`). Every
   later read of `bounds` in the closure - `window.handle_input`, `last_bounds.set` (line
   209), `metrics.visible_rows` (line 216, via `viewport_rows`), `paint_grid` (line 222),
   `paint_cursor` (line 230) - now reads the padded rectangle with no further change,
   including the IME's own hit region (`last_bounds` is what `AppWindow::bounds_for_range`
   reads, `window.rs` line 1408 today) and, point 4 below, every pixel-to-cell conversion
   already merged from task 10.

3. `crates/app/src/window.rs` (reworded, see Amended section): both call sites of
   `size::grid_size` - `apply_startup_result`'s own `declared_size` on attach (line 239) and
   `on_resize`'s `computed` (line 503) - build `gpui::Bounds::new(gpui::point(px(0.0),
   px(0.0)), window.viewport_size())`, pass it through
   ```rust
   size::padded_bounds(
       ...,
       steg_ui::foundations::PANE_GAP.resting
           + crate::terminal_element::CONTENT_PADDING_HORIZONTAL,
       steg_ui::foundations::PANE_GAP.resting
           + crate::terminal_element::CONTENT_PADDING_VERTICAL,
   )
   ```
   and read `.size.width`/`.size.height` off the result in place of the raw
   `window.viewport_size().width`/`.height` - the same one function, and the same two
   composed sums, point 2 uses, rather than the raw viewport values. Re-run
   `grep -rn "viewport_size\|grid_size" crates/app/src crates/app/examples` before changing
   anything, to re-confirm `window.rs`'s two call sites are still the only ones in the app
   crate (including `examples/capture_scenario/`, which opens a real `AppWindow` through
   gpui's headless context - the same window code this task changes, not a second,
   independent sizing path) - a new call site found here means this task's own file list is
   short one entry, and that should be said on the pull request.

4. **Reworded in full, see Amended section: task 10 is already on `main`, so this point is no
   longer a retrofit of code that does not exist yet - it is proving that the conversions task
   10 actually built need no change at all, now that `padded_bounds` composes two insets
   instead of one.** Re-run `grep -rn "fn .*cell\|last_bounds\|viewport_size" crates/app/src
   crates/app/examples` before touching anything (wider than `mouse.rs`/`window.rs` alone, to
   find every pixel-to-cell and cell-to-pixel conversion task 10 actually added, wherever it
   landed) - this was already run while writing `padding-the-design-draws`'s own spec and
   found exactly these, all already reading `state.last_bounds.get()` rather than
   `window.viewport_size()` or an un-padded `Bounds`: `AppWindow::pixel_for_cell` (`window.rs`
   line 458), `cell_for_captured_event` (line 1137, called from `on_mouse_up`/`on_mouse_move`),
   `wheel_report`/`wheel_report_bytes` (lines 1029-1073), `visible_rows_for` (line 906), and
   `AppWindow::bounds_for_range` (line 1408, the IME anchor, already found by the ended R6).
   Re-confirm this grep still finds nothing else before building. None of them needs a code
   change: each already takes whatever `Bounds<Pixels>` `last_bounds` holds and does its own
   arithmetic against that rectangle's `origin` and `size` without assuming either axis's
   inset equals the other - confirmed directly, not assumed, since `cell_at_point`'s/
   `cell_at_point_clamped`'s own existing tests (`metrics.rs`) already use a `grid()` fixture
   whose origin is `(10, 20)`, different on each axis, and already pass; `padded_bounds`'s own
   two-inset signature (points 1-3) only changes what produces that origin, never this
   arithmetic. `on_scroll` (`window.rs`) is still exactly the delta-only arithmetic it is
   today (`event.delta.pixel_delta(...).y / line_height`, unaffected by where the origin
   sits) - named so a reviewer does not read its absence from this grep as a miss.

   Needing no *code* change is not needing no *proof*. Three things are proved, not assumed:

   - **A click at a pixel inside the padded grid area maps to the cell `cell_origin`'s own
     inverse arithmetic predicts.** Already proved by `metrics.rs`'s own existing
     `cell_at_point`/`cell_at_point_clamped` tests (above) - no new test needed, since those
     tests already exercise a non-square origin offset; say so on the pull request rather than
     writing a redundant one.
   - **The capture tool's own cell-to-pixel step lands on the same cell it is asked for.**
     `AppWindow::pixel_for_cell` has no unit test of its own (it needs a real attached
     `AppWindow`, the same reason `bounds_for_range` and the mouse handlers do not either) -
     proved instead by `just capture-scenario mouse-report`, re-captured: that scenario's own
     press/drag/release (`column`/`row` 10, 14, 5 - all comfortably inside any grid this
     window's insets leave, however large) must decode to the exact same SGR bytes `main`
     already produces (`\e[<0;11;6M` etc., 1-based) - round-tripping through `pixel_for_cell`
     then back through `cell_for_captured_event`/`cell_at_point` against the same, now larger,
     `last_bounds` cannot change which cell a click inside the grid reports, only where on
     screen that cell's pixel sits.
   - **The mouse scenarios still report the same cell coordinates - except the one that is
     not supposed to - but every one of their own stills moves, the same as every other
     scenario's.** Two different things are being claimed here, not one, and they must not
     be conflated: *what each scenario's own program receives and echoes back* (the decoded
     SGR mouse bytes `mouse-report` prints through `hexdump`, the arrow-key byte values
     `mouse-alt-screen-arrow-keys`/`-decckm` print the same way) is proved unchanged; *the
     still itself* - the image `just capture-scenario` writes - is not, because that decoded
     text is still terminal output, drawn at whatever origin the padded grid now starts at,
     the same as `Steg` in `echoed-keys` or any other line of text in any other scenario.
     `just capture-scenario mouse-report`, `mouse-alt-screen-arrow-keys` and
     `mouse-alt-screen-arrow-keys-decckm`, re-captured: the *numbers* printed - the decoded
     column/row the press/drag/release decodes to (the round-trip above), and the decimal
     byte values the arrow-key scenarios' own `hexdump` prints for the bytes actually
     received - are unchanged from what `main` already produces (the first by the round-trip
     above; the other two never reference a cell position at all, so no inset can change
     what bytes `send_wheel_arrow_keys` sends). Their stills still move, by the same two
     composed insets every other scenario's does, because the text showing those numbers is
     still painted at the new, padded origin - disclosed as changed for that reason, the same
     as the four visual scenarios, never claimed byte-identical as an image. `just
     capture-scenario mouse-release-outside-grid`, re-captured, changes in both ways at once:
     its still moves like the others, *and* its own decoded "RELEASE col=.. row=.." line
     itself changes, stated as such on the pull request, not silently assumed unchanged: its
     own release lands at column/row 5000, 5000, which `cell_for_captured_event` clamps to
     the grid's own nearest edge cell - and which edge cell that is depends on exactly how
     large the grid is, which this task's own larger composed inset changes (fewer columns
     and rows than the never-built single-`TERMINAL_PADDING` plan would have left, which in
     turn is fewer than `main`'s own unpadded grid today). Report the new decoded value on
     the pull request, not treated as a control that should still pass unchanged.

   State the grid size itself, not only pixel movement, on the pull request: `declared_size`'s
   own `columns`/`rows` for the capture tool's own `900x600` window
   (`crates/app/examples/capture_scenario/main.rs`'s own `open_window` call), computed once
   against `main`'s own unpadded viewport and once against this task's padded one, with the
   measured `cell_width`/`line_height` actually used - the concrete number the pixel-sampling
   proof above (`S`'s leftmost dark pixel, the typed row's topmost one) already implies but
   does not itself state.

5. None of the eight scenario files' comments (the original four - `cursor-dissolve.toml`,
   `echoed-keys.toml`, `focus-change-dissolve.toml`, `scrollback.toml` - and the four task 10
   added since - `mouse-report.toml`, `mouse-release-outside-grid.toml`, `mouse-alt-screen-
   arrow-keys.toml`, `mouse-alt-screen-arrow-keys-decckm.toml`) currently claims an unpadded
   origin, or a specific clamped cell, as a fact that would now be wrong - no comment text
   needs editing for this task. (Reworded: the original four only, task 10's own four had not
   been written when this point was.)

6. Capture evidence, published on this task's own pull request's `evidence/pr-<n>` branch,
   embedded in the pull request body by raw URLs pinned to that commit. The app is never
   launched in a window for this: every image comes from `just capture-scenario <name>`
   (headless), and every still is looked at before it is published, to confirm it shows only
   the scenario's own text, nothing else. This task changes every still in **every one of the
   eight** scenario files, not only the original four - the origin moves for all of them,
   because every one of them draws text at that origin, including the three whose own
   *reported* mouse/arrow-key bytes do not change (point 4's own distinction, repeated here
   so a reviewer does not read a moved still as evidence those three need a code change, or
   skip comparing their decoded bytes because the still looks the same as always) - so this is
   disclosed as a visible, intentional change, not a silent diff: `evidence/pr-128` and every
   other already-published `evidence/pr-<n>` branch stay exactly as captured, pinned to their
   own commits; this task publishes a fresh, disclosed set of stills on its own
   `evidence/pr-<n>` branch, the comparison being against `main`'s current stills. (Reworded:
   all eight scenario files are now re-captured and all eight disclosed as changed *in their
   stills* - point 4's own proof needs the four task-10 ones too, and none of the eight is a
   silent, unchanged diff; three of the eight are additionally disclosed as unchanged in one
   specific, narrower sense - what their program decodes and echoes back - which is not the
   same claim as the still being unchanged.)
   - `just capture-scenario echoed-keys`: the discriminating measurement, in `evidence/
     pr-128`'s own style (pixel sampling, not by eye) - the leftmost dark pixel of the `S` in
     `Steg` moves right by exactly `pane.gap + CONTENT_PADDING_HORIZONTAL` (20px), and the
     typed row's own topmost dark pixel moves down by exactly `pane.gap +
     CONTENT_PADDING_VERTICAL` (14px). Both must move by exactly their own axis's composed
     inset and no more. A sample at the window's own corner is not a discriminating check
     (mostly `#FFFFFF` background either way) and should not be used as the proof.
   - `just capture-scenario cursor-dissolve`, `just capture-scenario focus-change-dissolve`
     and `just capture-scenario scrollback`: all re-captured and disclosed as changed, for
     the same reason - every still in every one of these scenario files moves by the same
     two composed insets.
   - `just capture-scenario mouse-report`, `mouse-alt-screen-arrow-keys` and
     `mouse-alt-screen-arrow-keys-decckm`: re-captured and disclosed as changed, **their
     stills**, by the same two composed insets as every other scenario - the text these
     programs print (the decoded SGR columns/rows; the arrow keys' own raw byte values) is
     still terminal output, drawn at the new origin like any other line. What is disclosed as
     **unchanged** is narrower and separate: the *numbers* that text prints - the decoded
     column/row `mouse-report` decodes to, and the decimal byte values `mouse-alt-screen-
     arrow-keys`/`-decckm` print for the bytes actually received - read the same off the
     re-captured still as they do off `main`'s own (point 4's own proof: the first stays
     inside the grid regardless of inset; the other two never reference a cell position at
     all). This is the negative control for point 4's claim that these conversions need no
     code change: if any of those three numbers differed, that claim would be false; it is
     not a claim that the still itself is unchanged, and the pull request must not describe
     it that way.
   - `just capture-scenario mouse-release-outside-grid`: re-captured and disclosed as changed
     in both ways - its still moves like every other scenario's, *and* its own decoded
     "RELEASE col=.. row=.." line names a different clamped edge cell than `main` reports
     today, because the grid this task's own composed inset leaves is smaller than `main`'s
     own unpadded one (point 4's own explanation). State the new decoded value on the pull
     request.
   - `recording.gif` is known to vary from the capture tool's own `wait` step
     (nondeterministic); compare stills only, byte for byte - fixing the tool is not this
     task's job.

7. **New, added by the amendment.** Before writing any code, the builder reads the Design
   artifact itself (decision-10, `https://claude.ai/artifact/Ex9HHnDNY8C8fxV6BR4WVZ`, read
   only, never rendered or screenshotted) and confirms `PANE_GAP`/`CONTENT_PADDING_HORIZONTAL`/
   `CONTENT_PADDING_VERTICAL` still match what it draws, citing the exact passage on the pull
   request (`padding-the-design-draws.R1`'s own citations are the reference, not a substitute
   for looking) - the same check this task's own first builder already did, which is why this
   amendment exists at all, and its reviewer does the same before approving, rather than
   trusting the task text's own citations unread. This is deliberate, not routine process: the
   premise this task is correcting reached an accepted spec once already (the Problem section
   of `padding-the-design-draws`'s own intent) because a design review reported the artifact
   drew no terminal-content inset, and that report was wrong.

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

- (Reworded: task 10 is already merged - this is now a statement of fact to confirm, not a
  gate to wait on.) `a-terminal-to-use-every-day`'s task 10 (pull request 143) is confirmed
  still on `main`, stated as such on the pull request.
- `size::inset` is unchanged; `size::padded_bounds` now takes `horizontal`/`vertical` insets,
  with `inset_removes_padding_from_both_sides`, `inset_floors_at_zero_rather_than_going_
  negative` and `padded_bounds_shifts_the_origin_and_insets_the_size_together` (now proved
  with *different* horizontal and vertical insets, not equal ones) passing, pure, with no
  window.
- `pane.gap` is read as `steg_ui::foundations::PANE_GAP.resting` - no local constant renames
  or re-derives it; `terminal_element.rs`'s `CONTENT_PADDING_HORIZONTAL` (14px) and
  `CONTENT_PADDING_VERTICAL` (8px) are each cited to the artifact passage they come from, and
  the canvas paint closure's very first read of `bounds` is the padded rectangle composing
  `pane.gap` with each axis's own content padding, reaching `window.handle_input`,
  `last_bounds`, `paint_grid` and `paint_cursor` alike.
- Both `window.rs` call sites of `size::grid_size` (`apply_startup_result`'s `declared_size`,
  `on_resize`) compute the grid from `size::padded_bounds`'s output, with the same two
  composed insets, not the raw viewport; the grep for every other `viewport_size`/`grid_size`
  call site in the app crate was re-run and its result (still just these two, or not) is
  stated on the pull request.
- (Reworded: proof, not retrofit.) The wider grep (`crates/app/src crates/app/examples`) was
  re-run and found the same conversions `padding-the-design-draws`'s own spec already named
  (`pixel_for_cell`, `cell_for_captured_event`, `wheel_report`/`wheel_report_bytes`,
  `visible_rows_for`, `bounds_for_range`) - none changed. `cell_at_point`'s/`cell_at_point_
  clamped`'s own existing tests, which already use a non-square origin offset, are cited on
  the pull request as already proving a click inside the padded grid area maps to the right
  cell; no redundant new test is added for that alone.
- `just capture-scenario mouse-report`, `mouse-alt-screen-arrow-keys` and
  `mouse-alt-screen-arrow-keys-decckm`, re-captured: their own stills move, by the same two
  composed insets as every other scenario's (their text is still drawn at the padded origin),
  disclosed as changed the same as any other still - but the *numbers* each one's own program
  decodes and echoes back (the SGR column/row `mouse-report` decodes to; the decimal byte
  values the two arrow-key scenarios' own `hexdump` prints) read the same as `main`'s own -
  the negative control proving the merged mouse/wheel conversions genuinely need no code
  change, not a scenario that would look the same either way. The pull request states both
  halves of this separately: the stills changed, the decoded numbers did not.
- `just capture-scenario mouse-release-outside-grid`, re-captured: its still also moves, the
  same as the other seven, *and* it reports a different clamped edge cell than `main` does
  today, both disclosed and explained on the pull request (the grid this task leaves is
  smaller than `main`'s own unpadded one).
- `just capture-scenario echoed-keys` re-captured: the `S` in `Steg`'s own leftmost dark pixel
  moves right by exactly `pane.gap + CONTENT_PADDING_HORIZONTAL` (20px) and no more; the typed
  row's own topmost dark pixel moves down by exactly `pane.gap + CONTENT_PADDING_VERTICAL`
  (14px) and no more.
- `just capture-scenario cursor-dissolve`, `focus-change-dissolve` and `scrollback` are all
  re-captured and disclosed on the pull request as changed, for the same two-inset reason.
- The grid size itself - `declared_size`'s `columns`/`rows` for the capture tool's own
  `900x600` window, before this task's change (against `main`'s own unpadded viewport) and
  after it (against the padded one), with the `cell_width`/`line_height` actually measured -
  is stated on the pull request, not only implied by the pixel-sampling proof above.
- The builder's and the reviewer's own reading of the Design artifact (point 7), and what
  passage of it each of `PANE_GAP`, `CONTENT_PADDING_HORIZONTAL` and `CONTENT_PADDING_
  VERTICAL` cites, is stated on the pull request and in the review.
- Every re-captured still was looked at before publishing and shows only the scenario's own
  text; all stills are on this task's own `evidence/pr-<n>` branch, embedded in the pull
  request by raw URLs pinned to that commit, and every already-published `evidence/pr-<n>`
  branch (including `evidence/pr-128`) is left untouched. `recording.gif`'s own known
  nondeterminism in the capture tool's `wait` step is not treated as a failure - only the
  stills are compared.
- `just check` passes. `asdlc document check` and `asdlc branch check` pass on this task's own
  branch.

## Amended 2026-12-20

This task's own R5 ("The terminal's content sits a fixed padding in from every edge of the
window") picked `foundations::SPACE[2]` (6px) on the premise that the design artifact names
no terminal-content inset. That premise is false: the artifact names two separate values -
`pane.gap` (`Tokens.dc.html`'s own sizes table, already exported as
`steg_ui::foundations::PANE_GAP.resting`) and the pane's own content padding (`Organisms.
dc.html`'s Pane stories, `App.dc.html` line 184: `padding: 8px 14px`, not yet exported) - that
compose into the inset this task now builds. An earlier design review of this work had
already reported the artifact drew no such rule, which is how the false premise reached the
accepted spec in the first place; this task's own builder found it false today, before
writing any code against draft pull request 183 (still open, still no code), by reading the
artifact directly rather than trusting that review - exactly what point 7, above, now asks
every builder and reviewer of this task to do as a matter of course, not only this once.

A new, small intent - `padding-the-design-draws`, a child of this one (pull request 185,
merged) - captured this finding; its spec (pull request 186, merged) replaces this intent's
own R5 and R6 with `padding-the-design-draws.R1` and `.R2`
(`asdlc requirement show drawing-defects-seen-on-first-use.R5`/`.R6` now read `state:
replaced`, `replaced-by: padding-the-design-draws.R1`/`.R2`). Normally a new spec is followed
by its own plan and its own tasks, cut fresh with `asdlc task new`; the orchestrator, standing
in for the owner, decided against that here: this task was never built (draft pull request 183
has no code), delivers exactly the one piece of work `padding-the-design-draws.R1`/`.R2` now
describe, and splitting a fresh task for them while this one sat unbuilt and undelivered
would duplicate the same file list, the same gate (task 10) and the same capture evidence for
no reason. This task's own body - "What to build" and "Done when" - is reworded in place
instead, to the new requirements, by this amendment.

Its frontmatter's own `delivers` is changed too, from `[R5, R6]` to
`[padding-the-design-draws.R1, padding-the-design-draws.R2]` - the orchestrator's own first
instruction for this amendment said to leave the frontmatter untouched, and that was wrong:
left as `[R5, R6]`, this task would go on delivering two requirements `asdlc requirement list`
already shows as `replaced`, while `padding-the-design-draws.R1` and `.R2` - the requirements
this task actually now builds - would have no delivering task at all, and so could never show
as `in tasks` or, once built, `built`. A task's `delivers` accepts a dotted cross-intent id
(`asdlc document check` passes against `[padding-the-design-draws.R1,
padding-the-design-draws.R2]` with no complaint, and `asdlc requirement list --all` now shows
both as `in tasks`, confirmed before this was written) - this is not editing history by hand
the way the ended R5/R6's own replaced state is read from `asdlc requirement list`'s own
lineage tracking regardless of what any task's frontmatter says; it is keeping `delivers`
true, the same as it would read had `padding-the-design-draws`'s spec been followed by its
own fresh plan and task cut, which this amendment otherwise deliberately skips (above).

What changed, concretely, from what this task originally specified to build: `pane.gap` is
read as `steg_ui::foundations::PANE_GAP.resting`, an already-exported named value, never
re-derived from the spacing ramp by index as `foundations::SPACE[2]` (`padding-the-design-
draws`'s own spec, area of concern C1, still open for Bruk: *whether* `pane.gap` applies to
today's single, bare pane at all, as opposed to only once panes exist, is the orchestrator's
own decision standing in for the owner, not yet confirmed by him - this amendment builds
against that decision, which he may still overturn). The pane's own content padding -
8px top/bottom, 14px left/right - is cited directly from the artifact's own markup as two new
literals, `CONTENT_PADDING_HORIZONTAL`/`CONTENT_PADDING_VERTICAL`, not yet a `foundations`
export (that same spec's area of concern C2: naming a value the design itself never named is
not this task's, or that spec's, to invent). `size::padded_bounds` takes two insets,
`horizontal` and `vertical`, composing `pane.gap` with each axis's own content padding, in
place of one `padding` scalar and the `TERMINAL_PADDING` constant that read it. Every
pixel-to-cell and cell-to-pixel conversion `a-terminal-to-use-every-day`'s task 10 already merged
(`pixel_for_cell`, `cell_for_captured_event`, `wheel_report`, `visible_rows_for`,
`bounds_for_range`) needs no change at all - confirmed, not assumed, since each already reads
`last_bounds` generically - but must now be *proved* unaffected rather than *retrofitted*,
since task 10 was still unbuilt when this task's own text was first written: the capture
scenarios `mouse-report`, `mouse-alt-screen-arrow-keys` and its decckm sibling are the
negative control - their own stills still move, by the same two composed insets as every
other scenario's, since their text is drawn at the padded origin too; it is the *numbers*
that text decodes to that stay identical to `main`'s own, which is the narrower, separate
claim the control actually rests on, not an unchanged image. `mouse-release-outside-grid` is
the one scenario whose decoded number also changes, since its own clamped edge cell depends
on exactly how large the grid is.

Draft pull request 183 already exists for this task, opened empty by `asdlc task start`
before any of this was found; no code has been written against it. Its builder continues
there, against this amended text, rather than a fresh task or pull request.

Decided by the orchestrator, standing in for the owner, before this task resumed building -
not during or after a build, unlike the "Amended 2026-12-20" precedent above this one on a
sibling task of the same intent (task 01, pull request 156): nothing here reconciles already-
written code against stale text, since there is no code yet.
