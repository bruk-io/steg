---
kind: plan
---
# Plan: Drawing defects seen on first use

## Files that change

- crates/app/src/terminal_element.rs
- crates/app/src/metrics.rs
- crates/app/src/size.rs
- crates/app/src/window.rs
- crates/app/src/mouse.rs
- crates/app/scenarios/cursor-dissolve.toml
- crates/app/scenarios/focus-change-dissolve.toml

## Order of work

Three steps, independent of each other except for the dependency each one names up front.
None waits on an undecided product question - every area of concern the spec carries is
already decided by the orchestrator standing in for the owner (Q1-Q4, C1, C2), or is a
cross-intent sequencing note the orchestrator applies when it orders the two intents' own
tasks (C3), not something either plan is bound by on its own.

### Step 1: app - the cursor reveals the character and draws hollow when unfocused (R1, R2, R3)
- delivers: R1, R2, R3

Depends on pull request 101 (`task-1.127-app-the-cursor-dissolves-and-re-forms`) being on
`main` first - this step is written against PR 101's own names
(`apply_fade_schedule_decision`, `update_focus_tracking`, `active_cursor_fade_pattern`,
`should_show_cursor_fade`, `now_in_focus`), not `main`'s own older copy of `paint_cursor`.
Start this step once PR 101 has merged, not before.

All in `crates/app/src/terminal_element.rs`:

1. Add `enum CursorPaint { Hidden, Dissolve, Steady, Hollow, Underline, Bar }` and
   `fn cursor_paint_plan(shape: CursorShape, visible: bool, focused: bool, blink_requested: bool,
   reduce_motion: bool, ended: bool) -> CursorPaint` beside `PieceState`/`piece_states_at`.
   `focused` is `now_in_focus` (`window_active && pane_focused`), already computed in
   `paint_cursor` before this call.

2. Reproduce the bug in `cursor_paint_plan`'s own first body, before writing the real table
   (`.claude/rules/testing.md`: "a bug is reproduced as a failing test, committed, before the
   fix"). Today's real `paint_cursor` has no per-row answer for R1 and R2 at all - it reads
   `focused` only to decide `Dissolve` vs. not, then falls through to the one bare `cursor.
   shape == CursorShape::Block => fill(...)` match arm regardless of whether the pane is
   focused, so there is no existing value to mirror for either R1's or R2's own rows. The stub:
   `!visible` -> `Hidden`; `shape == Underline` -> `Underline`; `shape == Bar` -> `Bar`; `shape
   == BlockHollow` -> `Hollow`; `shape == Block && focused && blink_requested && !reduce_motion
   && !ended` -> `Dissolve`; every other `Block` row - both R1's (`focused = true`) and R2's
   (`focused = false`) - falls through to a single, explicitly temporary `CursorPaint::Hidden`
   placeholder, commented as reused only as a sentinel distinct from both real answers (`Steady`
   for R1, `Hollow` for R2), never painted: nothing calls `cursor_paint_plan` yet (that is point
   4, below), so this value never reaches a real paint call during the time it exists. Write
   `cursor_paint_plan_matches_the_engineers_own_table`, in the same style as `piece_states_
   at_matches_the_engineers_own_table`: every `(blink_requested, reduce_motion, ended)`
   combination at `shape = Block, focused = true` asserts `Steady` (R1); every combination of
   the same three at `shape = Block, focused = false` asserts `Hollow`, including with `reduce_
   motion = true` (R2, Q4 - unfocused is hollow either way); `shape = BlockHollow` asserts
   `Hollow` for every other input (unchanged); `shape = Underline`/`Bar` assert `Underline`/
   `Bar` for every other input (R3); `visible = false` asserts `Hidden` for every shape. Run
   `cargo test -p steg-app cursor_paint_plan`, see every R1 row and every R2 row fail (the stub
   returns `Hidden` for both; the test expects `Steady` or `Hollow`), and commit the test at
   this failing commit.

3. Replace only the stub's final `CursorPaint::Hidden` fallback:
   ```
   if !focused {
       // C2: deliberate - an unfocused pane and an explicit hollow-block request (above)
       // draw identically; recorded as an area of concern (C2) rather than a defect, since
       // a later mode that wants to tell them apart would need a signal this variant does
       // not carry.
       return CursorPaint::Hollow;
   }
   CursorPaint::Steady
   ```
   the one change the whole step is about - and watch the same test, unedited, turn every R1
   row and every R2 row green.

4. Wire it in: `paint_cursor` replaces its own `let gate = should_show_cursor_fade(...)` and
   `cursor.shape == CursorShape::Block && gate` with `let plan = cursor_paint_plan(cursor.shape,
   cursor.visible, now_in_focus, cursor.blinking, reduce_motion_enabled(), ended);` and
   `apply_fade_schedule_decision(fade, matches!(plan, CursorPaint::Dissolve))` - PR 101's own
   invariant (the wake-cancel decision and the paint-dissolve decision are one decision read
   twice) is preserved because both still come from this one `plan`. The trailing `match
   cursor.shape { Block => ..., BlockHollow => ..., Underline => ..., Bar => ... }` becomes
   `match plan`: `Hidden | Dissolve => unreachable!(...)` (the early return on `!cursor.visible`
   and the `should_run` branch above already handle both); `Steady` paints the same opaque
   `fill(Bounds::new(origin, size), colour)` `Block` always has, then calls `cursor_piece_
   bounds(origin, metrics.cell_width, metrics.line_height)` (unchanged) and `paint_cursor_
   glyph_reveal` with that result and a literal `[PieceState::Whole; 6]`, exactly
   `paint_cursor_fade`'s own call shape; `Hollow` paints `gpui::outline(...)` exactly as
   `BlockHollow` already does; `Underline`/`Bar` are untouched.

5. `should_show_cursor_fade` has no caller left once step 4 lands. Delete it and its own six
   `AC#3` isolated-case tests (lines ~1584-1634 of PR 101's copy) - `cursor_paint_plan_matches_
   the_engineers_own_table` already covers every one of those same combinations (`focused =
   true`, every `blink_requested`/`reduce_motion`/`ended`) plus the new `Hollow`/`Steady` rows
   those tests never had a name for. This removal is this step's own call, not something the
   spec states outright; said here so a reviewer does not read it as an unexplained departure.

6. Correct both scenario files' comments that currently describe the bug as correct
   (`crates/app/scenarios/cursor-dissolve.toml`: "the cursor over the character is drawn as a
   plain, steady block instead, with no glyph reveal at all" becomes a hollow outline, R2;
   `crates/app/scenarios/focus-change-dissolve.toml`: "Shows the solid, non-fading block while
   unfocused" becomes "Shows a hollow outline while unfocused, the character showing through").

7. Publish the re-captures on this step's own pull request's `evidence/pr-<n>` branch (its own
   pull request number, once opened). `just capture-scenario echoed-keys`: stills 3, 4 and 8
   change (the character now shows through); every other still in that scenario - the idle
   waits, the typed-line still, `down`/`up` - stays byte-identical to `main`'s own capture,
   since nothing here touches painting outside the cursor's own cell. `just capture-scenario
   cursor-dissolve` and `focus-change-dissolve`: only the `focus = false` steps' own stills
   change (solid block to hollow outline); every idle-dissolve still (whole, partly dissolved,
   most dissolved, re-formed, all while focused) stays byte-identical, since R1-R3 change
   nothing about the dissolve path itself. `just capture-scenario scrollback` is untouched by
   this step - nothing in it exercises the cursor at all.

### Step 2: app - operator ligatures off by default (R4)
- delivers: R4

No dependency on Step 1 or Step 3.

1. `crates/app/src/metrics.rs`: add `use std::sync::Arc;` and `pub(crate) fn
   terminal_font_features() -> gpui::FontFeatures { gpui::FontFeatures(Arc::new(vec![
   ("calt".to_owned(), 0), ("liga".to_owned(), 0)])) }` beside `terminal_font` (confirmed
   directly against the pinned `gpui-0.2.2` source, `crates/gpui/src/text_system/
   font_features.rs`: `FontFeatures` is `pub struct FontFeatures(pub Arc<Vec<(String,
   u32)>>)`, `Default` shares one empty `Arc`, and `disable_ligatures()` sets only `("calt",
   0)` - confirming the spec's own claim that it cannot be relied on for `liga` too). Change
   `terminal_font`'s own `features: gpui::FontFeatures::default()` to `features: terminal_
   font_features()`.
2. Add `terminal_font_features` to `crates/app/src/terminal_element.rs`'s `use
   crate::metrics::{CellMetrics, ...}` import, and change its own, second `terminal_font`
   (the one taking `style: &CellStyle, family: &str`) from `features: gpui::FontFeatures::
   default()` to `features: terminal_font_features()` - the one function both now call,
   so the font `CellMetrics::measure` measures with and the font every run paints with can
   never disagree on features (module doc's own existing reasoning for resolving `family`
   once, applied to features too).
3. Unit test in `metrics.rs`'s existing `mod tests`: `terminal_font_features_disables_
   calt_and_liga` asserts `terminal_font_features().tag_value_list()` contains `("calt".
   to_string(), 0)` and `("liga".to_string(), 0)`. Pure, no window.
4. Negative control, `just capture-scenario echoed-keys`: with `terminal_font_features()`
   temporarily reverted to `gpui::FontFeatures::default()` (an uncommitted scratch edit),
   capture and confirm `=>` at columns 21-22 of the typed line still renders as the one joined
   `⇒`, exactly as `evidence/pr-128` shows it; restore the real fix, capture again, and confirm
   it is now two distinct glyphs. `fi` at columns 24-25, and every other still in this
   scenario, stay byte-identical to `main`'s own capture, since this fix changes no glyph `fi`
   already uses and touches no other scenario. Publish both captures on this step's own pull
   request's `evidence/pr-<n>` branch (the number is this step's own pull request, once
   opened), naming the control explicitly as a control, not a silent rerun.

### Step 3: app - fixed padding around the grid, through one shared function (R5, R6)
- delivers: R5, R6

Depends on the sibling intent's own task 10 (`a-terminal-to-use-every-day`, mouse event
handling, pull request 143) being on `main` first - a dependency in words, not an `asdlc` task
dependency, since task 10 belongs to a different intent. Start this step once task 10 is on
`main`, not before: point 4, below, retrofits task 10's own new pixel-to-cell conversion onto
the padded origin, and doing that is part of this step, not a follow-up to schedule later -
leaving it for whoever builds task 11 (selection) to discover is exactly the rework C3 exists
to avoid.

1. `crates/app/src/size.rs`: add `pub(crate) fn inset(dimension: f32, padding: f32) -> f32 {
   (dimension - 2.0 * padding).max(0.0) }` beside `grid_size` - unchanged from the spec's own
   signature. Add `pub(crate) fn padded_bounds(bounds: gpui::Bounds<gpui::Pixels>, padding:
   gpui::Pixels) -> gpui::Bounds<gpui::Pixels>`, built from `inset`:
   ```
   gpui::Bounds::new(
       gpui::point(bounds.origin.x + padding, bounds.origin.y + padding),
       gpui::size(
           gpui::px(inset(f32::from(bounds.size.width), f32::from(padding))),
           gpui::px(inset(f32::from(bounds.size.height), f32::from(padding))),
       ),
   )
   ```
   This is the one function every place that needs the padded rectangle - painting, both
   places that declare the grid's own size, and (point 4) a pixel-to-cell conversion - builds
   it through, so the origin is shifted and the size is inset by the exact same arithmetic
   everywhere, never by code written twice that could drift apart (R6's own title: "every
   pixel-to-cell conversion... through one shared function"). This is a disclosed departure
   from the spec's own literal text, which has `window.rs`'s two call sites and the paint
   closure each call `inset` directly on plain floats; here both still do, just one layer down,
   inside this one additional function, so a caller holding a real `Bounds` never repeats the
   origin-shift-plus-inset arithmetic by hand. Update this module's own doc comment (today:
   "Pure state and functions - no `gpui::Window`... Dimensions are plain pixel values") to note
   `padded_bounds` as the one exception, kept here beside `inset` because it is built directly
   from it. Three unit tests, all pure, no window: `inset_removes_padding_from_both_sides` (a
   viewport sized so the padding crosses at least one whole cell boundary; `grid_size` called
   with the inset-adjusted width/height reports one fewer column and one fewer row than
   `grid_size` called with the raw viewport); `inset_floors_at_zero_rather_than_going_negative`
   (a viewport narrower or shorter than twice the padding); `padded_bounds_shifts_the_origin_
   and_insets_the_size_together` (a `Bounds` with a non-zero origin; the result's origin moves
   by exactly `padding` in both axes and its size matches what `inset` alone gives each
   dimension).

2. `crates/app/src/terminal_element.rs`: add `pub(crate) const TERMINAL_PADDING: gpui::Pixels
   = steg_ui::foundations::SPACE[2];` (6px - decided by the orchestrator standing in for the
   owner, under Q2; not yet confirmed against the design artifact, C1, so one constant is where
   Bruk changes it in one place once he has). Add `use crate::size;` to this file's imports. In
   `terminal`'s own canvas paint closure, shadow `bounds` at the very top with `let bounds =
   size::padded_bounds(bounds, TERMINAL_PADDING);`, before `window.handle_input(...)` (the
   closure's own first read of `bounds` today). Every later read of `bounds` in the closure -
   `window.handle_input`, `last_bounds.set`, `metrics.visible_rows`, `paint_grid`,
   `paint_cursor` - now reads the padded rectangle with no further change, including the IME's
   own hit region (`last_bounds` is what `bounds_for_range`, `window.rs`, reads) and (point 4,
   below) whatever task 10's own pixel-to-cell conversion reads.

3. `crates/app/src/window.rs`: both call sites of `size::grid_size` (`declared_size`, on
   attach; `on_resize`'s `computed`) build `gpui::Bounds::new(gpui::point(px(0.0), px(0.0)),
   window.viewport_size())`, pass it through `size::padded_bounds(..., crate::terminal_
   element::TERMINAL_PADDING)`, and read `.size.width`/`.size.height` off the result in place
   of the raw `viewport.width`/`viewport.height` - the same one function point 2 uses, rather
   than the raw `window.viewport_size()` values, confirmed as the only two call sites of
   `grid_size`/`viewport_size` in the app crate including `examples/capture_scenario/` (re-run
   `grep -rn "viewport_size\|grid_size" crates/app/src crates/app/examples` at build time to
   re-confirm this is still true before changing anything - a new call site would mean this
   step's own file list is short one entry).

4. Task 10's own new pixel-to-cell conversion (not named here - it does not exist in this
   repository yet; find it with `grep -rn "fn .*cell\|last_bounds\|viewport_size" crates/app/
   src/mouse.rs crates/app/src/window.rs` once task 10 is on `main`) is the inverse of `cell_
   origin`: given a raw event position, it needs the padded rectangle to subtract the origin
   and floor-divide by cell width/line height. Confirm its caller passes `state.last_bounds.
   get()` - already `size::padded_bounds`'s own output, from point 2 - rather than `window.
   viewport_size()` or an un-padded `Bounds`, the same way `bounds_for_range` already does;
   change it if it does not. The function itself needs no new call to `padded_bounds`: `last_
   bounds` already is that function's result, and calling it a second time on an already-padded
   rectangle would pad it twice. Also confirm `on_scroll` (`window.rs`) is still exactly the
   delta-only arithmetic it is today - R6's own note, unaffected, named so a reviewer does not
   read its absence from this grep as a miss; if the scroll view has grown an absolute-position
   pixel-to-cell conversion of its own by the time this step builds, route it through `last_
   bounds` the same way. Add two tests to the conversion's own module: a click at a pixel inside
   the padded grid area maps to the cell `cell_origin`'s own inverse arithmetic predicts; a
   click at a pixel inside the padding itself clamps to the nearest edge cell - the plain
   default this plan commits to, matching the clamping `grid_size`'s own floor already applies
   at the grid's other edges - unless task 10's own existing contract for a point past the
   grid answers `None` instead, in which case match that and say so as a departure on this
   step's own pull request, rather than introduce a second convention for "outside the grid."

5. Correct the scenario files' comments as needed: none of the four currently claims an
   unpadded origin as a fact that would now be wrong (R5/R6's own stills, below, are the proof;
   no comment text in `cursor-dissolve.toml`, `echoed-keys.toml`, `focus-change-dissolve.toml`
   or `scrollback.toml` needs editing for this step).

## Risks

- **C1**: decided by the orchestrator standing in for the owner - `foundations::SPACE[2]`, 6px,
  used as this step's own padding value, even though the design artifact itself names no
  terminal-content inset and so does not confirm it (doc-10 R79). One constant
  (`TERMINAL_PADDING`) is where Bruk changes it in one place if he picks differently once he
  has looked.
- **C2**: after Step 1, `CursorShape::BlockHollow` and an unfocused `CursorShape::Block` paint
  identical pixels for two different reasons - deliberate (Q3, accepted), recorded both as a
  code comment at `cursor_paint_plan`'s own `!focused -> Hollow` arm (Step 1, point 3) and here,
  so a later mode that wants to tell them apart knows `Hollow` does not currently carry which
  reason it was.
- **C3, ordering**: Step 3 as a whole depends on the sibling intent's task 10 landing on `main`
  first (point 4 retrofits its new conversion onto the padded origin), and this spec's own
  design note already says task 11 (selection) should not start until Step 3 is on `main`, so
  task 11's own pixel-to-cell conversion is written once, correctly, from the start rather than
  against today's unpadded origin and then revisited. Both orderings are the orchestrator's to
  enforce across the two intents' own task sequencing, not something either task's own plan is
  bound by on its own.
- Steps 1 and 2 both re-capture `echoed-keys`, in different, non-overlapping regions of the
  same typed line (the cursor over `i`/`f`/`i`, columns 21-22's `=>`) - if they merge out of
  order, whichever merges second should re-capture against `main` as it stands then, not
  against the pre-Step-1 baseline, so its own pull request does not misattribute a still's
  change to the wrong fix.
- Step 3 changes every still in every one of the four scenario files - the origin moves for
  all of them. `evidence/pr-128` and every other already-published `evidence/pr-<n>` branch
  stay exactly as captured, pinned to their own commits (`record-the-app-without-a-window.R2`'s
  own byte-identical guarantee) - they are historical records, not rebaselined; Step 3's own
  pull request publishes a fresh, disclosed set of stills on its own `evidence/pr-<n>` branch
  instead, the comparison being against `main`'s current stills, not an edit to any orphan
  branch.
- `recording.gif`'s own known nondeterminism in the capture tool's `wait` step (stills are
  deterministic; the recording is not) means every step's own proof compares stills, never the
  recording, byte for byte - not something any step here fixes.
- Step 1 is written against pull request 101's own code, which is still open; if a further
  review round changes `apply_fade_schedule_decision`'s, `update_focus_tracking`'s or `active_
  cursor_fade_pattern`'s own shape before it merges, re-read PR 101's actual merged diff before
  starting Step 1, rather than build against this plan's snapshot of its current, open state.
- Deleting `should_show_cursor_fade` and its own six tests (Step 1, point 5) is this plan's own
  call, not stated in the spec - flagged so a reviewer judges it as a deliberate consolidation
  (the new table test already covers every case the old tests did) rather than an unexplained
  loss of coverage.

## Proof

- R1: `cursor_paint_plan_matches_the_engineers_own_table`'s `shape = Block, focused = true`
  rows (unit, `terminal_element.rs`), seen failing against the stub before the fix and passing,
  unedited, after it (Step 1, points 2-3). `just capture-scenario echoed-keys`, re-captured:
  stills 3, 4 and 8 (the cursor over `i`, `f`, `i` again) show the character, where `evidence/
  pr-128`'s own pull request measured them "completely hidden."
- R2: the same table test's `shape = Block, focused = false` rows, both values of `reduce_
  motion` (Q4) - seen failing against the stub (which returns the same placeholder for these
  rows as R1's, point 2) and passing, unedited, once point 3's `!focused -> Hollow` arm lands.
  `just capture-scenario cursor-dissolve` and `just capture-scenario focus-change-dissolve`,
  re-captured: both scenarios' own `focus = false` steps now show a hollow outline with the
  character showing through, not a solid block.
- R3: the same table test's `shape = Underline`/`Bar` rows, every other dimension - a negative
  control is not needed (nothing changes; the spec's own words).
- R4: `terminal_font_features_disables_calt_and_liga` (unit, `metrics.rs`). `just capture-
  scenario echoed-keys`, re-captured: `=>` at columns 21-22 is two glyphs, not `⇒`; `fi` at
  columns 24-25 and every other still stay byte-identical to `main`. The negative control
  (Step 2, point 4) is posted on this step's own pull request before the real re-capture.
- R5: the discriminating pixel sample the spec names - the `S` in `Steg`'s own leftmost dark
  pixel, and the typed row's own topmost dark pixel - each move by exactly `TERMINAL_PADDING`
  and no more, read off `just capture-scenario echoed-keys`'s re-capture, posted on Step 3's
  own pull request. This is a visible, intentional change to every still in every scenario file
  (Risks, above) - `just capture-scenario cursor-dissolve`, `echoed-keys`, `focus-change-
  dissolve` and `scrollback`, all re-captured and all disclosed as changed on that pull request.
- R6: `inset_removes_padding_from_both_sides`, `inset_floors_at_zero_rather_than_going_
  negative` and `padded_bounds_shifts_the_origin_and_insets_the_size_together` (unit,
  `size.rs`). The same re-captured stills named under R5 are also this requirement's proof for
  painting; no existing scenario types a line long enough to show one fewer column actually
  drawn, so that part is stated, not evidenced, exactly as the spec says. Step 3's point 4 is
  proved by the two click-mapping tests described there, in whatever file task 10's own
  conversion function lands in, run as part of this step - not deferred.
- All requirements together: `just check` passes on each step's own branch; `asdlc document
  check` and `asdlc branch check` print nothing on this plan's own branch.
