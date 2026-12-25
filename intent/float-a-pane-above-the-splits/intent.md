---
kind: intent
author: Bruk Habtu
---
# Intent: A person can float a pane above a tab's splits, move it, and put it away

## Problem

An agent drafted this. Nobody has described the problem or asked for this in their own words. It rests on a requirement already accepted, doc-15 R11, on the code, and on what Rex does.

R11 (M3): "A pane can float above a tab's splits, be moved and resized, and be minimised and restored." M3 is remote and shared (doc-1, section 6).

Read on `main`, 2026-12-25:

- A tab's layout is a tree of splits and nothing else (doc-15 R95; `Layout` in `crates/sdk/src/layout.rs`). A pane is always one of its leaves.
- So a shell wanted for a moment, or a log to glance at, has to be a split, which takes room from the pane it divides, or a tab of its own, which hides the work beside it. That this is a nuisance in daily use is the drafter's inference. Nobody has reported it.
- doc-15 carries it as an open question: "Floating panes (R11, M3) do not fit a tree of splits. Their shape in the layout is not designed."
- The Design artifact (decision-10) draws no floating or minimised pane. Its twelve pages were searched on 2026-12-25.

Rex, steg's reference product, has this. Its documentation, read on 2026-12-25, lists the actions Float Pane, New Floating Pane and Minimize Floating Window, and its API moves a pane into a floating layer, creates one there, moves, resizes, reorders and minimises a layer, and keeps a minimised layer's programs running.

## Proposed outcome

- A pane in a tab's splits can be floated above them, and its program keeps running.
- A floating pane can be moved and resized.
- A floating pane can be minimised and restored, and its program keeps running while it is minimised.
- A floating pane can be put back into the splits, and its program keeps running. R11 does not ask for this; see Q4.
- Each of the above can be done from the CLI as well as from the window (doc-1, principle 1).

Not in this intent: windows of their own on the Mac, and pane kinds other than terminals.

## Affected users and systems

- A person using steg's window, and the coding agents that drive steg through the CLI.
- The kernel, which holds a tab's layout; the sdk, which describes it; the server; the CLI (`steg`); the app (`steg-app`); and the UI components (`steg-ui`).

## Constraints

- A tab with no floating pane looks and behaves as it does now.
- A program never ends, restarts or loses what it printed because its pane was floated, moved, resized, minimised, restored or put back.
- Anything the window can do with a floating pane, the CLI can do through the same API, and what the CLI does shows in the window (doc-1, principles 1 and 3).
- Two windows showing the same session show the same floating panes, as they show the same layout (R89).
- No visual value is invented. How a floating or minimised pane looks comes from the Design artifact, which has to draw it first.
- The accepted spec documents and decision records keep their requirement numbers. A change to what they say is made openly, not worked around.

## Open questions

The recommendations are the drafter's. Nobody has answered any of these.

### Q1: How does a tab hold a floating pane?

doc-15 says floating panes do not fit a tree of splits, and R95 makes the layout a tree. Recommendation: the tree stays as it is, and a tab holds its floating panes beside it, in front-to-back order, each with a position and size as fractions of the tab. Fractions follow R95, where the server holds proportions and never sizes. Rex does the same.

### Q2: What does it look like, and how is it moved and resized by hand?

The Design artifact says nothing about it. Recommendation: the design draws the floating pane, its handles and the minimised state before the spec sets any look or gesture.

### Q3: Where does a minimised pane go, and how does a person know it is there?

Recommendation: the design decides where. Whatever it draws, a minimised pane is still listed by the CLI, can be restored from the command palette, and still counts towards its tab's status, so a program waiting for a person is not hidden. The selected tab shows no ring today (decision-7 point 2, doc-11 R50), so a pane minimised in the tab on screen would still be hidden. `fill-the-tab-with-one-pane` Q3 asks the same about panes behind a filled one. One answer should serve both, and it needs a change to decision-7.

### Q4: Can a floating pane go back into the splits, and where does it land?

R11 does not say. Recommendation: yes, by splitting the tab's last used pane in the splits, with a way to name the pane and side from the CLI.

### Q5: Can every pane of a tab be floating or minimised?

R94 says a tab has at least one pane, not where it is. Recommendation: a tab always keeps one pane in its splits, so floating the last one is refused. This is stricter than Rex, which only refuses to minimise the last pane in view.

### Q6: Can a new pane start out floating?

R11 says a pane can float, not how it gets there. Rex has New Floating Pane. Recommendation: yes, both floating an existing pane and making a new floating one.

### Q7: What do the rules for panes in splits mean for a floating one?

Zoom (R96), the order of panes and so their positions as targets (R112), the neighbour in a direction (R113) and the smallest size (R100) are all written for the tree. Recommendation: floating panes come after the split ones in order, front last; direction keys do not cross between the two; the size floor applies to both; and zoom stays for split panes only.

### Q8: When is this wanted?

R11 is in M3, and nobody has asked for it sooner. Recommendation: leave it in M3, after the design has drawn it.
