---
kind: intent
author: Bruk Habtu
---
# Intent: A command can show a session in the window, or move a tab to another session

## Problem

An agent drafted this intent. Nobody has described this problem or asked for this work in their own words. It rests on requirements already accepted for M1, on the product's principles and on what the code does today.

The requirements ask for it. doc-15 R88 (M1): "Focusing a pane or a tab never changes which sessions a client views or which session a window shows. Only the person at that window, or a command addressed to that client, does." doc-1's third principle: "Every automated change shows up in the UI, and every UI action has an API equivalent." doc-1 also names coding agents as users, "driving the workspace through the CLI".

Read on `main`, 2026-12-25:

- `steg session focus` is refused as not yet built (`crates/server/src/dispatch/session.rs`). No command can change which session a window shows.
- `session new --focus` is accepted and does nothing: the server reads no `focus` for a session.
- `steg tab move --to` another session is refused (`crates/server/src/dispatch/tab.rs`), although doc-2 lists it.
- No event says that a client connected, left, or started or stopped viewing a session, although doc-14 says events report these.
- `steg client list` has a field for when a client was last active, and it is always empty (`crates/server/src/dispatch/client.rs`).

So an agent can make a session and run work in it, but cannot put that work in front of the person.

## Proposed outcome

- A person or an agent can make a steg window show a session with a `steg` command, naming the window's client.
- The same command without naming a client works when steg can tell which window is meant, and otherwise fails and lists the clients to choose from.
- A new session can be opened in front, in a window.
- A tab can be moved to another session, and the programs in its panes keep running.
- `steg client list` says when each client was last active.
- A client connecting, leaving, or starting or stopping viewing a session is an event that `steg event watch` shows.

Not in this intent: the other events the old TASK-1.109 covered, for renames, reordering and layout; opening more than one window (doc-10 R20); and notifications.

## Affected users and systems

- A person using the steg app on one Mac.
- Coding agents and scripts that drive steg through the `steg` command.
- `steg-sdk`, `steg-kernel`, `steg-server`, `steg` (the command line and server entry point) and `steg-app`.

## Constraints

- Focusing a pane or a tab never changes which session a window shows (doc-15 R88).
- Which session a window shows stays the app's, and is not held by the server (decision-5).
- The request to show a session reaches the one client it is addressed to and no other (doc-14).
- Programs keep running when their tab moves to another session or a window changes what it shows.
- The CLI keeps steg's grammar (decision-4).
- The spec documents and decision records already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none.

## Open questions

The recommendations are the drafter's. Nobody has decided them.

### Q1: Does this intent own what is left of TASK-1.109?

`intent/works-from-the-command-line` lists the old TASK-1.109 (client events, and the request addressed to one client) as open for M1a. Its proposed outcome does not include them, and it has no spec. Recommendation: this intent owns them, together with the old TASK-1.111 (moving a tab), and its spec says so, so that neither is built twice.

### Q2: Should moving a tab be an intent of its own?

It is a second ability, and it can be built and judged without the rest. Recommendation: split it off if either half would wait for the other; otherwise keep the two together as ways of bringing work to where the person is looking.

### Q3: Which window is meant when no client is named and there are several?

doc-2 says the request goes to the app's client "when exactly one is connected", and "with none, or more than one" it fails with status 3. Recommendation: keep that rule. Choosing the client last active would be a change to doc-2.

### Q4: May a command change what a window shows while the person is typing in it?

Keys meant for one program could reach another. Recommendation: the spec must say what happens to keys typed around the change, and an agent's command should not take a window from someone typing in it. No requirement says this today.

### Q5: Does a plain `session new` change what a window shows?

doc-2 says a new session, tab or pane takes focus by default. Followed for sessions, every `session new` from an agent would move the person's window. Recommendation: a window changes only when `--focus` is given for a session. That departs from doc-2's default, so doc-2 would have to say it.

### Q6: Does showing a session also bring steg in front of other Mac apps?

"In front of the person" could mean either, and no requirement read for this draft says. Recommendation: no. The window changes what it shows and takes nothing from another app.

### Q7: What happens to a session whose last tab is moved away?

Recommendation: the spec answers it from the rules for a session with no tab, so that moving the last tab and closing it end the same way.

### Q8: Is this wanted now, and how will it be judged?

It is required for M1, but it comes from reading the requirements, not from anyone's use of steg. Recommendation: judge it by one real case, an agent in one session showing the person another session in the open window, and take it up when that case is wanted.
