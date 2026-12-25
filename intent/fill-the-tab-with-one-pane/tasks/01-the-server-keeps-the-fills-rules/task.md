---
kind: task
step: 1
delivers: [R10, R12, R13, R14, R15, R16, R17, R18]
size: 3
---
# Task: The server keeps the fill's rules

## What to build

Step 1 of `intent/fill-the-tab-with-one-pane/plan.md`; the requirements are in `spec.md` beside it. Server and kernel only. The kernel already keeps a tab's fill (`Tab::fill`), the server already takes `pane.set --zoomed` and `--no-zoomed` and sends `zoomed` in `TabRecord` and `tab.layout_changed`. No method, parameter or record field is added, and no decision record changes. `float-a-pane-above-the-splits` cites these rules; nothing for floating panes or rings is built here.

`crates/kernel/src/tab.rs`:
- `Tab::fill_pane` also sets `current` (R10). It does not change the session's current tab.
- `Tab::focus` to a pane other than the filled one clears `fill`. Focusing the filled pane leaves it (R12).
- `Tab::split_pane` clears `fill` after its floor check has passed, so a refusal for room changes nothing and room is judged on the pane's share (R13, R14).
- `Tab::insert_pane_for_move` clears the target's `fill`, and `Tab::remove_pane_for_move` clears the source's whichever pane leaves (R15).

`crates/kernel/src/tree.rs`:
- `Tree::record_exit` closes a shell's pane through `Tree::close_pane` today. Move that body into a private helper that `record_exit` calls, and have only the public `close_pane` clear the tab's fill on top of it. `Tab::close_pane` stays as it is: it already clears the fill when the filled pane goes (R15, R16).
- `Tree::move_pane_to_tab` already checks the floor before it touches either tab, so a refused move keeps both fills.

A split that fails leaves the current pane and the fill as they were before it (R14):
- `split` in `crates/server/src/dispatch/pane.rs`, for a refused label. It already restores the current pane; after that, put back the fill read before the split with `Tree::fill_pane`.
- `rollback_mint` in `crates/server/src/runtime/start.rs`, for a program that cannot be started. Its `Tree::close_pane` makes the split target current, and `dispatch` has cleared the fill by then. So whether or not the tab was filled, restore the tab's current pane from the `Arrangement` taken before (`before`) with `Tree::set_tab_current_pane`, then call `Tree::fill_pane` if a fill was set, with a small accessor for the two in `crates/server/src/runtime/arrangement.rs`.

Telling clients: `crates/server/src/runtime/mod.rs` sends `pane.focus` through `emit_focus_event` alone, not `arrangement::emit_changes`, so a focus that ends a fill would send no `tab.layout_changed` and windows would keep drawing it. In `arrangement.rs`, split the layout loop of `emit_changes` into `emit_layout_changes`, and call it in `mod.rs` before `emit_focus_event`. Splits, closes, moves and `pane.set` already go through `emit_changes`. `pane.set` needs no change (R18).

Tests: new cases beside the fill tests in `tab.rs` and `tree.rs`, and in `crates/server/tests/dispatch/pane.rs` and `crates/server/tests/events.rs`. `a_zoomed_pane_can_be_read_and_is_told_of_once` in `events.rs` fills a pane that is not current, so it now also expects `pane.focused`.

A person can try it: `steg pane set <pane> --zoomed`, then `steg tab show` names that pane as both `zoomed` and current, and `steg pane focus`, `split` and `close` clear `zoomed`. The window still draws the split; that is the next task.

## Done when

- A kernel and a dispatch test show that filling a pane that is not current makes it current and leaves the session's current tab (R10).
- `events.rs` shows that focus by direction and by pane, ending a fill, each send `tab.layout_changed` with no `zoomed` and then `pane.focused`; an edge with no wrap, and focusing the filled pane, send no `tab.layout_changed` and leave `zoomed` (R12).
- Tests show that a split of a filled tab clears the fill, with and without `--no-focus`, and is refused for room judged on the share (R13).
- Tests show that a split refused for a bad label or for room, or whose program cannot be started, leaves fill and current pane as before, including a split of a pane that is not current in a tab with no fill (R14).
- A kernel test with nested splits and uneven ratios shows that fill then unfill leaves the layout tree and every ratio equal (R6, for task 02, which delivers it; `fill_pane_does_not_change_the_layout_tree` compares only pane ids and count).
- Kernel tests show that closing the filled or another pane, and moving a pane out of or into the tab, clear the fill; a server test shows that a close refused for a running program keeps it (R15).
- A kernel test shows that `record_exit` of a hidden shell keeps the fill and of the filled one clears it (R16).
- A dispatch test shows that `tab.new`, `tab.focus`, `pane.resize`, `pane.swap`, `pane.send` and `pane.capture` leave `zoomed` (R17).
- A dispatch test shows that `--zoomed` and `--no-zoomed` take the same targets and succeed with the same output as before, including for a pane that is not current (R18).
- `just check` passes.
