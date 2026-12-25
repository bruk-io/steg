---
kind: spec
---
# Spec: Every control in the window works from the keyboard and with VoiceOver

An agent drafted this spec from an intent an agent drafted. Where it takes a recommendation,
or decides something the intent and the design leave open, the owner has not confirmed it.

The design is the artifact of decision-10, read on 2026-12-25 at version `1798168242-fe7a`.

**Controls**, below, are what the window draws that a person can act on. In the bar: each
tab, its close button, the new tab button, each session chip, the new session button and the
palette's button. The buttons in the current pane's caption, each split handle, the two
buttons beside the find field, the "New session" button of the empty window, and the
palette's field and rows. A control that a later intent adds is one too. macOS's traffic
lights are macOS's own (C5).

Keyboard focus **on a control** is the window's own. It is not the pane or tab focus that the
server holds (decision-5). **The terminal has the keyboard** when no control, palette or find
field does.

## Requirements

### R1: ⇧⌘B moves keyboard focus from the terminal to the shown tab

The palette lists it as "Window: Focus controls", with the key beside it. With no session
open it goes to the first session chip, or to "New session" where there is no chip. It does
nothing while the palette is open. With the find field open it closes the field, then does
the same. The key is not confirmed (C1).

### R2: Tab, Shift-Tab and the arrow keys move keyboard focus through every control outside the palette and the find field

The order, forward, is: the bar from left to right, each tab followed by its close button;
the current pane's caption buttons from left to right; then each split handle, in the order
of the panes before them. In the empty window "New session" follows the bar. It goes round at
both ends. Tab, → and ↓ go forward; Shift-Tab, ← and ↑ go back. On a split handle the arrows
do what R7 says instead.

A tab that is scrolled out of the bar is scrolled into view when it takes focus. A chip or a
caption button that is not drawn for lack of room is not in the order; what it does is still
reached by its key or the palette.

### R3: Return or Space on a control does what a click on it does

It asks first wherever a click asks first (`a-window-to-work-in` R37, R38). One press acts
once, however long the key is held. On a split handle it makes the two sides equal, which is
the pointer's double click (`project/Molecules.dc.html`, card 07). On a button that cannot be
used it does nothing.

### R4: Escape returns keyboard focus to the terminal from any control

So do:

- ⇧⌘B again.
- A press of the pointer anywhere, which also does what it does today.
- Any other bound shortcut, which then does what it does today, except paste. ⌘V, or whatever
  key is bound to "Pane: Paste", only returns focus to the terminal and pastes nothing (R5); a
  second press pastes. In the palette's field and the find field it pastes into the field, as
  today.
- Using a control, other than a split handle or a find button (R13), once what it does has
  happened. Where it opens the palette, the terminal has the keyboard when the palette closes.

### R5: While a control has keyboard focus, nothing typed reaches a program

No key, paste or input-method text is sent. The key that returns focus to the terminal, or
that used a control, is spent: held down, it does not repeat into the pane. Moving focus
among controls sends nothing to any program, and changes no pane, tab or session on the
server. The current pane's cursor is drawn hollow, as `drawing-defects-seen-on-first-use` R2
has it for a pane without keyboard focus.

### R6: When the control with keyboard focus goes away, focus moves to the shown tab

With no session open it moves to "New session". A caption button belongs to its pane, and a
split handle to the two panes beside it: when the current pane changes, or one of those panes
goes, from this window or another client, focus does not move to the button or handle that
took its place. So a Return pressed a moment later closes nothing.

### R7: The arrow keys resize a split while its handle has keyboard focus

← and → move an upright border, ↑ and ↓ a level one, one character cell for each press,
repeating while the key is held. The other two arrows do nothing. The border stops where a
drag stops it, at the smallest pane (`project/Organisms.dc.html`, "Pane layout"). Tab and
Shift-Tab still leave the handle. Every client sees the new layout, as after a drag.

### R8: The palette lists four actions that move the current pane's border

"Pane: Move border left", "right", "up" and "down". Each moves a border of the current pane
one cell that way: for left and right, the border on its right, or on its left where it has
none on the right; for up and down, the border below it, or above it. With no border that
way, or at the smallest pane, nothing happens. None ships with a key.

### R9: The control with keyboard focus shows the design's focus ring

"A 2px ring in the session colour, 2px clear of the control, shown only when focus arrives
from the keyboard", with a 12px corner round a control with an 8px one
(`project/Details.dc.html`, "Focus ring"). It is drawn whole, cut off by neither the bar nor
the edge of the window, and nothing moves when it comes or goes. It stays while the pointer
moves. A click never shows it. A split handle shows its pill with it, in the outline colour
(`project/Molecules.dc.html`, card 07). The palette shows its selected row as it does today,
with no ring.

### R10: A tab with keyboard focus, or whose close button has it, shows the close button in its slot

"Under the pointer, or with keyboard focus, it shows the close button in the same place"
(`project/Molecules.dc.html`, card 01).

### R11: A button that is only an icon shows its tooltip after half a second of keyboard focus

It is the tooltip of `a-window-to-work-in` R53, with the same words, place, look and Reduce
Motion form (`project/Atoms.dc.html`, card 08, "shown for keyboard focus"). It goes when
focus leaves the button, and on the other events of that spec's R54. One tooltip shows at a
time, and the one asked for last wins.

### R12: VoiceOver says each control's name, role and state

| Control | Name | Role | State |
|---|---|---|---|
| A tab | its title | tab | selected or not; running, finished or failed where it has a ring |
| A tab's close button | "Close tab" and the title | button | |
| New tab, new session, palette | as the tooltip names it | button | |
| A session chip | the session's whole name, also when drawn short | button | |
| A caption button | as the tooltip names it | button | unavailable, where it is muted |
| A split handle | "Resize" | splitter | upright or level |
| "New session" in the empty window | its label | button | |
| A find button | as the tooltip names it | button | |

Where the pinned GPUI cannot give a state its own form, the word is part of the name.

### R13: The palette and the find field's buttons are usable with VoiceOver

VoiceOver says what the palette's field is and what is typed in it, each row's title and
shortcut, and which row is selected, as the selection moves. Where the palette asks a
question, it says the question and the answers. With the find field open, Tab moves from the
field to "Next match", to "Close search" and back; on those buttons typed text does nothing
and Escape closes the search,
as `a-window-to-work-in` R42 has it. "Next match" keeps keyboard focus when used.

### R14: A press or focus from VoiceOver acts on that control alone

A press does what a click on the control does, asking first where a click asks. It does not
act on whatever else is at the control's place on screen. VoiceOver moving keyboard focus to
a control is the same as the keyboard doing so: R5 and R6 hold.

### R15: VoiceOver is given no program's output

Each pane is named as its caption is, and says whether it is the current one and whether its
program has ended. Nothing else of a pane, and no text a program printed, is given to
assistive technology. The titles and folders that the window draws are (C2).

## Design

**Which control has the keyboard.** The app holds it as one value: none, or a control named
by what it acts on (tab id, session id, pane id and button, or the divider's two panes). The
order of R2 and the fallback of R6 are pure functions of what is drawn and that value, in
`crates/app/src/controls.rs` (new), tested with no window. Each control has a focus handle of
its own, so that VoiceOver's focus and the app's agree. Today all the tabs and chips share
one, `tab_focus` (`crates/app/src/window.rs`), so a ring would show on all of them at once.

**The ring.** GPUI's `focus_visible` is not enough for R9: at the pinned commit it is drawn
only while the last input was a key, and a pointer movement ends that
(`crates/gpui/src/window.rs`, `last_input_modality`). So the app says which control shows the
ring, and a component is told, as it is told of hover (`steg-ui`'s `molecules/tab.rs`). The
ring is one atom, `crates/ui/src/atoms/focus_ring.rs` (new), laid over the control so that it
takes no room. It replaces the inner border that `tab.rs` and `session_chip.rs` draw now.
The tabs' row clips what leaves it (`crates/app/src/tabs.rs`) and its inset is 2px, so the
ring has to be drawn outside that clip.

**Keys.** `crates/app/src/actions.rs` gains "Window: Focus controls" on ⇧⌘B and the four
actions of R8. Every key in that table holds Cmd, and no Cmd key is sent to a program
(`keys.rs`). `on_key_down` (`window.rs`) asks, after the palette and the find field, whether
a control has the keyboard, and then nothing falls through to a program. GPUI turns Return
and Space on a focused element into a click only when the key is let go
(`elements/div.rs`); the app must not let that key, or its release, act twice.

**Action names.** In the form `bind-your-own-keys` gives its list, the five actions are
`window.focus-controls`, `pane.move-border-left`, `pane.move-border-right`,
`pane.move-border-up` and `pane.move-border-down`. Whichever of the two intents is built second
adds them to that list.

**Resizing.** R7 and R8 send `pane.resize` with `direction` and `by`, which the drag already
sends (`window.rs`, `drive_drag`) and the CLI has (doc-2). The limit is the drag's own
(`crates/app/src/divider.rs`), which is larger than the server's floor. As for a drag, one
request is out at a time. No server or SDK change.

**Assistive technology.** `steg-ui`'s components take a name and state and set `role` and
`aria_*`; the app gives the words. Every press is answered through `on_a11y_action`: without
it GPUI imitates a mouse click at the centre of the element (`window.rs`,
`handle_a11y_action`), which R14 forbids. No `set_disabled` is offered on an element at the
pinned commit, hence R12's last line.

**Prove it first.** The first step puts a role and name on one button and records what
VoiceOver says, as doc-17's concern on R125 asks. What cannot be done is written on that
task's pull request and in this intent's plan, not assumed.

**Files.** `crates/app/src/`: `actions.rs`, `controls.rs` (new), `window.rs`, `tabs.rs`,
`caption.rs`, `divider.rs`, `empty.rs`, `palette.rs`, `find.rs`, `tooltip.rs`,
`terminal_element.rs`. `crates/ui/src/`: `atoms/focus_ring.rs` (new), `atoms/icon_button.rs`,
`atoms/button.rs`, `molecules/tab.rs`, `molecules/session_chip.rs`,
`molecules/split_handle.rs`, `molecules/palette_row.rs`, `molecules/palette_input.rs`,
`molecules/pane_caption.rs`, `organisms/palette.rs`. The gallery shows each ring (R124).

**What this ends.** No requirement in force is replaced.

- doc-17 R125 is what this delivers, short of the gaps in C4.
- `a-window-to-work-in`: its concern C-tooltips loses its "Keyboard focus" item. R36's list
  gains five rows. R53 and R54 stand, and R11 adds to them. R35 and R42 stand. R6, R8 and
  R50 to R52 stand: they speak of the pane with the keyboard, and while a control has it no
  Return runs a program.
- `drawing-defects-seen-on-first-use` R2 is followed by R5.

No decision record needs changing. decision-5 is about focus held by the server, and a
window's focus on its own controls is not that; decision-10 is followed where it speaks.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| A program in a pane still receives the keys it receives today, the Tab key included. | Tab and every other key go to the program while the terminal has the keyboard. The one new key holds Cmd (R1), which no program receives. R5 withholds keys only while a person has put focus on a control. |
| What the pointer does to each control does not change. | R4: a press does what it does today and leaves the keyboard with the terminal. R9: no ring from a click. |
| The focus ring and the tooltips look as the design artifact draws them. | R9 and R11. |

## Open questions from intent

### Q1: How does keyboard focus leave a terminal that takes every key, and how does it come back?
- answer: answered

On the intent's recommendation, not confirmed by the owner: one bound key, listed in the
palette, moves focus to the bar; Tab and the arrows move; Escape returns (R1, R2, R4). The
intent leaves the key to the owner; ⇧⌘B is proposed (C1). The design says to try components
with the Tab key and was found to say nothing about leaving a terminal.

### Q2: What can the pinned GPUI offer VoiceOver?
- answer: answered

From the code at the pinned commit (`d01b134`): roles, labels, selected, expanded, toggled,
numeric values, orientation and accessibility actions on an element with an id; no disabled
state on an element. What VoiceOver says in steg's window has not been tried, and is proved
on one control first, on the intent's recommendation (C4).

### Q3: Is VoiceOver reading the terminal's own text included?
- answer: answered

No, on the intent's recommendation, not confirmed by the owner. It is left to an intent of
its own if wanted (R15).

### Q4: How is a split resized from the keyboard?
- answer: answered

On the intent's recommendation, not confirmed by the owner: the arrow keys on a focused
handle (R7), and actions listed in the palette (R8) that `bind-your-own-keys` can bind to
keys. That intent has no key modes: a resize mode (doc-10 R31) belongs to an intent not yet
written.

## Areas of concern

### C1: The key that reaches the controls is a choice nobody has made
- owner: Bruk

⇧⌘B (for "bar") is unused in steg's table and was found on no page of the design. The intent
keeps the key for the owner. Changing it changes one line of the table and this requirement.

### C2: Assistive technology can read what the window shows, and press its controls
- owner: Bruk

Any app the person has let use macOS Accessibility can read the names R12 to R15 give,
which include tab titles, session names and folders, and what is typed in the palette. It can
press the controls. Such an app can already send input, but this hands it the names as text. The safest behaviour is required meanwhile: no program
output (R15), and every press that destroys something asks as a click does (R14). Whether
titles and folders should be given at all is the owner's.

### C3: A keyboard can close something by a key meant for something else
- owner: Bruk

Required meanwhile: focus enters on the shown tab, which closes nothing (R1); one press acts
once (R3); a control that goes away never hands focus to another that closes (R6); no key on
a control reaches a program (R5). What is left is what a click does today: a pane or tab
whose shell is idle closes without asking, and its scrollback goes with it
(`closing-an-idle-pane`). Whether a close from the keyboard should ask more often is the
owner's.

### C4: VoiceOver may not say what R12 to R14 require
- owner: Bruk

Nothing has been tried in steg's window, and GPUI offers an element no disabled state. The
first step finds out. Where a requirement cannot be met with the pinned GPUI, it comes back
to the owner; moving the pin is not part of this intent.

### C5: The traffic lights are left to macOS
- owner: Bruk

The intent says every control in the window. The three traffic lights are macOS's own
buttons, which steg only moves. They are not in R2's order and steg gives them no ring. What
VoiceOver says of them where steg puts them was not checked. Proposed: leave them.

### C6: What this spec decided where the intent and the design are silent
- owner: Bruk

The order and wrapping of R2, and arrows moving focus outside a handle; Return and Space;
using a control returning to the terminal; the hollow cursor (R5); where focus goes when a
control goes (R6); one cell a press, and which border R8 moves; the names in R12. The design
was silent on each where its pages were searched for focus, keyboard, VoiceOver, Escape,
resize and tooltip.
