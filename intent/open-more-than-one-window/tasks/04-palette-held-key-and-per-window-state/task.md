---
kind: task
step: 4
delivers: [R1, R8]
depends: [02-each-window-acts-on-its-own-macos-window, 03-open-a-further-window]
size: 3
---
# Task: The palette lists New window, a held key opens one, and each window has its own state

## What to build

Step 4 of `intent/open-more-than-one-window/plan.md`, delivering R1 (the palette row and the held key) and R8 of its spec. The `NewWindow` action comes from task `03-open-a-further-window`, and the per-window size and lights from task `02-each-window-acts-on-its-own-macos-window`.

- **The held key.** The handler in `crates/app/src/application.rs` ignores a repeat, asked of `NSApplication::currentEvent` (`isARepeat`, feature `NSEvent` of `objc2-app-kit` in `crates/app/Cargo.toml`), behind a function the tests replace.
- **The palette.** `crates/app/src/actions.rs` gains `Action::NewWindow`, "Window: New", with the key so the palette shows it; `run` in `crates/app/src/window.rs` dispatches the app action, deferred. `crates/app/src/palette.rs` and its tests (`crates/app/src/window/attachment_tests/palette.rs`) follow. If `crates/sdk/src/action.rs` is on `main` by then (`bind-your-own-keys`), `window.new` goes there and is bound where the quit keys are bound.
- **Scenarios.** Update every count of the `>` list, and of any narrowed list the new title matches, in `crates/app/scenarios/`: `palette-actions.toml`, `palette-actions-listed.toml`, `palette-help.toml`, `session-colour.toml`, `session-colour-dark.toml`, `session-end.toml`, `session-wash.toml` and `session-wash-dark.toml`.
- **Per window (R8).** The palette, find field, question, selection, scroll and drag already live in each `AppWindow`. Prove it in `crates/app/src/window/attachment_tests/two_windows.rs` and fix what the tests find.

## Done when

- The palette lists "Window: New" with its key, and choosing it opens one window.
- A repeated key event opens no further window.
- With two windows, the palette, find and a closing question open in one are absent from the other.
- Every scenario count the new row changes is updated.
- The pull request says what only a person can check, in each of two windows: the lights' place, the smallest size, full screen, dragging by the title bar and a double click on it; and holding Shift-Cmd-N gives one window on the built app.
- `just check` passes.
