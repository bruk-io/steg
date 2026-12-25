---
kind: task
step: 1
delivers: [R2, R5, R6]
size: 3
---
# Task: Settings keeps a file's values beneath the overrides

## What to build

Part of plan Step 1: the kernel layer and the one place a change is applied. No file is read yet; the loader is task 02. Read plan Step 1 and R2, R5 and R6 in the spec first (`intent/keep-settings-in-a-python-config/`).

- `crates/kernel/src/setting.rs`: `Settings` gains the file's values beneath the overrides. `value_of` is override, else file, else default; `unset` removes only the override.
- One value check there: a function takes a setting's name and a value's wire text, checks the kind (`accepts`) and then any check of that setting alone. `set` and the new `load` both call it, so a file cannot set what `setting set` refuses. `choose-the-terminal-font-and-text-size` task 01 owns this function and `keep-more-scrollback` adds its range to it; the build order builds both first, so expect it on `main`, have `load` call it and write no second one. Only if it is not there, create it.
- `load` takes name and wire-text pairs, validates all of them, applies all or none, replaces what the file held before, and returns each setting whose value in force changed, with the value before. `set` and `unset` report their change the same way.
- `crates/server/src/runtime/config.rs` (new): `settings_changed_locked` is given those changes and sends `setting.changed` through `runtime/events.rs`. `crates/server/src/dispatch/setting.rs` calls it for `set` and `unset`. The two hooks to call from it, if their work is on `main` (the build order builds both first), are `apply_scrollback_limit_locked` (`keep-more-scrollback` task 03) and `program_clipboard_changed` (`turn-off-programs-copying-to-the-clipboard` task 01). Theme files add theirs later.
- `setting unset`'s summary in `crates/sdk/src/description/methods/setting.rs` and in `docs/spec/doc-2 - Spec-CLI.md` becomes "to the file's value, or its default".

Not here: R6's steady cursor, which belongs to whichever change adds `cursor-animation` (`the-cursor-animates-by-default` task 06).

## Standing limits

- Run project commands only through `just`. Do not launch the app in a window, inject input or touch the clipboard; the headless `just capture-scenario` is allowed.
- No test or capture writes the developer's own `config.py`. New tests use `ServerConfig` or `fixture_server` with a throwaway home, never the shipped `steg` binary, which reads the real one.

## Done when

- Kernel unit tests cover the three layers, `unset` falling back to the file's value, and a second load keeping an override.
- Kernel unit tests show a load with one refused value applies nothing, and that each of `set`, `unset` and `load` reports exactly what changed.
- A server test shows `set`, `unset` and a load each send `setting.changed` for what changed and nothing else.
- `setting unset`'s summary reads "to the file's value, or its default" in the description and in doc-2.
- `just check` passes.
