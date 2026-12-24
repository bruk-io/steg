---
kind: spec
---
# Spec: A much better way to run targetted tests

## Requirements

### R1: A scoped run and the full run share one definition of what a diff can affect

The crate-reverse-dependency selector in `tools/src/steg_tools/affected.py` (today `selection`, used only by `test`) is the one function that decides scope. Every step this spec scopes - the crate-based steps (`check-packages`, `lint`) and the non-crate steps named in R3 - calls this one function, or the same function extended with the non-crate rules R3 and R4 add, rather than inventing its own diff logic. No step decides scope by a separate, parallel reading of the diff.

### R2: The merge gate stays the full, unscoped `just check`

`just check` keeps checking exactly what it checks today, with no step narrowed: `check-packages` keeps building and testing all six crates alone (no `--workspace` feature unification) plus its four feature-gated reruns (`steg-sdk`'s runs its whole suite; the three of `steg-server`, and `steg`'s, name the test files that need the feature, the rest having already run without it), and `lint` keeps running `cargo clippy --workspace --all-targets --all-features`, whatever the diff is. This is not kept out of caution alone: `check-packages`'s own comment in the `justfile` and `.claude/rules/architecture.md` both say why it builds every package alone regardless of what changed - it is how doc-16 R105 and R110 (the kernel and sdk doing no I/O, and a boundary a program can check being checked by the repository's check rather than left to a rule) are actually enforced; a kernel change that only compiles because some *other* workspace member turned a feature on in the same `--workspace` build would pass silently otherwise. `lint`'s `--all-features` is the same shape of protection for R103 (the sdk's `local-socket` feature): a plain, default-feature build never compiles that code at all, so nothing would ever lint it. Both stay unscoped, verbatim, at the gate.

`.asdlc/checks` keeps naming `just check`, unedited. The merge gate is this intent's full, unscoped run by construction - no new coordination is needed to satisfy intent constraint 2.

### R3: A new recipe is the scoped mode, and every step it runs declares its own inputs

A new recipe (the plan names it; `check-affected` fits `tools/src/steg_tools/recipes.py`'s allowed verbs) runs the same steps `just check` runs, each narrowed to R1's shared scope: a step runs only when the diff touches one of its own declared inputs, or a file R4 says falls back to "all". Read at each tool's own source (not guessed):

- `check-packages`, `lint`: scoped by crate, using `selection()`'s existing reverse-dependency walk (`with_dependents`) - exactly as `test` already does.
- `check-design`, `check-foundations`, `check-foundations-public-surface`, `check-ui-levels`, `check-ui-colours`: every one of these reads only `crates/ui/design/`, `crates/ui/src/`, or `crates/ui/gallery/` (`tools/src/steg_tools/design_pages.py`, `foundations_generate.py`, `foundations_public_surface.py`, `ui_levels.py`, `ui_colours.py`, each read at its own docstring) - the same folder the crate-based steps already treat as `steg-ui`'s own. They are scoped together: a diff touching nothing under `crates/ui/` skips all five.
- `check-architecture`: reads only `architecture/` (doc-16 R108). Scoped to that folder.
- `check-shipped-features`, `check-boundaries`: each reads every workspace member's own `Cargo.toml` (`shipped_features.py`'s own docstring: "every workspace member is watched, not a fixed pair of names"; `boundaries.py` reads `cargo metadata`). Scoped by R4's new member-manifest rule, below - in practice, both run whenever R4 selects "all" and are skipped otherwise.
- `check-recipes`: reads the `justfile` itself, already a global file (R4). Scoped by R4 alone.
- `test-tools`: reads `tools/`, already a global folder (R4). Scoped by R4 alone.
- `check-fmt`, `deny`: not scoped - both already run in well under a second regardless of the diff (format metadata and licence metadata, no compiling), so narrowing them buys nothing measurable.

This is never read from `.asdlc/checks` and never gates a merge; it is for work in progress.

### R4: The scope definition is proven sound, including every case that must select everything

`is_global`/`GLOBAL_FILES`/`GLOBAL_FOLDERS` in `tools/src/steg_tools/affected.py` already fall back to "run everything" for: the root `Cargo.toml`, `Cargo.lock`, the toolchain pin (`rust-toolchain`/`rust-toolchain.toml`), `deny.toml`, `boundaries.toml`, the `justfile`, `mise.toml`, and the folders `.cargo/`, `tools/`, `third_party/` (the vendored engine). `tools/tests/unit/test_affected.py` and `tools/tests/adapter/test_affected_real_workspace.py` already prove most of these, against made-up data and against this repository's real crate graph respectively.

One gap, found by reading `is_global` against doc-16 R105/R110's own reasoning rather than assumed: only the *root* `Cargo.toml` falls back to "all" today. A workspace member's own manifest - `crates/kernel/Cargo.toml`, say - is owned by that one crate (`owner()`'s longest-prefix match), so today a change there selects only that crate and its dependents, not "all". That is exactly the shape of change `check-packages`'s isolation build exists to catch (a member's manifest turning a feature on that changes what `--workspace --all-features` unifies elsewhere), so this spec adds a rule: any file named `Cargo.toml`, anywhere under the workspace, falls back to "all" - closing the gap.

Each kind of change gets its own test case, added to the existing tables rather than a new ad-hoc check: a change under one crate (selects itself and its dependents, already proven), a change to the root `Cargo.toml` (all, already proven), a change to a workspace member's own `Cargo.toml` (all, the new case), a change to `Cargo.lock`/the toolchain pin/`deny.toml`/`boundaries.toml`/`mise.toml`/the `justfile` (all, already proven), a change under `third_party/` or `tools/` (all, already proven), and a document-only change under `intent/`/`docs/` (none, already proven).

### R5: A scoped run of a document-only diff runs no crate build, test, or clippy invocation at all

Not only `test`'s own `none` (already true today): `check-packages` and `lint`, run through the scoped recipe, also select nothing to build when the diff touches no crate and no R4 fallback file - sharpening the intent's own second proposed outcome, which named exactly this gap.

### R6: A supported recipe runs one named test, or one test file, in one crate

A new recipe (the plan names it; `test-one` fits the allowed verbs) takes a crate and a test filter and runs `cargo test -p <crate> <filter>` through `{{quiet}}`, the same way every other compiling recipe in the `justfile` does: seeded first (`zig-deps-seeded`), the conditional `ZIG` export, `STEG_CHECK_SLOTS`'s slot limit, `STEG_QUIET_TIMEOUT_S`'s bound, and a log under `.quiet/`. This closes the gap the intent measured: today a builder runs bare `cargo test -p <crate> <name>`, which goes around `steg-quiet` entirely and gets none of that.

### R7: A named test, on an already-built tree, runs in seconds - and the one case that does not is named, not hidden

Measured in the intent (not re-measured here, per this task's own bound on building): after `just test` or `just check-packages` has built a crate - both build it with no extra features - R6's recipe, run against the same crate with no file changed, completes in under a second; after one file in that crate changes, it completes in about a second, recompiling only that crate. This holds because R6's own invocation (`cargo test -p <crate> <filter>`, no extra features) is feature-set-identical to `check-packages`'s plain per-package build and to `test`'s own `cargo test $selection` - the same cargo build, the same fingerprint, whichever of the three warmed the crate last.

The one case that does not hold, named rather than papered over: a tree warmed *only* by `just lint` (`--all-features`) is a separate fingerprint family from all three above (plain features); the intent measured this directly - thirty-two seconds and a recompile of `steg-kernel` and the vendored `ghostty-vt`/`ghostty-vt-sys` crates it links, on a tree where `just check` had just finished with nothing changed since. This spec does not remove that mismatch - doing so would mean understanding exactly why cargo's fingerprint for the `--all-features` build and the plain build differ for a crate that declares no extra features of its own, which this spec has not established (see C3) - so it states the cost instead: "warm", for R6's own guarantee, means warmed by `test`, `check-packages`, or R6's own recipe; a tree touched only by `lint` is not guaranteed warm for R6, and a builder who only ran `lint` should expect R6's first run on that crate to pay a full build.

### R8: A full-run failure a scoped run did not predict is a defect in the selector, fixed at its source

When the full run fails at a step a scoped run on the same diff had skipped, that is read as a defect in R1's scope function, not re-run, retried, or accepted as a cost of scoping. It is fixed by adding the diff shape that was missed as a new case to `tools/src/steg_tools/affected.py`'s own test tables (R4), confirming the fix against that case, before the scoped mode is trusted again for that kind of change.

### R9: A result always names which run produced it, and only the full run's own line is gate evidence

- The scoped recipe's own output, and its log under `.quiet/`, state plainly that the run was scoped: a banner line naming it scoped and the commit it ran at, then, for every step it touches, either that step's ordinary `ok`/`FAILED` line or a skip, named with its own reason. A skip reuses the shape the `justfile` already prints today, not a new one invented for this - `test`'s own `echo "skip tests: this change touches no crate"` is the existing idiom; a skipped `lint` or `check-packages` prints the same shape, naming what R1's scope found untouched.
- The full run (`just check`) states plainly that it is the full run: once every one of its own prerequisite recipes has exited zero - which, by `just`'s own dependency semantics, only happens when every one of them actually passed, since a failed prerequisite stops the chain before anything later, including `check`'s own body, runs - its own recipe body (today empty; `check` is only a list of prerequisites) prints one line naming the commit it ran at. That line, and only that line, is what a builder or reviewer quotes as merge-gate evidence: no scoped recipe ever prints it, and it is unreachable on a failed or partial run, so a scoped pass, or a failed full run, can never be pasted as the gate by mistake.
- `.claude/rules/testing-rust.md`'s own guidance to Rust builders is updated in the same change. Checked at its source: line 33 today reads "`just check` is what a change must pass before it is called done," the sentence immediately after its guidance on `just test-all` and saying so in the evidence - the passage this intent's own evidence guidance lives in. It is reworded to say the scoped recipe is what a builder runs while working, and `just check`, the full run, is what a change must still pass before it is called done, run once at the final commit; the evidence posted on the pull request for that is R9's own full-run line, not a scoped run's output.

## Design

Three files carry this: `tools/src/steg_tools/affected.py` (R1, R4: the member-manifest fallback, and exposing the non-crate scope rules R3 names, alongside the existing crate-based `selection()`), `justfile` (R2 unchanged; R3's new scoped recipe, printing R9's banner and skip lines; R6's new named-test recipe; R9's one-line addition to `check`'s own recipe body), and `.claude/rules/testing-rust.md` (R9's reworded line 33). `tools/tests/unit/test_affected.py` and `tools/tests/adapter/test_affected_real_workspace.py` gain the new cases R4 and R8 need; a new or extended test file covers the non-crate scope rules R3 adds, following `.claude/rules/testing-python.md` (a pure decision function, tested with plain data in `tools/tests/unit/`, proved against the real workspace in `tools/tests/adapter/`).

Every new recipe sends its own steps' output through `{{quiet}}` (`.claude/rules/tools.md`) and is named with a verb already on `tools/src/steg_tools/recipes.py`'s allowed list (`check`, `test`), so `check-recipes` needs no change. No change reaches `.asdlc/checks`, the CI workflow's own two `just check`/`just test-all` steps, or any existing recipe's own meaning when it is not given the new scope.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| No check the gate runs today is weakened, skipped for a diff it could in fact affect, or made to check less than it does now. | R2: the gate stays the full, unscoped `just check`, byte for byte. |
| Nothing merges without the full set of checks having passed at the head at least once. | R2: `.asdlc/checks` keeps naming `just check`, unscoped, as the gate asdlc reads from `main`. R9: only a full run, finished at that head, can print the line quoted as its evidence. |
| No number in the proposed outcome above is held as a requirement until the requester has confirmed or changed it (see Q3). | Not met in full - see C2. R7 holds a number against this constraint on this task's own explicit instruction to do so for now; Bruk has not confirmed it. |

## Open questions from intent

### Q1: Is a shared build cache across the worktrees on this machine acceptable, given the disk it would need?
- answer: carried

Not answered by Bruk. Carried to C1, with findings and a recommendation, not built as a requirement - per this task's own instruction, since this spec has not shown it safe for several agents building at once.

### Q2: May the gate skip a step that a given diff cannot affect, or does "no weakening" rule that out too?
- answer: answered

Answered by Bruk, 2026-12-22, relayed to this spec by the orchestrator (not read in any file in this repository): "Yes scoped to what a change affects makes sense." R3 and R5 scope `check-packages` and `lint` to what a diff can affect in the *scoped* run; R2 keeps the *gate* (the unscoped `just check` `.asdlc/checks` names) running everything, whatever changed - matching Bruk's own answer that scoping is about what a given run checks, not about weakening the gate.

### Q3: Is "about a second" on a warm tree the number to hold this to, or does the requester want something looser or tighter?
- answer: carried

Not answered by Bruk. The orchestrator, standing in for him, decided for now (relayed to this spec, not read in any file in this repository): one named test, after a one-file change, on a tree that has already been built once by any recipe, runs in seconds - and that the fingerprint mismatch found while measuring this is part of the problem to fix, not only a wrinkle. R7 holds this number, narrowed to "built by `test`, `check-packages`, or R6's own recipe" rather than "any recipe" (see R7 and C3), and is marked in the constraint table above as not fully meeting intent constraint 3. Carried to C2 for Bruk to confirm or overturn.

## Areas of concern

### C1: A shared cache for compiled output across worktrees (Q1) - not shown safe, not built here
- owner: Bruk Habtu

What cargo itself offers: pointing several worktrees' `CARGO_TARGET_DIR` at one shared directory. Cargo's own build-directory locking (its `flock`-based lock, documented in its own source and reported by its users) serializes concurrent cargo invocations that share one target directory - not corrupting, but queuing one behind the other at a finer grain than `STEG_CHECK_SLOTS` already does. This spec has not measured how much that costs on top of the slot limiter, which assumes two heavy steps *can* run side by side.

A second, repository-specific risk, read at `.cargo/config.toml`'s own source: `GHOSTTY_SOURCE_DIR` and `ZIG_GLOBAL_CACHE_DIR` are declared `relative = true` there, resolved against each worktree's own absolute path at build time. Sharing one `target/` across worktrees would not obviously make the vendored Zig engine's own build cache hit across worktrees even once shared, since the environment `ghostty-vt-sys`'s build script sees still differs by worktree - this is a reading of the config file, not a measurement.

`sccache`, which needs no shared target directory: it wraps `rustc` itself (`RUSTC_WRAPPER`) and caches by `rustc`'s own inputs, shared across whatever points at the same cache regardless of which `target/` each build uses - so it would not disturb `STEG_CHECK_SLOTS`'s own assumption that each worktree's heavy step is otherwise independent. By its own documentation, it cannot cache a crate whose build invokes the system linker directly (`bin`, `dylib`, `cdylib` crate types) - so the final link of `steg`, `steg-app`, and every test binary is never shared, only the library crates compiled along the way - and it needs its own disk budget (10 GB by default, `SCCACHE_CACHE_SIZE` to change it).

The lean, not a decision: `sccache` over a shared `CARGO_TARGET_DIR`, because it avoids cargo's own build-directory lock entirely and the relative-path risk above is specific to sharing a target directory, not to `sccache`. Not built by this spec: this reading, not a measurement on this machine, is what this spec has to offer, and the orchestrator's own earlier lean ("provided one agent's build cannot corrupt or invalidate another's") is not yet shown true or false for either option under several agents building at once.

### C2: Q3's number is the orchestrator's own stand-in, not Bruk's, and intent constraint 3 says it should not be a requirement yet
- owner: Bruk Habtu

R7 holds a number intent constraint 3 says should not be held as a requirement until Bruk confirms or changes it. This spec holds it anyway, on this task's own explicit instruction that Q1 and Q3 are "decided for now by the orchestrator standing in for the owner, to be marked as that and as his to overturn." The conflict is real, not resolved: either R7 is overturned (and this spec loses a checkable number for the warm-tree case until Bruk gives one), or intent constraint 3 is read as not applying to a number the orchestrator supplies on Bruk's behalf while this work is in flight. This spec does not choose between those two readings; it names the number, names it as provisional, and leaves the choice to Bruk.

### C3: The exact cause of the fingerprint mismatch R7 names is not established
- owner: Bruk Habtu

The intent measured that a tree touched only by `lint`'s `--all-features` build does not leave a plain `cargo test` build of the same crate warm, even though neither `steg-kernel` nor its dependents declare an extra feature of their own. This spec accepts that as a measured fact (R7) but has not traced *why* cargo's own fingerprint differs there, because doing so would need a build-by-build comparison this task's own bound on building (at most one small build at a time, no full `just check`) does not allow. Whether the mismatch is removable - by changing the order recipes run in, by making R6's recipe always pass the same features `lint` does, or by something else - is open; R7 states its cost instead of removing it, and the plan should decide whether to spend the time to trace it before building R6 and R7, or to accept the stated cost.
