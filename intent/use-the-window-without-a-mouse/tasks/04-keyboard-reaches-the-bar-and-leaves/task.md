---
kind: task
step: 4
delivers: [R1, R3, R4, R5, R10]
depends: [03-focus-ring-drawn-whole]
size: 5
---
# Task: Shift-Cmd-B moves the keyboard to the bar, round it and back

## What to build

The first of two parts of step 4 of the plan: entering, moving among and leaving the bar's controls. Task 05 is the other part (Return and Space). This is a 5 because every key now passes a new branch, and a fault either types into a program from a control or leaves the keyboard nowhere. It is not split further: focus on a control without keys being withheld from programs would not be safe to merge. It delivers R1, R4, R5, R10 and R2 for the bar; read them in `intent/use-the-window-without-a-mouse/spec.md`.

- `crates/app/src/controls.rs` (new), no window, listed in `lib.rs`: `enum Control` (`Tab(TabId)`, `CloseTab(TabId)`, `NewTab`, `Session(SessionId)`, `NewSession`, `Palette`; later tasks add more); `struct Drawn` (the tabs and chips drawn now, later more); `order(&Drawn)` (the bar left to right, each tab followed by its close button); `step(order, from, forward)`, going round; `resolve(&Drawn, Option<Control>)`, the control itself or, when it is not in the order, the shown tab, else "New session"; `meaning(keystroke, is_held)` for a key pressed while a control has the keyboard: forward (Tab, right, down), back (Shift-Tab, left, up), arrow, use, leave (Escape), nothing. `Control`'s matches have no wildcard arm.
- `actions.rs`: `Action::FocusControls`, `COMMAND_SHIFT` "b", "Window: Focus controls". It goes to the shown tab; with no session to the first drawn chip, else "New session". It does nothing with the palette open; from the find field it closes the field first. Update the `TABLE` tests. If `crates/sdk/src/action.rs` is on `main`, add `window.focus-controls` there.
- `window.rs`: `Attachment` gains `control: Option<Control>`. `on_key_down` asks, after the palette and the find field: with a control, `action_for` first (Shift-Cmd-B leaves; Paste leaves and pastes nothing; any other action leaves and then runs), then `controls::meaning`, and nothing ever reaches `press_return` or `type_key`. `send_typed` and `paste` also refuse while a control is set, so input-method text cannot get through. The key that leaves is spent (`spend_key`). Entering drops a composition.
- `window.rs` holds one `FocusHandle` per `Control`, in place of the shared `tab_focus`, and keeps GPUI's focus and `control` the same: whatever changes `control` calls `window.focus` at once, and a focus that moved on its own (VoiceOver) is adopted in `render`. A root `capture_any_mouse_down` calls `window.prevent_default()`, clears `control` and focuses the terminal, then the press does what it does today. GPUI sends keys to the root only when the focused element is not drawn, so a control that goes must give focus back in the same frame; apply `resolve` before a key is read as well as at render.
- `terminal_element.rs`: `terminal` takes whether the terminal has the keyboard; when it does not, the cursor is hollow and still. The pane's fill still follows `pane_focused`.
- `tabs.rs`: render records the drawn chips (`arranged.drawn`); `Row::settle` brings a focused tab into view as it does the shown one; a tab whose `Tab` or `CloseTab` has focus draws the close button in its slot (design `project/Molecules.dc.html`, card 01: "Under the pointer, or with keyboard focus, it shows the close button in the same place").
- The ring of task 03 follows `control`. A session chip keeps the border it draws today, shown from `control` or its focus handle, with no new value.

Return and Space do nothing on a control in this task; they must still reach no program. That needs more than leaving them unhandled. Each control now has GPUI focus and an `on_click`, and GPUI records an unmodified Return or Space going down on the focused element and fires its click when the key comes up (`elements/div.rs`, `pending_keyboard_down`), so "Close tab" would close its tab on release. A root `capture_key_down` calls `window.prevent_default()` for unmodified Return and Space while `control` is set, which stops that recording. No test or scenario here sends a key release, so a person proves it.

If `crates/app/src/rename.rs` is on `main`, an open name field is asked before a control, and "Window: Focus controls" does nothing while it is open (`intent/rename-tabs-and-sessions-in-the-window/spec.md`, R5).

Window tests: `crates/app/src/window/controls.rs` (new; the existing window tests of this kind are in `window/attachment_tests/`). New scenarios `crates/app/scenarios/focus-controls.toml` and `focus-controls-dark.toml`. In a scenario, a key that must reach no program is a step confirmed with `NoOutput` followed by a wait.

## Done when

- Shift-Cmd-B reaches the shown tab, a chip or "New session" as above, is listed in the palette with its key, and does nothing with the palette open.
- Tab, Shift-Tab and the arrows go round the bar both ways; a chip not drawn is skipped; a scrolled-out tab scrolls into view.
- Escape, Shift-Cmd-B, a pointer press, Cmd-V (nothing pasted; a second pastes) and another shortcut each return the keyboard to the terminal.
- Tests show that letters, Tab, Ctrl-C, Return, Space, paste and committed input-method text send the server nothing while a control has focus, and that the leaving key does not repeat into the pane.
- A person records on the pull request that with focus on "Close tab", holding Return and letting go does nothing, and the same for Space.
- With keyboard focus on a tab and on a button, moving the pointer without pressing leaves the ring drawn, shown by a window test or a scenario step with a pointer move, or recorded by a person.
- If `rename.rs` is on `main`, a test shows that Shift-Cmd-B with a name field open leaves the field open and moves no focus.
- A focused tab closed by another client sends focus to the shown tab; with the session ended, to "New session".
- The stills show the ring on a tab and a button, the close button in the focused tab's slot and a hollow cursor, in light and dark, with no ring after a click and nothing moved; they are on the pull request.
- `just check` passes.
