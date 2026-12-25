---
kind: task
step: 6
delivers: [R10]
depends: [06-config-sets-keys]
size: 2
---
# Task: The palette says the bindings were not loaded

## What to build

Plan step 6 (R10). The row and its error come from `keep-settings-in-a-python-config`'s R23 (its plan step 7), which must be on `main`: the "Settings: Open the config file" row says the file has an error, and Return opens it.

- The server puts the first binding error, with no line number, where that report reads it.
- That row must show a report with no line. Change `crates/app/src/palette.rs` and `window.rs` only where that step's row assumes a line.
- Nothing else in the window reports it, and no new surface is added (spec C4: the design draws no report of a bad binding).

The plan says this work does not start before `keep-settings-in-a-python-config` is built (spec C5), unless the owner says otherwise. Read `intent/bind-your-own-keys/spec.md` and `plan.md` for the requirements named here.

## Done when

- `window.rs` tests: a window open when the load fails, and one attached afterwards, both show the row with the first binding error and no line number, until a load succeeds.
- The pull request carries an image of the row.
- `just check` passes.
