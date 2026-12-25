---
kind: task
step: 7
delivers: [R13]
depends: [03-choose-a-theme-and-keep-its-colours]
size: 3
---
# Task: Read the themes the config file names when the file is loaded

## What to build

Plan step 7: spec R13, with concern C6. It builds on the settings and kept colours of task 03.

It also waits for `keep-settings-in-a-python-config` to be built: do not start it until `crates/server/src/config_file.rs` is on `main`. That intent owns the file, its fields and its folder.

- Task 03 already has the load (`crates/server/src/config_file.rs`) accept the two fields, read every theme the file names and fail on an unusable one. If task 03 was built before `config_file.rs` was on `main`, that part is built here too: after the file has run and before anything is applied, read every theme it names, whether or not a `setting set` choice is in force over it; a name that is no usable theme fails the whole load (`keep-settings-in-a-python-config.R9`), with the field, the theme's name and the reason.
- A failed load keeps the earlier config and its theme colours, and with nothing loaded before, the defaults are in force.
- The file's colours are kept apart from those of a `setting set` choice, so `unset` returns to them. While a choice holds the same name, the choice's copy is the one drawn and shown for both settings.
- A reload sends `setting.changed` for a theme setting whose colours changed even when its name did not, so windows read them again: add that setting to the list of changes given to `settings_changed_locked` (`crates/server/src/runtime/config.rs`).
- Tests in `crates/server/tests/themes.rs`.

## Done when

- Naming a theme in `config.py` and running `steg config reload` chooses it, at start too.
- Server tests of a start and a reload with a good, a missing and a broken theme show another setting in the same file applied only in the good case, and the error naming field, name and reason.
- A test shows a failed reload keeping the earlier colours.
- A test shows `unset` returning to the file's theme.
- A test shows `setting.changed` sent on a reload that changes a theme's colours and not its name.
- `just check` passes.
