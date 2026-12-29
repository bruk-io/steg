---
kind: plan
---
# Plan: A window to work in for an afternoon

## Files that change

- crates/app/src/layout.rs (new)
- crates/app/src/window.rs
- crates/app/src/startup.rs
- crates/app/src/client.rs
- crates/app/src/mouse.rs
- crates/app/src/size.rs
- crates/app/src/terminal_element.rs
- crates/app/src/actions.rs (new)
- crates/app/examples/capture_scenario/scenario.rs
- crates/app/examples/capture_scenario/sampler.rs
- crates/app/examples/capture_scenario/main.rs
- crates/app/scenarios/two-panes.toml (new)
- crates/app/scenarios/two-panes-sized.toml (new)
- crates/app/scenarios/pane-focus-fill.toml (new)
- crates/app/scenarios/pane-click-focus.toml (new)
- crates/app/scenarios/pane-wheel-hover.toml (new)
- crates/app/scenarios/split-mid-scenario.toml (new)
- crates/app/scenarios/caption-shown.toml (new)
- crates/app/scenarios/tab-bar-shown.toml (new)
- crates/app/scenarios/tab-click-switch.toml (new)
- crates/app/scenarios/focus-direction-key.toml (new)
- crates/app/scenarios/tab-switch-key.toml (new)
- crates/app/scenarios/pane-buttons.toml (new)
- crates/app/scenarios/split-handle-drag.toml (new)
- crates/app/scenarios/pane-status.toml (new)
- crates/ui/src/molecules/pane_caption.rs (new)
- crates/ui/src/molecules/tab.rs (new)
- crates/ui/src/organisms/pane_grid.rs (new)
- crates/ui/src/organisms/bar.rs (new)
- crates/ui/src/molecules/mod.rs
- crates/ui/src/organisms/mod.rs
- crates/server/examples/zsh_server.rs (new)
- crates/app/scenarios/typed-command-status.toml (new)
- justfile
- crates/server/src/zsh.rs (new)
- crates/server/src/zsh/zshenv (new)
- crates/server/src/lib.rs
- crates/server/src/runtime/start.rs
- crates/server/tests/zsh.rs (new)
- crates/sdk/src/screen.rs
- crates/sdk/src/description/shapes.rs
- crates/steg/tests/cli_exit_statuses.rs
- crates/kernel/src/terminal.rs
- crates/server/src/runtime/input.rs
- crates/app/scenarios/terminal-colours-light.toml (new)
- crates/app/scenarios/terminal-colours-dark.toml (new)
- crates/app/src/tabs.rs
- crates/app/src/caption.rs
- crates/app/src/sessions.rs (new)
- crates/app/src/empty.rs (new)
- crates/app/src/lib.rs
- crates/app/examples/capture_scenario/calls.rs
- crates/app/scenarios/sessions-at-rest.toml (new)
- crates/app/scenarios/sessions-short-of-room.toml (new)
- crates/app/scenarios/session-switch.toml (new)
- crates/app/scenarios/session-new.toml (new)
- crates/app/scenarios/session-ended.toml (new)
- crates/ui/src/molecules/session_chip.rs (new)
- crates/ui/src/atoms/button.rs (new)
- crates/ui/src/atoms/key_cap.rs (new)
- crates/ui/src/atoms/mod.rs
- crates/ui/gallery/main.rs
- crates/app/src/palette.rs (new)
- crates/app/src/closing.rs (new)
- crates/app/scenarios/palette-go-to.toml (new)
- crates/app/scenarios/palette-go-to-dark.toml (new)
- crates/app/scenarios/palette-actions.toml (new)
- crates/app/scenarios/close-asks-first.toml (new)
- crates/app/scenarios/session-end.toml (new)
- crates/app/scenarios/palette-help.toml (new)
- crates/ui/src/atoms/icon.rs
- crates/ui/src/atoms/label.rs (new)
- crates/ui/src/molecules/palette_row.rs (new)
- crates/ui/src/molecules/palette_input.rs (new)
- crates/ui/src/molecules/empty_result.rs (new)
- crates/ui/src/organisms/palette.rs (new)
- crates/sdk/src/record.rs
- crates/sdk/src/description/methods/pane.rs
- crates/server/src/dispatch/pane.rs
- crates/server/src/dispatch/outcome.rs
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/close.rs
- crates/server/tests/runtime.rs
- third_party/README.md
- third_party/ghostty-vt-patched/src/screen.rs
- third_party/ghostty-vt-patched/src/terminal.rs
- third_party/ghostty-vt-patched/row-ref.patch (new)
- third_party/ghostty-vt-patched/semantic-prompt.patch
- crates/kernel/src/lib.rs
- crates/kernel/src/find.rs (new)
- crates/sdk/src/find.rs (new)
- crates/sdk/src/lib.rs
- crates/sdk/src/description/methods/tests.rs
- crates/server/src/pane.rs
- crates/server/tests/pane_find.rs (new)
- crates/app/src/find.rs (new)
- crates/app/src/scrollback.rs
- crates/app/scenarios/find.toml (new)
- crates/app/scenarios/find-dark.toml (new)
- crates/app/src/strip.rs (new)
- crates/app/src/divider.rs
- crates/app/Cargo.toml
- Cargo.lock
- crates/app/scenarios/tab-clicked.toml
- crates/app/scenarios/tab-closed-by-mouse.toml
- crates/app/scenarios/tab-new-by-mouse.toml
- crates/kernel/src/pane.rs
- crates/kernel/src/terminal.rs
- crates/sdk/src/screen.rs
- crates/sdk/src/description/shapes.rs
- crates/steg/tests/cli_exit_statuses.rs
- crates/server/src/front.rs
- crates/server/src/dispatch/kernel_error.rs
- crates/server/src/runtime/attach.rs
- crates/server/tests/pane_start.rs (new)
- crates/app/src/ended.rs (new)
- crates/app/scenarios/ended-program.toml
- crates/app/scenarios/ended-program-dark.toml (new)
- crates/app/scenarios/run-again.toml (new)
- docs/spec/doc-2 - Spec-CLI.md
- crates/ui/src/atoms/tooltip.rs (new)
- crates/ui/src/atoms/mod.rs
- crates/ui/src/atoms/fill.rs
- crates/ui/src/molecules/tab.rs
- crates/ui/gallery/main.rs
- crates/app/src/tooltip.rs (new)
- crates/app/src/pointer.rs
- crates/app/src/caption.rs
- crates/app/src/tabs.rs
- crates/app/src/actions.rs
- crates/app/scenarios/tooltip.toml (new)
- crates/app/scenarios/tooltip-dark.toml (new)
- crates/app/scenarios/tooltip-fades.toml (new)
- crates/app/scenarios/tabs-scroll.toml (new)
- crates/app/scenarios/tabs-scroll-dark.toml (new)
- crates/sdk/src/description/methods/session.rs
- crates/sdk/src/description/methods/event.rs
- crates/server/src/dispatch/session.rs
- crates/server/src/runtime/events.rs
- crates/ui/src/atoms/swatch.rs (new)
- crates/ui/design/foundations.json
- crates/ui/src/foundations/mod.rs
- crates/ui/src/foundations/generated.rs
- crates/app/scenarios/session-colour.toml (new)
- crates/app/scenarios/session-colour-dark.toml (new)
- crates/app/scenarios/session-wash.toml (new)
- crates/app/scenarios/session-wash-dark.toml (new)
- crates/app/src/window/attachment_tests/palette/theme.rs (new)
- crates/app/scenarios/theme.toml (new)
- crates/app/scenarios/theme-dark.toml (new)
- crates/app/scenarios/theme-by-server-call.toml (new)
- crates/app/scenarios/palette-actions-listed.toml
- docs/spec/doc-8 - Spec-server-and-sessions.md
- docs/spec/doc-10 - Spec-app.md
- crates/sdk/src/wire/handshake.rs
- crates/sdk/src/wire/connection.rs
- crates/sdk/src/local_socket.rs
- crates/sdk/tests/connection.rs
- crates/server/src/connection.rs
- crates/server/src/runtime/lifecycle.rs
- crates/server/tests/handshake.rs
- crates/app/src/last_session.rs (new)
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/ended.rs
- crates/app/src/window/attachment_tests/palette/stopped.rs (new)
- crates/app/scenarios/server-stopped.toml (new)
- crates/app/scenarios/server-stopped-dark.toml (new)
- docs/spec/doc-14 - Spec-wire-protocol.md

Read, not changed:
- crates/sdk/src/layout.rs (`Layout`, `Direction`, `Ratio`, `Orientation`, already built)
- crates/sdk/src/record.rs (`TreeSnapshot`, `SessionTree`, `TabTree`, already built; `PaneRecord` gains a field in Step 30)
- crates/sdk/src/tree_event.rs (`TreeEvent`, already built)
- crates/sdk/src/wire/connection.rs (`Connection::attach`/`open_stream`, already built)
- crates/kernel/src/tree.rs (`Tree::focus_pane`, `focus_tab`, `focus_direction`, `resize_pane`, `split_pane`, already built)
- crates/kernel/src/tab.rs (`Tab::current`, `Tab::neighbour`, already built)
- crates/kernel/src/session.rs (`Session::current_tab`, already built)
- crates/server/src/dispatch/pane.rs, tab.rs, event.rs (already built)
- crates/server/src/runtime/start.rs (already built; `emit_focus_event` in runtime/events.rs is read for C-focus-event's own limit)
- crates/ui/src/foundations/generated.rs (`PANE_GAP`, `PANE_CAPTION`, `surface_ground`/`surface_pane`/`surface_raised`, `TerminalTheme::bg`/`bg_inactive`, already built)
- crates/app/src/model.rs (`Model`, already shaped per-attachment; no field changes needed)
- crates/app/src/keys.rs (`key_to_bytes`, pure, unchanged throughout)
- crates/app/CLAUDE.md, crates/ui/CLAUDE.md (testing/level rules, read, not edited)
- crates/sdk/src/setting.rs
- crates/kernel/src/setting.rs
- crates/server/tests/dispatch/setting.rs
- crates/app/src/end_session_setting.rs (new)
- crates/app/src/window/attachment_tests/palette/end_session.rs (new)
- crates/app/scenarios/session-end-setting.toml (new)

## Order of work

### Step 1: The pure layout-to-rectangles function
- no delivers (groundwork)

New `crates/app/src/layout.rs`: a pure function, `pane_rectangles(layout: &steg_sdk::Layout, content: gpui::Bounds<gpui::Pixels>) -> Vec<(steg_sdk::PaneId, gpui::Bounds<gpui::Pixels>)>`, walking `Layout::Split { orientation, ratio, first, second }` and dividing the given rectangle along `orientation` at `ratio`, recursing into each child, with `Layout::Pane(id)` as the base case. `steg_ui::foundations::PANE_GAP.resting` is subtracted once at every split boundary (half to each side, so the two children's own edges sit `PANE_GAP.resting` apart) and once from each of the content rectangle's own four edges before the walk begins - the window-edge and inter-pane cases R3 states as one value in two roles. Returned in `Layout::leaves()`'s own order (R112), confirmed by composing with that existing function rather than re-deriving the order. No GPUI window, no caller yet - this file has no dependents until Step 3.

This step touches neither `window.rs` nor `terminal_element.rs`, so it needs no ordering against `drawing-defects-seen-on-first-use` task 03 (padding, pull request 183, being built now) or any other in-flight work on those files - the first step that does either is Step 2.

**Unit tests, no window, no doubles:** a single `Pane` leaf returns one rectangle, inset by `PANE_GAP.resting` on every side; two children of a horizontal split at `ratio` 0.5 divide the width evenly, each inset from the other by `PANE_GAP.resting` and from the window edge the same way; a three-pane layout (one horizontal split whose first child is itself split vertically) nests correctly, and its own leaf order matches `Layout::leaves()`'s; a rectangle smaller than `PANE_GAP.resting` on a side never produces a negative size (floored at zero, the same shape `size::inset` already uses, cited for precedent - R100's own cell-level floor is Step 4's concern, not this pure pixel-rectangle one).

Proof: the unit tests above, each with a negative control where it matters (the split-boundary test fails if `PANE_GAP` is applied only once per layout instead of once per boundary; the leaf-order test fails if `second` is walked before `first`). `just test -p steg-app`.

### Step 2: `AttachedState` becomes a keyed collection, still holding exactly one pane
- no delivers (groundwork)

**Prerequisite: `drawing-defects-seen-on-first-use` task 03 (padding, pull request 183) lands first.** This is the first step touching `window.rs`, and that task is, as of this writing, actively changing the same functions this step restructures (`apply_startup_result`'s `declared_size`, `on_resize`'s `computed`, both reading `Phase::Attached`) and the same canvas paint closure in `terminal_element.rs` this plan's later steps touch. Starting this step before task 03 merges means rebuilding it once that task's own `padded_bounds` signature lands; starting after means reading `window.rs`/`terminal_element.rs` as `main` has them then, not as read while writing this plan.

`window.rs`'s `Phase::Attached(Box<AttachedState>)` becomes `Phase::Attached(HashMap<steg_sdk::PaneId, AttachedState>)` (or an equivalent small keyed collection - a `Vec` of pairs is also reasonable at this size and avoids a hashing dependency choice this plan does not need to make). Every site that today pattern-matches `Phase::Attached(state)` to reach the one state (`on_key_down`, `on_mouse_down`/`up`/`move`, `on_resize`, `on_scroll`, `Render::render`, the force-release check at `window.rs:1462`) is rewritten to fetch the one entry the map holds today (`values_mut().next()`, or the single key `startup.rs` already resolved) - behaviourally identical, since there is still exactly one entry. `apply_startup_result` inserts that one entry instead of boxing it. No change to `startup.rs`'s own attach sequence yet (still resolves and attaches one pane) and no change to what is drawn - this step's own proof is that nothing changes.

Proof: every existing app-crate test that exercises `Phase::Attached` (the paste-keystroke and key-bytes tests already in `window.rs`, `window.rs:1063-1189`-ish) passes unchanged; a capture-scenario still from before this step, re-run and compared byte-identical to after, on at least one existing scenario (`echoed-keys.toml`). `just test -p steg-app`.

### Step 3: Every pane of the current tab is attached and drawn in its own rectangle, with the visible gap
- delivers: R2, R3, R4

Builds on Step 1 (the rectangle function) and Step 2 (the keyed collection, now actually holding more than one entry). `startup.rs`'s attach sequence resolves the current tab's whole `Layout` (`tab.show`, not `pane.list`'s first record) and calls `pane.attach` once per leaf (`Layout::leaves()`'s order), inserting one `AttachedState` per `PaneId` into Step 2's map - this is the point `Connection::attach`'s own stream-per-call design (`crates/sdk/src/wire/connection.rs:369-375`) is actually exercised with more than one call. `Render::render` draws one `terminal_element::terminal(...)` per entry, at the rectangle Step 1's function gives it for the current window size, in `Layout::leaves()`'s order.

**Composing with `padding-the-design-draws` (now landed, per Step 2's own prerequisite):** `terminal_element.rs`'s canvas paint closure, and `window.rs`'s two `grid_size` call sites, each receive that pane's own rectangle (Step 1's output for this `PaneId`) rather than the window's raw viewport, and pass `padded_bounds` the content padding alone, not `PANE_GAP.resting + content padding` - `PANE_GAP` is already consumed by Step 1's own rectangle math. This is the one point this plan's own design differs from reading `padding-the-design-draws`'s pull request literally: that task's own call sites pass `PANE_GAP.resting + content padding` because at the time it lands there is still only one pane filling the window; this step's own edit to those same call sites is what the spec's own R3 "Composing with" section already names as the expected, non-`- replaces:` follow-on change, not a second, conflicting design.

A pane whose program has ended draws exactly as today's one pane already does (`AttachedState.ended`, `describe_end`), now per entry in the map - no new code for this, confirmed by Step 2's own restructuring already carrying the field per pane.

**The design artifact, read directly (decision-10):** `project/Tokens.dc.html`, "Rules: surfaces" - "Nothing is separated by a line. Surfaces are told apart by their fill and by the gap between them." `project/App.dc.html:134` - the pane grid's own `gap: 6px` on a CSS grid of panes, `:657` - `padding: {{panePad}}` (6px on three sides, 0 where the bar sits). `steg_ui::foundations::PANE_GAP.resting` is this same 6px, already generated. This step's own pull request carries a still of two or more side-by-side panes, each attached to a different program (so the still also proves R4, not only R2/R3), with the gap visible as background showing through and no drawn line at any edge.

**A known interim state between this step and Step 4, stated plainly, not silently accepted:** each pane's own *declared* grid size is not corrected here - it is still whatever size the old, single-pane sizing path left it at, so between this step landing and Step 4 landing, `main` draws several panes whose own programs still believe they are the window's size. A single, unsplit pane - today's only real use, and the owner's own daily driver - is entirely unaffected: one pane still fills the window, still sized correctly, exactly as before this step. Only a split tab shows the interim cost: each of its panes is drawn cropped against its own now-smaller rectangle, the program inside it unaware its own terminal is really narrower or shorter than it was told. Nothing panics and nothing garbles (the declared size and the engine's own state stay internally consistent with each other throughout; only the *window's* idea of how much of that still-correct state to show is temporarily wrong), and it is the clean cut this plan found between "every pane is attached and occupies its own rectangle" and "every pane's own size is correct" - the alternative, folding Step 4 into this one, would make this the largest, highest-risk step in the whole plan with no step before it to build on in isolation.

**Because of this, Step 3 and Step 4 are built back to back, with nothing else merged into `crates/app` between the two pull requests, and the owner does not rebuild his own installed app from `main` in that gap** - the interim state above is acceptable to merge, reviewed and proven as this step's own proof describes, but it is not acceptable to actually run with a split tab open. Whoever builds Step 3 opens Step 4 next, not some other task in between; whoever reviews Step 3's pull request holds Step 4's own branch ready rather than letting other, unrelated `crates/app` work land in the gap; and the owner's own copy in `~/Applications/steg.app` (`a-terminal-to-use-every-day`'s own build recipe) stays on whatever commit it was built from until Step 4 has merged too, so the only way to actually see a split tab cropped is to check out this one commit deliberately, not to use the app day to day.

Proof: a window-less unit test of `pane_rectangles` is Step 1's own, unchanged; a capture-scenario still with two panes (the scenario's own setup splits the tab before the timeline starts, already possible with today's driver), each running a distinct program, proving both are live and the gap/no-line claim at once; `just test -p steg-app -p steg-sdk`.

### Step 4: Each attached pane declares its own grid size from its own rectangle
- delivers: R5

Builds on Step 3's rectangles. `size::grid_size`/`declare_if_changed` (unchanged, pure) are called once per pane against that pane's own rectangle (after Step 3's own insets), and `declare_size` is sent per pane's own `pane_target`, not the tab's - `startup.rs:107-109`'s own choice of `tab_target` as the declare-size target no longer fits once a tab can hold more than one pane.

**Read precisely against doc-15 R100, not collapsed into one floor (the correction this plan's own spec review already made, restated here as the thing this step actually builds):** a split below the 20-by-4-cell floor is refused by the kernel (nothing for this step to do); a resize is clamped by the kernel (`Tree::resize_pane`, unaffected by this step, Step 19's own citation); a window shrink that would take a pane's rectangle below the floor is this step's own case - the app stops redeclaring a smaller size once the computed grid would go under 20 columns or 4 rows, keeps the last size at or above the floor declared, and draws only the portion of that still-declared grid that fits the now-smaller rectangle. This is R100's own word "cropped," read literally.

Proof: a capture-scenario with two side-by-side panes, each running a program that reports its own size back (`stty size`, echoed into the pane's own screen), the two differing and each matching Step 1's own rectangle function's prediction for that rectangle; a window-less unit test shrinking one pane's rectangle below the 20-by-4-cell floor, asserting no smaller size is declared and the render path crops the still-declared, floor-sized grid rather than redeclaring; `just test -p steg-app`.

### Step 5: The pane holding keyboard focus is marked by switching the terminal's own background and animating its cursor there alone
- delivers: R6

**Sequencing against `the-cursor-animates-by-default` task 04 (painting, same function, same file): an ordering preference, not a hard wait - that task sits behind its own tasks 02 and 03, and this slice must not stall on another intent's whole chain.** Today's exact signature, read directly: `fn cursor_paint_plan(shape: CursorShape, visible: bool, window_active: bool, pane_focused: bool, blink_requested: bool, reduce_motion: bool, ended: bool) -> CursorPaint` (`terminal_element.rs:498-506`), which computes `focused = window_active && pane_focused` on its own first line - `pane_focused` is already one of this function's own named parameters, not something `paint_cursor` pre-combines before calling it. This step touches only the *value* `paint_cursor`'s own call (`terminal_element.rs:1130`-ish) passes for `pane_focused` - never the function's parameter list or its gate's own logic. `the-cursor-animates-by-default`'s own task 04 touches the function's *other* inputs instead (dropping `blink_requested` for `steady_requested`/`animation_enabled`, per that intent's own plan) - a different parameter, but the same function, and almost certainly the same one call site in `paint_cursor`, since both land a value into it.

**The rule: whichever of the two is ready first goes first, and says so.** If task 04 has already merged when this step starts, this step is written against whatever `cursor_paint_plan`'s signature and `paint_cursor`'s own call to it look like then, adding its own change to `pane_focused`'s value alongside task 04's already-landed one. If task 04 has not merged, this step goes first, says so plainly on its own pull request, and names the signature above - unchanged in its parameter list, only `pane_focused`'s own value now varying per pane - as what `the-cursor-animates-by-default`'s own task 04 will find on `main` when it is built, so it rebases its new parameters onto this step's already-landed one rather than the reverse.

A new helper, `current_pane_for_display(tab: &steg_sdk::TabTree) -> steg_sdk::PaneId`, reads `TabTree.current_pane` directly - the provisional, straight-from-the-tree form of "which pane is current" the spec's own R1 states as the general rule; Step 6 upgrades this same helper into R1's full rule (the app's own unanswered focus request, when one is outstanding) rather than this step inventing a second one later.

The terminal element's own wrapper, `div().size_full().bg(theme.bg)` (`terminal_element.rs:179`), becomes `.bg(if pane_focused { theme.bg } else { theme.bg_inactive })` - both fields already generated and numerically identical to `surface_raised`/`surface_pane` respectively, confirmed directly against `crates/ui/src/foundations/generated.rs`; `bg_inactive` is read nowhere in the app today. `pane_focused`, for each drawn pane, is `pane_id == current_pane_for_display(&tab)`, no longer hardcoded `true`. `cursor_paint_plan`'s own `window_active`/`pane_focused` product (`now_in_focus`, `terminal_element.rs:1132`) now varies per pane for exactly this reason - no change to that function's own gate, only to what its caller passes in.

**The design artifact, read directly:** `project/Organisms.dc.html`, the Pane story's own "Rules" - "The active pane is the lighter surface, with the ramp caption and a filled cursor. Other panes keep their text at full strength." `project/Tokens.dc.html`, "Rules: surfaces" - "Surfaces step up in three fills: the window, a pane, the active pane." `project/Atoms.dc.html`, the Cursor atom's own rule (already cited by `the-cursor-animates-by-default`'s own C1): "It moves only in the active pane of the focused window... Everywhere else it is filled and steady, or the hollow outline." This step's own pull request carries a still with two or more panes, one focused, showing the fill difference and the cursor difference together.

Proof: a unit test of the pure per-pane paint-plan function, asserting the terminal element's own background reads `theme.bg` for the pane `current_pane_for_display` names and `theme.bg_inactive` for every other, and that only that one's `cursor_paint_plan` ever receives `pane_focused: true`; a capture-scenario still as described; `just test -p steg-app`.

### Step 6: A click focuses a pane and only that pane; a wheel gesture follows the pointer
- delivers: R7, R9

One hit-test function, `pane_at_point(point: gpui::Point<gpui::Pixels>, rects: &[(steg_sdk::PaneId, gpui::Bounds<gpui::Pixels>)]) -> Option<steg_sdk::PaneId>`, built once and used by both requirements - R9's own text states this plainly ("the same mechanism, reused, not a second one"). `mouse.rs`'s existing `on_mouse_down` calls it against Step 3's own current rectangles; on a hit, the app sends `pane.focus` for that `PaneId` and, in the same handler, sets a new field - `AppWindow`'s own "unanswered focus request," `Option<steg_sdk::PaneId>` - to that pane, before the request's own reply can possibly have arrived. `current_pane_for_display` (Step 5) is upgraded here into R1's full rule: read the unanswered-request field when it is `Some`, the `TabTree` otherwise - the one change this step makes to Step 5's own helper, not a second function. A click outside every pane's rectangle changes nothing; a click inside the already-focused pane's rectangle is not re-sent as a fresh `pane.focus` (no visible effect either way, since the server already agrees, but this avoids a request for every ordinary click a program might otherwise see swallowed for no reason).

**Checked directly against the artifact for whether the focusing click is also delivered to the pane - it is not, by neither story nor rule found (searched `Organisms.dc.html`'s Pane story and `Storyboards.dc.html`'s "Splitting a pane" flow, nothing).** This spec's own R7 already decided, by the orchestrator standing in for the owner, that the click is swallowed - this step builds exactly that: the hit-test's own `Focus` outcome and a `MouseEvent` outcome (an ordinary click already inside the focused pane, forwarded to mouse-report/scroll handling as `a-terminal-to-use-every-day`'s R5/R6 already do) are two distinct results of the same function, never both produced for one mouse-down.

The wheel (R9) reuses `pane_at_point` against the pointer's own position on every scroll event, independent of which pane holds focus, and scrolls (or, for a mouse-reporting program with no `Shift` held, reports to) whichever pane that is - never moving focus. `mouse.rs`'s own pure `mouse::decide` is unchanged; this is the one layer above it that picks which pane's own state it is called against.

This step's own pull request carries two stills: one showing the focus mark (Step 5) has moved to a second, clicked pane; one showing a wheel gesture over an unfocused pane scrolling that pane's own view while the focused one is unaffected.

Proof: a window-less unit test of `pane_at_point` over a small set of rectangles, including the gap and the window's own padding (returns `None`); a window-less unit test asserting a click's own `Focus` outcome never also produces mouse-report bytes for the clicked pane, even when that pane has mouse reporting on; a capture-scenario clicking a second, unfocused, mouse-reporting pane and asserting no report bytes reach it for that click; the two stills above. `just test -p steg-app`.

**Regrouped 2026-12-23:** the click half of this step is built (task 06, pull request 273). The wheel half is Step 18.

### Step 7: Keys reach only the pane the app itself most recently asked to focus
- delivers: R8

Builds directly on Step 6's own unanswered-focus-request field - the smallest step in this plan, since the field and its upgrade to `current_pane_for_display` already exist. `on_key_down` resolves bytes against whichever pane that helper names, read fresh on every keystroke, never a value cached at the start of the frame. The field is cleared the moment its own `pane.focus` reply arrives (Step 8's reconciliation also clears it, for any other reason a reconciliation runs, since by then the `TabTree` it would fall back to is current again) - stated fully here, built completely once Step 8 exists; until Step 8 lands, the only way the field is ever cleared is its own reply, which is enough to prove this step's own race-freedom on its own.

Proof: a window-less unit test dispatching a click event immediately followed by a key event, with no simulated server round trip between them, asserting the key's own bytes go to the newly-clicked pane's writer, never the one focused before the click; a capture-scenario `key` step immediately after a `mouse` step with no `wait_ms` between them, confirmed by the newly-focused pane's own program echoing the key. `just test -p steg-app`.

**Regrouped 2026-12-23:** the routing itself was built with the click (pull request 273). What is left is its proof, which Step 11 carries.

### Step 8: The headless capture tool gains a step that runs a server-side mutation mid-scenario
- delivers: R11

Placed here, before Step 9 (the only step whose own proof needs it), per this plan's own ordering rule for a tool capability: built and proven on its own first, never as a side effect of the app-side step that happens to need it. Touches only `crates/app/examples/capture_scenario/scenario.rs`/`sampler.rs`/`main.rs` - no `crates/app/src` change, so it carries no sequencing dependency on anything above.

`scenario.rs`'s `RawStep` gains a new variant, naming an API method and its parameters the same shape `main.rs`'s own `call()` helper already takes (for example `{ call = "pane.split", target = "...", direction = "right" }`); `sampler.rs`'s step loop gains the matching arm, issuing the call over the scenario's own existing "wait" connection (the same one `pane_input` already reaches the server through) and blocking on its reply before resuming the wait/sample machinery - the same `SeqAdvances`/`NoOutput` confirmation logic the `key` step already uses, so the next sampled frame is never ahead of the mutation's own effect reaching the window, keeping `record-the-app-without-a-window.R2`/`.R5`/`.R6` true for a scenario that uses this step.

Proof: a new scenario fixture exercising this step alone - split a pane mid-timeline, assert the next sampled frame shows two panes where the previous one showed one - run twice and diffed byte-identical, the same proof `record-the-app-without-a-window`'s own requirements were built against. `just test -p steg-app` (the example target still only compiles under `cargo test`/`cargo build`, per `crates/app/CLAUDE.md`'s own note that nothing in those commands ever executes it).

### Step 9: Which tab and pane the window shows stays the server's own shared state, and a split or close made from the command line is reflected at once
- delivers: R1, R10

Builds on every step above: Step 6's unanswered-focus-request field (R1's own local-belief exception), Step 7's key routing and Step 5's focus-fill (R1's own "this means for R6 and R8" clause), and Step 8's tool capability (this step's own proof). `startup.rs`'s attach sequence gains one more subscription, alongside its existing control requests and before the connection is handed to `Client`/`Writer` (the same "queue the attach result first, register the attachment's queue second" ordering `decision-2`'s addendum already states): `event.watch --for <the six names, below> <the shown session>`, with no `--all`. Checked directly, not assumed: every one of the six - `pane.created`/`pane.closed`/`tab.created`/`tab.closed` (`crates/server/src/runtime/start.rs:338-391`, `close.rs:329-374`, `moving.rs:73-78`) and `pane.focused`/`tab.focused` (`emit_focus_event`, `events.rs:97`) - is broadcast through `broadcast(state, &event, scope)` with that session's own id as `scope`, never through the scope-free `broadcast_to_every_subscriber` path `setting.changed` alone uses - so a subscription filtered to the shown session, with no `--all`, already receives every one of them for that session and none from any other, exactly matching R1's own point that this window views exactly one session.

`client.rs`'s `drain` gains a decoding arm for `Incoming::Event` (today grouped into the fatal "protocol-level surprise" case, `client.rs:500-508`) into a new `ClientEvent::Tree(steg_sdk::TreeEvent)`. `window.rs`'s event handler, on any of `pane.created`/`pane.closed`/`tab.created`/`tab.closed`/`pane.focused`/`tab.focused`, re-fetches the shown tab's current `TabTree` (`tab.show`) and reconciles: Step 3's own per-pane map gains an entry for a pane newly present (attaching it the same way `startup.rs` does), loses one no longer present (detaching its stream), and every rectangle (Step 1) and declared size (Step 4) is recomputed from the fresh layout. This reconciliation is also the second place (beside a reply itself) the unanswered-focus-request field (Step 6) is cleared - the full form of R1's own rule, built completely only now that both halves exist.

`Writer`'s own fixed `tab_target`/`pane_target` from construction (`client.rs`) are replaced with per-call targets, since the reconciliation above can add or remove a pane's own writer target at any time, not only at startup.

**Named plainly, not closed by this step:** `pane.split`'s own dispatch re-focuses the new pane (`Tree::split_pane`'s own cascade) but emits no focus event for it (`emit_creation_events`/`emit_focus_event` fire only for `tab.focus`/`pane.focus` by method name) - this step's own reconciliation never trusts an event's payload for focus, reading the fresh `TabTree.current_pane` instead every time, which is exactly what makes this gap cost an extra round trip rather than a wrong answer. Nothing here changes the kernel or server to close it (spec's own C-focus-event).

This step's own pull request carries two stills, using Step 8's own new capability: one pane, then a split made through that step's own mid-scenario call, with the window showing two panes afterward with no app restart between the two stills.

Proof: a window-less unit test asserting `current_pane_for_display`'s full form (Step 6's upgrade) is cleared on a reconciliation run for any reason, not only its own reply; a capture-scenario using Step 8's own step kind to split or close a pane partway through the timeline, with the two stills above; `just test -p steg-app -p steg-sdk`.

**Regrouped 2026-12-23:** splits, closes and focus changes within the shown tab are built (task 11). Following the session's current tab, and the stills for both, are Step 12.

## The first slice ends here (R1-R11). What follows is independently plannable, per requirement, around the dependencies each step states.

### How the rest is cut: one step is one thing a person can do

**Regrouped 2026-12-23, on the owner's instruction: "we need tasks to be grouped by end to end functionality."** The steps that followed used to be cut by layer (draw the tab bar, click a tab, a key for a tab), so several had to land before anything could be used. Each step from here is one thing a person can do in the window that the command line can already do, with its component, its request, its key and its proof together, and one task. They are built one at a time in the order written, each merged and in the owner's installed app before the next starts. No requirement changes. Steps 10 and 13 are the exceptions: each was already built or part built on an open pull request when this was written, so both keep their number and their task.

Every step's proof includes a still or a readback from the headless capture tool. Every step re-reads `window.rs` on `main` and the design artifact's named passage before any code, and says on its pull request what the artifact draws or that it is silent.

### Step 10: The `steg-ui` molecules and organism(s) a caption and a tab bar need
- delivers: R12

**Independent of every step above - touches only `crates/ui`, not `crates/app` at all.** Could be built in parallel with Steps 1-9, or before them; placed here in reading order only because the later app-side steps consume it.

`crates/ui/src/molecules/pane_caption.rs` (new) and `tab.rs` (new): built from atoms already in the crate (or new atoms this step adds, if doc-17's own level test finds one missing - not predicted here), each holding only the passing state doc-17's own molecule test allows (hovered, pressed, active). `crates/ui/src/organisms/pane_grid.rs` and `bar.rs` (named for what they will arrange, the pane grid and the bar) are this step's own placeholder names for the file list, not a settled level assignment - doc-17's own test (R119) decides, when this step is built, whether either is really an organism (several independent units, owning their own layout) or should instead be part of a molecule or the app itself; if the test finds a different shape, the files move or merge accordingly, and this plan's own file list is wrong in that one detail, not its requirement (the spec's own R12 leaves this open on purpose). `crates/ui/src/molecules/mod.rs` and `organisms/mod.rs` gain their first real exports.

Proof: `just check-ui-levels`/`check-ui-colours` (already refuse a misplaced import or a colour literal outside foundations); the gallery (`just run-gallery`) showing both molecules in every state, light and dark, captured via `just capture-gallery` for the pull request's own image, per `crates/ui/CLAUDE.md`'s own recipe. `just test -p steg-ui`.

### Step 11: Split a pane, close it, and move between panes, from the keyboard
- delivers: R8, R17, R20

New `crates/app/src/actions.rs`, the app's first key-binding layer: a pure function from a keystroke to an action, consulted in `on_key_down` before `keys::key_to_bytes`, so it is tested without a window. Every key holds Cmd (Q2), so none is taken from a program. The keys, chosen here as Q2 leaves to the plan, are the ones iTerm2 uses:

| Key | Sends |
|---|---|
| Cmd-D | `pane.split`, the new pane to the right |
| Cmd-Shift-D | `pane.split`, the new pane below |
| Cmd-W | `pane.close`, with no `--force` |
| Cmd-Option-arrow | `pane.focus --direction`, wrapping at the edge |

Each acts on the pane `current_pane_for_display` names. The window redraws through Step 9's reconciliation. A refused close (a program is running) leaves the pane there, as at the command line. R20's third key, for a new tab, is Step 14's. This step no longer waits for the caption's buttons: Step 16 calls the request-sending code built here.

It also carries what is left of R8: proof that a key typed straight after a click goes to the clicked pane.

Proof: a unit test of the keystroke-to-action function, including that each unlisted Cmd key still does nothing and that no action is taken without Cmd; a capture-scenario with three panes, one `key` step per direction with the edge and wrap cases; one per split and close key with a `tab.show` readback, and a close refused while a program runs; for R8, a test that a click followed by a key with no reply in between reaches the clicked pane, failing if keys follow the last fetched tree.

### Step 12: See the session's tabs, and switch between them by click or key
- delivers: R1, R10, R14, R16, R18

Needs Step 10's Tab component, and Step 13 for the picture of a click. Four parts of one feature:

1. **The window follows the session's current tab.** Attach every pane of the new tab, then replace everything drawn and every target in one step, then detach the old tab's panes. A switch that fails leaves the old tab exactly as it was. The task carries the full rule from the task it replaces.
2. **The tabs are drawn** above the panes, one per tab in the session's own order. From the artifact (`project/Tokens.dc.html`, "Rules: sessions and tabs"): "The right end of every tab is one fixed slot. At rest it shows the status ring, or nothing; under the pointer or with keyboard focus it shows the close button in the same place, so nothing moves sideways. The selected tab shows no ring, because its panes are in view and their headers carry the status." The selected tab reads `surface_raised` with full-strength bold text. No close button is drawn until Step 14 makes it work.
3. **A click on a tab** sends `tab.focus`.
4. **Keys:** Cmd-1 to Cmd-9 for a tab by position; Cmd-Shift-[ and Cmd-Shift-] for the previous and next.

Proof: window-less tests of the switch (a different tab replaces wholesale, the same tab reconciles as before, the old tab stays drawn until the new one has attached, a failed switch changes nothing); capture-scenarios for the bar at rest, a tab clicked, a tab switched by key, a tab switched from the command line, and a pane split from the command line, with no restart between each pair of stills.

### Step 13: The headless capture tool gains a step that presses or drags at an arbitrary pixel point
- delivers: R15

Needed for the pictures in Steps 12, 14, 16 and 17: a click or a drag outside the terminal grid. Touches only the capture tool's own example code.

`scenario.rs`'s `mouse` step kind gains an alternative form addressed by a raw `x`/`y` pixel point instead of a `column`/`row` grid cell (or a new, sibling step kind - whichever keeps the existing grid-cell form's own callers unchanged, decided when this is built), dispatched through the same real `Window::dispatch_event`/`on_mouse_down`/`on_mouse_up`/`on_mouse_move` path. Sampling resumes only once the dispatched event, and any input handling it triggers inside the app, have finished - the same obligation Step 8 states for a server mutation, kept here for a synthetic input event.

Proof: a new scenario fixture pressing at a named pixel point outside any pane's grid (for example, once Step 12 lands, a tab's own rectangle) and asserting the dispatched event reached it, run twice and diffed byte-identical. `just test -p steg-app`.

### Step 14: Open and close a tab from the window
- delivers: R19, R20

Needs Step 12. Cmd-T sends `tab.new` and the window follows it there. A click on the "+" does the same: the artifact draws it on the session's own row (`project/Molecules.dc.html`, `.lv-srow.on .lv-plus`), which this window does not have, so the task reads the artifact for where a new-tab control belongs in the bar and, if it is silent, ships the key alone and says so rather than invent a place. Hovering a tab shows the close button in the ring's own slot (Step 12's quoted rule), sending `tab.close`, refused as the command line refuses it.

Proof: capture-scenarios for the key, the click and the close button, each with a `session.show` readback matching the equivalent command.

### Step 15: See what each pane is running, where, and whether its last command finished or failed
- delivers: R13, R22

Needs Step 10's caption component. One caption, with its status from the start, so no version of it is drawn that says less than it knows.

`window.rs`'s `Render::render` draws `pane_caption::render(title, directory, status, active)` above each pane's own terminal element, inside that pane's rectangle - `steg_ui::foundations::PANE_CAPTION` (already generated, `px(30.0)`) tall, read, not re-derived. The pane's own grid (Step 4) shrinks by that height the moment a caption is drawn, and is redeclared the same way any other layout change already is. A pure mapping function, `caption_props(record: &steg_sdk::PaneRecord, active: bool) -> CaptionProps`, reads `title`/`cwd`/`status` straight off the record - no I/O. No buttons: the caption's own four are left undrawn until Step 16 both draws and wires them (R13's own text: "no control is drawn before it works").

**The design artifact, read directly:** `project/Molecules.dc.html`, the Pane caption story's own states ("zsh" / "~/src/steg"; "not active, quiet"; "running, 62%"), and its own breakpoint table (full at 360px or wider: "title, directory, status bar, four buttons"; regular under 360px: drops the directory; narrow under 260px: drops the status bar too; compact under 200px: "title and close" - "dropped first: the directory, then the status bar, then split and fill. Never the title or close."). This step draws the breakpoints that do not need a button (full down to regular); narrow and compact, which drop to "and four buttons"/"and close" respectively, are proven once Step 16 draws those buttons, not here - this step's own capture scenario holds panes wide enough to show full or regular only, named so a narrower still is not expected yet.

**What this step cannot predict, stated rather than guessed: whether `echoed-keys.toml`'s own still (one pane, never split) moves once this lands depends on whether a never-split pane gets a caption at all** - this plan does not assume either way. The task built from this step re-runs every existing capture scenario and discloses whichever stills changed, per `.claude/skills/testing/SKILL.md`, rather than predicting one outcome in advance.

Proof: a unit test of `caption_props`; a capture-scenario still (new, `caption-shown.toml`, panes wide enough for the full breakpoint) with captions visible, title/directory/status each matching the pane's own program; every existing scenario re-run with whichever stills changed disclosed. `just test -p steg-app -p steg-ui`.

**The status in the caption.** Step 9's own event subscription gains one more handling arm here: `pane.status_changed` updates only that one pane's own cached `status`, never a full `tab.show` re-fetch the way Step 9's own structural events do - this is new to this step, not something Step 9 already covered (its own list of reconciling events names `pane.created`/`closed`/`tab.created`/`closed`/`pane.focused`/`tab.focused`, not status).

**Re-read the artifact for the caption's own status form specifically, not quoted in the spec:** `project/Status.dc.html` - "Finished: The ring closes and turns green. A tick in the middle." / "Failed: The arc stops where it was and turns red, with an exclamation mark. It shakes once." doc-10's own table scopes "their motion" into M1 for exactly these two states (known from the exit status alone, R82), so the tick and the shake are both in scope here, not only the static colour. This atom is drawn at two sizes - a compact ring (the tab's own, Step 12) and a wider bar form the caption has room for (`project/Molecules.dc.html`'s own "not active, quiet"/"running, 62%" story states, read when this step is built to confirm the bar form's own exact layout, since the spec itself cited only the scope table, not this page).

Proof: a capture-scenario (new, `pane-status.toml`) running a command that exits non-zero, a still after it showing the failed indicator (red arc, exclamation, the shake if the capture tool's own sampling catches a frame mid-motion - a still before and after the shake if not), and one ending in exit code 0 showing finished (green ring, tick); a unit test of the pure status-to-indicator mapping. `just test -p steg-app`.

### Step 16: Split and close a pane with the mouse, from its caption
- delivers: R19

Needs Step 15's caption, Step 11's request-sending code, and Step 13 for its picture. **The exact icons are not predicted here: read `project/Organisms.dc.html`'s Pane story when this is built (C-buttons), confirming at least a split and a close are among the caption's "four buttons".** A button whose action does not exist is not drawn. A close sends no `--force` and is refused as the command line refuses it (`closing-an-idle-pane.R1`/`.R2`, built). The narrow and compact caption widths are proven here.

Proof: a capture-scenario clicking split and close with a `tab.show` readback after each; one clicking close on a pane with a program running, which is still there afterwards; stills at the two narrow widths.

### Step 17: Drag the divider between two panes to resize them
- delivers: R21

Step 13 is a proof dependency only, the same way it is for Steps 12 and 16: the handle's own real press/move/release handling needs nothing from Step 13 to exist, only this step's own capture-scenario proof needs Step 13's step kind to reach the handle's own rectangle, outside every pane's grid. A pure function, `ratio_from_drag(start: Ratio, delta_px: f32, total_px: f32) -> Ratio`, computes the new ratio from the drag's own pixel delta against the split's total extent, clamped the same way `Tree::resize_pane` (already built) clamps at R100's floor - sent as a `pane.resize` request once the drag ends (or continuously, mirroring back the server's own clamped ratio each time, if that proves smoother when this is built - not decided here).

**The design artifact, read directly:** `project/Molecules.dc.html`, "Split handle" - drawn 6px wide at rest, identical to the plain inter-pane gap (`background: transparent`); on hover or keyboard focus, a short neutral "pill" (`background: var(--outline)`); while actively held, the accent/session colour (`:active{background:var(--acc)}`); `cursor: col-resize`; a double-click sets the two sides equal; `role="separator"` `tabindex="0"` `aria-label="Resize"`.

Proof: a unit test of `ratio_from_drag`, including the floor; a capture-scenario (new, `split-handle-drag.toml`) using Step 13's own step kind to press, move and release at the handle, a `tab.show` readback before and after showing the ratio changed by the drag's own delta. `just test -p steg-app`.

### Step 18: Scroll the pane under the pointer without focusing it
- delivers: R9

The wheel half of Step 6, unchanged: `pane_at_point` against the pointer's position on every scroll event picks which pane's state `mouse::decide` is called against. It never moves focus. The artifact is silent on scrolling across panes; this is the spec's own R9.

Proof: a unit test that the pane chosen is the one under the pointer and not the current one, and none in the gap; a capture-scenario still of an unfocused pane scrolled while the focused one is unchanged.

### Step 19: A session is still there after quitting and reopening the app, proven end to end
- delivers: R23

**Fully independent of every step above - needs nothing from this plan at all.** `startup.rs`'s `find_or_make_session` already does the whole mechanism; this step is only the test that was missing (the old board's TASK-1.65). Could be built first, last, or any time in between with no re-planning.

A functional test with no window (`crates/app/CLAUDE.md`'s own rule): against one real server, run the app's own startup resolution twice in sequence, asserting the second run finds the same session, tab and pane the first did.

Proof: the test above, with its own negative control (change `find_or_make_session` to always mint a fresh session and confirm the test fails). `just test -p steg-app`.

### Step 20: The headless capture tool can draw a real zsh that reads a throwaway home

Groundwork for Step 21's pictures. Today a scenario cannot show a typed command's status: its pane is always a command pane, which ignores prompt marks (`Pane::note_command_output_started`, `crates/kernel/src/pane.rs`), and the tool refuses the login shell because that would draw the person's own.

A scenario may give `zshrc = """..."""` in place of `program`, never both. For such a scenario the `capture-scenario` recipe starts `crates/server/examples/zsh_server.rs` instead of `steg server start`: `steg_server::serve` with a `LoginShell` whose `argv0` is `/bin/zsh` and whose home is a folder inside the run's own socket directory, holding that `.zshrc` and nothing else, the way `with_zsh` in `crates/server/tests/front.rs` already does it. `base_env` holds `HOME` and a fixed `PATH` only. The first pane is then a shell pane, and the check that it runs what the scenario names expects `shell`. The tool also asks the server for the pane's folder and refuses to draw unless it is that throwaway home. Every other scenario runs as before.

Proof: parser tests for `zshrc` alone, both and neither; a still of a prompt set in the scenario's `.zshrc`; the refusal seen when the recipe is pointed at an ordinary server. `just test -p steg-app -p steg-server`.

### Step 21: In a stock zsh, a command a person types shows as running, then finished or failed
- delivers: R24, R25

Needs Step 20, for its pictures only. The kernel, sdk and app already do the rest.

**Choosing.** A new module, `crates/server/src/zsh.rs`, decides whether a shell pane gets steg's part, and `launch_spec` (`crates/server/src/runtime/start.rs`) adds the variables it returns, for `Program::Shell` only. It returns none, and the shell starts as it does today, when any of these holds:

- the login shell's file name is not `zsh`;
- the server has no bound address (most unit tests);
- `/etc/zshenv` contains the text `ZDOTDIR`, or exists and cannot be read. That file runs before steg's. One that says `: ${ZDOTDIR:=...}` would see steg's value, keep it, and lose the person's own folder when steg puts back "unset";
- steg's file cannot be put in place.

Otherwise `ZDOTDIR` is steg's folder, and `STEG_ZDOTDIR` carries the login environment's own `ZDOTDIR` only if it had one. The decision is a pure function over the shell's name, what reading `/etc/zshenv` gave, and that environment.

**The file.** `crates/server/src/zsh/zshenv` is built in with `include_str!` and put at `<socket path>.zsh/.zshenv`, beside the lock file, in the directory `paths::directory_is_safe` already vouches for. Before each zsh shell pane starts: make the folder with mode 0700 if it is missing, refuse one that is a link, not ours or writable by others, and if the file is missing or different write it under a temporary name and rename it.

**What the file does,** in this order, at top level and never inside a function, so that a plain `typeset` in the person's `.zshenv` stays global:

1. Puts `ZDOTDIR` back from `STEG_ZDOTDIR`, or unsets it, and unsets `STEG_ZDOTDIR`.
2. If the shell is interactive, appends one function each to `preexec_functions` and `precmd_functions`.
3. Sources the person's `.zshenv` from the restored folder, if there is one, as its last act.

`preexec` sends `C`. `precmd` saves `$?` first, sends nothing if no command had started, and otherwise sends `D` with that code. Both run under `emulate -L zsh`, read their one flag as `${name-}` and use no array index, so `ksharrays` and `nounset` in the person's configuration cannot break them.

**Ctrl-Z.** A suspended command has not ended, so it must not show as failed. zsh reports it as 128 plus the stop signal, and macOS numbers those signals differently from Linux: Ctrl-Z gives 146 here, not 148 (tried with `/bin/zsh`). For 145, 146, 149 and 150 (macOS's SIGSTOP, SIGTSTP, SIGTTIN and SIGTTOU) `precmd` sends `D` with no code, which the kernel already takes as "back to idle" (`Pane::note_command_ended`). `fg` starts a new command and shows its real end. The cost: a program that itself exits with one of those codes shows no status.

**Tests,** in `crates/server/tests/zsh.rs`, on a real server and a real `/bin/zsh`, with a throwaway home:

- The status events for a command that waits, one that exits 0, one that exits 7 and an empty line, with an empty `.zshrc`; then again with `setopt ksharrays nounset` in it.
- Ctrl-Z on a waiting command: running, then no status, never failed; then `fg` and a normal end: running, then finished.
- The configuration loads the same. `.zshenv`, `.zprofile`, `.zshrc` and `.zlogin` each append their name, `ZDOTDIR` and `HISTFILE` to a file. The same shell is started on a pseudo-terminal without steg's variables, and the two files must be equal; `.zshrc` also sets an alias and a prompt, and the `.zshenv` a plain `typeset` variable, all read back at the prompt. Run with no `ZDOTDIR`, with one inherited from the login environment, and with one set by `.zshenv`.
- `.zprofile` and `.zlogin` run only in a login shell, which a steg pane's is not. The test above expects neither in a pane, and a second one starts `/bin/zsh -l` with the variables `zsh.rs` returns and expects all four, in order.
- With a plain file where steg's folder should be, the person's `.zshrc` still loads. With steg's file deleted between two panes, the second pane loads the configuration and shows a status.

Unit tests in `zsh.rs`: each reason to add nothing, the conditional `/etc/zshenv` line among them, and an inherited `ZDOTDIR` carried through, empty or not. Negative control, on the pull request: with step 1 of the file removed, the comparison fails.

Pictures: `typed-command-status.toml`, with a `.zshrc` that sets a prompt and an alias. Stills of the caption running, finished and failed after typed commands, the alias's output in view, and of an unselected tab's ring. `just test -p steg-server`, then `just check`.

### Step 22: The headless capture tool draws a scenario in dark
- delivers: R28

A scenario may say `appearance = "dark"` or `"light"`; without it, light, as now. GPUI's test platform always answers light (`window_appearance`, `gpui/src/platform/test/platform.rs`), so `AppWindow::new` takes one more parameter, a function that reads the appearance from the window, beside `reduce_motion`. Both places in `window.rs` that read it, at construction and in the change observer, go through it. `main.rs` passes the system's own; the tool passes the scenario's.

Proof: parser tests for dark, light, absent and an unknown word; a still of `caption-shown` in each, the dark one from a local edit that is not committed; `caption-shown` as committed still gives the same still as before. `just test -p steg-app`.

### Step 23: The sixteen terminal colours are the design's, in light and in dark
- delivers: R26, R27

Needs Step 22, for its pictures. One task: the three crates change together, and no part shows anything alone.

- **sdk:** `CellStyle` gains `fg_ansi`, `bg_ansi` and `underline_ansi`, each `Option<u8>` with `#[serde(default, skip_serializing_if = "Option::is_none")]`. The RGB fields stay as they are, always filled. A number above 15 is treated as absent.
- **kernel:** `resolved_cell_style` also takes the engine's default palette (`default_color_palette`) and gives a number only for an index below 16 whose current entry equals its default. `screen`, `changes_since` and `page` all go through it. Runs still join only when the whole style is equal, so a number and the same colour by value do not join.
- **app:** one pure function turns a colour, its number and the theme into what is drawn; `to_text_run` uses it for all three. `run_key` hashes the colours as resolved, the default text colour included, in place of the RGB it was sent.
- **server:** no behaviour changes. `heavy_style()` (`runtime/input.rs`) fills the three fields.

**`MAX_PAGE_ROWS` stays 128.** The three fields add about 52 bytes to a run that fills every field, so the 322 bytes in its doc become about 374, and a full page of such runs crosses `MAX_PAYLOAD` at about 175 columns, not 203. `PAGE_REPLY_BUDGET` already trims by bytes. The task measures the number again and corrects the doc.

**Limits, stated and not fixed:**

- History the app has already fetched is not fetched again when a program uses OSC 4 or OSC 104. Those rows keep the colours they came with until they are dropped and asked for again. That is so today for OSC 4. The live screen is right at once.
- Blank cells after a row's last character are not sent (`push_cell` and `finish_row`), so a coloured background there is not drawn. This predates the slice. The scenario puts a character after every coloured blank it wants seen.

Tests:

- **sdk:** a style with no number fields, written out as JSON the way an older server sends it, decodes to no numbers; a style with numbers decodes in a copy of today's `CellStyle` kept in the test, standing for an older app, with the RGB intact; no numbers means no new keys.
- **kernel:** numbers 0, 7, 8 and 15 for text, background and underline, live and in a page; index 16 and up and a 24-bit colour give RGB only; OSC 4 on a colour already on the screen drops the number and gives the program's colour, and OSC 104 brings the number back.
- **app:** each of the sixteen, light and dark; inverse; a style with no number draws its RGB; the same run has a different key in light and in dark, and so does one in the default text colour. Negative control, on the pull request: with the key built from the sent RGB again, that test fails.

Pictures: `terminal-colours-light.toml` and `terminal-colours-dark.toml`, the same program in each: the sixteen as text and as background, one 24-bit colour, one of the 240 and one changed with OSC 4. `just test`, then `just check`.

### Step 24: What is typed right after switching tabs goes to the new tab
- delivers: R8

`focus_tab` and `new_tab` (`crates/app/src/window.rs`) change nothing here until the server answers, so keys typed in between go to the old tab. The hold that R30 needs covers this too, for little more, so it is built here first, where it can be used at once.

- **The hold:** `Attachment` gains one optional value: what was asked for, the request's tag, and what was typed since. It keeps keystrokes, pasted text and committed input-method text as they came, not as bytes, because a pane's own modes decide the bytes. `type_key`, `send_typed` and the paste arm of `on_key_down` add to it instead of sending.
- **While it is there** a pane's keys, caption buttons, dividers, presses and wheel do nothing. A button already held is let go first (`force_release_every_pane`), and a drag ends. The tab keys and the bar still work; a new request starts an empty hold.
- **It ends** when a re-read begun after the request is committed. If the tab asked for is then shown, everything held is sent in order to its current pane. If another is, it is discarded.
- **It must always end**, or the keyboard is dead. So it is also discarded when the request is refused, and when `abandon_cycle` stops retrying. Where `watching` is false no re-read follows a tab request, so nothing is held for one.
- **A re-read that is refused:** `handle_cycle_reply`'s error arm goes to `Idle` by itself today, past `abandon_cycle`, and would leave the hold in place. `NoSuchTarget`, which here means the open session is gone, still marks its panes closed, and now discards the hold. Any other error goes through `abandon_cycle`.

Splitting a pane has the same gap and is left alone: see Risks.

Proof: tests beside the ones for tab switching in `window.rs`, with no reply between asking and typing, for a click, a key and Cmd-T: nothing goes to the old pane and all of it reaches the new one in order, a paste between two keys included; asking for the shown tab sends it there; a refused request, and a re-read refused with another error until the retries stop, each discard it, and the next key reaches the old pane; a re-read refused with `NoSuchTarget` discards it too. `tab-by-key.toml` and `tab-new-by-key.toml` still pass. `just test`.

### Step 25: See every session and switch between them
- delivers: R29, R30, R31

Needs Step 24's hold.

**Following every session**

- `startup.rs`: `event.watch` asks for `all`, and `Attached` carries the `session.list` it already reads.
- A cycle asks `session.list` where it asked `session.show`, for the session wanted: the one asked for, else the open one. `Reconciliation` carries that session's id. A cycle that ends with another session wanted lets go what it attached and runs again.
- `session.created` and `session.closed` start a cycle. An event naming another session does not, nor does a status from a pane not in `Attachment::tabs`; neither repaints. `caption::apply` still keeps those panes' records true, for when their session is opened.

**Switching**

- Asking sets Step 24's hold for a session and starts a cycle, or queues one behind the cycle under way. It does both whatever `watching` says: this cycle is the window's own and waits for no event, so without the hold keys would reach the old session. `switch_tab` takes the session too, and sets `session_id`, the tabs and every target in its one step. No `*.focus` is sent.
- A switch fails when the session asked for is not in the list, when its `tab.list` is refused with `NoSuchTarget` (it ended in between), or when `abandon_cycle` stops retrying, any other error included. All three take one path: the hold is discarded, the request is forgotten, and a cycle starts for the open session. That cycle is what finds out if the open session ended meanwhile.
- `handle_cycle_reply`'s error arm therefore looks at which session its cycle was for. Panes are marked closed, and `session_ended` set, only when the **open** session is the one gone: missing from `session.list`, or `NoSuchTarget` to its own `tab.list`. The session asked for ending never touches the old one's live panes.
- Keys: Cmd-Ctrl-Up for the previous session, Cmd-Ctrl-Down for the next, round at the ends, never repeating. Arrows arrive the same whatever the keyboard layout; Cmd-Option-arrows already move between panes.

**Drawing**

- `sessions.rs` holds what is decided without a window: a session's name (its label, else its position), which is previous and next, and which chips are drawn and at what length.
- `steg-ui` gains the session chip (`project/Molecules.dc.html`, "Session chip"). The open name is the track's first item, 12px either side at weight 600 (`project/App.dc.html`, `{{openName}}`). `track_room` in `tabs.rs` loses the measured width of the name and the chips.
- A name is cut with an ellipsis at `tab.width`'s 240px. The design gives no limit, and one long label would fill the bar.
- The frame's `Theme` is made with `Theme::new` from the open session's colour, one of five `Theme` methods.

**Capture tool:** `"$last_session"` as a call's target, and `expect_shown_session = { sessions, shown }`, which waits as `expect_shown_tab` does.

Proof: unit tests of `sessions.rs` and of the five colours in light and dark; in `window.rs`, R30's tests for a click and a key, two switches in a row, a cycle in flight for the old session, no focus request sent, and events of another session starting nothing. Each way a switch fails has its own: not in the list; `NoSuchTarget` to `tab.list`; another error until the retries stop. In each the old panes are not marked closed, what was held goes nowhere, and the next key reaches the old pane. One more has the open session gone, and its panes are marked closed. R30's test for a click runs with `watching` false as well. Stills from `sessions-at-rest.toml` (one session, then three, then one closed, by calls), `sessions-short-of-room.toml`, and `session-switch.toml` (click a chip, a key at once with no `wait_ms`, back by key). `just check`.

### Step 26: Make a session from the window
- delivers: R32

Needs Step 25. Cmd-N and a "+" after the last chip (`icon_button`, as for a new tab) send `session.new` with the first `scratch-<n>` no session has, and start a hold. The reply's id is then asked for as in Step 25, keeping what was typed. A refusal discards it. While one is unanswered, another does nothing, so two are never given one name.

`an_unlisted_cmd_key_does_nothing` in `actions.rs` uses Cmd-N as its example and takes another key.

Proof: unit tests of the name chosen, of typing straight after Cmd-N, and of a refusal; `session-new.toml`, by key and by click, with `expect_shown_session` and `stills = false`, since it runs the login shell. The picture of the "+" is `sessions-at-rest.toml`'s.

### Step 27: When the open session ends, the window says so
- delivers: R33

Needs Step 26.

- A cycle that finds no open session, and none asked for, drops its panes and tabs and keeps its name. With a switch under way the window waits for it: if it succeeds nothing is said, and **if it fails, Step 25's re-read finds the old session gone and this state is shown, never a dead pane**.
- **The panic:** `handle_pane_attach_reply` takes the font's measurements from a pane already held, and panics when there is none. They move to `Attachment`, measured once at the first attach, and `smallest_pane` reads them there too.
- With no session open, only Cmd-N, "New session", the "+", the chips and the session keys act. Next goes to the first session, previous to the last. Opening one starts a hold; anything else typed goes nowhere.
- `empty.rs` draws it: R33's words, by whether any session is left, and the button. `steg-ui` gains the button and the key cap (`project/Atoms.dc.html`, cards 03 and 04). The track is not drawn; the chips and the "+" stay.
- `session_ended` stays for a lost connection only.

Proof: tests that a typed key and Cmd-T send nothing here; that opening a session from here attaches it, which panics without the move; that a session ending mid-switch gives the new session, or this state when the switch then fails. Stills from `session-ended.toml`: others left, then none left, by calls. "New session" is clicked in `session-new.toml`. `just check`, then the owner's app is rebuilt.

### Step 28: Go to any pane from the palette
- delivers: R34, R35

**One place owns the keyboard.** `Attachment` gains `palette: Option<Palette>`. It goes with the attachment, so a lost connection closes it, and it cannot open while connecting. `palette.rs` holds it and everything decided without a window: what is typed, the rows, their order, the match, the selection.

- **Everything that reaches a pane asks it first**, in `Phase` (`window.rs`), where it can be tested with no window: `type_key`, `send_typed`, `paste`, `act`, `act_on_tabs`, `act_on_sessions`, `new_tab`, `new_session`, `text_to_copy`, `click_in_bar`, `click_in_caption`, `press`, `scroll`, and the move and release of a button. `on_key_down` gives a key to the palette before `action_for`. `send_typed` still delivers a hold's typing once its pane is drawn: only new typing is stopped.
- **Opening** sends no request it waits for. It lets go of a held button and a dragged border, as `start_hold` does. `TypingTarget` gains whether the palette is open, so `minding_composition` ends a composition begun in a pane.
- **Its own keys:** text, Backspace, Up and Down, Return, Escape, Cmd-V (the first line pasted), Cmd-P. The caret stays at the end. Any other key does nothing. While `ImeState` is composing, Escape is the input method's.
- **A spent key:** a flag set whenever the palette opens or closes makes `on_key_down` ignore a key with `is_held`, until one without it arrives. That covers Return, Escape and Cmd-P.

**The rows.** On opening, `tab.list` for each session and then `pane.list` for each tab, a few at a time as `send_pane_lists` does, since more than the writer's queue holds reads as a lost connection. Their answers fill the palette's own list, not `Attachment::records`, and are dropped if it has closed. The selection is the first row until it is moved, then stays on its pane as rows arrive. "Recent" is a list of panes on the attachment, moved to the front when a cycle commits and when `focus_pane` is called.

**Choosing** the current pane only closes the palette. A pane of the shown tab is `focus_pane`. For any other, `pane.focus` is sent and then a hold and a cycle of the window's own start, as `show_session` does, whatever `watching` says, for that pane's session even when it is the open one. A new `Wanted::Pane` ends the hold: typing is sent only if that pane is then the current one, else discarded. A refused `pane.focus` discards it and forgets the session asked for. Every failure takes Step 25's path.

**Drawing.** `steg-ui` gains the group label, the palette's row, input and empty result, the organism that holds them over the scrim, and the three icons they and the button use. Sizes are in `foundations` already (`PALETTE`, `PALETTE_INPUT`, `surface_overlay`, `scrim`), but for what `project/App.dc.html`, `{{pal.on}}`, draws. The list scrolls to keep the selection in view. The button is at the bar's right end, and `bar_room` and `chips_room` (`tabs.rs`) lose its width. `empty.rs` gains the "Cmd-P" line. The footer says only "go to".

**Capture tool:** `expect_palette = { typed, rows }` (or `false`), which waits as `expect_shown_tab` does.

Proof: in `palette.rs`, the rows, order, match and selection. In `window.rs`, with the server silent: each kind of input with the palette open writes nothing to a pane; each way of closing it, at rest, typed into, with nothing matching and still reading; Return and Escape held after closing write nothing; choosing a pane in the shown tab, another tab and another session, each followed at once by typing, with `watching` true and false; a chosen pane that has gone, where the next key reaches the old pane. Stills from `palette-go-to.toml` (by key and by click: at rest, narrowed, nothing matching) and `palette-go-to-dark.toml`. `just check`.

### Step 29: Run any action from the palette
- delivers: R36

Needs Step 28. The match in `action_for` (`actions.rs`) becomes one table of key, action and title, read by both the keyboard and the palette. The nine tab digits have no title. Cmd-P and Shift-Cmd-P are not in it: they open the palette itself. `on_key_down`'s match on an action moves to a function the palette calls too, after it has closed. "Tab: Close" is the one row with no key, and calls `close_tab` for the shown tab. The footer gains "> actions".

Titles, in order: "Pane: Split right", "Pane: Split down", "Pane: Close", "Pane: Go left", "right", "up" and "down", "Pane: Copy", "Pane: Paste", "Tab: New", "Tab: Close", "Tab: Previous", "Tab: Next", "Session: New", "Session: Previous", "Session: Next".

Proof: a test that every entry of the table but the digits is listed with its key; one that each row sends what its key or button sends; ">" typed, and Backspace over it. `palette-actions.toml` splits a pane from the palette, with a still. `just check`.

### Step 30: A pane's record says whether closing it would be refused
- delivers: R40

Needs nothing before it. `PaneRecord` gains `blocks_close: Option<bool>`, absent when `None` in both directions, and `pane_fields` describes it. `record_for` leaves it `None`. `Runtime::handle` gains an arm for `pane.list` and `pane.show`: under its one lock it calls `dispatch_raw`, fills each record from `pane_blocks_close` and answers. `api.call` is resolved before that match, so it gets the field too. The tree of `event.watch` leaves it out. `steg pane list` and `steg pane show` print every described field, so they gain it as yes or no.

Proof: in `crates/server/tests/runtime.rs`, the field compared with what a plain close then does, for the five cases R40 names; in `record.rs`, a record without the field decodes as `None`. `just check`.

### Step 31: Closing a pane or a tab that is running asks first
- delivers: R37

Needs Steps 29 and 30.

- **From refusal to question:** `Attachment` keeps the tag and target of each close sent. On `ProgramRunning` it reads `pane.list` for that tab; when that answers, the question opens, unless the palette is open by then, and the close is forgotten either way. `NoSuchTarget` to the reading means it has gone: no question. Any other error is a server that did not say.
- **The question** is a state of `Palette`, so Step 28's rules hold: the flag for a spent key is set as it opens. Its two rows are not filtered, and text and Cmd-V do nothing. Backspace goes to the actions, as the design's input says, which closes nothing. `pane.closed`, `tab.closed` or `session.closed` for its target closes it.
- **`closing.rs`** turns the records into what is running, what is unknown, the words, and whether to force. Only "nothing is running" sends the close without force, and that close is kept like any other, so a refusal reads and asks again.

Proof: the words in `closing.rs`, for each case R37 names, with the field and without. In `window.rs`, R37's tests: keeping sends nothing; "Close anyway" sends one forced close, of that target; Cmd-W, Cmd-P, the refusal, Down, Return; "Pane: Close" with Return held; "Nothing is running in it now", confirmed without force, refused, and asked again. `close-asks-first.toml` closes a tab running `sleep`, kept and then closed, with a still. `just check`.

### Step 32: End a session from the window
- delivers: R38

Needs Step 31. "Session: End" is a row with no key that opens the question in place, for the open session, before anything is read. `tab.list` and each `pane.list` fill in the tab count and the footer. Until all have answered, or if one fails, it says "Programs may be running in it". `closing.rs` gains the words that count. "End it" sends `session.close`, forced by the same rule; a refusal reads and asks again. Step 27 draws what follows.

Proof: R38's tests, in the same two files; one that "End it" before the reading is forced, and that Return held from the list answers nothing. `session-end.toml`, with a still. `just check`.

### Step 33: The palette lists what it can do
- delivers: R39

Needs Step 29. "?" typed first lists the three rows, and Return puts the palette in that mode. The footer gains "? help".

Proof: a test of the three rows, where each leads, and Backspace; a still from `palette-help.toml`. `just check`, then the owner's app is rebuilt.

### Step 34: The server finds text in a pane
- delivers: R44

Needs nothing before it. `pane.find` follows `pane.page`'s path: described in `methods/pane.rs`, resolved in `dispatch/pane.rs`, then a `PaneCommand::Find` sent to the pane's thread with the server's lock released, as `page_and_dispatch` does.

- **Asked:** a pane, a text (1 to 256 characters), and optionally a position (epoch, offset, column) to search before; without one, from the newest row.
- **Answered**, one of three: the matches, newest first, each from a row and column to a row and column, with the position to go on from or none; the position is gone (another epoch, or pruned); the alternate screen is up.
- **A match** begins and ends at a cell's edge. Both sides are compared by `char::to_lowercase`, one cell at a time, so columns are counted in cells and never in folded letters. Every place the text begins counts, overlapping or not, so that parts agree without knowing of each other. Blank cells are spaces up to a row's last text. A wrapped row runs on into the next.
- **A part** is a fixed number of cells, and can stop inside a row. A match belongs to the part it begins in; reading runs past that part's newer end by no more than the text's own length.
- **Reading:** one `grid_ref` for each row, then along the row from it, through the addition to the binding below. If the time of a part still differs between the two ends of 10,000 rows, step by row inside a page as well.
- **The limit** is chosen from release-build times at 10,000 rows of 80 and of 1,000 columns, at both ends, posted on the pull request. Aim for a part within a few milliseconds.

**The addition to the vendored binding**, `third_party/ghostty-vt-patched`, whose references cannot step along a row:

- **`RowRef`** in `screen.rs`. `RowRef::new(&Terminal, Point)` makes the one `grid_ref` and reads `cols()` from that same terminal. It keeps the width and the terminal's borrow, so neither can change under it nor come from another terminal. `at_column(column)` gives the `GridRef` with only x changed, and `Error::InvalidValue` for a column at or past the width. That check is the safety: a `GridRef` holds no width, and the engine only asserts the column, so a bad one would read out of bounds.
- **The patch file:** `row-ref.patch`, the unified diff of `screen.rs` from the pristine 0.8.0 file, committed beside `semantic-prompt.patch`.
- **The changed-file notices** (Apache 2.0, section 4): one at the top of `screen.rs`, and `terminal.rs`'s own corrected, since it says every other file is unmodified. That changes `terminal.rs`, so `semantic-prompt.patch` is made again.
- **`third_party/README.md`**, "ghostty-vt-patched": two files and two patches where it says one; the second patch, its notice and what dropping it takes; and the re-verify steps for both files, with `diff -rq` expected to name both. The steps are run as written, and their output is posted on the pull request.

Proof: a kernel test that `at_column` gives the last column and refuses the width itself, `u16::MAX`, and, after the terminal is made narrower, a column that used to be inside (the vendored crate's own tests are not run here); R44's cases in `crates/kernel/src/find.rs`, among them `İ`, "e" with a combining accent, wide characters at a wrap, and a text lying across two parts; in `pane_find.rs`, the walk over 10,000 rows, over rows of 1,000 columns and over one line of thousands of rows, each match found once and no part over the limit; input sent between two parts written before the second is answered; an ended pane; a position pruned between two parts. `just check`.

### Step 35: Find text in the current pane
- delivers: R41, R42, R43

Needs Step 34. `find.rs` holds everything decided without a window: the text, the place, the matches, the choice, the steps, the words of the count, and what to ask next.

**The field's keyboard.** `Attachment` gains `find: Option<Find>`, beside `palette`. Every function in `Phase` that asks whether the palette is open asks about the field too, before it asks about a hold: `type_key`, `send_typed`, `paste`, `act`, `act_on_tabs`, `act_on_sessions`, `new_tab`, `new_session`, `text_to_copy`, `click_in_bar`, `click_in_caption`, `press`. `TypingTarget` gains it, so a composition begun in the pane ends. What differs from the palette is R42's: a shortcut or a click elsewhere closes the field first and then acts, and copying, selecting and the wheel in its own pane still work. The palette's `spent_key` covers Cmd-F, Escape and Return.

**Which pane it is in** is always the current one, never stored as a choice of its own:

- During a hold it is in none yet: it takes text and asks nothing. `settle_hold` sends the hold's own typing, then the field takes the pane shown.
- **When the switch fails**, the hold's typing is discarded as now, and the field takes the pane that stays, with its text. Every way a hold ends (listed on `Hold`) goes through one function that does this.
- When a commit changes the current pane, the field takes the new one and searches again. `session_ended` and a lost connection drop it.

**The place** is the row at the bottom of the view when the field took the pane. Every search starts from it, also after the text is edited.

- It is gone when its epoch ends **or when output pushes it out of the scrollback** (it is older than `oldest_row`), and when the server answers that the position is gone. Then the bottom of the view at that moment replaces it. A search still running starts again from there; a finished one keeps its matches and its current one, if that is still kept.
- **Order of asking:** from just after the place towards older rows, until 1,000 matches or the oldest row; then from the newest row down to the place, keeping the 1,000 nearest to it. So the first match above to arrive is the right one and is chosen at once. If there is none, nothing is chosen and the view does not move until the rows below have all been read.

**Asking:** `Writer::call`, one at a time, each answer matched to the search that asked. Changing the text starts a new search once the request that is out is answered. An empty field asks nothing. **The field holds at most 256 characters**, `pane.find`'s own limit, read from one constant in the sdk: typing, pasting and input-method text past it are cut. So the window's own request is always well formed, and `BadRequest` can only mean a server without the method.

**Going to a match:** if it is not in view, the view is put with it in the middle. `Scrollback` gains a jump: when the rows wanted do not touch those held, it drops them and asks for the page around the match.

**Drawing:** `pane_caption.rs` gains the searching state, at the sizes in `project/States.dc.html`, "Search in a pane"; `icon.rs` the down chevron. In a caption too narrow for all of it, the title gives way first and the close button never does. `paint_grid` fills the matches in view after the selection; the current one's text is drawn in the ground colour. `TABLE` gains "Pane: Find…", Cmd-F. The input method's candidates sit at the field, as `input_bounds` does for the palette.

Until Step 36, only what was there when the text was typed is searched.

Proof: in `find.rs`, the choice, steps, wrap, limits and every text of the count; no choice before the rows above have been read, nor, with none above, before all below have; more than 1,000 matches below the view, which does not jump down; a second letter after the view has moved; **the place pushed out by output, during a search and after one, and lost to a change of width**. In `scrollback.rs`, a jump thousands of rows back drawn after one answer. In `window.rs`, with the server silent, R42's list: each kind of input, each way to close in each state of the count, held Return and Escape, the pane closed and the focus moved from outside, Cmd-F during a tab switch and during a session switch, **and a session switch that fails, after which the field in the old pane holds the text and no pane has been sent any of it**; text past 256 characters, typed and pasted, is cut and still searched, and never reads "needs a newer server"; ten letters leave one request out, and a late answer is ignored. `find.toml` finds text in scrollback, steps both ways and closes; `find-dark.toml`; stills of both. `just check`.

### Step 36: Find keeps up with new output
- delivers: R41

Needs Step 35. After an update, and once a search is done, the rows from the top of the live screen as it was last searched to the newest row are asked about again, and their matches replaced together when the last part has answered. One such pass at a time, and none sooner than 100 ms after the last, so a busy program is not read without pause. Matches in pruned rows are dropped. The current match stays current by its position; if it is no longer there, the nearest one above takes its place, else the nearest below, and the view does not move.

Proof: in `find.rs`, output that adds a match, that overwrites the current one on the live screen, that prunes it, and that changes nothing; a busy pane, where passes keep to one request and the interval; the view unmoved in each. `just check`, then the owner's app is rebuilt.

### Step 37: One strip at the top of the window
- delivers: R45, R46, R47, R48

Needs nothing that is not on `main`.

**The window** (`run`, `window.rs`) opens with `appears_transparent`, `app_owns_titlebar_drag` and a `traffic_light_position` of 14px across and 12px down, right for a button 16px high. Once it is open, the real height is read from the window's own close button (`NSApplication::windows`, then `standardWindowButton`, both safe in `objc2-app-kit`, which gains the features they need), and `Window::set_traffic_light_position` puts the lights at `(40 - height) / 2`. If no button is found the first position stays.

**Moving and double click.** New, `strip.rs`: what a press on the bar has begun, decided without a window.

- A press is on empty bar when no control took it: `watched` marks a control held before the bar's own listener runs. What is hovered is not asked, since it can be out of date.
- The first movement with the left button still down asks for a move, once. The movement is heard by the window, not the strip, so a quick drag that has already left the strip counts.
- **The pending drag is cleared** on any mouse up, on a press anywhere else, when the move starts (macOS keeps that mouse up for itself), and by a movement with no button down.
- A double click counts only when both presses began on empty bar. Closing the last tab with two quick clicks puts the second on empty bar, and it must not zoom the window.
- `AppWindow::new` takes what carries out a move or a double click as an argument, as it takes `reduce_motion`. `run` passes the real calls and tests a record, since GPUI's test window panics when asked to move.

`placeholder` gains the same strip.

**Room.** `tabs.rs` takes the strip's left edge, 86px or, when `Window::is_fullscreen`, 6px, into `bar_room`, `chips_room` and `render`. `smallest_window` (`divider.rs`) becomes 350px wide. The open name is cut to what leaves one 72px tab, and to no less than 72px.

**Chips no longer push the bar over its edge.** `Measured::arrange` (`sessions.rs`) lets chips have half the room even when that leaves less than one 72px tab, and the tab is then drawn at 72px all the same. Chips get half only as far as one 72px tab still fits; the rest are not drawn, as C-sessions has it.

**Leaving full screen.** GPUI draws after a change of size, but tells nobody when the transition ends (`window_did_exit_fullscreen`, `crates/gpui_macos/src/window.rs`), and nothing there shows that the last change of size comes after `is_fullscreen` turns false. So `observe_window_bounds` starts a watch: for two seconds after the last change of size it compares `is_fullscreen` with what was last drawn, every 100 ms, and asks for a draw only when they differ. One watch at a time, and none at rest.

**Scenarios:** every point on the bar left of its empty space moves 80px right, and the comments that give one: `tab-clicked`, `tab-closed-by-mouse`, `tab-new-by-mouse`, `session-new`, `session-switch`, `close-asks-first`. `sessions-short-of-room.toml` says no tab is narrower than usual, which 80px less may end; correct it to what is drawn.

Proof: in `strip.rs`, a move asked for once; none after a mouse up, a press elsewhere or a movement with no button; a double click; and two presses of which either was on a control. In `window.rs`, through the window's own events: a drag and a double click on empty bar and on the name, attached, connecting and disconnected; on a tab, a chip and each button nothing is asked for; a quick drag that leaves the strip in one movement; no program is sent anything; a window whose full screen ends after its last change of size is drawn again with the room. In `tabs.rs` and `sessions.rs`, R48's sums at 900px and at every width from 350px to 450px, **with none, one and five other sessions**, a short and a 240px name, one tab and twenty, in and out of full screen: nothing passes the right edge. The test with five sessions fails without the change to `arrange`. Stills of `sessions-at-rest.toml`, `sessions-short-of-room.toml`, `session-ended.toml` and `tab-clicked.toml`. `just check`, then the owner's app is rebuilt and C-title-bar's list goes to the owner.

### Step 38: The server runs an ended pane's command again
- delivers: R50, R52

Needs nothing that is not on `main`. The server's part of R50.

**The method.** `pane.start` (`description/methods/pane.rs`) takes the target and an optional `run`, and answers with nothing; doc-2's section 8 gains its row. A new function in `runtime/start.rs` does all of it under the one state lock:

1. Refuse with `ProgramRunning` when the pane is running, or `run` is not its latest run; the message says which, and the code's summary says both.
2. Refuse with `ProgramFailed` when the starting directory, `Program::cwd` and never `Pane::cwd`, is gone.
3. `launch_spec` with the pane's present size, then `PaneHandle::restart`. If it fails the tree is untouched.
4. `Tree::restart_program`, which also clears the pane's title and reported folder. Then `pane.status_changed`, and `pane.title_changed` and `pane.cwd_changed` where those changed.

**A fast program's exit comes after its restart, in both places it is recorded.**

- In the tree: the control thread needs the same lock to record an exit, so it waits for step 4.
- In the pane's worker: `PaneHandle::restart` starts the relay thread before it sends `Resume`, so a quick exit can be queued first, and `Resume` then marks a dead program as running for good. The relay must read nothing until `Resume` has been sent.

**Runs are numbered** from 1. The kernel's `Pane` and the pane's worker each count, at the start and at each restart. The worker puts its number in the attach answer with the snapshot, so the two agree, and `PaneAttached` gains `run`, absent from an older server.

**What the last run left** is cleared by the worker on `Resume`, before any new output, in a new `Terminal` method: an unfinished sequence is ended, then the alternate screen, modes, keyboard protocol, scroll region, character set, style, cursor, title, folder and any palette or colour the program set. `Terminal::reset` cannot do it, as it clears the scrollback too. The cursor then goes to the first empty line under the last row with text. `Front` starts afresh, so an old title is not reported again.

Proof: in `pane_start.rs`, a second run's output under the first's, its size, and its starting directory after a run that reported another by OSC 7; the title and folder gone from the record; `true` run fifty times over, each ending as ended with its own run number; two requests naming one ending, the second refused while the new run lasts and after it; a missing directory and a missing program, each leaving the pane ended with its output; a shell pane refused. In the kernel, a terminal left in the alternate screen, in the middle of a sequence, with every mode on, compared with a new one. A worker test that holds `Resume` back while the program ends, which fails without the relay's wait. The command line's statuses and `--run`. `just check`.

### Step 39: Return runs an ended program again
- delivers: R49, R50, R51

Needs Step 38.

**The words.** `describe_end` gives one or two lines. **`place_end_words` is given how many**, and makes room for them all: the last fit with an empty line is `output + 1 + lines`, and a full pane gives up two rows, not one. Its table of cases is redone for two lines, for one, and for a pane one row high, where the first line stays.

**Whether a Return counts** is decided in a new `ended.rs`, without a window, from the app's `Clock`. Each pane's `AttachedState` holds:

- when the offer was first drawn, cleared by any key press and whenever it is not drawn (scrolled away, another tab, the palette open);
- whether a line of typed text is open. Text by key, paste or input method opens it; Return, Ctrl-C, Ctrl-D and Ctrl-U close it, the last three without using up the next Return. Text typed on the alternate screen while the program runs does not open one. **Once the program has ended text always does**, whichever screen it died on.

`on_key_down` asks it after the spent key, the palette, the find field and the bound shortcuts, and never when a hold is on or a composition is open. A repeat never counts. No other path, `send_to_current_pane` among them, can run anything. With the offer scrolled away, Return resets the view.

**The answer.** The request names the run of the pane's attachment. One at a time for each pane.

- Granted, or `ProgramRunning`: the pane is attached to again, in the reconciliation there is, by letting `decide_new_leaves_to_attach` name an ended pane that is known to have run since. Its old state stays drawn until the new one replaces it.
- `ProgramFailed`: "could not run it". An unknown method, or an attachment with no run number: "needs a newer server".
- `pane.status_changed` to running, for any ended pane this window holds, does the same as granted, whoever asked. If the new run is over by then, its attachment says so and carries its own number.

Proof: in `ended.rs` and `window.rs`, each case of R51 sends nothing: `ls` typed before the end, after it, and across it, then a pause and Return; the Return after that sends one. `ls`, then each of Ctrl-C, Ctrl-D and Ctrl-U, a pause and Return sends one. `q` typed on the alternate screen, then the end, a pause and Return sends one; `q` typed after a program died there, then Return, sends none. Each answer above, a second window's run, and Cmd-W on an ended pane. Stills of `ended-program.toml`, in dark too, and of `run-again.toml`, which ends, runs again and ends. `just check`, then the owner's app is rebuilt.

### Step 40: Tooltips that name a button and its shortcut
- delivers: R53, R54

Needs nothing that is not on `main`.

**The atom.** `atoms/tooltip.rs` in steg-ui draws a text at an opacity, with card 08's sizes. It has no listener, so GPUI gives it no hitbox and what is under it gets the pointer. It goes in the gallery. `fill.rs` lends it its easing curve.

**What is decided without a window** is in a new `tooltip.rs`:

- **The buttons and their words**, one name for each of R53's. The shortcut comes from the entry in `actions.rs` with the button's action; the palette's from `palette::KEYS`; "↵" and "esc" are written here.
- **The state.** One button is waiting, shown or spent, and beside it one tooltip may be fading out. So a new wait never depends on the last fade. Anything of R54's that ends it at once clears both and leaves the button spent until the pointer has left. A pointer that leaves during the fade in fades out from the opacity reached.
- **The place**, from the button's rectangle, the text's width and the window's size.

**In the window.**

- `watched` (`pointer.rs`) also reports its button's rectangle. A tab's close button, not tracked today, reports the pointer and its rectangle from `tab.rs`.
- **The pointer has left when it is outside that rectangle**, not when GPUI's hover ends: a press can end the hover of a button the pointer is still on, and the tooltip would come back after the click. **A `MouseExitEvent` is leaving too**, whether waiting or shown: a fast pointer can leave the window with no last move, and GPUI keeps the old position, which is still inside the rectangle. That position is not read again until the next move.
- The wait is a `background_executor` timer kept in the window, as `find_rest` is, and dropping it ends it. Time is that executor's, as in `fill.rs`. Frames are asked for only during a fade.
- Presses and scrolls are heard in the capture phase anywhere in the window, as the open palette hears them today, and key presses in the capture phase on the window's container. An inactive window, an open palette and a button no longer drawn are seen at each draw.
- It is drawn last, on the window's container: a pane clips what is drawn inside it.

Proof: in `tooltip.rs`, each button's text; the place at each edge, and for every button's width in a window 350px wide; each move between the states. In `window.rs`, through the window's own events: nothing at 490ms and the tooltip at 500ms; each ending of R54 while waiting, shown and fading; no tooltip after a click until the pointer has left and returned; a `MouseExitEvent` with no move before it, which ends the wait, and fades out a tooltip that is shown, with neither coming back at a later draw; a fade out of 120ms, and none with Reduce Motion; the next button's tooltip half a second after the pointer reaches it, during the last one's fade; a click through a tooltip, shown and fading, reaching the button or pane under it; no frame asked for while one is only shown. Stills of `tooltip.toml` and `tooltip-dark.toml`, with a button in the bar and one in a header, and a recording of `tooltip-fades.toml`, in and out. `just check`, then the owner's app is rebuilt.

### Step 41: Many tabs scroll in the bar
- delivers: R55, R56

Needs nothing that is not on `main`.

**The row's place** is decided without a window, in `tabs.rs`, beside `HeldWidth`: how far the row is scrolled, and the tab and session it last showed. At each draw it takes the count, the width, the room, the current tab's place and whether the pointer is over the bar:

- It is kept between the first tab and the last.
- The current tab is brought whole into view, by the shortest way, when it or the session has changed, and always when the pointer is not over the bar.

`barful` goes. `HeldWidth::share` counts every tab.

**Drawing.** The tabs go in a box as wide as their room, or as the tabs if that is less, which clips them. The name and the "+" stay outside it in the track. The box hears the scroll: sideways, or up and down when there is nothing sideways.

**Whose scroll it is.** macOS goes on sending a scroll after the fingers have left. The rest of one that began over the bar must not scroll a pane the pointer has moved to, nor a pane's move the tabs. `palette_scrolled` (`window.rs`) already does this for the palette, with `SCROLL_GAP`. It becomes one record of when the last scroll was heard and whose it is: the palette's, the bar's or the panes'. One that goes on, with less than `SCROLL_GAP` since the last and no new start, stays its owner's, and anywhere else it is dropped. The whole strip counts as the bar. From one pane to another nothing changes (R9). When the current tab changes during the bar's own scroll, the rest of that scroll is dropped too, or it would take the tab out of view again.

**The highlight.** When the row has moved, `tab_pointer` is set from where the pointer is and the tabs' new places, since GPUI says nothing until the pointer moves.

**doc-10**'s open question on more tabs than fit loses that part: the design has them scroll. The rest of it stays.

Proof: in `tabs.rs`, R55's sums and each case of R56. In `window.rs`, through the window's own events:

- a scroll each way, and one past each end; a click on a tab that was out of view, and on a cut one;
- the current tab changed by key, by click and by the server, and a new tab, each whole in view, during a scroll too; two tabs closed after a scroll, with the row staying; the pointer leaving the bar and the window; a narrower window;
- a scroll under a pointer at rest, then a click that closes the tab now under it; a double click on a cut tab, which closes nothing;
- **a scroll that goes on as the pointer crosses from the bar to a pane, and from a pane to the bar:** the one it reaches does not move, at 149ms after the last event and at each one after that. A new start, or 150ms without one, moves it. The palette's own tests still pass. Both crossings fail without the change, and the pull request shows that.

Stills of `tabs-scroll.toml` and `tabs-scroll-dark.toml`: twelve tabs, at rest, scrolled, and after a key chooses a tab out of view. `just check`, then the owner's app is rebuilt.

### Step 42: Choose a session's colour, from the palette or the command line
- delivers: R57, R58

Needs nothing that is not on `main`.

**Server and sdk.** `session.set` gains `colour`, a `Choice` of the five words, and the command line's `--colour` comes from that. `set` checks the label before it applies either. `session.changed` (id, label, colour) joins `TreeEvent` and the description's events. The runtime reads the session's label and colour before and after `session.set` and `session.unset`, under the lock it already holds, and sends the event only when one differs, to those watching that session or all of them.

**The window.** `session.changed` counts in `qualifies_for_reconciliation` for any session, since a chip shows a name. The other places that match on every event gain an arm that does nothing.

**The palette.** `Entry` for "Session: Set colour…", listed after "Session: Next". The step is a state beside `Asking`: the session it is for, what is typed, and whether it waits for an answer or was refused. While it waits, only Escape and a click outside do anything, so Return held or pressed twice sends one request. A refusal is worded by its code: the five words are always valid, so `BadRequest` means a server without the parameter, "needs a newer server"; anything else is "could not set it". `NoSuchTarget`, or the session's end, closes the palette. An answer that comes after the palette was closed or opened again changes nothing in it.

**steg-ui.** The swatch (`Atoms.dc.html`, card 06), in the gallery; a chip with typing after it in the palette's input; a row that starts with a swatch, in the weight of a place.

**The specs**, in the same pull request:

- doc-2: the property rule in section 5 ("and in M2 `--colour`") says `--colour`, which only `set` accepts, since a session always has one; section 8 gives `session set` a row of its own with `--label` and `--colour`; "Later releases add" loses it.
- doc-8 R38's list of events gains a session's label or colour changed.

No decision record changes: decision-8 already has the five colours in M1.

Proof:

- **Server** (`crates/server/tests/dispatch/session.rs`, `events.rs`): each colour, read back by `session.show`; an unknown word; a refused label beside a good colour, with neither applied; the event at two clients, for a label, a colour and an unset label; none for a request that changes nothing.
- **An old server refuses the new parameter:** a test in `crates/sdk/src/description/request.rs` that `session.set` with `colour`, checked against a description whose `session.set` lacks it, is `BadRequest`. A window test then gives that answer to a choice: the palette stays and says "needs a newer server".
- **Command line:** `steg session set --colour pink`, and `--colour red` exiting with status 2.
- **Palette and window:** the rows, the match, the words and Backspace in `palette.rs`; in `window.rs`, a choice by key and by click, two quick Returns sending one request, each refusal, Escape while waiting, the session ending during the step, no session open, no key reaching a pane, and the event redrawing the open session's colour and a chip's name.

Stills of `session-colour.toml` and `session-colour-dark.toml`: the step, narrowed, nothing matching, and the window after a choice, with a `session.show` readback. `just check`, then the owner's app and server are rebuilt.

### Step 43: The window's ground takes the session's colour
- delivers: R59

Needs Step 42, whose choice its stills show.

**The values** (R59's table) go in `foundations.json` with the passage each came from, and `just generate-foundations` writes them out. `Theme` then gives the ground as a gradient from the session's colour, and the two see-through fills. The colour mixed in is the dark form in both appearances, so `sessions::theme` passes it as well. `gpui::linear_gradient` draws it; its angle and stops are checked against the mock's `135deg` in a window that is not square.

**Each fill is painted once.** Today a pane's fill is painted by the pane, by the terminal over it and, for a pane that is not current, by its caption. See-through, they would add up. The pane keeps its fill and the other two paint none. The selected tab, the chips and the "New session" button take the same fills, as in the mock (`c.bg`, `c.raised`). The palette, tooltips and the find field stay opaque.

**The opaque values stay for sums:** `TerminalTheme`'s `bg` and `bg_inactive` still give inverse text, the letter under the cursor and the cursor's shades.

The empty window is violet; "connecting" and "disconnected" keep the plain ground.

Proof: a unit test of the ground and fills for each colour, light and dark. A unit test of contrast at the very corner, for each colour, on the ground and on both fills: at least 7:1 for the terminal's default text, 4.3:1 for secondary text and **2.9:1 for muted text**. A unit test that the terminal and the caption paint no fill of their own. Stills of `session-wash.toml` and `session-wash-dark.toml`: two panes in each of the five colours, and one with the palette open. One still sampled in the middle of each pane matches the fill painted once. `just check`, then the owner's app is rebuilt.

### Step 44: The theme, from the palette or the command line
- delivers: R60, R61

Needs nothing that is not on `main`. App and steg-ui only: the server already answers `setting.show` and `setting.set`, and sends `setting.changed` to every client that watches.

**Reading it.** `startup.rs` calls `setting.show` for `appearance` after `event.watch` and before it attaches to a pane. A refusal, or a value that is none of the three, is `system`; only a lost connection stops the opening, as for every other call there. Events that arrive meanwhile are kept already, and are applied after the value read.

**Drawing it.** `AppWindow` keeps two things: what macOS says, and what the setting says. Light or dark comes from both, in one function, and everything is drawn from its answer as now. The setting is the window's, not the attachment's, so it outlives a lost connection.

**Changing it.** `setting.changed` for `appearance` sets it. So does the answer to the window's own `setting.set`, for a server that sends no event, but only if no such event came after the request: otherwise a change made elsewhere in between would be undone. The window keeps that call's tag, not the palette, so it holds when Escape closed the palette first.

**The palette.**

- **Cmd-comma** joins `opened_by`: it opens the palette with ">settings" typed, or starts an open one afresh.
- **"Settings: Theme…"** comes last in `TABLE`, after "Session: End", where `project/App.dc.html` has it (`actions`). It has no key; its value is the row's `hint`, "follows macOS", "dark" or "light". It works with no session open.
- **The step** is a third beside the close's and the colour's. What it shares with the colour's (waiting, a refusal, its footer) is shared, not copied. "current" moves if the setting changes during the step.
- **The words for a refusal** differ from the colour's in one code: `NoSuchTarget` means the server does not know the setting, so it is "needs a newer server", as `BadRequest` is, and the palette stays.

**steg-ui.** The step's rows are the colour's without a swatch, in the same weight (`project/App.dc.html`, `row`: 600 unless given), with "current" at the far end.

What the design says was read on every page that draws it: `App.dc.html` (`app.pal.step === 'theme'`, `actions`, `pal.hints`), `States.dc.html` ("Settings"), `Organisms.dc.html` ("Command palette", "follow-up step"), `Molecules.dc.html` ("Palette row", "Palette input") and `Storyboards.dc.html` ("Help and settings"). They differ in two places. The footer is R61's choice. The action is "Settings: Theme…" in `App.dc.html` and has no "…" in `States.dc.html`; R61 takes the first, as "Session: Set colour…" does.

Proof:

- **Unit:** light or dark for each value under each macOS look, an unknown value included; in `palette.rs`, Cmd-comma, the row and its value, the three choices, the match, the words, Backspace and each refusal.
- **Window** (`attachment_tests/palette/theme.rs`): an event changes what is drawn; one that arrived during the opening is not lost; a change of macOS does nothing while pinned and is followed after `unset`; a choice by key and by click; two quick Returns send one request; a refusal; an answer with no event, also after Escape; an event between the request and its answer, which stands; a change from outside during the step; no session open; no key reaching a pane.
- **Opening:** a test in `startup.rs` that a refused `setting.show` still opens the window, as `system`.
- **Stills:** `theme.toml` and `theme-dark.toml` show the row, the step, nothing matching, and the window after a choice, with a `setting.show` readback. `theme-by-server-call.toml` sets and unsets it from outside, with a still of each.

The new action adds a row to every list of actions, so the counts in the scenarios that list them change: `palette-actions.toml`, `palette-actions-listed.toml`, `palette-help.toml`, `session-colour.toml`, `session-end.toml`, `session-wash.toml` and the dark ones. They are run again to see that they pass; their stills are not posted.

`just check`, then the owner's app is rebuilt. Their server need not be restarted.

### Step 45: The app opens the session last used
- delivers: R23

Needs nothing that is not on `main`. Step 19's test stays: it is the case with nothing remembered.

**Which server it was.** Identifiers start again from the same number in every server (`crates/kernel/src/ids.rs`), so a session's identifier alone says nothing after a restart. `ServerHello` gains `started`, the moment the server started in milliseconds since 1970. The runtime reads the clock once, as it is made, and `connection.rs` puts it in every reply to a hello. It is optional when read, and an unknown key is ignored (decision-2, section 7), so old and new work together both ways. doc-14's "Clients" names it, in the same pull request.

**What is remembered** is one record, the server's `started` and the session's identifier, in `~/Library/Application Support/steg/last-session.json`. `last_session.rs` reads and writes it, and decides from a record, a `started` and the list of sessions which one to open, if any:

- It is written when the window first shows a session and each time it shows another, not at quitting, so a crash loses nothing. It is written whole to a second file and then renamed.
- A record that cannot be read counts as none. One that cannot be written is let go: the window never waits for it or says so.
- A server that sends no `started` is never remembered and never matched, so with an old server the app opens `steg-app`, as today.

`AppWindow::new` is given the file's path, or none. The capture tool and the tests give none, or a folder of their own: neither may read or change the person's.

**Opening.** In `startup.rs`, `attach_over` keeps the hello it now only checks. When the remembered session is in `session.list` it is taken, and `find_or_make_session` is not called, so nothing is made. The rest is as now: that session's current tab, and its current pane. If it ends between the list and its `tab.list` (`NoSuchTarget`), `steg-app` is opened instead of the window failing.

Proof:

- **Unit** (`last_session.rs`): the same server and a listed session; one no longer listed; another `started` with the same identifier; no `started`; no file, and one that is not JSON.
- **sdk and server:** a hello read with and without `started`; two connections to one server given the same value, and a second server another.
- **Against one real server** (`startup.rs`, beside `reopening_the_app_finds_the_same_session_tab_and_pane`): with another session shown last, and a second tab current in it, a second run opens that session, tab and pane and makes no session. With nothing remembered, with one that has ended while others are open, and after the server was stopped and another started that gives the same identifier, it opens `steg-app`. The last fails when `started` is not compared, and the pull request shows that.
- **Window:** a switch writes the new session; a re-read that changes nothing writes nothing.

It draws nothing new, so it has no stills. `just check`, then the owner's app is rebuilt. Their server has to be restarted once before a session is remembered, which ends what runs in it.

### Step 46: The headless capture tool can stop its own server

Groundwork for Step 47, whose stills need a window that has lost its server. Needs nothing that is not on `main`.

Today a scenario cannot: the tool's own connection ends with the server, and the next read of it panics (`fail_fast_if_server_gone`, `sampler.rs`; `wait.rs`).

- `scenario.rs` gains the step `stop_server = true`. Only `wait_ms` may follow it, and `Scenario::load` refuses anything else by the step's number: every other step asks the server something.
- `sampler.rs` sends `server.stop` with `force` on the tool's own connection, takes its end as the answer, and then waits, within a bound, until the window says it has lost its server.
- `AppWindow` gains the read-only question that wait asks, beside `shown_sessions`. It is true of today's "disconnected" and of Step 47's window.

It stops only the server at this run's `STEG_SERVER`, which the recipe started. The recipe's clean-up already allows for a server that is gone.

Proof: tests in `scenario.rs` of the step read, and of a `key` after it refused. A scenario with it, not kept, is run twice, and its stills are the same byte for byte.

### Step 47: "Start again" when the server stops
- delivers: R62

Needs Step 45, whose rule it opens a session by, and Step 46 for its stills.

**The state.** `Phase` (`window.rs`) gains one for a server that was there and stopped. It holds the reason the last start failed, if one did, and, while a start is under way, what has been typed since. `ClientEvent::Disconnected` always leads to it from an attached window, and the attachment is ended and dropped with everything in it: panes, palette, find field, question, hold. So `should_replace_phase_on_disconnect` and `Attachment::session_ended`, which kept an ended program's output on screen, go, with the tests that asked for that. `Phase::Disconnected` stays for an app that cannot reach a server as it opens (C-server-stopped).

**Starting.**

- `AppWindow` keeps the program it was made with, and `new`'s start of the startup thread becomes a function that both use. Each start has its own thread, `ShutdownSlot` and task, so closing the window during one is as safe as during the first.
- A click, or Cmd-N that is not a repeat, starts one. While it is under way the button cannot be used and another press does nothing. The window's words stay.
- `apply_startup_result` then attaches as at the opening, and sends what was typed to the current pane, in order and before anything typed later. A failure returns to the same state with the reason and drops what was typed.
- **A server still on its way out** can accept a connection and close it with no hello. The sdk's `connect_handshaken` retries that once, but `startup.rs` uses `connect`. It gets the same one retry, or a quick click would fail for no reason a person could see.

**Typing.** Each input path (`on_key_down`, `paste`, `replace_text_in_range`) asks the state. Before a start, everything but Cmd-N and Cmd-Q goes nowhere, Return included. During one, typing is held as a `Hold`'s is. What an input method was composing when the server stopped is dropped; what it is composing as the new session appears goes on.

**Drawing.**

- `empty.rs` draws it with the sizes it already has for the other two stories, on the violet ground of a window with no session open (R59). The text is R62's, or the reason in place of the second sentence. "⌘P to go to anything" is left out: the card does not draw it here, and there is nothing to go to.
- `button.rs` in steg-ui takes no icon as well as one. Without, it has 12px on both sides (`project/States.dc.html`, card 01, "the server stopped": `padding: 8px 12px`). The gallery gains it.
- `tabs.rs` draws the strip with the "+" alone, muted, with no click and no tooltip: no name, chip, tab or palette button. The strip still moves the window.

Proof, in `attachment_tests/palette/stopped.rs` unless it says otherwise:

- **What replaces what:** the state after a stop with a live pane, with every program ended, with no session open, and with the palette, the find field and a question open.
- **Nothing by itself:** after a stop no start is made by waiting, by typing, by Return, by a paste or by a click on the "+".
- **One start** for a click, for Cmd-N, for Cmd-N held, and for a click and Cmd-N together.
- **Typing:** what was typed before the press never arrives; what is typed after it arrives in order, a paste and an input method's text included, and before a key typed once the pane is drawn.
- **A start that fails**, then one that works, with the reason shown between them; the window closed during a start.
- **Against a real server** (`startup.rs`, with Step 45's helpers): stopped under an attached app, then started again, it opens a new `steg-app`; found already up again, no second server is made; a listener that closes the first connection with no hello is tried once more.
- **steg-ui:** the gallery's picture of the button with no icon.

Stills of `server-stopped.toml` and `server-stopped-dark.toml`, compared with the card. `just check`, then the owner's app is rebuilt. They are told to try `steg server stop --force` with the window open, which ends everything running in that server.

### Step 48: Ending a session can be set not to ask
- delivers: R63, R64, R65

Needs nothing that is not on `main`. One task: the setting alone shows nothing to try in the window.

**The setting.** `settings()` in `crates/sdk/src/setting.rs` gains `confirm-end-session`, `ValueKind::Boolean`, default `true`. The kernel, dispatch and CLI work from the registry. The tests that count the registry follow.

**The app.** New `crates/app/src/end_session_setting.rs`, shaped like `theme_setting.rs`, where anything but `false` asks. `startup.rs` reads it after the theme's, or from the one `setting.list` if `type-as-in-any-mac-terminal`'s step 1 is on `main`. A refusal asks. `window.rs` follows `setting.changed`.

**Ending.** `ask_to_end_session` sends the forced `session.close` through `send_close`, with no question and no reading, when the setting is off. A held key or a repeat of it sends no second close. If `put-the-bar-on-the-side`'s step 5 is on `main`, the side bar's x goes the same way; if not, that step does it.

**The palette.** `actions.rs` gains "Settings: Confirm ending a session…" after "Settings: Theme…", with no key. `palette.rs` shows "on" or "off" on the row and offers "On" and "Off" in a step. The step for a setting with a fixed list of choices is `type-as-in-any-mac-terminal`'s (its step 2): use it if it is on `main`, else make it here so that nothing in it names this setting. With a server that does not answer for the setting, the row is left out. The row counts in the scenarios that list the actions go up by one.

Proof: R64's and R65's window tests in `attachment_tests/palette/end_session.rs`; the palette's row, choices and refusal in `palette.rs`; R63's in the kernel and `dispatch/setting.rs`. `session-end-setting.toml` shows the row and the step, turns it off and ends a session running `sleep`, with a `session.list` readback and stills. `just check`, then the owner's app is rebuilt. Their server has to be restarted once to have the setting, which ends what runs in it.

## Which of the remaining steps depend on which

They are built one at a time in the order written. Real dependencies only: Step 12 needs 10; 14 needs 12; 15 needs 10; 16 needs 11 and 15. 21 needs 20. 23 needs 22. 25 needs 24, 26 needs 25, 27 needs 26. 28 needs 27, 29 needs 28, 31 needs 29 and 30, 32 needs 31, 33 needs 29, 35 needs 34, 36 needs 35, 39 needs 38, 43 needs 42, 47 needs 45 and 46. Steps 11, 17, 18, 19, 20, 22, 24, 30, 34, 37, 38, 40, 41, 42, 44, 45, 46 and 48 need nothing that is not already on `main`. Step 13 is only ever a proof dependency, for the pictures of a click or a drag outside the terminal grid in Steps 12, 14, 16 and 17.

## Risks

- **Steps 1-9 share `window.rs` and run strictly in sequence - the single largest source of risk in this plan, by size rather than by any one step's own difficulty.** No two of them can be built in parallel without one rebasing onto the other's in-flight change to the same struct and the same render path. Step 3 is the first real behavioural change and the one most likely to collide with whatever else has landed on `window.rs` by the time it is built - re-read that file as `main` has it, not as read while this plan was written, before starting it.
- **The padding task (`drawing-defects-seen-on-first-use` task 03, pull request 183) landing underneath Step 2.** Named as a hard prerequisite there, not a soft ordering note - starting Step 2 before it merges means redoing the restructuring once `padded_bounds`'s own two-argument form exists.
- **`the-cursor-animates-by-default` task 04 and Step 5 touch different parameters of the same `cursor_paint_plan` call, almost certainly at the same call site.** Named there as an ordering *preference*, not a hard wait - task 04 sits behind that intent's own tasks 02 and 03, so this step is free to go first if task 04 is not ready, with its own pull request saying so and naming the signature (`terminal_element.rs:498-506`) it leaves behind for task 04 to rebase onto.
- **Steps 3 and 4 must be built back to back, with nothing else merged into `crates/app` in between, and the owner's installed app not rebuilt from `main` in that gap.** Between the two, a split tab's own panes are drawn cropped against their own rectangles (Step 3's own stated interim state) - acceptable to merge and review, not acceptable to actually run day to day. This is a real scheduling constraint on whoever builds these two, not only a note in Step 3's own text.
- **C-focus-event (the spec's own area of concern): `pane.split` emits no focus event.** Step 9's own reconciliation already never trusts an event's payload for focus, so this costs an extra round trip, never a wrong answer - named here only so it is not mistaken for something Step 9 failed to handle.
- **Step 16's own buttons, and the exact icons they draw, depend on a direct artifact read at the time that step is built (C-buttons).** If what is found there does not match "a split and a close are among them," the task built from Step 16 says so and this plan's own assumption is wrong, not silently worked around.
- **C-click's two orchestrator-made decisions (the focusing click is swallowed; the wheel follows the pointer) are Bruk's to overturn.** Steps 6 and the wheel half of it are built to those decisions; if either is overturned after this plan is accepted, only that one step's own hit-test outcome needs to change, not the rectangle or attachment machinery around it.
- **C-sequencing and C-selection (the spec's own concerns; overtaken: Steps 1-9's built parts are on `main`, and selection is now built before Step 11): Steps 1-9 cannot be parallelised, and `a-terminal-to-use-every-day`'s own selection task (not yet built) lands after this whole plan, on top of several panes from the start.** Named here as a heads-up for that task's own plan, not something this one has to solve.
- **Step 21 can cost a person their configuration, the worst thing in this plan that could happen quietly.** With `ZDOTDIR` pointing at a folder with no `.zshenv`, zsh skips every file of theirs and says nothing. Hence the check before every pane, the fallback to a plain start, and the comparison test. Left over: an `/etc/zshenv` that sets `ZDOTDIR` conditionally from another file it reads.
- **Step 23 makes a screen's message larger.** A live screen, unlike a page, is not trimmed to `PAGE_REPLY_BUDGET`. The worst case, every cell its own run with every field filled, reaches `MAX_PAYLOAD` at about 22,000 cells, not 26,000. Ordinary screens are far below either. Found while planning and not changed here.
- **Steps 24 and 25 can leave the keyboard dead**, if a hold is never ended. It is the riskiest thing in the session steps. Every way a request can finish ends it, and each has a test.
- **Watching every session means more events.** A busy program in a session nobody is looking at must cost this window no re-read and no repaint. Step 25 tests both.
- **C-sessions** keeps four things out, among them a session moved from the command line showing only at the next re-read.
- **Splitting has Step 24's gap too:** what is typed between Cmd-D and the new pane being drawn goes to the old pane. Found while planning and not changed here; the hold would cover it.
- **Step 28 is the riskiest of the palette's:** an input path that does not ask whether it is open types into a shell unseen. The list in the step is every one found; a test covers each.
- **A close can end more than the question named.** What starts between the reading and "Close anyway" is ended too when something else was named as running. R37 rules out only the case where nothing was.
- **Step 28 changes every still that shows the bar**, by one button. Only the scenarios the change is about are run again.
- **C-palette** keeps "open beside", waiting for a person, renaming and every setting but the theme out, and has two sizes the owner has not confirmed.
- **Step 35 is the riskiest of find's:** as with Step 28, one input path that does not ask types into a shell unseen, and here the pane under the field can change by itself. The field is asked about in the same functions as the palette, and each has a test.
- **An owner's running server may be older than the app.** Find then says "needs a newer server" until that server is restarted, which ends what runs in it.
- **`RowRef` relies on what the engine's reference holds** (a page, an x and a y), and an unchecked column would read out of bounds. Hence the refusal and its test. A new engine version must be checked against it.
- **C-find** keeps full-screen programs, case, patterns and searching every pane out.
- **Step 37's half that matters most cannot be tested here (C-title-bar):** the lights, the move, the double click and full screen are macOS's. What the app asks for is tested; what macOS does with it waits for the owner.
- **Step 37 changes every still that shows the bar**, by the room on the left. Only the scenarios it names are run again.
- **Step 39 is the one that could run something unasked.** Hence one place that decides, one path to it, and a test for each way R51 names.
- **Step 38 changes how a restarted program's first output reaches the worker.** A relay never released would leave the pane silent; the test that runs `true` fifty times would hang on it.
- **Step 40 adds a listener for every press, scroll and key.** It only reads them. A test that each still reaches the pane while a tooltip shows covers it.
- **Step 41 changes who gets every scroll in the window.** One wrongly dropped would make a pane feel stuck. Hence the tests of a new start and of the pause, over a pane as over the bar.
- **Step 42 needs a new server.** One left running from before says "needs a newer server" until it is restarted, which ends what runs in it.
- **Step 43 changes every still.** Only the scenarios it names are run again.
- **Step 43's look is for the owner to judge (C-colour):** muted text near the top left, and bands. It can be undone alone.
- **Step 44: what macOS draws itself keeps the system's look** in a pinned window (C-theme). The capture tool cannot show it.
- **Step 45 writes the app's first file.** It holds two numbers and no name, label or folder. A test or a scenario that wrote the person's own would change what their app opens: hence the path that is given, never looked up in `AppWindow`.
- **Step 45 needs a new server.** With one left running from before, the app opens `steg-app` until it is restarted.
- **Step 47 is the riskiest of these three:** an input path that does not ask types into a new shell what was meant for a program that is gone, or loses what was meant for the new one. Each path has a test on both sides of the press.
- **C-server-stopped** keeps three things out, among them a connection that breaks while the server goes on, which gets the same words.

## Proof

- **R1**: Step 9's window-less unit test of the full "which pane is current" rule, and Step 12's tests of the switch and its stills.
- **R2**: Step 3's capture-scenario still (two or more panes, each attached, in their own rectangles) and Step 1's own unit tests of `pane_rectangles`.
- **R3**: Step 3's same still, for the gap and no-drawn-line claim; the composition with `padding-the-design-draws`'s own call-site change, confirmed by the existing `padded_bounds` tests continuing to pass with per-pane arguments.
- **R4**: Step 3's still, showing two different live programs at once; a unit/functional test asserting `Connection::open_stream` is called once per attached pane with its own `PaneAttached` reply's own stream id.
- **R5**: Step 4's `stty size` capture-scenario and its window-less floor/crop unit test.
- **R6**: Step 5's unit test of the per-pane fill function and its capture-scenario still.
- **R7**: Step 6's window-less hit-test unit tests and its capture-scenario still/mouse-report assertion.
- **R8**: Step 11's test of a click followed at once by a key.
- **R8, across a tab switch**: Step 24's tests.
- **R9**: Step 18's unit test and still.
- **R10**: Step 9's window-less tests, and Step 12's before/after stills using Step 8's own mid-scenario-mutation step.
- **R11**: Step 8's own fixture, run twice and diffed byte-identical.
- **R12**: Step 10's `just check-ui-levels`/`check-ui-colours` and gallery capture.
- **R13**: Step 15's `caption_props` unit test and its capture-scenario still, plus the disclosed set of stills any existing scenario changed.
- **R14**: Step 12's capture-scenario still.
- **R15**: Step 13's own fixture, run twice and diffed byte-identical.
- **R16**: Step 12's capture-scenario still, using Step 13's own step.
- **R17**: Step 11's capture-scenario, one `key` step per direction including edge/wrap.
- **R18**: Step 12's capture-scenario.
- **R19**: Step 14's capture-scenario for a tab, and Step 16's for a pane, including the close-refusal case.
- **R20**: Step 11's capture-scenario for splitting and closing, and Step 14's for a new tab.
- **R21**: Step 17's `ratio_from_drag` unit test and its capture-scenario drag.
- **R22**: Step 15's capture-scenario (finished and failed) and its status-to-indicator unit test.
- **R23**: Step 19's window-less functional test, with its own negative control, and Step 45's tests in `last_session.rs` and against a real server.
- **R24**: Step 21's status-event tests in `crates/server/tests/zsh.rs`, Ctrl-Z included, and the `typed-command-status` stills.
- **R25**: Step 21's comparison, login-shell and failed-write tests in the same file, its unit tests, and the still showing the prompt, the alias and the status together.
- **R26**: Step 23's kernel and app tests, its negative control, and the light and dark stills.
- **R27**: Step 23's kernel tests for 24-bit colours, the 240, OSC 4 and OSC 104, and the same stills.
- **R28**: Step 22's parser tests and its light and dark stills.
- **R29**: Step 25's unit tests of names and widths, and the stills of one, three, after a close, and short of room.
- **R30**: Step 25's tests with no reply between asking and typing, and `session-switch.toml`.
- **R31**: Step 25's test of the five colours, and `session-switch.toml`'s stills.
- **R32**: Step 26's tests and `session-new.toml`.
- **R33**: Step 27's tests and `session-ended.toml`'s stills.
- **R34**: Step 28's tests of the rows and of choosing, and the stills of `palette-go-to.toml`.
- **R35**: Step 28's tests with the server silent.
- **R36**: Step 29's test of the table, and `palette-actions.toml`.
- **R37**: Step 31's tests and `close-asks-first.toml`.
- **R38**: Step 32's tests and `session-end.toml`.
- **R39**: Step 33's test and `palette-help.toml`.
- **R40**: Step 30's tests in `crates/server/tests/runtime.rs` and `record.rs`.
- **R41**: Step 35's tests in `find.rs` and `scrollback.rs`, the stills of `find.toml` and `find-dark.toml`, and Step 36's tests.
- **R42**: Step 35's tests in `window.rs`.
- **R43**: Step 34's tests of the limit and its posted times, and Step 35's of one request at a time.
- **R44**: Step 34's tests in `crates/kernel/src/find.rs` and `crates/server/tests/pane_find.rs`.
- **R45**: Step 37's sums in `tabs.rs` and its stills; the lights by hand.
- **R46**: Step 37's tests in `strip.rs` and `window.rs`; the movement by hand.
- **R47**: Step 37's sums for full screen and its test of leaving it; the change by hand.
- **R48**: Step 37's sums with none, one and five other sessions, and the scenarios that click in the bar.
- **R49**: Step 39's tests of the words and of `place_end_words`, and the stills of `ended-program.toml` and `ended-program-dark.toml`.
- **R50**: Step 38's tests in `pane_start.rs` and the kernel, Step 39's of each answer, and `run-again.toml`.
- **R51**: Step 39's tests in `ended.rs` and `window.rs`, and Step 38's of two requests naming one ending.
- **R52**: Step 38's tests in `pane_start.rs` and of the command line.
- **R53**: Step 40's tests of the texts, the place and the wait, the stills of `tooltip.toml` and `tooltip-dark.toml`, and `tooltip-fades.toml`.
- **R54**: Step 40's tests in `window.rs` of each ending, of the fade out and of a click through a tooltip.
- **R55**: Step 41's sums in `tabs.rs`, its tests in `window.rs` of a scroll and of the clicks, and the stills of `tabs-scroll.toml` and `tabs-scroll-dark.toml`.
- **R56**: Step 41's tests of each case in `tabs.rs` and `window.rs`, those of a scroll that crosses between bar and pane included.
- **R57**: Step 42's server, sdk and command-line tests, and its window test of the event.
- **R58**: Step 42's tests in `palette.rs` and `window.rs`, and the stills of `session-colour.toml` and `session-colour-dark.toml`.
- **R59**: Step 43's tests of the values, of contrast and of a fill painted once, and the stills of `session-wash.toml` and `session-wash-dark.toml`.
- **R60**: Step 44's unit tests of light or dark, its window tests of the event, the opening and macOS changing, and the stills of `theme-by-server-call.toml`.
- **R61**: Step 44's tests in `palette.rs` and `attachment_tests/palette/theme.rs`, and the stills of `theme.toml` and `theme-dark.toml`.
- **R63 to R65**: Step 48's tests in the kernel, `dispatch/setting.rs`, `palette.rs` and `attachment_tests/palette/end_session.rs`, and the stills of `session-end-setting.toml`.
- **R62**: Step 47's tests in `attachment_tests/palette/stopped.rs` and `startup.rs`, and the stills of `server-stopped.toml` and `server-stopped-dark.toml`.
