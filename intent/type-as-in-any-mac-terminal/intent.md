---
kind: intent
author: Bruk Habtu
---
# Intent: Option characters and the usual Mac editing keys work in a pane

## Problem

An agent drafted this intent. Nobody has asked for it, and its author has not said any of it: it rests on reading `crates/app/src/keys.rs` on `main`, on the accepted intent `a-terminal-to-use-every-day` and its spec, and on Rex's published Mac settings. The faults below were read in the code. None was tried in the app.

- Option held with a printable key sends Escape and the base key, not the character the keyboard layout gives (rule 8 of `key_to_bytes`). So characters typed with Option, such as `£` or `é`, or `#` on a UK layout, cannot be typed in a pane.
- Cmd with the Left arrow, the Right arrow or Backspace sends nothing (rule 1). At a prompt, these do not move to the start or end of the line, or delete back to its start.

The first is what an accepted spec asks for: R9 of `a-terminal-to-use-every-day` chose Option as Alt, and its plan records that this "takes away macOS's own Option-composed characters" and that a setting for the other behaviour was out of that cut. The second follows a rule `keys.rs` takes from an earlier plan (TASK-1.121: "Cmd combinations never sent to the program"), while doc-10 R29 (M1) says "A key that is not bound reaches the terminal unchanged".

Rex has a Mac setting, "Option key": "Choose whether the Option key sends Alt or types special characters."

## Proposed outcome

- In a pane, a person can type every character their keyboard layout offers with Option, including by a dead key such as Option-E then E, or can choose that Option does so.
- A person who wants Option to act as Alt can have that.
- At a shell prompt, Cmd-Left moves to the start of the line and Cmd-Right to its end.
- At a shell prompt, Cmd-Backspace deletes from the cursor back to the start of the line.

## Affected users and systems

- A person typing in a pane, above all one whose layout puts everyday characters behind Option.
- Programs in panes that read Alt or line-editing keys: shells, editors and coding agents.
- The app, where keys become bytes. If the choice about Option is a setting, also the SDK, the kernel, the server and the CLI, since a setting is remembered by the server and reachable through the one API.

## Constraints

- Option with Left, Right and Backspace still moves and deletes by word, as R9 has it.
- Ctrl, Shift and Alt with the arrows, Home, End, Page Up, Page Down and Delete still send what R9 says.
- The app's own Cmd shortcuts, including copy, paste and those that move between panes, keep doing what they do, and no program receives them.
- Steg works with no configuration.
- Nothing is copied from Rex's code, names or art (doc-13 R59 and the licence rule).
- `press-shift-return-and-other-exact-keys`, proposed separately, encodes keys for programs that ask for the kitty keyboard protocol. The choice made here about Option holds there too: when Option types a character, the program is sent that character, not Alt. Its constraint that keys keep sending today's bytes to a program that has not asked for the protocol does not cover the keys this intent changes on purpose: Option with a character, and Cmd with Left, Right and Backspace. Whichever is built second keeps the other's outcomes.

## Open questions

### Q1: Does this belong in M1?

No M1 requirement names Option characters or these editing keys. Recommendation: M1, because a person who cannot type a character their layout offers cannot use steg as a daily terminal. This is a proposal, not a decision anyone has made.

### Q2: With no configuration, does Option type characters or act as Alt?

Changing the default changes R9 of an accepted spec, and Alt-letter shortcuts in shells and editors would then need the choice. Recommendation: type characters by default, keeping word motion on Option with Left, Right and Backspace, and offer Alt as the choice.

### Q3: Can the left and right Option keys differ?

Recommendation: not at first; one choice for both. Add it if someone asks.

### Q4: If the choice is a setting, is it acceptable that it lasts only until the server stops?

decision-9 says that in the first release a setting is an override the server remembers, and doc-2 that it lasts until changed or until the server stops. A person who has to choose Alt would choose it again after each restart. Recommendation: accept that for M1, and make the default the one most people need.

### Q5: Do the faults show in the running app as the code reads?

Recommendation: try both on a UK or US layout before the spec is written.
