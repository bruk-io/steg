---
kind: task
step: 9
delivers: [R13]
depends: [01-prove-voiceover-on-the-palette-button]
size: 3
---
# Task: The palette with VoiceOver

## What to build

The palette half of step 9 of the plan (spec R13; task 11 is the find field's half, which shares no code with this). Read task 01's pull request first: it says whether `aria_active_descendant` is honoured. If it is not, stop and take it to the owner (C4).

- `crates/ui/src/molecules/palette_input.rs`: the field has a role, a name and the typed text as `aria_value`.
- `crates/ui/src/molecules/palette_row.rs` and `organisms/palette.rs`, with `crates/app/src/palette.rs`: the list and rows have roles; each row says its title and shortcut; the selected one has `aria_selected` and is the `aria_active_descendant`. Where the palette asks a question, the question and its answers are named the same way.
- `crates/app/src/window.rs`: the palette's container gets an id and a role so that it is the focused ancestor task 01 proved. A press from VoiceOver on a row is `click_in_palette`, held to `hears_click` as a click is.

Nothing drawn changes: the palette shows its selected row as today, with no focus ring. No program output is given; titles, names and typed text are.

## Done when

- Field, list, rows, question and answers have the roles and names above, and each row has a Click `on_a11y_action` that goes through `click_in_palette` and `hears_click`.
- The pointer and keyboard use the palette as before.
- A person records on the pull request, with VoiceOver: the field and typed text are said, the selection is said as it moves, a question and its answers are said, and a press on a row does that row.
- `just check` passes.
