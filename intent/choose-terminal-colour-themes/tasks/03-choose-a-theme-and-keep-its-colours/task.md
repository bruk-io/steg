---
kind: task
step: 3
delivers: [R1, R6]
depends: [02-list-and-show-theme-files]
size: 3
---
# Task: Choose a terminal theme by setting, and keep its colours in the server

## What to build

Plan step 3: spec R1 and R6. It builds on the theme reading of task 02. Nothing on screen changes yet.

- `crates/sdk/src/setting.rs`: `terminal-theme-light` and `terminal-theme-dark`, `ValueKind::Text`, defaults "steg light" and "steg dark".
- `crates/kernel/src/setting.rs`: `Settings` accepts any text for that kind. So the server (`crates/server/src/dispatch/setting.rs`, `runtime/mod.rs`) reads the named theme before `setting.set` reaches `set`, refuses one that is missing or not usable with the setting's invalid value error and the reason, and changes nothing then.
- The kept colours are held in the server's state beside `Settings`, by theme name: refreshed each time the name is chosen for either setting, and dropped when neither setting holds the name. A built-in theme needs none. `theme.show` of a chosen name answers from them. There is one copy for a name, so choosing it for one setting after its file was edited also changes what the other setting draws when that holds the same name.
- `setting.changed` is already sent for every successful `set` (`emit_setting_changed_event`), the same name included. Pin that with a test; task 05 relies on it.
- Tests in `crates/kernel/src/setting.rs`, `crates/server/tests/themes.rs`, `crates/server/tests/dispatch/setting.rs` and `crates/steg/tests/cli_themes.rs`.

The config file: the plan says that if the loader of `keep-settings-in-a-python-config` (`crates/server/src/config_file.rs`) is on `main` before this step is built, step 7 is built with this step, because the two new settings become fields of the file at once and must not be accepted unread. Step 7 is its own task, 04. So if `config_file.rs` is on `main` when this task starts, this task makes the file refuse the two fields, as it refuses a field it does not know, until task 04 reads the themes they name.

## Done when

- `steg setting list`, `show`, `set --value` and `unset` work on both names, with the two defaults, and a dark theme can be chosen for light.
- Choosing a missing or unusable theme is refused with the reason and changes nothing.
- A server test chooses, edits the file, shows the old colours, chooses again, then breaks and removes the file and keeps the earlier colours.
- A server test chooses one file theme for light, edits it, chooses it for dark, and `theme.show` gives the new colours.
- A test shows `setting.changed` sent when the same name is chosen again.
- Nothing is written to the themes folder or anywhere else on disk.
- If `crates/server/src/config_file.rs` is on `main`, a test shows a file naming either new field is refused.
- `just check` passes.
