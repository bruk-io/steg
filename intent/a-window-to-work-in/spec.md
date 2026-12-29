---
kind: spec
---
# Spec: A window to work in for an afternoon

## Requirements

### R1: Which tab, and within it which pane, the window shows is the server's own shared state - never a selection the window keeps of its own

Decision-5 and doc-15 are precise about this and this spec changes none of it: "A window belongs to the app... It holds one client for each server it uses and shows one session at a time" (decision-5 point 3); "Focusing a pane or a tab never changes what a client views or what a window shows... Asking a window to show a session is a request addressed to a client" (point 4, doc-15 R88); "Two windows showing the same session show the same current tab, the same current pane and the same pane layout. Per-window focus is not provided" (point 5, doc-15 R89). These are about *which session* a window shows - that is still exactly what `startup.rs`'s existing `find_or_make_session` decides, once, unchanged by this spec (R88's own guarantee; neither R7 nor R16/R18 below ever calls `session.focus` or any method addressed to a client, only `pane.focus`/`tab.focus`/`pane.split`/`pane.close`/`tab.new`, all of which act on the server's tree, never on a client's own viewing). Once a session is shown, *which tab within it* is drawn is not a second, window-local choice: it is that session's own `current_tab` (`SessionRecord`/`Tab::current`, `crates/kernel/src/session.rs:27,92-93`), held once per session and shared by every client viewing it (R89) - "the current tab" this spec's other requirements refer to always means this field, read fresh, never a value the window remembers between redraws. The same holds one level down: "the current pane" is that tab's own `Tab::current` (`crates/kernel/src/tab.rs:142-144`), nested inside the session's current tab by construction (R85's own cascade: focusing a pane sets its tab current; a tab's current pane is never a second, independent fact that could point outside the session's own current tab) - there is no state to ask "is the server's focused pane outside the viewed tab," because a session's current pane is, by the tree's own shape, always a pane of that session's current tab.

What this means for the requirements below: a `tab.focus` or `pane.focus` made from the CLI, from another window on the same session, or from this window's own click (R16) or key (R18) all write to exactly this one shared place; none of them ever touches which session any client views, so none of them can contradict R88. R10's own event subscription and reconciliation is what lets this window learn of such a change and redraw to match - the mechanism, not a second source of truth.

One precise exception, stated once here rather than left for R7 and R8 to each state their own half of: for the span between this window's own `pane.focus` (a click, R7, or a move key, R17) and a tab fetched after that request, "which pane is current" is read from the app's own unanswered request instead of the latest `TabTree` - that tree is, for exactly that span, known to be stale, since the click that will change it has already gone out but has not yet been answered. The moment that reply arrives, or R10's own reconciliation commits a tab fetched after the request was sent, the belief is discarded and "which pane is current" goes back to meaning the latest `TabTree`, read fresh - the belief never outlives the one gap it exists to close, and is never consulted once there is no outstanding request to ask about. A reconciliation that commits a tab fetched before the request was sent knows nothing of it, so the request stands, whether the server has answered it yet or not, as long as its pane is still in the layout. Outside that one gap - every change made by the CLI, by another window, or by a key that switches tabs (R18) - this window has never sent a focus request of its own that a fetched tab could be behind, so "which pane is current" is always the latest `TabTree`, exactly as stated above. The wheel (R9) routes by whichever pane a gesture's point falls inside, a different fact (R7's own hit-test), not this one.

Checked by: a window-less unit test asserting the window's own per-pane focus-mark function (R6) and key-routing function (R8) read "which pane is current" from the app's own unanswered focus request when one is outstanding, and from the latest `TabTree` otherwise, with no third source; a second unit test asserting that belief is cleared the instant its own reply arrives, or the instant R10's own reconciliation commits a tab fetched after the request, and that one fetched before the request leaves it standing, so it never survives past the one gap it exists to close; a capture-scenario still, after a `pane.focus`/`tab.focus` made through R11's own mid-scenario-mutation step (rather than through this window's own click), showing the window's focus mark has moved to match, proving the reflection is the same one path R10 already builds, not a second one for "changes made elsewhere."

### R2: Every pane of the current tab is drawn in the window, each in its own rectangle computed from the server's live layout

The server already holds the whole tree and its layout as a ratio-based binary tree, never pixels: `steg_sdk::Layout` is `Pane(PaneId)` leaves and `Split { orientation, ratio, first, second }` nodes (`crates/sdk/src/layout.rs:165-182`), fetched whole as `TabRecord.layout` (`tab.show`, `crates/sdk/src/description/methods/tab.rs:29-33`) or embedded in a `TabTree`/`TreeSnapshot` (`event.watch`'s own reply, `crates/sdk/src/record.rs:198-238`). `Layout::leaves()` already gives the R112 depth-first pane order (`layout.rs:184-199`). Today `crates/app/src/window.rs` draws exactly one `terminal_element::terminal(...)` call per frame, sized `.size_full()` to the whole window (`Render::render`, two call sites) - there is no concept of a second region anywhere in `AppWindow`'s fields. This requirement replaces that with: fetch the current tab's (R1) `Layout` once at attach and again after any tree-changing event (R10), compute every leaf's own pixel rectangle inside the window's content area by walking the tree and splitting by each split's `ratio` and `orientation` (the pixel analogue of the kernel's own cell-splitting math, `steg_kernel`'s `Layout`-aware sizing, read but not copied - a fresh, pure function in the app), and draw one terminal element per leaf at its own rectangle, in `Layout::leaves()`'s order.

Checked by: a window-less unit test of the new layout-to-pixels function (given a `Layout` tree and a total content rectangle, returns each leaf's own `Bounds<Pixels>`, pure, no window needed), plus a capture-scenario still whose setup splits the tab before the timeline starts (already possible today through the driver's own one-time setup calls), showing exactly as many rectangles, at the sizes that function predicts, as panes in the layout.

### R3: A visible gap, never a drawn line, separates every pane from its neighbours and from the window's edge

Read directly from the design artifact (decision-10): "Nothing is separated by a line. Surfaces are told apart by their fill and by the gap between them" (`project/Tokens.dc.html`, "Rules: surfaces"), and the pane grid's own markup composes exactly one value for this, `gap: 6px` on a CSS grid whose `grid-template-columns`/`grid-template-rows` are the panes themselves, with `padding: {{panePad}}` (6px on three sides, 0 on the side the tab bar occupies) reserving the same width to the window's own edge (`project/App.dc.html:134,657`). That 6px is already the exported, generated value `steg_ui::foundations::PANE_GAP.resting` (`crates/ui/src/foundations/generated.rs:544-550`, doc-commented "Design name: 'pane.gap'"). This requirement composes `PANE_GAP.resting` both as the gap between two adjacent pane rectangles (R2's own layout walk subtracts it once per split boundary) and as the inset from the window's content area to the outermost pane rectangles - the same value in both roles, exactly as the artifact draws it, never redrawn as a border: no paint call for a line between panes exists in this spec's own design.

**Out of scope, named plainly rather than left dangling:** the artifact also states a line *is* drawn in one case - "Increase Contrast, where each surface gains a 1px outline and the active pane a 2px outline in the session colour" (`project/Tokens.dc.html`, "Rules: accessibility"; confirmed again on the Pane story itself, `project/Organisms.dc.html`: "Outlines appear only when the macOS Increase Contrast setting is on"). Nothing in `crates/app/src/accessibility.rs` reads this system setting today (its one existing read, `reduce_motion_enabled()`, is a stub always returning `false`, owned by TASK-1.63 and untouched by this spec or that one) - building a real Increase Contrast read is the same shape of work as that still-open stub, not something this requirement's own gap/rectangle mechanism needs to add. This is area of concern C-contrast, below, not a requirement here.

**Composing with `padding-the-design-draws` (accepted, task about to be built):** that spec's own R1/R2 compose `pane.gap` *and* the pane's own content padding into one pair of insets passed to `size::padded_bounds`, because at the time it was written there was no pane rectangle at all - "the window edge" and "this one pane's own edge" were the same place. Once R2's layout walk gives every pane its own rectangle, `pane.gap` is consumed entirely by *that* walk (it is the space between rectangles and from the outermost rectangles to the window, this requirement's own job) - a pane's *content* is then inset inside its *own* rectangle by the content padding alone; passing `PANE_GAP.resting + content padding` to `padded_bounds` a second time, inside the rectangle, would double it for every inner pane. This does not fall under `- replaces:` - checked directly against `padding-the-design-draws.R1`/`.R2`'s own checkable words, not assumed: both are written as "inset from the window edge," and for a pane that actually touches the window edge (every pane, in today's single-pane world; the outermost ones once more exist) the *total* inset from the window edge stays exactly `pane.gap` (now supplied by R2's rectangle math) plus content padding (supplied by `padded_bounds`, inside that rectangle) - the same sum that spec's own requirements state, reached by composition instead of by one function's two arguments. Its own Q1 answer already names the reason this has to keep holding: "so the content's position does not move once panes exist." The three existing `padded_bounds` call sites (the canvas paint closure in `terminal_element.rs`; both `grid_size` call sites in `window.rs`) change to pass that pane's own rectangle, not the window's raw viewport, and to pass content padding alone, not `PANE_GAP.resting + content padding` - a call-site change within what those two requirements already say, not a change to either's checkable text.

Checked by: a positive check for "never a drawn line," since a still alone cannot prove the absence of one - a unit test on the per-pane paint plan asserting it makes no border/outline paint call in ordinary mode - plus a capture-scenario still for visual confirmation of the gap's own size; and, for the composition above, the existing `echoed-keys.toml` scenario's own still (one pane, untouched by any split) re-run unchanged once R2 lands, proving the total inset from the window edge has not moved by a pixel.

### R4: Each drawn pane is independently attached to its own live stream and screen model, including one whose program has ended

Today's single `AttachedState` (`crates/app/src/window.rs:41-80`) is one boxed value - `Phase::Attached(Box<AttachedState>)` - not a collection, and `Model` (`crates/app/src/model.rs:53-73`) has no pane-identity field at all: it is built from one `pane.attach` reply with no notion of "which pane." This requirement is that each pane R2 draws gets its own `pane.attach` call, its own stream and its own `Model`, kept in a collection keyed by `PaneId` rather than one boxed slot. The wire already supports this with no server change: `Connection::attach` (`crates/sdk/src/wire/connection.rs:369-375`) returns a fresh `stream` id in its `PaneAttached` reply for every call, opened with `Connection::open_stream(stream)` (`:122`), and `Incoming::StreamControl { stream, payload }` (`:62`) already carries that id on every frame afterward - one connection already multiplexes many streams by design; this requirement is the app actually using more than one at once, not a new wire capability.

A pane whose own program has ended is drawn exactly as today's one pane already is, generalised to its own rectangle with no new mechanism: `AttachedState.ended: Option<EndReason>` already drives `Render::render`'s own branch (`window.rs:1493-1537`) that keeps the pane's last screen drawn and appends `describe_end(reason)` below it - this is per-attachment state already, so keying the collection by `PaneId` (above) is the only change needed for it to work per pane.

Checked by: a capture-scenario still with two or more panes each running a different, independently recognisable program (for example two different shell prompts), proving two live streams are open and drawing at once; an app-crate test asserting `Connection::open_stream` is called once per attached pane, with the stream id that pane's own `PaneAttached` reply carried, never a second pane reusing the first's; a capture-scenario still with one pane's program exited and another still running, showing the first frozen with its own end-reason banner and the second unaffected.

### R5: Each attached pane declares its own grid size from its own rectangle, redeclared whenever the window resizes or the current tab's layout changes

Today `window.rs` calls `size::grid_size` against the window's whole `viewport_size()` in two places (`apply_startup_result`'s `declared_size`; `on_resize`'s `computed`) and declares it through `tab_target` (`startup.rs:107-109`'s own choice, made when every pane in a tab shared one size by construction). Once R2 gives every pane its own rectangle, each one's grid size is computed from that rectangle alone (after R3's own insets), through the same pure `size::grid_size`/`declare_if_changed` pair (`crates/app/src/size.rs`, unchanged), and declared via `declare_size` once per pane, against that pane's own `pane_target`, not the tab's - the per-tab `tab_target` this call used when one pane filled a tab is no longer the right granularity once a tab can hold several. Redeclared on every resize (as today) and on every layout change R10's own reconciliation produces (a split changes every sibling rectangle's size, not only the new pane's).

Read precisely against doc-15 R100, not collapsed into one floor: `size::grid_size`'s own existing arithmetic floors at one column and one row, a lower, purely defensive floor against a degenerate rectangle - it is not R100's own floor and does not by itself enforce it. R100 itself states three distinct cases: a split that would cross the 20-by-4-cell floor is refused by the kernel (nothing for this requirement to do); a resize is clamped at the floor (`Tree::resize_pane`, R21's own citation); and "a window growing smaller refuses and closes nothing: a pane may go under the floor that way, and its terminal is cropped" - the one case this requirement owns. This requirement's own rule for that case: once a pane's rectangle, after a window shrink, would compute a grid narrower than 20 columns or shorter than 4 rows, the app stops redeclaring a smaller size to the server at all - the last size at or above the floor stays declared - and instead draws only the portion of that still-declared, floor-sized grid that fits the now-smaller rectangle. This is R100's own "cropped," read literally: the terminal keeps the size the server and its program know it as, and the window simply shows less of it, never a grid size the server would have to refuse or the kernel's own floor was never asked to defend in the first place. The artifact's own 200-by-110px smallest pane (`project/Layout.dc.html`, "Split" story's "smallest" prop) is a third, pixel-level floor, upstream of this one entirely - doc-15 R78's own "the smallest a pane may be... follow[s] the design artifact" and R100's own last sentence ("the app keeps a floor of its own in pixels as well") are the same rule stated twice; it governs how small R2's own layout walk ever lets a *rectangle* get, before this requirement's own cell arithmetic ever runs on it.

Checked by: a capture-scenario with two side-by-side panes, each running a program that reports its own size back (for example `stty size`, echoed into the pane's own screen), proving the two differ and each matches what the layout-to-pixels function (R2) predicts for that rectangle, net of R3's insets; a window-less unit test of `declare_if_changed` called once per pane across a resize sequence, asserting each pane's own coalesced size is independent of the others'; a window-less unit test shrinking one pane's rectangle below the 20-by-4-cell floor and asserting no smaller size is declared, and that the render path draws a cropped view of the still-declared, floor-sized grid.

### R6: The pane holding keyboard focus is marked by switching the terminal's own background to its active theme colour, and its cursor animates there alone

Read directly from the artifact: "The active pane is the lighter surface, with the ramp caption and a filled cursor. Other panes keep their text at full strength" (`project/Organisms.dc.html`, the Pane story's own "Rules"), and "Surfaces step up in three fills: the window, a pane, the active pane" (`project/Tokens.dc.html`, "Rules: surfaces"). Checked directly in the code for how "the lighter surface" and the terminal's own content relate, rather than assumed: `terminal_element::terminal`'s own wrapper is `div().size_full().bg(theme.bg)` (`terminal_element.rs:179`) - the terminal's *content* sits directly on this one fill, with no separate surface layer behind it. `TerminalTheme` (`crates/ui/src/foundations/generated.rs:751-758`) already carries both `bg` and `bg_inactive`, and both are already numerically identical to the two surface steps the artifact names: `steg_dark().bg = 0x1c1b21` equals `surface_raised_dark()`; `steg_dark().bg_inactive = 0x141318` equals `surface_pane_dark()` (the light theme's pair matches the same way). `bg_inactive` is generated and exported but read nowhere in `crates/app/src` today - confirmed, zero hits - because only one, always-focused pane exists; this requirement is exactly: that one existing `.bg(...)` call reads `theme.bg` for the pane the server reports as current (R1) and `theme.bg_inactive` for every other drawn pane, rather than always `theme.bg`. No second paint call, no new foundations export, no colour literal - the mechanism and the two values already exist, unused.

The cursor's own fill-vs-hollow treatment is already built and unaffected by this requirement (`drawing-defects-seen-on-first-use.R1`/`.R2`, both `built`); what changes is only which boolean its own `pane_focused` parameter carries. `cursor_paint_plan`'s own two inputs stay "two separate booleans... never pre-ANDed by the caller" (`terminal_element.rs:489-493`'s own doc): `window_active` (GPUI's OS-level signal, `window.is_window_active()`, unchanged - a window with no OS focus at all still shows every pane's cursor hollow, per that existing rule) and `pane_focused`, which for each drawn pane now reads "is this the pane R1 names as the current tab's current pane," never hardcoded `true` the way the single-pane case reads it today. Read directly from the artifact's own Cursor atom rule, already cited in `the-cursor-animates-by-default`'s own area of concern C1: "It moves only in the active pane of the focused window... Everywhere else it is filled and steady, or the hollow outline" - with several panes this is exactly `window_active && pane_focused`, the same product `now_in_focus` already computes (`terminal_element.rs:1132`), now varying per pane instead of being the same value for the one pane every time.

Checked by: a unit test of the pure per-pane paint-plan function (given which pane the server reports focused, asserts the terminal element's own background reads `theme.bg` for it and `theme.bg_inactive` for every other, and that only the focused one's `cursor_paint_plan` ever receives `pane_focused: true`), plus a capture-scenario still with two or more panes, one focused, showing the fill difference and the cursor difference together.

### R7: A click inside a pane's own rectangle focuses that pane and only that pane

Mouse handling today is one window-level listener reading one `Bounds<Pixels>` (`AttachedState.last_bounds`, `window.rs:52`, read back by `on_mouse_down`/`cell_for_captured_event`) - exactly the "hit-test against a rectangle" shape this requirement generalises: a mouse-*down*'s point is tested against every drawn pane's own rectangle (R2) in turn, and the one that contains it both captures the gesture (the same `pointer_capture` mechanism already per-`AttachedState`, R4, so a drag that is later dragged outside that rectangle is never re-hit-tested mid-gesture - it keeps going to the pane that captured it until release) and is sent the server's own `pane.focus` request (`Tree::focus_pane`, `crates/kernel/src/tree.rs:964-986`, which already cascades to the tab per R85) over the app's existing connection, the same API surface a script uses (`.claude/rules/architecture.md`'s own rule that the app gets no private channel). A click outside every pane's rectangle (the gap, or the window's own padding) changes nothing.

Checked directly against the artifact for whether this one click is *also* delivered to the pane - as a mouse report to a program that has asked for them (R5 of `a-terminal-to-use-every-day`, built), or as the start of a selection (that intent's own R7, in tasks, not built): neither the Pane story nor the storyboards' own "Splitting a pane" flow (`project/Storyboards.dc.html`) says anything about a click's own double duty, and no story shows a pane gaining focus and a mouse report or a selection beginning from the same gesture. The artifact is silent; this spec decides, by the orchestrator standing in for the owner (area of concern C-click): a click that moves pane focus is swallowed by the focus change alone, delivered to neither a mouse-reporting program nor a selection - the next click, now inside the already-focused pane, is the first one either of those sees - one click does not mean two things at once, and the one case this costs anything (a program waiting on its own mouse reports) loses nothing it could not get from the very next click.

Checked by: a capture-scenario clicking inside a second, unfocused pane that has turned mouse reporting on, asserting no mouse-report bytes reach that pane's program for the focusing click itself, and that the same click's own focus-mark (R6) still moves there; a window-less unit test of the hit-test function returning a `Focus` outcome distinct from a `MouseEvent` outcome for the same input.

### R8: A typed key reaches only the pane the app itself most recently asked to focus, with no key lost to a race with the server's own reply

`AppWindow::on_key_down` (`window.rs:551-611`) is registered once for the whole window and today unconditionally resolves bytes against the one `Phase::Attached` state's own `writer` - there is no pane id anywhere in the path. `keys::key_to_bytes` (`crates/app/src/keys.rs:123-190`) itself is already pure and pane-agnostic and needs no change. What changes is the one step before it, and it must not be "whichever pane the latest server reply says is current": a key typed in the gap between a focusing click (R7) sending `pane.focus` and that request's own reply arriving would, under that rule, still reach the *previous* pane - the server has not yet told this client focus moved. This requirement instead routes by the app's own local belief, set synchronously inside the same click handler that sends `pane.focus`, never awaited from the server: R7's own hit-test already decides, at the moment of the click, which pane is to be focused, and that decision is what `on_key_down` reads from that instant on - the server's own eventual reply, and R10's own reconciliation, only ever *confirm* it (or, in the rare case of a second client racing the same pane at the same moment, correct it after the fact, which R10 already handles no differently from any other tree change this window did not itself cause).

Checked by: a window-less unit test of exactly this interleaving - a click event is dispatched, immediately followed by a key event, with no simulated server round trip in between - asserting the key's own bytes are sent to the newly-clicked pane's writer, never the one focused before the click; a capture-scenario `key` step immediately after a `mouse` step with no `wait_ms` between them, confirmed by the newly-focused pane's own program echoing the key rather than the previously-focused one.

### R9: A wheel gesture scrolls whichever pane the pointer is over, never only the focused one

`a-terminal-to-use-every-day.R3` (built) already gives one pane's own wheel-scrolls-its-view behaviour; it was written and tested against the one pane that exists today, where "the pane" and "the pane under the pointer" are the same thing by construction, so it does not itself say which one of several a wheel gesture should reach. The artifact is silent on this too (checked: no mention of wheel, hover or scroll scoping across panes anywhere in `Organisms.dc.html`/`Tokens.dc.html`). This spec decides, by the orchestrator standing in for the owner (area of concern C-click): a wheel gesture is hit-tested against every pane's own rectangle the same way a click is (R7's own mechanism, reused, not a second one), and scrolls (or, for a mouse-reporting program with no `Shift` held, reports to) whichever pane the pointer is actually over - never only the one holding keyboard focus, and never moving focus itself - avoiding the surprise of a wheel over a pane doing nothing, or scrolling the wrong one, just because that pane does not currently hold focus.

Checked by: a capture-scenario with two panes, the first focused, scrolling over the second (unfocused) pane and asserting its own scrollback offset moves while the first's does not.

### R10: A split or a close made from the command line is reflected in an open window at once, with no restart

The app subscribes to nothing today - grepped for `event.watch`/`TreeEvent`/`watch(` across `crates/app/src`, zero hits - and treats any incoming server event as a fatal protocol surprise (`client.rs:500-508`'s own comment: "no event subscription... this app's own design does not produce or expect"). `TreeEvent` (`crates/sdk/src/tree_event.rs:18-133`) already carries `pane.created`, `pane.closed`, `tab.created`, `tab.closed`, `pane.focused`, `tab.focused` and more, delivered over the same `event.watch` subscription the CLI's own `event watch` command already uses (`crates/server/src/dispatch/event.rs`); `event.watch`'s own reply is the shown session's `TreeSnapshot` as of that moment (`Runtime::subscribe`, `crates/server/src/runtime/attach.rs:275-299`). This requirement is: the app opens one `event.watch` subscription (filtered to the session it shows, per R1) alongside its existing connection, and on any `TreeEvent` that could change the shown tab's set of panes, its layout, or its focus (`pane.created`, `pane.closed`, `tab.created`, `tab.closed`, `pane.focused`, `tab.focused` at minimum), re-fetches that tab's current `TabTree` (`tab.show`) and reconciles: attaching R4's own per-pane state for a pane newly present, detaching one no longer present, and recomputing every rectangle (R2) and grid size (R5) from the fresh layout - never trusting an event's own payload for the layout or the focus path, since neither is carried on every event that can change them (named plainly in area of concern C-focus-event: `pane.split`'s own `PaneCreated` event carries no focus information even though the kernel auto-focuses the new pane, `Tab::split_pane`'s own doc, `tree.rs:844-846`).

Checked by: a capture-scenario using R11's new mid-scenario-mutation step to split or close a pane partway through the timeline, with stills sampled before and after showing the window's own set of drawn panes changed to match, with no restart of the app process between them.

### R11: The headless capture tool gains a step that runs a server-side mutation mid-scenario, sampling frames before and after it

R10's own proof needs a scenario that starts with one pane, performs a split or a close against the running server partway through the timeline, and captures stills on both sides of it, with nobody watching. Checked directly against the tool as it stands: `crates/app/examples/capture_scenario`'s `[[step]]` kinds today are `key`, `wait_ms`, `text`, `focus`, `scroll`, `pane_input` and `mouse` (`scenario.rs`'s `RawStep`); the driver's own one-time setup calls (`session.new`, `tab.new`, `pane.attach`, `pane.list`, `main.rs`'s `call()` helper) run only before the scripted timeline begins and are not reachable from a `[[step]]`. None of today's step kinds can invoke an arbitrary API method (`pane.split`, `pane.close`, `tab.new`, ...) once the timeline has started; `pane_input` only writes bytes into the one already-attached pane's own program. This requirement is a new step kind - naming the API method and its parameters, the same shape the driver's own `call()` helper already uses - that issues one such call against the server mid-scenario and resumes the existing wait/sample machinery afterward, wired into the same `SeqAdvances`/`NoOutput` confirmation logic the `key` step already uses. The new step blocks on the call's own reply and on R10's own reconciliation reaching the window before sampling resumes, never racing ahead of either - the same obligation `record-the-app-without-a-window.R5` ("frames are sampled on the tool's own clock, across every wait") and `.R6` ("a frame is never sampled before the pane's real output has arrived") already state for a keystroke or a line of program output, extended here to a server mutation, which is what keeps `.R2` ("two runs on the same machine give byte-identical images") true for a scenario that uses this step. This is a shared-tool capability, not app code, and is its own task.

Checked by: the tool's own fixture, the same pattern `record-the-app-without-a-window` used to prove its own requirements - a scenario exercising the new step and asserting the window's drawn state reflects the mutation on the very next sampled frame and never on an earlier one, run twice to confirm the two runs are byte-identical.

### R12: The `steg-ui` atoms, molecules and organisms that a pane's caption and the session's tab bar need are built

`crates/ui/src/atoms/mod.rs`, `molecules/mod.rs` and `organisms/mod.rs` are each still "Empty today (TASK-1.91)" (confirmed: 4-5 lines each, no component). doc-17's own four-level test (R119) and its rules for a component's public interface (R118, R120, R123, R125) govern what gets built and at which level; this requirement does not re-decide that test, only states that the pane caption (a molecule, by doc-10's own page table, "Pane header" under `DesignSystem.Molecules`) and the tab (also a molecule, `project/Molecules.dc.html`'s own "Tab" story: "One tab of the open session. The same part is used in the top bar and, indented, in the side bar") - and whatever organism arranges them, per doc-17's own test for that level - are the first things built in this package, since nothing in it exists yet. Unlike R2-R9's bare rectangles (which read `steg_ui::foundations` directly, the same way today's single bare pane already does, with no component of its own - doc-17's own scope note: "the terminal view... is not a component of this package's four levels unless its plan finds it should be"), a stateful, reusable caption and tab genuinely are a molecule each by doc-17's own test (built from atoms, doing one job, holding passing state such as hovered/pressed/active) - this is why R12 is this spec's own later requirement and not folded into R2-R9.

Checked by: doc-17's own existing mechanism, with no new proof infrastructure - `just check-ui-levels`/`check-ui-colours` (which already refuse a misplaced import or a colour literal outside foundations) and the gallery program showing the new molecules in every state, light and dark (R124).

### R13: Each drawn pane's caption shows its title, directory and status, per the design's Pane caption molecule, without yet drawing its control buttons

The artifact's own Pane caption molecule, demonstrated through its stories rather than a literal props table (`project/Molecules.dc.html`, "Pane caption"): a title ("zsh", "cargo test"), a directory ("~/src/steg", "steg-kernel"), an active/inactive state, and a status/progress state ("not active, quiet"; "running, 62%"). `steg_sdk::PaneRecord` already carries exactly the first three as plain data - `title`, `cwd`, `status` (`crates/sdk/src/record.rs:87-...`) - with no I/O or mapping needed beyond reading them. There is no slot in this molecule for a person-given label or a generated name (area of concern C-name): the caption's title is the running program's own title, not a name a pane carries, and `PaneRecord` has no `name` field today (`names-for-panes-nobody-named`'s own R10 adds one, still `in tasks`, not built). No control is drawn before it works: the caption's own "four buttons" (its breakpoint table names them, below) are R19's to draw and wire together, once they have an action to send - this requirement draws the caption without them, not a caption with four dead buttons.

The caption's breakpoints are in the artifact too, read directly (`project/Molecules.dc.html`, the Pane caption's own breakpoint table): full ("title, directory, status bar, four buttons") at 360px or wider, regular ("title, status bar, four buttons") under 360px, narrow ("title and four buttons") under 260px, compact ("title and close") under 200px - "dropped first: the directory, then the status bar, then split and fill. Never the title or close. A status dropped here is still on the tab's ring in the bar." These three pixel values (360/260/200) and the smallest-pane size (200 by 110px, `project/Layout.dc.html`, "Split" story's "smallest" prop) are in the artifact itself, but doc-10 (R79, "Values in the design that are not yet confirmed") names exactly these as the orchestrator's own picks, not yet confirmed by Bruk - this requirement uses them as the artifact's own current values, not as settled.

The caption's own height, `steg_ui::foundations::PANE_CAPTION` (`crates/ui/src/foundations/generated.rs:553`, `px(30.0)`, doc-commented "Design name: 'pane.caption'"), is drawn *inside* each pane's own rectangle (R2), not reserved by it: a pane's grid (R5) shrinks by 30px of height the moment its caption is first drawn, and is redeclared to the server exactly as any other layout change (R5's own "redeclared... whenever... the layout changes") makes it do. Whether this moves a given existing still is not predicted here: `R3`'s own `echoed-keys.toml` claim holds only up to this requirement, since that scenario's one pane has no caption drawn until R13 lands, and this spec does not assume whether every drawn pane gets a caption, including one never split, without the task actually building it reading the artifact to confirm. The task that builds this requirement re-runs every existing capture scenario and discloses whichever stills changed, the same form `the-cursor-animates-by-default`'s own C4 already uses for a comparable uncertainty ("the task building slice 1 must run all four scenario files that exist today and update whichever stills actually changed") - not a prediction of one specific still's outcome stated in advance.

Checked by: a unit test of the pure `PaneRecord`-to-caption-props mapping, plus a capture-scenario still with captions visible, each pane's own title, directory and status matching what its program actually is, and that pane's own grid one caption's height shorter than a rectangle of the same size would give with no caption drawn; every existing capture scenario re-run and whichever stills changed disclosed, per `.claude/rules/testing.md`, rather than assumed unchanged or assumed moved.

### R14: The tabs of the current session are shown in the bar

The Tab molecule (R12) is drawn once per tab the current session holds, in the session's own order (`SessionTree.tabs`, `crates/sdk/src/record.rs:217-224`). Read directly from the artifact for how one is told from another: the selected tab's own look is `background: {{c.raised}}` (the same "lighter surface" step R6 uses for a pane), full-strength bold text, and *no* status ring, "because its panes are in view and their headers carry the status" (`project/Tokens.dc.html`, "Rules: sessions and tabs"); an unselected tab is transparent (or a hover fill), dimmer regular-weight text, and keeps a status ring in one fixed slot at its own right end - the same slot a close button occupies on hover or keyboard focus, "so nothing moves sideways" (same rule). The whole tab is one clickable control (`role="tab"`, `project/Molecules.dc.html`'s "Tab" story markup).

Checked by: a capture-scenario still with two or more tabs, the selected one showing the raised fill, bold text and no status ring, the others their own dimmer text and ring in its fixed slot.

### R15: The headless capture tool gains a step that presses or drags at an arbitrary pixel point in the window, not only a terminal grid cell

Today's `mouse` step kind computes its pixel position from a grid cell through `AppWindow::pixel_for_cell` (confirmed: the step's own fields are `column`/`row`, dispatched at the pixel position that function reports) - it can only ever target a point inside a terminal's own content grid. The tab bar (R14), a pane's caption buttons (R13, R19) and the split handle (R21) are chrome outside every pane's content grid; none of them is addressable by today's step at all. This requirement is a new step kind, or a new optional form of the existing one, that dispatches a mouse event at an arbitrary pixel point through the same real `Window::dispatch_event`/`on_mouse_down`/`on_mouse_up`/`on_mouse_move` path the grid-cell form already uses - never OS-level input injection, the same constraint the existing step already honours. A drag (R21) is already expressible as separate down/move/up steps once each can be addressed this way; no new drag-specific step kind is asked for. The new step samples the next frame only once the dispatched event, and any input handling it triggers inside the app, have finished - the same obligation R11's own design states for a server mutation, kept here for a synthetic input event instead, so that `record-the-app-without-a-window.R2`, `.R5` and `.R6` stay true for a scenario that uses this step too. This is a shared-tool capability, its own task, and R16, R19 and R21 below each depend on it.

Checked by: the tool's own fixture, the same pattern as R11 - a scenario pressing at a named pixel point outside any pane's grid and asserting the dispatched event reached whatever is actually drawn at that point (a button, a tab, or the handle), run twice to confirm the two runs are byte-identical.

### R16: A person can switch tabs by clicking one

Needs R15. A click on an unselected tab's own rectangle (R14) focuses that tab's current pane the same way `tab focus` already does (`Tree::focus_tab`, `crates/kernel/src/tree.rs:1003-1020` - sets the session's current tab only, per decision-5's own one-directional cascade, pane focus never follows automatically), and the window redraws the newly current tab's own panes (R1-R9, R13, R14) through the same reconciliation R10 already builds.

Checked by: a capture-scenario using R15's own step to click an unselected tab's own rectangle, then a still showing that tab's own panes drawn afterward in place of the previous tab's.

### R17: A key moves keyboard focus to the pane in a given direction, wrapping at the edge when asked

A default key binding (Q2, below) for each of the four directions moves to the neighbouring pane, wrapping at the edge. The window picks that pane from the layout it has drawn, with the same sdk layout functions the kernel's own `Tab::neighbour` uses (R113's rule), and sends `pane.focus` naming it, the request a click sends (R7). It does not send `--direction`: the server's layout can be newer than the drawn one, and the window would then not know which pane its typed keys should reach (R8). There is no new kernel, server or sdk work.

Checked by: a capture-scenario `key` step with three or more panes, asserting (via a still, or a confirm step keyed to the next output) that the neighbour in the given direction now carries the focus mark (R6), including the edge and wrap cases.

### R18: A key switches to another tab of the current session

A default key binding (Q2) sends the same `tab.focus` request R16's click already does, for the tab in a given position or direction among the session's own ordered tabs (`SessionTree.tabs`).

Checked by: a capture-scenario `key` step with two or more tabs, a still showing the newly current tab's own panes drawn, the same assertion R16's own still makes.

### R19: Splitting, closing and creating a tab can each be done from the window, with no command line, drawing and wiring the caption's own control buttons

Needs R15 for the click itself. The pane caption's own "four buttons" (R13's breakpoint table, drawn without action there) are drawn here, at full width, wired to send a request as soon as each is drawn - their exact icons are the artifact's own Pane story to read directly when this is built (area of concern C-buttons) rather than guessed at here, but at minimum a split and a close are among them, each sending the same `pane.split`/`pane.close` request the CLI already does (doc-2 section 8). A close may be refused exactly as the CLI's own is - `closing-an-idle-pane.R1`/`.R2` (built): a plain shell pane with no foreground job closes without `--force`, one with a foreground job still refuses without it - and this window's own close button carries no `--force` of its own, so a refusal is the expected outcome for a pane with a foreground job, not an error this requirement papers over. Creating a tab is a click on the "+" affordance the artifact draws on a session's own row when it is selected (`project/Molecules.dc.html`'s `.lv-srow.on .lv-plus` rule: visible only on the active session's row, "the same place a close button occupies elsewhere"), sending the same `tab.new` request. Each of these three actions is reflected in the same window at once through R10's own reconciliation - the window never needs telling twice that a split it made itself happened, the same path a split made from the CLI already uses.

Checked by: a capture-scenario using R15's own step to click a caption's own split or close button, or the session row's own "+" affordance, each followed by a `tab.show` readback showing the tree changed the same way the matching CLI command would; a capture-scenario clicking close on a pane with a foreground job, asserting the pane is still there afterward, the same refusal `closing-an-idle-pane.R2`'s own test already proves at the CLI.

### R20: Each of splitting, closing and creating a tab done from the window has its own default key binding

Alongside R17 and R18, the same action-dispatch layer gains three more entries (Q2) sending `pane.split`, `pane.close` and `tab.new` - no further kernel, server or sdk work; these three requests are exactly the ones R19's own buttons send. While a split this window asked for is not yet drawn, another split or a close from a key is dropped, not queued: the pane it would act on is still the one that was split.

Checked by: the same mechanism as R17, one `key` step per bound action, asserting the same tree change R19's own click proves.

### R21: Dragging a split handle resizes the two panes it separates

Needs R15 for the drag itself (a down, a move with the button held, and an up, each addressed at the handle's own rectangle - never inside a pane's grid). Read directly from the artifact (`project/Molecules.dc.html`, "Split handle"): drawn 6px wide at rest, identical to the plain inter-pane gap (`background: transparent`, the same `Nothing is separated by a line` rule R3 already cites) until hovered or keyboard-focused, when a short neutral "pill" appears (`background: var(--outline)`), turning the accent/session colour while actively held (`:active{background:var(--acc)}`); `cursor: col-resize`; a double-click sets the two sides equal. The handle carries `role="separator"` `tabindex="0"` `aria-label="Resize"` in the artifact's own markup. Dragging sends the same `pane.resize` request the CLI's own `--direction`/ratio mechanism already resolves (`Tree::resize_pane`, `crates/kernel/src/tree.rs:895-905`, which already clamps at R100's floor rather than refusing) - the app computes a new ratio from the drag's own pixel delta against the split's own total extent, the one piece of client-side arithmetic this requirement needs that nothing else in this spec already does.

Checked by: a capture-scenario using R15's own step to press, move and release at the handle's own rectangle, with a `tab.show` readback before and after showing the ratio changed by the drag's own delta; a unit test of the pure delta-to-ratio function, including the floor R100 already clamps at.

### R22: A command typed at a shell prompt shows finished or failed in the window

`PaneRecord.status` and the `pane.status_changed` event already exist and already travel the wire (kernel: `crates/kernel/src/terminal.rs`'s OSC 133 reading; sdk: `PaneRecord.status`); confirmed directly, nothing in `crates/app/src` reads a pane's status at all today. This requirement is the app reading each drawn pane's own `status` (seeded from `TabTree.panes` at attach, updated by R10's own event subscription) and showing it in that pane's caption (R13) per decision-7's own M1 scope (doc-10's own table: "the ring and bar for running with unknown progress, finished, and failed... known from the exit status alone" is M1; the six-section ring for known progress is M2). The showing needs no new kernel, server or sdk work. What it shows depends on the shell sending prompt marks, which a stock zsh does not: R24 makes it.

Checked by: a capture-scenario running a command that exits non-zero, with a still after it showing the failed indicator in that pane's own caption, and another ending in exit code 0 showing finished; a unit test of the pure status-to-indicator mapping.

### R23: A session is still there after quitting and reopening the app, proven end to end

**The app opens the session last used** (decided by Bruk, 2026-12-24): the one an app window showed last, whether the window was closed or the app quit. The app remembers it, since which session a window shows is the app's (doc-15 R87), and shows that session's current tab and pane. When there is none to go back to - a first run, a session that has ended, or a server started since - it finds or makes the session labelled `steg-app`, as before. A session of an earlier server never counts, even if one in the new server has the same identifier.

Checked by: tests with no window, against one real server: with another session shown last, a second run opens that one and makes none; with nothing remembered, with one that has ended, and with an identifier remembered from an earlier server, it opens `steg-app`.

As first written, and still true of `steg-app`: today's mechanism already works piecemeal and needs no new code for this requirement alone: `find_or_make_session` (`crates/app/src/startup.rs:386-415`) already finds or makes one labelled session (`SESSION_LABEL`, `startup.rs:59`) and reattaches to it, and a terminal's screen is already re-read whole on reattach. What does not exist is a test that proves the whole path end to end - this is the old board's TASK-1.65, carried into this intent's own outcome. Checked by a functional test with no window (`crates/app/CLAUDE.md`'s own rule: "what can be decided without a window is a plain function tested without one"): against one real server, run the app's own startup resolution twice in sequence - simulating a quit and a reopen - and assert the second run finds the same session, tab and pane the first run did, rather than minting a fresh one.

### R24: In a stock zsh with nothing set up by the person, a command they type shows as running, then finished or failed

A shell pane (`Program::Shell`) whose login shell is zsh sends OSC 133 `C` when a typed command starts and `D` with its exit code when it ends, with no change to any file of the person's. The kernel already turns those two marks into the pane's status, the caption already draws it (R22), and an unselected tab's ring already draws its most pressing pane's (R14; the selected tab shows none, decision-7 point 2). doc-9 R14 and decision-7 already ask for this in the first release; what is missing is the shell's half, found while delivering pull request 288. An empty line at the prompt starts and ends nothing. A pane started with a command, and a login shell other than zsh, start exactly as they do today.

Checked by: a functional test with a real server and a real `/bin/zsh`, a throwaway home and no setup, typing a command that waits, one that exits 0, one that exits 7 and an empty line, and reading each `pane.status_changed` event; a capture-scenario still of the caption for running, finished and failed, and of another tab's ring, each from a command typed at that prompt.

### R25: The person's own zsh configuration loads exactly as it would without steg, and that can be seen

The same files run, in the same order, once each, with the same `ZDOTDIR` (unset when it was unset), and the history file is the same one. Nothing is written in the person's home or in their `ZDOTDIR`. If steg cannot put its own part in place, the shell starts without it: the person loses the status, never their configuration. This keeps `a-terminal-to-use-every-day.R2` true.

Checked by: a functional test that starts the same throwaway configuration with and without steg's part and compares what each records - the order `.zshenv` and `.zshrc` ran, `ZDOTDIR`, `HISTFILE`, an alias and the prompt - once with no `ZDOTDIR`, and once with a `.zshenv` that sets one; a test that a shell still reads its `.zshrc` when steg's part cannot be written; and a still showing a prompt and an alias from a `.zshrc` beside the status, so a person can see both at once. In their own pane a person sees their own prompt and aliases, and `echo $ZDOTDIR` prints what it prints in any other terminal.

### R26: The sixteen terminal colours are the design's, in a light window and in a dark one

Text, background or underline that a program gives one of the sixteen colours is drawn with that colour's value from the design: "steg dark" in a dark window, "steg light" in a light one (`project/Details.dc.html`, boards 01 and 02; `ansi` in `crates/ui/src/foundations/generated.rs` already holds the same 32 values). When the window changes between light and dark, everything in it changes, scrolled-back output included, with nothing sent by the server. A light and a dark window on the same pane are both right.

Checked by: a kernel test that a cell keeps its colour's number, on the live screen and in a page of scrollback; app tests that one run resolves to the light and the dark value for foreground, background and underline, inverse included, and that a run shaped in one appearance is not reused in the other; stills of the sixteen colours in light and in dark (R28).

### R27: A colour a program sets for itself is drawn as the program set it

This covers a 24-bit colour, one of the 240 colours above the sixteen, and one of the sixteen that the program has changed with OSC 4. After OSC 104 puts a changed colour back, it is the design's again. The design is silent on the 240, so they stay the standard ones.

Checked by: kernel tests for each case, OSC 4 on a colour already on the screen among them; the stills for R26 also show a 24-bit colour and one of the 240, the same in light and in dark.

### R28: The headless capture tool draws a scenario in dark when the scenario asks

It can only draw light today: GPUI's test platform always answers light, and its `set_window_appearance` does nothing. R26 cannot be shown without this. A scenario that does not ask is drawn in light, as now.

Checked by: a parser test; a still of one scenario in light and in dark; an existing scenario's stills unchanged.

### R29: The bar shows every session on the server

The open session's name comes first in its own track, ahead of its tabs. Every other session is a chip after the track, in the server's order (`project/Tokens.dc.html`, "Rules: sessions and tabs"; `project/App.dc.html`, `{{openName}}` and `closedSessions`). A chip shows no status and no colour. A session made or ended anywhere, the command line included, appears or goes at once.

A session with no label is shown by its position, the number `steg session show` already takes. The design is silent on this. A label cannot be only digits, so the two cannot be confused.

When the tabs would go below 120px, every chip shortens to its first two letters together, before any tab shrinks (`project/Molecules.dc.html`, "Session chip").

Checked by: unit tests of the names and widths; stills with one session, with three, and short of room; a still before and after a `session.new` and a `session.close` made mid-scenario.

### R30: Clicking a chip, or a key for the previous or next session, shows that session in the window

The window shows that session's current tab and pane. The keys go through the sessions in the server's order and round at the ends, counting from the session last asked for; the plan picks the letters, with Cmd held (Q2). The session left behind becomes a chip and keeps running. Nothing on the server's focus changes and no other window moves: which session a window shows is the window's own (doc-15 R87, R88).

**Between asking and the new session being drawn**, the old one is still on screen but nothing reaches it (R8's rule). What is typed or pasted is held, and sent in order to the new session's current pane once it is drawn. A key or a click that acts on a pane or a tab does nothing. Asking for another session, or for the one still shown, discards what was held for the first. If the switch fails, the window stays on the old session, what was held is discarded, never sent there, and the keys typed after that go to it as before.

Checked by: a test that clicks a chip and types at once, with no server reply in between: nothing is written to the old pane, and the keys arrive in the new one in order; the same with the key in place of the click; the same with a switch that fails, where the held keys reach neither and the next key reaches the old pane; a capture-scenario with a `key` step straight after the `mouse` step and no `wait_ms`, then a switch back by key, with the first session's output still there; a test that a switch sends no focus request.

### R31: The open session is drawn in its own colour

Its colour is the tint of its track, the cursor, and everything else that takes the session colour today (`project/Tokens.dc.html`, "Rules: colour"; doc-10 R26). Every session is violet now, though the server already gives each its own. A person can choose it (R57, R58), and the window's ground takes it too (R59).

Checked by: a unit test of the five colours in light and in dark; R30's stills, where the two sessions differ.

### R32: A person can make a session from the window

A "+" after the last chip, and Cmd-N, make a session and show it (`project/App.dc.html`, `aria-label="New session"`; `project/States.dc.html`, "Empty window", for the key). It is labelled `scratch-1`, or the next number not in use: the design's own mock names them so. Holding Cmd-N makes one. What is typed before it is drawn is held for it, as in R30, and discarded if it cannot be made.

Checked by: capture-scenarios for the key and the click, each with a `session.list` readback; a test that types straight after Cmd-N; a unit test of the number chosen.

### R33: When the open session ends, the window says so and offers what to do next

It does not jump to another session (`project/States.dc.html`, "Empty window"). In place of the panes:

- others remain: "<name> has ended", and their chips to click. Under it, when closing its last tab ended it: "Its last tab was closed. Nothing else is open in this window." When the session was ended as a whole, by "Session: End" or `session close`, or the window cannot tell: "Nothing else is open in this window. Pick a session in the bar, or start a new one." (`project/App.dc.html`, `empty.text`);
- none remain: "No sessions yet", "A session is a group of tabs that keeps running when you close this window."

Both have a "New session" button showing Cmd-N. Typing goes nowhere: with no session open there is no pane to take it. Only Cmd-N, R30's keys and the palette's (R34, R36) act, next going to the first session and previous to the last. The design's "Cmd-P to go to anything" arrives with the palette (R34). Today the last pane stays, with "the pane was closed" under it.

Checked by: a unit test of the words for each way a session ends; a test that a key typed here is sent to no pane; stills of both, and one showing a new session made from there.

### R34: Cmd-P, or a button in the bar, opens a list of every pane on the server, and choosing one goes there

The button is at the right end of the bar (`project/App.dc.html`, `aria-label="Command palette"`). The box, its rows and its footer are the design's (`project/Organisms.dc.html`, "Command palette"; `project/Molecules.dc.html`, "Palette row", "Palette input" and "Empty result"; `project/Tokens.dc.html`, "Rules: palette").

- **A row is a pane:** its status ring, or the pane icon when it has none; its title; "session · tab"; its folder. Typing keeps the rows whose title, session, tab or folder contains what was typed, in any case, so a session or a tab is found by its name. All of them can be reached: the list scrolls.
- **Order:** panes whose status is failed come first, under "Needs you". The rest are under "Recent": the last ones used in this window first, then the server's order. Once something is typed that heading is "Matches". The pane you are in is last.
- **Choosing**, with Up and Down then Return, or a click, closes the palette and shows that pane, in whatever tab and session it is. What is typed next is held for it as in R30, and discarded if it cannot be shown.
- **Nothing matches:** the design's words, and Return does nothing.

The empty window (R33) gains the design's "Cmd-P to go to anything".

Checked by: unit tests of the rows, their order and the match; a test that chooses a pane in another session and types at once, and one whose pane has gone; a capture-scenario by key and by click, with stills at rest, narrowed, and with nothing matching, in light and in dark.

### R35: While the palette is open nothing reaches a program, and it can always be closed

- **From the key or click that opens it**, before any answer from the server, every key, paste, input-method text, click and wheel gesture is the palette's or goes nowhere. No other shortcut acts on what is behind it, Cmd-W included. What was typed before that still goes where it was going.
- **Escape closes it**, whatever is typed, listed or awaited. So does a click outside the box. During an input-method composition the first Escape ends the composition. If the connection is lost it closes by itself.
- **The key that closes it is spent:** held down, it does not repeat into the pane.
- Cmd-P while it is open empties it.

Checked by: a test for each kind of input with the palette open and the server silent, asserting that nothing is written to any pane; the same with Return and Escape held; a test of each way to close it, in each of its states.

### R36: Shift-Cmd-P lists every action the window has, and Return runs one

It opens the palette with ">" typed; typing ">" first in an open one does the same, and Backspace over it returns to R34's list. An action is named by what it acts on, then what it does, with its shortcut beside it: "Pane: Split right", Cmd-D. Typing narrows by title.

Listed: everything with a shortcut, except the nine that pick a tab by number, which R34 covers. "Tab: Close" is listed too, with no shortcut beside it because it has none; it closes the current tab, as the tab's own close button does. An action the window cannot do yet is not listed: filling the tab, renaming, moving the bar, plugins, and every setting but the theme (R61). Each joins with the work that builds it.

Running one closes the palette and does exactly what its shortcut or button does, to the current pane or tab.

Checked by: a unit test that every bound action is listed with its key, so a new one cannot be forgotten; a test that each does what its key or button does; a capture-scenario that splits a pane from the palette; a still.

### R37: Closing something that is running asks first

Closing a pane or a tab that has a program running opens the palette at a question (`project/States.dc.html`, "Closing something that is still running"): "Close tab: tests", "Keep it running" selected, "Close anyway", and what is running (below). Only "Close anyway" ends it. Return, Escape and a click outside all keep it, and typed letters do nothing. Today the close is refused and nothing says so.

The server decides what is running, as now (doc-15 R127): an idle prompt or an ended program closes at once. If what was to be closed goes away by itself, the question does too.

**It says exactly what is running.** On a refusal the window reads the panes again, then opens the question. Those that block a close (R40) are what is running, as of that reading:

- they are named by their titles: "cargo test is still running", "cargo test, vim are still running", with "ends cargo test" beside "Close anyway". One with no title but its shell's own is "a program".
- If none is running any more, it says "Nothing is running in it now", and still asks.

**A close is forced only when the question said something is, or may be, running.** After "Nothing is running", "Close anyway" sends the close without force. In `a; b` the reading can fall between the two, and `b` must not be ended unseen. If the server refuses, the window reads the panes and asks again, with "Keep it running" selected.

**An older server does not say** (or the reading fails). Then nothing is claimed that is not known. A pane is known to be running from its status, or from `program_status` if it was started with a command; any other live shell is unknown, not idle. With an unknown pane, a tab says "cargo test is still running, and there may be more", or "At least one program is still running" when none is known; a pane says "A program is still running". "Close anyway" then has "ends everything in it" beside it.

**The question comes after the server's answers, so it may come late.** Only a key pressed after it is drawn can answer it. A key already down then, such as the Return that ran "Pane: Close", does nothing to it until it is let go and pressed again. If the palette is open when they come, the question is not shown, then or later: the list keeps its keys, nothing is closed, and the close can be asked for again.

Checked by: tests that a refusal opens it, that each way of keeping sends nothing, and that "Close anyway" closes that pane or tab and no other; a test of the words for a marked shell, an unmarked shell, a command pane, a tab with a marked and an unmarked one beside an idle shell, and one where all has ended since; a test that confirming after "Nothing is running in it now" sends no force, and that a refusal then asks again, names what started and ends nothing until that is confirmed; the same words from a server that does not say; a test of Cmd-W, then Cmd-P, then the refusal, then Down and Return, which goes to the listed pane and sends no forced close; a test of "Pane: Close" run with Return held through the refusal, which leaves the question open; a capture-scenario closing a tab that runs `sleep`, kept and then closed; a still.

### R38: A whole session can be ended from the window, and it asks first

"Session: End" joins R36's list. Unless a person has turned the question off (R63), it asks as R37 does, even when nothing is running: "Keep the session" selected, "End it" with how many tabs it closes. R37's rule for a key already down holds here too. Ended, the window shows R33.

The footer counts as R37 does: "2 programs are still running", or "Nothing is running in it", idle prompts included. Until the panes have been read it says "Programs may be running in it". From an older server it says "At least 2 programs are still running" or "Programs may be running in it" when any pane is unknown.

"End it" follows R37's rule for force: after "Nothing is running in it" the close is sent without it, and a refusal reads the panes and asks again.

Checked by: tests that it asks with nothing running, that keeping sends nothing, and that Return held from the list answers nothing; a test of each footer, from a server that says and from one that does not, among them a session whose only pane is an unmarked shell running a program, one with a marked and an unmarked shell, and one of idle prompts; a test that "End it" after "Nothing is running in it" sends no force, and that a program started since makes the server refuse, is counted by a second question, and is still running until that is confirmed; a capture-scenario that ends the open session; a still.

### R39: Typing "?" first lists what the palette can do

Three rows: go to a session, tab or pane; run an action; this list. Return on one switches to it (`project/States.dc.html`, "Palette: help"). Backspace returns to R34's list.

Checked by: a unit test of the three and where each leads; a still.

### R40: A pane's record says whether closing it would be refused

`pane.list` and `pane.show` give each pane a true or false `blocks_close`, from the same check that refuses a close, so the two cannot disagree. True means a foreground job in a shell, or a command that has not ended (doc-15 R127), and also when the server cannot tell. The field is added and nothing else changes: an older client ignores it, and a newer one reads its absence as "not said", never as false. The tree `event.watch` starts with may leave it out, since it would be out of date at once.

Checked by: a server test that compares it with what a plain close does, for an idle shell, a shell with a foreground job and no marks, one with only a background job, a running command and an ended one; a test that a record without the field decodes as not said.

### R41: Cmd-F finds text in the current pane, scrollback included

The field, its fills and its buttons are the design's (`project/States.dc.html`, "Search in a pane"; `project/App.dc.html`, `aria-label="Find in this pane"`). It takes the place of the directory in the pane's caption; the status bar and split buttons step aside while it is open. "Pane: Find…" joins R36's list.

- **Matching:** the text as typed, in any case, anywhere in what the pane keeps, also where a long line wraps onto the next row. Every match in view has the quiet fill; the current one has the session colour, with its text in the ground colour.
- **Which is current:** the last match at or above the bottom of the view as it was when find opened, or the first below it if there is none. Editing the text chooses again from that same place, not from where a match has since scrolled the view. Nothing is chosen, and the view does not move, until every row between that place and the match has been read. If that place is gone (the width changed), or the field has moved to another pane (R42), it is the bottom of the view at that moment.
- **Stepping:** Return, or the button, goes to the next match down, and Shift-Return to the one above. Both wrap. The match is scrolled into view, however far back it is.
- **The count** says "2 of 5", numbered from the top, or "no matches", as the design does. Until everything has been read it says "searching", and stepping goes only among those found. At most 1,000 matches are kept above that place and 1,000 below it, the nearest on each side. When some are left out, the count is of those kept, with a plus: "2 of 1000+".
- **Output that arrives meanwhile** is searched too. It moves neither the view nor the current match, unless the current match is itself overwritten or no longer kept.
- **It never says "no matches" without having looked.** In a full-screen program (the alternate screen) it says "not in full-screen programs"; from a server too old to search, "needs a newer server"; if a search fails, "search failed", and Return tries again.

Checked by: unit tests of the choice, the steps, the wrap and each text of the count; a test that a match thousands of rows back is drawn after one step; tests of find opened with more than 1,000 matches below the view, which chooses the nearest above and does not jump down, and of a second letter typed after the first has scrolled the view; a capture-scenario that finds text in scrollback, steps both ways and closes, with stills in light and in dark.

### R42: What is typed for the find field never reaches a program, and find can always be closed

- **From the Cmd-F that opens it**, before any answer from the server, every key, paste and input-method text is the field's or goes nowhere. If another pane is on its way (R30), the field opens there, and what follows is still the field's. If that pane cannot be shown, the field opens in the one that stays, with what was typed for it: here R30's rule that later keys go to the old pane waits until find is closed.
- **Escape or the close button closes it**, whatever is typed or awaited. During an input-method composition the first Escape ends the composition. The view stays where it is, as the design says. The key that closes it is spent: held down, it does not repeat into the pane.
- **Another of steg's shortcuts, the palette's included, or a click in another pane, tab or session** closes it and then does what it always does. Cmd-C still copies a selection, Cmd-V pastes its first line into the field, and Cmd-F again empties it: these keep it open.
- **It never closes by itself onto a pane.** If the current pane changes without the person asking (it closes, or a command line moves the focus), the open field goes with it and searches the new one. With no pane left (R33), or the connection lost, it closes, and typing goes nowhere.

Checked by: a test for each kind of input with the field open and the server silent, asserting that nothing is written to any pane; the same with Return and Escape held, with Cmd-F during a tab switch, during a session switch, and during a session switch that fails, where the text is in the field and no pane has received any of it, and with the pane closed, and the focus moved, from outside while typing; a test of each way to close it, in each state of the count.

### R43: Searching never holds up the window, a program or another pane

The server reads the pane a part at a time, each part limited by the number of cells and not of rows, so wide panes are covered too. The limit is set from measurements at 10,000 rows, and a part takes about as long at the newest end of the scrollback as at the oldest. Between parts the pane takes its input and output as usual. The window has one request out at a time, asks for the next part only once the last is answered, and asks for nothing more of a text that has been changed or a field that has been closed.

Checked by: a server test that no request reads more than the limit, on 10,000 rows, on very wide rows and on one line that wraps over thousands of rows; the time of a part at each end of 10,000 rows, on the pull request; one that input sent between two parts is written before the second is answered; an app test that typing ten letters quickly leaves one request out, and that a late answer for an older text is ignored.

### R44: The server finds text in a pane for any client

A new method, `pane.find`, takes a pane, a text and where to start, and searches one part (R43) towards older rows. It answers with the matches found, newest first, each by the identity of its rows (as `pane.page` names them) and its columns, and with where to go on from, or that nothing is left. It says when the rows asked about are gone, and when the alternate screen is up, instead of answering that there is no match. Nothing is kept in the server between two requests. An empty or over-long text is refused.

Checked by: server tests of a match in scrollback, on the live screen, across a wrap, across two parts, beside wide characters, after combining marks and in another case, one where changing case changes a letter's length among them, each found exactly once and at its right columns; of a pane whose program has ended; and of rows gone and the alternate screen.

### R45: The window has one strip at its top, holding the traffic lights and the bar

No title bar is drawn above the bar. The bar stays 40px high, with macOS's own close, minimise and zoom buttons at its left, centred on its height, and the track, or the first chip when no session is open, starting 86px from the window's edge. That is `project/App.dc.html`'s top bar (`aria-label="Sessions and tabs"`): 14px, three 12px lights 8px apart, 14px, then the bar's 6px gap. The panes start where the bar ends, as now. While the window is connecting or disconnected the strip is there with the lights and no tabs.

Checked by: a unit test of where the track starts; stills with a session open and with none, showing the room; the lights by hand (C-title-bar).

### R46: Empty bar moves the window, and a double click on it does what macOS is set to do

Empty bar is all of the strip but its tabs, chips and buttons, so the open session's name is part of it. Dragging it moves the window. Double-clicking it does what System Settings has for a window's title bar: zoom, fill, minimise or nothing. Both also work while connecting or disconnected. A press that starts on a tab, a chip or a button never moves the window, however far it is dragged, and two quick clicks there never zoom it. A press on empty bar takes no keyboard focus and reaches no program. While the palette is open its scrim covers the bar, and a press there closes the palette, as elsewhere.

Checked by: tests, with the window's move replaced by a record of being asked, of a drag and a double click begun on empty bar, on the name and on each kind of control, attached and not; the movement itself by hand (C-title-bar).

### R47: In full screen the bar starts at the window's edge

There are no lights in the strip, so no room is left for them: the track starts 6px in, as it does today. Leaving full screen brings back the lights and their room.

Checked by: a unit test of the layout in both states, and one that a window that changes state is drawn with the other; the change itself by hand (C-title-bar).

### R48: The tabs that fit are whole and can be clicked, down to the smallest window

The room for the lights comes out of what the tabs and chips share, and R29's order holds: chips shorten before a tab goes below 120px. The smallest window becomes 350px wide, from 212px, so that it holds the lights, a 72px name, one tab at 72px and the three buttons. When a longer name would push those out, the name is cut with an ellipsis, to no less than 72px. Tabs that do not all fit scroll (R55).

Checked by: unit tests that nothing in the bar passes the window's right edge, at 350px and at 900px, with a short and a 240px name, one tab and many, in and out of full screen; the existing scenarios that click in the bar, with their points moved.

### R49: A pane whose program has ended says what can be done with it

Under the output are two lines, muted and in the terminal's font (`project/States.dc.html`, card 02): "Program ended." or "Program ended with code 1.", which are drawn today, then "↵ run it again   ⌘W close". Neither can be selected, copied or found, and the pane has no cursor, as today. Cmd-W closes the pane without asking, as today. A pane too full for both lines loses the empty line first, then its top rows. Without a server there is nothing to offer, so only the first line is drawn; so too for a pane that was closed.

Checked by: unit tests of the words and where they go; a test that Cmd-W closes an ended pane; stills in light and in dark, with a little output and with a full pane.

### R50: Return runs the same command again, in the same pane and directory

The output stays, and what the new run prints starts on a line of its own under it. The new run starts as in a new terminal: on the main screen, with no mode, colour, hidden cursor, title or reported folder left by the last one, at the pane's present size. Its directory is the one the pane was started in, not one the last run moved to. The pane is then live as before: its status is running, its cursor is back and it takes keys. Every window showing the pane follows, whoever asked. Keys pressed after Return and before the pane is live go nowhere.

If the server refuses because the pane is running already, or has run and ended since, nothing went wrong: the window follows the pane as it now is and says nothing of it. If it cannot be run, because its directory or program has gone, the output stays and the second line says "could not run it   ↵ try again   ⌘W close". With a server too old to know how, it says "needs a newer server   ⌘W close".

Checked by: server tests of a second run's output under the first's, its size, its directory after a run that reported another, one after a program that died in the alternate screen with the mouse on, and each refusal leaving the pane as it was; window tests that a second client's pane goes live too, that a refusal for a pane already running shows it live and never "could not run it", and of a run that ends before the pane is attached again; a capture-scenario that ends, runs again and ends.

### R51: No Return runs a program by accident

Only a plain Return, pressed in the current pane once the offer has been on screen for half a second with no other key pressed, runs anything. The half second starts again at each key press. A Return that ends typed text runs nothing either, however long after it comes, whether the text was typed before the end or after: it is taken as that line's end, and the next Return counts. Text typed to a full-screen program is no such line, so "q" in htop leaves the first Return free. So none of these does: a Return held since before the end, or its repeats; one meant for the program that has just ended; the second of two quick ones; `ls`, a pause and Return; one typed while a tab or pane is on its way; one that ends a composition, or is pasted; one that opens, closes or answers the palette or the find field; one held from another pane. With the offer scrolled out of view, Return only brings it back. One request is sent at a time, and it names the ending it was offered for (R52), so two windows run it once between them, even when that run is over before the second asks.

Checked by: a window test of each of these that asserts no request is sent, and of one Return after the wait that sends exactly one; a test of `q` typed on the alternate screen, after which the first Return counts; a server test of two requests naming one ending, the second refused both while the new run lasts and after it.

### R52: The server can run an ended pane's command again, for any client

A new method, `pane.start`, takes a pane whose program has ended and runs it again. A pane's runs are numbered, and an attach reply says which run it shows. The request may name the run whose ending was seen, as the window always does (`--run`), and is refused if the pane has been run since. It is `steg pane start` on the command line, prints nothing, and needs no new verb: `start` is in doc-2's closed set, whose section 8 gains the row. A pane whose program is running is refused with status 1, as is one whose command or directory has gone.

Checked by: a server test and a command-line test of each.

### R53: A button that is only an icon says its name and its shortcut

Resting the pointer on one for half a second shows a tooltip (`project/Atoms.dc.html`, card 08). Its text is the name, then two spaces and the shortcut if there is one:

| Button | Tooltip |
|---|---|
| New tab | "New tab  ⌘T" |
| Close, in a tab | "Close tab" |
| New session | "New session  ⌘N" |
| The palette's | "Command palette  ⌘P" |
| The two splits, muted or not | "Split right  ⌘D", "Split down  ⇧⌘D" |
| Close, in a pane's header | "Close pane  ⌘W" |
| The two beside the find field | "Next match  ↵", "Close search  esc" |

It is drawn as the card has it: 12px text on `surface.overlay`, with 4px above and below, 8px at the sides and 8px corners. It sits beside the button, 10px away and centred on it: to the right, or to the left where the right has no room. It never covers its own button and never passes the window's edge. It fades in over 120ms, or appears at once with Reduce Motion, after the same half second.

Checked by: a unit test of each button's text, with the shortcut read from the table of key bindings where it is in it; a unit test of where it goes, at each edge and in the smallest window; a window test that nothing shows before half a second and the tooltip does after; stills in light and in dark, and a recording of it fading in and out.

### R54: A tooltip is never in the way

When the pointer leaves the button it fades out over 120ms, or goes at once with Reduce Motion. It goes at once, even while fading, on a press, a scroll or a key press, when the window stops being the active one, and when its button goes away or is covered by the palette. Any of these, the pointer leaving included, also ends the half second's wait. It does not come back until the pointer has left the button and returned. It takes no click, scroll or keyboard focus, shown or fading: what is under it gets them. Moving to the next button starts a new half second at once, whether or not the last tooltip is still fading.

Checked by: a window test of each of these, while waiting, while shown and while fading out; that leaving fades it over 120ms, and not with Reduce Motion; that the next button's tooltip comes half a second after the pointer reaches it, with the last one still fading at the start; and of a click where the tooltip is, shown and fading, reaching what is under it.

### R55: When the tabs do not all fit, they scroll, and none is out of reach

Every tab is in one row, in order. "They shrink together as tabs are added, and at 72px the track scrolls instead" (`project/Molecules.dc.html`, "Tab", rules). A scroll over the tabs, sideways or with an ordinary wheel, moves the row under the fingers and stops at its first and last tab. A tab at either edge may be cut, and what is seen of it can be clicked. The open session's name and the "+" stay where they are, whole, at the two ends of the track. Tabs that all fit do not move.

Today the bar draws one group of tabs at a time, and the others can be reached only by key or from the palette.

Checked by: unit tests of the row's place at both ends, with one tab, as many as fit, one more and forty, at 350px and at 900px; window tests of a scroll each way, and of a click on a tab that was out of view and on a cut one; a scenario of a scroll, in light and in dark.

### R56: The current tab is always in view, and the bar still holds under the pointer

- **When the current tab changes**, however it was changed, the row moves just far enough to show it whole. A new tab is shown so too.
- **While the pointer is over the bar**, a scroll may take the current tab out of view, to reach another. Nothing else moves the row then but a change of the current tab, or a row grown too short for its place: closing one tab after another does not send it back.
- **Once the pointer leaves the bar**, and whenever it is elsewhere, the current tab is whole in view, at any window size.
- **After the row moves under a pointer at rest**, the tab now under it is the one highlighted, with its close button.

The tabs keep their width while the pointer is over the bar, and the second click of a double click on a close button still does nothing. That holds too when the first click was on a tab that then moved.

Checked by: a unit test of each case; window tests that choose a tab by key, by click and from the server, that close two tabs after a scroll, that narrow the window, and that scroll under a pointer at rest and then click the close button; one of a double click on a cut tab, which closes nothing.

### R57: A session's colour can be set to any of the five, and every client hears of it at once

`steg session set --colour pink` sets the target session's colour, beside `--label` (doc-2, section 3). The words are violet, pink, orange, blue and green; any other is refused with status 2 and changes nothing. If either of `--label` and `--colour` is refused, neither is applied. Two sessions may have the same colour. The server keeps it for as long as the session lives, and `session show` gives it. A new session still takes the first colour not in use (doc-15 R109).

When a session's label or colour changes, whoever changed it, the server sends one new event, `session.changed`, with the session's identifier, label and colour. A request that changes neither sends none. Every open window then shows the change at once (doc-10 R26), a new name in the bar included.

Checked by: server tests of each colour, of a refused word, of a refused label beside a good colour, of the event reaching two clients, and of none when nothing changed; a command-line test of the flag; a window test that the event redraws the open session's colour and a chip's name.

### R58: "Session: Set colour…" in the palette chooses the open session's colour

It is one of R36's actions, with no shortcut. Choosing it keeps the palette open on a second step (`project/App.dc.html`, `app.pal.step === 'colour'`; `project/Organisms.dc.html`, "Command palette", "follow-up step"):

- **The input** shows "Session: Set colour" as a chip, then what is typed.
- **The rows** are Violet, Pink, Orange, Blue and Green, each starting with its swatch: a 16px square with 5px corners, never a circle (`project/Atoms.dc.html`, "Swatch"). The session's own says "current" at the far end. The first is selected. Typing narrows them by name.
- **Nothing matches:** "No colour matches "x"", then "There are five: violet, pink, orange, blue, green."
- **The footer:** "Step 2 of 2", "↵ set", "esc cancel".
- **Backspace** with nothing typed goes back to the actions (`project/Molecules.dc.html`, "Palette input").

Up and Down then Return, or a click, sets the colour. The palette closes once the server has answered. If the server refuses, it stays, and "needs a newer server" or "could not set it" takes the place of "Step 2 of 2". Escape closes it at any moment, and R35 holds throughout. The colour set is that of the session open when the step began; if that session ends first, the palette closes. With no session open the action does nothing.

Checked by: unit tests of the rows, the match, the words and Backspace; window tests of a choice by key and by click, of each refusal, and of the session ending during the step; a capture-scenario that chooses a colour, with a `session.show` readback; stills in light and in dark.

### R59: The window's ground takes the open session's colour, faintly

The colour fades from the window's top left corner into the plain ground (`project/App.dc.html`, `ground`; `project/Tokens.dc.html`, card 03 and "Rules: colour"):

| | Dark | Light |
|---|---|---|
| Top left: how much of the session's colour, in its dark form, is mixed into `surface.ground` | 20% | 30% |
| Plain `surface.ground` from | 75% of the way | 75% of the way |
| A pane's fill | white at 4% | white at 50% |
| The active pane's fill, and the selected tab's | white at 10% | white |

So the wash shows through the panes, behind their text. It changes with the session shown and with its colour. With no session open it is violet, as in the mock; while the window is still connecting, the ground is plain. Text, and a background colour that a program sets, are drawn as today.

Checked by: a unit test of the values for each colour in light and in dark; a unit test of the contrast where the wash is strongest, for each colour: at least 7:1 for the terminal's default text and 4.3:1 for the design's secondary text; stills of the five colours in light and in dark, with two panes.

### R60: The window follows the server's `appearance` setting

`appearance` is already a setting of the server: `system`, `light` or `dark`, `system` by default (`crates/sdk/src/setting.rs`; doc-10 R24). Nothing in the app reads it yet. With `light` or `dark` the whole window is drawn so, terminal colours included (R26), whatever macOS does. With `system` it follows macOS, as today.

- **It applies at once** in every open window of that server, whoever changed it: `steg setting set appearance --value dark`, `steg setting unset appearance`, or the palette (R61).
- **On opening**, the window reads it before it draws its first pane. Until then it follows macOS. If the connection is lost, it keeps the last value.
- **It lasts** until the server stops, as every setting does (decision-9). No file is written.
- **An older server** that does not know the setting, or a value this app does not know, counts as `system`, and the window opens as today.

Checked by: a unit test of each value under a light and a dark macOS, an unknown value included; window tests that an event changes the window, that one arriving during the opening is not lost, that a change of macOS does nothing while pinned and is followed again after `unset`, and that a refused read still opens the window; a capture-scenario that sets it from outside the window, with stills before and after.

### R61: Cmd-comma opens the palette at the settings, and "Settings: Theme…" chooses dark, light or macOS's own

Cmd-comma opens the palette with ">settings" typed (`project/States.dc.html`, "Settings"). In an open palette it does the same, as Shift-Cmd-P does with ">". "Settings: Theme…" is one of R36's actions, with its value at the far end where others have a shortcut: "follows macOS", "dark" or "light". The footer is that of every list of actions: "1 action", "↵ run", "⌫ on > to go to" (`project/App.dc.html`; `States.dc.html` has "↵ change" there). It is the only setting for now, and is there with no session open too.

Choosing it keeps the palette open on a second step (`project/App.dc.html`, `app.pal.step === 'theme'`), which works as R58's does:

- **The input** shows "Settings: Theme" as a chip, then what is typed.
- **The rows** are "Follows macOS", "Dark" and "Light", with "current" at the far end of the one in force. The first is selected. Typing narrows them by name.
- **Nothing matches:** "No theme matches "x"", then "There are three: follows macOS, dark and light."
- **The footer, Backspace, Escape, the wait for the server's answer and the words for a refusal** are R58's.

Return or a click sets `appearance` on the server. The window changes when the server has answered, even if that server sends no event for it. R35 holds throughout.

Checked by: unit tests of Cmd-comma, the row and its value, the three choices, the match and the words; window tests of a choice by key and by click, of a refusal, of a server that answers but sends no event, of a change from the command line during the step, and that no key reaches a pane; a capture-scenario that chooses Light in a dark window, with a `setting.show` readback; stills of the row and the step, in light and in dark.

### R62: When the server stops, the window says so and offers to start it again

Decided by Bruk, 2026-12-24. Until now the window says "disconnected: the server closed the connection" and the only way on is to quit. The design draws it as a third story of its empty window, "the server stopped" (`project/States.dc.html`, card 01, artifact version 1798168242-fe7a), and this takes its look and its words from there.

- **In place of whatever the window showed**, an ended program's output and the empty window (R33) included: "The steg server has stopped", then "Every session, and every program running in one, ended with it.", then a button, "Start again", with no icon and no key cap. The bar lists no session and keeps its "+", muted: none can be made until the server runs again, so clicking it does nothing. An open palette, find field or question closes.
- **"Start again"**, by a click or Cmd-N, starts a server as opening the app does (doc-8 R3, R99), or finds one that is already up, and opens a session by R23's rule. In a new server that is `steg-app`. Holding Cmd-N starts one.
- **Cmd-N is a departure**: the card draws no shortcut, and the button shows none. It is kept because the button would otherwise need the mouse, and doc-10 R28 has every action bindable to a key. It is the empty window's own key (R33), and "New session" cannot act here.
- **The window never starts a server by itself**: `steg server stop` stays stopped until the person asks.
- **If it cannot be started**, the window stays as it is, with the reason in place of the second sentence, and the button can be used again.
- **Typing:** what is typed as the server stops, or while the button waits, goes nowhere. What is typed after "Start again" is held for the new session, as in R32.

Checked by: tests against a real server that is stopped under the window: the words, the button, a "+" that does nothing, a new session after a click and after Cmd-N, no server started without either, nothing typed before that reaching the new pane, and what is typed after it reaching it in order; a test of a start that fails, then one that works; stills in light and in dark.

### R63: The server has a setting `confirm-end-session`, which is on unless a person says otherwise

Decided by Bruk, 2026-12-29: ending a session asks by default, and a setting turns that off. It takes `true` or `false` and is `true` by default. `steg setting list`, `show`, `set` and `unset` read and change it, as they do any setting; any other value is refused and changes nothing. A change lasts for the run of the server (decision-9, clause 4). The config file can set it, as `confirm_end_session`, once `keep-settings-in-a-python-config` is built (its R2). The name is the drafter's choice.

Checked by: tests of the kernel's store and of each of the four methods; the commands against a running server.

### R64: With `confirm-end-session` off, ending a session from the window ends it at once

This covers "Session: End" (R38) and any other control of the window that ends a whole session, such as the side bar's x (`put-the-bar-on-the-side.R11`). No question opens. The window sends `session.close` with force, running programs or not, and ends that session and no other. What shows next is as after "End it" (R33).

- **One press ends one session.** A key held down, or a repeat of it, ends no second one.
- **Every window follows the setting at once**, whichever client changed it. A question already open stays, and is answered as drawn.
- **When in doubt, it asks:** before the setting has been read, with a server that does not have it, and with a value the window does not know.
- **Nothing else changes.** Closing a pane or a tab asks as R37 has it, the close of a session's last tab included. `steg session close` never asks and still needs `--force` for a running program.

Checked by: window tests with the setting off of "Session: End" with a program running (one forced `session.close`, no question, no reading), of Return held from the list, of a change from outside in both directions and of a server without the setting; a test that closing a running pane and tab still asks.

### R65: The palette turns the question off and on

The list of actions has "Settings: Confirm ending a session…", with "on" or "off" at the far end of its row, and Cmd-comma lists it with the other settings (R61). It has no key. Return on it opens a follow-up step, as "Settings: Theme…" does, with "On" and "Off" and "current" on the one in force; choosing one sets it and closes the palette. With a server that does not have the setting, the row is not listed. The design draws no such row and is silent: this takes the form of its theme row and step, and the words are the drafter's choice.

Checked by: tests of the row and its value, the two choices, the value sent, a refusal and a server without the setting; a still of the row and one of the step.

## Design

### Sessions in the window (R29 to R33)

Three slices, in this order, each usable alone: see and switch (R29, R30, R31); make one (R32); the open one ends (R33). Until the second, sessions come from `steg session new`.

All of it is in the app and `steg-ui`; the server and the wire do not change.

- **Hearing of other sessions:** the window's `event.watch` asks for `all` instead of the one session (`crates/app/src/startup.rs`). `session.created` and `session.closed` then reach it. Events that name another session's tabs or panes are ignored; one that names no session costs at most a re-read.
- **Reading them:** the re-read that follows an event (`Reconciliation`, `crates/app/src/window.rs`) asks `session.list` where it asked `session.show`. One reply then holds every name, colour and current tab, and says whether the open session is still there.
- **Switching:** a tab switch already attaches the new panes, swaps everything in one step and then lets the old ones go (`switch_tab`). A session switch is the same with another session's tab. Unlike it, the window knows at once which session was asked for, and holds typing until the swap.
- **For the plan, a panic to remove:** `handle_pane_attach_reply` (`crates/app/src/window.rs`) copies the font's measurements from a pane already held, and panics when there is none. Opening a session from the empty window (R33) reaches it with none, so the measurements must be kept with the window. A test opens a session from there.
- **Colour:** `Theme::new` already takes a session colour; the window passes the open session's.
- **steg-ui:** a session chip (new) and a button with a key cap (new), each in the slice that first uses it.

Decided by an Opus agent for the owner: extending this intent instead of opening another; the order above; a position for a session with no label; `scratch-<n>`; typing held during a switch and not dropped, so that none is lost when it succeeds; and the four limits in C-sessions.

### The palette (R34 to R40)

Four slices, in this order, each usable alone: go to any pane (R34, R35); actions (R36); closing asks first (R37, R38); help (R39). The third needs a small step in the server before it (R40). The footer names only what works so far.

All of it is in the app and `steg-ui`, but for R40.

- **Reading the places:** `tab.list` for each session and `pane.list` for each tab, sent when the palette opens. It opens at once and fills as they answer. A pane that goes meanwhile is a choice that fails, and the window stays where it was.
- **Going there:** `pane.focus` already makes the pane's tab its session's current one (doc-15 R85). The window then shows that session as R30 does. In another session the request is sent because the person chose that pane, not because they switched.
- **Keeping input away:** keys (`on_key_down`), input-method text (`replace_text_in_range`), presses and the wheel each arrive separately in `crates/app/src/window.rs`. Each asks first whether the palette is open.
- **Asking before a close:** the window sends the close without force, as now. The server's `ProgramRunning` refusal opens the question, and "Close anyway" sends the same close with force, unless the question said nothing is running. Nothing new decides what is running.
- **Naming what is running:** the titles of the panes known to be running, from `pane.list`, read after the refusal: a job in a shell without marks starts and ends with no event, so what the window already holds can be out of date.
- **The field (R40):** the check is `pane_blocks_close` (`crates/server/src/runtime/close.rs`). It needs the live panes, which the code that builds a record (`record_for`, `crates/server/src/dispatch/pane.rs`) is not given; how it gets the answer is the plan's.
- **steg-ui:** the palette's input, row, group label and empty result (new), and the overlay that holds them (new).

Decided by an Opus agent for the owner: extending this intent; the order above; every pane listed, those in the open tab included, where the design's mock leaves them out (doc-10 R21 says any pane); "Recent" being this window's own memory, lost when it closes; `blocks_close` on the wire, so that the question is exact; the words for an older server; dropping a question that comes while the palette is open; and what C-palette leaves out.

### Find in a pane (R41 to R44)

This delivers the find part of doc-9 R17. One slice a person can use, with a small step in the server before it (R44).

- **Searching is the server's.** It keeps the scrollback (doc-9 R15), 10,000 lines; the window holds only pages near the view (`crates/app/src/scrollback.rs`). Fetching all of it to search in the window would send every cell and its style.
- **A new command for the pane's own thread**, beside `Page` in `crates/server/src/pane.rs`, and like it answered without holding the server's lock (`page_and_dispatch`, `crates/server/src/runtime/input.rs`).
- **The engine has a search of its own** (`third_party/ghostty-vt-patched/src/search.rs`). It is not used: it keeps its state beside the terminal for each search, so the server would have to hold and end one for every client, and only ASCII letters match in any case. Reading rows a part at a time needs neither. The lookup `Terminal::page` uses walks from the top of the scrollback for every cell (`crates/kernel/src/terminal.rs`), so a part must not be read that way.
- **Matches are held in the window by row identity**, so marks stay on their text as output arrives. The live screen's rows can change in place, so they, and whatever has scrolled off since, are asked about again after an update, still one request at a time. A new epoch (the width changed) starts the search again.
- **Jumping far:** `Scrollback` asks for pages only outward from the rows it holds. A step to a distant match must drop those and ask for the rows around the match, not for everything between.
- **Keeping input away:** the four ways in that the palette already guards in `crates/app/src/window.rs` ask about the field too; clicks and the wheel in the pane act as usual. Typing in the field must not return the view to the live screen, as typing in the pane does.
- **steg-ui:** the pane caption gains its searching state (`crates/ui/src/molecules/pane_caption.rs`). The glass is already in the icon set; the down chevron is added if it is not.

Decided by an Opus agent for the owner: extending this intent; starting from the last match at or above the bottom of the view, where the design's mock starts from the first of all; the limit of 1,000 on each side of it; the field opening in the pane that stays when a switch fails; the words "searching", "search failed", "not in full-screen programs" and "needs a newer server", on which the design is silent; a shortcut or a click elsewhere closing the field, and the field following a pane that changes by itself; the server keeping nothing between requests; and what C-find leaves out.

### One strip at the top (R45 to R48)

Read in GPUI at the pinned commit (`crates/gpui/src/platform.rs`, `crates/gpui_macos/src/window.rs`):

- **The window** (`run`, `crates/app/src/window.rs`) opens with `appears_transparent`, a `traffic_light_position` and `app_owns_titlebar_drag`. The first runs the content under the title bar and hides its text; the title "steg" stays for macOS's own lists. The last stops macOS from moving the window itself, a tab dragged included, and from delaying clicks near the top.
- **So the app moves it:** `Window::start_window_move` on the first movement after a press on empty bar, and `Window::titlebar_double_click`, which reads the person's setting. Zed's own title bar does the same; it is GPL, so nothing is copied from it.
- **`crates/app/src/tabs.rs`** has the strip's left edge as a value of `Window::is_fullscreen`, read at each draw, since a change of state resizes the window. `Pointer<Spot>` already knows whether a control is under the pointer.
- **`placeholder`** (`window.rs`) gains the empty strip; without it a disconnected window could not be moved. `smallest_window` (`crates/app/src/divider.rs`) gains the width.

Decided by an Opus agent for the owner: the name as empty bar; the palette's scrim over the bar; the 350px and the cut name, on which the design is silent; and full screen starting 6px in, on which it is silent too.

### A pane whose program has ended (R49 to R52)

This delivers the rest of doc-15 R97. The first line of words and the absent cursor are already built (`describe_end`, `paint_end_words`, `cursor_paint_plan` in `crates/app/src`); nothing here changes them.

- **The server has most of it.** `Tree::restart_program` (`crates/kernel/src/tree.rs`) keeps the pane's command and directory, and `PaneHandle::restart` (`crates/server/src/pane.rs`) starts a new process on the same terminal, output kept. No method reaches either today, and a test says so (`no_described_method_can_reach_restart_program_or_record_exit`); it changes with this. `launch_spec` (`runtime/start.rs`) builds the environment and size as for a new pane.
- **Missing there:** clearing what the last program left in the terminal, trying the new process before the tree says it runs, and the `pane.status_changed` event that tells every client.
- **An ended stream never resumes** (doc-14, "The end of a pane, on its stream"), so a window that hears an ended pane is running attaches to it again. The attach reply gains the run's number and no frame's form changes, so the protocol version does not. A reply without one is from an older server.

Decided by an Opus agent for the owner: extending this intent; `pane.start` rather than a new verb; the half second and what restarts it; a Return after typed text only ending that line, and full-screen programs left out of that; runs known by number; the main screen and cleared modes for a new run; both lines in every ended pane, though the keys act on the current one; the words "could not run it", "try again" and "needs a newer server" here, on which the design is silent; and what C-ended leaves out.

### Tooltips (R53, R54)

- **steg-ui** gains the tooltip atom (doc-10's list of atoms has it).
- **The app** already tracks which button the pointer is on (`crates/app/src/pointer.rs`); the wait and what ends it are decided beside that. A tab's close button is the one not tracked today. The shortcuts come from `Entry::shortcut` (`crates/app/src/actions.rs`), so a changed key changes its tooltip.
- **GPUI's own tooltip is not used.** It has the half second, but puts the tooltip 1px from the pointer, so over the button, and leaves it up when something covers the button (`crates/gpui/src/window.rs`, `prepaint_tooltip`; `crates/gpui/src/elements/div.rs`, at the pinned commit).

Decided by an Opus agent for the owner: extending this intent; "Close pane", which `project/App.dc.html` names the button, where card 08 draws "Close"; "↵" and "esc" for the find field's buttons, a tooltip on a muted split, the side it takes near an edge and all of R54 but the fade when the pointer leaves, on which the design is silent; and what C-tooltips leaves out.

### Many tabs (R55, R56)

App only: no server or wire change.

- **`crates/app/src/tabs.rs`** loses `barful`. All tabs are one width, so the row's place is a sum, decided without a window beside `HeldWidth`, which already knows whether the pointer is over the bar. Every tab counts towards the shared width, so tabs that do not fit are 72px.
- **GPUI's `ScrollHandle` is not used** to bring a tab into view: it goes by where things were in the last frame (`scroll_to_active_item`, `crates/gpui/src/elements/div.rs`, at the pinned commit), so a new tab would be out of view for one.
- **The highlight** needs its own handling: GPUI tells an element that the pointer is on it only when the pointer moves (the same file, the hover listener).
- **`click_in_bar`** (`crates/app/src/window.rs`) keeps its guard on double clicks unchanged.

Decided by an Opus agent for the owner, the design being silent: extending this intent; no fade or edge where the row is cut; the name and "+" staying put; an ordinary wheel moving the row; moving at once, with no animation; and all of R56.

### A session's colour (R57 to R59)

Two slices, each usable alone: choose a colour, from the command line and the window (R57, R58); then the ground (R59).

- **Server and sdk:** the kernel can already change a colour (`Session::set_colour`, `crates/kernel/src/session.rs`), but no method reaches it. `session.set` gains `colour`, a choice of five words (`crates/sdk/src/description/methods/session.rs`, `crates/server/src/dispatch/session.rs`), and the command line takes its flags from that description. `session.changed` joins `TreeEvent` (`crates/sdk/src/tree_event.rs`).
- **doc-2:** section 8's `session set` row gains `--colour`, and "Later releases add" loses it. `session unset` does not take it: a session always has a colour. Any other colour, or a gradient, stays in M2 (decision-8, doc-10 R81).
- **The window** re-reads its sessions on `session.changed` as on `session.created` (`qualifies_for_reconciliation`, `crates/app/src/window.rs`).
- **The palette** already has a state that is not typed text, its question before a close (`Asking`, `crates/app/src/palette.rs`); the step is another.
- **steg-ui:** the swatch (new), the palette input's chip, and a palette row that starts with a swatch.
- **The ground:** drawn once, behind everything. The translucent fills are for drawing only: whatever computes with a pane's background, such as inverse text or the letter under the cursor, keeps the opaque value.

Decided by an Opus agent for the owner: extending this intent; `--colour` now, where doc-2 had it later, since the window needs the same call; one event for label and colour, so a session renamed from the command line shows at once too; the palette waiting for the server's answer, where the mock closes at once, so that a refusal is seen; the words for a refusal; and the wash at the mock's own strength. The mock has it on by default, though the design still calls it "being explored".

### Ending a session without the question (R63 to R65)

`crates/sdk/src/setting.rs` gains a registry entry, `confirm-end-session`, of `ValueKind::Boolean` with `true` the default; the kernel's store, the server's dispatch and the CLI work from the registry, so no method or wire shape is new. The app reads it at start and follows `setting.changed`, as it does `appearance` (R60). `ask_to_end_session` (`crates/app/src/window.rs`) sends the forced close instead of opening the question when the setting is off. The palette's row and step are those of any setting with a fixed list of choices.

### The theme (R60, R61)

One slice, in the app only: the server already keeps `appearance`, answers `setting.show` and `setting.set`, and sends `setting.changed` to every client that watches (`crates/server/src/runtime/events.rs`).

- **Reading:** once at the opening, after `event.watch`, so that a change in between is in the events that follow (`crates/app/src/startup.rs`). A refusal is not an error. After that the window takes the value from `setting.changed`, which it ignores today, and from its own successful `setting.set`.
- **Drawing:** the window keeps what macOS says and what the setting says apart, and works out light or dark from both. `appearance` in `crates/app/src/window.rs` is the one place everything is drawn from.
- **The palette:** the step is another beside the colour's (`Step`, `crates/app/src/palette.rs`), and Cmd-comma joins the keys that open it (`opened_by`).

Decided by an Opus agent for the owner:

- extending this intent;
- the theme alone, of the four rows the design draws. The bar's position and the terminal font are not built, and the config file is M2 (doc-10);
- "Follows macOS" sends `system`, and does not clear the setting, so that it still means that once a config file can say otherwise;
- two additions to the design's step, which has only Dark and Light and says "There are two: dark and light.": the row "Follows macOS", placed first as the default, and so "three" in those words. Without it a pinned theme could not be let go from the window;
- "↵ run" in the footer of ">settings", where the design's two pages differ: it is the same list of actions, and the footer should not change with what is typed;
- the palette waiting for the server's answer, as for a colour.

### The terminal's colours (R26, R27, R28)

Today the server turns every colour number into RGB with the engine's own palette (`resolve_style_color`, `crates/kernel/src/terminal.rs`), and nothing ever sets that palette. The app cannot tell a red the program chose by number from one it chose by value.

**The app resolves the sixteen; the server resolves everything else.** The server cannot do it, because a screen is shared and one window may be light while another is dark.

- **sdk:** `CellStyle` gains three optional fields, the number (0 to 15) of the foreground, background and underline colour. They are left out when empty and default to none (`.claude/rules/sdk.md`), so an older app and an older server both still work and show the colours they show today.
- **kernel:** the RGB is still always sent, so a client still never needs a palette (decision-2 section 3); the number is extra. It is sent only while that entry of the engine's current palette equals the engine's default, which is how an OSC 4 change is told apart. Live rows and scrollback pages share the one function.
- **app:** `to_text_run` uses the theme's `ansi` value when there is a number, and the RGB when there is not. `run_key` includes the resolved colours, or a cached line would keep the old appearance.
- **Capture tool:** a scenario says `appearance = "dark"`. It is passed to `AppWindow` the way `reduce_motion` already is; the shipped app keeps following the system.

**Limit, accepted:** a program that uses OSC 4 to set an entry to exactly the engine's default value gets the design's colour instead. The engine's bindings do not say which entries were set.

Decided by an Opus agent for the owner: resolving the sixteen in the app, keeping the RGB beside the number, leaving the 240 alone, the limit above, and teaching the capture tool dark first.

### The shell's half of a typed command's status (R24, R25)

zsh reads `.zshenv` from `ZDOTDIR` first. For a zsh shell pane only, `launch_spec` (`crates/server/src/runtime/start.rs`) sets `ZDOTDIR` to a folder of steg's holding one `.zshenv`, and passes any `ZDOTDIR` the login environment had in a variable of steg's own. That file puts `ZDOTDIR` back (or unsets it) and removes steg's variable, adds one `preexec` and one `precmd` function, and then sources the person's own `.zshenv`. zsh finds every later file through the restored value, so steg handles no other file.

Tried by hand with macOS's `/bin/zsh` on a pseudo-terminal before writing this: the marks came with the right exit codes (0, 1, 7), an empty line sent none, and `.zshenv`, `.zshrc`, `ZDOTDIR` and `HISTFILE` were the same as without it (tried with no `ZDOTDIR` of the person's own). When the folder was missing, zsh silently skipped the person's whole configuration. So:

- The file is built into the server and is checked, and written again if it is missing or different, before each zsh shell pane starts; macOS clears old temporary files. It goes in a folder only the user can write. On any failure `ZDOTDIR` is left alone.
- Only `C` and `D` are sent. `A` and `B` mark the prompt itself, which only jumping between prompts needs (doc-9 R18, M2).
- The file is steg's own writing. The zsh integration in the vendored ghostty source is GPLv3 by its own header, and steg does not copy it, install it or load it.

**Limits, accepted:** no marks from a shell started inside the pane's shell, after a configuration that assigns `precmd_functions` or `preexec_functions` outright instead of adding to them, or where `/etc/zshenv` sets `ZDOTDIR`. In each the configuration still loads and the status is only absent.

Decided by an Opus agent for the owner: this way of loading, zsh only, no off switch, and the limits above.

### Lineage: requirements in force this spec touches

Checked against `asdlc requirement list --all` and the specs named by the intent's own "Affected users and systems." None of R1-R40 above carries a `- replaces:` line, because none of them ends a requirement in force:

- **doc-10 R20** ("A window shows a session switcher, the current session's tabs, and the current tab's panes. More than one window can be open.") - not replaced. R2 and R14 begin delivering the "current tab's panes" and "current session's tabs" parts of it; R29 and R30 deliver the session switcher; more than one window remains open for later work (area of concern C-windows).
- **doc-10 R28/R29** ("Every action can be bound to a key... a key that is not bound reaches the terminal unchanged.") - not replaced. R17, R18 and R20 begin delivering R28 for the actions this intent's own outcome names; R8 keeps R29's own guarantee, since the action-dispatch layer this spec adds only ever intercepts a bound key, never an unbound one (confirmed by design: the new layer sits above `key_to_bytes`, which is unchanged and still reached whenever no binding matches).
- **doc-15 R85, R88, R89, R90** (focus is a server-held path; focusing never changes what a client views; two windows on one session agree; a pane's visibility is the app's own judgement) - not replaced, relied on as written: R1 states precisely how this spec's own requirements keep every one of these true at once (which was the point of writing R1 at all); R10's own re-fetch, rather than a cache, is exactly why R90's "a server does not track what is visible" costs nothing here.
- **doc-15 R91** (a terminal's size follows the client most recently active in its session) - not replaced. R5's per-pane sizing is this app's own first attachment to more than one pane at once; R91's own rule about which client's size "wins" when more than one client views a session is unaffected, since this intent still makes exactly one window.
- **doc-15 R94** ("A tab has at least one pane and a session has at least one tab. Closing a tab's last pane closes the tab, and closing a session's last tab ends the session.") - not replaced, and this is why "the last pane of the viewed tab closes" is not a case this spec has to design for on its own: by R94, that is the same event as the tab itself closing, already covered by R10's own reconciliation for `tab.closed`.
- **`a-terminal-to-use-every-day.R3`/`.R5`/`.R6`** (wheel scrolls a pane's view; mouse reporting; mouse gesture falls back to scroll/select), all `built`. Not replaced: each was built against the one pane the window attaches to today, where "the pane" and "the pane under the pointer" are the same pane by construction. R9's own design states, for the first time, which of several that is once there is more than one - a composition this spec adds, not a change to any of their own checkable claims. R5 ("A pane whose program has mouse reporting on gets real mouse reports") is narrowed, not ended, by R7's own rule: the one gesture R7 decides is swallowed by a focus change - a click that moves which pane holds focus - no longer produces a report for that pane, even though its program has mouse reporting on; every other click, in a pane that already holds focus, still reports exactly as R5 says. This is this spec's own narrowing (C-click), stated here rather than left for a reader to notice only `R5` covers *a* click and not *every* click once a window can hold more than one pane.
- **`closing-an-idle-pane.R1`/`.R2`** (a plain shell pane with no foreground job closes without `--force`; one with a foreground job still refuses), both `built`. Not replaced. R19's own close button sends the same request the CLI does and is refused the same way; this spec's design states that plainly rather than assuming every close from the window succeeds.
- **`padding-the-design-draws.R1`/`.R2`** (approved, task about to be built): not replaced, built on, as R3's own "Composing with" subsection states in full - the call sites change, the checkable words stay true for the case they describe.
- **`the-cursor-animates-by-default`** (in tasks) and **`names-for-panes-nobody-named`** (in tasks): neither is replaced; both share files this spec's own tasks will touch (`terminal_element.rs`'s cursor paint path; `startup.rs`'s target-string assembly and the sdk's pane shapes) - named in area of concern C-inflight, not resolved here.
- **`record-the-app-without-a-window.R2`/`.R5`/`.R6`** (byte-identical reruns; sampling on the tool's own clock; never sampling before real output has arrived), all `built`: not replaced. R11 and R15 each extend the same tool these requirements already govern, and each states, in its own body, how it keeps all three true for the new kind of step it adds - a server mutation (R11) or a synthetic input event (R15) - rather than assuming the existing guarantee carries over unexamined.
- **doc-1, section 6, "The rest of M1" row** ("the empty window and ended programs" is named there, not under "M1b: a window to work in"): not a requirement, but the reason this spec builds nothing for a session with no tabs or panes left to draw. R10's own reconciliation handles every tree change that still leaves at least one tab and pane in the viewed session (R94 guarantees a session always has at least one of each until it ends); what the window shows once a session's own last tab closes and it ends entirely was out of scope here by this table's own words until R33 took it up (area of concern C-empty-window).

### Per-pane state already structured to generalise, and what does not

Checked directly, one field at a time, rather than assumed: today's single `AttachedState` already holds `scrollback` and `scroll_carry` (the view built for R3/R9 of `a-terminal-to-use-every-day`, built) and `pointer_capture` (R7's own reuse, above) as fields of that one struct - keying the collection by `PaneId` (R4) carries every one of these over to each pane with no further design, since each pane gets its own `AttachedState` and so its own copy of each. `AppWindow`'s own `ime: ImeState` (`window.rs:107`) is different: it is a window-level field today, and stays one - an input method composes text for whichever pane currently holds keyboard focus (R1), the same way a typed key already does (R8), reading that pane's own `last_bounds` for its anchor rectangle rather than needing a second `ImeState` per pane. `window.is_window_active()`'s own existing use (force-releasing a held pointer capture when the whole window loses OS focus, `window.rs:1462-1465`) is unaffected: it already operates per-`AttachedState` and needs only the same `PaneId`-keyed iteration every other per-pane mechanism gets.

**Out of scope, named rather than built:** DEC private mode 1004 (a program's own request for focus-in/focus-out reports) is not tracked anywhere today - confirmed, zero hits for it in `crates/kernel` or `crates/app`, and `a-terminal-to-use-every-day.R4` (built) names exactly four input modes a client can read (mouse reporting, bracketed paste, DECCKM, the alternate screen) and mode 1004 is not a fifth among them. Building it would be new kernel and sdk work - tracking a DEC private mode the way C4 of that intent already describes for the other three - which this intent's own problem statement scopes outside itself ("the gap this intent is about is entirely on the app side"). This spec does not build it; area of concern C-focus-report, below, carries it for whoever does.

### Endings

Checked against the intents that already built the pieces, rather than designed fresh: a pane whose own program ends is R4's own case, above - nothing new. The viewed tab closing while others remain in the session is R114's own cascade (the tab taking its place becomes current) reflected by R10's `tab.closed` handling, exactly like any other tree change. The session's own last tab closing, which R94 says ends the session itself, is R33's own case. The server going away is already handled at the whole-window level, unaffected by any of this: `Phase::Disconnected` (`window.rs:374`, "the server closed the connection"; its look and its button are R62's) already covers the one connection this window keeps, whether it carries one pane's stream or several (R4) - there is no per-pane notion of "the server is gone," only "the connection is."

### Files

- `crates/app/src/startup.rs`: the attach sequence resolves the current tab's whole `Layout` (not one pane), and calls `pane.attach` once per leaf (R4) instead of once; also opens the `event.watch` subscription (R10).
- `crates/app/src/window.rs`: `Phase::Attached` becomes a keyed collection of per-pane state (R4) instead of one boxed value; `AppWindow` gains the viewed session's current tab and its own `Layout` (R1, R2), and the app's own locally-set "which pane is focused" field (R8) separate from whatever the last server reply said; `Render::render` draws one terminal element per leaf at its own rectangle (R2), the Tab molecule row (R14) and, once R12 lands, the Pane caption molecule per leaf (R13); `on_key_down` resolves against the locally-focused pane's own state (R8); `on_resize`/`apply_startup_result` compute each pane's rectangle from the window's content area and the current `Layout` (R2), composing `PANE_GAP` (R3) with `padding-the-design-draws`'s own `padded_bounds`, called per pane, once that lands.
- `crates/app/src/client.rs`: `drain` gains a decoding arm for `Incoming::Event` (today grouped with the fatal "protocol-level surprise" arm) into a new `ClientEvent::Tree(TreeEvent)` variant (R10); `Writer` is parameterised per call rather than carrying one fixed `tab_target`/`pane_target` from construction, since more than one pane now shares the connection.
- `crates/app/src/mouse.rs`: the existing pure `mouse::decide` is unchanged; the hit-test one level out picks which pane's own `last_bounds` a point falls inside before calling it (R7, R9), and distinguishes a focusing mouse-down from one already inside the focused pane (R7's own design).
- `crates/app/src/size.rs`: `grid_size`/`declare_if_changed` are unchanged, pure functions, now called once per pane against that pane's own rectangle (R5).
- `crates/app/src/terminal_element.rs`: the wrapper's own `.bg(theme.bg)` (`:179`) becomes conditional on `pane_focused` (R6); `CONTENT_PADDING_HORIZONTAL`/`VERTICAL` (`padding-the-design-draws`) are read once per pane, not once per window.
- New, `crates/app/src/layout.rs` (or similarly named): a pure function from `steg_sdk::Layout` plus a total content rectangle to each leaf's own `Bounds<Pixels>`, the pixel analogue of the kernel's own ratio-splitting, tested with no window (R2).
- New, `crates/app/src/actions.rs` (or similarly named): the app's first action/key-binding registration - nothing to extend, since none exists today (R17, R18, R20).
- New, `crates/ui/src/molecules/pane_caption.rs` and `tab.rs`: the two molecules R12 builds, by doc-17's own rules.
- New organism(s) under `crates/ui/src/organisms/`: whichever doc-17's own level test assigns the pane grid and the bar to (R12) - not pre-decided here.
- `crates/app/examples/capture_scenario/scenario.rs` and `sampler.rs`: the two new step kinds (R11, R15).
- `crates/server/src/runtime/start.rs`, with a new module and the zsh file it carries: the shell's half (R24, R25).
- `crates/sdk/src/screen.rs`, `crates/kernel/src/terminal.rs`, `crates/app/src/terminal_element.rs`: the colour numbers, sent and drawn (R26, R27).
- `crates/app/src/window.rs` and `crates/app/examples/capture_scenario/`: drawing a scenario in dark (R28).

### Order of work

R1-R11 (which tab and pane the window shows and how that stays true; every pane drawn, attached, live and sized to its own rectangle; the visible gap; the focus fill and cursor; click and key routing with no race; wheel-follows-pointer; live reflection of a CLI change; the tool capability R10's own proof needs) form the slice usable on its own (Q6). Within it, the tasks share `window.rs` throughout - R2's rectangles, R4's per-pane collection, R6's fill, R7's hit-test and R8's key routing all touch the same render path and the same `AppWindow` fields - so this slice's own tasks run one after another, not in parallel, even though each is its own task (area of concern C-sequencing). R12-R14 (the caption and tab molecules, and the bar) follow, needing R15's own tool capability for their own click-driven proof but not for the drawing itself. R16-R21 (click and key bindings for every remaining action, and drag-resize) each need R15 and are otherwise independent of one another. R22 (status) and R23 (the session-survives check) depend on none of the others and can be built in either order, or in parallel with them.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| The stopping points "divide M1's work; they add no requirement and move none out of M1". | This spec adds no new requirement number to the product's own numbering (R1-R131); R1-R28 above are this intent's own, beginning delivery of doc-10/doc-15 requirements already in force (Lineage, above), never adding to or moving anything out of M1's own list (doc-1 section 6). |
| The spec documents and decision records already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none. | This spec cites doc-1, doc-2, doc-10, doc-15, doc-17, decision-5, decision-7, decision-8, decision-10, decision-11, and the sibling intents' own specs, and rewrites none of their text (Lineage). |
| The app's design is the Design artifact (decision-10), and its components are built on GPUI directly, in a package of their own (decision-11). | Every visual fact this spec's requirements state (R3, R6, R12-R14, R19, R21) is read directly from the artifact and cited to the page and story it came from; R12 builds the new caption and tab molecules in `steg-ui`, on GPUI, per doc-17's own rules. |
| GPUI comes from Zed's own repository at one pinned commit. The `gpui-pre` republish is a fallback only Bruk can choose. | Nothing in this spec's design touches the GPUI pin (`crates/app/CLAUDE.md`'s own rule: changing it is its own change). |
| Nothing from Zed's GPL crates enters the build. | Every new piece of app code this spec names (the per-pane layout math, the action-dispatch layer, the mouse hit-test) is built on GPUI's own public API, the same way the rest of `crates/app` already is; nothing here adds a dependency on Zed's terminal or editor crates. |
| Workers do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard on Bruk's machine. | Every requirement's own proof (stated per-requirement, above) runs through the headless capture tool or a window-less functional/unit test; nothing in this spec's design asks a worker to do any of the four. |
| A pull request that changes how the app looks carries an image, and a recording when it moves. | `.claude/skills/testing/SKILL.md` and `crates/app/CLAUDE.md`'s own rule; every requirement above that changes what is drawn (R2, R3, R6, R12-R14, R19, R21, R22) is proven by a capture-scenario still or recording, which is what the pull request carries. |
| macOS only. | No new code in this spec's design is written for another platform; the capture tool's own new step kinds (R11, R15) are additions to an existing macOS-only tool. |

## Open questions from intent

### Q1: Is the icon work still parked?
- answer: carried

Unaffected by this spec. Nothing in R1-R23 touches an app icon, the Dock, or the menu bar; Q1 stays exactly as the intent records it, for Bruk (area of concern C-carried).

### Q2: Which key bindings?
- answer: answered

The intent's own proposed outcome asks for "a default set the spec picks," so this spec picks one: every app-level action (R17, R18, R20) is bound to a Cmd-held key, never Ctrl, Alt or Shift alone or together. This is not a new convention invented for this spec - it continues one the code already states and already enforces: `keys::key_to_bytes` (`crates/app/src/keys.rs:79-82,129-131`) returns `None` for every keystroke holding `modifiers.platform` (Cmd) or `modifiers.function`, with its own doc comment citing the reason: "Cmd combinations never sent to the program" (TASK-1.121 plan). Cmd is therefore already the one modifier guaranteed never to reach a terminal program, on this machine or any other steg runs on - the only modifier a key binding can use with no risk of taking a keystroke away from whatever is running in the focused pane, and the same choice macOS's own terminal apps make for exactly this reason. tmux's own prefix-key convention (`Ctrl-b` then a second key) was weighed and set aside: it exists to multiplex a terminal multiplexer *inside* a shell with no OS-level modifier of its own to reach for, the problem steg's app does not have. The exact key chosen for each action (which letter or arrow follows Cmd) is left to the plan, not fixed here, since it is a detail with no requirement riding on a particular letter; this spec fixes only the modifier.

### Q3: Is resizing a pane by dragging its border in this intent?
- answer: answered

Yes (R21), decided by the orchestrator standing in for the owner, as directed for this spec's own shape; not Bruk's own answer to the intent's own open question (area of concern C-drag-resize).

### Q4: Are several windows in scope?
- answer: carried

Not decided here either way. doc-10's own R20 already states more than one window as in scope for M1 generally, but no requirement in this spec opens a second window, closes one, or depends on more than one existing - R1-R23 are all about what one open window draws and does. Carried for whichever future piece of work actually builds a second window (area of concern C-windows).

### Q5: What order does this take against the intents still landing that touch the same app files?
- answer: answered

Stated per-sibling in Lineage, above, and area of concern C-inflight: `drawing-defects-seen-on-first-use` is fully built and needs no ordering; `padding-the-design-draws` is accepted with its task about to be built, and R3's own design composes with it once `size::padded_bounds` exists, rather than building a second version of it here; `closing-an-idle-pane` is fully built and R19 simply inherits its refusal; `the-cursor-animates-by-default` and `names-for-panes-nobody-named` are both `in tasks`, sharing files (`terminal_element.rs`; `startup.rs` and the sdk's pane shapes) this spec's own tasks will also touch - each of this spec's tasks should check for in-flight work against those files when it starts, the same discipline `the-cursor-animates-by-default`'s own C6 already states for itself.

### Q6: Should the first slice be the smallest thing that removes today's confusion - drawing all panes with borders and letting a click move focus - before the bar, tabs and components?
- answer: answered

Yes, as directed for this spec's own shape by the orchestrator standing in for the owner: R1-R11 are exactly that slice (which tab and pane the window shows, every pane drawn and sized in its place, a visible focus mark, click and key routing with no race, wheel following the pointer, and a CLI change reflected live), ordered before R12's own component work and everything after it.

### Q7: Do 1.56 (the terminal view's latency budget), 1.122 (measuring key to paint), 1.133 (font settings) and 1.134 (a terminal sized by another client) belong in this intent's outcome, or come later?
- answer: carried

Not decided here. None of R1-R23 depends on any of the four, and none of the four is needed to prove any requirement above; whether they belong in this intent's own outcome or a later one is left exactly as open as the intent records it (area of concern C-carried).

## Areas of concern

### C-drag-resize: Dragging a split handle to resize (R21) is the orchestrator's own choice, not Bruk's answer to Q3
- owner: Bruk

The intent's own Q3 asks the question and answers nothing; its own proposed-outcome list does not mention resizing at all. R21 exists in this spec because the orchestrator, standing in for the owner, directed this spec's own shape to include "dragging dividers" among the later, separable requirements. The artifact itself draws the split handle fully (hover, focus, drag and double-click-to-equalise states, cited under R21) and R21's own mechanism (`Tree::resize_pane`, already built) make it cheap to build once R15 lands, but whether it belongs in *this* intent, rather than a later one, is a scope choice only Bruk has actually made for Q3's sibling questions (Q1, Q4, Q7) and not for this one. If Bruk would rather this intent stop at R20, R21 is the one requirement to drop with no effect on any other.

### C-name: A pane's name or label has no slot in the design's own Pane caption molecule
- owner: Bruk

The intent's own proposed outcome states "a pane's name or label is shown where the design puts it, including a generated name if `names-for-panes-nobody-named` has given the pane one by the time this is built." Checked directly against the artifact (R13): the Pane caption molecule's own fields, demonstrated through its stories, are a title (the running program), a directory, an active state, and a status/progress state - nothing names a person's own label or a generated name, and renaming is drawn as a tab-level feature, not a pane-level one (`project/States.dc.html`, "Renaming a tab or a session": "A name you give is kept until you clear it. A tab you never named follows the program in its active pane."). These two things cannot both be true as the intent wrote them: the design does not put a pane's name anywhere. This spec does not invent a slot for one - doing so would be a design-system decision on Bruk's behalf, the same reasoning `padding-the-design-draws`'s own C2 already gives for a different unnamed value. R13 draws the caption exactly as the artifact shows it, with no name or label shown; where a pane's name eventually belongs, once `names-for-panes-nobody-named`'s own `PaneRecord.name` field exists, is Bruk's to add to the artifact and this spec's own requirements to follow, not this spec's to guess.

### C-click: Two gestures the artifact is silent on, decided by the orchestrator standing in for the owner
- owner: Bruk

Neither of these is stated anywhere in the artifact, checked directly (no story shows a focusing click's own double duty, or scopes a wheel gesture across more than one pane): (1) R7's own rule that a click which moves pane focus is swallowed, delivered to neither a mouse-reporting program nor a selection, with the next click the first either sees; (2) R9's own rule that a wheel gesture follows the pointer, not keyboard focus. Both are reasoned fully under their own requirement, above, on their own stated grounds - named here as the orchestrator's own calls, not Bruk's, since nothing in the intent or the artifact settles either on its own.

### C-focus-event: The event stream carries no layout-changed or focus-changed fact for a split
- owner: whoever plans R10's task

`pane.split`'s own dispatch (`crates/server/src/dispatch/pane.rs:182-229`) unconditionally re-focuses the new pane when `--focus` is not turned off (`Tree::split_pane`'s own cascade, `tree.rs:844-846`), but `emit_creation_events`/`emit_focus_event` (`crates/server/src/runtime/start.rs:326-394`; `runtime/events.rs:61-98`) only ever fire a focus event for the methods `tab.focus`/`pane.focus` by name - never for `pane.split`, even though a split just moved focus. A client watching the event stream alone cannot learn that focus moved from `pane.created` - it must re-derive it from a fresh fetch, exactly what R10's own design already does (never trusting an event's payload for focus or layout). This is why R10 costs an extra round trip on every tree-changing event rather than reading the new pane and its focus straight off the event; enriching `pane.created`'s own event (or adding a focus event alongside it) would remove that cost, but is new kernel/server work this spec does not ask for, since R10 is provably correct without it.

### C-focus-report: Mode 1004 (focus-in/focus-out reports to a program) is not tracked anywhere today, and this spec does not build it
- owner: Bruk

Named in the Design section's "Per-pane state" subsection. Confirmed directly: no kernel state, no sdk field and no app code tracks or sends a focus-in/focus-out report for DEC private mode 1004, and `a-terminal-to-use-every-day.R4` (built) names exactly four input modes, not including it. The mechanism this would need - watching the DEC private-mode sequence that turns it on and off, the same shape `a-terminal-to-use-every-day`'s own C4 already describes for mouse mode, bracketed paste and DECCKM - is new kernel and sdk work, which this intent's own problem statement scopes outside itself ("entirely on the app side"). Were it built, it would need to follow pane focus as well as window focus, the same composition R6's own cursor rule already states for the artifact's "active pane of the focused window" - named here so that whoever eventually builds it does not have to rediscover the composition.

### C-sequencing: The first slice's own tasks run one after another, not in parallel, because they share `window.rs`
- owner: whoever plans this spec's own tasks

Restated from the Design section's own "Order of work": R1-R11 together are the largest single change to `AppWindow`'s own shape this spec makes, and every one of them touches the same struct and the same render path - sizing each as an independently landable task, as `.claude/skills/generating-tasks` would ordinarily prefer, would leave several of them unable to build or test in isolation against `main`. This is a real cost of this slice's own size, named here so it is not mistaken for an oversight when tasks are cut.

### C-selection: Selection and copy (`a-terminal-to-use-every-day`'s own task 11, not built) lands after this intent, on top of several panes from the start
- owner: Bruk

Bruk agreed the order today: this intent's own first slice (R1-R11) lands before selection and copy, which is not yet built. Whoever builds that task next inherits a window that already draws and attaches several panes at once - a selection's own bounds, highlight-painting and clipboard text must be scoped to one pane's own `Model` from the moment they are first built, never retrofitted from an assumption of one pane the way this intent's own code is being corrected away from. Named here as a heads-up for that task's own plan, not a requirement of this one.

### C-buttons: The pane caption's own four buttons are read from the artifact directly when R19 is built, not guessed at here
- owner: whoever plans R19's task

R13's own breakpoint table names "four buttons" at full width but the artifact's own demo markup draws them as decorative, unlabelled `aria-hidden` icons with no `aria-label` text this spec could read independently - their exact actions (split, close, and the other two) are inferable only from icon shape, not confirmed by this spec. R19 assumes a split and a close are among them because both are named elsewhere in the artifact and the intent's own outcome asks for both from the window; the plan should read `project/Organisms.dc.html`'s own Pane story directly for the other two rather than trust this spec's own account.

### C-inflight: Work already in flight on the same files
- owner: whoever plans each of this spec's own tasks

`terminal_element.rs`'s cursor-paint path (`the-cursor-animates-by-default`, in tasks) and `startup.rs`'s target-string assembly plus the sdk's pane shapes (`names-for-panes-nobody-named`, in tasks) are both touched by this spec's own tasks too. Each task should check for open work against these files when it starts, not only when it is ready to merge - the same discipline `the-cursor-animates-by-default`'s own C6 already states for itself.

### C-windows: Several windows stay out of this spec
- owner: Bruk

**2026-12-24:** the session switcher is now in, as R29 and R30. What follows about it was written before.

Carried from Q4. doc-10 R20 already settles "more than one window can be open" as in scope for M1 in general; nothing here builds, closes, or depends on a second window, and nothing here draws a session switcher. The orchestrator's own brief named "switching tabs and sessions" among the later requirements to include; this spec covers switching tabs (R16, R18) alone, since the intent's own proposed-outcome list never mentions switching sessions or a session switcher, only doc-10's own R20 does, in general. Whichever later piece of work takes either up should check this spec's own per-pane and per-tab state (window.rs's Design section, above) for what it would need to generalise further, from one window to several, and from one session to more than one shown at once.

### C-empty-window: What the window shows once a session's own last tab closes was left out, and is now R33
- owner: Bruk

**2026-12-24:** taken up by R33, because a window that can hold several sessions has somewhere to go when one ends. Kept as the record of why it waited.

doc-1 section 6's own release table names "the empty window and ended programs" under "The rest of M1," not under "M1b: a window to work in." R94 guarantees a session always has at least one tab and pane until it ends entirely, so every tree change R10 handles still leaves something to draw; a session's own last tab closing, which ends it, is the one case this spec does not design for, by that table's own words, not by oversight.

### C-contrast: Increase Contrast's own border is not built by this spec
- owner: Bruk

Named under R3. The artifact states this rule plainly (a 1px outline on every surface, 2px in the session colour on the active pane, under macOS's own Increase Contrast setting), but nothing in `crates/app/src/accessibility.rs` reads that system setting today - its one existing read, for Reduce Motion, is still a stub (`reduce_motion_enabled()`, TASK-1.63). Building a real read for Increase Contrast is the same shape of work, not something R3's own gap-and-rectangle mechanism needs in order to be true in ordinary mode.

### C-program-colours: A program cannot set or ask for the terminal's own text and background colours
- owner: Bruk

Found while writing R27, and unchanged by it. The app draws default text, the background and the cursor from its theme, so a program that sets them (OSC 10, 11 and 12) changes nothing. Nothing in the server sends the engine's replies back to a program either, so one that asks for the background, to choose its own light or dark colours, gets no answer. An answer needs a rule for a pane shown in a light and a dark window at once. Proposed: a slice of its own.

### C-sessions: What the session switcher leaves out
- owner: Bruk

- **Opening the app** opens the session last used, and `steg-app` when there is none (R23, decided by Bruk on 2026-12-24). The design says a window never opens a session you did not ask for, so a first run would be empty (`project/States.dc.html`, card 01, "Rules"). `steg-app` is kept for it, since an empty first window is a step more for everyone. It is also what opens when the last one has ended while others are open.
- **A session moved from the command line** shows its new place at the window's next re-read, not at once, until the server sends an event for a move. A new name shows at once (R57).
- **More chips than fit** even at two letters are not drawn, and the "+" stays. doc-10 already parks many chips as not designed. The palette reaches the rest (R34).
- **Ending a whole session** has no button: the design draws no close on a chip (doc-10's own open question). It is an action in the palette (R38).

### C-server-stopped: What R62 leaves out
- owner: Bruk

- **Return does not press the button**, so that a line being typed as the server stops cannot start one.
- **A connection that breaks while the server goes on** looks the same to the window, and gets the same words, which are then wrong about the programs. "Start again" goes back to the running server and the same session.
- **An app that cannot reach a server as it opens** still shows "disconnected" and the reason. Only a server that was there and stopped is covered.

### C-palette: What the palette leaves out
- owner: Bruk

- **Cmd-Return, "open beside":** the design says it opens the chosen pane beside the current one. A pane is in one tab, so it would have to move out of its own, and nothing says whether that is meant. Proposed: leave it out until it is.
- **"Needs you" holds only failed panes.** Waiting for a person needs the status protocol, in M2 (decision-7).
- **Two sizes are used unconfirmed:** 40px kept clear in a window under 720px wide, and a height of at most 60% of the window (doc-10, "not yet confirmed").
- **Renaming, and every setting but the theme** (R61), are later work, on top of R36. Find is now R41 to R44.

### C-find: What find leaves out
- owner: Bruk

Each can be a later slice; none is needed to find something.

- **Full-screen programs:** their screen has no row identities to answer with. vim and less have a search of their own.
- **Matching case, whole words and patterns:** the design draws no control for them.
- **Moving within the typed text:** it is edited at its end only, as the palette's is.
- **Searching every pane at once.** The design says search belongs to one pane.

### C-title-bar: What only a person can check
- owner: Bruk

The headless capture tool draws no macOS window: no lights, no moving, no double click and no full screen. GPUI's test window also panics when asked to move. After the build is installed, check by hand:

- the lights are centred in the strip, clear of the track, and work. macOS draws them in its own size, not the design's 12px;
- dragging empty bar and the name moves the window, and dragging a tab does not;
- a double click on empty bar does what System Settings says;
- entering and leaving full screen, with no gap left and no lights over the tabs afterwards. With the pointer at the top of a full screen, macOS slides its own menu bar and lights in, which may cover the tabs until it leaves.

### C-ended: What an ended pane leaves out
- owner: Bruk

- **Clicking the two offers.** `project/App.dc.html` draws them as buttons; card 02 in `States.dc.html` gives only their keys. A click there selects text, as today.
- **A row in the palette.** R36's list does not gain this one: Return belongs to the ended pane, as it does to the find field.
- **A full-screen program's last screen** is cleared when it is run again, with its alternate screen.

### C-tooltips: What tooltips leave out
- owner: Bruk

- **Keyboard focus.** The card also shows one for it, but no button can be reached by keyboard yet.
- **A status in words.** The card shows "blocked" on a ring. A tab's ring gives way to its close button under the pointer, so there is nothing to rest on.
- **Names cut short**, of tabs, chips and folders. The card is only for icons.
- **It can cover the buttons next to it** while it shows, as "beside the icon" puts it there. In light, over the current pane, it is white on white with no edge, as the design's colours have it.

### C-many-tabs: What scrolling tabs leaves out
- owner: Bruk

- **A sign that there are more.** The design draws none. A cut tab shows it, but at some widths the edge falls between two tabs, and then nothing does.
- **A ring out of view** is not seen until its tab is. The palette shows it (R34).
- **A cut tab moves when it is clicked**, so its close button can come under the pointer. A double click is covered; a slower second click there closes it.
- **More session chips than fit** are still not drawn (C-sessions).

### C-colour: What only a person can judge about the wash
- owner: Bruk

- **Whether it is too strong**, or shows bands on a real screen. It is a slice of its own, so it can be left out or made fainter without touching R57 and R58. The design's other candidate, the ramp's three colours at 16% and 24%, is not built.
- **Muted text is harder to read near the top left.** Worked out from the design's values, in dark it falls as low as 2.9:1 at the very corner of an active pane there (green), and secondary text to 4.4:1. Default text stays above 8:1. A fainter wash is the remedy, and the design's to choose.
- **A setting to turn it off** is not offered: "flat" is a control of the mock itself.

### C-theme: What the theme leaves out
- owner: Bruk

- **What macOS draws itself**, such as the window's three lights, keeps the system's look while the window is pinned to the other one. The capture tool cannot show it, so look at it by hand.
- **It is forgotten when the server stops**, until the config file exists (M2).

### C-confirm-off: The design says ending a session always asks
- owner: Bruk

Three places in the Design artifact of decision-10 say so: the "Session row" card (`project/Molecules.dc.html`, "Ending a session always asks first, whether or not anything is running in it"), card "Closing something that is still running" (`project/States.dc.html`, "a session") and the layout rules (`project/Tokens.dc.html`). They were read on 2026-12-29 from a saved copy of the version before the proposed drawings (`1798168242-fe7a`), not from the artifact itself. Bruk's decision of 2026-12-29 (R63) lets a person turn that off. The default agrees with the design. Proposed: change the design to say "unless turned off", and draw the settings row (R65). With it off, one press ends every program in the session, with no way back.

### C-carried: Q1 and Q7 are carried unchanged
- owner: Bruk

The icon (Q1) and the four old-board items (Q7: the terminal view's latency budget, measuring key to paint, font settings, and a terminal sized by another client) are each exactly as open as the intent records them; nothing in R1-R23 needs any of them decided, and this spec does not guess at an answer for either.
