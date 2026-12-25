---
kind: task
step: 9
delivers: [R13]
depends: [08-tooltips-for-keyboard-focus, 09-names-roles-and-states]
size: 3
---
# Task: The find field's buttons from the keyboard and with VoiceOver

## What to build

The find field's half of step 9 of the plan (spec R13; task 10 is the palette's). With the find field open, Tab and Shift-Tab go from the field to "Next match", to "Close search" and round.

- `crates/app/src/controls.rs`: `Control` variants for the two buttons, with a `described` row (task 09 gave their names) and no wildcard arm.
- `crates/app/src/find.rs` and `window.rs`: the Tab cycle. On a button, typed text does nothing and reaches no program, Escape closes the search (`a-window-to-work-in` R42), and Return or Space uses it once by task 05's rule. "Next match" keeps keyboard focus when used.
- Each button shows task 03's ring when focused from the keyboard, and task 08's tooltip after half a second.
- `crates/ui/src/molecules/pane_caption.rs`: the find field gets a name for VoiceOver, and what is typed in it is said.

## Done when

- Tests cover the Tab cycle both ways, typed text on a button doing nothing, Escape closing the search, and "Next match" keeping focus while "Close search" returns to the terminal.
- The pull request has a picture of the ring and tooltip on a find button.
- A person records on the pull request, with VoiceOver, finding and stepping through matches.
- `just check` passes.
