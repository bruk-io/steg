---
kind: task
step: 2
delivers: [R15, R16, R22, R24, R25]
depends: [01-no-identifier-is-used-twice]
size: 3
---
# Task: A stopping server writes its layout to disk

## What to build

The first of two tasks for step 2 of `intent/restore-layout-after-restart/plan.md`: the arrangement, the file format and the write at a stop. The save after each change and the report of a failed save are the next task. Nothing reads the file back yet, except this task's own tests.

- `crates/kernel/src/restore.rs` (new): plain types for sessions (lasting key, label, colour, current tab), tabs (label, tree of splits with ratios, current and filled pane) and panes (label, generated name, folder), and `Tree::arrangement()` that reads them. No ids, commands, titles, statuses or output are in the types (R15). `Session` (`session.rs`) gains a lasting key drawn from the tree's `RandomIndex`. The folder is left empty; `05-signals-and-folders` fills it.
- `crates/server/src/saved.rs` (new): one format number, and load and save through `state_dir.rs`. Build and read the file as `serde_json::Value` by hand: `steg-server` may use `serde_json` and not `serde` (`boundaries.toml`), so add no dependency. Commit a format 1 fixture in its tests; it is never edited afterwards (R21).
- The socket's file name (`paths.rs`, from `01`) keys the layout file, so servers on different sockets never share one (R25).
- A stop: `Runtime::stop` (`crates/server/src/runtime/lifecycle.rs`) writes the arrangement before `force_end`, and nothing is written after it. Saved after the programs end, the layout would be empty.
- If `float-a-pane-above-the-splits` or `give-a-session-any-colour` is on `main`, their floating places and `custom_colour` are in these types.

A person can try: change splits and names, run `steg server stop --force`, then read the file.

## Done when

- After `steg server stop --force` the file holds the sessions, tabs, splits and ratios, current and filled panes, labels, generated names and session colours as they were before the stop.
- A marker put in typed text, output, environment, title, status and a pane's command is nowhere in the state folder.
- Two servers on two sockets write two files.
- A committed format 1 fixture loads, and saving then loading gives the same arrangement.
- A write with a failure injected at each stage leaves the old file.
- `just check` passes.
