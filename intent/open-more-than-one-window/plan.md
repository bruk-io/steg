---
kind: plan
---
# Plan: A person can have more than one window open

## Files that change

- Cargo.lock
- boundaries.toml
- crates/app/Cargo.toml
- crates/app/src/lib.rs
- crates/app/src/application.rs
- crates/app/src/window.rs
- crates/app/src/windows.rs (new)
- crates/app/src/drain.rs (new)
- crates/app/src/client.rs
- crates/app/src/startup.rs
- crates/app/src/test_server.rs (new)
- crates/app/src/smallest_window.rs
- crates/app/src/traffic_lights.rs
- crates/app/src/actions.rs
- crates/app/src/palette.rs
- crates/app/src/empty.rs
- crates/app/src/size.rs
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/two_windows.rs (new)
- crates/app/scenarios/palette-actions.toml
- crates/app/scenarios/palette-actions-listed.toml
- crates/app/scenarios/palette-help.toml
- crates/app/scenarios/session-colour.toml
- crates/app/scenarios/session-colour-dark.toml
- crates/app/scenarios/session-end.toml
- crates/app/scenarios/session-wash.toml
- crates/app/scenarios/session-wash-dark.toml
- crates/kernel/src/client.rs
- crates/kernel/src/tree.rs
- crates/sdk/src/description/methods/tab.rs
- crates/sdk/src/description/methods/pane.rs
- crates/sdk/src/wire/connection.rs
- crates/server/src/connection.rs
- crates/server/src/runtime/input.rs
- crates/server/tests/declare_follow.rs (new)
- docs/spec/doc-2 - Spec-CLI.md
- docs/spec/doc-14 - Spec-wire-protocol.md

## Order of work

**What must land first.** Steps 1 to 7 wait for no other intent. No decision record changes: decision-5 and decision-6 stand, since a declaration that only follows a change is neither input nor a resize.

- Step 8 waits for `a-program-copies-to-clipboard` plan step 3 (the window writes a copy) and `bring-work-in-front-of-the-person` plan step 6 (a session a command put there cannot copy).
- Step 9 waits for `bring-work-in-front-of-the-person` plan step 1 (`last_active`).
- Step 10 waits for `restore-layout-after-restart` plan step 8 alone, which owns `last_session.rs` and the lasting key its record holds (that intent's R17).

**Who owns what.** This plan owns `crates/app/src/windows.rs`: which session each window shows and which window is in front. `bring-work-in-front-of-the-person` owns `last_active` and "may this session copy"; steps 8 and 9 change its two functions and add no second one. `restore-layout-after-restart` owns what the remembered record holds. `bind-your-own-keys` owns the list of actions: if `crates/sdk/src/action.rs` is on `main` when step 4 is built, `window.new` goes there and is bound where the quit keys are bound. If `be-told-when-a-pane-needs-you` step 3 is on `main` by then, its choice of window moves into `windows.rs`. `work-in-sessions-on-another-mac` later keys the sessions in `windows.rs` by host and replaces R16.

Bruk can try step 1 with one window, and two windows from step 3. From step 3 until step 7, two windows of different sizes on one session can still give its programs the wrong size. Each pull request in between says so.

### Step 1: Closing and quitting send what was already typed
- delivers: R10

`crates/app/src/client.rs`: `Writer` gains a way to finish as well as to stop. It queues anything gathered, drops the sender, and lets `write_loop` write what is left and then `shutdown(Write)` the socket only. `write_loop` writes in pieces and counts them, so a waiter can tell a slow server from a stopped one. `Client` reports when its reader reaches end of file.

`crates/app/src/drain.rs` (new) takes a `Client` and a `Writer` and, on a thread of its own, waits for the writer to finish and the server to close, then stops both. The reader must go on reading meanwhile: stopping it first shuts the shared socket, and a server whose write fails may discard what it has not read. When nothing has been written or read for 2 seconds it stops both anyway, and that input is lost without a word (C2). It keeps the drains still running in a list.

`crates/app/src/window.rs`: `teardown` hands the pair to `drain` in place of `end_attachment`, returns at once, and also runs when the window entity is released. Held text (`Hold`) is dropped as now. `crates/app/src/application.rs`: an `on_app_quit` observer drains every open window at once and blocks there for all drains, under the same 2 second rule. It blocks inside the callback, not in the future it returns, which GPUI gives only 200 ms (`SHUTDOWN_TIMEOUT`).

**Tests.** `AppWindow` gains a `pub(crate)` constructor that takes `ConnectOptions`, and `RealServer` moves from the tests in `startup.rs` to `crates/app/src/test_server.rs` (new). `window/attachment_tests/two_windows.rs` (new) starts here with one window on a real server: paste more than the socket holds, close at once and compare what the program read, and the same with a quit. `drain.rs` has its test against a peer that reads nothing.

A person can try it: paste a few thousand lines into `cat > file`, press Cmd-Q at once, reopen and count the lines.

### Step 2: Each window acts on its own macOS window

Groundwork for R8 in step 4. `smallest_window::our_window` and `traffic_lights::measured_position` take the first macOS window with a close button. Both take the GPUI `Window` instead, which `window.rs` passes as its own, and reach its `NSWindow` through `raw_window_handle::HasWindowHandle` (the `NSView`, then its window). Add `raw-window-handle` 0.6, already in `Cargo.lock` through gpui, to `crates/app/Cargo.toml` and to `[steg-app]` in `boundaries.toml` with the reason. `Limit` keeps what reads the screen and what tells macOS as functions of the window, so tests can record which window each was called with: GPUI's test window has no handle. No behaviour changes with one window.

### Step 3: A person opens a further window
- delivers: R1, R2, R3, R4

**What the app knows.** `crates/app/src/windows.rs` (new, declared in `lib.rs`) is a GPUI global over an `Arc<Mutex<..>>` the startup threads share. For each window it holds the session shown or about to be shown, and the order in which windows were last active (`cx.observe_window_activation`; a window stays in front while another app is). Its pure functions are `choose(sessions, shown, from)` for R2 and `place(open, default, screen)` for R4, which steps down and right from the front window until no open window has the same origin. The window reports its session in one place, after each update that can change it (`wanted_session`, or none when it has ended), and leaves the list when released.

**Opening.** `startup.rs` is told an `Opening`: `Remembered` (today's path, the only one that may call `session.new` or `tab.new`) or `Further { from }`. For `Further` it reads `session.list`, chooses and claims under the one lock, and never makes a session or a tab: `resolve_tab` takes that as an argument, so a session whose panes have all ended is attached as it is. Claims are taken in the order the windows were opened: a later startup waits for the earlier ones to claim or fail, so a first window still connecting counts. With no session on the server the window attaches nothing and shows the empty state: `empty.rs` and the window's `ended_name` gain the case of a window that never had a session, with R33's "No sessions yet". `AppWindow::new` keeps its signature, which the examples use, and means `Remembered`.

**The action.** `application.rs`: `actions!` gains `NewWindow`, handled globally like `Quit`, bound to `cmd-shift-n`, with the menu item "New window". With no window open it opens `Remembered`, as a Dock click does; otherwise `Further` from the front window. `window::open` takes the `Opening` and the bounds from `place`. Until step 4 a held key opens a window for each repeat and the palette does not list the action; the pull request says so.

**Copying.** If `pane.copied` is already written to the clipboard when this step is built, this step also makes step 8's front-window check, so no build lets a window behind copy.

Two real windows are tested on one server in `two_windows.rs`. Try it: Shift-Cmd-N, then put the windows on two displays.

### Step 4: The palette lists it, a held key opens one, and each window has its own state
- delivers: R1, R8

**The held key.** The handler ignores a repeat, asked of `NSApplication::currentEvent` (`isARepeat`, feature `NSEvent` of `objc2-app-kit` in `Cargo.toml`), behind a function the tests replace.

**The palette.** `actions.rs` gains `Action::NewWindow`, "Window: New", with the key so the palette shows it; `window.rs` `run` dispatches the app action, deferred. `palette.rs` and its tests follow. Update every count of the `>` list, and of any narrowed list the new title matches, in `palette-actions.toml`, `palette-actions-listed.toml`, `palette-help.toml`, `session-colour.toml`, `session-colour-dark.toml`, `session-end.toml`, `session-wash.toml` and `session-wash-dark.toml`.

**Per window (R8).** The palette, find field, question, selection, scroll and drag already live in each `AppWindow`, and step 2 gave the window's size and lights their own window. This step proves it in `two_windows.rs` and fixes what the tests find.

### Step 5: Two windows keep to themselves, and share what they should
- delivers: R5, R6, R7, R9

Most of this follows from each window being its own client. This step proves it in `two_windows.rs` and fixes what the tests find.

R7 needs a change in `window.rs`. A key goes to `current_pane_for_display`, which changes as soon as another window's focus is read, before this window has drawn it. Record the pane marked at each draw. Where the current pane changes other than by this window's own click or key, keys, committed text and paste go to the recorded pane until the next draw, and to nothing if it is gone. This window's own focus requests move the record at once, as now.

### Step 6: The server can tell a redraw from a resize
- delivers: R15

First, before any other change (C7): on a scratch commit, write two checks in `two_windows.rs` and run them on the code as it is. Open two windows of different sizes on one session, split from one and read each program's size; then drag a divider in the larger with the smaller open. Record both wrong sizes on the pull request. The checks fail until step 7, so they are not merged here; step 7 commits them passing. If the wrong results do not appear, stop and amend the spec; do not add the flag. This step's merged proof is the kernel follow tests and `declare_follow.rs`.

`crates/sdk`: `tab.declare-size` and `pane.declare-size` gain the optional boolean `follow`, default off, and their `details` say it. `wire/connection.rs` gains `declare_size_following` and `declare_pane_size_following`, so existing callers do not change. `crates/server/src/connection.rs` reads the flag and `runtime/input.rs` calls the matching kernel method.

`crates/kernel/src/tree.rs` and `client.rs`:

- `follow_size` and `follow_pane_size` record the declaration, and record activity only when no other viewer of the session has any. A tab's size changes only for the latest client.
- One function handles "the latest may have changed", for a declaration, input and a departure: it sets each viewed tab's size from the latest client's declaration and returns the change even when the tab's size is the same, so that its pane sizes are applied. `note_input` stops returning early.
- A client that no longer views anything in a session loses its activity there, so coming back does not take the size.
- When the latest leaves and no remaining viewer has activity, the viewer that declared most recently becomes latest.

In the same pull request, the two `declare-size` rows of doc-2 and the sentence on declaring sizes in doc-14 gain the flag and what counts as activity.

### Step 7: The app says which sizes are the person's
- delivers: R11, R13, R14

`startup.rs` asks `api.show` for `tab.declare-size` and notes whether it lists `follow`. A server without the flag refuses an unknown parameter, so the app sends none to it and sizes its panes as today.

`client.rs`: the two declare commands carry `follow`. `window.rs`: `declare_sizes_for_layout` follows by default, at attach, on a tree event, a tab switch and any later redraw (font, bar, fill), and is the person's in two places only:

- `on_resize`, when the viewport's size differs from the last one seen. It then sends every pane's and the tab's size, changed or not, so that a resize of less than a cell still takes the size. A move sends nothing new. The app itself never resizes its window today; code that later grows one must record the size it asked for, so that change follows (R13).
- A divider drag, in `drive_drag`: before the first `pane.resize` of a drag it declares all its sizes as the person's, on the same connection and so ahead of the request, and only then works out `by` from the tab size it declared. A click on a border that moves nothing declares nothing.

`size.rs` gains the "send regardless" case. Keys, paste, clicks and wheel turns reported to a program already count, through `note_input`.

Commit step 6's two checks, now passing, and add one for each change R13 lists. Try it: two windows of different sizes on one session, type in one and then the other.

### Step 8: Only the window in front writes the clipboard
- delivers: R16

In the one method of `window.rs` that writes a program's copy, and in bring-work's "may this session copy": write only when `windows.rs` says this window is in front, the pane belongs to the session this window shows, and the session is not marked as put there by a command. Otherwise drop the text; do not keep it. Every window receives the copy for its own sessions, so this check is all that is needed (C1).

### Step 9: A redraw does not count as activity
- delivers: R17

In the server, bring-work's one function that notes a client active (called from `runtime/input.rs` on a declared size) is not called for a declaration with `follow`. Connecting, input, `pane.send` and a person's declaration are as that plan builds them.

### Step 10: The app reopens the session of the window in front
- delivers: R12

The record of `restore-layout-after-restart` plan step 8 is written from `windows.rs` alone: when the window in front changes and when the front window shows another session. A window behind no longer writes it. Quitting writes nothing, so closing order does not matter. A Dock click and "New window" with no window open already open `Remembered` (step 3).

## Risks

- **Step 6 is the riskiest.** It changes who sets every terminal's size, for one window too. The existing tests of `Tree` and of `pane_declare_size.rs` must keep their expectations.
- **Step 1** changes how every window closes. A drain that never ends would hang quitting; the no-progress limit is the guard, and it must have a test against a server that reads nothing.
- `window.rs` is large and shared with most app work: build one step at a time on a fresh `main`.
- A server older than step 6 goes on giving wrong sizes with two windows until it is restarted, and a restart ends what runs in it.
- A screen change that shrinks a window is read as the person's resize. Nothing planned tells the two apart.
- The spec does not say what an empty new window reads once a session is made elsewhere. The plan keeps "No sessions yet" until the person makes or picks one.
- C1: step 8 builds the safer rule, the window in front only.
- C2: input is sent on close and quit; against a server that reads nothing it is lost silently. A warning, or keeping the window, is Bruk's to ask for.
- C3: ⇧⌘N, "Window: New" and R2's choice are built as written. No key closes a window.
- C4: nothing is added to the API to open or close a window. With two windows, `session focus` without `--client` is ambiguous, as bring-work's plan already answers it.
- C5: opening a window and choosing its session follow. Counting them is one argument in step 7.
- C6: the menu item, key, palette row and step 1 are the only changes with one window that a person can see.
- C7: step 6 reproduces first and stops if it cannot.
- C8: step 10 is last and waits for that work.

## Proof

- R1: `application.rs` tests with no window server: the menu lists "New window" with its key, the key with and without a window opens one, a repeat opens none, no key reaches the window's program; `palette.rs` and `actions.rs` tests of the "Window: New" row. A person holds ⇧⌘N on the built app and sees one window.
- R2: unit tests of `choose` in `windows.rs` for each case; in `two_windows.rs`, two windows opened one straight after the other choose two sessions, and one on an empty server shows "No sessions yet" and makes none.
- R3: `two_windows.rs`: the whole tree (`event.watch` snapshot) is equal before and after opening, with a running session and with one whose panes have all ended.
- R4: unit tests of `place` in `windows.rs`. A person sees two windows without moving either.
- R5: `two_windows.rs`: a chip, a session key, the palette, a new session and a session ending in one window each leave the other's session as it was.
- R6: `two_windows.rs`: a tab switch, a focus, a split and a close in one are read in the other; a key typed in each reaches the current pane.
- R7: `two_windows.rs`: focus changes in one; a key in the other before its next draw reaches the pane it still marks, and after the draw the new one.
- R8: `two_windows.rs`: palette, find and a closing question open in one are absent from the other; `smallest_window.rs` and `traffic_lights.rs` unit tests record which window each call was for. Only a person can check: the lights' place, the smallest size, full screen, dragging by the title bar and a double click on it, in each of two windows.
- R9: `two_windows.rs`: close one of two with a closing question open, type in the other, read the tree. A person closes the last window and sees the app stay in the Dock.
- R10: `two_windows.rs`: paste more than the socket holds, close at once, compare what the program read; the same with a quit. `drain.rs` test with a peer that reads nothing: the drain ends, and the main thread and a second window are not held.
- R11: `two_windows.rs`: two sizes, the program's size read after a key in each and after a resize of each, including one of less than a cell. A person sees the other window draw that size from its top left, unscaled.
- R12: `two_windows.rs`: two windows on two sessions, quit with each in front in turn, and a `Remembered` opening lands on it, also after a server restart with restore built.
- R13: step 6's checks, seen to fail on the scratch commit, pass from step 7; one case each for split, close, tab switch, moved divider, ended pane, a command-line split, opening a window and showing a shared session. For font, size, line height and the bar, a case for each that is on `main`, else that intent adds it. Kernel tests of the follow methods.
- R14: step 6's drag check, passing from step 7: the divider's place and each program's size after the drop, also when the other window had the size.
- R15: `declare_follow.rs`: the latest disconnects, and separately detaches, and the remaining viewer's size applies at once; `two_windows.rs` the same by closing and by switching away.
- R16: `two_windows.rs`: two windows on two sessions, a copy from each, against the test clipboard; one in a session a command put in front.
- R17: `declare_follow.rs` reads `client.show` for two clients before and after a follow declaration and a person's one.

`just check` passes on each step.
