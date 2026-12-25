---
kind: intent
author: Bruk Habtu
---
# Intent: A person can bind any action to their own keys, sequences or key modes

## Problem

An agent drafted this intent; nobody has said these words, and nobody has been recorded asking for it. It rests on requirements already written. doc-10 R28 (M1): "Every action can be bound to a key. Sensible defaults ship with the app." R30 (M2): "Bindings support key sequences, such as `g` then `g`." R31 (M2): "Bindings support named key modes, such as a resize mode in which arrow keys resize panes. Escape leaves a mode." doc-12 R40 (M2) puts key bindings and key modes in the Python config file.

Read in `crates/app/src` on `main` on 2026-12-25:

- Every key is fixed in the app. The actions and their keys are one fixed table (`actions.rs`), and the keys that open the palette are fixed in `palette.rs`.
- Some actions have no key and cannot be given one: closing a tab, setting a session's colour, ending a session and setting the theme.
- There are no sequences and no key modes.
- There is no action that resizes a pane, so there is nothing for the arrows of a resize mode to do.

The design artifact (decision-10) shows a shortcut where an action is listed (`project/Atoms.dc.html`, "Key cap"). Its pages were searched for this draft, and nothing was found that draws a key mode, a half-typed sequence, or a report of a bad binding. The config file it mocks (`project/App.dc.html`) sets the theme, bar, font and font size, and no keys.

## Proposed outcome

- A person can bind a key to any action, including one that ships with none.
- A person can change or remove a key that ships with steg.
- The palette and the tooltips show the key as the person has bound it.
- A sequence of keys, such as `g` then `g`, can be bound to an action.
- A person can define a named key mode, such as one in which the arrow keys resize panes, and enter it and leave it.
- The window shows which mode is on.
- Escape leaves a mode.
- A clash between two bindings, or a binding to an action that does not exist, is reported to the person.

## Affected users and systems

- A person using steg on one Mac, who wants keys of their own.
- The app and `steg-ui`: the keys, the palette, the tooltips and the sign of a mode.
- The Python config, which R40 says holds bindings and modes. This intent depends on the intent `keep-settings-in-a-python-config`, which was not on `main` when this was drafted.
- `steg-sdk` and the server, as far as the bindings or the actions have to be known outside the app (doc-1, principle 3: "every UI action has an API equivalent").

## Constraints

- A key that is not bound reaches the terminal unchanged (doc-10 R29).
- Steg is fully usable with no config file, with the keys it ships with (doc-10 R22, R28).
- The Python config is the only file a person's settings are kept in, and steg never writes to it (decision-9).
- A config with errors leaves the previous one in force (doc-12 R48).
- Quitting the app still works with no window open.

## Open questions

### Q1: Which release is R28 in?

doc-1 section 6 and doc-10 put R28 in M1, and R30, R31 and R40 in M2. The audit of 2026-12 against the design, which is not in this repository, recommends moving R28 to M2 with the config file. This intent is drafted on that recommendation, but no accepted document says so. Recommendation: confirm M2 and change doc-1 and doc-10. If it is not confirmed, M1 is not finished without the part of this that R28 asks for.

### Q2: May a sequence or a mode use keys without Cmd?

`g` then `g` typed at a shell is text for the program, and every key steg takes today holds Cmd. Recommendation: nothing steg ships with takes a key without Cmd outside a mode; a person's own binding may, and then steg takes that key from the program because they asked it to.

### Q3: What does "any action" cover?

Resizing a pane has no action today, and opening the palette and quitting are not in the table of actions. Recommendation: all of them can be bound. A resize action is needed for R31's own example; `use-the-window-without-a-mouse`, proposed separately, also asks for resizing from the keyboard, so whichever is built first adds it.

### Q4: What does the sign of a mode look like, and does a half-typed sequence show?

The design draws neither. Recommendation: draw both in the design artifact before the spec is written.

### Q5: Where is a clash or an unknown action reported?

Recommendation: by the same check of the config that R48 asks for, and in the window when the config is loaded.

### Q6: Are the bindings a plugin registers part of this?

doc-12 R43 has plugins register actions and key bindings. Recommendation: leave them to the work on plugins, and only let the person's config bind an action by name.
