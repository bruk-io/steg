---
kind: spec
---
# Spec: Drawing defects seen on first use

## Requirements

### R1: The character under a block cursor is legible whenever the pane holds keyboard focus

Blinking requested or not, Reduce Motion on or off, mid-dissolve or not, the pane's program
ended or not - as long as the window is active and this pane is the one focused
(`window.is_window_active() && focus_handle.is_focused(window)`, already computed in
`paint_cursor` as `now_in_focus`, `crates/app/src/terminal_element.rs`), a `CursorShape::Block`
cursor never fully hides the character under it. Today it does whenever
`should_show_cursor_fade`'s gate is closed - blink not requested, Reduce Motion on, or the pane
ended - because only `paint_cursor_fade`'s own `paint_cursor_glyph_reveal` ever draws the
character in the background colour over the cursor; every other path falls through to one
opaque `window.paint_quad(fill(...))` over the whole cell. Checked by: a table-driven unit test
over every (`blink_requested`, `reduce_motion`, `ended`) combination with `focused = true` and
`shape = Block`, asserting the plan is `CursorPaint::Steady` for every one of those rows, in the style of this file's own
`piece_states_at_matches_the_engineers_own_table`; no window needed, since the decision is pure
data. This table test is written first, against today's code (`cursor_paint_plan` does not
exist yet, so the nearest equivalent - a test asserting these rows reach the opaque,
non-revealing fill `paint_cursor` draws today - is what is seen to fail), committed before the
fix, per `.claude/rules/testing.md`. The table test proves only the *plan*, never that
`Steady`'s own paint actually reveals the glyph - that is `paint_cursor`'s own match arm calling
`paint_cursor_glyph_reveal`, which (like `paint_cursor_fade` itself) needs a real `Window` and
so cannot be driven from a unit test (PR 101's own doc on `paint_cursor_fade`/`schedule_fade_
wake`: "verified by the live run instead, not a unit test"). That half is proven by `just
capture-scenario echoed-keys`: that scenario's pane never requests blinking, so stills 3, 4 and
8 - where the cursor sits over `i`, `f` and `i` again - are the ones `evidence/pr-128`'s own
pull request body measured as "not legible... completely hidden"; re-captured, all three must
show the character.

### R2: A pane without keyboard focus draws its block cursor hollow

Whenever this pane is not the one with keyboard focus - the window inactive, or (once a later
intent adds a second focusable pane) another pane focused - a `CursorShape::Block` cursor draws
as `CursorShape::BlockHollow` already does, an outline with whatever the ordinary grid painting
already drew showing through, never the solid fill it draws today. `paint_cursor` has the
hollow painting already; nothing today ever chooses it for an unfocused window. Reduce Motion
does not change this: an unfocused cursor is hollow whether or not Reduce Motion is on (Q4).
Checked by the same table test as R1, with `focused = false` across every other dimension,
asserting the plan is `CursorPaint::Hollow` - again written first against today's code (which
has no path from "unfocused" to any paint decision at all, so the control is this same test
asserting today's actual result, a solid block, seen to fail before the fix lands) and
committed before the fix. The table test proves the plan only; that `Hollow` actually paints
`gpui::outline(...)` rather than the fill is proven, as for R1, by a real paint - `just
capture-scenario cursor-dissolve` and `just capture-scenario focus-change-dissolve`: both
already script a `focus = false` step over a character, and both scenario files' own comments
currently describe the wrong result as correct - `cursor-dissolve.toml`, "the cursor over the
character is drawn as a plain, steady block instead, with no glyph reveal at all";
`focus-change-dissolve.toml`, "Shows the solid, non-fading block while unfocused" - both
comments are corrected by the task that builds this, and both stills change from a solid block
to a hollow outline with the character showing through.

### R3: Bar and underline cursors are unaffected

`CursorShape::Underline` and `CursorShape::Bar` keep drawing their own thin bar, in focus or
out, blinking or not - they never covered the whole cell and so never hid the character, and
nothing here changes that. Named as its own requirement because the intent states it as an
outcome, not because any code changes. Checked by the same table test: every row with
`shape = Underline` or `shape = Bar` asserts the plan is `CursorPaint::Underline`/`Bar` for
every other dimension - a negative control is not needed here, since nothing changes and the
test passes against today's code as well as tomorrow's.

### R4: `=>`-style operator ligatures are off by default

A terminal cell shows the character that is in it: `=>` renders as the two characters `=` and
`>`, never the single joined arrow glyph `⇒` the font draws today. Confirmed directly from
`evidence/pr-128`'s own published still `2.png` (`git show
origin/evidence/pr-128:2.png`, read as an image): `=>` in the typed line `Steg 0123 [ok] {a-z}
=> fi` is one joined glyph, exactly as that pull request's own body measured it. The intent's
own second claim, that `fi` is "joined into one glyph", is not borne out by that same still:
`f` and `i` sit as two ordinary, separately spaced characters, exactly as `evidence/pr-128`'s
own body already found by a per-pixel diff across stills 3 and 4 ("`fi`... stays two separate
glyphs... there is no merged 'fi' shape here"). This requirement is corrected accordingly: it
covers the operator-pair substitution actually seen, not `fi`, which needs no change and is
asserted to stay exactly as it already draws.

`crates/app/src/terminal_element.rs`'s `terminal_font` and `crates/app/src/metrics.rs`'s
`terminal_font` each build their own `gpui::Font` with `features: gpui::FontFeatures::default()`
- an empty feature list, which leaves whichever the resolved font's own default is in force
(`gpui-0.2.2`'s `FontFeatures::default()`, confirmed directly in gpui's own
`text_system/font_features.rs`: an empty tag list, not calt-off). `gpui::FontFeatures` also
offers `disable_ligatures()`, but it sets only `calt` (contextual alternates) to `0`; this
capture cannot say from here whether JetBrains Mono keys its own `=>` substitution on `calt` or
on `liga` (standard ligatures) - only that one of the two produces what still `2.png` shows. The
design does not guess: a new function, `terminal_font_features()` (new, `crates/app/src/
metrics.rs`), returns a `gpui::FontFeatures` built directly (its inner `Vec<(String, u32)>` is
public) disabling both `calt` and `liga`, and both `terminal_font` functions call it in place of
`gpui::FontFeatures::default()` - one function, so the font shaped to measure `cell_width`
(`CellMetrics::measure`) and the font shaped to paint every run can never disagree on features,
the same reasoning `metrics.rs`'s own module doc already gives for resolving `family` once
("resolving it twice, independently, is the same bug class reintroduced at the next font
change").

doc-10 R23 ("the terminal font, size, line height, ligatures, and fallback fonts are
configurable") is not met or contradicted by this requirement: Q1 decides ligatures stay off
with no setting, since settings do not exist yet; R23 stays open, for whenever settings are
built. Disabling `liga` is scoped to this one font-building path - the terminal view's own cells,
never a fallback face used anywhere else in the app - and is deliberate, not collateral: a
monospace terminal cell showing a required ligature from some other script would be its own,
separate defect, not something this requirement trades away.

Checked by: a unit test asserting `terminal_font_features().tag_value_list()` contains
`("calt", 0)` and `("liga", 0)` - pure, no window. Also checked by `just capture-scenario
echoed-keys`: re-captured, the `=>` at columns 21-22 of the typed line must render as two
distinct glyphs rather than the one joined arrow `evidence/pr-128`'s own stills show, while `fi`
at columns 24-25 stays exactly as it already draws (unaffected, since the fix changes no glyph
`fi` already uses). The negative control: run the capture with `terminal_font_features()`
reverted to `gpui::FontFeatures::default()` first and confirm the re-capture still shows the
joined `⇒` exactly as `evidence/pr-128` does, before applying the real fix and re-capturing
again to confirm it is now two glyphs - proving the still actually exercises this code path,
not a scenario that would have looked the same either way.

### R5: The terminal's content sits a fixed padding in from every edge of the window

Today the grid's first column and first row start at the window's very top-left pixel: the
`canvas` element `terminal_element::terminal` returns is wrapped only in `div().size_full()`
(`crates/app/src/window.rs`'s `Render::render`), and the canvas's own paint closure uses the
`bounds` GPUI hands it - the whole window - with no inset, for every placement
(`last_bounds.set(Some(bounds))`, `metrics.visible_rows(bounds, ...)`, `paint_grid(..., bounds,
...)`, `paint_cursor(..., bounds, ...)`, `crates/app/src/terminal_element.rs`). A fixed padding,
the same on all four sides, insets that whole rectangle before any of these calls - this is one
small change to one function, not four: the closure shadows the `bounds` it is given, once, at
the top, before `window.handle_input(&focus_handle, ElementInputHandler::new(bounds, ...), cx)`
- the physically first read of `bounds` in the closure today - runs, so the IME's own hit
region is built from the padded rectangle too, not just `last_bounds.set` and everything after
it.

The value is a named spacing step, never a literal (`.claude/rules/app.md`, "Do not invent a
colour, a size or a motion"): `steg_ui::foundations::SPACE[2]`, 6px - this spec's own proposal
for Q2, not a value the design artifact names for this purpose (doc-17's own scope: the
terminal view uses foundations for its themes, and is "not a component of this package's four
levels unless its plan finds it should be" - padding is a foundations value used directly, not
a new component). 6px is chosen over the ramp's other six steps because it already carries a
meaning in this design: `pane.gap`'s own `resting` value (`crates/ui/design/foundations.json`)
is 6px, the gap the design already uses between two panes sitting next to each other: this
padding gives the terminal the same rhythm against the window's own edge. It is also close to
half a measured cell width at this design's own terminal size (13px JetBrains Mono, roughly
7-8px advance), so the first character sits a little less than one glyph in from the frame,
read as breathing room rather than a second column. Not yet confirmed against the design
artifact itself (doc-10 R79); see area of concern C1.

Checked by: `just capture-scenario echoed-keys`, re-captured - a sample at the window's own
corner is not a discriminating check (the still is mostly `#FFFFFF` background there already,
inset or not, so that sample would pass before this change as well as after it). The
discriminating measurement, in `evidence/pr-128`'s own style (pixel sampling, not by eye): the
leftmost dark pixel of the `S` in `Steg` - today at column 0's own left edge - moves right by
exactly `TERMINAL_PADDING`; the typed row's own topmost dark pixel moves down by the same
amount. Both must move by exactly the padding and by no more, confirming the inset reaches
painting and is not off by a cell or a fraction of one. This is a visible, intentional change to
every existing still in every scenario file (`cursor-dissolve.toml`, `echoed-keys.toml`,
`focus-change-dissolve.toml`, `scrollback.toml`), disclosed as such on the pull request exactly
as `evidence/pr-128`'s own entries disclose what changed and why - not a silent diff against
that orphan branch's pinned stills, and not an edit to that branch, which stays exactly as it
was captured at `cf73a82065a7dd73cdbba5bd64ffaea92a1b4be9`
(`record-the-app-without-a-window.R2`'s own byte-identical guarantee is what makes a fresh,
disclosed set of stills at the new origin a meaningful comparison rather than an unfalsifiable
one).

### R6: The grid size reported to the pane, and every pixel-to-cell conversion, is computed from the padded area, through one shared function

`crates/app/src/window.rs` calls `size::grid_size` from the window's raw
`window.viewport_size()` in two places - once on attach (`declared_size`, around line 234) and
once on every resize (`on_resize`'s `computed`, around line 458) - with no padding subtracted.
Confirmed these are the only two call sites of `grid_size`/`viewport_size` in the app crate,
including its own `crates/app/examples/capture_scenario/` tool (`grep -rn "viewport_size\|
declare_size" crates/app/src crates/app/examples`): the capture tool opens a real `AppWindow`
through gpui's headless context (`examples/capture_scenario/main.rs`'s own `AppWindow::new`),
the same window code this spec changes, not a second, independent sizing path - so there is no
third place padding would need to reach.
If R5's inset lived only inside `terminal_element.rs`'s own paint closure, these two call sites
would keep reporting a grid wide and tall enough to fill the whole window, while painting draws
into a smaller area - the exact disagreement Q2 asks this spec to rule out. A new pure
function, `size::inset(dimension: f32, padding: f32) -> f32` (new, beside `grid_size` in
`crates/app/src/size.rs`), returns `(dimension - 2.0 * padding).max(0.0)` - floored at zero
rather than negative, for a window smaller than two paddings; `grid_size`'s own existing floor
to one column and one row still applies on top of it. Both `window.rs` call sites and
`terminal_element.rs`'s own inset (R5) compute the padded width and height by calling this one
function with the same `TERMINAL_PADDING` constant (`pub(crate)`, `crates/app/src/
terminal_element.rs`, R4's own `foundations::SPACE[2]`) - the one rule for "how much of the
viewport the padding takes", read by both the grid-size declaration and the paint bounds,
rather than two independently written subtractions that could drift apart.

Every other place a pixel position already becomes a cell position or vice versa stays correct
with no further change, because each already goes through whichever of these two the padding
reaches: `AppWindow::bounds_for_range` (`window.rs`, the IME candidate window's anchor) reads
`state.last_bounds.get()`, which the paint closure sets from the already-padded `bounds` (R5) -
no separate change needed there. `AppWindow::on_scroll` (`window.rs`) converts a scroll
*delta* (`event.delta.pixel_delta(...).y / line_height`), not an absolute position against an
origin, so it is unaffected by where the origin sits and needs no change either - named here so
a reviewer does not read its absence from this list as a miss. Task 10 of the sibling intent
(`a-terminal-to-use-every-day`, mouse event handling, not yet built) and its own task 11
(selection, not yet built) will each need a pixel-to-cell conversion of their own, the inverse
of `cell_origin`'s own cell-to-pixel arithmetic; this spec does not build that function, since
neither task exists yet, but both must read `last_bounds` the same way `bounds_for_range`
already does, never re-derive the padded origin independently (area of concern C3).

Checked by: a unit test comparing `grid_size` called with `size::inset`-adjusted dimensions
against the same viewport's raw dimensions, for a viewport sized so the padding crosses at
least one whole cell boundary - the padded call must report one fewer column and one fewer row.
A second unit test proves `size::inset` floors at zero for a viewport narrower or shorter than
twice the padding, rather than going negative. Both are pure arithmetic, no window. The
capture-scenario evidence named under R5 is also this requirement's proof for painting: the
same stills that show the inset also show, for any scenario whose typed line is long enough to
reach the right edge, one fewer column actually drawn than before - none of today's four
scenarios types a line that long, so this is stated as what a future long-line scenario would
show, not evidenced by an existing one.

## Design

### Order of work

R1 through R3 (the cursor) touch only `terminal_element.rs`'s `paint_cursor` and its own
helpers; they depend on nothing landing first beyond pull request 101
(`task-1.127-app-the-cursor-dissolves-and-re-forms`), which this design is written against,
not against `main`'s own slightly older copy of the same functions - `apply_fade_schedule_
decision`, `update_focus_tracking` and `active_cursor_fade_pattern` are PR 101's own names, not
main's, and PR 101 is already merging. Work on R1-R3 starts once PR 101 is on `main`, not
before - building against `main`'s own copy would mean redoing the same edit against PR 101's
refactor days later.

R4 (ligatures) touches only `metrics.rs` and `terminal_element.rs`'s own font-building code and
has no ordering dependency on anything else in this spec or in the sibling intent.

R5 and R6 (padding) should land before the sibling intent's own task 10 (mouse event handling)
and task 11 (selection) are built, both of which add a pixel-to-cell conversion of their own
(R6's own design note) - landing padding after either would mean that new conversion gets
written once against today's unpadded origin and then has to be revisited once this intent
merges, rather than written once, correctly, from the start (area of concern C3).

### The cursor fix (R1, R2, R3)

A new pure function, `cursor_paint_plan` (new, `crates/app/src/terminal_element.rs`, no GPUI
type in its signature - `CursorShape` is `steg_sdk`'s own plain, serde-friendly type, and its
own result type is plain too), replaces `should_show_cursor_fade`'s bare `bool` with a closed
enum naming every way a cursor is painted:

```
enum CursorPaint {
    Hidden,    // cursor.visible == false
    Dissolve,  // the six-piece fade, unchanged (R1's "mid-dissolve" row)
    Steady,    // CursorShape::Block, revealed: the fix for R1's other rows
    Hollow,    // outline - BlockHollow requested, or this pane unfocused (R2)
    Underline, // unchanged (R3)
    Bar,       // unchanged (R3)
}

fn cursor_paint_plan(
    shape: CursorShape,
    visible: bool,
    focused: bool,       // window_active && pane_focused, already computed as now_in_focus
    blink_requested: bool,
    reduce_motion: bool,
    ended: bool,
) -> CursorPaint
```

The table: `!visible` is always `Hidden`. Otherwise, `shape == Underline` is always `Underline`
and `shape == Bar` is always `Bar` (R3, unaffected). `shape == BlockHollow` is always `Hollow`
(unchanged - the program's own request). `shape == Block` is `Hollow` when `!focused` (R2);
otherwise `Dissolve` when `focused && blink_requested && !reduce_motion && !ended` (exactly
`should_show_cursor_fade`'s own gate, now read through one name instead of a second,
independently-reconstructed condition); otherwise `Steady` (R1 - every row that falls through
to the opaque quad today).

`paint_cursor` calls `cursor_paint_plan` once, in place of its own `cursor.shape ==
CursorShape::Block && gate` check, and matches on the result. `apply_fade_schedule_decision`
(PR 101's own review-fixed seam) is still called with exactly this match's own `Dissolve`
case - `apply_fade_schedule_decision(fade, matches!(plan, CursorPaint::Dissolve))` - preserving
PR 101's own invariant that the wake-cancel decision and the paint-dissolve decision are one
decision read twice, never two that could disagree. `Hollow` paints `gpui::outline(...)`
exactly as `BlockHollow` already does today. `Underline`/`Bar` are untouched. `Steady` is new:
it paints the same opaque `fill(...)` quad `Block` always has, then calls `cursor_piece_bounds`
(unchanged) and `paint_cursor_glyph_reveal` with that result and a constant
`[PieceState::Whole; 6]` in place of a phase-computed table - the six `piece_bounds` already
partition the cell exactly, so six `Whole` pieces reveal the whole character, reusing the
existing clipped-paint code with no new glyph-painting path, the same way the dissolve's own
whole phase already looks.

### Ligatures (R4)

Covered above, under R4. Files: `crates/app/src/metrics.rs` (new `terminal_font_features`,
changed `terminal_font`), `crates/app/src/terminal_element.rs` (changed `terminal_font`).

### Padding (R5, R6)

Covered above, under R5 and R6. Files: `crates/app/src/terminal_element.rs` (new
`TERMINAL_PADDING` constant, changed `terminal`'s own paint closure), `crates/app/src/size.rs`
(new `inset`), `crates/app/src/window.rs` (changed `declared_size` and `on_resize`, both call
sites of `size::grid_size`).

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| Time is read only through the app's own clock seam, never the wall clock directly. | Nothing in R1-R6 adds a clock read. R1's `Dissolve` case is exactly today's dissolve, still reading `CursorFadeState`'s own `Clock` (PR 101); R2, R3, R4, R5 and R6 make no time-based decision at all. |
| No change to the wire between the app and the pane or server. | R6 changes only the two numbers `window.rs` already sends with the unchanged `tab.declare-size` call; no new wire method, no change to `steg_sdk`'s description. R1-R5 are local painting, font and layout changes with no wire involvement. |
| Nothing in a test opens a window. | Every unit test this spec names (`cursor_paint_plan`'s own table, `terminal_font_features`, `size::inset`, `grid_size` with inset dimensions) is a pure-function test with no `gpui::Window`, matching this file's own `piece_states_at_matches_the_engineers_own_table`. What can only be seen by actually shaping and painting a frame - the ligature suppressed, the padding visible - is proven by `just capture-scenario`, which runs with nothing ever shown on screen and nobody at it (`record-the-app-without-a-window.R1`, `R3`), the same mechanism that already proves the dissolve's own behaviour today; it is not a test, and it opens no window a person or a worker can see. |

## Open questions from intent

### Q1: Should ligatures become a user-facing setting later, or stay off with no setting?
- answer: answered

Decided by the orchestrator standing in for the owner, per the intent's own text: off, no
setting, in this cut - settings are not built yet, so there is nowhere for one to live. doc-10
R23 ("configurable") stays an open, unmet requirement for whenever settings exist; this spec
does not claim to satisfy it.

### Q2: How much padding?
- answer: answered

This spec proposes `steg_ui::foundations::SPACE[2]`, 6px, the same on all four sides - reasoned
under R5. Carried to area of concern C1: the design artifact itself names no terminal-content
inset, so this value is taken from the spacing ramp by index, not read from the artifact, and
is not yet confirmed (doc-10 R79, "not settled until Bruk says so").

### Q3: Does an unfocused pane's cursor, inside a focused window that shows several panes, follow the same hollow-outline rule as an unfocused window's cursor?
- answer: answered

Decided by the orchestrator standing in for the owner: yes. The rule is stated per pane
(R2: "whenever this pane is not the one with keyboard focus"), using the same `focus_handle.
is_focused(window)` check `paint_cursor` already reads - today's single-pane window already
computes exactly this, and a later pane-splitting intent needs no change to `cursor_paint_
plan` to inherit it, only a real second `FocusHandle` to compare against.

### Q4: Is a hollow outline also the right look for an unfocused cursor when Reduce Motion is on?
- answer: answered

Decided by the orchestrator standing in for the owner: yes, unchanged either way. `cursor_
paint_plan`'s own table reads `reduce_motion` only inside the `focused` branch (gating
`Dissolve` vs. `Steady`); the `!focused` branch is `Hollow` regardless of `reduce_motion` - Q4's
"same as with it off, minus the dissolve" is what the table already gives for the focused case,
and there is no dissolve to remove from the unfocused case in the first place.

## Areas of concern

### C1: The padding value is proposed, not confirmed against the design artifact
- owner: Bruk

R5 picks `foundations::SPACE[2]` (6px) by the reasoning given there - matching `pane.gap`'s own
`resting` value and roughly half a measured cell width - but the design artifact (decision-10)
names no terminal-content inset at all, unlike every other named value this app paints with
(`.claude/rules/app.md`: "Do not invent a colour, a size or a motion"). This is a value taken
from the spacing ramp by index, reasoned about here, rather than a value the artifact itself
gives for this purpose. doc-10 R79 already states that where the artifact leaves a value
unconfirmed, "it is not settled until Bruk says so" - this is exactly such a value, decided
here only because the orchestrator stands in for product decisions generally, not because a
spacing choice is the kind of decision that question was written to cover.

### C2: `CursorShape::BlockHollow` now has two unrelated causes with identical pixels
- owner: Bruk

Today `BlockHollow` is drawn only when the pane's own program requests it (DECSCUSR). After R2,
the same outline is also drawn when a `Block`-requesting pane simply lacks keyboard focus - two
different reasons produce the same pixels, and a still, a reviewer, or a person looking at a
screenshot cannot tell which one they are looking at. This is deliberate (Q3's own decision,
"the character drawn normally inside it" either way) and not a defect, but it is worth
recording before a later change - a mode that wants to show "this pane is unfocused" and "this
pane's program asked for a hollow cursor" differently would need to add a signal
`cursor_paint_plan`'s own `Hollow` variant does not currently carry.

### C3: Landing padding before the sibling intent's mouse and selection tasks
- owner: Bruk

R6's own design note: tasks 10 (mouse) and 11 (selection) of `a-terminal-to-use-every-day`
each add a pixel-to-cell conversion that does not exist yet, and each must read the same padded
origin (`last_bounds`) this spec gives `bounds_for_range`. If this spec lands after either task,
that task's own new conversion is written once against today's unpadded origin and then has to
be revisited once this spec merges; landing this spec first avoids that rewrite. This is a
sequencing recommendation, not a requirement either task's own plan is bound by without
Bruk's own say on the order the two intents are actually worked in.
