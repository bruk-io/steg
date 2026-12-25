---
kind: task
step: 5
delivers: [R10, R11]
depends: [06-session-focus]
size: 2
---
# Task: session new --focus opens the new session in the window

## What to build

Step 5 of `intent/bring-work-in-front-of-the-person/plan.md` (R10, R11), on the path of task `06-session-focus`.

The plan says this should follow a pull request that changes only decision-4 row B1, so that only a new pane or tab takes focus by default (spec C4); the matching edit to doc-2 section 5 follows it. That pull request is not part of this task: check that it has merged before starting, and if it has not, tell the owner.

- `crates/server/src/runtime/show.rs` handles `session.new` when `focus` is present and true: choose the window first, as `session.focus` does, then call `start_and_dispatch` (`runtime/start.rs`), then queue `session.focus_requested` for the new session, so it follows `session.created`. A refusal makes nothing. If the window leaves between the choice and the send, the session is still made and its identifier returned.
- Without `focus`, and with `false`, `session.new` is unchanged. The CLI already sends a switch only when given (`crates/steg/src/cli/params.rs`).
- `crates/sdk/src/description/methods/session.rs`: the help for `session new --focus` says it shows the session in a window and is off unless given.
- The app's own `session.new` sends no `focus` and stays as it is.

To try: `steg session new --focus` from a pane.

## Done when

- The identifier comes back and the window receives `session.created` then the request (`crates/server/tests/show.rs`).
- With no `focus` and with `false`, no window receives a request.
- With no window and with two, the status is 3, and `session list` and the started programs are unchanged.
- `crates/steg/tests/cli_session_focus.rs` checks `--focus`, `--no-focus` and neither.
- The help for `session new --focus` says what it does and that it is off unless given.
- `just check` passes.
