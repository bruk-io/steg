---
kind: task
step: 9
delivers: [R1, R10]
depends: [05-pane-focus-fill, 06-pane-click-focus, 08-key-routing-no-race, 09-capture-mid-scenario-mutation, 10-event-subscription-decoding]
size: 3
---
# Task: The window reconciles on a tree event, and the local focus belief's full lifecycle

Task 01 merged as pull request 193; the function is `crate::layout::pane_rectangles`.

## What to build

Plan step 9, the behaviour half (task 10 is the groundwork). R1 and R10 both become true and provable here, together - deliberately not split further, since landing the reconciliation without the per-call `Writer` targets, or either without the other, would leave R10 not actually true.

In `crates/app/src/window.rs`: on any `ClientEvent::Tree` (task 10) whose `TreeEvent` is `pane.created`, `pane.closed`, `tab.created`, `tab.closed`, `pane.focused` or `tab.focused`, re-fetch the shown tab's current `TabTree` (`tab.show`) and reconcile: attach task 03's own per-pane collection for a pane newly present (the same `pane.attach` sequence `startup.rs` already does), detach one no longer present (closing its stream), and recompute every rectangle (task 01) and declared size (task 04) from the fresh layout. Never trust an event's own payload for layout or focus - always re-fetch. State plainly on the pull request, not fixed here: `pane.split`'s own dispatch re-focuses the new pane but emits no focus event for it (`emit_creation_events`/`emit_focus_event` fire only for `tab.focus`/`pane.focus` by method name, checked directly against `crates/server/src/runtime/start.rs:326-394` and `events.rs:61-98`) - this is why the reconciliation costs an extra round trip rather than reading the new focus straight off the event, and nothing in this task closes that gap in the kernel or server.

This reconciliation is also the second place (beside its own reply) the unanswered-focus-request field (task 06) is cleared - the full form of the spec's own R1 rule, complete only now.

In `crates/app/src/client.rs`: `Writer`'s own fixed `tab_target`/`pane_target`, set once at construction, become per-call targets - the reconciliation above can add or remove a pane's own writer target at any time, not only at startup.

## Design artifact

Not applicable - this task is mechanism, not appearance. The visible effect (a split or close made elsewhere showing up with no restart) is proven by capture, below.

**This pull request carries an image**: two stills, using task 09's own mid-scenario-mutation step - one pane, then a split made through that step, with the window showing two panes afterward and no app restart between the two stills.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A unit test asserts the unanswered-focus-request field is cleared on a reconciliation run for any reason, not only its own reply.
- The two stills described above are posted on the pull request.
- A functional/unit test asserts `Writer` sends to the right pane's own target after a reconciliation has added a pane that did not exist at construction time.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app` and `steg-sdk`), posted on the pull request.
