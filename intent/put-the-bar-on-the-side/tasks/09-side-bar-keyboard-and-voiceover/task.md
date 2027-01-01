---
kind: task
step: 5
delivers: [R4, R8, R10, R11]
depends: [05-side-bar-parity-and-end-session, 06-button-and-palette-move-the-bar]
size: 3
---
# Task: The side bar by keyboard and with VoiceOver

## What to build

On 2027-01-01 Bruk deferred this out of `05-side-bar-parity-and-end-session`: VoiceOver can come later.

Read first: `intent/put-the-bar-on-the-side/spec.md` and step 5 of `plan.md`.

Before you start: the keyboard traversal of `use-the-window-without-a-mouse` (R2, R10) and its names, roles and states (its task `09-names-roles-and-states`, `described()` in `crates/app/src/controls.rs`) have to be on `main`. If they are not, stop and say so.

The design is the Design artifact of decision-10; read it and invent no visual value.

**Focus (R8, R11).** A tab whose button or close button has focus shows the close button in its slot, and a session row with focus shows its x. Every side bar control joins the keyboard order as drawn, top to bottom, each tab followed by its close button and each session row by its own buttons; Return or Space does what a click does.

**Names, roles and states.** Extend `described()` and wire `role`, `aria_label`, `aria_selected` and `on_a11y_action` for the session row (the session's whole name; selected when open), its x ("End session") and + ("New tab"), the side tab and its close button (as the top bar's), the new-session button and the palette button.

**The move button (task 06), in both bars.** It joins the keyboard order just before the palette's button, is used by Return and Space, and has a name (as its tooltip), the button role and an `on_a11y_action`: add it to `Control` and `described()`.

## Done when

- Window tests show keyboard focus reaches every side bar control in order, both ways round; a focused tab shows its close button; a focused session row shows its x, and Return on the x asks the question.
- Unit tests of `described()` for each side bar control and state.
- In each bar, window tests that keyboard focus reaches the move button and Return sends the same `setting.set` as a click, and a unit test of its `described()` name and role.
- A person has found and pressed the move button in each bar with VoiceOver.
- A person has walked the side bar with VoiceOver and pressed each control; what was said is on the pull request.
- `just check` passes.
