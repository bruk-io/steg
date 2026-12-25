---
kind: intent
author: Bruk Habtu
---
# Intent: A person can have more than one window open

## Problem

An agent drafted this intent. It was asked to capture what steg is still missing, and the words below are not the requester's unless quoted. It rests on a requirement already written for the first release (M1), so its basis is that requirement and not a report from daily use.

doc-10 R20 (M1) says: "A macOS app built with GPUI. A window shows a session switcher, the current session's tabs, and the current tab's panes. More than one window can be open."

The app has one window and no way to open another while it is open. Its menu holds Quit alone, and a click on the Dock icon opens a window only when there is none (read in `crates/app/src/application.rs`). So two sessions cannot be seen side by side, or on two displays.

The spec of `a-window-to-work-in` left this for later (its area of concern C-windows).

## Proposed outcome

- A person can open a further window while one is open.
- Each window shows its own session, so two sessions can be seen at once, side by side or on two displays.
- Changing the session shown in one window leaves every other window showing what it showed (doc-15 R87, R88).
- A person can close any one window. The other windows stay as they were, and no session or program ends.
- Two windows can show the same session. They show the same current tab, current pane and pane layout (doc-15 R89), and typing works in either.
- When two windows of different sizes show the same session, its terminals take the size of the window most recently typed in or resized, and the other draws them at that size, unscaled (doc-15 R91, decision-6).

## Affected users and systems

- The person using the app, and the coding agents working in terminals that two windows may show at different sizes.
- The app (`steg-app`): opening and closing windows, and what each one holds.
- The server: two windows are two clients of it (decision-5), and the size rule they fall under is doc-15 R91.

## Constraints

- With one window, the app behaves as it does today.
- Closing a window, or quitting the app, ends no session and no program (doc-8 R2).
- Which session a window shows stays the app's and is not held by a server (doc-15 R87, decision-5).
- Two windows on one session share one layout, as doc-15 R89 and decision-5 decide. The design's Organisms page (Pane layout) still lists this as an open question; it is out of date, and the decision stands.

## Open questions

### Q1: How does a person open another window?

`project/States.dc.html` gives Cmd-N to "New session", and the app does that today. I found nothing that opens a second window in the design's `States`, `App` or `Organisms` boards. Recommendation: a "New window" item in the app's menu with a key of its own, leaving Cmd-N as it is. The key is the owner's to choose.

### Q2: What does a new window show first?

Recommendation: the first session, in the server's order, that no window is showing, and the session of the window it was opened from when every session is shown.

### Q3: Do two windows of different sizes on one tab give programs the right size today?

An agent's note made after pull request 297 (dragging a divider) says they can give a program a wrong size, or move a divider wrongly. It has not been reproduced. Recommendation: the spec reproduces it first, and any fault found is fixed under this intent.

### Q4: Must the command line be able to open and close windows?

doc-1 asks that every action in the window has an equivalent in the API. A server knows nothing of windows (doc-15 R87). Making a window show a session, `session focus`, is `bring-work-in-front-of-the-person`, proposed separately. With two windows open, that command must be given a client (doc-2), because each window is a client of its own. Recommendation: leave opening and closing windows from the command line out of this intent, and have the spec say so as a departure the owner accepts, or take it in if the owner wants it.

### Q5: What opens after the app is quit with several windows open?

`a-window-to-work-in` R23 has the app open the session last used, in one window. Recommendation: keep that, and leave bringing back several windows to a later intent.
