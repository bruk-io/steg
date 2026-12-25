---
kind: task
step: 1
delivers: [R10]
size: 2
---
# Task: just check runs the Python library's tests

## What to build

Read `intent/extend-steg-with-a-python-program/spec.md` for the requirements named here and `intent/extend-steg-with-a-python-program/plan.md` for the step.

**Must be on `main`, built, first** (another intent's work; if it is not, stop and say so): `keep-settings-in-a-python-config`, built (`steg.Config` and `crates/server/src/config_file.rs`).

Plan step 1. This is the ground for R10 only; the library itself is task `07-library-client`.

- Make `python/pyproject.toml`, `python/tests/` and a `just test-python` recipe that `just check` runs.
- `python/steg/config.py` holds `steg.Config` from here on. `keep-settings-in-a-python-config` supplies that class from a program it feeds to Python: if its build left it anywhere else, move it here and have the evaluation read this file. There is one definition.
- `tools/src/steg_tools/affected.py` counts a change under `python/` as `steg-server`'s, so `steg-server` and what depends on it are selected. `read-reference-docs-for-the-cli-and-api` may already have added a table of folders that belong to a crate; if so add one entry to it.
- Add `python/` to the package table of `docs/spec/doc-16 - Spec-repository-architecture.md`.
- If any of these files exist already, change them and make no second one.

Try it: change a file under `python/` and run `just check`.

## Done when

- `just check` runs the tests under `python/tests/`, and a failing one fails it.
- A case in `tools/tests/unit/test_affected.py` shows a change under `python/` selects `steg-server` and its dependents.
- `steg.Config` is defined only in `python/steg/config.py`, and the config file still loads.
- doc-16's package table names `python/`.
- `just check` passes.
