---
kind: task
step: 2
delivers: [R1, R4]
size: 2
---
# Task: The selector closes the member-manifest gap, proven for every kind of change

## What to build

Plan step 2. In `tools/src/steg_tools/affected.py`:

- `is_global(path: str) -> bool` gains a second condition: a path whose `PurePosixPath(path).name == "Cargo.toml"` is global, alongside the existing `path in GLOBAL_FILES or path.startswith(GLOBAL_FOLDERS)`. This closes the gap where only the root `Cargo.toml` fell back to "all" - a workspace member's own manifest (`crates/kernel/Cargo.toml`, say) did not, even though it is exactly the shape of change `check-packages`'s per-package isolation build exists to catch (doc-16 R105/R110).
- The `touched = frozenset(name for path in changed_files if (name := owner(path, crates)) is not None)` line inside `selection()` is pulled out into its own function, `touched_crates(changed_files: tuple[str, ...], crates: tuple[Crate, ...]) -> frozenset[str]`, with `selection()` calling it in place of that line. `selection()`'s own behaviour does not change - this only gives the value a name the scoped recipe (a later task) will call too.

Tests: `tools/tests/unit/test_affected.py` gains a new row in `test_selection`'s parametrize table, `(("crates/kernel/Cargo.toml",), "all")`. `tools/tests/adapter/test_affected_real_workspace.py` gains the same shape of case against this repository's real crate graph, e.g. `selection(("crates/app/Cargo.toml",), crates) == "all"`.

Before writing code: check this text against `main` as it stands and report any prescription the code has made wrong, or any proof below that cannot fail, rather than building around it.

Standing facts: local checks are the merge gate - one full `just check`, at this task's own final commit, on an untouched tree, is what its pull request shows passing. This task's own diff is entirely under `tools/`, already global in `is_global` today, so `just show-affected` already answers `all` for it - there is no scoped-run speed benefit to be had building this task either, and the gate is the full run regardless. A departure in how something here is proved is recorded on this task's own pull request, under its own heading, when it is made.

## Done when

- The new row in `tools/tests/unit/test_affected.py` is shown failing first, against `is_global` before this task's fix (today it gives `-p steg-app -p steg-kernel -p steg-server`, not `all`) - the negative control, posted on the pull request - then passing after the fix, posted again.
- The new case in `tools/tests/adapter/test_affected_real_workspace.py` is shown the same way: failing against the unfixed `is_global`, then passing.
- `tools/tests/unit/test_affected.py`'s existing `test_selection` table (every row already there) still passes unchanged, proving `touched_crates`'s extraction did not change `selection()`'s own behaviour.
- `uv run --project tools pytest -q tools/tests/unit/test_affected.py tools/tests/adapter/test_affected_real_workspace.py` exits 0, posted on the pull request.
- Out of scope: the non-crate scope rules (`runs_for_prefixes`, the UI-family rule - a later task); any change to `justfile`.
