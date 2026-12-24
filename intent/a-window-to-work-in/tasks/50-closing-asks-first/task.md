---
kind: task
step: 31
delivers: [R37]
depends: [48-run-an-action, 49-what-blocks-a-close]
size: 3
---
# Task: Closing a pane or a tab that is running asks first

## What to build

One thing a person sees: closing a pane or a tab with something running asks first, and says what. Today the close is refused and nothing says so.

Plan Step 31, all of it: read it first, with R37 in the spec and the design artifact's "Closing something that is still running" (`project/States.dc.html`). In short:

- A refused close reads `pane.list` for its tab, then opens the question as a state of the palette, unless the palette is open by then.
- `crates/app/src/closing.rs` (new) turns the records into the words, and into whether to force. After "Nothing is running" the close is sent without force, and a refusal asks again.

Two cases the plan does not spell out:

- **The pane is not in the reading.** Closing a pane reads its whole tab, which can answer without that pane when it has just closed or moved. Then there is no question, and the close is forgotten.
- **The rest of a double click.** The question can open between the two clicks on a close button. A press that belongs to a click begun before the question was drawn (`click_count` above 1), and its release, do nothing: they choose no row, and do not count as a click outside.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- The words are tested in `closing.rs` for each case R37 names, with the field and without it.
- Tests: keeping sends nothing; "Close anyway" sends one forced close, of that target; Cmd-W, Cmd-P, the refusal, Down and Return send no forced close; "Pane: Close" with Return held leaves the question open; "Nothing is running in it now" is confirmed without force, refused, and asked again.
- A test that a reading without the pane opens no question.
- A test that the second press of a double click, over "Close anyway" and outside the box, leaves the question open and sends nothing, and that a fresh click then answers it.
- `close-asks-first.toml` closes a tab running `sleep`, kept and then closed, with a still on the pull request.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try: `sleep 100`, Cmd-W, Return, then Cmd-W again and "Close anyway".
