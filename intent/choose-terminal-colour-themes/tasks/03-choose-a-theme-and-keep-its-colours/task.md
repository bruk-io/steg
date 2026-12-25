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
- Choosing a theme again must send `setting.changed`, the same name included, since task 05 redraws from it. If `settings_changed_locked` (`crates/server/src/runtime/config.rs`, from `keep-settings-in-a-python-config`) is on `main`, it sends the event only for what it is given, so a theme setting whose name is chosen again, or whose kept colours changed, is added to the list of changes given to it (that intent's plan names this hook). Otherwise `emit_setting_changed_event` already sends it for every successful `set`. In both cases pin the same-name event with a test.
- Tests in `crates/kernel/src/setting.rs`, `crates/server/tests/themes.rs`, `crates/server/tests/dispatch/setting.rs` and `crates/steg/tests/cli_themes.rs`.

The config file: the plan says that if the loader of `keep-settings-in-a-python-config` (`crates/server/src/config_file.rs`) is on `main` before this step is built, step 7 is built with this step, because the two new settings become fields of the file at once and must not be accepted unread. The build order builds that intent first. So if `config_file.rs` is on `main`, the load, after the file has run and before anything is applied, reads every theme the file names, whether or not a `setting set` choice is in force over it; a name that is no usable theme fails the whole load (`keep-settings-in-a-python-config.R9`) with the field, the theme's name and the reason. The rest of R13 is task 04: keeping the file's colours, `unset` returning to them, and the event on a reload that changes only colours. Build task 04 straight after this one, before task 05, since until then the colours of a theme the file names are not kept.

## Done when

- `steg setting list`, `show`, `set --value` and `unset` work on both names, with the two defaults, and a dark theme can be chosen for light.
- Choosing a missing or unusable theme is refused with the reason and changes nothing.
- A server test chooses, edits the file, shows the old colours, chooses again, then breaks and removes the file and keeps the earlier colours.
- A server test chooses one file theme for light, edits it, chooses it for dark, and `theme.show` gives the new colours.
- A test shows `setting.changed` sent when the same name is chosen again.
- Nothing is written to the themes folder or anywhere else on disk.
- If `crates/server/src/config_file.rs` is on `main`, a server test loads a file naming a good theme for either field, and shows that one naming a missing or unusable theme fails the load, with field, name and reason, and applies nothing.
- `just check` passes.
