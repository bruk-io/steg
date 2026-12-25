---
kind: intent
author: Bruk Habtu
---
# Intent: A person can bind any action to a key of their own

## Problem

An agent drafted this intent; nobody has said these words, and nobody has been recorded asking for it. It rests on requirements already written. doc-10 R28 (M1): "Every action can be bound to a key. Sensible defaults ship with the app." doc-12 R40 (M2) puts key bindings in the Python config file.

Read in `crates/app/src` on `main` on 2026-12-25:

- Every key is fixed in the app. The actions and their keys are one fixed table (`actions.rs`), and the keys that open the palette are fixed in `palette.rs`.
- Some actions have no key and cannot be given one: closing a tab, setting a session's colour, ending a session and setting the theme.

The design artifact (decision-10) shows a shortcut where an action is listed (`project/Atoms.dc.html`, "Key cap"). Its pages were searched for this draft, and nothing was found that draws a report of a bad binding. The config file it mocks (`project/App.dc.html`) sets the theme, bar, font and font size, and no keys.

## Proposed outcome

- A person can bind a key to any action, including one that ships with none.
- A person can change or remove a key that ships with steg.
- The palette and the tooltips show the key as the person has bound it.
- A clash between two bindings, or a binding to an action that does not exist, is reported to the person.

Not in this intent: key sequences (doc-10 R30) and named key modes (R31, and the key modes in R40), which are for a second intent that depends on this one, not yet written.

## Affected users and systems

- A person using steg on one Mac, who wants keys of their own.
- The app and `steg-ui`: the keys, the palette and the tooltips.
- The Python config, which R40 says holds bindings. This intent depends on the intent `keep-settings-in-a-python-config`, which was not on `main` when this was drafted.
- `steg-sdk` and the server, as far as the bindings or the actions have to be known outside the app (doc-1, principle 3: "every UI action has an API equivalent").

## Constraints

- A key that is not bound reaches the terminal unchanged (doc-10 R29).
- Steg is fully usable with no config file, with the keys it ships with (doc-10 R22, R28).
- The Python config is the only file a person's settings are kept in, and steg never writes to it (decision-9).
- A config with errors leaves the previous one in force (doc-12 R48).
- Quitting the app still works with no window open.

## Open questions

### Q1: Which release is R28 in?

doc-1 section 6 and doc-10 put R28 in M1, and R40 in M2. The audit of 2026-12 against the design, which is not in this repository, recommends moving R28 to M2 with the config file. This intent is drafted on that recommendation, but no accepted document says so. Recommendation: confirm M2 and change doc-1 and doc-10. If it is not confirmed, M1 is not finished without this intent.

### Q2: What does "any action" cover?

Opening the palette and quitting are not in the table of actions, and resizing a pane has no action today. Recommendation: opening the palette and quitting can be bound. An action added later, such as resizing from the keyboard (`use-the-window-without-a-mouse`, proposed separately), can be bound like any other.

### Q3: Where is a clash or an unknown action reported?

Recommendation: by the same check of the config that R48 asks for, and in the window when the config is loaded.

### Q4: Are the bindings a plugin registers part of this?

doc-12 R43 has plugins register actions and key bindings. Recommendation: leave them to the work on plugins, and only let the person's config bind an action by name.
