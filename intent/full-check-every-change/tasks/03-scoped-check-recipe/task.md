---
kind: task
step: 3
delivers: [R3, R5, R9]
depends: [02-selector-manifest-fallback]
size: 5
---
# Task: The scoped recipe, each step declaring its own inputs, the document-only case, and the scoped run's own banner and skip lines

## What to build

Plan step 3. Sized 5: several moving parts land together (a new module, a new pure function in `affected.py`, a new recipe orchestrating skip/run decisions across nine existing `check-*` recipes plus `check-packages` and `lint`, a new script entry, and a new test file) with no single unknown among them, but enough of them at once to be the plan's largest step. Not split further: a partial version - the new module without the recipe, or the recipe without the module - decides or runs nothing a builder could use, so there is no independently useful slice smaller than the whole step.

Depends on task 02 (`02-selector-manifest-fallback`): this task calls `touched_crates()` and the fixed `is_global` that task adds.

In `tools/src/steg_tools/affected.py`: a new pure function, `runs_for_prefixes(changed_files: tuple[str, ...], prefixes: frozenset[str], crates: tuple[Crate, ...]) -> bool` - `True` when `is_global` fires for any changed file, or any changed file starts with one of `prefixes`.

A new file, `tools/src/steg_tools/check_affected.py`, the same thin shape `affected.py`'s own `main()` already is relative to `selection()`: it reads the diff and `cargo metadata` through `workspace.py` (as every other tool does), then decides, calling only functions in `affected.py`:

- the crate-based steps (`check-packages`, `lint`): `selection()`'s own string (`all`/`none`/`-p ...`).
- `check-architecture`: `runs_for_prefixes(changed, frozenset({"architecture/"}), crates)`.
- the UI family (`check-design`, `check-foundations`, `check-foundations-public-surface`, `check-ui-levels`, `check-ui-colours`, run or skipped together): `is_global` fires for any changed file, or `"steg-ui" in touched_crates(changed, crates)` - the *direct* touched set from task 02, not `selection()`'s own dependents-expanded one, since a change confined to `crates/app/` must not re-run these even though `steg-app` depends on `steg-ui` and so appears in `selection()`'s string.
- `check-shipped-features`, `check-boundaries`, `check-recipes`, `test-tools`: no new function - each runs exactly when `selection()` is `"all"`, since every one of their own real inputs is already a global file or folder (read at each tool's own docstring; see the spec's R3).

`main()` prints three lines in a fixed, small format the `justfile` can `eval`: `CRATES=<selection() string>`, `UI=yes|no`, `ARCHITECTURE=yes|no`. `tools/pyproject.toml` gains `steg-check-affected = "steg_tools.check_affected:main"`, beside `steg-affected`.

In `justfile`: a new `check-affected` recipe. Its body first prints R9's banner line (naming the commit via `git rev-parse HEAD`, and that this is a scoped run, not gate evidence), then, reading `steg-check-affected`'s output:

- for `test`: run `just test`, directly and unconditionally - not scoped by this task's own new logic, because it is already scoped, by the same `selection()` this task's other steps read. Read at the `justfile`'s own source: `test`'s `cargo test $selection` (or `cargo test --workspace` for `all`) is a different build shape from `check-packages`'s per-crate isolation loop (one package at a time, no sibling's features unified in) and from `lint`'s `--all-features` build - it is default features, unified across exactly the selected crates (or the whole workspace for `all`), which neither of the other two exercises. It is not redundant with `check-packages`: `test`'s own invocation is the one the spec's R3 cites by name as the existing precedent ("exactly as `test` already does") for how `check-packages` and `lint` should behave once scoped - R3's own bullet list is silent on `test` for that reason, not because it was left out, and this task's own `check-affected` simply includes it, unchanged, as one more of its orchestrated steps.
- for `check-packages`: when `CRATES` is `none`, skip with a reason, in the shape `test`'s own `echo "skip tests: this change touches no crate"` already uses; when `all`, run the existing unscoped loop; when a `-p ...` list, run the *same* per-package build/test/feature-gated-rerun steps for only the named crates - share that loop's body with `check-packages` (a bash function or an array both iterate over) rather than copying it, so the two can never drift apart; `check-packages`'s own unscoped recipe keeps behaving exactly as it does today (R2, untouched by this task).
- for `lint`: the same three-way branch, narrowing `cargo clippy --workspace --all-targets --all-features` to `cargo clippy $CRATES --all-targets --all-features` (keeping `--all-features` even when scoped - R3 scopes *which* crates lint sees, not what it checks on them).
- for `check-architecture`: run `just check-architecture` when `ARCHITECTURE=yes`, else skip with a reason naming `architecture/`.
- for the UI family: run all five when `UI=yes`, else skip each with a reason naming `crates/ui/`.
- for `check-shipped-features`, `check-boundaries`, `check-recipes`, `test-tools`: run when `CRATES=all`, else skip with a reason.
- `check-fmt`, `deny`: always run, unscoped (R3: already well under a second regardless of the diff).

That accounts for every one of `check`'s own fifteen steps: `test` (run as-is, already self-scoping), `check-packages` and `lint` (scoped by crate), `check-architecture` and the five-step UI family (scoped by folder), `check-shipped-features`/`check-boundaries`/`check-recipes`/`test-tools` (scoped to the `all` case), and `check-fmt`/`deny` (always run, unscoped) - nine distinct decisions covering all fifteen names, none left unaccounted for.

Tests: a new `tools/tests/unit/test_check_affected.py`, parametrized the same way `test_affected.py` is, covering: `runs_for_prefixes` (a path under `architecture/` - `True`; an unrelated path - `False`; a global file - `True`); the UI-family rule (a path under `crates/ui/src/` - `True`; a path confined to `crates/app/` - `False`); the document-only case (nothing global, nothing under `crates/ui/` or `architecture/` - both `False`, R5's case).

Before writing code: check this text against `main` as it stands and report any prescription the code has made wrong, or any proof below that cannot fail, rather than building around it.

Standing facts: local checks are the merge gate - one full `just check`, at this task's own final commit, on an untouched tree, is what its pull request shows passing, never this task's own new scoped recipe. This task's own diff touches `tools/` and `justfile`, both already global, so `just show-affected` already answers `all` for it - there is no scoped-run speed benefit this task can give its own build, and the gate is the full run regardless. A departure in how something here is proved is recorded on this task's own pull request, under its own heading, when it is made.

## Done when

- The `crates/app/`-versus-`crates/ui/src/` case in `tools/tests/unit/test_check_affected.py` is posted as a negative control: shown failing when the UI-family rule is written against `selection()`'s own dependents-expanded set instead of `touched_crates()` (a change confined to `crates/app/` would wrongly turn the UI family on, since `steg-app` depends on `steg-ui`), then passing once it reads `touched_crates()` directly.
- `uv run --project tools pytest -q tools/tests/unit/test_check_affected.py` exits 0, posted on the pull request.
- `just check-recipes` passes (`check-affected`'s own verb, `check`, is already allowed).
- Four real diffs, made on a scratch branch and each reverted before the next, are each run through `just check-affected` and posted on the pull request, read against R3's own table, naming `test`'s own line each time too: a document-only change under `intent/` (everything skipped, each with its reason, zero `cargo build`/`test`/`clippy` invocations, `test` itself printing its own existing `skip tests: this change touches no crate` - R5); a change confined to `crates/kernel/` (`test` and `check-packages`/`lint` all scoped to `-p steg-kernel -p steg-server -p steg`, the UI family and `check-architecture` skipped); a change under `crates/ui/src/` (`test` and the UI family run, `check-packages`/`lint` scoped to `-p steg-ui -p steg-app`, `check-architecture` skipped); a change under `architecture/` (`test` prints its own skip, only `check-architecture` runs).
- The banner line (R9) is the first line of every one of those four runs, naming the commit and that it is not gate evidence.
- Out of scope: `check`'s own recipe body and the full-run gate-evidence line (a later task); `.claude/rules/testing-rust.md` (a later task); `.claude/rules/tools.md`'s R8 bullet (a later task); any change to `check-packages`'s or `lint`'s own unscoped behaviour.
