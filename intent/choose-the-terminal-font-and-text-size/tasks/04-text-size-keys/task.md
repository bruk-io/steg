---
kind: task
step: 4
delivers: [R10, R11, R14]
depends: [03-draw-text-size-and-line-height]
size: 3
---
# Task: Cmd-plus, Cmd-minus and Cmd-zero change the text size

## What to build

Step 4 of `intent/choose-the-terminal-font-and-text-size/plan.md`. Read `spec.md` R10, R11 and R14. It builds on `crates/app/src/font_setting.rs` and the window's `TerminalFont` (task 03).

Design: the design artifact's settings card (decision-10, `project/States.dc.html`) draws nothing for size keys or size actions. The three titles and keys are the spec's (R14, C2). The rows are drawn as other listed actions with keys are.

- `crates/app/src/actions.rs`: actions for larger, smaller and default size (`text.larger`, `text.smaller`, `text.default-size`). "Text: Larger" is bound to Cmd-=, "Text: Smaller" to Cmd-- and "Text: Default size" to Cmd-0, listed before the settings row. Cmd-+ is bound to the larger action by entries with no title, one for `+` with Cmd (macOS gives the shifted character, as for the braces) and one for `=` with Cmd-Shift. `TABLE`'s length, `BINDINGS` and the listing test follow; that test filters out the untitled Cmd-+ entries as it does the digits. If `crates/sdk/src/action.rs` (from `bind-your-own-keys`) is on `main`, add the three actions there instead.
- `crates/app/src/font_setting.rs`: a pure count of what has been sent and not answered. A press counts from the last size sent, or from the size in force when nothing is out, and sends `setting.set` for `font-size`, held to 6 to 72; at a limit nothing is sent. Default sends `setting.unset` for `font-size` only. Presses made while an `unset` is out are added up and sent when its answer says what the size now is. A refused call is dropped. With no event heard after an `unset`, the window asks `setting.show`.
- `crates/app/src/window.rs`: `run` does these, without the `is_held` guard, so a held key steps. With the palette or the find field open the keys do what other app shortcuts do there, and never reach a program.
- New `crates/app/scenarios/text-size-by-key.toml`, including Cmd-0 after a size set from the CLI. Raise the row counts that change, for `>` and for what is typed after it (`>s`, `>se`, `>set`, `>e`), in `palette-actions.toml`, `palette-actions-listed.toml`, `palette-help.toml`, `session-colour.toml`, `session-colour-dark.toml`, `session-end.toml`, `session-wash.toml` and `session-wash-dark.toml`. `just check` runs no scenario, so run each one changed.

A scripted keystroke does not show what GPUI reports for Cmd-+ on a real keyboard.

## Done when

- Tests in `font_setting.rs` cover quick presses adding up, both limits, and presses after an unanswered default.
- Tests in `actions.rs` cover the three bindings and Cmd-+, and the listing test shows the three titles and keys.
- A test shows Cmd-0 sends `setting.unset` for `font-size` only.
- A test shows that choosing each action in the palette runs it and closes the palette.
- `text-size-by-key.toml` shows larger, smaller, and default after a size set from the CLI.
- The pull request says whether Cmd-=, Cmd-+, Cmd--, Cmd-0 and a held key were pressed by hand on the built app with nothing typed at the prompt, or says plainly that they were not.
- The pull request has an image of the three rows in the palette.
- Every scenario whose count changed has been run and passes.
- `just check` passes.
