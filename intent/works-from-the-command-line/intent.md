---
kind: intent
author: Bruk Habtu
---
# Intent: Steg works from the command line, with no app

## Problem

Steg's first release, the local daily driver, "is reached through two stopping points, each usable by itself" (Bruk, 2026-11-15). The first is "M1a: works from the command line", and it is not reached yet.

Most of it is built and merged. It was tracked on the asdlc 1 board, kept as history under `docs/history/board/` now that the repository has moved to asdlc 2. What that board still held open for this stopping point when it was frozen:

- TASK-1.50, the CLI's commands to send input to a pane, capture its screen, wait, and watch events.
- TASK-1.51, the CLI acting on the terminal it runs in. Built, in pull request 100, not merged.
- TASK-1.109, the server's events for layout, for a session or tab changing, for clients, and the one addressed to a single client.
- TASK-1.115, scrollback in pages by row identity, and the restore proof after a client is killed.
- TASK-1.116, a status that expires is reported to subscribers at its deadline.
- TASK-1.138, a check that a test's wait has a bound.
- TASK-1.148, the affected-test run builds with the workspace's features, as the full run does.
- TASK-1.149, the fd-count test stops racing its neighbours, and `pane_wait`'s helper stops polling. Planned, not built.
- Two server tests in `attach.rs` that failed under load, and a stale-socket takeover test in `arbiter.rs` that once reported a live server. Each was drafted as a cause-finding task and never accepted.

## Proposed outcome

With no app, from the `steg` command, a person can:

- start a server
- create a session
- run a program in a pane
- send it input
- read its screen
- wait for it
- watch events
- end a stuck program

That is "enough to script steg and to drive agents and long jobs".

## Affected users and systems

- A person who scripts steg from a shell.
- Agents and long jobs driven through the `steg` command.
- The server, the kernel, the sdk and the CLI. Not the app.

## Constraints

- The stopping points "divide M1's work; they add no requirement and move none out of M1".
- The spec documents and decision records already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none.
- The CLI keeps steg's grammar (decision-4).
- macOS only, for the server.

## Open questions

### Q1: Is this stopping point reached only once the server tests that failed under load are explained, or can that follow it?

The `attach.rs` failures and the stale-socket takeover were each seen once, with other builds running on the same machine. If a dead server's socket can read as live, an autostart could fail for a person.

### Q2: How will Bruk judge that the stopping point is reached?

The window's stopping point has a first release check, a session that survives the app end to end. Nothing like it was written for this one.

### Q3: Does "work stops at M1a to use what was built before app work begins" still hold?

App work went on beside it: the bare window, the terminal font and the cursor dissolve are merged, and the capture tool for UI changes is planned.
