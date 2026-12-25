---
kind: task
step: 2
delivers: []
size: 5
---
# Task: The name field and the rules for what is typed in it

## What to build

Step 2 of the plan: groundwork for renaming (spec R3, R4, R6, R8, R10). Nothing in the window changes. It is a 5 because it is a text field with input-method composition, selection and clipboard, plus a drawn molecule. It is not split: the molecule draws exactly the state the rules hold.

`crates/app/src/rename.rs` (new, declared in `crates/app/src/lib.rs`), decided with no window:

- What the field holds, its caret and its selection, with the old name selected at first: Left, Right, Backspace, Forward Delete, Cmd-A, Cmd-C, Cmd-X, Cmd-V (first line only), a press that places the caret, and an input method's marked text at the caret. No control character gets in, whether typed, pasted or in the name the field opens with. GPUI's `examples/input.rs` is the model (decision-11). `find.rs` and `palette.rs` only edit at the end and are not reused.
- What a save sends, from the text the field opened with, the text now and the thing's label now: nothing when the text is as opened; `unset` with `label: true` when it is empty or only spaces and there is a label, nothing when there is none; else `set` with the text, spaces at both ends left off. Control characters removed on opening do not count as a change.
- The state: closed; editing a tab or a session by identifier; sent after Return and waiting; keyboard held (spec R10), with the key whose repeats are spent.

`crates/ui/src/molecules/name_field.rs` (new), given the text, caret, selection, marked range, width and session colour, draws spec R3: 22px high, 6px at each side, 6px corners, `surface.ground`, text colour at weight 600, caret and selection tint in the session's colour, a long name scrolled to keep the caret in view. Read card "Renaming a tab or a session" (`project/States.dc.html` in the design artifact, decision-10) before drawing, and use its named tokens. Add it to `crates/ui/src/molecules/mod.rs` and to `crates/ui/gallery/main.rs`, where a person can look at it.

## Done when

- Unit tests in `rename.rs` cover each key and edit above, a title and a paste holding control characters, and what a save sends for an unchanged, emptied, all-spaces and padded name, with and without a label.
- The gallery shows the field in light and dark, and the pull request carries an image of it with each value of R3 cited to the card.
- The window behaves as before.
- `just check` passes.
