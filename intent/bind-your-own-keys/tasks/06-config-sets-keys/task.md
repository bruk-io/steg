---
kind: task
step: 5
delivers: [R1, R6, R7, R8, R9, R11]
depends: [02-action-list-command, 03-window-looks-keys-up]
size: 5
---
# Task: The config file sets the keys the server holds

## What to build

The server half of plan step 5: a config file's keys reach `action.list`. The window's re-read on a reload (R11) is task 07. The step is split there so that this half can be tried from the command line. It is a 5 because it goes through the Python loader, the load path, two methods' replies and a new event, on top of names that `keep-settings-in-a-python-config` decides. It is not split further, because a config whose keys load without their errors, warnings and event would break R9.

This needs `keep-settings-in-a-python-config` built through its step 3 (its load, `config check`, `config reload` and the record of a failed load). Those files are that intent's to create; add to them under whatever names it gave them.

- `steg.Config` gains one field, `keys`, a mapping from a name to a list of strings (the field's name is the plan's choice): in `python/steg/config.py` and in the reply `python/steg/load.py` writes. `crates/server/src/config_file.rs` reads it from that reply. A value of another shape is an error.
- The server runs the merge in `crates/sdk/src/action.rs` inside the load, before anything of the file is applied, so a binding error rejects the whole file, keeps the previous keys and settings, and at first load leaves the shipped ones (R9). All errors are reported together.
- `config check` and `config reload` return warning records, one for each taken shipped key (R7), exit 0, and print nothing when there are none (`dispatch/config.rs`, `description/methods/config.rs`, `outcome.rs`).
- A load that changes the keys sends `action.changed`, which carries no data: `description/methods/event.rs`, `crates/sdk/src/tree_event.rs`, the event list in `methods/tests.rs`, and `runtime/events.rs` through `broadcast_to_every_subscriber`. An unset or removed file returns to the shipped keys. The app's exhaustive matches on `TreeEvent` take the new variant and do nothing with it yet.
- Tests in `crates/server/tests/config_keys.rs` (new) and `events.rs`; add the after-reload case to `crates/steg/tests/cli_action_list.rs`.

A window opened after the load already has the new keys, through task 03's first read.

The plan says this work does not start before `keep-settings-in-a-python-config` is built (spec C5), unless the owner says otherwise. Read `intent/bind-your-own-keys/spec.md` and `plan.md` for the requirements named here.

## Done when

- `steg action list` after `config reload` of a file with `keys` shows them.
- `config_keys.rs` reads one key, two and none through `action.list` from a real file; a good load then a bad reload keeps the good keys; a bad first load leaves the shipped ones.
- With `cmd-d` given to `tab.new`, `config check` exits 0 and names `pane.split-right`; with nothing taken it prints nothing.
- A reload that changes the keys sends `action.changed`, and the pane's program is the same run.
- `just check` passes.
