---
kind: intent
author: Bruk Habtu
---
# Intent: Rough edges in pane close and pane list

## Problem

On 2026-12-20, using the app built from main, Bruk had split panes from the command line and wanted to close one. `steg pane close 0000000d` refused, saying a program was still running, so he used `--force`. His words: "steg pane close 0000000d said a program is still running so i used --force but nothing should be running tehre". The pane held only an idle shell at its prompt.

Asked what he wants done about it, he said: "we meed tp add an intent for that bug fix for the foreground job and the second defect (it can be just 1 small intent ...)".

"The foreground job" is the orchestrator's name for what it told him in that session: that the server counts the shell itself as the pane's running program, so `pane close` refuses on every shell pane, idle or not, and `--force` is always needed; the check should be about whether something is running in the shell (a foreground job), not whether the shell is alive. This is the orchestrator's reading of the behaviour, not something confirmed in the code, and it is recorded here as context for the problem, not as the problem itself: the problem, in Bruk's words, is that closing a pane with nothing running in it asked for `--force`. The rule that `pane close` refuses while a program is running, and that `--force` overrides it, is in `docs/spec/doc-2 - Spec-CLI.md` section 8 (the command table) and section 9 (decided 2026-11-13); the closest numbered requirement is doc-15 R97, which says a plain shell pane closes when the shell exits, but does not by itself say what counts as "a program is still running" while it hasn't.

"The second defect", also Bruk's: `steg pane close --help` describes `--no-force` with the same sentence as `--force` ("Close it even though a program is still running"); it should describe the opposite.

A third item came from the same session, found by the orchestrator rather than asked for by Bruk, and told to him as something it would add: from outside a pane, `steg pane list 00000002` (a bare tab id) fails with "no target given, and this connection has no session context to fall back on", although a target was given. The full form `steg pane list 00000001/00000002` works. The message is misleading. This item is the orchestrator's addition, not Bruk's request; it is listed separately here so it can be struck if he does not want it.

## Proposed outcome

- Closing a pane whose shell is sitting idle at its prompt does not ask for `--force`.
- Closing a pane with something still running in it is still refused without `--force`: the protection must not be lost.
- `steg pane close --help` describes what `--no-force` does, not what `--force` does.
- (Orchestrator's addition, strike if unwanted) A target that is given but incomplete gets an error that says what is missing, not one that says no target was given.

## Affected users and systems

- Bruk, using the `steg` CLI from the command line.
- The `pane close` command and its `--force` / `--no-force` flags and help text.
- The `pane list` command's target resolution and error message.

## Constraints

- Nothing else about `pane close` changes.
- The product spec's requirement numbers for `pane close` in `docs/spec/` still hold, or the spec that follows this intent says which one changes.

## Open questions

### Q1: What exactly counts as "something still running" in a pane?

A foreground job, any child process of the shell, or a background job too? Bruk's diagnosis ("the foreground job") is the orchestrator's reading, not confirmed in the code.

### Q2: Should a non-shell pane (one started with its own program) keep behaving as it does today?

Nothing here asks to change how `pane close` treats a pane that was started with a program rather than a plain shell.

### Q3: Does the same running-program check guard `tab close`, `session close`, and `server stop`, and should it change there too if it changes for `pane close`?

### Q4: Which numbered requirement, if any, governs the `pane close` refusal and the meaning of "a program is still running", and does this intent's spec change it or add a new one?

The rule as written today (`docs/spec/doc-2 - Spec-CLI.md`, section 8's command table and section 9's decision of 2026-11-13) is not itself numbered; the nearest numbered requirement, doc-15 R97, is about a shell pane closing when the shell exits, not about what counts as a running program before then.

### Q5: (On the orchestrator's addition, struck if that item is) Is the `pane list 00000002` message wrong only for `pane list`, or does the same "no target given" message, for an incomplete rather than missing target, appear on other commands too?
