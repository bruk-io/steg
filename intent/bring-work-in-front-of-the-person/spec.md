---
kind: spec
---
# Spec: A command can show a session in the window

An agent drafted this spec. Where the intent gave a recommendation it is taken here, and the owner has not confirmed any of them. The times in R7 and R8 are the drafter's, and the owner has not confirmed them either.

Below, a **window** is a connected client of kind `app` (doc-15 R87: in M1 each window holds one client).

## Requirements

### R1: `session focus --client` makes that window show the session

The window shows the session's current tab and pane, as if the person had chosen it, and what is typed after it is drawn, subject to R8, goes to that pane. This holds too for a window whose open session has ended. No program is stopped or restarted, and no tab's or pane's focus changes. Naming the session the window already shows succeeds and changes nothing.

### R2: Without `--client`, the command asks the only window, or fails and lists the windows

With exactly one window connected, it is asked. With none, or more than one, the command exits 3, asks no window and says which of the two it is. With more than one, it lists every window with its identifier, its label if it has one, and the session it shows.

### R3: A client that cannot show a session is refused

`--client` naming a client that matches nothing, or more than one, exits 3. Naming a client that is not a window, or a window that is not listening for events, exits 1 with a message that says so.

### R4: The request reaches the addressed window and no other client

No other window receives it, and no `steg event watch` prints it.

### R5: Which session is meant is never guessed from the live tree

Outside a pane, `session focus` with no session is refused with status 2, even when the server holds one session. Inside a pane, it means that pane's session. This keeps `writes-need-a-real-target.R1` in force.

### R6: Showing a session does not bring steg in front of other apps

The window is not activated, raised or unhidden, and no other app loses the keyboard.

### R7: A window that is being used does not change what it shows

The request is dropped, and is not applied later, when any of these holds as it arrives:

- A key was typed or text pasted or committed in the window in the last 5 seconds. One case is excepted: the latest of them was Return, with no modifier, typed into the pane the command was run from.
- The palette or the find field is open, a question the window asked is unanswered, an input method is composing, or a mouse button or a split border is held in it.
- A session or tab that the person chose is still on its way to being shown.

### R8: No key reaches a program the person could not see when they pressed it

A key, paste or click in the window after the request arrives and before the asked session is drawn cancels the request: the window stays as it was, and the input goes where it would have without the request. For 1 second after the asked session is drawn, keys, pastes and committed text reach no program, and are not sent later.

### R9: A session that a command put in the window cannot copy until the person acts in it
- replaces: a-program-copies-to-clipboard.R3

A program can copy from any pane of the session the window shows, in any tab, current or not. When a command put that session there, its programs' copies are dropped until the person has typed or clicked in the window while it shows that session. A program in a session the window does not show changes nothing on the clipboard.

### R10: `session new --focus` opens the new session in the window

The window is chosen as in R2, the session is made, its identifier is printed, and the window is asked to show it, under R6 to R9. A `session new` without `--focus` changes what no window shows, with `--no-focus` or with neither.

### R11: `session new --focus` with no window to choose makes nothing

With no window, or more than one, it exits 3 as in R2, and no session or program is created.

### R12: `steg client list` and `client show` say when each client was last active

The time is ISO 8601 in UTC and is never empty for a connected client. It is the latest of when the client connected, last sent input to a pane, and last declared a size.

### R13: `steg event watch` shows a client connecting and leaving

`client.connected` and `client.disconnected` carry the client's identifier and kind. They reach every watch, whatever session it watches, unless its `--for` excludes them. A client leaves this way however its connection ends.

### R14: `steg event watch` shows a client starting and stopping viewing a session

`client.started_viewing` is sent when a client attaches to its first pane of a session, and `client.stopped_viewing` when it no longer has one, whether it detached, the panes closed or it left. Each carries the client's and the session's identifiers and reaches the watches of that session. A window changing tab within one session sends neither.

## Design

### What is there

Read on `main` at cac30b60.

- `session focus` is described, with its target and `--client`, in `crates/sdk/src/description/methods/session.rs`, and refused in `crates/server/src/dispatch/session.rs`. The server reads `focus` only for `pane split` and `tab new`; `session new` ignores it.
- The CLI sends a switch only when it is given (`crates/steg/src/cli/params.rs`), so the server can tell `--focus` from nothing.
- The app subscribes once, to every event of every session (`crates/app/src/startup.rs`), and skips an event it does not know.
- A person's choice of session holds what they type and sends it to the new pane (`show_session` and `Hold` in `crates/app/src/window.rs`). A command's request must not use that hold: under R8 input cancels it instead.
- The kernel orders a client's activity by a counter, not a time (`crates/kernel/src/client.rs`), so R12 needs a time passed in.
- `session.focus_requested` is the name a comment in `crates/server/src/runtime/events.rs` already gives the addressed event.

### The server

`session.focus`, and `session.new` with `focus` true, need the subscribers' connections, which `dispatch` cannot reach. Both are answered in `crates/server/src/runtime/show.rs` (new), in the way `event.watch` and `pane.attach` are answered outside `dispatch`, and through `api.call` as well as directly. It resolves the session by the existing path, then the client (R2, R3), and only then makes anything (R11).

The event `session.focus_requested` carries the session and, when the command was run in a pane, that pane (from the hello, `crates/server/src/dispatch/mod.rs`, `Context`), which R7's exception needs. It goes to the addressed client's subscription alone, past that subscription's session and `--for` filters. The command succeeds once the event is queued (doc-14). It prints nothing, or for `session new` the identifier.

The client events are sent from where a client connects and leaves (`crates/server/src/runtime/lifecycle.rs`) and where viewing changes (`runtime/attach.rs`, `runtime/close.rs`). Every client counts, command line ones too, so each `steg` command makes a connected and a disconnected event; `kind` lets a reader drop them.

The server passes the time of a connection, an input and a declared size to the kernel, which keeps the latest for each client and does no I/O. `crates/server/src/dispatch/client.rs` and `outcome.rs` write it in ISO 8601. Which client's size is in force (doc-15 R91) is still decided by the counter and does not change.

### The app

Whether to obey is one pure function of the window's state and the time since its last input, in `crates/app/src/shown.rs` (new), so R7 is tested without a window. `crates/app/src/window.rs` acts on the event: it reads the session whole before changing anything, as it does now, gives the request up on any input, drops input for the second after the draw, and marks the session as not yet acted in (R9). `startup.rs` and `client.rs` pass the event through.

Nothing new is drawn. A dropped request shows nothing. The exported design under `design/canvas` was searched for a passage about a command changing what a window shows and none was found; the live artifact was not read, since no look changes.

### Also changed

- `crates/sdk/src/tree_event.rs` and `description/methods/event.rs` gain the five events.
- `crates/sdk/src/description/methods/session.rs`: the help for `session new --focus` says it shows the session in a window and is off unless given.

### What this changes in what is in force

- `a-program-copies-to-clipboard.R3` is replaced by R9. Its R4, R5 and R11 stand.
- `writes-need-a-real-target.R1` stands. Its design already classes `session.focus` as refused. The one-window default in R2 is for `--client`, not for the `target` that R1 governs, and is doc-2's own rule.
- doc-15 R87 and R88, doc-14's "Clients" and doc-2's `session focus` rule are met as written. doc-8 R38 gains events beside its list.
- doc-2 section 5 and decision-4 row B1 say a new session takes focus by default. R10 departs from both for what a window shows (C4).

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| Focusing a pane or a tab never changes which session a window shows (doc-15 R88). | R1, R10: only `session focus` and `session new --focus` ask a window, and each names or chooses one client. `pane focus` and `tab focus` are untouched. |
| Which session a window shows stays the app's, and is not held by the server (decision-5). | Design: the server only forwards a request, and the app decides (R7, R8). |
| The request to show a session reaches the one client it is addressed to and no other (doc-14). | R4. |
| Programs keep running when a window changes what it shows. | R1. |
| The CLI keeps steg's grammar (decision-4). | No noun, verb or flag is added. The grammar holds; one default in row B1 is departed from, for sessions (C4). |
| The spec documents and decision records already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none. | This change edits none. C4 says which would have to be amended. |

## Open questions from intent

### Q1: Does this intent own what is left of TASK-1.109?
- answer: answered

The recommendation is taken, not confirmed by the owner: this intent owns the client events (R13, R14) and the request addressed to one client (R4). `tab.changed` and the other layout and naming events are not owned here.

### Q2: Which window is meant when no client is named and there are several?
- answer: answered

The recommendation is taken, not confirmed by the owner: doc-2's rule stays, and the command fails and lists the windows (R2).

### Q3: May a command change what a window shows while the person is typing in it?
- answer: carried

The recommendation is taken, not confirmed by the owner, and R7 and R8 are the safest behaviour required meanwhile. The server cannot tell an agent's command from a person's, so they hold for every command. Because keys can be lost or misdirected, it is carried to C2.

### Q4: Does a plain `session new` change what a window shows?
- answer: answered

The recommendation is taken, not confirmed by the owner: only with `--focus` (R10). The intent says doc-2 would have to say so; see C4.

### Q5: Does showing a session also bring steg in front of other Mac apps?
- answer: answered

The recommendation is taken, not confirmed by the owner: no (R6).

### Q6: Is this wanted now, and how will it be judged?
- answer: answered

The recommendation is taken, not confirmed by the owner: it is judged by one real case, an agent in one session showing the person another session in the open window. That case is proof for R1, R7 and R8, and building waits until the owner wants it.

## Areas of concern

### C1: Any program on this Mac account can move the window
- owner: Bruk Habtu

Anything that can reach the server's socket can run `session focus`, a program in a pane included. It could put a look-alike session in front of the person so that they type a password into it, or gain the clipboard that only a shown session has. The pane a command says it was run from is its own word, so R7's exception can be claimed falsely by such a program. Meanwhile R6 to R9 are required. Proposed: keep them, and if more is wanted, decide it with whatever steg later does about which clients may do what.

### C2: Keys can be lost, or a window can still move under someone
- owner: Bruk Habtu

R8 throws away what is typed for 1 second after a command's change: that is lost input, chosen over input reaching the wrong program. A person who pauses more than 5 seconds in the middle of a line can still have the window change under them. The guard covers only a change of session. `tab focus`, `pane focus` and a split from a command already move the keyboard within the shown session, under someone typing, and this spec leaves them as they are. Proposed: accept the two times, and take the changes within a session as an intent of their own.

### C3: The command succeeds when the window declines
- owner: Bruk Habtu

doc-14 has the request succeed once queued, so status 0 means the window was asked, not that it changed. An agent can think it has shown the person something that it has not. It can check with `client show` or `client.started_viewing`. Proposed: keep doc-14's rule; a reply from the window would be a change to the protocol.

### C4: A new session no longer takes focus by default, and two documents say it does
- owner: Bruk Habtu

The intent keeps the accepted documents as they are, and its Q4 departs from doc-2's default, which decision-4 records as row B1: "A new pane, tab or session takes focus". Both cannot hold. Proposed: accept R10, then amend decision-4 row B1 by a pull request that contains nothing else, and doc-2 section 5 after it, so that only panes and tabs take focus by default. Nothing is changed here.
