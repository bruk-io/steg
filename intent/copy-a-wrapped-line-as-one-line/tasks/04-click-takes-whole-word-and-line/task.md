---
kind: task
step: 4
delivers: [R4, R5, R6]
depends: [03-drag-copies-one-line]
size: 5
---
# Task: Double-click and triple-click take the whole word and line

## What to build

Plan step 4. Builds on task 03, where `ScreenRows` and `Selection` carry each row's wrap entry. One task, because a unit that stopped at the rows the window holds would copy part of a line.

The design artifact (decision-10), version `1798168242-fe7a`, names a `selection` colour for each theme (`project/Details.dc.html`, `project/Tokens.dc.html`). It is silent on which cells a selection covers, on wrapped lines and on double- or triple-click in a pane. Nothing new is drawn: the highlight keeps its colour.

- New `crates/app/src/reach.rs`, declared in `lib.rs`: a pure function from a cell, a granularity and a reading of rows with their entries to either the whole span or the `RowId` it needs next. Backwards, it needs the row above to know whether that wraps into this one, unless this row is `oldest_row`. Forwards, it needs the next row only when this one wraps. A word stops at the first grapheme `is_in_a_word` (`selection.rs`) refuses, the filled blanks of a wrapping row included.
- The same module holds a pending gesture: the pressed cell, the granularity, the latest pointer cell, the rows gathered, and whether the button is up. It asks for pages of `MAX_PAGE_ROWS`, ending at the needed row going up and starting at it going down, never below `oldest_row`, and goes on from the last row of a short page.
- `crates/app/src/window.rs`: send these requests with `Writer::call` (`send_call`, method `pane.page`) and match the answer by its tag in `take_call_reply`. Leave `Scrollback`'s one request and the view alone; `client.rs` needs no new message. The fetched rows go into the `Selection`'s own copy, not the scrollback.
- While it is pending there is no highlight and Cmd-C leaves the clipboard alone. When the rows are there, build the `Selection` and extend it to the latest pointer cell. Drop the pending gesture on a refused or failed request, on a new left press, on a change of epoch or of the alternate screen, on the pane going, and when the pressed row's text changes. An empty page for rows below the newest `oldest_row` means those rows are gone: resolve again from the new floor and keep the break (spec R6).
- A drag by word or line whose target needs rows not held leaves the range where it was until they arrive, by the same mechanism.
- `crates/app/src/selection.rs`: `Selection::begin` and `extend` take their spans from `reach.rs`; `unit_at` stays as the reading within one row.

A 5: the answer arrives after the gesture while output, scrolling and another click go on, the plan's riskiest step. Not split, for the reason above.

To try: triple-click and double-click a wrapped address, also one that starts above the top of the window. A triple-click on the screen's top row while following the live screen now waits for one page.

## Done when

- `reach.rs` tests cover a line with rows above and below the held ones, short and empty pages, the floor moving, no entries (an older server) and a pruned row above.
- `reach.rs` and `window.rs` tests cover a word over a wrap, an address over three rows and a word ending at a filled blank.
- `window.rs` tests show that a triple-click and a double-click needing unheld rows select nothing and Cmd-C leaves the clipboard while pending and after a refusal, then select the whole line or word when the reply arrives.
- `window.rs` tests show that a reply arriving after each of these, while the gesture was pending, selects nothing and leaves the clipboard alone: a new left press, a change of epoch or of the alternate screen, the pane going, and a change of the pressed row's text.
- `window.rs` tests show that a word drag and a line drag onto unheld rows leave the range as it was, then extend it when the rows arrive.
- A negative control with the fetch removed shows part of a line selected.
- Cmd-C never copies text outside the highlighted range.
- One to five stills of the highlight over a wrapped line are attached to the pull request.
- `just check` passes.
