---
kind: task
step: 4
delivers: [R2, R7, R8, R19]
depends: [03-show-a-text-file]
size: 2
---
# Task: pane split --file --tab shows a file in a new tab

## What to build

Plan step 4, first of two pieces: the new tab (R2). Reuse is task 06. The step is split because the two are separate work, each tried on its own.

Add the `--tab` switch to `pane.split` (`crates/sdk/src/description/methods/pane.rs`). `--tab` uses `Tree::new_tab` in the target pane's session, keeps the current tab unless `--focus`, and emits `tab.created` and `pane.created`; `rollback_mint` (`crates/server/src/runtime/start.rs`) closes the tab when the start fails. The server refuses `tab` with `direction`, and `tab` without `file`, with status 2 (R19). See `crates/server/src/dispatch/pane.rs`, `runtime/mod.rs` and `crates/steg/src/cli/show_file.rs`. Note that task 03 defaults `direction` to right when `file` is given: that default must not make `--tab` alone look like a mix.

## Done when

- `cli_show_file.rs`: `pane split --file --tab` prints an identifier of a pane in a new tab of the same session that holds only that pane.
- `runtime/start.rs` unit tests: the current tab and pane are unchanged without `--focus` and move to the new pane with it.
- A failed start leaves no tab behind.
- `cli_show_file.rs`: `--tab` with `--direction`, and `--tab` without `--file`, exit 2 with the tree unchanged.
- `just check` passes.
