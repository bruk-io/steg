---
kind: spec
---
# Spec: Pull request 99 is evidenced by echoed-keys

## Requirements

### R1: Pull request 101 gained the tool by merging `main`; pull request 99's fix is evidenced by `echoed-keys` on `main` instead
- replaces: record-the-app-without-a-window.R13

Pull request 101 gained the tool the ordinary way, once this intent's work was on `main` - by
merging `main` into its own branch (`7c21d7b2`) - and its description carries the stills and
recording from both `just capture-scenario cursor-dissolve` and `just capture-scenario
echoed-keys`, run on the merged branch.

Pull request 99 does not, and now cannot: it was merged on 2026-12-19, before this intent's
work reached `main` on 2026-12-20, by the orchestrator through the owner's own GitHub account,
on his word given in session - "Please run the merges yourself" - which is not recorded on
GitHub. Its branch never merged `main`, and its description carries no image. The behaviour it
fixed - a cursor move with no cell change still reaching the window at once - is instead
evidenced by the `echoed-keys` scenario, published with pull request 128 and again on pull
request 101's own description, on branches since deleted at the owner's instruction (so those
two images may stop loading); the scenario itself still runs on `main` today, confirmed by a
real run, and is the durable evidence.

## Design

Nothing here is built: this spec adds no file under `crates/`, `tools/`, or any other product
code, and leaves pull requests 99 and 101 exactly as merged - R1 replaces text in the record,
not a change to the product. Once this spec merges, `record-the-app-without-a-window.R13` reads
as replaced and `pull-request-99-evidenced-by-echoed-keys.R1` reads as approved and in force; no
plan and no task follow it, because there is nothing to build, and a `built` state would claim
otherwise. Separately, once this spec is accepted, `record-the-app-without-a-window`'s own task
`08-pr-99-101-merge-main` is reworded on that intent's own tasks branch, as its own pull request,
to match what R1 says - that edit is not part of this spec's own build, and is not a decision
this spec makes.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| No file in `crates/` or any other product code changes. | Design: this spec adds no code; R1 is the entire deliverable. |
| No image or recording is added to pull request 99's own, closed, merged description. | R1: its evidence is the `echoed-keys` scenario on `main`, never an attachment to pull request 99 itself. |
| Neither pull request 99 nor pull request 101 is reopened, rebuilt against a newer commit, or rebased. | Design: neither pull request is touched by this spec; both stay exactly as already merged. |
| `record-the-app-without-a-window/spec.md`'s own accepted text is not rewritten in place; R13 is replaced by a new requirement, not edited. | R1's own `- replaces:` line - `asdlc`'s own mechanism for ending a requirement without editing the spec that carries it. |

## Open questions from intent

## Areas of concern
