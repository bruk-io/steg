---
kind: spec
---
# Spec: A person can have more than one window open

**Not confirmed.** Every answer below that came from a recommendation in the intent was taken without the owner confirming it. So were the choices this spec adds. The areas of concern list them.

In this spec "the window in front" is the steg window the person used most recently. It stays the one in front while another Mac app is in front.

## Requirements

### R1: A person can open a further window from the menu, with Shift-Cmd-N, and from the palette

The app's menu gains "New window", showing ⇧⌘N. The key and the menu item also work with no window open. The palette lists the action as "Window: New". One press opens one window, however long the key is held. Cmd-N still makes a session, and no program is sent either key.

Checked by: tests with no window server for the menu, the key with and without a window, a held key, and the palette's row.

### R2: A new window shows the first session no window is showing

"First" is in the server's order. A window that is still connecting counts as showing the session it is about to show. When every session is shown, the new window shows the session of the window it was opened from, or the first session when that window shows none. When the server has no session, the new window says "No sessions yet", as `a-window-to-work-in.R33` does, and makes none. With no window open, R12 decides instead.

Checked by: unit tests of the choice for each case, and two windows opened one straight after the other choosing two sessions.

### R3: Opening a further window changes nothing on the server

No session, tab or pane is made, no program is started, and no current tab or pane changes. This holds when every pane of the session it shows has ended: they are shown as ended (`a-window-to-work-in.R49`).

Checked by: a test against a real server that reads the whole tree before and after, once with a running session and once with one whose panes have all ended.

### R4: A new window does not open exactly over another

A person can see that there are two without moving either.

Checked by: a unit test of the new window's position against the positions of those open.

### R5: Each window shows its own session, and changing it leaves the others

This holds for a chip, a session key, the palette, a new session, and a session that ends. No other window changes which session it shows (doc-15 R87, R88).

Checked by: tests with two windows on one server, for each of those ways.

### R6: Two windows on one session show the same tab, current pane and layout, and typing works in either

A change made in one is shown in the other (doc-15 R89).

Checked by: tests with two windows on one session, for a tab switch, a pane focus, a split and a close made in one, and a key typed in each.

### R7: What is typed in a window reaches only the pane that window marks as current

Another window changing the current pane never sends keys to a pane the window being typed in does not mark. Text held while a window switches session (`a-window-to-work-in.R30`) goes to that window's new session or nowhere.

Checked by: a test that changes the current pane from one window and types in the other before and after it has drawn the change.

### R8: What a person has open in one window stays in that window

The palette, the find field, a question about closing, a selection, a scrolled-back view and a drag belong to the window they are in. Each window has its own smallest size, traffic lights, full screen and title bar behaviour.

Checked by: tests with two windows for the palette, find and a closing question, and a unit test that the smallest size and the lights are set on the window they were measured for. The plan says what only a person can check.

### R9: Any one window can be closed, and the rest stay as they were

The other windows keep what they show. No session or program ends (doc-8 R2). A question open in the closed window is dropped, and nothing it asked about is closed. Closing the last window leaves the app running, as today.

Checked by: a test that closes one of two windows with a closing question open, then types in the other and reads the tree.

### R10: Closing a window or quitting loses nothing already typed or pasted for a pane

Every byte a window has accepted for a particular pane is written to the server before that window's connection ends. Text held for a session not yet drawn is discarded, and is sent to no other pane. A server that has stopped reading does not stop the window closing or the app quitting, and does not freeze another window.

Checked by: a test that pastes more than the socket holds, closes the window at once and compares what the program read; the same with a quit; the same against a server that reads nothing.

### R11: When terminals are shown in two windows, they take the size of the one most recently typed in or resized

The other draws them at that size, anchored top left and unscaled, padded or cropped (doc-15 R91, decision-6). Keys, pasted text, and a click or wheel turn reported to a program are typing. Dragging a divider counts as resizing (C5).

Checked by: a test with two windows of different sizes, reading the program's size after a key in each and after a resize of each.

### R12: After the app is quit, one window opens, on the session of the window that was in front

It is the session `restore-layout-after-restart.R17` speaks of, and that requirement's other rules hold: when there is none to go back to, the app finds or makes `steg-app`. The session an app window "showed last" is the one the window in front showed, and the app writes down its lasting key, so that it is found again after a server restart. A click on the Dock icon, "New window" or ⇧⌘N with no window open does the same.

Checked by: tests with two windows on two sessions, quitting with each in front in turn.

### R13: A window that redraws for a change made elsewhere does not take the size

A split, a close, a tab switch, a moved divider or an ended pane, made in another window or from the command line, leaves every terminal following the window it followed before. So does a change of font, text size or line height, or a move of the bar between top and side, made anywhere, even where a window grows to fit it. So does opening a window, or showing a session in one, when another window already shows that session: the newcomer follows until it is typed in or resized. A size declared for any of these is not the person's, and does not move the time a client was last active (R17).

Checked by: first, a check that shows the wrong size on the code as it is (two windows of different sizes, a split made from one). Then the same check passing, and one for each change listed.

### R14: A divider dragged in a window ends where it was dropped

This holds when another window of a different size shows the same session, including one that had the size before the drag began. No program is left with a size that neither window's layout gives.

Checked by: first, the drag run on the code as it is with a second, smaller window open. Then the same drag passing, comparing the divider's place and each program's size.

### R15: When the window that set the size closes or shows another session, a remaining one sets it at once

Nobody has to type or resize first.

Checked by: a test that closes, and one that switches away, the window that was typed in, and reads the program's size.

### R16: With several windows, a program's copy reaches the clipboard only from the session the window in front shows

- replaces: bring-work-in-front-of-the-person.R9

A program can copy from any pane of the session the window in front shows, in any tab, current or not. When a command put that session there, its programs' copies are dropped until the person has typed or clicked in the window while it shows that session. A program in a session the window in front does not show changes nothing on the clipboard: a copy from a session shown only in another window is dropped, not kept (C1).

Checked by: a test with two windows on two sessions, a copy from each, against a clipboard of the test's own; one of a session a command put in front.

### R17: A client's last-active time does not move for a size the person did not set

- replaces: bring-work-in-front-of-the-person.R12

`steg client list` and `client show` say when each client was last active. The time is ISO 8601 in UTC and is never empty for a connected client. It is the latest of when the client connected, last sent input to a pane, and last declared a size. A size a window declares only to follow a change (R13) does not count.

Checked by: a test with two windows that reads each client's time before and after a split made from one, and after a resize of each.

## Design

Read on `main` at cac30b60. Nothing here was run.

### What is there

- `crates/app/src/application.rs` opens one window at start and on a Dock click when there is none. The menu holds Quit alone.
- `window::open` (`crates/app/src/window.rs`) builds an independent `AppWindow` with its own connection, so two can exist. Each is one client (decision-5).
- `crates/app/src/startup.rs` always finds or makes the session labelled `steg-app`, and `resolve_tab` makes a tab when every pane of the current one has ended. A further window must do neither (R2, R3).
- `crates/app/src/smallest_window.rs` and `crates/app/src/traffic_lights.rs` act on the first macOS window that has a close button. With two windows that can be the wrong one (R8).
- `Writer::stop` (`crates/app/src/client.rs`) shuts the socket at once, so input still queued is lost (R10). The quit path does not run `teardown`.
- Nothing remembers the last session yet. `a-window-to-work-in` plan step 45 adds `last_session.rs` for R23 and is not on `main` (C8).

### Why two windows can give a wrong size

This was found by reading, not by running (C7). `Tree::declare_size` and `Tree::declare_pane_size` (`crates/kernel/src/tree.rs`) count every declaration as activity, so whoever declares last is "latest". A window declares pane sizes again whenever the layout it draws changes (`declare_sizes_for_layout`), whoever changed it. So a split or a dragged divider in one window makes the other one latest. The dragging window also works out its drag from the tab size it declared, while the server may hold the other's.

### The app

- A new module, `crates/app/src/windows.rs` (new), holds what the app knows of its windows: which session each shows or is about to, and which is in front. Nothing about this goes to a server.
- `startup.rs` is told what to open: the remembered session, or a named one, or none. Only the remembered path may make a session or a tab. A window opened with no session needs a way into the empty state R33 already draws.
- `application.rs` handles "New window" as it does Quit, so it works with no window. `actions.rs` and `palette.rs` gain "Window: New".
- `smallest_window.rs` and `traffic_lights.rs` take the window they are to act on.
- The remembered session, held as its lasting key (`restore-layout-after-restart`), is written when the window in front changes, as well as when a window shows another session.
- Closing and quitting drain the writer off the main thread before the socket is shut.
- A `pane.copied` event is written to the clipboard only by the window in front.

### Telling a resize from a redraw

`tab.declare-size` and `pane.declare-size` gain an optional flag, off by default, saying the declaration only follows a change and is not the person's. The app sets it except when the window itself was resized or a divider is being dragged in it. The kernel then:

- records no activity for such a declaration while another viewer has some, and never moves the client's last-active time for one;
- changes a tab's size only for the latest client;
- reapplies the latest client's pane sizes when the latest changes, even if the tab's size is the same (today `note_input` returns early);
- falls back to a remaining viewer's declarations when the latest leaves and no other has activity (R15).

This is an API change, so it is made in `crates/sdk/src/description/methods/tab.rs` and `pane.rs`, `crates/sdk/src/wire/connection.rs`, `crates/server/src/connection.rs` and `crates/server/src/runtime/input.rs`. A server outlives the app, so the app must still size its panes on a server that does not know the flag. The plan says how.

### What this changes in the documents

- R16 ends `bring-work-in-front-of-the-person.R9`: a session shown only in a window behind can no longer copy.
- R17 ends `bring-work-in-front-of-the-person.R12`, which counts every declared size as activity. No other requirement is ended. doc-10 R20's "more than one window can be open" is delivered. doc-15 R87 to R91 are relied on as written.
- `restore-layout-after-restart.R17` stays. R12 says which session it means with several windows.
- The declare-size rows of doc-2 and doc-14's sentence on declaring sizes gain the new flag, in the pull request that adds it.
- No decision record needs to change. decision-5 and decision-6 stand.

### The design artifact

Read on 2026-12-25 (version 1798168242-fe7a). `States`, `App`, `Storyboards`, `Tokens`, `Layout`, `Molecules` and `Organisms` show one window, and nothing read there says how a window is opened or closed, so ⇧⌘N is not from the design. `States` ("Empty window") gives Cmd-N to "New session", and says the window never opens a session you did not ask for. R2 chooses a session for a window the person asked for. Nothing new is drawn: a new window looks like the first.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| With one window, the app behaves as it does today. | Not met strictly (C6): the menu item, ⇧⌘N, the palette row and R10. R2 to R16 otherwise change nothing with one window. R17 changes only the times `client list` and `client show` report. |
| Closing a window, or quitting the app, ends no session and no program (doc-8 R2). | R9, R10 |
| Which session a window shows stays the app's and is not held by a server (doc-15 R87, decision-5). | R5, and `windows.rs` under Design |
| Two windows on one session share one layout, as doc-15 R89 and decision-5 decide. The design's Organisms page (Pane layout) still lists this as an open question; it is out of date, and the decision stands. | R6. The page still says it is not decided, as the intent says. |

## Open questions from intent

### Q1: How does a person open another window?
- answer: answered

From the intent's recommendation, not confirmed: a "New window" menu item with a key of its own, Cmd-N unchanged. This spec proposes ⇧⌘N, which `actions.rs` does not use (R1, C3).

### Q2: What does a new window show first?
- answer: answered

From the intent's recommendation, not confirmed (R2, C3). The cases it does not cover (no session at all, and an opening window that shows none) are this spec's.

### Q3: Do two windows of different sizes on one tab give programs the right size today?
- answer: answered

No, as far as reading the code shows. It has not been reproduced, because this draft ran nothing. R13 and R14 require the reproduction first and the fix under this intent (C7).

### Q4: Must the command line be able to open and close windows?
- answer: answered

From the intent's recommendation, not confirmed: no. This departs from doc-1's principle that every UI action has an API equivalent (C4).

### Q5: What opens after the app is quit with several windows open?
- answer: answered

From the intent's recommendation, not confirmed: one window, on the session last used (R12). "Last used" is read as the session of the window that was in front.

## Areas of concern

### C1: With several windows, more programs could replace the clipboard unseen
- owner: Bruk

`a-program-copies-to-clipboard` lets any program in the session shown replace the clipboard, silently. Each further window would add a session that can, including one minimised or on another display. R16 is the safest reading, required until you decide. Its cost is that a copy made in the other window you can see is dropped. The alternative is every session any window shows.

### C2: Closing a window can lose input today
- owner: Bruk

Input still queued is dropped when a window closes or the app quits. R10 requires that it is sent. If the server is not reading, something must still give: R10 lets the close finish, and that input is lost without a word. Say if you would rather be told, or have the window stay.

### C3: The key, and what a new window shows, are recommendations nobody has confirmed
- owner: Bruk

⇧⌘N, "Window: New", and R2's choice of session. No key closes a window, since Cmd-W closes a pane: the red button does it. If you want a key for that, it is a further requirement.

### C4: The command line cannot open or close a window
- owner: Bruk

doc-1 asks for an API equivalent of every action in the window, and doc-15 R87 says a server knows nothing of windows. This spec leaves it out, so merging it accepts the departure. `bring-work-in-front-of-the-person` will need to name a client once two windows are open.

### C5: What counts as typed in or resized is read, not written
- owner: Bruk

doc-15 R91 says "send input to it or be resized". This spec counts a divider drag as resizing (R11, R14), and does not count opening a window or choosing its session (R13). So a new window on a session already shown draws at the other's size until you type in it or resize it. To count opening and choosing too is one change to when the app sets the flag.

### C6: "As it does today" cannot hold to the letter
- owner: Bruk

A way to open a window must be visible with one window open, and R10 changes what closing that window does. Proposed: accept these, and keep everything else as it is.

### C7: The size fault is read from the code, not seen
- owner: whoever builds R13 and R14

If the check does not show the fault on the code as it is, stop and amend this spec before adding the flag.

### C8: R12 rests on work that is planned and not built
- owner: whoever plans this intent

`a-window-to-work-in` plan step 45 builds R23 and writes one record when a window shows a session, and `restore-layout-after-restart.R17` changes that record to the session's lasting key. This intent's plan has to come after them, or take them in, so that the record follows the window in front.
