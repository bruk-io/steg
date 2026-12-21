---
kind: task
step: 3
delivers: [R2, R3, R4]
depends: [01-pane-rectangles, 02-attached-state-map]
size: 5
---
# Task: Attach and draw every pane of the current tab, with the gap

## What to build

Plan step 3. Sized 5 - the first real behavioural change in the plan, and this plan found no clean cut inside it (several interlocking pieces, named below, each needed for the others to mean anything when the pull request is reviewed - see "why this is not split" at the end).

**`crates/app/src/startup.rs`:** the attach sequence resolves the current tab's whole `steg_sdk::Layout` (`tab.show`, not `pane.list`'s first record) and calls `pane.attach` once per leaf, in `Layout::leaves()`'s own order, inserting one `AttachedState` per `PaneId` into task 02's collection.

**`crates/app/src/window.rs`:** `Render::render` draws one `terminal_element::terminal(...)` per entry in the collection, at the rectangle task 01's `pane_rectangles` gives it for the window's current content area, in the same `Layout::leaves()` order. Both existing `grid_size` call sites (`apply_startup_result`'s `declared_size`, `on_resize`'s `computed`) receive that pane's own rectangle, not the window's raw `viewport_size()`.

**Composing with `padding-the-design-draws` (now on `main`, per task 02's own prerequisite):** re-read `crates/app/src/terminal_element.rs`'s canvas paint closure and `size::padded_bounds` as that task left them. Both `window.rs` call sites and the canvas paint closure pass `padded_bounds` that pane's own rectangle and the content padding *alone* (`CONTENT_PADDING_HORIZONTAL`/`VERTICAL`), not `PANE_GAP.resting + content padding` - `PANE_GAP` is already consumed by task 01's rectangle math, and passing it again here would double it for every inner pane. This is the plan's own stated follow-on to that task's design, not a conflicting one.

**Ended panes:** a pane whose program has ended keeps drawing its last screen plus the existing `describe_end(reason)` banner (`AttachedState.ended`), now per entry in the collection - confirmed this needs no new code, since task 02 already carries the field per pane.

## Design artifact

Read directly (decision-10): `project/Tokens.dc.html`, "Rules: surfaces" - "Nothing is separated by a line. Surfaces are told apart by their fill and by the gap between them." `project/App.dc.html:134` - `gap: 6px` on the pane grid's own CSS grid; `:657` - `padding: {{panePad}}` (6px on three sides, 0 where the bar sits). `steg_ui::foundations::PANE_GAP.resting` is this same 6px.

**This pull request carries an image**: a still of two or more side-by-side panes, each attached to a different program, showing the gap as background between them with no drawn line at any edge.

## A known interim state, stated on the pull request, not silently accepted

Each pane's own *declared* grid size is not corrected by this task - a split tab's panes are drawn cropped against their own now-smaller rectangles until task 04 lands (a single, unsplit pane is unaffected). **This task's own pull request must say this plainly, and task 04 must be opened immediately after, with nothing else merged into `crates/app` between the two merges, and the owner's own installed app (`~/Applications/steg.app`) not rebuilt from `main` in that gap.**

## Why this is not split further

Attaching every leaf without drawing it, or drawing rectangles without attaching every leaf, each leaves `main` in a state nobody could review meaningfully - the server-reported tree and what the window shows would disagree about how many panes exist. The composition with `padded_bounds` has to land in the same change as the rectangles themselves, since a rectangle with the wrong content inset is not a provable intermediate state either. The size is accepted as 5, not split further, for this reason - matching the plan's own text.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `startup.rs` attaches every leaf of the current tab's layout, not only the first.
- `Render::render` draws one terminal element per attached pane, at the rectangle `pane_rectangles` (task 01) computes for it.
- Both `grid_size` call sites and the canvas paint closure's own `padded_bounds` call use that pane's own rectangle and content padding alone - confirmed by reading the diff, not assumed.
- The capture-scenario still described above is posted on the pull request.
- The interim-state note above is on the pull request, and task 04 is the very next thing opened.
- `just test -p steg-app -p steg-sdk` passes, posted on the pull request.
