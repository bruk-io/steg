---
kind: task
step: 6
delivers: [R15]
depends: [01-send-what-was-typed-on-close-and-quit]
size: 5
---
# Task: The server can tell a redraw from a resize

## What to build

Step 6 of `intent/open-more-than-one-window/plan.md`, delivering R15 of its spec: a size declaration can say it only follows a change. The app does not send the flag yet; task `07-app-says-which-sizes-are-the-persons` does. It depends on task 01 for `two_windows.rs` and the test server.

It is a 5 because it changes who sets every terminal's size, for one window too, across the sdk, the server and the kernel. It is the riskiest step of the plan. It is not split: the flag means nothing without the kernel rules, and the plan has the documents change in the same pull request.

**First, before any other change (the spec's C7).** On a scratch commit, write two checks in `crates/app/src/window/attachment_tests/two_windows.rs` and run them on the code as it is. Open two windows of different sizes on one session, split from one and read each program's size; then drag a divider in the larger with the smaller open. Record both wrong sizes on the pull request. The checks fail until task 07, so they are not merged here; task 07 commits them passing. If the wrong results do not appear, stop: the spec is amended first, and the flag is not added.

- `crates/sdk/src/description/methods/tab.rs` and `pane.rs`: `tab.declare-size` and `pane.declare-size` gain the optional boolean `follow`, default off, and their `details` say it.
- `crates/sdk/src/wire/connection.rs` gains `declare_size_following` and `declare_pane_size_following`, so existing callers do not change.
- `crates/server/src/connection.rs` reads the flag and `crates/server/src/runtime/input.rs` calls the matching kernel method.
- `crates/kernel/src/tree.rs` and `client.rs`:
  - `follow_size` and `follow_pane_size` record the declaration, and record activity only when no other viewer of the session has any. A tab's size changes only for the latest client.
  - One function handles "the latest may have changed", for a declaration, input and a departure: it sets each viewed tab's size from the latest client's declaration and returns the change even when the tab's size is the same, so that its pane sizes are applied. `note_input` stops returning early.
  - A client that no longer views anything in a session loses its activity there, so coming back does not take the size.
  - When the latest leaves and no remaining viewer has activity, the viewer that declared most recently becomes latest.
- `docs/spec/doc-2 - Spec-CLI.md` (the two `declare-size` rows) and `docs/spec/doc-14 - Spec-wire-protocol.md` (the sentence on declaring sizes) gain the flag and what counts as activity.
- `crates/server/tests/declare_follow.rs` (new): the latest client disconnects, and separately detaches, and the remaining viewer's size applies at once.

## Done when

- The pull request records both wrong sizes, seen on the code before the change.
- `tab.declare-size` and `pane.declare-size` accept `follow`, off by default, and `steg api show` says so.
- A following declaration changes a tab's size only for the latest client, and records activity only when no other viewer of the session has any.
- When the latest client leaves or detaches, a remaining viewer's size applies at once with nothing typed or resized.
- The kernel follow tests and `declare_follow.rs` exist.
- The existing tests of `Tree` and `crates/server/tests/pane_declare_size.rs` keep their expectations.
- doc-2 and doc-14 describe the flag and what counts as activity.
- `just check` passes.
