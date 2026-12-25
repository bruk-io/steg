---
kind: task
step: 6
delivers: [R15]
size: 1
---
# Task: doc-11 and doc-1 list R51 in the second release

## What to build

Step 6 of `intent/be-told-when-a-pane-needs-you/plan.md` (spec R15). Documents only.

- In `docs/spec/doc-11 - Spec-program-status.md`, R51's label `(M3)` becomes `(M2)`; its words are unchanged.
- In `docs/spec/doc-1 - Spec-steg-the-overview.md`, section 6's release table, R51 moves from the "M3: remote and shared" row to the M2 row.

Change nothing else, and no decision record.

## Done when

- R51 is labelled M2 in doc-11, with the same words.
- doc-1's release table lists R51 under M2 and not under M3.
- The diff changes only those two files.
- `just check` passes.
