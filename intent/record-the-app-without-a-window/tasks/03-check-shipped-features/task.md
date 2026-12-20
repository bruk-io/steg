---
kind: task
step: 3
delivers: [R12]
depends: [02-move-gpui]
size: 3
---
# Task: just check-shipped-features

## What to build

Plan step 3, delivering R12. Depends on task 02 (the GPUI move): the dev-dependency edge this task's negative control moves onto `[dependencies]` only exists once task 02's `headless_smoke` example is on `crates/app/Cargo.toml`.

New `tools/src/steg_tools/shipped_features.py`: reads `cargo metadata --no-deps` through `tools/src/steg_tools/workspace.py`'s existing `cargo_metadata` helper, finds `steg-app`'s and `steg-ui`'s own package entries, and fails if any *declared* dependency edge whose `kind` is `None` (normal) or `"build"` - never `"dev"` - names `test-support` in that edge's own `features` list. Write it as a plain function over the metadata dict, with no `cargo` call inside it, the same way `steg_tools.boundaries`'s own `feature_violations` is already written.

New `tools/tests/unit/test_shipped_features.py`: hand-built `cargo metadata` package dicts - a normal edge with the feature fails, the same edge moved to `kind: "dev"` passes, no edge at all passes.

Edit `tools/pyproject.toml`: add `steg-shipped-features = "steg_tools.shipped_features:main"` under `[project.scripts]`.

Edit `justfile`: add a `check-shipped-features` recipe (verb `check`, already on `steg-recipes`' allowed list - no change needed there), run through `{{quiet}}` the same way `check-boundaries` is, and add it to `check:`'s own recipe list.

**Negative control to record, at the final head, with task 02's own `headless_smoke` the only thing on the dev-dependency edge so far:** temporarily move `test-support` from `crates/app`'s `[dev-dependencies]` edge onto its `[dependencies]` edge, rerun `just check-shipped-features`, record the failure naming `gpui_platform` and the edge kind, revert, record the passing run again.

Standing limits on this task, as on every task in this intent: do not launch the app in a window; do not inject keyboard or mouse input; do not capture the screen or touch the clipboard; run project commands only through `just`, never cargo directly; never run Zig by hand or edit `third_party/`; never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `tools/tests/unit/test_shipped_features.py` passes under `just test-tools`.
- The negative control is recorded: the failing run naming `gpui_platform` and the edge kind, then the passing run after reverting.
- `just check` passes, with `check-shipped-features` shown running inside it (`grep -n check-shipped-features justfile` finds it in `check:`'s own recipe list).
- `asdlc document check --root <worktree>` and `asdlc branch check --root <worktree>` print nothing on this task's branch.
