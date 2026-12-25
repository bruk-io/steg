---
kind: task
step: 6
delivers: [R18, R19]
depends: [04-read-the-file-at-server-start, 07-settings-say-how-they-differ]
size: 3
---
# Task: The palette marks a setting that differs

## What to build

Part of plan Step 6: the mark (R18); the line to add is task 10. Read plan Step 6 and R18 in the spec first (`intent/keep-settings-in-a-python-config/`).

Design (decision-10's artifact): `project/States.dc.html`, card 07 "Settings", "differs from the file": "The row says so beside its value, for example \"light, not in your config\"". It draws no such row. Build to R18's words in the drawn row's value place; nothing is added to `steg-ui`.

- `crates/app/src/palette.rs` reads `setting.list` when settings are listed (reuse the read already made there if one is on `main`). `value_of` returns the row's text, "light, not in your config" when the record says `differs`. Keyed by setting name, not written for the theme.
- The capture needs a server with a throwaway config and never the person's: `justfile`'s `capture-scenario` starts the `fixture_server` binary with a throwaway home holding the scenario's config, as it already starts `zsh_server` for some scenarios. The scenario states its config's text.
- `crates/app/scenarios/palette-config-differs.toml` (new) pictures it.

## Standing limits

- Run project commands only through `just`. Do not launch the app in a window, inject input or touch the clipboard; the headless `just capture-scenario` is allowed.
- No test or capture writes the developer's own `config.py`. New tests use `ServerConfig` or `fixture_server` with a throwaway home, never the shipped `steg` binary, which reads the real one.

## Done when

- An app test in `palette/config.rs` checks the row's text after listing, and that a setting that does not differ is unmarked.
- `just capture-scenario palette-config-differs` reads only the throwaway config, and its picture is on the pull request.
- Scenarios with no config run as before.
- `just check` passes.
