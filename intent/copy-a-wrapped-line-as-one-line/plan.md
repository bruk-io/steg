---
kind: plan
---
# Plan: A long line that wraps is copied and captured as one line

## Files that change

- crates/kernel/src/wrap.rs (new)
- crates/kernel/src/lib.rs
- crates/kernel/src/terminal.rs
- crates/sdk/src/screen.rs
- crates/sdk/src/description/methods/pane.rs
- crates/sdk/src/description/methods/tests.rs
- crates/server/src/pane.rs
- crates/server/src/runtime/input.rs
- crates/server/src/fit.rs
- crates/server/tests/pane_capture.rs
- crates/server/tests/pane_page.rs
- crates/server/tests/attach.rs
- crates/server/tests/large_screen.rs
- crates/server/tests/pane_declare_size.rs
- crates/server/tests/pane_declare_size_old_client_wire.rs
- crates/server/tests/pane_detach_short_id_collision.rs
- crates/server/tests/pane_send.rs
- crates/server/tests/support/resize.rs
- crates/server/tests/kernel_capture_time.rs (new)
- crates/app/src/model.rs
- crates/app/src/scrollback.rs
- crates/app/src/selection.rs
- crates/app/src/reach.rs (new)
- crates/app/src/lib.rs
- crates/app/src/window.rs
- crates/app/src/client.rs
- crates/app/src/startup.rs
- crates/app/src/terminal_element.rs
- crates/app/src/window/attachment_tests/palette/drag_select.rs
- crates/app/src/window/attachment_tests/palette/ended.rs
- crates/app/examples/capture_scenario/wait.rs
- docs/spec/doc-2 - Spec-CLI.md
- docs/spec/doc-14 - Spec-wire-protocol.md

The server tests and the last few app files are listed because they build or take apart `Screen`, `ScreenUpdate::Delta` or `Page`, so a new field may stop them compiling. A file the compiler does not ask about is left alone.

## Order of work

Each step is one pull request, built one at a time, and passes `just check`. Steps 1, 2, 3 and 4 each leave something a person can try.

**The rule every step follows.** Row `r` wraps when the engine marks it wrapped (`is_wrapped`) and marks row `r + 1` as its continuation (`is_wrap_continuation`, both in `third_party/ghostty-vt-patched/src/screen.rs`). Asking for both marks keeps the break in more doubtful cases (C1, R6). The line of a wrapping row runs to the pane's width, or one column short of it when its last cell is `SpacerHead`, the gap before a wide character. Every cell up to there with nothing written in it is one space.

### Step 1: `steg pane capture --unwrap`
- delivers: R2, R3, R7, R8

Nothing on the wire changes.

- `crates/kernel/src/wrap.rs`: the one reading of the rule above, for a row named by an engine `Point`, returning the columns its line runs to or nothing. Declare it in `lib.rs`. `open-links-from-a-pane` puts its logical-line reading in `crates/kernel/src/link.rs` and uses this function for the wrap test; if that file is already there, move its test onto this function. `find.rs` is left as it is.
- `crates/kernel/src/terminal.rs`: a joining form of the text, for either everything kept or the screen's rows only. Keep `Terminal::text` and its formatter call with unwrapping off, so there is still one formatted line for each row. For a wrapping row, take the line without its trailing spaces, count backwards from the row's last column the cells that are blank or hold a lone space, add that many spaces and no newline. A space carrying a combining mark is text. Trim trailing whitespace only once a line is complete. The screen form starts at the screen's first row and reads the active screen, so it works on the alternate screen; the kept form stays empty there, as now.
- `crates/sdk/src/description/methods/pane.rs`: a switch `unwrap` on `pane.capture`, off by default, with details saying what it does. The CLI flag comes from this.
- `crates/server/src/runtime/input.rs`, `crates/server/src/pane.rs`: read `unwrap` with `dispatch::param_bool`, carry it in `PaneCommand::Capture` and `CaptureSender::capture`, and call the kernel's joining forms from `render_capture`. Without it, `render_capture` is as it is.
- The spec's file table puts the joining of screen rows in the server. This plan puts it in the kernel, which knows each cell's width; joining in the server would need a second count of columns.
- `docs/spec/doc-2 - Spec-CLI.md`: add `--unwrap` to the table of recurring flags, to the `pane capture` row of the command table and to the capture row of the Rex comparison.
- Stale marks, before anything is built on them. Kernel tests in `terminal.rs` that write a wrapped line and then: rewrite its first row and its second row by placing the cursor, with and without erasing; erase to end of line, erase the line and erase the display; insert and delete lines and characters; scroll inside a scroll region; resize narrower and wider on the primary and on the alternate screen (which does not reflow). Each asserts the exact joined text. **If any case joins text that is not one line on the screen, stop and take that case to the owner (C1) before step 2.** Do not add a guess to the rule to hide it.
- `crates/server/tests/kernel_capture_time.rs`: print, and compare nothing, the time of the kept text with and without joining at 10,000 rows of 80 and of 1,000 columns, as `kernel_find_time.rs` does for find. Post the numbers on the pull request.

To try: print a line longer than the pane, run `steg pane capture --unwrap` and `steg pane capture`.

### Step 2: the API says which rows wrap
- delivers: R9

- `crates/sdk/src/screen.rs`: a field `wraps` on `Screen` and `ScreenUpdate::Delta` of `(row position, columns)`, and on `Page` of `(RowId, columns)`, each `#[serde(default, skip_serializing_if = "Vec::is_empty")]`. A `Delta` lists every wrapping row of the screen. Document that an older server sends none. `Row` does not change.
- `crates/kernel/src/terminal.rs`: fill the field in `screen`, `changes_since` and `page` through `wrap.rs`. In `changes_since`, keep the last reported list beside `last_reported` (the list is not `Copy`), and report a `Delta` when only the list changed.
- `crates/server/src/fit.rs`: one pure function decides which entries may go with a payload. An entry for row `i` is left out while row `i` or `i + 1` is blank because it is still to be sent in a later part, or because it was too large for any frame. Use it in `payloads` (the `Full` part and each `Delta`, including a client that already knows the size) and in `screen_within` (the attach snapshot). The last part carries every entry except those touching a row too large to send. Measure the room for rows in `deltas` with the whole list in the empty update.
- `crates/server/src/runtime/input.rs`: `trim_page_to_budget` drops the entries of the rows it drops, and keeps the entry of the last row it keeps.
- `docs/spec/doc-14 - Spec-wire-protocol.md`: the three fields, under "A screen too large for one frame" for the part rule.
- Fix the struct literals the new field breaks, in the server tests listed above, `crates/sdk/src/description/methods/tests.rs` and the app files (empty lists there).

To try: `steg pane page` on a row of a wrapped line prints its `wraps` entry.

### Step 3: a drag across a wrap copies one line
- delivers: R1, R2, R3, R6, R10

- `crates/app/src/model.rs`: hold the list, replaced whole by every `Full` and `Delta`.
- `crates/app/src/scrollback.rs`: hold each fetched row with its entry, so eviction, `clear` and a replacing page cannot separate them. `row_at` stays; add the matching reading of the entry, from the held rows or from the live list.
- `crates/app/src/selection.rs`: `ScreenRows` gives each row with its entry, and `Selection` keeps both in its own copy, so a row that scrolls off keeps its fact. `text` puts nothing after a selected row that wraps, fills it with spaces up to its columns, and trims trailing blanks from each line so formed, not from each row. `observe` refreshes the entries with the rows; a wrap mark alone does not end a selection, since its text has not changed.
- `crates/app/src/window.rs`: pass the model's list into `ScreenRows`; Cmd-C (`text_to_copy`) and Cmd-V are otherwise untouched.
- With a server from before step 2 the lists are empty and every break is kept.
- `a-program-copies-to-clipboard` owns writing the clipboard for a program, and has no plan yet. This step adds nothing there; whichever is built second runs the R10 test against the other.

To try: drag across a wrapped command, Cmd-C, Cmd-V.

### Step 4: double-click and triple-click take the whole word and line
- delivers: R4, R5, R6

One step, because a unit that stopped at the held rows would copy part of a line.

- `crates/app/src/reach.rs` (new), declared in `lib.rs`: a pure function from a cell, a granularity and a reading of rows with their entries to either the whole span or the `RowId` it needs next. Backwards, it needs the row above to know whether that wraps into this one, unless this row is `oldest_row`. Forwards, it needs the next row only when this one wraps. A word stops at the first grapheme `is_in_a_word` refuses, the filled blanks of a wrapping row included.
- The same module holds a pending gesture: the pressed cell, the granularity, the latest pointer cell, the rows gathered, and whether the button is up. It asks for pages of `MAX_PAGE_ROWS`, ending at the needed row going up and starting at it going down, never below `oldest_row`, and goes on from the last row of a short page.
- `crates/app/src/window.rs`: send these requests with `Writer::call` (`send_call`, method `pane.page`) and match the answer by its tag in `take_call_reply`. `Scrollback`'s one request and the view are not touched, and no new message is needed in `client.rs`. The rows fetched go into the `Selection`'s own copy, not the scrollback.
- While it is pending there is no highlight and Cmd-C leaves the clipboard alone. When the rows are there, build the `Selection` and extend it to the latest pointer cell. Drop the pending gesture on a refused or failed request, on a new left press, on a change of epoch or of the alternate screen, on the pane going, and when the pressed row's text changes. An empty page for rows below the newest `oldest_row` means those rows are gone: resolve again from the new floor and keep the break (R6).
- A drag by word or line whose target needs rows not held leaves the range where it was until they arrive, by the same mechanism.
- `crates/app/src/selection.rs`: `Selection::begin` and `extend` take their spans from `reach.rs`; `unit_at` stays as the reading within one row.
- As built: the pending gesture does not record whether the button is up, which the pointer capture already says. A press starts through `Selection::start`, which may answer with a pending gesture; `Selection::begin` remains for tests. The `window.rs` tests are in `crates/app/src/window/attachment_tests/reach.rs`, beside the server they drive.
- Attach one to five stills of the highlight over a wrapped line to the pull request.

To try: triple-click and double-click a wrapped address, also one that starts above the top of the window.

## Risks

- **C1, a stale wrap mark, is the largest risk**, since it removes a break the person saw. Step 1 tests it first and stops on a finding. The likeliest is a resize of the alternate screen, which keeps rows without reflowing them, so a mark may outlive the width it was made at.
- **Step 4 is the riskiest step.** It adds a request whose answer arrives after the gesture, while output, scrolling and another click go on.
- The client counts a row's columns from its graphemes (`columns_per_grapheme` in `model.rs`), and the server from cells. Where they disagree the filled spaces are wrong. The shared cases in Proof include wide and combined characters.
- Reading the marks on every update costs one read for each screen row on the typing path. Step 2 adds the time of `changes_since` on a large screen to `crates/server/tests/kernel_capture_time.rs` and posts it with and without the list.
- A triple-click on the screen's top row, while following the live screen, now waits for one page, because the row above is not held.
- C2: `decision-4` still lists `--unwrap` outside M1. Changing it is a pull request of its own, holding that record and nothing else, if the owner wants the record to match. No step waits for it.
- C3: an older server ignores `--unwrap` and prints broken lines. Accepted until the server restarts, as the spec proposes.
- `keep-more-scrollback` R12 owns what `pane capture --scrollback` does when the text is too large for one reply. Joining goes through the same reply, so its error stands for both.

No step waits on a carried question: C1 to C3 each have a safer behaviour the spec requires meanwhile, and that is what is planned.

## Proof

One set of cases is written out in the kernel tests (step 1) and again in the app tests (step 3), with the same input lines and the same expected text: a line over two and three rows; a space, and unwritten cells, at the end of a wrapping row; a wide character that did not fit; a combined character; a line exactly the width ended by a newline; rows placed one at a time with the cursor. Each new test is shown failing with its mechanism removed.

- R1: `selection.rs` tests that a drag over wrapped rows copies one line, over unwrapped rows copies two, trims each formed line, on the live screen, in scrollback and across both; the existing tests of dragging, clicking and dropping a selection still pass. By hand: drag, Cmd-C, paste.
- R2: the shared cases, in `terminal.rs` for capture and `selection.rs` for copy, the exact-width and program-drawn ones among them.
- R3: the shared cases in both, and the combining-mark-on-a-space case in `terminal.rs`.
- R4: `reach.rs` tests for a line with rows above and below the held ones, short and empty pages, and the floor moving; `window.rs` tests that a triple-click selects nothing and Cmd-C leaves the clipboard while pending and after a refusal, then selects the whole line when the reply lands. A negative control takes the fetch away and sees part of a line selected.
- R5: `reach.rs` and `window.rs` tests of a word over a wrap, an address over three rows, a word ending at a filled blank, and the same pending and failure cases as R4.
- R6: `reach.rs` and `selection.rs` tests with no entries (an older server) and with the row above pruned; `fit.rs` tests that a row sent blank takes its own entry and the one above, and that no part joins onto a row not yet sent.
- R7: `crates/server/tests/pane_capture.rs`: with and without `--scrollback`, a line that began above the screen, the alternate screen, and an ended pane. By hand: `steg pane capture --unwrap` prints a wrapped `echo` as one line.
- R8: the existing tests in `pane_capture.rs` and `pane.rs` pass unchanged, and a new one captures a wrapped line without the flag and gets one line for each row.
- R9: `terminal.rs` tests of the list in `screen`, in a `Delta` when only the list changed, and in `page`; round-trip tests in `screen.rs` that an update with no `wraps` key decodes as empty and that an empty list is sent as before; `pane_page.rs`, `fit.rs` and the trimming test in `input.rs` for what a client receives.
- R10: a `window.rs` test that a clipboard written by something else leaves the selection as it was and Cmd-V pastes it; the existing paste tests pass unchanged.
