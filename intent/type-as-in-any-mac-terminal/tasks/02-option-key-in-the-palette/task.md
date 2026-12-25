---
kind: task
step: 2
delivers: [R7]
depends: [01-option-key-setting-and-typing]
size: 3
---
# Task: The palette shows and changes the Option key setting

## What to build

Step 2 of `intent/type-as-in-any-mac-terminal/plan.md` (spec R7). It needs task 01, which adds the `option-key` setting, `crates/app/src/option_key.rs` and the window's copy of its value.

- `crates/app/src/actions.rs`: add `Action::SetOptionKey`, listed after the other settings as "Settings: Option key…", with no key.
- `crates/app/src/palette.rs`: add one step for a setting with a fixed list of choices, shaped as `Step::Theme`. It is given the setting's name, its chip title, its rows (each a title and a wire value) and the value in force; it has its `Listed` and `Choice` variants, "current" on the row in force, the empty result and the refusal. Nothing in the step names `option-key`: other intents add rows to it and build no second one. Use it for `option-key` with the rows "Characters" and "Alt", and show the value at the far end of the action's row (`value_of`). Leave the theme's step as it is. If another intent has already built this step, add the rows to it.
- `crates/app/src/window.rs`: `run` opens the step, and choosing sends `setting.set` with the step's name and the row's value, as `send_theme` does: the palette closes on the answer or says the refusal.
- Nothing is added to `steg-ui`.

`>settings` gains a row after Theme, so Return there still opens the theme. Raise the counts that change, for `>` and for what is typed after it (`>s`, `>se`, `>set`, `>e`), in these ten files of `crates/app/scenarios/`: `theme.toml`, `theme-dark.toml`, `palette-actions.toml`, `palette-actions-listed.toml`, `palette-help.toml`, `session-colour.toml`, `session-colour-dark.toml`, `session-end.toml`, `session-wash.toml` and `session-wash-dark.toml`. `just check` runs no scenario, so run these ten. Raise also the list in the tests of `actions.rs`, and any count in `crates/app/src/window/attachment_tests/palette/theme.rs`. Add `attachment_tests/palette/option_key.rs`, registered in `attachment_tests/palette.rs`, and `crates/app/scenarios/option-key.toml`, with stills of `>settings` and of the step.

**Design.** The Design artifact's Settings card (`States.dc.html`, "07 Settings", as the spec quotes it from `design/canvas/gen_system.py`) gives the row, the value on the right, and Return opening a step. It draws no Option key row. Read the artifact (decision-10) before building; introduce no new visual value.

## Done when

- `>settings` in the palette lists "Settings: Option key…" after Theme, with the current value on its right and no key.
- Return on it opens a step with "Characters" and "Alt", "current" on the value in force; choosing sends `setting.set`, the palette closes on the answer, and a refusal is said in the palette.
- The step's code takes the setting's name, title, rows and current value and names no particular setting.
- `attachment_tests/palette/option_key.rs` covers the row, its value, the step, each choice and a refusal.
- The stills from `option-key.toml` of `>settings` and of the step are on the pull request.
- Every scenario whose count changed has been run and passes.
- `just check` passes.
