---
kind: plan
---
# Plan: macOS tells a person that a pane needs them while they are in another app

## Files that change

- crates/app/src/notify.rs (new)
- crates/app/src/notifier.rs (new)
- crates/app/src/lib.rs
- crates/app/src/application.rs
- crates/app/src/window.rs
- crates/app/src/window/attachment_tests/notify.rs (new)
- crates/app/src/startup.rs
- crates/app/src/actions.rs
- crates/app/src/palette.rs
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/notify.rs (new)
- crates/sdk/src/setting.rs
- crates/server/tests/dispatch/setting.rs
- docs/spec/doc-11 - Spec-program-status.md
- docs/spec/doc-1 - Spec-steg-the-overview.md

## Order of work

**What lands first.** The whole plan is M2 work (spec, Q1 and Design "Order"): nothing here starts while M1 is being built. Steps 1 to 4 need no code from `see-what-a-program-is-doing`. Step 5 needs what a pane shows on `main` (that plan's step 4, pull request 483): the field `shown`, on `pane.status_changed` and on the pane records of `event.watch`'s first reply. Waiting is `shown.state`. `Status` keeps its three values, and `status` is null while a pane waits and for a failure a program reports. No decision record changes.

**What is shared, and who owns it.**
- Waiting, the bell and what a pane shows belong to `see-what-a-program-is-doing`; `pane.bell` to `hear-that-a-program-rang`. This reads them and adds no event, method or wire field.
- Which window shows which session, and which is in front, belong to `open-more-than-one-window` (its `crates/app/src/windows.rs`). If that is on `main` when Step 3 starts, the click asks it. If not, Step 3 takes the one window from `cx.windows()` and keeps no list of its own, and that intent moves the choice to `windows.rs`.
- `cursor-animation` belongs to task `the-cursor-animates-by-default/06-the-cursor-animation-setting-end-to-end`; this adds nothing for it. The palette has no general two-choice step for a setting today (only `Step::Theme`). Step 4, `type-as-in-any-mac-terminal` and `put-the-bar-on-the-side` each need one: whichever is built first makes one step that takes the setting, and the others add rows.
- `keep-settings-in-a-python-config` reads the registry, so the two new entries need nothing from it.

### Step 1: A failed command raises a notification
- delivers: R2, R3, R5, R6, R7, R8, R9, R12, R14

`crates/app/src/notify.rs` (new) holds the decisions, with no socket, window or clock of its own: it takes the watch's first snapshot, then each `TreeEvent`, and whether steg is active, and returns what to ask the server, post or remove. It records the pane, tab and session tree from the snapshot and from `session.created`, `session.closed`, `tab.created`, `tab.closed`, `pane.created`, `pane.closed` and `tab.layout_changed` (whose leaves say where a moved pane is). A pane's state is `shown.state` where the record or event has `shown`, and `status` where it has none (an older server, or before that field is built). A pane fails when its state changes to failed, a failure without an exit code included: from `pane.status_changed`, or from `pane.exited` with a non-zero code, which the server sends with no status event (`crates/app/src/caption.rs`). The same state again raises nothing. The snapshot only records. Every `match` on `TreeEvent`, on `Status` and, once it exists, on the state of `Shown` names each variant, so a new one does not compile until it is decided.

`crates/app/src/notifier.rs` (new) is the shell, one GPUI global for the app. Its thread connects with `autostart: false`, says hello as `ClientKind::Cli`, calls `event.watch` with `all` and then hands the socket to `Client` and `Writer` (`crates/app/src/client.rs`), as `apply_startup_result` does. It never attaches, declares a size or starts a server. Make the handshake helpers of `startup.rs` (`call`, `block_until`, `resolve_binary`) `pub(crate)` rather than copy them.

To raise: call `session.show` and `pane.show` (target `{session}:{tab}.{pane}`), then ask `notify.rs` again before posting. It posts nothing if steg is now active or the pane is gone. The title is "Failed", the body `sessions::name(..)`, a comma, and `PaneRecord::name`, both through `caption::on_one_line`; `actions` is empty, so nothing else is in it and there is no sound. The tag is a mark of this run and this connection, the pane and the kind. Post with `App::show_system_notification`. A pane closed before the names come back raises nothing: this covers a login shell that exits non-zero, which closes its pane (`Pane::closes_on_exit`), and R6 says a closing raises none.

Whether steg is active is `NSApplication::isActive` (`objc2-app-kit`, already a dependency), behind a function the tests replace; `cx.active_window()` is not used, as it is empty with no window. `application.rs` makes the global in `run`, and `AppWindow::apply_startup_result` (`window.rs`) tells it, if there is one, that a server has been reached; it then connects unless it is connected. `capture_scenario` and the window tests set no global, so they are unchanged.

`notifier.rs` also observes `cx.on_window_closed`. With no window open and no session known, at that moment or when the last `session.closed` arrives later, it removes its notifications and closes the connection (concern 7: this is the behaviour required meanwhile), so that an empty on-demand server still stops (doc-8 R99): the server is not idle while any client is connected (`crates/server/src/idle.rs`). It connects again only when a window reaches a server.

A person can try it: `just build-app`, open `~/Applications/steg.app`, run `sleep 5; false`, go to another app. **This step is also the trial that concern 3 asks for.** Try it on a real Mac where steg has never asked to notify, and write on the pull request whether macOS asked, whether permission could be given to the unsigned bundle, and whether the first notification arrived. If it needs signing, or asking while steg is in front, or the first is lost, stop: that goes to the owner before Step 2.

### Step 2: A busy pane and a lost server
- delivers: R4, R11

In `notify.rs`: the time comes in as a parameter. A second entry into the same state by the same pane within 30 seconds of the last post is held, and the answer carries when to look again. At that time it is raised only if the pane is still in that state and steg is in the background. Becoming active drops everything held, so leaving again raises nothing (R5). In `notifier.rs`: one timer on `cx.background_executor()`; `NSApplicationDidBecomeActiveNotification` is heard the way `accessibility.rs` hears Reduce Motion.

On `ClientEvent::Disconnected` it removes its notifications, forgets everything and takes a new mark. `cx.on_app_quit` removes them too.

A person can try it: close the window, have `steg pane run` fail something from another terminal, then repeat within 30 seconds.

### Step 3: A click goes to the pane
- delivers: R10

`notifier.rs` registers `App::on_system_notification_response` in `run`, before the first window. `notify.rs` reads the tag: for another run or connection, or a pane it no longer has, the app only activates and changes no window (R11). Otherwise choose a window that shows the session, else the last used, else open one with `window::open`; activate the app and the window; and run `AppWindow::go_to` with the pane's session, tab and pane, so the palette and find field close and typed keys are held for that pane (`show_session`, `Hold`). `go_to` takes a `palette::Row`; change it to take the three ids. A window not yet attached keeps the three and applies them at the end of `apply_startup_result`, and drops them if startup fails. Only this handler moves anything. It sends `pane.focus` alone: nothing to a program and nothing that ends a status (R12; a key or click the person then makes ends it by R83 as before).

A person can try it: fail a command in a session other than the one shown, go away, click the notification.

### Step 4: Each kind can be turned off
- delivers: R13

`crates/sdk/src/setting.rs` gains `notify-waiting` and `notify-failed`, `Choice(["on", "off"])`, default `on`. Server dispatch, the kernel and the CLI already work from the registry. `notifier.rs` reads both with `setting.show` when it connects and follows `setting.changed`; `notify.rs` checks the setting both when a state is entered and before posting, and turning one off drops what is held of that kind. `actions.rs` and `palette.rs` gain "Settings: Notify when waiting…" and "Settings: Notify when failed…", each with its value on the right and the two-choice step described above; `startup.rs` seeds the window's two values as it does `appearance`, and `window.rs` follows the event. A server older than this does not know the names: the notifier takes `on`. Until Step 5, `notify-waiting` changes nothing, so Step 4 and Step 5 are released together.

A person can try it: turn failed off in the palette, or `steg setting set notify-failed off`, and fail a command.

### Step 5: A pane that starts waiting raises a notification
- delivers: R1

Needs `see-what-a-program-is-doing`'s waiting status (see above). `notify.rs` reads `shown.state` (see Step 1) and adds waiting as the second kind, under its own setting and its own 30 seconds, with the title "Waiting for you"; finished, running and bell map to neither kind, and `pane.bell` raises nothing (R6). A waiting report that is replaced by another raises nothing (R3). A failure a program reports, with `status` null and `shown.state` failed, raises the failed kind of Step 1 (R2). No report's `title`, `msg` or `app` is asked for.

A person can try it: in a pane, run something that sends a waiting report after a pause, in the form that intent's tests use, and go away; or, once Claude Code reports to steg, wait for it to ask for permission.

### Step 6: The documents list R51 in the second release
- delivers: R15

In `docs/spec/doc-11 - Spec-program-status.md` R51's label becomes M2, its words unchanged. In `docs/spec/doc-1 - Spec-steg-the-overview.md`'s release table R51 moves from the M3 row to the M2 row.

## Risks

- **Riskiest: Step 1 on a real Mac (concern 3).** `just build-app` signs nothing, and GPUI asks for permission at the first post, when the person is away. No test reaches this.
- A second connection for one app shows in `steg client list` as a `cli` client, and `server show` counts it. `bring-work-in-front-of-the-person` must not read it as a window (concern 6). It also keeps an on-demand server up while a session exists, which the session already did.
- A session made after the connection is closed goes unheard (concern 7). Required meanwhile; no narrowing of doc-8 R99 is built.
- Names can be read on a locked screen (concern 1): only the two names go in. Any output can claim a status (concern 2): one pane is limited to R4, many are not, and nothing limits across panes here. No command raises a notification (concern 5).
- A click lands on a pane that may be made to look like something else (concern 2). Keys held around the change go to that pane, so a Return typed into an ended command pane runs it again, as it does after going there by the palette.
- A pane showing failed under a waiting report, when see-what's R3 shows failed again, counts as failing again (the spec's definition of "fails"), limited by R4.
- macOS removes notifications asynchronously, so a quit may leave them. A later click then only brings steg forward (R11).
- The release move (concern 4) is accepted with the spec; Step 6 is the only change to accepted documents.
- `window.rs` is large and shared with most app work: build one step at a time, on a fresh `main`.

## Proof

Run with `just test`, then `just check`. "Core test" is a test in `crates/app/src/notify.rs` over made-up events and times; "shell test" is one in `crates/app/src/notifier.rs` over a socket pair and GPUI's test platform (`set_app_identity`, `shown_system_notifications`, `dismissed_system_notifications`, `simulate_system_notification_response`). "By a person" is on the `just build-app` bundle, written on the pull request.

- R1: core test, `shown.state` going from running to waiting and from none to waiting each gives one post, for a pane in a session no window shows; by a person, Step 5.
- R2: core test, a status of failed with no `shown`, a `shown.state` of failed with `status` null and no exit code, and a `pane.exited` with code 1 each give one post, code 0 none; shell test for the post; by a person, `sleep 5; false` and `steg pane run -- false`.
- R3: core test, the same state twice gives one post; finished or running and then failed or waiting again (31 seconds later) gives a second.
- R4: core tests with the time passed in: held inside 30 seconds, raised at 30 if still in the state, not if it left or steg was active meanwhile; the two kinds do not hold each other back; shell test, the second post has the first's tag.
- R5: core test, nothing while active, nothing on becoming inactive, nothing held survives becoming active; a shell test where steg becomes active between the name request and its reply posts nothing.
- R6: core test over every `Status` variant, every state of `Shown` once it exists, and `pane.bell`, `pane.closed` and `pane.exited` with 0: no post; a shell test that `actions` is empty; by a person, no sound and no Dock badge.
- R7: shell test, the posted title and body are exactly "Failed" or "Waiting for you" and `name, pane`, for a pane whose title, directory and command are distinct words, none of which appear; a newline in a name is flattened.
- R8: shell tests: with no window and a session, a failure posts once; with two windows, once; with no window and no session, the connection is closed, and a later window's arrival opens it again. By a person, a Dock-only app notifies, and an on-demand server left empty stops.
- R9: core test, a snapshot holding failed and waiting panes posts nothing, again after a reconnect; shell test, no server means no connection and no server started.
- R10: window tests in `crates/app/src/window/attachment_tests/notify.rs`: a response goes to the pane in the shown tab, in another tab and in another session, with the palette and find open, and after a window is opened for it; keys typed meanwhile reach that pane or nothing. By a person, the click from another app.
- R11: core test for a tag from another mark and for a closed pane; window test, nothing is called; shell test, disconnect and quit dismiss every posted tag.
- R12: window test, the only call a click sends is `pane.focus`; core test, `notify.rs` can return no call but `session.show`, `pane.show` and `setting.show`.
- R13: `crates/server/tests/dispatch/setting.rs` for list, show, set and unset of both; palette tests in `attachment_tests/palette/notify.rs` for the rows, values and step; core tests that `off` posts nothing and drops what is held; `steg setting list` shows both.
- R14: shell test with no app identity: events flow and nothing fails; by a person, decline permission, and run a build outside a bundle: steg works and asks nothing again.
- R15: read the two documents in the diff.
