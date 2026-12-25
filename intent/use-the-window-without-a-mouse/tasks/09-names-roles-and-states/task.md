---
kind: task
step: 8
delivers: [R12, R14, R15]
depends: [01-prove-voiceover-on-the-palette-button, 07-split-handles]
size: 5
---
# Task: Every control has its name, role and state

## What to build

Step 8 of the plan (spec R12, R14, R15). Read task 01's pull request first: it records what VoiceOver does with the pinned GPUI. This is a 5 because it touches every component and only a person can read the accessibility tree; it is not split because it is one pure function and one pattern applied to each.

- `crates/app/src/controls.rs`: a pure `described(control, ..)` giving name, role and state, as below. A state GPUI has no form for (running, finished, failed, unavailable) is part of the name.
  - A tab: its title; tab; selected or not; running, finished or failed where it has a ring.
  - A tab's close button: "Close tab" and the title; button.
  - New tab, new session, palette: as the tooltip names it; button.
  - A session chip: the session's whole name, also when drawn short; button.
  - A caption button: as the tooltip names it; button; unavailable where muted.
  - A split handle: "Resize"; splitter; upright or level.
  - The empty window's "New session": its label; button.
  - A find button: as the tooltip names it; button.
- `crates/ui/src/molecules/tab.rs`, `session_chip.rs`, `atoms/icon_button.rs`, `atoms/button.rs`, `molecules/split_handle.rs`: take that and set `role`, `aria_label`, `aria_selected` or `aria_orientation`, and `on_a11y_action` for Click on every one, a muted button's included (doing nothing), so GPUI never imitates a click at the element's centre. A press does what a click does, asking where a click asks. The palette button's wiring from task 01 moves to the same pattern.
- The tab's close button is always in the tree: at rest it is drawn as today, with no pointer listener, and has the role, name, focus handle and press only.
- `crates/app/src/caption.rs`, `find_button`: the two find buttons are named here too; task 11 makes them focusable.
- A Focus from VoiceOver reaches the control's handle and is adopted as task 04 does, ring included, and no key then reaches a program.
- `crates/app/src/window.rs`: give each pane a node named as its caption is, saying current and ended, with no child text. Nothing adds `text!` to the terminal, the ended words or the captions: no program output reaches assistive technology.

## Done when

- `controls.rs` tests cover `described` for every row above and each state.
- Every component listed has a Click `on_a11y_action`, muted buttons included, and the pointer does what it did.
- A person records on the pull request, with VoiceOver: walking the bar, caption and handles; pressing a tab's close button, a muted split button and a caption button under a tooltip, each acting on that control alone; moving focus to a control and typing, with nothing reaching the program.
- A person records that a program printing a known word leaves it nowhere in Accessibility Inspector's tree, and that panes read as above.
- Anything VoiceOver cannot say is listed on the pull request.
- `just check` passes.
