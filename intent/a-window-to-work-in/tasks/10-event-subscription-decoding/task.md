---
kind: task
step: 9
delivers: [R1, R10]
size: 3
---
# Task: The app subscribes to event.watch and decodes tree events

## What to build

Plan step 9, split into groundwork (this task) and behaviour (task 11), the same split `the-cursor-animates-by-default`'s own plan used for its own wire change. This task only opens the subscription and decodes what arrives - nothing yet acts on it.

In `crates/app/src/startup.rs`'s attach sequence, add one more subscription alongside the existing control requests, before the connection is handed to `Client`/`Writer` (the same "queue the attach result first, register the attachment's queue second" ordering `decision-2`'s addendum states): `event.watch --for <the six names below> <the shown session>`, with no `--all`. Checked directly, not assumed, before writing this: `pane.created`/`pane.closed`/`tab.created`/`tab.closed` (`crates/server/src/runtime/start.rs:338-391`, `close.rs:329-374`, `moving.rs:73-78`) and `pane.focused`/`tab.focused` (`emit_focus_event`, `events.rs:97`) are each broadcast through `broadcast(state, &event, scope)` with that session's own id as `scope` - never the scope-free `broadcast_to_every_subscriber` path `setting.changed` alone uses - so a session-filtered subscription with no `--all` already receives every one of them for the shown session and none from any other. Re-confirm this against `main` as it stands when this task is built; if any of these call sites has changed its own scope argument, this task's own design is wrong in that one detail and must be corrected, not assumed.

In `crates/app/src/client.rs`'s `drain`: today's fatal "protocol-level surprise" arm groups `Incoming::Event` with `Hello`/`Request`/`UnknownStream`/`Malformed` and returns `false`. Give `Incoming::Event` its own arm: decode it as a `steg_sdk::TreeEvent` and send a new `ClientEvent::Tree(TreeEvent)` to the foreground - do not act on it here. Any event name this build does not recognise, and every `Incoming::UnknownEvent`, is ignored (a `continue`), never fatal.

Nothing in `window.rs` reads `ClientEvent::Tree` yet in this task - that is task 11.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The six broadcast-scope citations above were re-checked against `main` as it stands when this task is built, and the outcome is reported on this task's own pull request.
- A functional test (server crate) asserts a connection subscribed with `event.watch --for <one of the six> <session>`, no `--all`, receives that event when it is broadcast for that session and not when broadcast for a different one.
- A unit test asserts an `Incoming::Event` carrying a valid `TreeEvent` reaches `ClientEvent::Tree`, not the fatal-disconnect path; a second asserts an unrecognised event name is ignored, not fatal. Negative control: revert `Incoming::Event` to the old fatal arm and confirm both tests fail.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app` and `steg-server`), posted on the pull request.
