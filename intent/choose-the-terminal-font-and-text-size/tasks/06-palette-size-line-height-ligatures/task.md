---
kind: task
step: 6
delivers: [R12, R13]
depends: [03-draw-text-size-and-line-height]
size: 3
---
# Task: Text size, line height and ligatures are set from the palette

## What to build

Step 6 of `intent/choose-the-terminal-font-and-text-size/plan.md`. Read `spec.md` R12 and R13. It builds on the window's `TerminalFont` (task 03). The font and fallback rows are step 7.

Design: the design artifact (decision-10), `project/States.dc.html`, card 07 "Settings": settings are actions in the palette listed under `>settings`; "Each row shows its current value on the right. Return opens a follow-up step with the choices"; a change "Applies at once". It draws no row for text size, line height or ligatures, and not the choices of their steps. The step is the existing follow-up step, as "Settings: Theme…" uses it (`a-window-to-work-in` R61). The row titles and words are the spec's (R12, R13, C2).

- `crates/app/src/actions.rs`: entries with no key, "Settings: Text size…", "Settings: Line height…" and "Settings: Ligatures…", after "Settings: Theme…", in the order R12 gives (Terminal font, Text size, Line height, Ligatures, Fallback fonts). If `crates/sdk/src/action.rs` is on `main`, add them there as `settings.font-size`, `settings.line-height` and `settings.ligatures`.
- `crates/app/src/palette.rs`: these three settings have fixed lists. If the general choice step of `type-as-in-any-mac-terminal` (it takes the setting's name, chip title, rows of title and wire value, and the value in force) is on `main`, add them to it and build no second step. Only if it is not, build that step here, taking the same things, so that no part of it names a setting. It uses the existing chip, `palette_row::Kind::Choice`, footer and empty result, and needs nothing new in `steg-ui`. Rows: Text size 6 to 72; Line height "Automatic" then 6 to 144; Ligatures "Off", "On". "current" marks the value in force, and typing narrows. `value_of` returns a `String`.
- `crates/app/src/window.rs`: `choose` sends `setting.set`, and the palette closes on the answer or says the refusal, as `send_theme` does; where the general step is on `main`, its sending does this. "Automatic" sends `auto`.
- Add the palette tests to `attachment_tests/palette/font.rs`, and `crates/app/scenarios/font-step.toml`. The count for `>settings` in `theme.toml` and `theme-dark.toml` goes up by 3, and the counts in `palette-actions*.toml` and `attachment_tests/palette/theme.rs` follow. So do the counts for `>` and for what is typed after it (`>s`, `>se`, `>set`, `>e`) in `palette-help.toml`, `session-colour.toml`, `session-colour-dark.toml`, `session-end.toml`, `session-wash.toml` and `session-wash-dark.toml`. `just check` runs no scenario, so run each one changed.

## Done when

- Tests in `palette.rs` and `attachment_tests/palette/font.rs` show the three rows under `>settings` with their values, with no session open.
- Tests in `palette.rs` cover each step's rows, the "current" mark, narrowing and a refusal said in the step.
- Choosing a row sends `setting.set`, the palette closes on the answer, and nothing typed in a step reaches a program.
- `font-step.toml` shows the rows and a step: Cmd-comma, "Settings: Text size…", choose 18.
- The pull request has an image of the settings rows and of one step.
- Every scenario whose count changed has been run and passes.
- `just check` passes.
