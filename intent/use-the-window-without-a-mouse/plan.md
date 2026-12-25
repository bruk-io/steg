---
kind: plan
---
# Plan: Every control in the window works from the keyboard and with VoiceOver

## Files that change

- crates/app/src/actions.rs
- crates/app/src/controls.rs (new)
- crates/app/src/lib.rs
- crates/app/src/window.rs
- crates/app/src/window/controls.rs (new)
- crates/app/src/tabs.rs
- crates/app/src/caption.rs
- crates/app/src/divider.rs
- crates/app/src/empty.rs
- crates/app/src/palette.rs
- crates/app/src/find.rs
- crates/app/src/tooltip.rs
- crates/app/src/terminal_element.rs
- crates/app/scenarios/focus-controls.toml (new)
- crates/app/scenarios/focus-controls-dark.toml (new)
- crates/app/scenarios/focus-split-handle.toml (new)
- crates/app/scenarios/focus-tooltip.toml (new)
- crates/ui/src/atoms/focus_ring.rs (new)
- crates/ui/src/atoms/mod.rs
- crates/ui/src/atoms/icon_button.rs
- crates/ui/src/atoms/button.rs
- crates/ui/src/molecules/tab.rs
- crates/ui/src/molecules/session_chip.rs
- crates/ui/src/molecules/split_handle.rs
- crates/ui/src/molecules/palette_row.rs
- crates/ui/src/molecules/palette_input.rs
- crates/ui/src/molecules/pane_caption.rs
- crates/ui/src/organisms/palette.rs
- crates/ui/gallery/main.rs

## Order of work

**What must land first.** Nothing. No other intent has to be built before this one, no child intent and no decision record changes, and no server, sdk or CLI change is needed (`pane.resize` with `direction` and `by` is on `main`). The GPUI pin does not move.

**Who owns what.** This plan owns `crates/app/src/controls.rs` (which control has the keyboard, the order, the names), the focus ring atom and the four "Move border" actions. A later intent that adds a control or an action adds it here, in these places:

- `bind-your-own-keys` owns the list of action names (`crates/sdk/src/action.rs`, not on `main`). If it is built first, steps 2 and 4 add `window.focus-controls` and `pane.move-border-left`, `-right`, `-up` and `-down` to that list, with `shift-cmd-b` for the first and no key for the others, and its test fails until they do. If it is built second, its first step takes them from `TABLE`.
- `put-the-bar-on-the-side`, `fill-the-tab-with-one-pane`, `float-a-pane-above-the-splits` and `rename-tabs-and-sessions-in-the-window` add controls. Whichever is built second adds them to the order of R2 and the names of R12; `Control`'s matches have no wildcard arm, so a new one does not compile without both. Renaming fields are theirs; nothing for them is built here.
- `move-through-scrollback-from-the-keyboard.R11` acts on the pane with keyboard focus. Its keys are bound shortcuts, so R4 returns to the terminal first.
- `drawing-defects-seen-on-first-use.R2` owns the hollow cursor. Step 4 only tells it that the terminal does not have the keyboard.

All of these edit `window.rs`, so their builds go one at a time, in any order.

### Step 1: Prove what VoiceOver says, on the palette's button

On the bar's palette button only: `crates/ui/src/atoms/icon_button.rs` takes a name and a press callback and sets `role(Role::Button)`, `aria_label` and `on_a11y_action(Action::Click, ..)`; `tabs.rs` gives "Command palette"; `window.rs` answers the press with `click_in_bar(tabs::Click::Palette, 1)`. Without `on_a11y_action`, GPUI clicks the centre of the element (`window.rs`, `handle_a11y_action`, at the pin), which R14 forbids.

Then a person, with VoiceOver and with Accessibility Inspector, records on the pull request: what is said for the button; whether pressing it opens the palette; whether VoiceOver's focus follows the app's focus; and whether `aria_active_descendant` is honoured when the focused ancestor is an element with an id and a role (step 9 needs it). What cannot be done is written there and added to this plan's risks by its own pull request. If a name or role is not spoken at all, stop and take it to the owner (C4); steps 2 to 7 do not depend on the answer and may go on.

A person can try it: VoiceOver finds and presses the palette button.

### Step 2: The palette moves the current pane's border

- delivers: R8

- `actions.rs`: `PaneAction::MoveBorder(Direction)` and four `TABLE` entries with `key: None`, titled "Pane: Move border left", "right", "up" and "down", after "Pane: Go down". `PaneAction::repeats` is true for it. The table's length and `every_action_but_the_digits_is_listed_with_its_key` follow.
- `divider.rs`: a pure function that finds the split a pane's border belongs to (for left and right the border on its right, else its left; for up and down the one below, else above; `Layout::bordering_split`), and `Drag::nudge`, which moves `wanted` by one cell from where it now is, inside the same `limits` a drag uses.
- `window.rs` (`act_on`): makes or reuses `attachment.drag` with `is_held` false, nudges it and calls `drive_drag`, so one `pane.resize` is out at a time and presses made meanwhile add up. No border that way, or at the smallest pane: nothing is sent.

A person can try it: split, open the palette, move the border; `steg pane capture` or a second window shows the new size.

### Step 3: The design's focus ring, drawn whole
- delivers: R9

Groundwork for step 4, which moves keyboard focus.

- `crates/ui/src/atoms/focus_ring.rs` (new): the 2px ring in `theme.focus_ring_colour()`, 2px clear, corner 12px, from `foundations::FOCUS_RING`, drawn over given bounds. The app says which bounds: `window.rs` draws it at the root, after the panes and bar, from the focused control's unclipped bounds (a canvas mark, as `tooltip::Places` does), so the tabs' clip cannot cut it and it takes no room. `project/Details.dc.html`, "Focus ring", is the source.
- `tab.rs` loses `focus_visible` and the `focus_ring` wrapper. `session_chip.rs` keeps its own `focus_visible` border, as today: its ring waits on the open question in Risks.
- The gallery shows the atom.

A person can try it: the gallery shows the ring.

### Step 4: The keyboard reaches the bar, uses it and comes back
- delivers: R1, R3, R4, R5, R10

- `controls.rs` (new), no window: `enum Control` (`Tab(TabId)`, `CloseTab(TabId)`, `NewTab`, `Session(SessionId)`, `NewSession`, `Palette`, and the variants of steps 5, 6 and 9); `struct Drawn` (what is drawn now: tabs, drawn chips, and later caption buttons, dividers, whether the window is empty); `order(&Drawn)`; `step(order, from, forward)`, going round; `resolve(&Drawn, Option<Control>)`, the control itself or, when it is not in the order, the shown tab, else "New session"; and `meaning(keystroke, is_held)` for a key pressed while a control has the keyboard (forward, back, arrow, use, leave, nothing).
- `actions.rs`: `Action::FocusControls`, `COMMAND_SHIFT` "b", "Window: Focus controls". ⇧⌘B goes to the shown tab; with no session to the first drawn chip, else "New session".
- `window.rs`: `Attachment` gains `control: Option<Control>`. `on_key_down` asks, after the palette and the find field: with a control, `action_for` first (⇧⌘B leaves; Paste leaves and pastes nothing; any other action leaves and then runs), then `controls::meaning`, and nothing ever reaches `press_return` or `type_key`. `send_typed` and `paste` also refuse while a control is set, so input-method text cannot get through. A key that leaves is spent (`spend_key`). Entering drops a composition and, from the find field, closes it. It does nothing with the palette open.
- `window.rs` holds one `FocusHandle` per `Control`, in place of the shared `tab_focus`, and keeps GPUI's focus and `control` the same: whatever changes `control` calls `window.focus` at once, and a focus that moved on its own (VoiceOver) is adopted in `render`. A root `capture_any_mouse_down` calls `window.prevent_default()` (so a click focuses no control), clears `control` and focuses the terminal; then the press does what it does today.
- **Using a control.** A root `capture_key_down` calls `window.prevent_default()` for unmodified Return and Space while a control is set, which stops GPUI recording the press that it would turn into a click on release (`elements/div.rs`, `pending_keyboard_down`). The app acts on the key going down, once; `is_held` does nothing. `resolve` is applied before a key is read as well as at render. Use goes through `click_in_bar` with a click count of 1, so it asks where a click asks. Then `control` is cleared, the terminal focused and the key spent. Where it opens the palette the same holds, so the terminal has the keyboard when the palette closes. A muted button does nothing and keeps focus.
- `terminal_element.rs`: `terminal` takes whether the terminal has the keyboard, and the cursor is drawn hollow and still when it does not. The pane's fill still follows `pane_focused`.
- `tabs.rs`: render records the drawn chips (`arranged.drawn`); `Row::settle` brings a focused tab into view as it does the shown one; a tab whose `Tab` or `CloseTab` has focus draws the close button in its slot.

A person can try it: ⇧⌘B, Tab and the arrows round the bar, Return to switch tab, Escape back. Then put focus on "Close tab", hold Return and let go: one thing happens.

### Step 5: Caption buttons and the empty window
- delivers: R3

- `pane_caption.rs` gives a `pub fn shown_controls(width)`; `caption.rs` and `window.rs` put the current pane's buttons in `Drawn` in that order. A button is named by its pane, so a change of current pane sends focus to the shown tab. They are used through `click_in_caption` by step 4's rule.
- `empty.rs` and `button.rs`: "New session" of the empty window is `Control::NewSession` there and follows the bar.

A person can try it: split and close panes without the mouse; end the session and press "New session".

### Step 6: Split handles

- delivers: R2, R3, R6, R7

- `Control::Handle(Divider)`, named by the panes on both sides, in the order of the panes before them, after the caption buttons. `divider.rs` draws the pill in the outline colour while focused (`split_handle::State` gains the focused state; `project/Molecules.dc.html`, card 07) and marks its grab rectangle for the ring.
- On a handle, ← and → (upright) or ↑ and ↓ (level) call step 2's `Drag::nudge` for that divider, held keys included; the other two arrows do nothing; Tab and Shift-Tab leave. Return and Space call `Drag::even_out`, as a double click does, and focus stays.
- With every control now in `order`, the order, the wrapping and each fallback of R6 are complete and tested together, and the gallery shows every ring.

A person can try it: resize with the arrows, even the sides with Return, watch a second client follow.

### Step 7: Tooltips for keyboard focus

- delivers: R11

`tooltip.rs`: `Tooltips::focused(Option<Button>, Moment)` beside `pointer_moved`. It waits, shows and fades as today, and whichever asked last wins: `drawn` no longer lets a pointer that has not moved take over from focus, and `may_begin` (no tooltip while the last input was a key) applies to the pointer only. `window.rs` calls it after moving focus (the root `capture_key_down` has already ended the old one) and marks the icon-only controls. Words, place and look are `a-window-to-work-in.R53`'s (`project/Atoms.dc.html`, card 08).

A person can try it: rest keyboard focus on "New tab" for half a second.

### Step 8: Every control has its name, role and state

- delivers: R12, R14, R15

- `controls.rs`: a pure `described(control, ..)` giving name, role and state as R12's table has them, a state GPUI has no form for being part of the name (running, finished, failed, unavailable).
- The components of R12 (`tab.rs`, `session_chip.rs`, `icon_button.rs`, `button.rs`, `split_handle.rs`) take that and set `role`, `aria_label`, `aria_selected` or `aria_orientation`, and `on_a11y_action` for Click, a muted button's included (doing nothing), so GPUI never imitates a click. The tab's close button is always in the tree: at rest it is drawn as today, with no pointer listener, and has the role, name, focus handle and press only.
- The two find buttons are named here too, as their tooltips name them (`caption.rs`, `find_button`); step 9 makes them focusable.
- A Focus from VoiceOver reaches the control's handle and is adopted as in step 4, ring included.
- `window.rs` gives each pane a node named as its caption is, saying current and ended, with no child text. Nothing adds `text!` to the terminal, the ended words or the captions.

A person can try it: VoiceOver walks the bar, the caption and the handles and presses each.

### Step 9: The palette and the find field with VoiceOver

- delivers: R13

- `palette_input.rs`, `palette_row.rs`, `organisms/palette.rs`, `palette.rs`: the field has a role, a name and the typed text as `aria_value`; the list and rows have roles, each row its title and shortcut, the selected one `aria_selected` and `aria_active_descendant`; a question and its answers are named the same way. A press from VoiceOver on a row is `click_in_palette`, held to `hears_click` as a click is. `window.rs`'s container gets an id and a role so that it is the focused ancestor step 1 proved.
- `find.rs` and `window.rs`: Tab and Shift-Tab go from the field to "Next match", "Close search" and round, as `Control` variants with the same ring and tooltip. On a button, typed text does nothing, Escape closes the search, Return or Space uses it, and "Next match" keeps focus. `pane_caption.rs` names the field.

A person can try it: with VoiceOver, open the palette, move the selection, answer a question; find and step through matches.

## Risks

- **Step 4 is the riskiest.** Every key now passes a new branch, and a fault either types into a program from a control or leaves the keyboard nowhere. GPUI sends keys to the root only when the focused element is not drawn, so a control that goes must give focus back in the same frame. R5 is guarded twice, in `on_key_down` and in `send_typed` and `paste`.
- **Return acting twice.** No test here sends a key release (the scenarios dispatch key presses only), so step 4's `prevent_default` is proved by a person, who holds and releases Return on "Close tab" in that step.
- **C4.** VoiceOver is untried. The accessibility tree is only built when macOS asks for it, so no test or scenario can read it: R12 to R14 rest on pure tests of the words and on a person.
- **Open question: the ring on a session chip.** A chip is 34px in a 40px bar (the design's too: `project/App.dc.html`), so it has 3px above it, and the ring of R9 ("2px clear of the control", `FOCUS_RING.offset`) needs 4px. No other value is in the design or the spec, so none is chosen here. The design artifact, or R9 through a change to the spec, has to say how a chip shows its ring. This blocks only the chip's ring: until then a chip keeps the border it draws today, the other controls get the ring at 2px, and R9 is not met for chips.
- **A split handle's ring.** Card 07 draws the ring round the story's two sample panes with the handle between. Planned: round the handle's grab rectangle.
- **R6 and "New session".** R1 sends ⇧⌘B to a chip first and R6 sends a lost control to "New session"; both are built as written.
- **C1.** ⇧⌘B is one line of `TABLE` if the owner picks another.
- **C2.** Built as required: names only, no program output; titles, session names and typed palette text are given.
- **C3.** Held by R1, R3, R5 and R6 as planned; an idle pane still closes without asking.
- **C5.** The traffic lights are not in the order and get no ring.
- **C6.** The order, one cell a press and the names are built as the spec has them, unconfirmed.

## Proof

Unit and window tests run under `just check`; each scenario under `just capture-scenario <name>`. A key that must reach no program is a scenario step confirmed with `NoOutput` followed by a wait.

- R1: `controls.rs` and `window/controls.rs` tests: ⇧⌘B with tabs, with chips only, with neither, with the palette open and with find open; the palette row in `actions.rs`.
- R2: `controls.rs`: the whole order, both ways round, Shift-Tab and arrows, a chip and a caption button not drawn; `tabs.rs`: a focused tab scrolled into view.
- R3: `window/controls.rs`: Return on each kind of control sends what a click sends, asks where it asks, and a repeat sends nothing; a person holds Return on "Close pane" and on "Split right" and one thing happens.
- R4: `window/controls.rs`: Escape, ⇧⌘B, a press, ⌘V (nothing pasted, the second pastes), another shortcut, and each use; `focus-controls.toml`.
- R5: `window/controls.rs`: letters, Tab, Ctrl-C, paste and committed input-method text send the server nothing, the leaving key does not repeat in; `focus-controls.toml`, whose still shows the hollow cursor.
- R6: `controls.rs` and `window/controls.rs`: the focused tab closed by another client, the current pane changed, a divider's pane gone, the session ended; a Return just after closes nothing.
- R7: `divider.rs` tests of the nudge and its stop; `window/controls.rs`: one `pane.resize` out at a time; `focus-split-handle.toml`.
- R8: `divider.rs`: the border chosen in nested layouts, none, and at the smallest; `window/controls.rs`: the four palette rows' requests.
- R9: `focus-controls.toml` and `focus-controls-dark.toml` stills: a ring on a tab, a button (a chip once its question is answered) and, from `focus-split-handle.toml`, a handle; none after a click; nothing moved. A person checks it stays while the pointer moves, and looks at the gallery.
- R10: `tabs.rs` test; the stills above.
- R11: `tooltip.rs` tests: focus waits half a second, leaves, loses to a later pointer and wins over an earlier one; `focus-tooltip.toml`.
- R12: `controls.rs`: `described` for every row of the table and each state; a person with Accessibility Inspector reads each control.
- R13: `find.rs` and `window/controls.rs` tests of the Tab cycle, typed text, Escape and "Next match" keeping focus; a person with VoiceOver walks the palette, a question and the find buttons.
- R14: a person with VoiceOver presses a tab's close button, a muted split button and a caption button that overlaps a tooltip, and moves focus to a control then types.
- R15: a person runs a program that prints a known word and finds it nowhere in Accessibility Inspector's tree; panes read as R15 says.
