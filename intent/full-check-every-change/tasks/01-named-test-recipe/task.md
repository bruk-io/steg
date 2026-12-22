---
kind: task
step: 1
delivers: [R6, R7]
size: 1
---
# Task: A recipe to run one named test through the quiet wrapper

## What to build

Plan step 1. A new `test-one` recipe in `justfile`, taking two positional parameters, `package` and `filter` (`test-one package filter:`). Its own shape matches every other compiling recipe already there (`test`, `check-packages`): it depends on `zig-deps-seeded`, exports `ZIG` the same conditional way those do, and its body runs `{{quiet}} "test ({{package}}, {{filter}})" -- cargo test -p {{package}} {{filter}}` - no extra feature flags, deliberately the same invocation shape `test` and `check-packages` already use (R7 depends on this later, once R1/R4/R3 land, but nothing here needs them). This task touches `justfile` alone: no Python file, no test file, no other recipe.

Before writing code: check this text against `main` as it stands and report any prescription the code has made wrong, or any proof below that cannot fail, rather than building around it.

Standing facts: local checks are the merge gate - one full `just check`, at this task's own final commit, on an untouched tree, is what its pull request shows passing, not a scoped run (the scoped recipe does not exist yet; even once it does, a later task's own diff to `tools/` or `justfile` always selects "all" - see that task's own note). This task's own diff touches `justfile`, a file `tools/src/steg_tools/affected.py`'s `is_global` already treats as global, so `just show-affected` already answers `all` for it; there is no scoped-run speed benefit to be had building this task, and the gate is the full run regardless. A departure in how something here is proved is recorded on this task's own pull request, under its own heading, when it is made, not at the end.

## Done when

- `just test-one steg-kernel <an existing test's full name>` exits 0; its own log exists under `.quiet/`; both are posted on the pull request.
- The negative control: with an uncommitted, reverted-before-anything-else-is-touched scratch edit that breaks that same test, the same command prints `FAILED` and exits non-zero, for that reason (not a typo or a missing import) - posted on the pull request, then the edit is reverted and the passing run above is re-posted at the clean commit.
- Reading `steg_tools.quiet._HEAVY_CARGO_SUBCOMMANDS` and `justfile`'s own `test`/`check-packages` confirms `test-one`'s `cargo test` invocation takes a `STEG_CHECK_SLOTS` slot and the `STEG_QUIET_TIMEOUT_S` bound the same way theirs do - no new code needed to get this, only the same shape of invocation.
- `just check-recipes` still passes: `test-one`'s first word, `test`, is already on `tools/src/steg_tools/recipes.py`'s allowed list.
- Out of scope: wiring `test-one` into `check` or the scoped recipe (neither exists yet); any change under `tools/src/steg_tools/`.
