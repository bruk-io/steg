---
kind: task
step: 6
delivers: [R7]
depends: [05-draw-the-chosen-theme]
size: 3
---
# Task: Choose both terminal themes from the palette

## What to build

Plan step 6: spec R7. It builds on task 05, whose `crates/app/src/theme_colours.rs` holds the chosen names.

- `crates/app/src/actions.rs`: add "Settings: Light terminal theme…" and "Settings: Dark terminal theme…". "Settings: Theme…" keeps its name and behaviour.
- `crates/app/src/palette.rs`: show each chosen name at the far end, and add one second step for both, shaped as `Step::Theme` (`app.pal.step === 'theme'` in the design), with the action's name as the chip. If another intent's settings step has been made general by then, use it.
- Rows come from `theme.list`, asked when the step opens: usable themes only, built in first then by name, the one in force marked "current". No row is drawn until it answers. Typing narrows them; no match shows `No theme matches "x"` alone.
- Return or a click sends `setting.set`, waits for the answer and says a refusal as the theme step does. No key reaches a pane while the step is open.
- `steg-ui` needs no new component.
- New scenarios `crates/app/scenarios/theme-palette.toml` and `theme-palette-dark.toml`: the settings actions and one step.

## Done when

- Cmd-comma, then either action, lets a person pick a theme by key and by click, and the panes change.
- Unit tests cover the rows and the match, including that an unusable file has no row.
- Window tests cover a choice by key, by click and a refusal, and that no key reaches a pane while the step is open.
- The `theme-palette` and `theme-palette-dark` stills are on the pull request.
- `just check` passes.
