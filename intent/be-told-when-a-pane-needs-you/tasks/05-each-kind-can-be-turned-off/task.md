---
kind: task
step: 4
delivers: [R13]
depends: [03-a-busy-pane-and-a-lost-server]
size: 3
---
# Task: Waiting and failed notifications can each be turned off, from the palette and the CLI

## What to build

Step 4 of `intent/be-told-when-a-pane-needs-you/plan.md` (spec R13). Until task 06, `notify-waiting` changes nothing, so this and task 06 are released together.

- `crates/sdk/src/setting.rs` gains `notify-waiting` and `notify-failed`, `Choice` of `on` and `off`, default `on`. Server dispatch, the kernel and the CLI already work from the registry; update the tests that count or list the settings.
- `notifier.rs` reads both when it connects (`setting.show`) and follows `setting.changed`. A server older than this does not know the names: take `on`. `notify.rs` checks the setting both when a state is entered and before posting, and turning one off drops what is held of that kind.
- `actions.rs` and `palette.rs` gain "Settings: Notify when waiting…" and "Settings: Notify when failed…", each with its value on the right (`value_of`) and a two-choice step. If `main` already has a step that takes the setting (`type-as-in-any-mac-terminal` step 2 or `put-the-bar-on-the-side` step 6 makes one), add rows to it. If not, make one that takes the setting's name, title, rows and value in force, shaped as `Step::Theme`, and leave the theme's step as it is.
- `startup.rs` seeds the window's two values as it does `appearance` (from the one `setting.list` read if that is on `main`), and `window.rs` follows `setting.changed`.
- Palette tests go in a new `crates/app/src/window/attachment_tests/palette/notify.rs`, registered in `attachment_tests/palette.rs`. Raise the row counts that the new rows change, in the existing palette tests and in the scenarios under `crates/app/scenarios/`: `palette-actions`, `palette-actions-listed`, `palette-help`, `session-colour`, `session-colour-dark`, `session-end`, `session-wash`, `session-wash-dark`, `theme` and `theme-dark`. These counts are checked only by `just capture-scenario`, so `just check` passes with them wrong.

The design draws no row for these two (spec, Design); the titles are the spec's and no visual value is added. The pull request carries a picture of the two rows and the step.

Try it: turn failed off in the palette, or `steg setting set notify-failed off`, and fail a command.

## Done when

- `crates/server/tests/dispatch/setting.rs` covers list, show, set and unset of both settings.
- Palette tests show the two rows, their values on the right, the two-choice step and the change taking effect.
- Core tests show that with `notify-failed` off nothing is posted, what is held of that kind is dropped, and the other kind is unaffected.
- The pull request records `steg setting list` showing both, and has a picture of the rows and the step.
- Every scenario row count that the new rows change is updated, and the scenarios changed are run with `just capture-scenario`.
- `just check` passes.
