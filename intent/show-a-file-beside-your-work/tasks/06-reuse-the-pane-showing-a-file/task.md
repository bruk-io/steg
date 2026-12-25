---
kind: task
step: 4
delivers: [R2, R7, R8, R19]
depends: [04-start-an-ended-viewer-again, 05-show-a-file-in-a-new-tab]
size: 3
---
# Task: Showing a file already shown in the tab reuses its pane

## What to build

Plan step 4, second piece: reuse (R7, and R8 through `pane split --file`).

Add the `--reuse`/`--no-reuse` switch to `pane.split` (`crates/sdk/src/description/methods/pane.rs`), on by default. Under the server's one lock, take the first pane of the target's tab, in `Tab::panes` order, whose `viewing` is the same canonical path. A running one is returned untouched (place, scroll position and label). An ended one is started again in the same pane, keeping identifier and place, with the handle this request already checked before the lock (the second half of task 04). Finding and making happen under one lock acquisition, so two requests at once make one pane. With `--focus` the reused pane and its tab become current; without it nothing moves. `--tab` always makes a new tab. The server refuses `reuse` without `file` with status 2 (R19).

## Done when

- `cli_show_file.rs`: the same path, a symlink to it and a `..` path each print the first pane's identifier and make no pane.
- `cli_show_file.rs`: the same file in another tab, `--no-reuse` and `--tab` each make a new pane; with two panes of the tab showing it, the first in tab order is printed.
- A test makes two requests at once and finds one pane.
- `cli_show_file.rs`: after `q` and exit, showing the file again shows it in the same identifier and place.
- A reuse without `--focus` changes neither current pane nor tab (R3).
- `cli_show_file.rs`: `--reuse` or `--no-reuse` without `--file` exits 2 with the tree unchanged.
- `just check` passes.
