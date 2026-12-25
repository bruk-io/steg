---
kind: task
step: 4
delivers: [R1, R4, R6]
depends: [04-save-the-tab-name]
size: 3
---
# Task: Double click a tab's name, and a press elsewhere saves

## What to build

Step 4 of the plan (spec R1, R4, R6), on the field tasks 03 and 04 put on a tab.

- `crates/ui/src/molecules/tab.rs` reports a press on its title, apart from its close button. A second press (`click_count == 2`) after a first on the same tab's title opens the field, on mouse down, so no key between press and release reaches the pane. R56 of `a-window-to-work-in` still moves a cut-off tab into view on the first click; if the second press then lands on something else, nothing opens.
- A press inside the field places the caret.
- A press outside the field now saves, as Return does, instead of sending nothing: the field closes at once and the press goes on to do what it does anyway. A refusal then leaves the old name, and its reason stays kept in the state. This is in the `hear_first` listener in `crates/app/src/window.rs`.
- Tests go in `crates/app/src/window/attachment_tests/rename.rs`.

## Done when

- Window tests show a double click opens the field on a shown, an unshown and a cut-off tab, and nothing on a close button or across two tabs.
- Window tests show a press inside the field places the caret, and a press on a pane, another tab and empty bar each sends the identifier the field opened on and still acts.
- A window test shows a refused name after a press elsewhere goes back to the old name.
- `just check` passes and the owner's app is rebuilt, or the pull request says why not.
