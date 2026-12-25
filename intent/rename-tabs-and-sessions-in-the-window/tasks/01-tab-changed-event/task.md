---
kind: task
step: 1
delivers: [R12, R13]
size: 3
---
# Task: A tab renamed or moved elsewhere shows at once

## What to build

Step 1 of the plan (spec R12, R13). Today no event says that a tab's label or position changed, so an open window shows the old name.

- `crates/sdk/src/tree_event.rs`: `TreeEvent` gains `TabChanged { id, label, position }`, named `tab.changed` (doc-14 carries these three).
- `crates/sdk/src/description/methods/event.rs`: `events()` gains its record. The counts of 17 events in `tree_event.rs` and `description/methods/tests.rs` become 18.
- `crates/server/src/runtime/arrangement.rs`: `TabArrangement` gains the label, and `SessionArrangement`'s tab order gives the position, counted as `tab list` counts it. `emit_changes` sends `tab.changed` to the tab's session when the label differs, and, only when a session has the same set of tab ids before and after, for each tab whose place differs. So a tab made or closed (`pane.move` closing one included) sends nothing more, and a new tab never gets one. Check that `tab.set`, `tab.unset` and `tab.move` all pass through a path that calls `emit_changes` (the general arm of `runtime/mod.rs` does today).
- `crates/app/src/window.rs`: add the variant to `qualifies_for_reconciliation` (`may_follow_tab(attachment, id)`, so the tabs are read again) and to `note_rerun`'s match. `crates/app/src/caption.rs`: add it to the arm of `apply` that changes nothing. `session.changed` already does this for a session.
- Server tests go in `crates/server/tests/events.rs`.

To try: with the app open, `steg tab set --label build` and `steg tab unset --label` change the bar straight away, and `steg event watch --for tab.changed` prints each. The server has to be restarted to send the event.

## Done when

- Server tests show one `tab.changed` for a set and for an unset, one for each tab a `tab.move` moves, none for a set of the same label and none for a tab closed.
- A window test that delivers `tab.changed` shows the tabs are read again.
- `just check` passes.
- The pull request says what `steg event watch --for tab.changed` printed and that a tab renamed from the command line showed in an open window at once, or says the person's check was not run.
