---
kind: plan
---
# Plan: A much better way to run targetted tests

## Files that change

- justfile
- tools/pyproject.toml
- tools/src/steg_tools/affected.py
- tools/src/steg_tools/check_affected.py (new)
- tools/tests/unit/test_affected.py
- tools/tests/unit/test_check_affected.py (new)
- tools/tests/adapter/test_affected_real_workspace.py
- .claude/rules/testing-rust.md
- .claude/rules/tools.md

## Order of work

### Step 1: A recipe to run one named test through the quiet wrapper
- delivers: R6, R7

A new `test-one` recipe in `justfile`, with the same shape as every other compiling recipe there (`test`, `check-packages`): depends on `zig-deps-seeded`, exports `ZIG` the same conditional way, and runs `{{quiet}} "test ({{package}}, {{filter}})" -- cargo test -p {{package}} {{filter}}`, where `package` and `filter` are the recipe's own positional parameters (`test-one package filter:`). No extra feature flags - deliberately the same invocation shape `test` and `check-packages` already use, which is what R7 depends on. No Python or test-file change: this step is `justfile` alone.

This step needs nothing from any other step and can be built today.

### Step 2: The selector closes the member-manifest gap, proven for every kind of change
- delivers: R1, R4

`tools/src/steg_tools/affected.py`: `is_global` gains a second condition - a path whose `PurePosixPath(path).name == "Cargo.toml"` is global, alongside the existing `path in GLOBAL_FILES`/`path.startswith(GLOBAL_FOLDERS)` check. The `touched = frozenset(...)` line inside `selection()` is pulled out into its own function, `touched_crates(changed_files, crates) -> frozenset[str]`, with `selection()` calling it exactly as it computes the same value today - `selection()`'s own behaviour does not change, it is only given a name Step 3 can call too.

`tools/tests/unit/test_affected.py`: a new parametrized case, `(("crates/kernel/Cargo.toml",), "all")`, run first against the unfixed `is_global` to confirm it fails (today it would give `-p steg-app -p steg-kernel -p steg-server`, not `all`), then against the fix.

`tools/tests/adapter/test_affected_real_workspace.py`: the same shape of case against this repository's real crate graph - `selection(("crates/app/Cargo.toml",), crates) == "all"` - run the same way, failing first.

### Step 3: The scoped recipe, each step declaring its own inputs, the document-only case, and the scoped run's own banner and skip lines
- delivers: R3, R5, R9

This step delivers only the scoped half of R9 (the banner and skip lines); Step 4 delivers the rest (the full run's own gate-evidence line and the guidance update).

`tools/src/steg_tools/check_affected.py` (new): a thin entrypoint, the same shape `affected.py`'s own `main()` already is relative to `selection()` - the logic it calls stays in `affected.py`; this file only reads the diff and `cargo metadata` (through `workspace.py`, as every other tool does) and prints what it decided. It calls `selection()` for the crate-based steps (`check-packages`, `lint`) and two small, equally pure additions in `affected.py`:

- `runs_for_prefixes(changed_files, prefixes, crates) -> bool`: `True` if `is_global` fires for any changed file, or any changed file starts with one of `prefixes`. Used for `check-architecture` (`prefixes={"architecture/"}`).
- The UI family (`check-design`, `check-foundations`, `check-foundations-public-surface`, `check-ui-levels`, `check-ui-colours`) runs when `is_global` fires, or `"steg-ui" in touched_crates(changed_files, crates)` (Step 2) - deliberately the *direct* touched set, not `selection()`'s own dependents-expanded one, since a change under `crates/app/` must not re-run these (nothing there is `steg-ui`'s own content) even though `steg-app` depends on `steg-ui` and so appears in `selection()`'s string.
- `check-shipped-features`, `check-boundaries`, `check-recipes`, `test-tools`: no new function - each runs exactly when `selection()` returns `"all"`, since every one of their own inputs (R3, as written in the spec) is already a global file or folder.

`steg-check-affected` prints a small, fixed set of lines (`CRATES=...`, `UI=yes|no`, `ARCHITECTURE=yes|no`) the `justfile`'s new `check-affected` recipe reads with `eval "$(...)"`, the same division of labour `test` already has between `{{affected}}`'s print and its own `case`. `tools/pyproject.toml` gains the `steg-check-affected = "steg_tools.check_affected:main"` entry, next to `steg-affected`.

`check-affected`'s own recipe body: prints R9's banner line first (`scoped check — <git rev-parse HEAD> — not gate evidence`), then, for each of the steps above, either invokes it (`just check-packages`, `just lint`, …) when selected, or prints a skip line in the shape the `justfile` already uses elsewhere (`test`'s own `echo "skip tests: this change touches no crate"`) naming the reason (`"skip lint: this change touches no crate crates/kernel steg-kernel depends on"` or similar - exact wording is this step's own to write, following the existing idiom, not a new one).

`tools/tests/unit/test_check_affected.py` (new): a table of plain-data cases for `runs_for_prefixes` and the UI-family rule, parametrized the same way `test_affected.py` is, including the document-only case (nothing global, nothing under `crates/ui/` or `architecture/` - both `False`) that R5 needs.

### Step 4: The full run's own gate-evidence line, and the guidance that points builders at it
- delivers: R2, R9

This step delivers the rest of R9 (Step 3 delivers its scoped half): the full run's own gate-evidence line and the guidance update that points builders and reviewers at it.

Before writing the recipe body: a disposable scratch `justfile` in the scratchpad, two recipes (`a` that exits 1, `b: a` with an `echo` body), run once with `just --justfile <scratch> b` - confirmed to print nothing from `b`'s own body and exit non-zero, proving the dependency-chain-stops-on-failure semantics R9 relies on before `check`'s own body is written to depend on it. This is a throwaway file outside the repository, not a change this step commits.

`justfile`: `check`'s own recipe, today only a list of prerequisites with no body, gains one line - `@echo "ok      check (full, $(git rev-parse HEAD))"` - reached only when every prerequisite has already exited zero. R2 itself needs no file change: `check`'s own prerequisite list is not edited, confirmed by comparing `just --dump --dump-format json`'s own `recipes.check.dependencies` before and after this step - the same fifteen names (`check-fmt`, `lint`, `check-boundaries`, `check-shipped-features`, `check-foundations`, `check-foundations-public-surface`, `check-design`, `deny`, `test`, `check-packages`, `test-tools`, `check-architecture`, `check-recipes`, `check-ui-levels`, `check-ui-colours`), in the same order.

`.claude/rules/testing-rust.md`: line 33's "`just check` is what a change must pass before it is called done" becomes two sentences - the scoped recipe (`check-affected`) is what a builder runs while working, and `just check`, the full run, is still what a change must pass before it is called done, run once at the final commit, with the evidence posted on the pull request being that one line, not a scoped run's output.

### Step 5: R8 as a documented rule, not as code
- delivers: R8

`.claude/rules/tools.md` gains one bullet, beside its existing ones on this same file set: a full run's own failure at a step a scoped run on the same diff had skipped is a defect in the selector (`tools/src/steg_tools/affected.py`), not a cost of scoping or a reason to retry - fixed by adding the missed diff shape as a new case to its test tables (Step 2's own tables) before the scoped mode is trusted again for that kind of change. Nothing else to build: this is a process rule for whoever finds the gap, the same way this file's other bullets ("never loosen one to make a change pass") have no code behind them either, and the review skill, not a mechanism, is what holds it.

## Risks

- **Step 3 is the riskiest.** It is the only step combining two different scope mechanisms (the crate graph for `check-packages`/`lint`, flat path prefixes for the UI family and `check-architecture`) in one new tool, and it is where a wrong guess about one tool's real inputs would first show up - silently, as a skip that should have been a run, since nothing but Step 5's documented rule (R8) and an eventual full-run surprise would catch it.
- **A scoped pass gives false confidence.** R9's banner makes the mode visible, but nothing stops a builder from reading only the `ok`/`FAILED` lines and acting as if a clean scoped run were the gate. The reworded `testing-rust.md` line (Step 4) is the mitigation; it is advisory, like the rest of that file, not enforced by a check.
- **A builder or reviewer quotes the wrong line as gate evidence.** R9 makes the full run's own line impossible for a scoped run to produce, but nothing stops someone from pasting a scoped run's `ok lint (scoped: …)` line into a pull request comment and calling it the gate - the same advisory gap as above, not a mechanical one.
- **The selector itself is the single point of failure for every skip decision**, both the crate graph (Step 2) and Step 3's new prefix rules. The adapter tests prove it against this repository's real graph today; they say nothing about a future change this plan cannot see - a seventh crate, a new vendored folder, a UI tool that starts reading outside `crates/ui/`. R8 (Step 5) is the stated recovery, not a prevention.
- **C1, C2, C3** (the spec's own areas of concern) are inherited unchanged: C1 (a shared build cache) and C2 (Q3's number, held provisionally) are Bruk's to confirm or overturn and this plan builds nothing toward C1; C3 (why `lint`'s fingerprint differs) is addressed below.

**C3, recommended:** not worth a dedicated investigation step now. R7 already ships with the cost stated rather than removed, and tracing the exact cargo mechanism would mean comparing builds step by step, which this task is bound against doing more than one small build at a time for anyway. Revisit only if a builder sees R7's own stated boundary - "warm" means `test`, `check-packages`, or `test-one` itself, not `lint` alone - turn out wrong in practice.

## Proof

- **R1**: reading `check_affected.py` (Step 3) shows every scope decision calls into `affected.py`'s `selection()`, `touched_crates()`, `is_global`, or `runs_for_prefixes()` - no second, parallel reading of the diff anywhere in the new file or the `justfile`.
- **R2**: `just --dump --dump-format json | jq '.recipes.check.dependencies'`, run before Step 4 and again after, prints the identical list.
- **R3**: on a scratch branch, four real diffs, each run through `just check-affected` and read: a document-only change under `intent/` (everything skipped, each with its reason); a change confined to `crates/kernel` (`check-packages`/`lint` scoped to `-p steg-kernel -p steg-server -p steg`, the UI family and `check-architecture` skipped); a change under `crates/ui/src/` (the UI family runs, `check-packages`/`lint` scoped to `-p steg-ui -p steg-app`, `check-architecture` skipped); a change under `architecture/` (only `check-architecture` runs).
- **R4**: `tools/tests/unit/test_affected.py`'s and `tools/tests/adapter/test_affected_real_workspace.py`'s new cases (Step 2), each shown failing against the unfixed `is_global` before the fix, passing after.
- **R5**: the document-only case in R3's own scratch-branch demonstration - `check-packages` and `lint` both print a skip line, no `ok`/`FAILED` line for either.
- **R6**: a real, bounded run of `just test-one steg-kernel <an existing test name>` on this machine, its `.quiet/` log shown, confirming it went through the slot limiter and the timeout bound the same as any other compiling recipe.
- **R7**: the same run as R6's proof, run immediately after `just test` or `just check-packages` has already built that crate this session, completing in the sub-second/about-a-second range the intent measured - one small, already-necessary run, not a re-measurement exercise.
- **R8**: `.claude/rules/tools.md`'s new bullet (Step 5), read back to confirm its wording.
- **R9**: the scratch-`justfile` verification in Step 4 for the semantics it depends on; the banner and skip lines are visible in R3's own scratch-branch demonstration; the full run's own gate-evidence line is seen the next time this task's own pull request is carried through its required `just check` gate run - no extra full run is needed solely to prove it.
