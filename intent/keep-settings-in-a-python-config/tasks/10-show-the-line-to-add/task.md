---
kind: task
step: 6
delivers: [R18, R19]
depends: [08-open-the-config-file-from-the-palette, 09-mark-a-setting-that-differs]
size: 2
---
# Task: The palette shows the line to add and opens the file there

## What to build

Part of plan Step 6: the keeping row (R19). Read plan Step 6 and R19 and concern C2 in the spec first (`intent/keep-settings-in-a-python-config/`).

Design (decision-10's artifact): `project/States.dc.html`, card 07 "Settings", "keeping it": "An action on that setting opens the config file at the right place, with the line to add." and "a setting": "Return opens a follow-up step with the choices." It draws neither this row nor its place (C2). The accepted plan says to build to R19 as written; a later drawing is a later change.

- `crates/app/src/palette.rs`: the follow-up step gains, for a setting that differs, a last row whose title is the record's `line`, drawn as `palette_row::Kind::Choice` with no swatch and no note. Keyed by setting name. Nothing is added to `steg-ui`.
- Choosing it opens the file at `line_number` through task 08's function in `crates/app/src/config_file.rs`.
- `crates/app/scenarios/palette-config-differs.toml` also pictures the step.

## Standing limits

- Run project commands only through `just`. Do not launch the app in a window, inject input or touch the clipboard; the headless `just capture-scenario` is allowed.
- No test or capture writes the developer's own `config.py`. New tests use `ServerConfig` or `fixture_server` with a throwaway home, never the shipped `steg` binary, which reads the real one.

## Done when

- An app test checks the step's last row is the line, and that choosing it sends `tab.new` with that line number.
- A setting that does not differ has no such row.
- The scenario's picture of the step is on the pull request.
- `just check` passes.
