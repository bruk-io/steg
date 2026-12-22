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

Standing facts: local checks are the merge gate, but this task's own diff touches no code, no tool, no recipe and no configuration - only one file under `.claude/rules/`, Markdown, like every intent, spec, plan and task document - so no step of `just check` can be affected by it, the same reason this repository already merges a document-only pull request on the document checks alone. This task's own gate is `asdlc document check full-check-every-change` and `asdlc branch check`, plus reading the new bullet back; it needs no `just check` run (this does not weaken the owner's own constraint, which is about changes the check can judge - this one is not). A departure in how something here is proved is recorded on this task's own pull request, under its own heading, when it is made.

## Done when

- The new bullet exists in `.claude/rules/tools.md`, read back and quoted verbatim on the pull request.
- This task's own diff touches `.claude/rules/tools.md` alone - no code, no test file.
- Out of scope: any mechanical enforcement of the rule; the scoped recipe itself (task 03, built separately).
