---
kind: intent
author: Bruk Habtu
parent: drawing-defects-seen-on-first-use
---
# Intent: The content padding the design already draws

## Problem

`drawing-defects-seen-on-first-use`'s spec gives its R5 ("The terminal's content sits a fixed
padding in from every edge of the window") the value `foundations::SPACE[2]` (6px), reasoned
from the claim that "the design artifact (decision-10) names no terminal-content inset" (spec's
own R5 and area of concern C1). That claim is false.

R5's own task, `03-app-fixed-padding-through-one-shared-function` (pull request 183), was
started today. Its builder read the design artifact first, before writing any code, and stopped
there, correctly: the artifact does name a terminal-content inset, so R5's reasoning - and the
value it picked from the spacing ramp by index instead - does not hold. No code was written; the
task was stopped with the premise found false, not worked around.

The premise had already survived one look before today: an earlier design review of this work
reported "no drawn rule for padding around terminal content," which is exactly what made it into
the accepted spec as R5's own reasoning and its area of concern C1 ("the design artifact itself
names no terminal-content inset"). That review was wrong, the same way R5 was - it is how the
false premise survived a second look and reached the accepted spec before task 03's own builder
caught it today, on a third look, by reading the artifact directly rather than trusting what the
earlier review had already concluded about it.

What the artifact (decision-10, `https://claude.ai/artifact/Ex9HHnDNY8C8fxV6BR4WVZ`) actually
draws, read directly from it, not from R5's account of it:

- `project/Organisms.dc.html`, the Pane organism's own stories: the terminal's text sits
  `padding: 8px 14px` inside the pane, every time a story draws one.
- `project/App.dc.html`, the app's own mock: the same terminal text sits `padding: 8px 14px`
  (line 184); the pane grid sits `gap: 6px` between panes, with `padding: {{panePad}}`, and
  `panePad` (line 657) is 6px on three sides and 0 on whichever edge the tab bar occupies - the
  app has no bar built yet, so this reads as 6px on all four sides today.
- `project/Tokens.dc.html`: `pane.gap` is named "6px between panes and to the window edge";
  `pane.caption` is named "30px" - a caption strip above the grid that the app does not draw
  yet.
- The caption strip itself (`Organisms.dc.html`) is 30px tall with a left inset of 14px - the
  same 14px the terminal's own content padding uses. This is the artifact's own evidence that
  adding the caption later adds height above the grid only; it does not move the content
  sideways.

So the artifact does name a terminal-content inset - not as one fixed number, but as two named
values that compose: `pane.gap` (6px, between the pane and the window edge or a neighbouring
pane) and the pane's own content padding (8px top and bottom, 14px left and right, inside the
pane). R5 invented a single scalar instead of reading these two off the artifact.

## Proposed outcome

- The terminal's content is inset from the window edge the way the design draws a pane, minus
  what the app does not build yet: 14px top and bottom (`pane.gap` + the content padding's 8px),
  20px left and right (`pane.gap` + the content padding's 14px). The artifact gives the two
  values this adds (`pane.gap`; the content padding); that *both* apply today, to a single pane
  drawn with no bar, no caption and no pane surface of its own, is the orchestrator's own
  decision standing in for the owner, made on 2026-12-20, so the content's horizontal position
  does not move once panes exist - not a value the artifact itself states for this still-bare
  window. The alternative - the content padding alone for now (8px top/bottom, 14px left/right),
  with `pane.gap` added only once panes actually exist, at the cost of a 6px shift then - is
  carried below as an open question for Bruk, not decided here.
- The two values stay two named quantities that compose - `pane.gap`, and the content padding
  with separate horizontal and vertical parts - never one merged constant, so that when the
  pane, the tab bar and the 30px caption are built, the content's horizontal inset does not
  change and only the caption's height is added to the vertical inset.
- One shared function still computes the padded area used for painting, the grid size reported
  to the pane, and every pixel-to-cell and cell-to-pixel conversion, as R6 already asks; the
  function now composes two named insets instead of subtracting one scalar.
- The 30px caption is named by this work, not drawn or reserved by it.
- No pixel value is invented: every number traces to the design artifact or to a token it names.

## Affected users and systems

- `crates/app` (`terminal_element.rs`, `window.rs`, `size.rs`) - the files R5 and R6 already
  name.
- Task `03-app-fixed-padding-through-one-shared-function` on
  `drawing-defects-seen-on-first-use`, whose pull request 183 is a draft with no code - this is
  the task the new spec's requirements replace R5 (and, where made false, R6) for.
- The sibling intent `a-terminal-to-use-every-day`'s task 10 (mouse, pull request 143) has
  already merged to `main`: its pixel-to-cell conversions, the wheel's, the scroll view's and
  the headless capture example's own cell-to-pixel step (`AppWindow::pixel_for_cell`,
  `cell_for_captured_event`, `mouse_report_bytes_for_cell`, `crates/app/src/window.rs`; used by
  `crates/app/examples/capture_scenario/sampler.rs`) all exist on `main` now and are moved onto
  the shared function by this work, the same way `bounds_for_range` already is. Task 11
  (selection) is not built yet and starts after this work, reading the shared function the same
  way.

## Constraints

- No pixel value is invented; every number traces to the design artifact (decision-10) or to a
  token the artifact itself names.
- The 30px caption is not drawn or reserved by this work.
- No change to the wire between the app and the pane or server.
- One shared function still defines the padded area for painting, the grid size, and every
  pixel-to-cell and cell-to-pixel conversion - never two independently written insets that could
  drift apart.

## Open questions

### Q1: Does today's single, bare pane (no bar, no caption, no pane surface) get `pane.gap` as well as the content padding, or the content padding alone until panes exist?
- answer: open

The orchestrator, standing in for the owner, has decided this for now as "both" (14px/20px from
the window edge), reasoned under Proposed outcome: it means the content never moves sideways
once panes, the bar and the caption are built. The alternative - the content padding alone
(8px/14px) until panes actually exist, with `pane.gap` added then, at the cost of a 6px
horizontal and vertical shift at that point - is Bruk's to prefer instead. Either way, the
artifact itself settles the two values this composes; only which of them apply to today's
one-pane window is open.
