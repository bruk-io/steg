---
kind: task
step: 4
delivers: [R2, R9]
depends: [03-scoped-check-recipe]
size: 2
---
# Task: The full run's own gate-evidence line, and the guidance that points builders at it

## What to build

Plan step 4. Depends on task 03 (`03-scoped-check-recipe`): this task's own rewording of `.claude/rules/testing-rust.md` names `check-affected`, the recipe that task builds, by name.

First, before touching `justfile`: a disposable scratch justfile, written anywhere under the scratchpad (never under `intent/`), with two recipes - one (`a`) whose body is `exit 1`, the other (`b: a`) whose body is `echo should-not-print`. Run `just --justfile <scratch path> b` once and read its result: non-zero exit, and `should-not-print` never printed. This confirms `just`'s own dependency-chain-stops-on-failure semantics - that a prerequisite's failure stops the chain before the recipe's own body runs - before the next change is written to depend on it. The scratch file itself is never committed.

In `justfile`: `check`'s own recipe - today a bare list of fifteen prerequisites (`check-fmt lint check-boundaries check-shipped-features check-foundations check-foundations-public-surface check-design deny test check-packages test-tools check-architecture check-recipes check-ui-levels check-ui-colours`), no body - gains one line: `@echo "ok      check (full, $(git rev-parse HEAD))"`. By the scratch-justfile finding above, this line is reached only once every one of those fifteen has already exited zero. `check`'s own prerequisite list itself is not edited (R2): confirmed by comparing `just --dump --dump-format json`'s own `.recipes.check.dependencies` before and after this task's diff - the same fifteen names, same order.

In `.claude/rules/testing-rust.md`: line 33's "`just check` is what a change must pass before it is called done." becomes two sentences - `check-affected` is what a builder runs while working, and `just check`, the full run, is still what a change must pass before it is called done, run once at the final commit; the evidence posted on the pull request for that is the one line above, not a scoped run's output.

Before writing code: check this text against `main` as it stands and report any prescription the code has made wrong, or any proof below that cannot fail, rather than building around it.

Standing facts: local checks are the merge gate - one full `just check`, at this task's own final commit, on an untouched tree, is what its pull request shows passing, and it is also this task's own proof for the new line (below) - no second, extra full run is needed only to prove it. This task's own diff touches `justfile`, already global, so `just show-affected` already answers `all` for it - there is no scoped-run speed benefit this task can give its own build, and the gate is the full run regardless. A departure in how something here is proved is recorded on this task's own pull request, under its own heading, when it is made.

## Done when

- The scratch-justfile demonstration is posted on the pull request: the command, its non-zero exit, and that `should-not-print` never appeared.
- `just --dump --dump-format json | jq '.recipes.check.dependencies'`, run before and after this task's diff, prints the identical fifteen-name list - both outputs posted on the pull request (R2's proof).
- This task's own required full `just check` run, at its final commit, shows the new line once, after every other step's own `ok` line, naming the exact commit it ran at - posted on the pull request.
- `.claude/rules/testing-rust.md`'s reworded line is read back and quoted on the pull request.
- Out of scope: `check-affected`'s own recipe (task 03, already built); any change to `check-packages`'s or `lint`'s own unscoped behaviour; `.claude/rules/tools.md` (a later task).
