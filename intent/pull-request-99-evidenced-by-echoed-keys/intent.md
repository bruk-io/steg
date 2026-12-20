---
kind: intent
author: Bruk Habtu
parent: record-the-app-without-a-window
---
# Intent: Pull request 99 is evidenced by echoed-keys

## Problem

`record-the-app-without-a-window.R13` says pull requests 99 and 101 each gain the headless
capture tool by merging `main`, and each carry the stills and recording from a capture scenario
in their own description. That held for pull request 101. It does not hold for pull request 99:
pull request 99 was review-clean with green CI, owed only a live run, and on 2026-12-19 the
orchestrator asked the owner about it specifically; he answered, verbatim, "Please run the
merges yourself". The orchestrator then merged it, through the owner's own GitHub account (which
is why it shows as merged by him). That happened before this intent's capture tool reached
`main` on 2026-12-20, so pull request 99's branch never merged `main`, and its description
carries no stills or recording - R13 is false for it, and now unfixable without rebuilding or
reopening a closed pull request, which nothing here asks for.

The mismatch surfaced on 2026-12-20, when the owner asked "are we properly creating specs and
plans per tasks as per asdlc?" and then "dont forget that there are requirements as well". He
then approved keeping the record true: "yes that makes sense - lets go ahead with what you
recommended".

## Proposed outcome

- The record of what was required matches what happened: no code changes, no images added to a
  closed pull request, nothing rebuilt.
- `record-the-app-without-a-window.R13` is replaced by a requirement whose wording is true:
  pull request 101 gained the tool by merging `main` and its description carries the stills and
  recording from both scenarios it ran; pull request 99's fix is evidenced instead by the
  `echoed-keys` scenario on `main` - published with pull request 128 and again on pull request
  101's own description, on branches since deleted at the owner's instruction, so those two
  pull requests' own images may stop loading, and the scenario on `main` is the durable
  evidence, not either pull request's attachment of it.
- `asdlc requirement list --all` shows `record-the-app-without-a-window.R13` as replaced by
  this intent's own requirement.

## Affected users and systems

- `intent/record-the-app-without-a-window/spec.md` (`R13`, in force today).
- `intent/record-the-app-without-a-window/tasks/08-pr-99-101-merge-main/task.md` (its "Done
  when" is amended separately, after this intent's spec is accepted).
- Pull requests 99 and 101 themselves, referenced as evidence; neither is reopened, rebuilt or
  rebased.

## Constraints

- No file in `crates/` or any other product code changes.
- No image or recording is added to pull request 99's own, closed, merged description.
- Neither pull request 99 nor pull request 101 is reopened, rebuilt against a newer commit, or
  rebased.
- `record-the-app-without-a-window/spec.md`'s own accepted text is not rewritten in place; R13
  is replaced by a new requirement, not edited.

## Open questions
