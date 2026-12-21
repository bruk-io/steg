---
kind: task
step: 3
delivers: [R2, R3, R4]
depends: [01-pane-rectangles, 02-attached-state-map]
size: 5
---
# Task: Attach and draw every pane of the current tab, with the gap

Task 01 merged as pull request 193; the function is `crate::layout::pane_rectangles`.

## What to build

Plan step 3. Sized 5 - the first real behavioural change in the plan, and this plan found no clean cut inside it (several interlocking pieces, named below, each needed for the others to mean anything when the pull request is reviewed - see "why this is not split" at the end).

**`crates/app/src/startup.rs`:** the attach sequence resolves the current tab's whole `steg_sdk::Layout` (`tab.show`, not `pane.list`'s first record) and calls `pane.attach` once per leaf, in `Layout::leaves()`'s own order, inserting one `AttachedState` per `PaneId` into task 02's collection.

**`crates/app/src/window.rs`:** `Render::render` draws one `terminal_element::terminal(...)` per entry in the collection, at the rectangle task 01's `pane_rectangles` gives it for the window's current content area, in the same `Layout::leaves()` order. Both existing `grid_size` call sites (`apply_startup_result`'s `declared_size`, `on_resize`'s `computed`) receive that pane's own rectangle, not the window's raw `viewport_size()`.

**Composing with `padding-the-design-draws` (now on `main`, per task 02's own prerequisite):** re-read `crates/app/src/terminal_element.rs`'s canvas paint closure and `size::padded_bounds` as that task left them. Both `window.rs` call sites and the canvas paint closure pass `padded_bounds` that pane's own rectangle and the content padding *alone* (`CONTENT_PADDING_HORIZONTAL`/`VERTICAL`), not `PANE_GAP.resting + content padding` - `PANE_GAP` is already consumed by task 01's rectangle math, and passing it again here would double it for every inner pane. This is the plan's own stated follow-on to that task's design, not a conflicting one.

**Ended panes:** a pane whose program has ended keeps drawing its last screen plus the existing `describe_end(reason)` banner (`AttachedState.ended`), now per entry in the collection - confirmed this needs no new code, since task 02 already carries the field per pane.

**Amended 2026-12-20 - whole pixels at a split boundary, and which ratio rule to keep (see "Amended 2026-12-20" at the end of this file for the evidence behind both).** This task is `pane_rectangles`' first caller, so it is the first to put a fractional rectangle in front of `terminal_element.rs` and GPUI: decide, with evidence, whether a split's fractional boundary leaves a visible seam where two panes' own cell backgrounds meet, and either show, from a capture still of an uneven three-pane split, that text and edges at that seam are as sharp as in the existing single-pane stills (compared by pixel rows, not by eye) or change `pane_rectangles` to round each shared boundary to a whole pixel once, with its own test - whichever it does, it says why on the pull request. Separately, state which rule the kernel uses to size the same layout's panes in cells (cite the file and line) and confirm `layout.rs`'s own `split` already applies a pane's ratio the same way, to the pane's full extent before any gap - not the design mock's own CSS-grid convention of dividing the space left after the gap - or change it and say so.

**Amended 2026-12-20 - the shared `inset`.** If `crates/app/src/size.rs`'s `inset` function (from the padding task, `drawing-defects-seen-on-first-use` task 03) is itself on `main` by the time this task is built, use it in place of whichever of the three places `crates/app/src/layout.rs` currently write a never-go-negative floor by hand (`Edges::into_bounds`, `Edges::inset_all`, `split`'s own clamps) the substitution is actually exact for, and remove that copy; where it is not exact (a floor against a fixed zero is not the same shape as a floor against another edge, or a two-sided clamp), say on the pull request which site and why it was left as its own hand-written arithmetic. If `inset` is not yet on `main`, leave all three as they are; this is not a reason to wait.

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
- The fractional-boundary question (Amended 2026-12-20) is settled with evidence - a three-pane capture still's pixel rows at the seam, compared against the existing single-pane stills, or `pane_rectangles` rounding each shared boundary to a whole pixel with its own test - and the choice, and why, is stated on the pull request.
- The pull request names which ratio rule the kernel uses to size this layout's panes in cells (file and line) and confirms `layout.rs`'s own `split` applies a pane's ratio to the pane's full extent the same way, before any gap - or says why it was changed to do otherwise.
- If `size::inset` is on `main` when this task is built, `crates/app/src/layout.rs`'s hand-written floor/clamp copies call it in place of whichever of the three the substitution is exact for, with no behaviour change, and the pull request says which site, if any, was left as its own arithmetic and why; if `inset` is not yet on `main`, all three copies are left as they are. Either way, which is true is stated on the pull request.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app` and `steg-sdk`), posted on the pull request.

## Amended 2026-12-20

Two findings from the review of task 01's pull request (193, merged;
`https://github.com/bruk-io/steg/pull/193#issuecomment-7898184481`), decided by the
orchestrator, standing in for the owner, before this task is built - there is no code against
it yet.

**Fractional origins and whole pixels.** The review confirmed the merged `pane_rectangles`
(`crates/app/src/layout.rs`) adds no snapping of its own: `fraction(ratio)` (`:108-110`) and
`split`'s own `boundary = edges.left + (edges.right - edges.left) * fraction(ratio)`
(`:120`, and the vertical case's own equivalent at `:132`) keep the exact fraction, by the
module's own doc comment's own account (`:30-37`, the quote itself at `:35-36`) - "the two
rules agree wherever the floor would not have rounded anything away, and differ only by less
than one pixel otherwise". For an uneven ratio, or an extent that does not divide evenly, a
pane's own origin and size can be fractional.

What this task found reading the existing code, rather than assuming either way:

- `terminal_element.rs`'s own `cell_origin` (`:368-379`) does no rounding of its own either -
  `origin.x + cell_width * column`. Its "convention of whole-pixel placement", the phrase
  `cursor_piece_bounds`'s own doc comment (`:554-559`) cites, holds only because every caller
  today hands it an already-whole-pixel `origin`, `cell_width` and `line_height` - never
  enforced by `cell_origin` itself. This task is the first to hand it an origin that might not
  be.
- GPUI (pinned rev `d01b134cddf5e4f71964deb2d6f81cdb38fcf1e7`, read from
  `~/.cargo/git/checkouts/zed-a70e2ad075855582/d01b134/crates/gpui/src/window.rs`/`util.rs`,
  the exact commit the workspace's own `Cargo.toml` pins) snaps every quad to the nearest
  device pixel on its own: `Window::paint_quad` (starts `:4934`) calls `self.snap_bounds(quad.
  bounds)` at `:4938`, defined at `:3524-3535`, which rounds `left`/`top`/`right`/`bottom`
  *independently*, each through `round_to_device_pixel` (`round_half_toward_zero(logical *
  scale_factor)`, `util.rs:140-142`) at `Window::scale_factor()` (physical pixels per logical
  pixel - 2.0 on a Retina display). Glyphs are not snapped to a whole device pixel, but are not
  blurred either: `Window::paint_glyph` (`:5071-5147`) scales the origin by `scale_factor()`
  at `:5083` and quantizes it to a subpixel grid at `:5085-5095` - `SUBPIXEL_VARIANTS_X = 4`
  horizontally, `SUBPIXEL_VARIANTS_Y = 1` vertically (`text_system.rs:50,53`) - caching one
  pre-rasterized glyph bitmap per quantized variant, so a lone glyph at a fractional origin
  reads as crisp as one at a whole pixel, only offset by up to a quarter of a device pixel
  horizontally.
- So neither a lone quad nor a lone glyph blurs from a fractional origin - GPUI already
  snaps/quantizes each one on its own. The risk a capture still would actually catch is a
  **seam between two panes**, not blur within one: `split`'s own two branches (`:116-144`)
  compute each side of a boundary independently - `boundary - half_gap` for one child,
  `boundary + half_gap` for the other - and GPUI's own per-quad snapping (above) is then
  applied separately to each pane's own quads. Two expressions of a value that are
  mathematically `gap` apart are not guaranteed to round to device pixels that are still
  exactly `gap` apart - single-pane work never exercised this, because it never had two
  independently-rounded edges meant to touch.

This task must settle it with evidence: a capture still of an uneven three-pane split,
comparing pixel rows at the seam between two panes (not by eye, and not only a single pane's
own text sharpness) against the existing single-pane stills, or changing `pane_rectangles` to
round each shared boundary to a whole pixel once (so neighbours still tile exactly, with one
gap between them and nothing overlapping), with its own test. Whichever this task does, it
says why on the pull request - both readings above are offered as what was found, not as the
answer.

**Which ratio rule.** The review's second nit: `split` applies a pane's ratio to its parent's
full extent and then takes half the gap from each side (`:116-144`, above), where the design
mock's own CSS grid (`project/App.dc.html:134`, `gap: 6px` on `grid-template-columns`/`-rows`)
divides the space left *after* the gap among its `fr` units - the two agree at an even split
and differ by up to half a gap at an extreme ratio.

The kernel's own rule, for the same layout, sizes panes in cells by calling
`Layout::leaf_sizes` (`crates/sdk/src/layout.rs`) from `crates/kernel/src/tree.rs:449`
(`tab_ref.layout().leaf_sizes(size)`, inside `size_changed`); `leaf_sizes` divides by
`split_size`/`split_extent` (`crates/sdk/src/layout.rs:469-495`), which applies the ratio to
the parent's full extent with no gap subtracted at all - cell grids have no gap of their own.
`layout.rs`'s own pixel rule already agrees with this - full extent first, gap only after -
not with the CSS mock's after-the-gap convention. Since the kernel's own cell count is what the
pane's program is actually told it has (`tab.show`/a resize), the pixel rule that keeps a
pane's drawn share consistent with that grid is the one already merged, not the mock's: this
task states this on the pull request, citing `crates/kernel/src/tree.rs:449` and
`crates/sdk/src/layout.rs:469-495`, rather than changing `split` to match the mock instead.

**The shared `inset`.** `crates/app/src/layout.rs` on `main` today writes the same
never-go-negative floor three times by hand, in three not-quite-identical shapes:
`Edges::into_bounds`'s own `.max(0.0)` on a computed width and height, against a fixed zero
(`:81-88`, the floor itself at `:82-83`); `Edges::inset_all`'s own `.max(left)`/`.max(top)`,
each floored against the *other* edge rather than zero (`:95-104`, the floor itself at
`:101-102`); and `split`'s own two-sided `.clamp(edges.left, edges.right)`/`.clamp(edges.top,
edges.bottom)` on each child's new edge (`:116-144`). The merged module's own doc comment
(`:39-43`) already calls this "the same shape" as `crates/app/src/size.rs`'s `inset`,
"reproduced, never called" - not identical arithmetic, a reproduction of the idea.
`inset(dimension, padding) -> (dimension - 2.0 * padding).max(0.0)` is not yet on `main` - it
exists only on
`task/drawing-defects-seen-on-first-use/03-app-fixed-padding-through-one-shared-function`
(`crates/app/src/size.rs:52-54`) - the same padding task named above, in "Composing with
`padding-the-design-draws`". If that task has landed on `main` by the time this one is built,
this task uses `inset` in place of whichever of the three the substitution is actually exact
for, and says on the pull request which site, if any, was left as its own hand-written
arithmetic and why; if `inset` has not landed, all three copies are left as they are - this is
not a reason for this task to wait on that one.

This amendment adds three "Done when" lines, each stating how task 03 decides and proves one
of the three things above; it takes nothing away from, and changes the wording of nothing
already in, the plan's own step 3.
