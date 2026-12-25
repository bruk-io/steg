---
kind: task
step: 3
delivers: [R1, R2, R3, R6, R10]
depends: [02-api-says-which-rows-wrap]
size: 3
---
# Task: A drag across a wrap copies one line

## What to build

Plan step 3. Uses the `wraps` field of `Screen`, `ScreenUpdate::Delta` and `Page` from task 02.

The design artifact (decision-10), version `1798168242-fe7a`, names a `selection` colour for each theme (`project/Details.dc.html`, `project/Tokens.dc.html`). It is silent on which cells a selection covers, on wrapped lines and on double- or triple-click in a pane. Nothing new is drawn: the highlight keeps its colour.

- `crates/app/src/model.rs`: hold the list, replaced whole by every `Full` and `Delta`.
- `crates/app/src/scrollback.rs`: hold each fetched row with its entry, so eviction, `clear` and a replacing page cannot separate them. `row_at` stays; add the matching reading of the entry, from the held rows or from the live list.
- `crates/app/src/selection.rs`: `ScreenRows` gives each row with its entry, and `Selection` keeps both in its own copy, so a row that scrolls off keeps its fact. `Selection::text` puts nothing after a selected row that wraps, fills it with spaces up to its columns, and trims trailing blanks from each line so formed, not from each row. `observe` refreshes the entries with the rows; a wrap mark alone does not end a selection, since its text has not changed.
- `crates/app/src/window.rs`: pass the model's list into `ScreenRows`. Cmd-C (`text_to_copy`) and Cmd-V are otherwise untouched.
- With a server from before task 02 the lists are empty and every break is kept.
- The client counts a row's columns from its graphemes (`columns_per_grapheme` in `model.rs`) and the server from cells; where they disagree the filled spaces are wrong, so the cases below include wide and combined characters.
- `a-program-copies-to-clipboard` owns writing the clipboard for a program. Add nothing for that here; whichever is built second runs the R10 test against the other.

To try: drag across a wrapped command, Cmd-C, Cmd-V.

## Done when

- `selection.rs` tests show a drag over wrapped rows copying one line and over unwrapped rows copying two, on the live screen, in scrollback and across both, with trailing blanks trimmed from each formed line.
- `selection.rs` covers the same inputs and expected text as task 01's kernel tests: a line over two and three rows; a space, and unwritten cells, at the end of a wrapping row; a wide character that did not fit; a combined character; a line exactly the width ended by a newline; rows placed one at a time with the cursor.
- `selection.rs` tests with no entries (an older server) keep every break.
- A `window.rs` test shows that a clipboard written by something else leaves the selection as it was and Cmd-V pastes it.
- The existing tests of dragging, clicking, dropping a selection and pasting pass.
- Each new test was shown failing with its mechanism removed.
- The pull request shows the highlight over a wrapped line and the pasted result of a drag, Cmd-C, Cmd-V.
- `just check` passes.
