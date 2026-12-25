---
kind: task
step: 1
delivers: [R21]
size: 2
---
# Task: doc-2 describes the new pane send

## What to build

Step 1 of `intent/send-a-prompt-or-interrupt-to-a-pane/plan.md`: a documentation change only, to `docs/spec/doc-2 - Spec-CLI.md`. It merges before any code of this intent (R21 in `intent/send-a-prompt-or-interrupt-to-a-pane/spec.md`).

- Section 5, the flag table: on the `--key <name>` row, list the new names; add rows for `--paste`, `--submit` and `--no-paste`.
- Section 8: update the `pane send` row of the table.
- Section 9: rewrite the `pane send` paragraph. It names `ctrl+a` to `ctrl+z` and `shift+tab`, the refusals of R11, R15 and R17, the failure of R18, that ok means the input is queued and not read (R19), and that one call sends one or more keys.
- Delete the sentence "In M1 a call sends one key".

Add no requirement number to doc-2 and reuse none.

## Done when

- doc-2 says what R1 to R19 of the spec require of `pane send`, and a reader of the diff finds no contradiction with them.
- The sentence "In M1 a call sends one key" is gone.
- No requirement number is added or reused.
- `just check` passes.
