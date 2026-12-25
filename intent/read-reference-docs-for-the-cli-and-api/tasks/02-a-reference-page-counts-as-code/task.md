---
kind: task
step: 2
delivers: [R14, R15]
depends: [01-api-page-recipe-and-check]
size: 2
---
# Task: A change to a reference page selects the steg crate and runs CI

## What to build

Step 2 of `intent/read-reference-docs-for-the-cli-and-api/plan.md` (spec R14 and R15). Task 01 commits `docs/reference/api.md` and the test in the `steg` crate that compares it.

- `tools/src/steg_tools/affected.py`: a table of folders outside a crate that belong to one, `{"docs/reference/": "steg"}`, read by `owner()`, so that `selection`, `touched_crates` and `check-affected` agree. If another intent's task has already added such a table (`extend-steg-with-a-python-program` has one for `python/`), add the entry to it.
- `tools/tests/unit/test_affected.py`: a change under `docs/reference/` selects `-p steg`; one elsewhere under `docs/` or under `intent/` selects `none`. The existing cases stay.
- `.github/workflows/ci.yml`: both `paths-ignore` blocks (`pull_request` and `push`) become `paths` with `"**"`, `"!docs/**"`, `"!intent/**"`, `"docs/reference/**"`, in that order. Correct the comment that says nothing reads `docs/`.
- New `tools/tests/unit/test_ci_paths.py` holds both triggers to that list and order.

## Done when

- The new cases in `test_affected.py` pass and the earlier cases are unchanged.
- Both triggers in `ci.yml` have the four `paths` entries in the order above, and `test_ci_paths.py` fails if the order or an entry changes.
- The comment in `ci.yml` no longer says nothing reads `docs/`.
- The pull request shows `just test` selecting `steg` and failing after a hand edit of `docs/reference/api.md`.
- `just check` passes.
