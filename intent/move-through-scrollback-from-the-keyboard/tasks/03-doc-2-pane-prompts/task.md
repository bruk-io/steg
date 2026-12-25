---
kind: task
step: 3
delivers: [R16]
size: 1
---
# Task: doc-2 lists pane prompts

## What to build

Step 3 of `../../plan.md`: R16 of `../../spec.md`. doc-2 lists `pane prompts` before the command
is built.

In `docs/spec/doc-2 - Spec-CLI.md`, add `prompts` to the verb table, `pane prompts` to the table
of commands, and its row in section 8: `--epoch` and `--offset` together, to go on from an
earlier answer. The command is `steg pane prompts <target>` (R14): it answers with the row each
shell prompt starts at, newest first, one part at a time with where to go on from, and says so
when the alternate screen is up. Follow how doc-2 writes `pane find`.

This changes only that document.

## Done when

- The verb table names `prompts`.
- The table of commands names `pane prompts`.
- Section 8 has its row with `--epoch` and `--offset` together.
- The pull request changes no code.
- `just check` passes.
