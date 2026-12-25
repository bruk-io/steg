---
kind: task
step: 7
delivers: [R9, R10]
depends: [04-server-says-what-a-pane-shows, 06-window-shows-waiting-and-progress]
size: 3
---
# Task: Finished and failed stop showing when the person deals with them

## What to build

Plan step 7 (R9, R10).

- `crates/kernel/src/records.rs`: a finished or failed record gets a dismissed mark and, when finished, a 10-minute deadline. Dismissed records stay listed, with `shown` false; a new report for the `id` shows again. Waiting and running are never dismissed.
- `crates/kernel/src/tree.rs`: `note_input`, `acknowledge_pane`, `next_status_deadline` and `expire_statuses` cover the records. `crates/server/src/runtime/input.rs` and `events.rs` use task 04's helper.
- `pane unset --status` in `crates/sdk/src/description/methods/pane.rs` and `crates/server/src/dispatch/pane.rs` calls `Tree::acknowledge_pane`, which nothing in the server calls today.
- `crates/app/src/window.rs`: a press in a pane whose `shown` is finished, failed or bell sends `pane.unset` with `status`, besides what the press already does. Clicking a tab, or a notification, sends nothing. Against a server with no `shown`, `unset --status` gets the server's ordinary error.

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- A failed command's status goes when the pane is clicked.
- Kernel tests with time passed in show finished still shown at 599 seconds and not at 600, a key dismissing finished and failed, the record still listed, and a tab focus changing nothing (R9).
- `crates/server/tests/dispatch/pane.rs` covers `unset --status`, and a `window.rs` test shows a press sends it for finished, failed and bell and not for waiting (R10).
