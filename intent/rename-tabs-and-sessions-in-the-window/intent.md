---
kind: intent
author: Bruk Habtu
---
# Intent: A person can rename a tab or a session in the window

## Problem

An agent drafted this intent; the words are not Bruk's, and nobody has asked for renaming by itself. Bruk asked for the intents steg is missing to be captured. This one rests on the design.

Names of tabs and sessions can be changed only from the command line (`steg tab set --label`, `steg session set --label`, and `unset --label`). The server accepts both changes today.

The window is meant to do it. doc-10 R79 makes the design artifact the statement of "What the window looks like and how its parts behave". Its card "Renaming a tab or a session" (States) says "Names are edited where they are. Nothing opens." and "Double click the name, or run \"Tab: Rename\" or \"Session: Rename\" from the palette." The window has neither. `intent/a-window-to-work-in/spec.md` names renaming as later work.

doc-1 has the principle: "every UI action has an API equivalent", and "Every automated change shows up in the UI". The first already holds for renaming. The second does not for a tab: a tab renamed from the command line sends no event, so an open window does not show it straight away. A session's new name does reach the window.

## Proposed outcome

- A double click on a tab's name turns it into a field, in the same place and at the same size, with the old name selected.
- A double click on the open session's name does the same.
- "Tab: Rename" and "Session: Rename" in the palette do the same.
- Return keeps the new name, and so does clicking elsewhere.
- Escape puts the old name back.
- What is typed in the field does not reach the program in the pane.
- Keeping an empty field removes the given name. A tab then follows the program in its current pane again.
- A name the server refuses is not kept, and the window says why.
- A name given in the window is the one the command line shows.

## Affected users and systems

- The person using the Mac app.
- `steg-app` and `steg-ui`.
- The server and the API, only if the answer to Q1 puts tab rename events in this intent.
- Release: M1, as doc-10 R79 is. This placing is the drafter's.

## Constraints

- The window renames through the same API the command line uses.
- After the open session is renamed, quitting and reopening the app comes back to it.
- The rules for what a name may be (doc-2 section 4) stay as they are.
- The rest of the empty bar still moves the window, and a double click on it still does what macOS is set to do (R46 of `intent/a-window-to-work-in/spec.md`).
- A change to how the app looks takes its values from the design artifact, and its pull request carries an image, or a recording when it moves.

## Open questions

### Q1: Must a tab renamed from the command line show in an open window as part of this?

The wire protocol (doc-14) names a `tab.changed` event that the server does not send. An audit of the build against the specs planned it as a separate fix. Recommendation: make that fix first, on its own, for both a tab's label and its position, as doc-14 has it. `bring-work-in-front-of-the-person` leaves the event out too, so if the fix has not been made when this intent's spec is written, the event is part of this intent.

### Q2: A double click on the session's name zooms the window today. Should it rename instead?

R46 of `intent/a-window-to-work-in/spec.md` counts the open session's name as empty bar. The design asks for a double click to rename. Recommendation: the name renames and the rest of the bar keeps R46, which the spec has to record as a change to R46. This is an agent's recommended default, not Bruk's decision.

### Q3: Can a pane be renamed the same way?

The design names only a tab and a session, and its pane caption shows no given name. Recommendation: no, leave panes out.

### Q4: What does an empty name put back for a session?

The design says "the program in the active pane", which reads as a tab's rule. The window shows a session with no label by its position number. Recommendation: the position number for a session.

### Q5: What does the window show when a name is refused?

The design is silent. Recommendation: the field stays open with what was typed, and the server's reason is shown; where and how it is drawn needs the design first.

### Q6: What happens when the session called `steg-app` is renamed?

On `main` the app always opens the session labelled `steg-app` and makes one if there is none (`find_or_make_session`, `crates/app/src/startup.rs`), so after a rename the next opening would land in a new, empty session. R23 of `intent/a-window-to-work-in/spec.md` changes this to the session last used, and is accepted but not built. With it, another `steg-app` is made only when there is no last-used session to go back to. Recommendation: build R23's last-used rule before session renaming, and leave R23 as it is.
