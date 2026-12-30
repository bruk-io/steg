---
kind: plan
---
# Plan: A person can fill the tab with one pane and go back to the split

## Files that change

- crates/kernel/src/tab.rs
- crates/kernel/src/tree.rs
- crates/server/src/dispatch/pane.rs
- crates/server/src/runtime/start.rs
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/arrangement.rs
- crates/server/tests/dispatch/pane.rs
- crates/server/tests/events.rs
- crates/app/src/layout.rs
- crates/app/src/window.rs
- crates/app/src/startup.rs
- crates/app/src/actions.rs
- crates/app/src/palette.rs
- crates/app/src/caption.rs
- crates/app/src/tooltip.rs
- crates/ui/src/atoms/icon.rs
- crates/ui/src/atoms/icon_button.rs
- crates/ui/gallery/main.rs
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/fill_tab.rs (new)
- crates/app/src/window/attachment_tests/palette/strip.rs
- crates/app/src/window/attachment_tests/palette/theme.rs
- crates/app/scenarios/fill-the-tab.toml (new)
- crates/app/scenarios/caption-narrow.toml
- crates/app/scenarios/palette-actions.toml
- crates/app/scenarios/palette-actions-listed.toml
- crates/app/scenarios/palette-help.toml
- crates/app/scenarios/session-colour.toml
- crates/app/scenarios/session-colour-dark.toml
- crates/app/scenarios/session-end.toml
- crates/app/scenarios/session-wash.toml
- crates/app/scenarios/session-wash-dark.toml
- crates/app/scenarios/split-and-close-by-mouse.toml
- crates/app/scenarios/split-too-small.toml
- crates/app/scenarios/tooltip.toml
- crates/app/scenarios/tooltip-dark.toml

## Order of work

Nothing has to land first: no other intent and no decision record change. The code on `main` already keeps a tab's fill (`Tab::fill` in `crates/kernel/src/tab.rs`), takes `pane.set --zoomed` and `--no-zoomed`, and sends `zoomed` in `TabRecord` and `tab.layout_changed`. No method, parameter or record field is added.

This intent owns the rules for what ends a fill (R10, R12 to R17), in the kernel. `float-a-pane-above-the-splits` cites them and adds its own for floating panes, so it is built after step 1. Areas of concern C2 is shared with it, and nothing here builds a ring.

One builder takes the steps in order.

### Step 1: The server keeps the fill's rules
- delivers: R10, R12, R13, R14, R15, R16, R17, R18

A person can try it from the command line: `steg pane set <pane> --zoomed`, then `steg tab show` names that pane as both `zoomed` and current, and `steg pane focus`, `split` and `close` clear `zoomed`.

In `crates/kernel/src/tab.rs`:
- `Tab::fill_pane` also sets `current` (R10). It does not change the session's current tab.
- `Tab::focus` to a pane other than the filled one clears `fill`. Focusing the filled pane leaves it (R12).
- `Tab::split_pane` clears `fill` after its floor check has passed, so a refusal for room changes nothing and room is judged on the share (R13, R14).
- `Tab::insert_pane_for_move` clears the target's `fill`, and `Tab::remove_pane_for_move` clears the source's whichever pane leaves (R15).

In `crates/kernel/src/tree.rs`:
- `Tree::record_exit` closes a shell's pane through `Tree::close_pane` today. Move that body into a private helper that `record_exit` calls, and have only the public `close_pane` clear the tab's fill on top of it. `Tab::close_pane` stays as it is: it already clears the fill when the filled pane goes, and leaves it otherwise (R15, R16).
- `Tree::move_pane_to_tab` checks the floor before it touches either tab already, so a refused move keeps both fills.

Rollbacks of a split that failed (R14), each leaving the current pane and the fill as they were before the split:
- `split` in `crates/server/src/dispatch/pane.rs`, for a refused label. It already restores the current pane; after that, put back the fill read before the split with `Tree::fill_pane`.
- `rollback_mint` in `crates/server/src/runtime/start.rs`, for a program that cannot be started. Its `Tree::close_pane` makes the split target current, and `dispatch` has cleared the fill by then. So whether or not the tab was filled, restore the tab's current pane from the `Arrangement` taken before (`before`) with `Tree::set_tab_current_pane`, then call `Tree::fill_pane` if a fill was set, with a small accessor in `crates/server/src/runtime/arrangement.rs` for the two.

Telling clients. `crates/server/src/runtime/mod.rs` sends `pane.focus` through `emit_focus_event` alone, not `arrangement::emit_changes`, so a focus that ends a fill would send no `tab.layout_changed` and every window would go on drawing it. In `arrangement.rs`, split the layout loop of `emit_changes` into `emit_layout_changes`, and call it in `mod.rs` before `emit_focus_event`. Splits, closes, moves and `pane.set` already go through `emit_changes`.

`pane.set` in `dispatch/pane.rs` needs no change: the same targets reach `fill_pane` and `unfill_pane` (R18).

Tests: new cases beside the fill tests in `tab.rs` and `tree.rs`; in `crates/server/tests/dispatch/pane.rs` and `crates/server/tests/events.rs`. `a_zoomed_pane_can_be_read_and_is_told_of_once` fills a pane that is not current, so it now also expects `pane.focused`.

### Step 2: The window draws the fill
- delivers: R4, R5, R6, R7, R8, R9, R11

A person can try it with the command from step 1: the window shows the one pane at once, and `--no-zoomed` or a focus key brings the split back.

In `crates/app/src/layout.rs`, two pure functions over the split layout, the content rectangle and the filled pane, if one is to be drawn:
- the drawn rectangles: all of `pane_rectangles`, or the one that `pane_rectangles` gives a layout of that leaf alone. A single leaf has no divider.
- the sized rectangles: every pane's share, with only the filled pane's replaced by its drawn rectangle (R8, R9).

In `crates/app/src/window.rs`:
- `Attachment` keeps the tab's `zoomed`, set from the `TabRecord` in `switch_tab` and from `Attached`, which gains the field in `crates/app/src/startup.rs`. The first sizes declared at attach use the sized rectangles too.
- `handle_tree_event` passes `zoomed` from `tab.layout_changed` to `handle_layout_changed`, which today drops it. Write it wherever the layout's borders are taken: `attachment`, the followed `tabs` records and a `fresh` record still awaiting attaches. A change of `zoomed` alone leaves the leaves as they were and fetches nothing.
- One function says which fill is drawn: `zoomed` only when it equals `current_pane_for_display` (R11). So an unanswered focus draws the split at once, a refused one draws the fill again, and a server older than R10 that fills a pane that is not current draws the split.
- Everything that asks where panes are drawn uses the drawn rectangles: `press`, the divider hit test, the pane under the pointer and `drag_past_edge`, `panes_in_layout_order` in `render`. `split_fits`, focus by direction, border dragging's own arithmetic and `smallest_window::with_panes` keep the split layout.
- `declare_sizes_for_layout` takes the sized rectangles. Hidden panes stay attached and are never detached (R7).
- One function is called whenever the drawn fill may have changed (the layout event, a focus request and its reply, a committed reconciliation, `switch_tab`). When panes are about to stop being drawn it releases their held buttons (`let_go`), ends a border drag and closes a find field on a hidden pane, and then declares sizes.

Tests: unit tests in `layout.rs`; window tests in `crates/app/src/window/attachment_tests/palette/fill_tab.rs`, listed with the other modules in `palette.rs`.

### Step 3: The caption button and the palette action
- delivers: R1, R2, R3

A person can now fill and restore with no command line.

- `crates/app/src/actions.rs`: `PaneAction::Fill`, which does not repeat, and an entry with no key titled "Pane: Fill the tab" between "Pane: Split down" and "Pane: Close" (`TABLE` becomes 30).
- `crates/app/src/window.rs`: `act_on` sends `pane.set` with `zoomed` true or false for that pane, by whether a fill is drawn. It does nothing when the window has no events (`watching` false), since it could not show the result.
- `crates/app/src/palette.rs`: the palette is told whether the tab is filled, when it opens and when that changes while it is open, and lists the action as "Pane: Restore the split" then, matched by that name.
- `crates/app/src/caption.rs`: `action_of` answers `IconKind::Expand` with the action, and `button` draws `IconKind::Restore` while filled. `steg_ui`'s pane caption already asks for the button and drops it under 200px.
- `crates/app/src/tooltip.rs`: a `Button` for it, reading "Fill the tab" or "Restore the split" with no shortcut.
- `crates/ui/src/atoms/icon.rs`, `crates/ui/src/atoms/icon_button.rs` (`icon_size` matches every kind; `Restore` takes the usual size) and `crates/ui/gallery/main.rs`: `IconKind::Restore`. Its strokes are those of the "Restore" glyph in the artifact's `project/IconSet.dc.html` (version `1798168242-fe7a`), on the 16 grid at width 2: `M13 3L9.5 6.5`, `M9.5 3.5v3h3`, `M3 13l3.5-3.5`, `M6.5 12.5v-3h-3`. The words are those of `project/App.dc.html` (`zoomLabel` and the palette's list). The export under `design/` does not hold these pages, so read the artifact.

The new button moves the two split buttons 24px to the left and adds a palette row. Update the pointer positions and row counts in the scenarios listed above, `the_buttons_of_a_panes_caption_touch` in `strip.rs`, and the listings tested in `actions.rs` and `palette.rs`. In `caption-narrow.toml`, move the press on the muted Split right button, and the move before it, from x = 602 to x = 578: with the new button, 602 is Split down, which would make a fourth pane. Add the scenario `crates/app/scenarios/fill-the-tab.toml`: split, fill by the button, restore by the palette. It is what the pull request's pictures come from, run with `just capture-scenario fill-the-tab`.

## Risks

- Step 2 is the riskiest. `window.rs` asks for pane rectangles in several places, and one left on the split layout lets a press or a wheel step reach a hidden pane (R11). The window tests press and scroll where a hidden pane would be.
- `pane.focus` has its own event path (step 1). Any other change that ends a fill without `emit_changes` would leave windows drawing a stale fill; `events.rs` covers each way in.
- C1: the plan builds R10, the safest behaviour the spec requires while the owner has not confirmed it, so a fill from a script takes the person's typing with it. Changing the answer changes `Tab::fill_pane` and its tests.
- C2: a hidden pane's status shows nowhere in the bar. Not built here. The recommendation would need decision-7 changed by its own pull request.
- C3: the Restore glyph is built as R2 has it. Changing it is one line in `caption.rs`.
- C4: a busy agent's split or close restores a person's fill, as R13 and R15 require.
- R9 rests on a window declaring the size. With no window open, a fill from the command line resizes no terminal until a window draws the tab.

## Proof

- R1: a window test that the button is between `split-down` and `close-pane`, in a one-pane tab too, absent in a caption under 200px, with the tooltip "Fill the tab" (`tooltip.rs` test).
- R2: a window test that while filled the same button reads "Restore the split" and sends `zoomed` false; the pictures show the glyph.
- R3: tests in `palette.rs` for the order, both titles, no shortcut and the title changing while open; `choosing` it sends `pane.set`.
- R4: `layout.rs` tests (the filled pane's rectangle equals a lone pane's, no divider) and a window test that only that pane is drawn and a drag where the border was sends nothing.
- R5: window tests that feed `tab.layout_changed`, and that attach to and switch to a tab whose record has `zoomed`; by hand, `steg pane set <pane> --zoomed` with the window open.
- R6: kernel test that fill then unfill leaves the layout and every ratio equal.
- R7: window test that output for a hidden pane arrives, no detach is sent, and it is shown after restore. By hand, a counter in the hidden pane has gone on.
- R8: window test that a fill declares nothing new for hidden panes, and that a resize during a fill declares their shares.
- R9: window test that the filled pane declares the whole tab's size, and its share again on restore.
- R10: kernel and dispatch tests that filling a pane that is not current makes it current and leaves the session's current tab.
- R11: window tests in `fill_tab.rs`: keys, pasted text, wheel and press reach only the drawn pane; a held button is released when a fill hides its pane; with `zoomed` naming a pane that is not current the split is drawn.
- R12: `events.rs`: focus by direction and by pane each send `tab.layout_changed ... zoomed none` then `pane.focused`; an edge with no wrap and focusing the filled pane send no `tab.layout_changed` and leave `zoomed` as it was (`pane.focused` is still sent, as today).
- R13: kernel test that a split of a filled tab clears it, with and without `--no-focus` (dispatch test), and is refused by the share's room.
- R14: dispatch test for a refused label, kernel test for room, and `events.rs` tests for a program that cannot start: fill and current pane as before, and, in a tab with no fill, a split of a pane that is not current leaves the current pane unchanged.
- R15: kernel tests for close of the filled and of another pane and for moves both ways; a server test that a close refused for a running program keeps the fill.
- R16: kernel test that `record_exit` of a hidden shell keeps the fill and of the filled one clears it.
- R17: dispatch test that `tab.new`, `tab.focus`, `pane.resize`, `pane.swap`, `pane.send` and `pane.capture` leave `zoomed`.
- R18: dispatch test that both flags take the same targets and succeed with the same output, including for a pane that is not current.
- All: `just check` passes.
