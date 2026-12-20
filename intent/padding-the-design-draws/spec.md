---
kind: spec
---
# Spec: The content padding the design already draws

## Requirements

### R1: The terminal's content sits inset from the window edge by `pane.gap` plus the pane's own content padding - two named values that compose, never one invented scalar
- replaces: drawing-defects-seen-on-first-use.R5

Today the grid's first column and first row start at the window's very top-left pixel, exactly
as `drawing-defects-seen-on-first-use.R5` already found: the `canvas` element `terminal_
element::terminal` returns is wrapped only in `div().size_full()`, and the canvas's own paint
closure uses the whole-window `bounds` GPUI hands it, with no inset, for every placement
(`last_bounds.set(Some(bounds))` at line 209, `metrics.visible_rows`/`visible_columns`,
`paint_grid`, `paint_cursor`, `crates/app/src/terminal_element.rs`). That diagnosis stands; only
the value, and how it is held, changes.

The design artifact (decision-10, `https://claude.ai/artifact/Ex9HHnDNY8C8fxV6BR4WVZ`) draws a
pane's content inset by two separate, named quantities, confirmed directly from it (the
intent's own Problem section):

- `pane.gap` (`project/Tokens.dc.html`'s sizes table): "6px between panes and to the window
  edge". Already a named value in the design data, not a ramp step picked by coincidence: it
  has been exported into `crates/ui/design/foundations.json` ("pane.gap": { "resting": 6,
  "grabbed": 12, "unit": "px" }, under `sizes`) and generated into `crates/ui/src/foundations/
  generated.rs` as `pub const PANE_GAP: PaneGap` with a `resting` field (6px), doc-commented
  "Design name: 'pane.gap'". The ended R5 read this same 6px as `foundations::SPACE[2]`, the
  spacing ramp's own third step, which happens to carry the same number - exactly the habit
  this intent exists to correct. `foundations::PANE_GAP.resting` is read directly instead
  (area of concern C1 covers *whether* this value applies to today's bare window at all, not
  *which* constant names it - that part is no longer in question).
- The pane's own content padding (`project/Organisms.dc.html`'s Pane stories; `project/
  App.dc.html` line 184): `padding: 8px 14px` on the terminal's text, every time either draws
  one - 8px top and bottom, 14px left and right. Read directly off the artifact's own markup
  in two independent places that agree, the same way R4's ligature fix read a value directly
  off a published still rather than from a table - but, unlike `pane.gap`, this value has no
  row of its own in `Tokens.dc.html`'s sizes table and so has never been exported into the
  design data; it stays a cited literal in `crates/app` for now, not a `foundations` constant
  (area of concern C2, below).

Composed, as the orchestrator's own decision for today's single, bare pane (Q1, below): 14px
top and bottom (`pane.gap` + 8px), 20px left and right (`pane.gap` + 14px). The mechanism R5
already specified for reaching every paint call stays exactly as designed: the canvas paint
closure (`terminal_element::terminal`, from line 166; the closure runs from line 182) shadows
`bounds` once, at the very top, with the composed, padded rectangle - before `window.
handle_input(&focus_handle, ElementInputHandler::new(bounds, entity.clone()), cx)` (today's
line 183, the closure's own first read of `bounds`) runs, so the IME's own hit region is built
from the padded rectangle too, not just `last_bounds.set` and everything after it.

### R2: The grid size reported to the pane, and every pixel-to-cell and cell-to-pixel conversion, is computed from the padded area, through one shared function that composes the same two named insets
- replaces: drawing-defects-seen-on-first-use.R6

`drawing-defects-seen-on-first-use.R6`'s own diagnosis also stands unchanged: `crates/app/src/
window.rs` calls `size::grid_size` from the window's raw `window.viewport_size()` in two
places - `apply_startup_result`'s own `declared_size` (line 239) and `on_resize`'s `computed`
(line 503) - with no padding subtracted. What R6 got wrong is its own body, not its title: it
committed to one function taking one scalar, `size::inset(dimension: f32, padding: f32) -> f32`
subtracted twice through `padded_bounds(bounds, padding: Pixels)`, and one `TERMINAL_PADDING`
constant for every call site to share. That shape cannot hold once the padding is two different
numbers on two different axes (R1): the function must compose `pane.gap` with the content
padding's own horizontal part for one axis and its vertical part for the other, not subtract a
single `padding` from both.

`size::inset(dimension: f32, padding: f32) -> f32` itself (`(dimension - 2.0 * padding).max(0.0)`)
stays exactly as planned - it is already generic over which one axis's own composed inset it is
given, floored at zero rather than negative for a window smaller than twice that axis's own
inset; `grid_size`'s own existing floor to one column and one row still applies on top of it.
What changes is `padded_bounds`'s own signature: it takes the horizontal and vertical insets as
two separate `Pixels` parameters, not one, and calls `inset` once per axis with whichever it was
given:

```rust
pub(crate) fn padded_bounds(
    bounds: gpui::Bounds<gpui::Pixels>,
    horizontal: gpui::Pixels,
    vertical: gpui::Pixels,
) -> gpui::Bounds<gpui::Pixels> {
    gpui::Bounds::new(
        gpui::point(bounds.origin.x + horizontal, bounds.origin.y + vertical),
        gpui::size(
            inset(f32::from(bounds.size.width), f32::from(horizontal)),
            inset(f32::from(bounds.size.height), f32::from(vertical)),
        ),
    )
}
```

The single `TERMINAL_PADDING` the ended R5 was going to add is replaced by two things, not one
renamed constant: `steg_ui::foundations::PANE_GAP.resting` (already generated, no new constant
needed - R1, above) and two new `pub(crate) const`s in `crates/app/src/terminal_element.rs`,
`CONTENT_PADDING_HORIZONTAL` (`gpui::px(14.0)`) and `CONTENT_PADDING_VERTICAL` (`gpui::
px(8.0)`), each with a doc comment citing the exact artifact passage R1 quotes and area of
concern C2's own note that these stay literals, not a `foundations` export, until Bruk decides
whether to name them in the design data. Every call site - the paint closure (R1) and both
`window.rs` call sites below - passes `steg_ui::foundations::PANE_GAP.resting + CONTENT_
PADDING_HORIZONTAL` and `steg_ui::foundations::PANE_GAP.resting + CONTENT_PADDING_VERTICAL` to
`padded_bounds`, the same two sums written the same way everywhere, rather than a fourth,
pre-added constant that would hide which two things it is made of (the intent's own Proposed
outcome: "never one merged constant"). Both `window.rs` call sites build `gpui::Bounds::new(gpui
::point(px(0.0), px(0.0)), window.viewport_size())`, pass it through `size::padded_bounds` the
same way, and read `.size.width`/`.size.height` off the result in place of the raw `window.
viewport_size().width`/`.height` - unchanged from R6's own original plan beyond which insets are
passed in.

Every pixel-to-cell and cell-to-pixel conversion in the app crate already reads the padded
rectangle through `last_bounds` rather than `window.viewport_size()` directly - confirmed by
re-running the grep R6's own task text named (`grep -rn "fn .*cell\|last_bounds\|viewport_size"
crates/app/src crates/app/examples`), now that `a-terminal-to-use-every-day`'s task 10 (mouse,
pull request 143) has merged to `main` since the ended R6 was written: `AppWindow::
pixel_for_cell` (line 458), `cell_for_captured_event` (line 1137), `wheel_report`/`wheel_
report_bytes` (lines 1029-1073), and `visible_rows_for` (line 906) all read `state.last_bounds.
get()`; `AppWindow::bounds_for_range` (line 1408, the IME anchor) already did too, as the ended
R6 itself found. `crates/app/examples/capture_scenario/sampler.rs` reaches the padded origin the
same way, through `AppWindow::pixel_for_cell` (line 321). None of these needs its own code
change: each already takes whatever `Bounds<Pixels>` `last_bounds` holds and does its own
arithmetic against that rectangle's `origin` and `size` without assuming either axis's inset
equals the other, so the two-inset `padded_bounds` reaches every one of them automatically once
`last_bounds.set` (R1) is fed its result. `on_scroll` (`window.rs`) is still exactly the
delta-only arithmetic it was when R6 was first written (`event.delta.pixel_delta(...).y /
line_height`), unaffected by where the origin sits. `a-terminal-to-use-every-day`'s task 11
(selection) is not built yet; it starts after this work and reads `last_bounds` the same way the
merged mouse and wheel code already does, needing no retrofit the way task 10 would have if this
work had landed after it instead of before.

## Design

### Files

- `crates/app/src/size.rs`: `padded_bounds` takes `horizontal`/`vertical` insets instead of one
  `padding` (R2); `inset` and `grid_size` are unchanged.
- `crates/app/src/terminal_element.rs`: `CONTENT_PADDING_HORIZONTAL`, `CONTENT_PADDING_
  VERTICAL` (new, `pub(crate) const`, literal pixels cited to the artifact - area of concern
  C2) in place of the ended R5's single `TERMINAL_PADDING`; no new constant for `pane.gap`
  itself, since `steg_ui::foundations::PANE_GAP.resting` already names it. The canvas paint
  closure's shadowed `bounds` (R1) composes both through `size::padded_bounds`.
- `crates/app/src/window.rs`: both call sites of `size::grid_size` (`apply_startup_result`'s
  `declared_size`, line 239; `on_resize`'s `computed`, line 503) pass the same two composed
  insets through `size::padded_bounds` (R2).

### Order of work

One change, not two: R1 and R2 are the same code change seen from the paint side and the
grid-size side, exactly as the ended R5/R6 already found (`drawing-defects-seen-on-first-use`'s
own plan) - splitting them would leave the paint-side inset and the grid-size call sites able to
disagree about which two values they compose, for no reduction in risk.

### Why this is not R5's own mistake again

R5's value traced to nothing in the artifact - a ramp index, reasoned about from `pane.gap`'s
own number by coincidence and a rough half-cell-width guess, while the artifact itself was
believed to name no terminal-content inset at all. Every value here traces to an exact artifact
passage instead, quoted under R1: `pane.gap` read by its own, already-exported name
(`steg_ui::foundations::PANE_GAP.resting`), not re-derived from the spacing ramp by index the
way the ended R5 read the same 6px - the ramp is not consulted at all this time, so there is no
coincidence left to rely on. The content padding traces to `padding: 8px 14px` read off two
independent places in the artifact that agree (`Organisms.dc.html`'s Pane stories and
`App.dc.html` line 184); it is not yet a `foundations` constant (area of concern C2), but it is
still a value read directly off the artifact's own markup, cited by file and line, never
invented or picked from an unrelated table by coincidence of number (`radius.surface` is also
14px, and is not used here for that reason alone - area of concern C2 names this explicitly, so
a future reader does not make R5's own mistake a third time).

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| No pixel value is invented; every number traces to the design artifact (decision-10) or to a token the artifact itself names. | R1, R2: `pane.gap` is read by its own already-exported name, `steg_ui::foundations::PANE_GAP.resting`; `CONTENT_PADDING_HORIZONTAL`/`VERTICAL` trace to the identical `padding: 8px 14px` drawn in both `Organisms.dc.html` and `App.dc.html`, as a cited literal rather than a named token for now (area of concern C2). |
| The 30px caption is not drawn or reserved by this work. | R1, R2: `padded_bounds` composes only `pane.gap` and the content padding; `pane.caption` (30px) is named in this spec's own design discussion but no constant, call or reserved space for it is added by R1 or R2. |
| No change to the wire between the app and the pane or server. | R2: the two `window.rs` call sites still send only the same two numbers (`declare_size(columns, rows)`) the unchanged wire call already takes; no new wire method, no change to `steg_sdk`'s description. |
| One shared function still defines the padded area for painting, the grid size, and every pixel-to-cell and cell-to-pixel conversion - never two independently written insets that could drift apart. | R1, R2: `size::padded_bounds` is the one function every call site (the paint closure, both `window.rs` sites) builds the padded rectangle through; every pixel-to-cell/cell-to-pixel conversion reads its result back from `last_bounds`, never re-deriving an inset of its own. |

## Open questions from intent

### Q1: Does today's single, bare pane (no bar, no caption, no pane surface) get `pane.gap` as well as the content padding, or the content padding alone until panes exist?
- answer: answered

Decided by the orchestrator, standing in for the owner, as recorded in the intent: both
`pane.gap` and the content padding apply to today's single, bare pane (14px top/bottom, 20px
left/right), so the content's position does not move once panes, the bar and the caption are
built. Carried to area of concern C1, below: this is not yet confirmed by Bruk himself, and the
alternative the intent records - the content padding alone for now, with `pane.gap` added only
once panes actually exist, at the cost of a 6px shift at that point - remains his to prefer
instead.

## Areas of concern

### C1: Applying `pane.gap` to today's single, bare pane is the orchestrator's own choice, not confirmed by Bruk
- owner: Bruk

Q1's answer - both insets apply now, even though no pane surface, bar or caption exists yet to
make `pane.gap` mean "between panes" - is reasoned soundly (it is what keeps the content from
moving sideways once panes exist) but is the orchestrator's own decision standing in for the
owner, made on 2026-12-20, not a value the artifact itself states for a still-bare window: the
artifact draws `pane.gap` as the gap a pane sits in from the window edge, and today's window has
no pane, only a terminal filling it directly. doc-10 R79 ("not settled until Bruk says so")
applies to this choice the same way the ended R5's own area of concern C1 applied to picking a
value at all - this is exactly such a choice, decided here only because the orchestrator stands
in for product decisions generally, not because which of two reasonable compositions to use
today is the kind of decision that standing-in was written to cover. If Bruk prefers the
alternative - content padding alone now, `pane.gap` added once panes exist - the fix is confined
to the two composed sums (R1, R2) and the capture evidence each produces; `steg_ui::
foundations::PANE_GAP`, `CONTENT_PADDING_HORIZONTAL` and `CONTENT_PADDING_VERTICAL` themselves
would be unaffected, since they are still exactly what the artifact draws either way.

### C2: The content padding has no named value in the design data; adding one is the owner's to decide, not this spec's
- owner: Bruk

`pane.gap` and `pane.caption` are both already in `crates/ui/design/foundations.json`'s own
`sizes` object and already generated into `crates/ui/src/foundations/generated.rs`
(`PANE_GAP`, `PANE_CAPTION`) - they are *named* values in the artifact's own `Tokens.dc.html`
sizes table, exported the ordinary way (decision-11 point 4; doc-17 R121, R122). The content
padding (R1's `CONTENT_PADDING_HORIZONTAL`/`VERTICAL`, 8px/14px) is different in kind, not only
in degree: it is drawn repeatedly and consistently in the artifact's markup (`Organisms.dc.html`,
`App.dc.html`), but it has no row of its own in `Tokens.dc.html`'s sizes table and so was never
given a name there at all - there is nothing for an export to carry across under doc-17's own
rule ("exported... under the names the design gives them"). `crates/app`'s terminal view is not
bound by R120's bar on a component literal either way: doc-17's own scope excludes it by name
("the terminal view uses foundations for its themes, and is not a component of this package's
four levels unless its plan finds it should be") - confirmed mechanically, not just by reading
the spec: `just check-ui-colours`/`check-ui-levels` (`tools/src/steg_tools/ui_colours.py`,
`ui_levels.py`) scan only `crates/ui/src`, never `crates/app`, so `just check` would not refuse
`CONTENT_PADDING_HORIZONTAL`/`VERTICAL` as literals there. So nothing in the repository's rules
or checks *requires* this spec to export the content padding before using it.

Whether it *should* be exported anyway is a real question this spec does not decide, because
doing so means naming a value the design itself never named - and doc-17's own first open
question ("whether the working data and scripts that drew the design's pages are published
into the artifact... or are kept in the repository... For Bruk") shows that where such a name
would even come from is still unsettled. Inventing one here - "pane.content", or any other
name - would be this spec making a design-system decision on Bruk's behalf, not transcribing
one he already made, which is a different thing from the ramp-index mistake R5 made (R5 picked
the wrong *source* for an existing named value; naming an unnamed one is deciding new design
data to exist at all).

Recommendation, not a decision: add `"pane.content": { "vertical": 8, "horizontal": 14, "unit":
"px", "use": "The terminal text's own padding inside a pane (Organisms.dc.html, App.dc.html)" }`
to `crates/ui/design/foundations.json`'s `sizes` object, the same shape `pane.gap` already has,
then run `uv run --quiet --project tools steg-generate-foundations` (`just generate-foundations`)
to write the matching constant into `crates/ui/src/foundations/generated.rs`; `just
check-foundations` then passes against the new pair, the same way it already does for `PANE_GAP`
and `PANE_CAPTION`. Until Bruk decides to do this (or decides the literal is fine to keep), R1
and R2 cite `CONTENT_PADDING_HORIZONTAL`/`VERTICAL` to the artifact's own markup directly, as
the interim - a disclosed literal in `crates/app`, not an invented one, and not a route this
spec invents around the open question doc-17 already carries.
