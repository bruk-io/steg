---
kind: task
step: 1
delivers: []
size: 2
---
# Task: Prove what VoiceOver says, on the palette's button

## What to build

Step 1 of the plan. Read `spec.md` (R12, R14, C4) there, in `intent/use-the-window-without-a-mouse/`. VoiceOver has not been tried in steg's window; this finds out what the pinned GPUI (`d01b134`, do not move the pin) gives it, on one control only: the bar's palette button.

- `crates/ui/src/atoms/icon_button.rs`: take a name and a press callback and set `role(Role::Button)`, `aria_label` and `on_a11y_action(Action::Click, ..)`.
- `crates/app/src/tabs.rs`: give that button the name "Command palette" (the words its tooltip uses, `crates/app/src/tooltip.rs`, `Button::Palette`).
- `crates/app/src/window.rs`: answer the press with `click_in_bar(tabs::Click::Palette, 1)`.

`on_a11y_action` is required: without it GPUI clicks the centre of the element (GPUI `window.rs`, `handle_a11y_action`), which R14 forbids. Nothing drawn changes.

Then a person, not an agent, with VoiceOver and Accessibility Inspector records on the pull request: what is said for the button; whether pressing it opens the palette; whether VoiceOver's focus follows the app's focus; and whether `aria_active_descendant` is honoured when the focused ancestor is an element with an id and a role (task 10 needs this; put a temporary probe on the branch if the button alone cannot show it, and remove it before merge). The builder writes these as questions on the pull request and leaves it waiting for the answers.

What cannot be done is added to the Risks of `plan.md` by its own pull request. If a name or role is not spoken at all, stop and take it to the owner (C4); tasks 02 to 08 do not depend on the answer.

## Done when

- The palette button has a role, the name "Command palette" and an `on_a11y_action` for Click that calls `click_in_bar(tabs::Click::Palette, 1)`.
- A click with the pointer does what it did, and the button is drawn as before.
- The pull request carries a person's recorded answers to all four questions.
- Anything that cannot be done has a pull request against `plan.md`'s Risks, or the pull request says nothing was found.
- No temporary probe is left in the diff.
