---
kind: task
step: 1
delivers: [R2, R3, R5, R6, R7, R8, R9, R12, R14]
depends: [01-a-failed-command-raises-a-notification]
size: 3
---
# Task: The notifier lets an empty server stop, and connects again when a window reaches a server

## What to build

This is the second of two pieces of step 1 of `intent/be-told-when-a-pane-needs-you/plan.md`: the life of the notifier's connection (spec R8, R9 and concern C7). Task 01 built `crates/app/src/notify.rs` and `notifier.rs`.

- `notifier.rs` observes `cx.on_window_closed`. With no window open and no session known, at that moment or when the last `session.closed` arrives later, it removes its notifications (`App::dismiss_system_notification` for each tag it posted) and closes the connection, so that an empty on-demand server still stops (doc-8 R99): a server is not idle while any client is connected (`crates/server/src/idle.rs`). It connects again only when a window reaches a server, through the call `AppWindow::apply_startup_result` already makes.
- A new connection forgets everything, takes a new tag mark, and records its snapshot without posting.
- A session made after the close goes unheard until a window is opened. That is required by the spec; do not narrow R99.

Try it: close every window with an on-demand server and no session, and see the server stop.

## Done when

- A shell test shows that with no window and no session the connection is closed and its posted notifications are dismissed, both when the window closes last and when the last session ends last.
- A shell test shows that with a session and no window the connection stays open and a failure still posts.
- A shell test shows that a later window reaching a server opens the connection again, and that a snapshot holding a failed pane posts nothing.
- The pull request records that a person saw an empty on-demand server stop with the app still in the Dock.
- `just check` passes.
