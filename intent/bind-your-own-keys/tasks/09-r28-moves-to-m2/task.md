---
kind: task
step: 7
delivers: [R18]
size: 1
---
# Task: R28 moves to M2 in the product's spec

## What to build

Plan step 7 (R18), a pull request of its own, built last.

- `docs/spec/doc-10 - Spec-app.md` marks R28 "(M2)".
- `docs/spec/doc-1 - Spec-steg-the-overview.md` section 6 takes R28 out of M1's list and puts it in M2's. R29 stays in M1.
- `docs/spec/doc-2 - Spec-CLI.md` says that a written key is promised on a US keyboard (spec C7).

This rests on spec C8, which the owner has not confirmed: merging this pull request is the confirmation, and closing it leaves R28 in M1 with everything else standing. Say so in the pull request's description.

## Done when

- doc-10 marks R28 "(M2)", and doc-1 section 6 lists R28 under M2 and not M1, with R29 still in M1.
- doc-2 says a written key is promised on a US keyboard.
- The pull request's description says that merging it confirms C8.
