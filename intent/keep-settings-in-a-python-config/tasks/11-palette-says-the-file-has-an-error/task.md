---
kind: task
step: 7
delivers: [R23]
depends: [08-open-the-config-file-from-the-palette]
size: 2
---
# Task: The palette says the file has an error

## What to build

Plan Step 7. Read plan Step 7 and R23 and concern C2 in the spec first (`intent/keep-settings-in-a-python-config/`).

Design (decision-10's artifact): `project/States.dc.html`, card 07 "Settings", draws the "Settings: Open the config file" row; no page found draws a config error (C2). The accepted plan uses the drawn row and adds no surface.

- From `config.show`'s error, `crates/app/src/palette.rs` has the row say at its far end that the file has an error, with the error's last line and line number, in the `hint` of `palette_row::Kind::Action`, which truncates. Return opens the file at that line through task 08's function.
- What draws it takes a message and an optional line, so later key bindings can pass their own error.
- `crates/app/scenarios/palette-config-error.toml` (new) pictures it, with a throwaway broken config as task 09 set up. If task 09 is not on `main`, make that `capture-scenario` change here.

## Standing limits

- Run project commands only through `just`. Do not launch the app in a window, inject input or touch the clipboard; the headless `just capture-scenario` is allowed.
- No test or capture writes the developer's own `config.py`. New tests use `ServerConfig` or `fixture_server` with a throwaway home, never the shipped `steg` binary, which reads the real one.

## Done when

- An app test checks the row's text and that Return sends `tab.new` with the error's line.
- With a good config the row is as before.
- The picture from `palette-config-error` is on the pull request.
- `just check` passes.
