---
kind: task
step: 4
delivers: [R10]
depends: [04-marks-and-refusals]
size: 5
---
# Task: Every described parameter has a case showing its effect, or a mark

## What to build

The second of two parts of step 4 of `intent/read-reference-docs-for-the-cli-and-api/plan.md`; it finishes spec R10. Task 04 made `crates/sdk/src/marks.rs` and `crates/steg/tests/reference_marks.rs`. This is a 5: about a hundred parameters, each needing a case against a real server, and some may turn out to be ignored.

- In `reference_marks.rs`, a table with one entry for every (method, parameter) pair in `steg_sdk::description()`, each either a case showing the parameter's effect or a pointer to its mark.
- The test fails when a described parameter has no entry, when a marked one shows an effect, and when a call answers not built without a mark.
- Share a server between cases that do not disturb each other. Wait on events and replies, never on time.
- A parameter found to have no effect that R10 does not list is marked, both pages are regenerated, and the pull request names it. Do not build the missing effect.

## Done when

- Every described parameter has a table entry that is a case showing its effect or a pointer to its mark.
- The pull request shows the test failing with one table entry removed.
- Every newly found ignored parameter is marked, shown on the pages and named in the pull request, or the pull request says none was found.
- `just check` passes.
