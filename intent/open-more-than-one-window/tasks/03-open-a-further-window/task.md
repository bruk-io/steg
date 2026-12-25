---
kind: task
step: 3
delivers: [R1, R2, R3, R4]
depends: [01-send-what-was-typed-on-close-and-quit]
size: 5
---
# Task: A person opens a further window

## What to build

Step 3 of `intent/open-more-than-one-window/plan.md`, delivering R1-R4 of its spec: a "New window" menu item and Shift-Cmd-N open a further window. The palette row and the held key, also part of R1, are built by task `04-palette-held-key-and-per-window-state`. It depends on task 01 for `test_server.rs`, `two_windows.rs` and the `AppWindow` constructor that takes `ConnectOptions`.

It is a 5 because startups on several threads must claim sessions in order, and a further window must make nothing on the server. It is not split: a window that opens without the choice and the claim would show the wrong session or make one.

**What the app knows.** `crates/app/src/windows.rs` (new, declared in `lib.rs`) is a GPUI global over an `Arc<Mutex<..>>` the startup threads share. For each window it holds the session shown or about to be shown, and the order in which windows were last active (`cx.observe_window_activation`; a window stays in front while another app is). Its pure functions are:

- `choose(sessions, shown, from)` for R2: the first session, in the server's order, that no window shows; when every session is shown, the session of the window it was opened from, or the first session when that window shows none.
- `place(open, default, screen)` for R4, which steps down and right from the front window until no open window has the same origin.

The window reports its session in one place, after each update that can change it (`wanted_session` in `window.rs`, or none when it has ended), and leaves the list when released.

**Opening.** `crates/app/src/startup.rs` is told an `Opening`: `Remembered` (today's path, the only one that may call `session.new` or `tab.new`) or `Further { from }`. For `Further` it reads `session.list`, chooses and claims under the one lock, and never makes a session or a tab: `resolve_tab` takes that as an argument, so a session whose panes have all ended is attached as it is. Claims are taken in the order the windows were opened: a later startup waits for the earlier ones to claim or fail, so a first window still connecting counts. With no session on the server the window attaches nothing and shows the empty state: `crates/app/src/empty.rs` and the window's `ended_name` gain the case of a window that never had a session, reading "No sessions yet" (`a-window-to-work-in.R33`). It keeps reading that until the person makes or picks a session. `AppWindow::new` keeps its signature, which the examples use, and means `Remembered`.

**The action.** `crates/app/src/application.rs`: `actions!` gains `NewWindow`, handled globally like `Quit`, bound to `cmd-shift-n`, with the menu item "New window". With no window open it opens `Remembered`, as a Dock click does; otherwise `Further` from the front window. `window::open` takes the `Opening` and the bounds from `place`. Cmd-N still makes a session, and no program is sent either key. No key closes a window.

Until task 04 a held key opens a window for each repeat and the palette does not list the action; the pull request says so. Until the plan's step 7, two windows of different sizes on one session can give its programs the wrong size; the pull request says that too.

**Copying.** If a program's `pane.copied` is already written to the clipboard when this is built, this task also makes the front-window check of task `08-only-the-front-window-writes-the-clipboard`, as its task describes it, so no build lets a window behind copy.

To try it by hand: Shift-Cmd-N, then put the windows on two displays.

## Done when

- The menu lists "New window" with Shift-Cmd-N, and the key and the item open a window with a window open and with none, shown by tests with no window server.
- Neither the new key nor Cmd-N's existing behaviour sends anything to a program.
- Unit tests of `choose` cover each case of R2.
- Two windows opened one straight after the other choose two sessions.
- A window opened on a server with no session shows "No sessions yet" and makes none.
- The whole tree (`event.watch` snapshot) is equal before and after opening a further window, with a running session and with one whose panes have all ended.
- Unit tests of `place` show no new window at the origin of an open one.
- If the app wrote a program's copy to the clipboard before this task, a window behind no longer does.
- The pull request states the two limits above.
- `just check` passes.
