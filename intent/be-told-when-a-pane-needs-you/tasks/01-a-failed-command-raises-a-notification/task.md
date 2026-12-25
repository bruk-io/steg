---
kind: task
step: 1
delivers: [R2, R3, R5, R6, R7, R8, R9, R12, R14]
size: 5
---
# Task: A command that fails while steg is in the background raises a macOS notification, tried on a real Mac

## What to build

This is the first of two pieces of step 1 of `intent/be-told-when-a-pane-needs-you/plan.md`: the whole path from a failed pane to a posted macOS notification, and the real-Mac trial that the spec's concern C3 asks for. The second piece (task 02) closes and reopens the connection around the last window and session. It is a 5 because it adds a second server connection with its own thread, a new pure module, and depends on how macOS treats an unsigned bundle, which no test reaches. Read the spec's R2, R3, R5 to R9, R12 and R14, and its Design.

- `crates/app/src/notify.rs` (new, declared in `lib.rs`): the decisions, with no socket, window or clock. It takes the watch's first snapshot, then each `TreeEvent`, and whether steg is active, and returns what to ask the server, post or remove. It records the pane, tab and session tree from the snapshot and from `session.created`, `session.closed`, `tab.created`, `tab.closed`, `pane.created`, `pane.closed` and `tab.layout_changed` (whose leaves say where a moved pane is). A pane's state is `shown.state` where the record or event has `shown`, else `status`. `shown` comes from `see-what-a-program-is-doing` step 4; if it is not on `main`, use `status` only. A pane fails when its state changes to failed: from `pane.status_changed`, or from `pane.exited` with a non-zero code (the server sends no status event for that, see `caption.rs`). The same state again raises nothing. The snapshot only records. Every `match` on `TreeEvent`, on `Status` and, if it exists, on the state of `Shown` names each variant.
- `crates/app/src/notifier.rs` (new): the shell, one GPUI global for the app. Its thread connects with `autostart: false`, says hello as `ClientKind::Cli`, calls `event.watch` with `all`, then hands the socket to `Client` and `Writer` (`client.rs`), as `apply_startup_result` does. It never attaches, declares a size or starts a server. Make `call`, `block_until` and `resolve_binary` in `startup.rs` `pub(crate)` rather than copy them.
- To raise: call `session.show` and `pane.show` (target `{session}:{tab}.{pane}`), then ask `notify.rs` again before posting; post nothing if steg is now active or the pane is gone. Title "Failed"; body `sessions::name(..)`, a comma, and the pane record's `name`, both through `caption::on_one_line`; `actions` empty; no sound. The tag is a mark of this run and this connection, the pane and the kind. Post with `App::show_system_notification`. A pane closed before the names come back raises nothing, which covers a login shell that exits non-zero and closes its pane (`Pane::closes_on_exit`).
- Whether steg is active is `NSApplication::isActive` (`objc2-app-kit`), behind a function the tests replace. Do not use `cx.active_window()`: it is empty with no window.
- `application.rs` makes the global in `run`. `AppWindow::apply_startup_result` (`window.rs`) tells it, if there is one, that a server has been reached; it then connects unless it is connected. `capture_scenario` and the window tests set no global and are unchanged.

Tests: core tests in `notify.rs` over made-up events; shell tests in `notifier.rs` over a socket pair and GPUI's test platform (`set_app_identity`, `shown_system_notifications`).

The trial, before the pull request is offered: `just build-app`, open `~/Applications/steg.app` on a real Mac where steg has never asked to notify, run `sleep 5; false` and go to another app. Write on the pull request whether macOS asked, whether permission could be given to the unsigned bundle, and whether the first notification arrived. If it needs signing, or asking while steg is in front, or the first notification is lost, stop and tell the owner: nothing further is built until that is decided.

## Done when

- A core test shows that a status of failed with no `shown`, a `shown.state` of failed with `status` null (where `Shown` exists), and `pane.exited` with code 1 each give one post, and code 0 none.
- A core test shows that the same state twice gives one post, and that a snapshot holding failed panes gives none.
- A core test shows that nothing is posted while active or on becoming inactive, and none for `pane.bell` (where it exists), `pane.closed`, or any non-failed status.
- A shell test shows the title is "Failed" and the body exactly `session name, pane name`, with the pane's title, directory and command absent, a newline in a name flattened and `actions` empty.
- A shell test shows that steg becoming active between the name request and its reply posts nothing.
- A shell test shows that with no window and a session a failure posts once, with two windows once, with no server nothing is connected or started, and with no app identity events flow and nothing fails.
- A core test shows `notify.rs` can ask for no call but `session.show` and `pane.show`.
- The pull request records the trial's three answers, what a person saw for `sleep 5; false` and `steg pane run -- false`, no sound or Dock badge, and that steg works and does not ask again when permission is declined or the build runs outside a bundle.
- `just check` passes.
