---
kind: intent
author: Bruk Habtu
parent: a-command-line-a-person-can-read
---
# Intent: Writes need a real target

## Problem

`a-command-line-a-person-can-read`'s R8 (that intent's own spec) gives a connection with no
context - a terminal that is not a steg pane - a worked-out default target: the server's own
one session, or the one session a single connected app client is viewing, then that session's
current tab and current pane. It is being built on pull request 252, task
`06-default-target-when-none-given`. The review on that pull request found that R8's words
cover every verb, not only a read, because `target_session`, `target_tab` and `target_pane`
(`crates/server/src/dispatch/lookup.rs`) are the one shared resolution path every method in
`session.rs`, `tab.rs` and `pane.rs` goes through, not only `pane list`/`show` or `session
list`/`show`. Confirmed live by the reviewer, against a server of their own, fresh and torn
down after: with a single session and pane and no `STEG_SESSION`/`STEG_TAB`/`STEG_PANE` set (a
terminal with no relation to that pane at all), `steg pane close` with no target succeeded,
exit 0, and silently closed the tree's only pane - no confirmation, nothing named. Every
example and every risk discussion in `a-command-line-a-person-can-read` - its own Problem
section, Q4, and areas of concern C1 and C2 - is a read; nobody weighed a verb that changes
something.

As context on this question, not as a design asked for: tmux's own behaviour for a command run
outside any client is to act on the most recently used session, whatever that command does -
named here as the alternative not taken, which the owner may prefer.

## Proposed outcome

- A default the server works out for a connection with no context is used only by a method
  that reads: one that lists or shows something, or otherwise never changes the tree, a
  setting, a client, or anything else the server holds.
- A method that changes anything - closes, sends input, splits, creates, moves, swaps, renames,
  resizes, focuses, sets, or declares - given no target from a connection with no context, is
  refused exactly as it was before R8: the same exit status as today, with the candidates
  listed so the person can add the one word.
- Inside steg, nothing changes: a method given no target from a connection that has its own
  context (a pane's own session, tab and pane) still acts on that context, whether it reads or
  writes.

This is the orchestrator's own decision, standing in for the owner, made on 2026-12-22 and his
to overturn: a command typed with no target from a terminal that is not inside steg carries no
evidence of which pane was meant. Acting on a guess is harmless for a read and not for anything
else - closing, sending to, or moving the wrong pane cannot be undone by asking again - and a
refusal that lists the sessions costs the person one word.

## Affected users and systems

- Bruk, using the `steg` CLI from a terminal that is not a steg pane.
- Every method in `session.rs`, `tab.rs` and `pane.rs` that takes a target and changes
  something: `session.close`/`move`/`set`/`unset`/`focus`; `tab.new`/`close`/`move`/`set`/
  `unset`/`focus`/`declare-size`; `pane.split`/`close`/`move`/`set`/`unset`/`focus`/`resize`/
  `swap`/`send`.
- Target resolution for a command given no target (`crates/server/src/dispatch/lookup.rs`:
  `target_session`, `target_tab`, `target_pane`), and `a-command-line-a-person-can-read`'s R8
  and R9, which this intent narrows.
- Pull request 252 (`a-command-line-a-person-can-read`'s task
  `06-default-target-when-none-given`), which built R8's mechanism for every verb and is the
  pull request this intent's spec expects to carry the fix.

## Constraints

- No change to what happens inside steg: a method given no target from a connection with its
  own context behaves exactly as it does today, whether it reads or writes.
- No prompt, ever, even when a target is missing and candidates exist: the CLI's own rule.
- The candidates' listing stays for every verb: an unresolved target still names the server's
  own sessions, or whatever else is missing, for every method, read or write alike.

## Open questions


