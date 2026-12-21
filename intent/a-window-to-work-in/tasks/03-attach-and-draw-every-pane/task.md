---
kind: task
step: 3
delivers: [R2, R3, R4]
depends: [01-pane-rectangles, 02-attached-state-map]
size: 5
---
# Task: Attach and draw every pane of the current tab, with the gap

Task 01 merged as pull request 193; the function is `crate::layout::pane_rectangles`.

**Added 2026-12-21.** Split out of this task's own drafted amendment: `25-end-every-attached-pane` (depends on task 02 only) carries the teardown/lifecycle fix this task's review would otherwise have needed (every attached pane's client and writer stopped, not only one) - the owner's standing rule that two changes are two tasks. **This task must not start until task 25 is `done`** (its `task.md` merged and its own pull request merged, per `asdlc task list`'s own reading of the repository) - `asdlc` has no way to record a dependency on an already-cut task's own frontmatter (`depends` is set only at `task new` time), so this is stated here, in prose, rather than in this file's frontmatter, which this amendment does not touch.

## What to build

Plan step 3. Sized 5 - the first real behavioural change in the plan, and this plan found no clean cut inside it (several interlocking pieces, named below, each needed for the others to mean anything when the pull request is reviewed - see "why this is not split" at the end).

**`crates/app/src/startup.rs`:** the attach sequence resolves the current tab's whole `steg_sdk::Layout` (`tab.show`, not `pane.list`'s first record) and calls `pane.attach` once per leaf, in `Layout::leaves()`'s own order, inserting one `AttachedState` per `PaneId` into task 02's collection.

**`crates/app/src/window.rs`:** `Render::render` draws one `terminal_element::terminal(...)` per entry in the collection, at the rectangle task 01's `pane_rectangles` gives it for the window's current content area, in the same `Layout::leaves()` order. Both existing `grid_size` call sites (`apply_startup_result`'s `declared_size`, `on_resize`'s `computed`) receive that pane's own rectangle, not the window's raw `viewport_size()`.

**Composing with `padding-the-design-draws` (now on `main`, per task 02's own prerequisite):** re-read `crates/app/src/terminal_element.rs`'s canvas paint closure and `size::padded_bounds` as that task left them. Both `window.rs` call sites and the canvas paint closure pass `padded_bounds` that pane's own rectangle and the content padding *alone* (`CONTENT_PADDING_HORIZONTAL`/`VERTICAL`), not `PANE_GAP.resting + content padding` - `PANE_GAP` is already consumed by task 01's rectangle math, and passing it again here would double it for every inner pane. This is the plan's own stated follow-on to that task's design, not a conflicting one.

**Ended panes:** a pane whose program has ended keeps drawing its last screen plus the existing `describe_end(reason)` banner (`AttachedState.ended`), now per entry in the collection - confirmed this needs no new code, since task 02 already carries the field per pane.

**`crates/app/examples/capture_scenario/sampler.rs`, `wait.rs` and `scenario.rs`:** these read the window's own per-pane state directly - `sampler.rs`'s `model_seq`/`wait_for_model_seq` and `wait.rs` call `AppWindow::last_applied_seq`/`scrollback_request_in_flight`; `scenario.rs`'s own mouse-step resolution and `sampler.rs` call `AppWindow::pixel_for_cell` - so they are files this task changes too, not only `startup.rs`/`window.rs`/`terminal_element.rs` above (see "Amended 2026-12-21 - every call site," below, for what each becomes).

**Amended 2026-12-20 - whole pixels at a split boundary, and which ratio rule to keep (see "Amended 2026-12-20" at the end of this file for the evidence behind both).** This task is `pane_rectangles`' first caller, so it is the first to put a fractional rectangle in front of `terminal_element.rs` and GPUI: decide, with evidence, whether a split's fractional boundary leaves a visible seam where two panes' own cell backgrounds meet, and either show, from a capture still of an uneven three-pane split, that text and edges at that seam are as sharp as in the existing single-pane stills (compared by pixel rows, not by eye) or change `pane_rectangles` to round each shared boundary to a whole pixel once, with its own test - whichever it does, it says why on the pull request. Separately, state which rule the kernel uses to size the same layout's panes in cells (cite the file and line) and confirm `layout.rs`'s own `split` already applies a pane's ratio the same way, to the pane's full extent before any gap - not the design mock's own CSS-grid convention of dividing the space left after the gap - or change it and say so.

**Amended 2026-12-20 - the shared `inset`.** If `crates/app/src/size.rs`'s `inset` function (from the padding task, `drawing-defects-seen-on-first-use` task 03) is itself on `main` by the time this task is built, use it in place of whichever of the three places `crates/app/src/layout.rs` currently write a never-go-negative floor by hand (`Edges::into_bounds`, `Edges::inset_all`, `split`'s own clamps) the substitution is actually exact for, and remove that copy; where it is not exact (a floor against a fixed zero is not the same shape as a floor against another edge, or a two-sided clamp), say on the pull request which site and why it was left as its own hand-written arithmetic. If `inset` is not yet on `main`, leave all three as they are; this is not a reason to wait.

**Amended 2026-12-21 - every call site of "the one entry" gets a real answer, not an arbitrary one.** Task 02's pull request (206, merged) added `Phase::attached`/`attached_mut` and the two generic functions they call, `the_one_entry`/`the_one_entry_mut` (`window.rs`), each reaching a `HashMap`'s one entry with no key at all. This task is the first to put more than one entry in that map, so every caller of those four names must be decided, not left to find whichever entry `HashMap::values().next()` happens to return once there are several - see "Amended 2026-12-21 - every call site" at the end of this file for the full list, verified against pull request 206's own diff, and what each becomes. In outline: the three `handle_client_event` arms (`Update`/`Ended`/`Page`) look up the specific pane id the event's own stream is for - each pane's own `receive_task` (built once per attachment, inside whatever replaces today's single-attachment body of `apply_startup_result`) already knows which `PaneId` it is for and carries it into `handle_client_event(pane_id, event, cx)`, a `window.rs`-only change, since `ClientEvent` itself needs no pane id (each pane already has its own channel). `on_resize` and the force-release check inside `Render::render` (a second call site the review's own list did not name - see the end section) iterate every entry, resizing or releasing each; `teardown` is the same shape, but is task 25's own fix, landing before this task is built (see "Added 2026-12-21," above) - by the time this task is built, `teardown` already iterates every entry, and this task makes no further change there. `last_applied_seq`, `scrollback_request_in_flight` (read by the capture tool's own `wait.rs`/`sampler.rs`) and `pixel_for_cell` (read by `scenario.rs`/`sampler.rs`) are capture-tooling accessors, not window behaviour: the first two become an aggregate over every attached pane (every pane's model has caught up, not an arbitrary one's), and `pixel_for_cell` gains an explicit `pane_id: steg_sdk::PaneId` parameter, so a scenario step says which pane's cell it means - both changes reach into `crates/app/examples/capture_scenario/`, which this task's own file list did not previously name. Every other call site - `send_bytes`, both `on_key_down` sites, the paste path, `on_scroll`, `on_mouse_down`/`up`/`move`, the IME commit handler, and `bounds_for_range` - is keyboard, mouse or IME routing with no real "which pane" concept to call yet (`current_pane_for_display`, the hit-test, and real key routing are tasks 05-08's own job, not this one's): these keep a single-pane accessor, renamed to say what it actually reads - the tab's plain `current_pane` field, from the same `TabTree` this task's own attach sequence already fetches via `tab.show`, not kept live after attach (no reconciliation exists before task 11) - and the limitation this leaves is stated in "A known interim state" below, not silently accepted. `the_one_entry`/`the_one_entry_mut` and the blanket `Phase::attached`/`attached_mut` are removed once every call site above is resolved to one of these three shapes.

**Amended 2026-12-21 - painting order comes from the layout, never the map.** `Render::render`'s own rewrite (this task's "What to build," above) already draws one terminal element per map entry in `Layout::leaves()`'s own order, reached by looking each leaf id up in the map - this amendment adds the test that proves it stays that way: see "Amended 2026-12-21 - painting order" at the end.

**Amended 2026-12-21 - a typed `PaneId`, carried from the layout, replaces string parsing.** Task 02's pull request added `pane_id_from_target` (`window.rs`), which re-derives a `PaneId` by splitting the formatted `pane_target` string `startup.rs` already built from a typed id it once had and threw away - its own review named this a style nit, safe only because there was exactly one pane and one target string to parse. This task already rewrites `startup.rs`'s attach sequence to loop over `Layout::leaves()`, which hands back `Vec<steg_sdk::PaneId>` (`crates/sdk/src/layout.rs:190-199`) - already typed, never a string. `startup::Attached` (`crates/app/src/startup.rs:94-119`) gains a `pub pane_id: steg_sdk::PaneId` field, set directly from the leaf this attachment is for; `window.rs` reads `attached.pane_id` and `pane_id_from_target` and its own test module are removed. See "Amended 2026-12-21 - the pane id" at the end for the exact fields read today (`resolve_pane` returns `(String, String)`, never a typed id at all, confirmed by reading it directly).

## Design artifact

Read directly (decision-10): `project/Tokens.dc.html`, "Rules: surfaces" - "Nothing is separated by a line. Surfaces are told apart by their fill and by the gap between them." `project/App.dc.html:134` - `gap: 6px` on the pane grid's own CSS grid; `:657` - `padding: {{panePad}}` (6px on three sides, 0 where the bar sits). `steg_ui::foundations::PANE_GAP.resting` is this same 6px.

**This pull request carries an image**: a still of two or more side-by-side panes, each attached to a different program, showing the gap as background between them with no drawn line at any edge.

## A known interim state, stated on the pull request, not silently accepted

Each pane's own *declared* grid size is not corrected by this task - a split tab's panes are drawn cropped against their own now-smaller rectangles until task 04 lands (a single, unsplit pane is unaffected). **This task's own pull request must say this plainly, and task 04 must be opened immediately after, with nothing else merged into `crates/app` between the two merges, and the owner's own installed app (`~/Applications/steg.app`) not rebuilt from `main` in that gap.**

**Added 2026-12-21.** Keyboard, mouse and IME input reach only the pane that was the tab's `current_pane` at the moment this attachment started, not whichever pane is actually focused or under the pointer - real focus (task 05), click-to-focus (task 06), wheel-follows-pointer (task 07) and race-free key routing (task 08) are what build the concept this task has no way to build yet. This value is also never updated after attach: a split, a close, or a `pane.focus` made after startup (from the CLI or elsewhere) does not move where this window's own input goes until the event-subscription/reconciliation tasks (10-11) land. Every attached pane still draws, including its live output; only input is confined to the one pane. This is a real, stated limitation of this task's own interim state, on the same footing as the grid-sizing one above - not something to work around early by inventing this task's own version of focus.

## Why this is not split further

Attaching every leaf without drawing it, or drawing rectangles without attaching every leaf, each leaves `main` in a state nobody could review meaningfully - the server-reported tree and what the window shows would disagree about how many panes exist. The composition with `padded_bounds` has to land in the same change as the rectangles themselves, since a rectangle with the wrong content inset is not a provable intermediate state either. The size is accepted as 5, not split further, for this reason - matching the plan's own text.

**Re-stated 2026-12-21, after splitting out task 25.** 5 is still honest, not raised and not lowered. What left with task 25 (the teardown/lifecycle fix, its extraction into a plain function, and its own window-less test and negative control) was real, separable work - which is exactly why it could be cut out whole, owing nothing to this task's own attach/draw mechanism. What stayed and grew with this amendment - deciding and renaming every other call site of `the_one_entry`, carrying a typed `PaneId` from the layout instead of parsing one back out of a string, and the deterministic paint-order test - is smaller, more mechanical work than teardown's own extraction and real-socket test, layered onto a task already sized 5 for the reasons above (which have not changed: attaching, drawing and the padding composition still cannot be split from each other). The net is a wash, not a reason to re-cut: this task is not split further, and 5 still fits.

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
- Every call site named in "Amended 2026-12-21 - every call site" (end of this file) is resolved to a lookup by a specific pane id, an all-panes iteration, or the renamed, single-pane `current_pane` accessor - confirmed by reading the diff, not assumed - and `the_one_entry`/`the_one_entry_mut` and the blanket `Phase::attached`/`attached_mut` are removed once nothing calls them unresolved.
- The input-routing limitation (the new "Added 2026-12-21" paragraph in "A known interim state," above) is stated on the pull request in the same terms.
- Task 25 is `done` before this task starts - confirmed (`asdlc task list a-window-to-work-in`), named on this pull request.
- Task 26 ("Amended 2026-12-21 - withdrawn," below) is `done` before this task starts - confirmed the same way, named on this pull request.
- `startup.rs`'s attach sequence calls `pane.attach` once per leaf over the one connection task 26 already made safe to share, and registers each pane - inserting into task 26's own `streams: HashMap<u32, steg_sdk::PaneId>` and task 02's `panes` map - as that leaf's own attach reply arrives, not through a second `Client`/receive task per pane.
- The open design point below (start-up's ended-pane fallback, generalised to several panes) is settled and its answer stated on the pull request before this task's own code is written, not discovered partway through building it.
- A test builds the attached-pane map in an order different from `Layout::leaves()`'s own order for that layout, and asserts painted rectangles follow the layout's order, not the map's insertion or iteration order - with a deterministic negative control (see "Amended 2026-12-21 - painting order," end of this file), not one that depends on `HashMap`'s own hash seed for that run.
- `startup::Attached` carries a typed `steg_sdk::PaneId`, read directly off `Layout::leaves()`; `window.rs`'s `pane_id_from_target` function and its own test module are removed, and nothing in `crates/app` parses a `PaneId` back out of a formatted target string.
- `crates/app/examples/capture_scenario/sampler.rs`'s and `wait.rs`'s own use of `last_applied_seq`/`scrollback_request_in_flight`, and `scenario.rs`'s/`sampler.rs`'s own use of `pixel_for_cell`, are updated for a map of several panes (an all-panes aggregate for the first two, an explicit `pane_id` parameter for the third).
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

## Amended 2026-12-21

Findings from the review of task 02's pull request (206, merged;
`https://github.com/bruk-io/steg/pull/206#issuecomment-7902812570`), decided by the
orchestrator, standing in for the owner, before this task is built - there is no code against
it yet beyond what task 02 already merged, and beyond task 25 (split out below).

**Every call site.** The review's own nit 1 lists the call sites of `Phase::attached`/
`attached_mut` (both defined `window.rs:40-53`, each calling `the_one_entry`/`the_one_entry_mut`,
`window.rs:63-69`) as: `handle_client_event` (`Update`/`Ended`/`Page`), `last_applied_seq`,
`scrollback_request_in_flight`, `pixel_for_cell`, `teardown`, `on_resize`, `send_bytes`, both
`on_key_down` sites, the paste path, `on_scroll`, `on_mouse_down`/`up`/`move`, the IME commit
handler, `bounds_for_range`, and `Render::render`'s own direct `the_one_entry(map)` call. Checked
against pull request 206's own diff directly, call by call, this list is short by one: the same
diff adds a second, separate call inside `Render::render`, the force-release check immediately
before the match (`if let Some(state) = self.phase.attached_mut() && !window.is_window_active()
&& let Some(bytes) = force_release_bytes(&mut state.pointer_capture)`), which the review's own
list does not name. Both of `Render::render`'s call sites are counted below.

What each becomes, decided here:

- **By the specific pane id the event is for:** `handle_client_event`'s three arms. Read
  directly, not assumed: `apply_startup_result` (`window.rs:184-299`-ish, pre-task-02 line
  numbers, since task 03 rewrites this body) builds one `(events, receiver)` channel pair and one
  `receive_task` *per attachment*, and hands `event` to `handle_client_event(event, cx)` with no
  pane id, because there is only one attachment to build this way today. Once `startup.rs`
  attaches every leaf (this task's own "What to build"), this per-attachment setup runs once per
  pane - each pane's own `receive_task` closure already knows, at the point it is built, which
  `PaneId` it is for (the same id the per-pane attach loop just resolved), so it is captured into
  the closure and passed as `handle_client_event(pane_id, event, cx)`, which looks the pane up
  with `map.get_mut(&pane_id)`. `ClientEvent` itself (`client.rs:25-54`) needs no pane id added -
  each pane already has its own channel, so this is a `window.rs`-only change, not a `client.rs`
  one.
- **All panes, iterated:** `on_resize` (already named in the review), and `Render::render`'s
  force-release check (above, missing from the review's own list) - a pane's own pointer capture
  is reachable only through whichever pane currently receives mouse input (the "by the tab's
  current pane" case below), but the force-release check itself costs nothing to run for every
  entry, and doing so for every entry now is simpler to reason about than coupling its correctness
  to that same, separately-changing routing decision. `teardown` is the same shape, but is cut out
  as its own task below, not fixed here.
- **By an explicit pane id, or an all-panes aggregate - the capture tool's own accessors, not the
  window's:** `last_applied_seq` and `scrollback_request_in_flight` are read by
  `crates/app/examples/capture_scenario/sampler.rs` (`model_seq`, `wait_for_model_seq`'s own
  doc) and `wait.rs` to know the window's own model has caught up with the server before a frame
  is sampled - a scenario-wide question, not one pane's. With several panes, waiting on an
  arbitrary one (today's `the_one_entry`) can sample a frame before a different pane's own update
  has actually applied. Becomes an aggregate across every attached pane (the minimum
  `last_applied_seq`, and "any pane still has a page request in flight" for
  `scrollback_request_in_flight`) - the exact shape is this task's own call, stated on the pull
  request. `pixel_for_cell` is read by `scenario.rs`'s own mouse-step resolution and `sampler.rs`
  (`AppWindow::pixel_for_cell`'s own doc, read directly) to turn a scenario's grid cell into a
  pixel to click - gains an explicit `pane_id: steg_sdk::PaneId` parameter, so a scenario step
  naming a cell also names which pane's grid it is in. Both changes reach into
  `crates/app/examples/capture_scenario/`, which neither this task's "What to build" nor the
  plan's own step 3 names as a file this task touches - it is, now, because these two accessors'
  own callers live there.
- **The tab's own `current_pane`, renamed to say so, not an arbitrary entry:** `send_bytes`, the
  cursor-fade `show_whole` half of `on_key_down`, the key-bytes half of `on_key_down`, the paste
  path, `on_scroll`, `on_mouse_down`, `on_mouse_up`, `on_mouse_move`, the IME commit handler
  (`EntityInputHandler::replace_text_in_range`'s own commit branch), and `bounds_for_range`. None
  of these can be given a real answer by this task: "the focused pane" (`current_pane_for_display`)
  is task 05's own addition, the click/wheel hit-test is task 06/07's, and key routing with no race
  is task 08's. What this task can do honestly is stop pretending `the_one_entry` answers a
  question it was never asked to - these call sites are rewritten against a renamed accessor
  (for example `Phase::current_pane`/`current_pane_mut`) backed by the `TabTree.current_pane`
  field this task's own attach sequence already reads via `tab.show` to resolve which leaves to
  attach (doc-14's own tree shape: `tab current_pane`). This is deliberately the same raw field
  task 05's own `current_pane_for_display` reads as its "provisional, straight-from-the-tree form"
  (plan.md's own words for that step) - not a second, competing notion of "current" invented here
  for this task to then have to reconcile away later.
- **Removed:** `the_one_entry`/`the_one_entry_mut` and the blanket `Phase::attached`/
  `attached_mut`, once every call site above reaches the map through one of the three shapes
  instead.

**Teardown and every path that drops attached state - moved out, split as its own task.** The
review's own nit 1 also named `teardown` by name, against the same `AttachedState`
(`window.rs:41-80`) and `Client`/`Writer` (`client.rs:74-176`) this task would otherwise have
read directly to fix it. Decided by the orchestrator, standing in for the owner (2026-12-21): the
owner's standing rule is that two changes are two tasks, and this one - the ending logic itself,
and its own window-less test and negative control - needs nothing from this task's own
attach-every-leaf/draw-every-pane work and changes no behaviour today (the map still holds one
entry until this task's own `startup.rs` change lands). It is cut as
`25-end-every-attached-pane` (depends on task 02 only, delivers no requirement, sized 2), to be
built and merged *before* this task - see "Added 2026-12-21" at the top of this file for why this
task must not start until it is `done`. That task's own `task.md` carries the full finding, the
fix, and the proof; this file no longer restates it.

**Painting order comes from the layout, never the map.** Not reachable in task 02's own diff (it
never iterates the map at all - only `.values().next()`/`.values_mut().next()`, confirmed by the
same grep the review ran), but this task is the first to iterate more than one entry for drawing,
and `Render::render`'s own rewrite (this task's "What to build") already draws per
`Layout::leaves()` leaf, looking each one up in the map, rather than iterating the map directly -
this is the thing to prove, not change.

Proof: build the map by inserting the same three panes' own `AttachedState`s in an order different
from a three-pane layout's own `Layout::leaves()` order, and assert the rectangles `Render::
render` would paint, and the order `terminal_element::terminal` is called in, follow `leaves()`'s
order. Made deterministic, not a 1-in-6 chance of coincidentally matching `HashMap`'s own
per-process hash seed: choose a layout whose `leaves()` order is not pane-id-ascending (for
example `leaves() == [pane(3), pane(1), pane(2)]`), and the negative control sorts the three
entries by `PaneId` instead of using `leaves()`'s own order - which must then paint pane 1 first,
not pane 3, deterministically wrong, regardless of how the real `HashMap` the production map uses
happens to be seeded that run.

**The pane id, typed from the start.** `startup::resolve_pane` (`crates/app/src/startup.rs:421-`
onward) returns `(String, String)` - read directly: the pane id comes back as
`pane.get("id").and_then(Value::as_str)`, a plain string, never parsed into a `steg_sdk::PaneId`
anywhere in `startup.rs` today. `attach_over` folds it into `attach_target = format!("{tab_
target}/{pane_id}")` (a string) and `Attached` (`:94-119`) carries only that string, as
`pane_target` - no typed id exists on it at all. `window.rs`'s `pane_id_from_target` (task 02's
own addition) re-derives one by splitting that same string back apart - the review's own nit 2,
confirmed exactly: "today's approach is safe... documented, so this is a style nit," safe only
because there was one pane and one string. This task already changes `startup.rs`'s attach
sequence to loop over `Layout::leaves()` (`crates/sdk/src/layout.rs:190-199`), which returns
`Vec<steg_sdk::PaneId>` - typed from the function's own signature, no parsing involved at any
point. `Attached` gains `pub pane_id: steg_sdk::PaneId`, set directly from the leaf each loop
iteration is attaching, never reconstructed afterward; `window.rs` reads `attached.pane_id`
straight off it, and `pane_id_from_target` and `pane_id_from_target_tests` are deleted along
with every caller of them.

This amendment adds the "Done when" lines above stating how each of these four findings is
resolved and proven; it takes nothing away from, and changes the wording of nothing already
in, the plan's own step 3 or the 2026-12-20 amendment.

## Amended 2026-12-21 - withdrawn: one `Client` per pane, and a new task this one now depends on

Later than the two amendments above, on this task's own builder stopping before writing any
code - correctly, on a contradiction between this task's own text and the code (`client.rs`,
`crates/sdk/src/wire/connection.rs`, decision-5, `spec.md` R4, each re-read directly, not taken
on the builder's word). This task's own draft pull request (220) carries no code yet; resuming it,
rather than opening a new one, is still correct.

**Withdrawn.** The "Amended 2026-12-21 - every call site" section above says: "`ClientEvent`
itself (`client.rs:25-54`) needs no pane id added - each pane already has its own channel, so
this is a `window.rs`-only change, not a `client.rs` one." This assumed one `Client` and one
receive task per pane. Checked directly: `Client::start` takes one `UnixStream` and spawns one
thread blocking on that one stream's own `read()`; `startup.rs`/`window.rs` each `try_clone()`
the *one* connected socket for their own shutdown/write handles - the window holds one connection
per server (decision-5 points 2-3), not one per pane. Several `Client`s, each reading a clone of
the same socket from its own thread, would each receive whatever bytes the kernel's next `read()`
happens to hand that particular thread, with no regard for frame boundaries - this is not a
`window.rs`-only change, and `ClientEvent` does need a pane id (in the form of the stream id the
sdk already tags every frame with) added in `client.rs`, precisely because there is only ever one
channel, shared by every pane. The withdrawn sentence's premise - "each pane already has its own
channel" - is false the moment this task attaches a second pane; it was never checked against
`Client::start`'s own signature before being written. Cut as its own task, before this one, for
the owner's own standing reason (two changes are two tasks): `26-one-connection-many-panes`
(depends on task 25; delivers no requirement; `asdlc` has no way to record a dependency on an
already-cut task's own frontmatter, `depends` being set only at `task new` time, the same gap
task 25's own "Added 2026-12-21" note already states for itself - so this is stated here, in
prose, exactly as that one is). **This task must not start until task 26 is `done`** (confirmed
by `asdlc task list a-window-to-work-in`, named on this pull request).

**What this task does on top of task 26, once it is done.** Task 26 builds, against today's one
pane, with no behaviour change: one `Client`, one `Writer` and one receive task per connection,
shared by whatever panes are attached through it; `ClientEvent::Update`/`Ended`/`Page` each
carrying the stream they are for; a `streams: HashMap<u32, steg_sdk::PaneId>` on the window's own
`Attachment`, resolved by `handle_client_event` before reaching a pane's own state; and `Writer`'s
`send_input`/`declare_size`/`page` each taking their own stream (and, for the latter two, a
target) per call, so one writer thread safely serves several panes. This task's own job is
everything task 26 does not build: the attach *loop* itself. `startup.rs`'s attach sequence
resolves the current tab's whole `Layout` and calls `pane.attach` once per leaf, in
`Layout::leaves()`'s own order, over the one connection - opening that leaf's own stream
(`Connection::open_stream`) and inserting its `(stream, PaneId)` pair into task 26's `streams`
map, and its own `AttachedState` into task 02's `panes` map, as that leaf's own attach reply
arrives, one at a time, the same "queue the attach result first, register the attachment's queue
second" ordering `decision-2`'s addendum already states for the server's own side of this. The one
`Client`/receive task/`Writer` are started once, after every leaf has attached, not once per leaf -
task 26's own shape, not a new one invented here. Everything else this task's own "What to build"
above already says - the rectangle-per-pane drawing, the padding composition, the fractional-
boundary and ratio-rule findings, the typed `PaneId`, the painting-order proof, every other call
site's own resolution - is unchanged by this withdrawal and still this task's own job.

**An open design point for this task's own builder to settle and report before building, not
decided here.** Noted by this task's own builder before stopping: `startup.rs`'s `resolve_pane`
(`:421-472`) resolves *the whole tab's* fate from *one* pane's own `program_status` - if the tab's
first pane (`pane.list`'s own first record) is not `running`, the entire tab is abandoned and a
fresh one made in its place (`:444-472`), on the premise that a tab with no live program left in
it has nothing worth attaching to. Once this task attaches every leaf of the tab, not only the
first, that premise needs a considered answer, not an unexamined carry-over: a tab can have
several panes, some ended and some still running, and "the first one happened to end" is no
longer a sound proxy for "nothing in this tab is live." Before writing any code, this task's own
builder settles and states on the pull request: what "the tab's program has ended" should mean
once a tab can hold several panes (every leaf ended, at least one still running treated as "the
tab is fine," or some other rule), and whether the fresh-tab fallback now needs to run once per
tab after checking every leaf, or needs no change for a reason checked directly against the code
as it stands when this task is built (findings and reasoning worth carrying, not assumed,
whichever it turns out to be).

This amendment takes nothing away from, and changes the wording of nothing already in, the
plan's own step 3 or either amendment above, beyond the one withdrawn sentence named here.

## Amended 2026-12-21 - third part: the set-up mechanism moves to its own task

From the review of this task's own draft pull request (220,
`https://github.com/bruk-io/steg/pull/220#issuecomment-7929557902`), decided by the orchestrator,
standing in for the owner.

**The capture tool's `[[setup]]` mechanism is not part of this task.** The review's own finding 3:
this task's text licenses only three narrow capture-tool accessor changes
(`last_applied_seq`/`scrollback_request_in_flight` becoming an all-panes aggregate, and
`pixel_for_cell` gaining an explicit `pane_id` parameter) - never a new scenario-file mechanism -
and the one the draft pull request built besides those three (a `[[setup]]` table naming calls
made before the timeline starts, generalising the driver's own one-time setup calls) has no test
of its own. The owner's standing rule, the same one that already split out tasks 25 and 26 from
this exact task, applies again: a new capability of a shared tool is its own task, with tests of
its own. It is cut as `27-capture-scenario-setup-calls` (depends on nothing but `main`; delivers
no requirement - `R2`'s own "Checked by" text assumed this mechanism already existed, found false
by this task's own builder, which is why it is cut now rather than assumed). **It merges first.
Unlike tasks 25 and 26, this does not hold up starting this task: task 03 already has a full diff
on its own draft pull request (220); the work this amendment asks for is to merge `origin/main`
once task 27 lands on it, not to hold off beginning.**

**What this task keeps.** Once task 27 has merged, this task merges `origin/main` at that commit
and carries forward only the one thing that mechanism exists for here: the scenario fixture
`split-three-panes.toml`, rewritten if needed to use task 27's own `[[setup]]` mechanism exactly
as task 27 left it, to build its nested, three-pane layout. This task's own diff drops whatever
parser, call loop and failure-reporting code its draft (pull request 220) built for this -
superseded by task 27's own, tested version - and keeps everything else: the rectangle math, the
per-pane attach loop, the painting-order and typed-`PaneId` work, and every other finding already
in this file.

**The "existing scenarios unaffected" proof is redone with decoded colour pixels, not an
alpha-only check.** The review's own finding 2: this task's own posted comparison
(`PIL.ImageChops.difference(a, b).getbbox() is None` on a decoded RGBA image) only ever compared
the alpha channel, uniformly 255 in every one of these stills, making the check vacuous; a real
`Image.convert("RGBA").tobytes()` equality check (or an exact SHA-256 match of the PNG files,
falling back to decoded pixels when that does not hold) is what this task's own "Done when" claim
about every existing scenario must actually be checked with, and the result stated truthfully for
each scenario - not assumed unchanged because the check used before said so.

**Where that truthful comparison finds a real difference, it is shown, not asserted around.** The
review found one: `pane_rectangles` now insets every pane, including a single, never-split one,
by `PANE_GAP.resting` from the window edge, exposing this task's own new window-level
`.bg(theme.surface_ground())` fill through a margin that did not exist before this task - confirmed
by the review's own direct pixel sampling (columns 0-11 reading `surface.ground`'s own value after
this task, the pane's own fill before it; column 12 onward identical either way). This task's own
pull request carries a before-and-after still of a never-split pane (for example
`echoed-keys.toml`) showing this margin, named as such. This task's own builder reads the design
artifact directly (decision-10) for the passage that bears on it - at minimum `project/Tokens.dc.html`'s
"Rules: surfaces," re-read at the source rather than taken from this file or from the review
comment that found the margin, since neither is itself the artifact - and cites it beside the
still, with where it was read. Whether this margin is what R3 actually asks for, or a defect to
fix before this task is done, is for this task's own builder to establish from that reading and
the rest of the sources, and to report on the pull request - not decided here.

This amendment takes nothing away from, and changes the wording of nothing already in, the plan's
own step 3 or either amendment above, beyond moving the `[[setup]]` mechanism itself to task 27 and
redoing the scenario-comparison method named here. It adds one "Done when" line: every existing
scenario is compared by decoded colour pixels, never an alpha-only check, each scenario's
difference from `main` stated truthfully, and the never-split-pane margin (if the comparison still
finds it once task 27's mechanism is in place of this task's own draft) shown before and after with
its design-artifact citation, as described above.
