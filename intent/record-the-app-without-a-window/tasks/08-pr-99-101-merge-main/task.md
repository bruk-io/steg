---
kind: task
step: 7
delivers: [R13]
depends: [06-capture-scenario-and-echoed-keys, 07-cursor-dissolve-scenario]
size: 1
---
# Task: Pull requests 99 and 101 merge main and carry their images

## What to build

Plan step 7, delivering R13. This is orchestration, not building: no file in this repository's own tree changes on this task's branch beyond what cutting the task itself requires. The work is done on the branches of pull requests 99 and 101 themselves, elsewhere, not here. Depends on task 06 (the `echoed-keys` scenario, for pull request 99) and task 07 (the `cursor-dissolve` scenario, for pull request 101) - both must already be on `main`.

On pull request 99's own branch: merge `main` (now carrying every task above) into it, the ordinary way any branch gains new work, never rebuilt against an old commit. Then run `just capture-scenario echoed-keys` and attach the stills and recording to the pull request's own description, per `.claude/skills/testing/SKILL.md`'s reworded rule (task 06).

On pull request 101's own branch: the same - merge `main`, run `just capture-scenario cursor-dissolve`, attach its stills and recording to the pull request's own description.

Neither pull request's image comes from a live run of the app.

Standing limits on this task, as on every task in this intent: do not launch the app in a window; do not inject keyboard or mouse input; do not capture the screen or touch the clipboard; run project commands only through `just`, never cargo directly; never run Zig by hand or edit `third_party/`; never paste environment output or raw failing output into a commit, pull request or comment.

## Amended 2026-12-20

`record-the-app-without-a-window.R13` no longer stands as written. Pull request 99 was merged
on 2026-12-19, before this intent's capture tool reached `main` on 2026-12-20, by the
orchestrator through the owner's own GitHub account, on his word given in session - "Please run
the merges yourself" - which is not recorded on GitHub; its branch never merged `main`, and its
description carries no stills or recording, and neither now can.
`pull-request-99-evidenced-by-echoed-keys.R1` replaces R13, true to what happened: pull request
101 merged `main` and carries the stills and recording from both `cursor-dissolve` and
`echoed-keys`; pull request 99's fix is evidenced instead by the `echoed-keys` scenario,
published with pull request 128 and again on pull request 101's own description, which still
runs on `main` today.

## Done when

- Pull request 101's branch has merged `main` and its description carries the stills and
  recording from `just capture-scenario cursor-dissolve` and `just capture-scenario
  echoed-keys`.
- Pull request 99's branch has not merged `main`; the behaviour it fixed - a cursor move with
  no cell change still reaching the window at once - is evidenced instead by the `echoed-keys`
  scenario on `main`, not by an image on its own description.
- Neither pull request was rebuilt against an old commit.
- This task's own branch in `intent/record-the-app-without-a-window/` changes no file beyond its own `task.md`.
