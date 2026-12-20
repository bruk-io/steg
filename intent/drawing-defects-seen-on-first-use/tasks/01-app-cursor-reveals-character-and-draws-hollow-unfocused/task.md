---
kind: task
step: 1
delivers: [R1, R2, R3]
size: 3
---
# Task: app: the block cursor reveals its character and draws hollow when unfocused

## What to build

Pull request 101 (`task-1.127-app-the-cursor-dissolves-and-re-forms`) has now merged. This task
is written against `crates/app/src/terminal_element.rs` as it stands on `origin/main` today, not
against an open pull request: `should_show_cursor_fade`, `apply_fade_schedule_decision`,
`update_focus_tracking` and `active_cursor_fade_pattern` are already there, at lines 457, 968,
931 and 1084, and `paint_cursor` (from line 989) already computes `now_in_focus` at line 1010
and calls `should_show_cursor_fade`/`apply_fade_schedule_decision` at lines 1028-1040 exactly as
the spec and plan describe. The plan's own caveat about PR 101 still being open is resolved -
build against what is actually on `main`, which this task already confirms matches.

Deliver spec requirements R1, R2 and R3 (`intent/drawing-defects-seen-on-first-use/spec.md`),
plan step 1 (`intent/drawing-defects-seen-on-first-use/plan.md`). All in
`crates/app/src/terminal_element.rs`.

1. Beside `PieceState`/`piece_states_at`, add:
   ```rust
   enum CursorPaint { Hidden, Dissolve, Steady, Hollow, Underline, Bar }

   fn cursor_paint_plan(
       shape: CursorShape,
       visible: bool,
       focused: bool,       // now_in_focus: window_active && pane_focused
       blink_requested: bool,
       reduce_motion: bool,
       ended: bool,
   ) -> CursorPaint
   ```
   `CursorShape` is `steg_sdk`'s plain type; this function takes no `gpui` type and needs no
   window.

2. Reproduce the bug first (`.claude/rules/testing.md`: a bug is a failing test, committed,
   before the fix). Today's real `paint_cursor` has no per-row answer for R1's or R2's own
   rows at all - it falls through to one bare `cursor.shape == CursorShape::Block => fill(...)`
   regardless of focus. Write `cursor_paint_plan`'s own body as a stub first: `!visible` ->
   `Hidden`; `shape == Underline` -> `Underline`; `shape == Bar` -> `Bar`; `shape ==
   BlockHollow` -> `Hollow`; `shape == Block && focused && blink_requested && !reduce_motion
   && !ended` -> `Dissolve`; every other `Block` row (R1's `focused = true` rows and R2's
   `focused = false` rows alike) falls through to a single, explicitly-commented-temporary
   `CursorPaint::Hidden` sentinel that nothing calls yet. Write
   `cursor_paint_plan_matches_the_engineers_own_table`, in the same style as this file's own
   `piece_states_at_matches_the_engineers_own_table` (line 1444): every
   `(blink_requested, reduce_motion, ended)` combination at `shape = Block, focused = true`
   asserts `Steady`; the same three dimensions at `shape = Block, focused = false` assert
   `Hollow`, including `reduce_motion = true` (R2, Q4 - unfocused is hollow either way);
   `shape = BlockHollow` asserts `Hollow` for every other input; `shape = Underline`/`Bar`
   assert `Underline`/`Bar` for every other input (R3); `visible = false` asserts `Hidden` for
   every shape. Run `cargo test -p steg-app cursor_paint_plan`, see every R1 row and every R2
   row fail (the stub returns `Hidden`, the test expects `Steady` or `Hollow`), and commit the
   test at this failing commit.

3. Replace only the stub's final fallback:
   ```rust
   if !focused {
       // C2: deliberate - an unfocused pane and an explicit hollow-block request draw
       // identically; recorded as an area of concern (C2) rather than a defect, since a
       // later mode that wants to tell them apart would need a signal this variant does
       // not carry.
       return CursorPaint::Hollow;
   }
   CursorPaint::Steady
   ```
   and watch the same test, unedited, turn every R1 and R2 row green.

4. Wire it in: `paint_cursor` replaces its own `let gate = should_show_cursor_fade(...)` and
   `cursor.shape == CursorShape::Block && gate` with
   `let plan = cursor_paint_plan(cursor.shape, cursor.visible, now_in_focus, cursor.blinking,
   reduce_motion_enabled(), ended);` and
   `apply_fade_schedule_decision(fade, matches!(plan, CursorPaint::Dissolve))` - the
   wake-cancel decision and the paint-dissolve decision still come from this one `plan`,
   preserving PR 101's own invariant. The trailing `match cursor.shape { ... }` becomes
   `match plan`: `Hidden | Dissolve => unreachable!(...)` (the early return on
   `!cursor.visible` and the `should_run` branch above already handle both); `Steady` paints
   the same opaque `fill(Bounds::new(origin, size), colour)` `Block` always has, then calls
   `cursor_piece_bounds(origin, metrics.cell_width, metrics.line_height)` (unchanged) and
   `paint_cursor_glyph_reveal` with that result and a literal `[PieceState::Whole; 6]`,
   exactly `paint_cursor_fade`'s own call shape; `Hollow` paints `gpui::outline(...)` exactly
   as `BlockHollow` already does (lines 1051-1057); `Underline`/`Bar` are untouched.

5. **The accepted judgment call**: `should_show_cursor_fade` (line 457) has no caller left
   once point 4 lands. Delete it, and delete its own seven `AC#3` isolated-case tests at lines
   1584-1634 (`// --- should_show_cursor_fade (AC#3): the gate, one isolated case per
   test ----------` through `the_fade_does_not_show_once_the_pane_has_ended` - the plan's own
   text says "six"; counted directly against `main`, it is seven, including the one positive
   case). `cursor_paint_plan_matches_the_engineers_own_table` already covers every one of
   these same combinations, plus the new `Hollow`/`Steady` rows these tests never had a name
   for. State this mapping on the pull request, so nothing is lost silently:
   - `the_fade_shows_when_every_gate_is_open` (focused, blinking, motion off, not ended) ->
     the table's `shape = Block, focused = true, blink_requested = true, reduce_motion =
     false, ended = false` row, asserting `Dissolve`.
   - `the_fade_does_not_show_when_the_window_is_not_active` (`window_active = false`) and
     `the_fade_does_not_show_when_the_pane_is_not_focused` (`pane_focused = false`) -> both
     collapse into `focused = false` in the new table (`now_in_focus` is already
     `window_active && pane_focused`); the table's `shape = Block, focused = false, blink_
     requested = true, reduce_motion = false, ended = false` row, asserting `Hollow` (R2 -
     these two old tests proved the gate stayed closed; the new row proves what now happens
     instead).
   - `the_fade_does_not_show_when_the_cursor_is_hidden` (`cursor_visible = false`) -> the
     table's `visible = false` row, asserting `Hidden` for every shape (unchanged outcome,
     now named).
   - `the_fade_does_not_show_when_the_program_has_not_asked_for_blinking` (`blink_requested =
     false`) -> the table's `shape = Block, focused = true, blink_requested = false, reduce_
     motion = false, ended = false` row, asserting `Steady` (R1 - this is exactly the row
     that used to fall through to the opaque, non-revealing fill; the old test only proved
     the fade did not run, never what replaced it).
   - `the_fade_does_not_show_when_reduce_motion_is_on` (`reduce_motion = true`) -> the table's
     `shape = Block, focused = true, blink_requested = true, reduce_motion = true, ended =
     false` row, asserting `Steady` (R1, same reasoning).
   - `the_fade_does_not_show_once_the_pane_has_ended` (`ended = true`) -> the table's
     `shape = Block, focused = true, blink_requested = true, reduce_motion = false, ended =
     true` row, asserting `Steady` (R1, same reasoning).
   **The one thing this consolidation does not carry over**, stated on the pull request
   rather than left for a reviewer to notice: the two old tests for `window_active` and
   `pane_focused` proved the gate ANDed those two booleans *separately* - each false on its
   own closed it. `cursor_paint_plan` takes one already-ANDed `focused` bool, so no row in
   the new table can tell "window inactive" apart from "pane unfocused" - that distinction
   now lives only at the untested call site, `paint_cursor`'s own
   `now_in_focus = window_active && pane_focused` (line 1010), not in any test. This is the
   one piece of coverage the consolidation genuinely drops, not merely renames.
   This removal is this task's own call, not stated outright in the spec - said here so a
   reviewer does not read it as an unexplained loss of coverage.

6. Correct both scenario files' comments that currently describe the bug as correct:
   `crates/app/scenarios/cursor-dissolve.toml` - "the cursor over the character is drawn as a
   plain, steady block instead, with no glyph reveal at all" becomes a description of a
   hollow outline with the character showing through (R2); `crates/app/scenarios/focus-
   change-dissolve.toml` - "Shows the solid, non-fading block while unfocused" becomes "Shows
   a hollow outline while unfocused, the character showing through".

7. Capture evidence, published on this task's own pull request's `evidence/pr-<n>` branch
   (its own pull request number, once opened), embedded in the pull request body by raw URLs
   pinned to that commit. The app is never launched in a window for this: every image comes
   from `just capture-scenario <name>` (headless), and every still is looked at before it is
   published, to confirm it shows only the scenario's own text, nothing else.
   - `just capture-scenario echoed-keys`: stills 3, 4 and 8 (the cursor over `i`, `f`, and `i`
     again, per the spec's own R1) change - the character now shows through. Every other
     still in that scenario (the idle waits, the typed-line still, `down`/`up`) must stay
     byte-identical to `main`'s own capture, since nothing in this task touches painting
     outside the cursor's own cell.
   - `just capture-scenario cursor-dissolve` and `just capture-scenario focus-change-
     dissolve`: only the `focus = false` steps' own stills change (solid block to hollow
     outline, character showing through). Every idle-dissolve still (whole, partly dissolved,
     most dissolved, re-formed, all while focused) must stay byte-identical, since R1-R3
     change nothing about the dissolve path itself.
   - `just capture-scenario scrollback` is untouched by this task - nothing in it exercises
     the cursor at all; no re-capture needed.
   - Task 2 (ligatures) is independent of this task and also re-captures `echoed-keys`, in a
     different, non-overlapping region of the same typed line (columns 21-22's `=>`, versus
     this task's cursor over columns at `i`/`f`/`i`). If the two merge out of order, whichever
     merges second re-captures `echoed-keys` against `main` as it then stands, not against
     whatever baseline existed before the other merged, so its own pull request does not
     misattribute a still's change to the wrong fix.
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

- `cursor_paint_plan_matches_the_engineers_own_table` is committed once, failing against the
  stub (every R1 and every R2 row), before the fix lands, then passes unedited after it.
- `paint_cursor` calls `cursor_paint_plan` once and matches on `CursorPaint`; no second,
  independently-reconstructed condition decides the wake-cancel and paint-dissolve questions
  separately.
- `should_show_cursor_fade` and its own seven `AC#3` isolated-case tests are deleted, and the
  pull request states, for each deleted test, which table row now proves what it proved.
  `cursor_paint_plan` was built taking `window_active` and `pane_focused` as two separate
  inputs rather than this task's own single, pre-ANDed `focused` parameter, so the table
  still proves the window-inactive and pane-unfocused cases separately, as two distinct
  rows - this distinction is kept, not dropped (see "Amended 2026-12-20").
- Both scenario files' comments that described the bug as correct are corrected.
- `just capture-scenario echoed-keys` re-captured: stills 3, 4 and 8 show the character under
  the cursor; every other still in that scenario is byte-identical to `main`'s own capture.
- `just capture-scenario cursor-dissolve` and `just capture-scenario focus-change-dissolve`
  re-captured: every `focus = false` still shows a hollow outline with the character showing
  through, not a solid block; every idle-dissolve still stays byte-identical to `main`'s own
  capture.
- Every re-captured still was looked at before publishing and shows only the scenario's own
  text; all stills are on this task's own `evidence/pr-<n>` branch, embedded in the pull
  request by raw URLs pinned to that commit. `recording.gif`'s own known nondeterminism in
  the capture tool's `wait` step is not treated as a failure - only the stills are compared.
- `just check` passes. `asdlc document check` and `asdlc branch check` pass on this task's own
  branch.

## Amended 2026-12-20

`cursor_paint_plan` was built taking `window_active` and `pane_focused` as two separate
inputs, rather than point 1's own signature above, which specified one single,
pre-ANDed `focused: bool`. `drawing-defects-seen-on-first-use.R1` itself names the
two-part condition (`window.is_window_active() && focus_handle.is_focused(window)`), so
keeping both as separate inputs to the table test proves R1 and R2 at least as
faithfully as a single pre-ANDed bool would: the table asserts `Hollow` for
`(window_active = false, pane_focused = true)` and for `(true, false)` as two distinct
rows, across every other dimension. This is a departure from what this task specified to
build, not from what R1 or R2 ask for; no spec change.

The "Done when" bullet above, which said the window-inactive/pane-unfocused distinction
"no longer has a test of its own," is reworded to match: the distinction is kept, as two
rows, not dropped. The same claim, made at length in "What to build" point 5 (the
mapping from each deleted `AC#3` test to its new table row, and the paragraph beginning
"The one thing this consolidation does not carry over"), is superseded the same way;
that text is left in place as the record of what was planned, not struck.

The orchestrator decided this, standing in for the owner, during the build. Built in
pull request 156 (bruk-io/steg).
