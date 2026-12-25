---
kind: plan
---
# Plan: A person can float a pane above a tab's splits, move it, and put it away

## Files that change

- crates/sdk/src/layout.rs
- crates/sdk/src/lib.rs
- crates/sdk/src/record.rs
- crates/sdk/src/tree_event.rs
- crates/sdk/src/description/shapes.rs
- crates/sdk/src/description/methods/pane.rs
- crates/sdk/src/description/methods/tab.rs
- crates/sdk/src/description/methods/event.rs
- crates/sdk/src/description/methods/errors.rs
- crates/sdk/src/description/methods/tests.rs
- crates/kernel/src/tab.rs
- crates/kernel/src/tree.rs
- crates/kernel/src/error.rs
- crates/server/src/dispatch/pane.rs
- crates/server/src/dispatch/tab.rs
- crates/server/src/dispatch/kernel_error.rs
- crates/server/src/dispatch/lookup.rs
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/start.rs
- crates/server/src/runtime/arrangement.rs
- crates/server/tests/dispatch/pane.rs
- crates/server/tests/events.rs
- crates/server/tests/pane_declare_size.rs
- crates/steg/tests/cli_floating.rs (new)
- crates/app/src/window.rs
- crates/app/src/startup.rs
- crates/app/src/tabs.rs
- crates/app/src/caption.rs
- crates/app/src/closing.rs
- crates/app/src/palette.rs
- crates/app/src/layout.rs
- crates/app/src/mouse.rs
- crates/app/src/actions.rs
- crates/app/src/floating.rs (new)
- crates/app/src/lib.rs
- crates/app/scenarios/floating-panes.toml (new)
- crates/ui/src/organisms/floating_pane.rs (new)
- crates/ui/src/organisms/mod.rs
- crates/ui/src/molecules/pane_caption.rs
- crates/ui/design/foundations.json
- crates/ui/src/foundations/generated.rs
- docs/spec/doc-2 - Spec-CLI.md
- docs/spec/doc-14 - Spec-wire-protocol.md
- docs/spec/doc-15 - Spec-domain.md

## Order of work

**What must be on `main` first.** Before step 1: `fill-the-tab-with-one-pane`, in full (its plan is pull request 464). That intent owns the fill rules, the window's drawing of a fill, and the layout changes sent on the focus path; both rewrite `Tab::focus`, `split_pane`, `close_pane` and the move functions in `crates/kernel/src/tab.rs`, so this work is written against its rules and adds only what is about floating panes (R14), in steps 1, 3, 5 and 6. Before steps 6 and 7: the Design artifact draws floating and minimised panes (C2). No decision record changes.

Steps 3 to 5 give a person the whole of floating from the command line. Until step 6 the window does not show a floating pane: it vanishes from the tab there, and is reached with `steg pane set --no-floating`.

### Step 1: The kernel holds floating panes beside the tree
- delivers: R12, R15, R16, R18

No method, flag or field reaches this, so nothing on `main` can put a tab into a half-built state. These rules are one step because the first pane that leaves the tree reaches every rule that assumes `Tab::panes` equals the tree's leaves.

- `crates/kernel/src/tab.rs`: `Tab` holds the floating list and the split panes in the order each was last current. `reorder_panes_to_match_layout` and `panes_match_layout` mean leaves, then the floating list. New `float` (refused for the last leaf; clears a fill on that pane; leaves `current`) and `unfloat` (default: the most recent split pane, on its right; refused under the floor as `would_violate_floor_inserting` judges it). Shares are clamped: size to 1000 and to R100's floor where the tab has a size, then place so the whole pane is inside.
- Same file: `split_pane`, `resize_pane`, `resize_pane_by` and `swap_panes` refuse a floating pane; `fill_pane` refuses one; `neighbour` answers `Edge` from one. `close_pane` and `remove_pane_for_move` promote a floating pane when the last leaf goes: the front-most shown, else the front-most minimised. So `tab_now_empty` is true only with nothing floating. `insert_pane_for_move` and `would_violate_floor_inserting` use the most recent split pane when the current one floats. Focusing a floating pane ends a fill, by the rule `fill-the-tab-with-one-pane` already put in `Tab::focus`; its close and move rules apply to floating panes unchanged.
- `crates/kernel/src/tree.rs`: `size_changed` reports floating panes too, each at its declared size or its share of the tab. New `float_pane` and `unfloat_pane`.
- The errors "pane is floating", "pane is not floating" and "last split pane": `shapes.rs`, `errors.rs`, `kernel/src/error.rs` and `dispatch/kernel_error.rs`.

Nothing to try by hand.

### Step 2: The window copes with a floating pane it does not draw
- delivers: R22, R24

The field is on the wire and always empty until step 3.

- `crates/sdk/src/layout.rs`: a new `FloatingPane` (`pane`, `left`, `top`, `width`, `height` in permille, `minimised`), exported from `lib.rs`. `Layout` does not change. `record.rs` `TabRecord` and `tree_event.rs` `TabLayoutChanged` gain `floating`, back to front, with `#[serde(default)]`; declare it in `methods/tab.rs` and `methods/event.rs`.
- `crates/server`: `dispatch/tab.rs` `record_for` fills `floating` from the kernel.
- `crates/app/src/window.rs`: a pane that a fresh `TabRecord` or `tab.layout_changed` lists in `floating` is detached with `drop_panes`. It is not marked `layout_gone`. `current_pane` takes the server's value even when the window holds no state for that pane, so `current_pane_and_writer_mut` finds nothing and no key or paste is sent. A hold on `Wanted::Pane` resolves for it, and `startup.rs` opens a tab whose current pane floats. `tabs.rs`, `caption.rs`, `closing.rs` and `palette.rs` take the new field where they build a record or event. Tested against the app's fake server.

Nothing to try by hand.

### Step 3: A pane can be floated and put back from the command line
- delivers: R1, R10, R11, R13, R14, R17, R25

- `methods/pane.rs`: `pane set` gains `--floating` and `--no-floating`, `--left`, `--top`, `--width`, `--height`, `--beside` and `--direction`; `pane unset` gains `--floating`. Until step 6, floating a split pane needs all four of left, top, width and height, and is refused as a bad request without them: no default is invented.
- `crates/server`: `dispatch/pane.rs` `set` checks everything, label included, before it changes anything. `runtime/arrangement.rs` compares `floating` in `emit_changes` and in the `emit_layout_changes` that `fill-the-tab-with-one-pane` adds for the focus path.
- Spec documents: doc-15 R8, R11 and its open question, R96, R112, R113 (R95 and R100 stand); doc-14 "Pane layout" and the tab row; doc-2 sections 3, 5 and 8. No number changes.

A person can try: `steg pane set <pane> --floating` with the four shares, `steg tab show`, then `--no-floating`.

### Step 4: A floating pane can be moved, resized, raised, minimised and restored from the command line
- delivers: R3, R4, R5, R6, R7, R8, R9, R21, R25

- `methods/pane.rs` and `dispatch/pane.rs`: `pane set` takes the four shares on a floating pane, and `--minimised` and `--no-minimised`; `pane unset --minimised` restores. A geometry flag or `--minimised` on a split pane is "not floating". One call applies all of it or none.
- `kernel/src/tab.rs`: `focus` raises a floating pane to the front and restores a minimised one, so `pane focus` and the palette's go-to do both. `Runtime::handle` sends `pane.focus` and `tab.focus` through `emit_focus_event`, not `emit_changes`; the `emit_layout_changes` of `fill-the-tab-with-one-pane` step 1, comparing `floating` since step 3, is what tells every window of a raise or a restore by focus (R21). `crates/server/tests/events.rs` asserts that `pane.focus` on a back floating pane, and on a minimised one, sends `tab.layout_changed`. Minimising the current pane makes the front-most shown floating pane current, else the most recent split pane. A minimised pane keeps the size it had when it was minimised: `size_changed` reports that size, not a new share. Restored, it has its place and size.
- `shown_status` already reads `Tab::panes`; add the tests, not a new rule. Which tabs draw a ring stays as it is (C1).
- Window: nothing new to draw. A minimised pane stays listed in the palette, which reads `pane.list`.
- Spec documents: doc-2's new flags.

### Step 5: A new pane can start out floating
- delivers: R2, R14

- `methods/pane.rs`: `pane new [tab]`, with `--left`, `--top`, `--width`, `--height`, `--cwd`, `--label`, `--focus`, `--no-focus` and a program after `--`; `--left`, `--top`, `--width` and `--height` are required until step 6. It returns the pane's identifier. It takes no `--env` and no `--file`: the specs of `start-a-program-with-its-own-environment` and `show-a-file-beside-your-work` do not name it, and adding either is a change of spec. Add it to `HANDLED` and to the lists in `methods/tests.rs`.
- `crates/server/src/dispatch/lookup.rs`: classify `pane.new` as `false` in `DEFAULTABLE_METHODS`. With no tab it means the calling pane's tab; outside a pane it is refused, as `writes-need-a-real-target.R1` requires.
- `kernel/src/tree.rs` and `tab.rs`: `new_floating_pane` mints and names the pane as `split_pane` does, puts it in front, and makes it current unless told not to. Made current, it ends a fill; with `--no-focus` it leaves the fill (R14). A program that cannot start puts the fill back, by the `rollback_mint` rule of `fill-the-tab-with-one-pane`.
- `server/src/runtime/mod.rs` and `start.rs`: route `pane.new` through `start_and_dispatch`; extend `new_pane_from`, `emit_creation_events`, `rollback_mint` and `resolve_default_cwd` (the working directory comes from the tab's current pane, as for a split). A program that cannot start leaves nothing behind.
- Spec documents: doc-2 sections 3 and 8.

### Step 6: The window draws floating panes, and the default place and size
- delivers: R2, R3, R5, R14, R19, R20, R22, R23, R24

Waits on C2: the Design artifact has to draw the frame, the default place and size, and where a minimised pane shows. R19 takes the place of `fill-the-tab-with-one-pane.R4`, which is on `main` by then. Nothing here is built from a value the artifact does not give.

- The default: the values go into `crates/ui/design/foundations.json` and `generated.rs` if the artifact names them as tokens, and into the kernel as permille. `pane new` and `pane set --floating` stop requiring the four shares.
- `crates/app/src/floating.rs` (new, listed in `lib.rs`): pure functions from the shares and the content area to rectangles, the front-most pane under a point, and whether shown floating panes wholly cover a rectangle (by their union, not one at a time).
- `window.rs` attaches shown floating panes as it does leaves, draws them after the tree in the server's order with `organisms/floating_pane.rs`, declares their sizes, and draws none while a pane fills the tab. A minimised one is detached. A window made smaller crops and sends nothing that moves a pane.
- `window.rs`: no key or paste goes to a current pane that is wholly covered (R22).
- `mouse.rs`: every pointer path (click, wheel, held button, selection) asks `floating.rs` which pane is front-most under the pointer before it looks at the tree or a border. A click focuses it, which raises it; a wheel scrolls it and focuses nothing. `drop-a-file-onto-a-pane` and `open-links-from-a-pane` use the same function; no second hit test.
- `layout.rs` keeps the gap between split panes as it is (R20).
- `crates/app/scenarios/floating-panes.toml` captures it in light and dark.

### Step 7: A floating pane is handled by hand
- delivers: R4, R6, R8, R21, R23

Waits on C2 for the handles, gestures, controls and palette words.

- A drag moves or resizes through `pane set`, stopping at the floor, as `divider.rs` does for a border.
- `actions.rs`, `palette.rs` and `caption.rs` (with `molecules/pane_caption.rs`): float, new floating pane, put back, minimise and restore, in the design's words and places, sending the same methods the CLI sends. `bind-your-own-keys` owns keys for actions; no key is added unless the design draws one.

## Risks

- **Step 1 is the riskiest.** `Tab` has two lists that must agree, and several paths assume the current pane is a leaf: `insert_pane_for_move` asserts it. Every such path is named in steps 1 and 2 and has a test in the proof.
- **The spec is wrong about an open window.** Its Design says an app built before this types into no floating pane (read, not run). By the code, a window already open marks a floated pane `layout_gone`, keeps its state, and takes it as current, so keys would still go to it unseen. Step 2 fixes this in the app. A window built before step 2 and left open against a new server is not fixed: restart the app with the server.
- Between step 3 and step 6 a floated pane is out of sight in the window and, if current, takes no typing. That is the safe choice, and reads as a lost keyboard. The owner may hold steps 3 to 5 until the design is drawn.
- C1: a minimised pane on the selected tab shows no ring. Nothing here changes decision-7.
- C2: steps 6 and 7 cannot start, and until then `pane new` and floating need a place and size.
- C3: step 6 stops keys only for a wholly covered pane. A partly covered one with its cursor hidden still takes them; that is the owner's to decide.
- C4: floating panes are ordered front last, so a position can name another pane after a click. Scripts should use identifiers. The intent's order is kept.
- C5: `restore-layout-after-restart` is not built. Whichever is built second saves floating panes; if it lands first, step 3 adds them to its saved layout.
- `rename-tabs-and-sessions-in-the-window` also changes `runtime/arrangement.rs`. It owns `tab.changed`; this adds only the `floating` comparison.

## Proof

Run `just check`. New kernel tests are in `crates/kernel/src/tab.rs` and `tree.rs`, API tests in `crates/server/tests/dispatch/pane.rs` and `crates/server/tests/events.rs`, command tests in `crates/steg/tests/cli_floating.rs`.

- R1: kernel: floating a leaf gives its space to its sibling, puts it front-most and leaves `current`. CLI: the program's process is the same before and after.
- R2: CLI: `pane new` prints an identifier; outside a pane with no tab it is refused and makes nothing; `--label`, `--cwd`, a program, `--no-focus` and another tab each take effect; a program that fails leaves no pane. Step 6: with no place given it takes the design's.
- R3: kernel: out-of-range shares are clamped to the nearest inside the tab; `tab show` prints permille. Step 6: the default matches the artifact.
- R4: kernel: a resize under 20 by 4 stops at the floor and succeeds; `declare_size` smaller moves and closes nothing. Step 7: a live drag.
- R5: kernel: focus moves a floating pane to the end of the list. App: hit-test tests in `floating.rs`; a wheel changes no focus.
- R6: kernel: minimise then restore gives the same place and size, the reported size does not change while minimised, and a split pane is refused. CLI: output printed while minimised is in `pane capture` afterwards.
- R7: kernel: each of the three cases.
- R8: CLI: `pane list` includes it and `pane focus` restores it. App: a palette test that choosing it sends `pane.focus`.
- R9: kernel: `tab_shown_status` names a floating and a minimised pane in doc-15's order.
- R10: kernel: the default side and pane, `--beside` with `--direction`, the floor refusal changing nothing, `current` unchanged.
- R11: kernel and CLI: the refusal and its error.
- R12: kernel: close, shell exit and move of the last leaf, with a shown and with only a minimised pane; the tab and session stay.
- R13: server: `tab close` and `session close` without `--force` are refused for a running floating, and a running minimised, pane. App: `closing.rs` names it.
- R14: kernel and CLI: filling a floating pane is refused; floating the filled one clears the fill; focus and `pane new` end it, `--no-focus` does not.
- R15: kernel and CLI: `pane list` order and a position target.
- R16: kernel: a direction from a floating pane is `Edge`, with wrap; from a split pane it never lands on one.
- R17: CLI: `pane split`, `pane swap` (either side) and `pane resize` fail and the tab is unchanged.
- R18: kernel: a moved floating pane is a leaf, including when the target's current pane floats; `tab move` keeps the floating list.
- R19: app tests of the rectangles and order; the `floating-panes` capture.
- R20: the existing tests in `crates/app/src/layout.rs` pass unchanged; a person compares the capture with the artifact.
- R21: server: each change sends `tab.layout_changed` to a second client. A person runs each from the CLI with two windows open, and each from the window.
- R22: app: with the current pane floated, minimised or wholly covered, keys and paste send nothing; `pane send` still delivers.
- R23: a person compares each control and gesture with the artifact; steps 6 and 7 cite the passage for each value.
- R24: the existing kernel, server, CLI and app tests pass; a tab with no floating pane has `floating` empty and sends no new event.
- R25: CLI: one program prints a counter while its pane is floated, moved, resized, minimised, restored and put back; `pane capture --scrollback` has every line and the process is the same.
