---
kind: task
step: 3
delivers: [R10]
depends: [01-a-failed-command-raises-a-notification]
size: 5
---
# Task: Clicking a notification brings steg to the front at that pane

## What to build

Step 3 of `intent/be-told-when-a-pane-needs-you/plan.md` (spec R10, R11, R12). Task 01 built `crates/app/src/notify.rs` (the tag: run and connection mark, pane, kind) and `notifier.rs`. It is a 5 because it changes how `window.rs` goes to a pane, including windows that are not yet attached and keys typed around the change; it is one path, so it is not split.

- `notifier.rs` registers `App::on_system_notification_response` in `run` (`application.rs`), before the first window.
- `notify.rs` reads the tag. For another run or connection, or a pane it no longer has, the app only activates and changes no window.
- Otherwise choose a window that shows the session, else the one used last, else open one with `window::open`; activate the app and the window; and run `AppWindow::go_to` with the pane's session, tab and pane, so the palette and find field close and typed keys are held for that pane (`show_session`, `Hold`). `go_to` takes a `palette::Row` today: change it to take the three ids.
- A window not yet attached keeps the three ids and applies them at the end of `apply_startup_result`, and drops them if startup fails.
- Which window: if `crates/app/src/windows.rs` (from `open-more-than-one-window`) is on `main`, ask it. If not, take the one window from `cx.windows()` and keep no list of your own.
- Only this handler moves anything. It sends `pane.focus` alone: nothing to a program and nothing that ends a status. If `see-what-a-program-is-doing` step 7 is on `main`, a click on a notification still sends no `pane.unset`.

Window tests go in a new `crates/app/src/window/attachment_tests/notify.rs`, declared in the inline `mod attachment_tests` of `window.rs`. Use `simulate_system_notification_response`.

Try it: fail a command in a session other than the one shown, go away, click the notification.

## Done when

- Window tests show that a response goes to the pane in the shown tab, in another tab and in another session, with the palette and the find field open, and after a window is opened for it.
- A window test shows that keys typed around the change reach that pane or nothing.
- A window test shows that the only call a click sends is `pane.focus`.
- A core test and a window test show that a tag from another mark, or for a closed pane, sends no call and changes no window.
- The pull request records that a person clicked a notification from another app and saw steg come forward at that pane.
- `just check` passes.
