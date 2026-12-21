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

Read, not changed:
- crates/sdk/src/layout.rs (`Layout`, `Direction`, `Ratio`, `Orientation`, already built)
- crates/sdk/src/record.rs (`TreeSnapshot`, `SessionTree`, `TabTree`, `PaneRecord`, already built)
- crates/sdk/src/tree_event.rs (`TreeEvent`, already built)
- crates/sdk/src/wire/connection.rs (`Connection::attach`/`open_stream`, already built)
- crates/kernel/src/tree.rs (`Tree::focus_pane`, `focus_tab`, `focus_direction`, `resize_pane`, `split_pane`, already built)
- crates/kernel/src/tab.rs (`Tab::current`, `Tab::neighbour`, already built)
- crates/kernel/src/session.rs (`Session::current_tab`, already built)
- crates/server/src/dispatch/pane.rs, tab.rs, event.rs (already built)
- crates/server/src/runtime/events.rs, start.rs (`emit_focus_event`, already built, read for C-focus-event's own limit)
- crates/ui/src/foundations/generated.rs (`PANE_GAP`, `PANE_CAPTION`, `surface_ground`/`surface_pane`/`surface_raised`, `TerminalTheme::bg`/`bg_inactive`, already built)
- crates/app/src/model.rs (`Model`, already shaped per-attachment; no field changes needed)
- crates/app/src/keys.rs (`key_to_bytes`, pure, unchanged throughout)
- crates/app/CLAUDE.md, crates/ui/CLAUDE.md (testing/level rules, read, not edited)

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

### Step 7: Keys reach only the pane the app itself most recently asked to focus
- delivers: R8

Builds directly on Step 6's own unanswered-focus-request field - the smallest step in this plan, since the field and its upgrade to `current_pane_for_display` already exist. `on_key_down` resolves bytes against whichever pane that helper names, read fresh on every keystroke, never a value cached at the start of the frame. The field is cleared the moment its own `pane.focus` reply arrives (Step 8's reconciliation also clears it, for any other reason a reconciliation runs, since by then the `TabTree` it would fall back to is current again) - stated fully here, built completely once Step 8 exists; until Step 8 lands, the only way the field is ever cleared is its own reply, which is enough to prove this step's own race-freedom on its own.

Proof: a window-less unit test dispatching a click event immediately followed by a key event, with no simulated server round trip between them, asserting the key's own bytes go to the newly-clicked pane's writer, never the one focused before the click; a capture-scenario `key` step immediately after a `mouse` step with no `wait_ms` between them, confirmed by the newly-focused pane's own program echoing the key. `just test -p steg-app`.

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

## The first slice ends here (R1-R11). What follows is independently plannable, per requirement, around the dependencies each step states.

### Step 10: The `steg-ui` molecules and organism(s) a caption and a tab bar need
- delivers: R12

**Independent of every step above - touches only `crates/ui`, not `crates/app` at all.** Could be built in parallel with Steps 1-9, or before them; placed here in reading order only because the later app-side steps consume it.

`crates/ui/src/molecules/pane_caption.rs` (new) and `tab.rs` (new): built from atoms already in the crate (or new atoms this step adds, if doc-17's own level test finds one missing - not predicted here), each holding only the passing state doc-17's own molecule test allows (hovered, pressed, active). `crates/ui/src/organisms/pane_grid.rs` and `bar.rs` (named for what they will arrange, the pane grid and the bar) are this step's own placeholder names for the file list, not a settled level assignment - doc-17's own test (R119) decides, when this step is built, whether either is really an organism (several independent units, owning their own layout) or should instead be part of a molecule or the app itself; if the test finds a different shape, the files move or merge accordingly, and this plan's own file list is wrong in that one detail, not its requirement (the spec's own R12 leaves this open on purpose). `crates/ui/src/molecules/mod.rs` and `organisms/mod.rs` gain their first real exports.

Proof: `just check-ui-levels`/`check-ui-colours` (already refuse a misplaced import or a colour literal outside foundations); the gallery (`just run-gallery`) showing both molecules in every state, light and dark, captured via `just capture-gallery` for the pull request's own image, per `crates/ui/CLAUDE.md`'s own recipe. `just test -p steg-ui`.

### Step 11: Each drawn pane's caption shows its title, directory and status, without its control buttons
- delivers: R13

Depends on Step 10 (the molecule) and Step 3/Step 4 (a pane's own rectangle and declared size, since the caption's 30px comes out of the rectangle, shrinking the grid). Independent of Steps 12 and onward otherwise.

`window.rs`'s `Render::render` draws `pane_caption::render(title, directory, status, active)` above each pane's own terminal element, inside that pane's rectangle - `steg_ui::foundations::PANE_CAPTION` (already generated, `px(30.0)`) tall, read, not re-derived. The pane's own grid (Step 4) shrinks by that height the moment a caption is drawn, and is redeclared the same way any other layout change already is. A pure mapping function, `caption_props(record: &steg_sdk::PaneRecord, active: bool) -> CaptionProps`, reads `title`/`cwd`/`status` straight off the record - no I/O. No buttons: the caption's own four are left undrawn until Step 17 both draws and wires them (R13's own text: "no control is drawn before it works").

**The design artifact, read directly:** `project/Molecules.dc.html`, the Pane caption story's own states ("zsh" / "~/src/steg"; "not active, quiet"; "running, 62%"), and its own breakpoint table (full at 360px or wider: "title, directory, status bar, four buttons"; regular under 360px: drops the directory; narrow under 260px: drops the status bar too; compact under 200px: "title and close" - "dropped first: the directory, then the status bar, then split and fill. Never the title or close."). This step draws the breakpoints that do not need a button (full down to regular); narrow and compact, which drop to "and four buttons"/"and close" respectively, are proven once Step 17 draws those buttons, not here - this step's own capture scenario holds panes wide enough to show full or regular only, named so a narrower still is not expected yet.

**What this step cannot predict, stated rather than guessed: whether `echoed-keys.toml`'s own still (one pane, never split) moves once this lands depends on whether a never-split pane gets a caption at all** - this plan does not assume either way. The task built from this step re-runs every existing capture scenario and discloses whichever stills changed, per `.claude/skills/testing/SKILL.md`, rather than predicting one outcome in advance.

Proof: a unit test of `caption_props`; a capture-scenario still (new, `caption-shown.toml`, panes wide enough for the full breakpoint) with captions visible, title/directory/status each matching the pane's own program; every existing scenario re-run with whichever stills changed disclosed. `just test -p steg-app -p steg-ui`.

### Step 12: The tabs of the current session are shown in the bar
- delivers: R14

Depends on Step 10 (the Tab molecule) and the existing `SessionTree.tabs` data (no new sdk work). Independent of Step 11 and everything after it.

`window.rs`'s `Render::render` draws one `tab::render(...)` per tab in `SessionTree.tabs`'s own order, above the pane grid. The selected tab (`SessionRecord`'s own current tab) reads `surface_raised` (the same fill Step 5 gives a focused pane), full-strength bold text, no status ring; every other tab reads a transparent or hover fill, dimmer text, and its own status ring in one fixed right-end slot.

**The design artifact, read directly:** `project/Tokens.dc.html`, "Rules: sessions and tabs" - "The right end of every tab is one fixed slot. At rest it shows the status ring, or nothing; under the pointer or with keyboard focus it shows the close button in the same place, so nothing moves sideways. The selected tab shows no ring, because its panes are in view and their headers carry the status." `project/Molecules.dc.html`'s own "Tab" story markup, `role="tab"`.

Proof: a capture-scenario still (new, `tab-bar-shown.toml`, setup creates two or more tabs) showing the selected tab's own fill/text/no-ring and the others' dimmer text and ring. `just test -p steg-app`.

### Step 13: The headless capture tool gains a step that presses or drags at an arbitrary pixel point
- delivers: R15

Placed here, before Step 14 (the first app-side step whose proof needs it), the same ordering rule Step 8 followed for R11. Touches only the capture tool's own example code.

`scenario.rs`'s `mouse` step kind gains an alternative form addressed by a raw `x`/`y` pixel point instead of a `column`/`row` grid cell (or a new, sibling step kind - whichever keeps the existing grid-cell form's own callers unchanged, decided when this is built), dispatched through the same real `Window::dispatch_event`/`on_mouse_down`/`on_mouse_up`/`on_mouse_move` path. Sampling resumes only once the dispatched event, and any input handling it triggers inside the app, have finished - the same obligation Step 8 states for a server mutation, kept here for a synthetic input event.

Proof: a new scenario fixture pressing at a named pixel point outside any pane's grid (for example, once Step 12 lands, a tab's own rectangle) and asserting the dispatched event reached it, run twice and diffed byte-identical. `just test -p steg-app`.

### Step 14: A person can switch tabs by clicking one
- delivers: R16

Depends on Step 12 (tabs drawn) and Step 13 (the click itself, for this step's own proof - the real click handler this step adds does not need Step 13 to exist for an ordinary mouse event dispatched by a real pointer, only the scenario proving it does). A click on an unselected tab's own rectangle sends `tab.focus` for it; the reconciliation Step 9 already built redraws the newly current tab's own panes.

Proof: a capture-scenario (new, `tab-click-switch.toml`) using Step 13's own step kind to click an unselected tab, a still showing that tab's own panes drawn afterward. `just test -p steg-app`.

### Step 15: A key moves keyboard focus to the pane in a given direction, and the app's first action-dispatch layer
- delivers: R17

New `crates/app/src/actions.rs`: the app's first key-binding registration - nothing to extend, confirmed by this plan's own grep (zero hits for `KeyBinding`/`actions!`/`register_action`/`dispatch_action` anywhere in `crates/app/src` as of this writing). Four bindings, each a Cmd-held key (the spec's own Q2 answer) sending `pane.focus --direction <left/right/up/down> [--wrap]` - the same request `Tree::focus_direction` (already built) already resolves end to end, so this step adds no kernel, server or sdk code, only the binding and the one request each sends.

This is the larger of the two remaining key-binding steps because it is also where the action-dispatch mechanism itself is built; Steps 16 and 18 each add to it rather than building their own.

Proof: a capture-scenario (new, `focus-direction-key.toml`, three or more panes) `key` step per direction, asserting the neighbour in that direction now carries the focus mark (Step 5), including the edge and wrap cases. `just test -p steg-app`.

### Step 16: A key switches to another tab of the current session
- delivers: R18

Depends on Step 15's action-dispatch layer only - not on Step 14's own click handler, since both send the same, already-built `tab.focus` request independently. One more binding, sending the request for the tab in a given position or direction among `SessionTree.tabs`.

Proof: a capture-scenario (new, `tab-switch-key.toml`, two or more tabs) `key` step, the same still-based assertion Step 14's own proof makes. `just test -p steg-app`.

### Step 17: Splitting, closing and creating a tab can be done from the window, drawing and wiring the caption's own control buttons
- delivers: R19

Depends on Step 11 (the caption, to draw the buttons in) and Step 12 (the session row, for the "+" affordance). Step 13 is a proof dependency only, the same way it is for Step 14: the real button each click handler adds responds to an ordinary mouse event exactly as the pane rectangle's own click handling already does, needing nothing from Step 13 to exist as a mechanism - only this step's own capture-scenario proof needs Step 13's step kind to reach a point outside the terminal grid. **The exact icons are not predicted here - re-read `project/Organisms.dc.html`'s own Pane story directly when this is built (spec's own C-buttons), confirming at minimum a split and a close are among the caption's own "four buttons" (Step 11's own breakpoint table citation) before assuming the other two.** A close sends `pane.close` with no `--force`, refused exactly as `closing-an-idle-pane.R1`/`.R2` (built) already refuse the same request from the CLI - this step does not add a force option of its own. Creating a tab is a click on the "+" affordance the artifact draws on a session's own row only when it is selected (`project/Molecules.dc.html`'s `.lv-srow.on .lv-plus` rule), sending `tab.new`.

**Candidate for splitting when tasks are cut, named rather than decided here:** the split button, the close button, and the new-tab "+" affordance are three independent send-a-request-on-click pieces, each needing Step 13's own click but none needing the others - a clean three-way cut exists if this step's own size warrants it.

Proof: a capture-scenario (new, `pane-buttons.toml`) clicking the caption's own split or close button, and the session row's own "+", each followed by a `tab.show` readback matching the equivalent CLI command's own effect; a capture-scenario clicking close on a pane with a foreground job, asserting it is still there, the same refusal `closing-an-idle-pane.R2`'s own test already proves at the CLI. `just test -p steg-app`.

### Step 18: Each of splitting, closing and creating a tab done from the window has its own default key binding
- delivers: R20

Depends on Step 15's action-dispatch layer and Step 17's own request-sending code (reused, not rebuilt: "these three requests are exactly the ones R19's own buttons send"). Three more bindings.

Proof: the same mechanism as Steps 15/16, one `key` step per bound action, asserting the same tree change Step 17's own click proves. `just test -p steg-app`.

### Step 19: Dragging a split handle resizes the two panes it separates
- delivers: R21

Step 13 is a proof dependency only, the same way it is for Steps 14 and 17: the handle's own real press/move/release handling needs nothing from Step 13 to exist, only this step's own capture-scenario proof needs Step 13's step kind to reach the handle's own rectangle, outside every pane's grid. A pure function, `ratio_from_drag(start: Ratio, delta_px: f32, total_px: f32) -> Ratio`, computes the new ratio from the drag's own pixel delta against the split's total extent, clamped the same way `Tree::resize_pane` (already built) clamps at R100's floor - sent as a `pane.resize` request once the drag ends (or continuously, mirroring back the server's own clamped ratio each time, if that proves smoother when this is built - not decided here).

**The design artifact, read directly:** `project/Molecules.dc.html`, "Split handle" - drawn 6px wide at rest, identical to the plain inter-pane gap (`background: transparent`); on hover or keyboard focus, a short neutral "pill" (`background: var(--outline)`); while actively held, the accent/session colour (`:active{background:var(--acc)}`); `cursor: col-resize`; a double-click sets the two sides equal; `role="separator"` `tabindex="0"` `aria-label="Resize"`.

Proof: a unit test of `ratio_from_drag`, including the floor; a capture-scenario (new, `split-handle-drag.toml`) using Step 13's own step kind to press, move and release at the handle, a `tab.show` readback before and after showing the ratio changed by the drag's own delta. `just test -p steg-app`.

### Step 20: A command typed at a shell prompt shows finished or failed in the window
- delivers: R22

Depends on Step 11 (the caption, to show the indicator in) and Step 9's own event subscription, which gains one more handling arm here: `pane.status_changed` updates only that one pane's own cached `status`, never a full `tab.show` re-fetch the way Step 9's own structural events do - this is new to this step, not something Step 9 already covered (its own list of reconciling events names `pane.created`/`closed`/`tab.created`/`closed`/`pane.focused`/`tab.focused`, not status).

**Re-read the artifact for the caption's own status form specifically, not quoted in the spec:** `project/Status.dc.html` - "Finished: The ring closes and turns green. A tick in the middle." / "Failed: The arc stops where it was and turns red, with an exclamation mark. It shakes once." doc-10's own table scopes "their motion" into M1 for exactly these two states (known from the exit status alone, R82), so the tick and the shake are both in scope here, not only the static colour. This atom is drawn at two sizes - a compact ring (the tab's own, Step 12) and a wider bar form the caption has room for (`project/Molecules.dc.html`'s own "not active, quiet"/"running, 62%" story states, read when this step is built to confirm the bar form's own exact layout, since the spec itself cited only the scope table, not this page).

Proof: a capture-scenario (new, `pane-status.toml`) running a command that exits non-zero, a still after it showing the failed indicator (red arc, exclamation, the shake if the capture tool's own sampling catches a frame mid-motion - a still before and after the shake if not), and one ending in exit code 0 showing finished (green ring, tick); a unit test of the pure status-to-indicator mapping. `just test -p steg-app`.

### Step 21: A session is still there after quitting and reopening the app, proven end to end
- delivers: R23

**Fully independent of every step above - needs nothing from this plan at all.** `startup.rs`'s `find_or_make_session` already does the whole mechanism; this step is only the test that was missing (the old board's TASK-1.65). Could be built first, last, or any time in between with no re-planning.

A functional test with no window (`crates/app/CLAUDE.md`'s own rule): against one real server, run the app's own startup resolution twice in sequence, asserting the second run finds the same session, tab and pane the first did.

Proof: the test above, with its own negative control (change `find_or_make_session` to always mint a fresh session and confirm the test fails). `just test -p steg-app`.

## Which of R12-R23 can be handed out independently

**No dependency on the first slice (R1-R11) at all:** Step 10 (R12, the `steg-ui` molecules) and Step 21 (R23, the session test) - both could start today, in parallel with Step 1.

**Depend on the first slice's own foundation (a pane's rectangle, size, or the event subscription) but not on each other:** Step 11 (R13, captions) and Step 12 (R14, the bar) - either can be handed out once Steps 1-10 (or 1-9 and 10) are done, with no ordering between them.

**A small, self-contained group with its own internal order already stated, handed out as one unit once Steps 11-12 exist:** Steps 14 (R16), 15-16 (R17, R18), 17-18 (R19, R20), 19 (R21), 20 (R22). Step 13 (R15, the tool capability) is only ever a *proof* dependency for Steps 14, 17 and 19 - each one's own real click or drag handling needs nothing from Step 13 to exist, only its capture-scenario proof does - so this whole group's own mechanism can be built without waiting on Step 13 at all, and proven once it lands; Step 15's action-dispatch layer must come before Steps 16 and 18 for real, and Step 17 before Step 18's reuse of its request-sending code, for real. Within those constraints, this whole group could go to a second task or a second person once the first slice and Steps 10-12 are on `main`, with Step 13 landing whenever is convenient before any of its own three dependents is ready to show its proof - no part of this plan needing to be rewritten either way.

## Risks

- **Steps 1-9 share `window.rs` and run strictly in sequence - the single largest source of risk in this plan, by size rather than by any one step's own difficulty.** No two of them can be built in parallel without one rebasing onto the other's in-flight change to the same struct and the same render path. Step 3 is the first real behavioural change and the one most likely to collide with whatever else has landed on `window.rs` by the time it is built - re-read that file as `main` has it, not as read while this plan was written, before starting it.
- **The padding task (`drawing-defects-seen-on-first-use` task 03, pull request 183) landing underneath Step 2.** Named as a hard prerequisite there, not a soft ordering note - starting Step 2 before it merges means redoing the restructuring once `padded_bounds`'s own two-argument form exists.
- **`the-cursor-animates-by-default` task 04 and Step 5 touch different parameters of the same `cursor_paint_plan` call, almost certainly at the same call site.** Named there as an ordering *preference*, not a hard wait - task 04 sits behind that intent's own tasks 02 and 03, so this step is free to go first if task 04 is not ready, with its own pull request saying so and naming the signature (`terminal_element.rs:498-506`) it leaves behind for task 04 to rebase onto.
- **Steps 3 and 4 must be built back to back, with nothing else merged into `crates/app` in between, and the owner's installed app not rebuilt from `main` in that gap.** Between the two, a split tab's own panes are drawn cropped against their own rectangles (Step 3's own stated interim state) - acceptable to merge and review, not acceptable to actually run day to day. This is a real scheduling constraint on whoever builds these two, not only a note in Step 3's own text.
- **C-focus-event (the spec's own area of concern): `pane.split` emits no focus event.** Step 9's own reconciliation already never trusts an event's payload for focus, so this costs an extra round trip, never a wrong answer - named here only so it is not mistaken for something Step 9 failed to handle.
- **Step 17's own three buttons, and the exact icons they draw, depend on a direct artifact read at the time that step is built (C-buttons).** If what is found there does not match "a split and a close are among them," the task built from Step 17 says so and this plan's own assumption is wrong, not silently worked around.
- **C-click's two orchestrator-made decisions (the focusing click is swallowed; the wheel follows the pointer) are Bruk's to overturn.** Steps 6 and the wheel half of it are built to those decisions; if either is overturned after this plan is accepted, only that one step's own hit-test outcome needs to change, not the rectangle or attachment machinery around it.
- **C-sequencing and C-selection (the spec's own concerns): Steps 1-9 cannot be parallelised, and `a-terminal-to-use-every-day`'s own selection task (not yet built) lands after this whole plan, on top of several panes from the start.** Named here as a heads-up for that task's own plan, not something this one has to solve.

## Proof

- **R1**: Step 9's window-less unit test of the full "which pane is current" rule, and its capture-scenario stills.
- **R2**: Step 3's capture-scenario still (two or more panes, each attached, in their own rectangles) and Step 1's own unit tests of `pane_rectangles`.
- **R3**: Step 3's same still, for the gap and no-drawn-line claim; the composition with `padding-the-design-draws`'s own call-site change, confirmed by the existing `padded_bounds` tests continuing to pass with per-pane arguments.
- **R4**: Step 3's still, showing two different live programs at once; a unit/functional test asserting `Connection::open_stream` is called once per attached pane with its own `PaneAttached` reply's own stream id.
- **R5**: Step 4's `stty size` capture-scenario and its window-less floor/crop unit test.
- **R6**: Step 5's unit test of the per-pane fill function and its capture-scenario still.
- **R7**: Step 6's window-less hit-test unit tests and its capture-scenario still/mouse-report assertion.
- **R8**: Step 7's window-less interleaving unit test and its capture-scenario `key`-immediately-after-`mouse` assertion.
- **R9**: Step 6's wheel-over-an-unfocused-pane capture-scenario still.
- **R10**: Step 9's capture-scenario using Step 8's own mid-scenario-mutation step, before/after stills.
- **R11**: Step 8's own fixture, run twice and diffed byte-identical.
- **R12**: Step 10's `just check-ui-levels`/`check-ui-colours` and gallery capture.
- **R13**: Step 11's `caption_props` unit test and its capture-scenario still, plus the disclosed set of stills any existing scenario changed.
- **R14**: Step 12's capture-scenario still.
- **R15**: Step 13's own fixture, run twice and diffed byte-identical.
- **R16**: Step 14's capture-scenario still, using Step 13's own step.
- **R17**: Step 15's capture-scenario, one `key` step per direction including edge/wrap.
- **R18**: Step 16's capture-scenario.
- **R19**: Step 17's capture-scenario, including the close-refusal case.
- **R20**: Step 18's capture-scenario, one `key` step per bound action.
- **R21**: Step 19's `ratio_from_drag` unit test and its capture-scenario drag.
- **R22**: Step 20's capture-scenario (finished and failed) and its status-to-indicator unit test.
- **R23**: Step 21's window-less functional test, with its own negative control.
