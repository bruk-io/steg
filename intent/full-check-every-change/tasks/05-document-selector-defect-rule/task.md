---
kind: task
step: 5
delivers: [R8]
depends: [02-selector-manifest-fallback]
size: 1
---
# Task: R8 as a documented rule, not as code

## What to build

Plan step 5. Depends on task 02 (`02-selector-manifest-fallback`): the new bullet names `tools/src/steg_tools/affected.py`'s own test tables, which that task is what gives the member-manifest case a home in.

`.claude/rules/tools.md` gains one bullet, beside its existing ones on this same file set: a full run's own failure at a step a scoped run on the same diff had skipped is a defect in the selector (`tools/src/steg_tools/affected.py`), not a cost of scoping or a reason to retry - fixed by adding the missed diff shape as a new case to its test tables (`tools/tests/unit/test_affected.py`, `tools/tests/adapter/test_affected_real_workspace.py`) before the scoped mode is trusted again for that kind of change. Nothing else to build: this is a process rule for whoever finds the gap, the same way this file's other bullets ("never loosen one to make a change pass") carry no code of their own, held by review rather than a mechanism.

Before writing code: check this text against `main` as it stands and report any prescription the code has made wrong, or any proof below that cannot fail, rather than building around it.

Standing facts: local checks are the merge gate - one full `just check`, at this task's own final commit, on an untouched tree, is what its pull request shows passing. Unlike every other task in this intent, this task's own diff touches neither `tools/` (the Python package folder) nor `justfile` - only `.claude/rules/tools.md`, a documentation file `is_global` does not treat as global - so a scoped run, once task 03 exists, would actually select little or nothing for this task's own diff. That changes nothing about the gate: it is still one full `just check` at the final commit regardless of what a scoped run would have selected. A departure in how something here is proved is recorded on this task's own pull request, under its own heading, when it is made.

## Done when

- The new bullet exists in `.claude/rules/tools.md`, read back and quoted verbatim on the pull request.
- This task's own diff touches `.claude/rules/tools.md` alone - no code, no test file.
- Out of scope: any mechanical enforcement of the rule; the scoped recipe itself (task 03, built separately).
