---
kind: intent
author: Bruk Habtu
---
# Intent: Every control in the window works from the keyboard and with VoiceOver

## Problem

An agent drafted this intent; nobody has said these words. It rests on a requirement of M1, doc-17 R125: "Every component a person can act on is reachable and usable from the keyboard, shows the design's focus ring when focused from the keyboard, and gives assistive technology its role, name and state. A component that moves has the design's Reduce Motion form." doc-1 section 6 puts "accessibility" in the rest of M1.

Read in `crates/ui` and `crates/app` on `main` on 2026-12-25, the window does not do this yet:

- Nothing moves keyboard focus to a tab, a session chip, a button or a split handle. Many of their actions have keys of their own, but the controls themselves cannot be reached.
- Tabs and session chips have a focus ring in their code, but with no way to focus them from the keyboard it is not seen. The buttons and the split handle do not draw one.
- No control is given a role, a name or a state for VoiceOver.
- There is no key that resizes a split.
- No tooltip shows for keyboard focus, because no button can be reached (`a-window-to-work-in` spec, C-tooltips).

The design artifact draws the ring (`project/Details.dc.html`, "Focus ring"): "A 2px ring in the session colour, 2px clear of the control, shown only when focus arrives from the keyboard. It is the one line the design draws in normal use. Its 12px corner follows the control's 8px corner at that distance." `project/Tokens.dc.html` names it as one of three cases where a line is drawn. `project/Atoms.dc.html` draws a tooltip "shown for keyboard focus" and describes a control's label as "Text for VoiceOver and the tooltip".

Increase Contrast and Reduce Motion are already read by the window and are not the subject here.

## Proposed outcome

- A person can move keyboard focus to every control in the window, see which one has it, and use it.
- A person can resize a split from the keyboard.
- A person can return from any control to the terminal from the keyboard.
- The design's focus ring shows when focus arrives from the keyboard, and not when it arrives from the pointer.
- VoiceOver says each control's name, role and state.
- A button reached from the keyboard shows its tooltip.

## Affected users and systems

- A person using the Mac app from the keyboard or with VoiceOver.
- The window and its components: `steg-app` and `steg-ui`.

## Constraints

- A program in a pane still receives the keys it receives today, the Tab key included.
- What the pointer does to each control does not change.
- The focus ring and the tooltips look as the design artifact draws them.

## Open questions

### Q1: How does keyboard focus leave a terminal that takes every key, and how does it come back?

The design pages read for this draft (Details, Tokens, Atoms, Molecules) say to press the Tab key to try a component on its own, and nothing was found about leaving a terminal. Recommendation: one key binding, listed in the palette, that moves focus from the terminal to the bar; Tab and the arrow keys move among controls while one of them has focus; Escape returns to the terminal. The key itself is for the owner.

### Q2: What can the pinned GPUI offer VoiceOver?

At the pinned commit GPUI has AccessKit support: an element with an id can be given a role, a label and states such as selected, expanded and toggled, and the macOS window installs AccessKit's adapter (`crates/gpui/src/_accessibility.rs`, `elements/div.rs`; `crates/gpui_macos/src/window.rs`). Not checked: what VoiceOver says in steg's window. Recommendation: prove it on one control first and record what cannot be done.

### Q3: Is VoiceOver reading the terminal's own text included?

R125 speaks of components a person can act on. Recommendation: leave the terminal's text out of this intent and give it its own if it is wanted.

### Q4: How is a split resized from the keyboard?

There is no resize action today. `bind-your-own-keys`, proposed separately, needs one for the resize mode in doc-10 R31. Recommendation: whichever is built first adds the action, listed in the palette, and the other uses it. Here it works with the arrow keys while a split handle has keyboard focus.
