---
kind: task
step: 9
delivers: []
depends: [08-a-new-server-restores-the-layout]
size: 1
---
# Task: The product specs say what comes back after a restart

## What to build

Step 9 of `intent/restore-layout-after-restart/plan.md`: a pull request of documents alone, merged with or right after the restore task (`08`).

- `docs/spec/doc-1 - Spec-steg-the-overview.md`: section 10's line "Sessions surviving a server restart, an upgrade, or a reboot", and section 7's "not in v1" answer to intent question 6. For the layout only; programs and screen contents still do not survive.
- `docs/spec/doc-8 - Spec-server-and-sessions.md`: the first line of "Out of scope".
- `docs/spec/doc-2 - Spec-CLI.md`: `server start --no-restore` and `pane send --force`, as `intent/restore-layout-after-restart/spec.md` R13 and R14 give them.

Cite the spec's requirements and do not restate them. No decision record changes.

## Done when

- The four places above say what comes back, and nothing in them says programs or screen contents survive.
- `--no-restore` and `--force` are in doc-2 and agree with R14 and R13.
- The pull request changes only those three documents, and no decision record.
- `just check` passes.
