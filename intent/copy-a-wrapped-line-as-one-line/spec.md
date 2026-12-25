---
kind: spec
---
# Spec: A long line that wraps is copied and captured as one line

An agent wrote this spec. Where the intent gave a recommendation, the spec takes it, and the owner has not confirmed it.

In this spec a row **wraps** when the terminal engine records that its text ran on into the next row because it reached the right edge. A **wrapped line** is a run of such rows together with the row that ends it.

## Requirements

### R1: A person can select text with the mouse and copy it, and a wrapped line is copied as one line

- replaces: a-terminal-to-use-every-day.R7

Selecting a range of text in a pane with the mouse and then pressing Cmd-C puts it on the system clipboard. A double-click selects the word under the pointer and a triple-click selects the whole line. A selection is dropped, and never left pointing at other text, when the text under it changes. Where one selected row wraps into the next, nothing is put between them. Where it does not, a newline is. Trailing blanks are trimmed from each line so formed, not from each row. This holds on the live screen, in scrollback and across the two.

### R2: A line break that the program printed is kept in copied and captured text

A newline is left out only between two rows where the first wraps. A line that exactly fills the width and is then ended by the program keeps its break. A program that draws its own layout, breaking lines itself or placing the cursor on each row, keeps those breaks.

### R3: Joining two rows neither loses nor adds a character

Spaces and unwritten cells at the end of a row that wraps are part of the line, and each is one space in the joined text. The gap left at the end of a row by a wide character that did not fit adds nothing.

### R4: A triple-click on any row of a wrapped line selects the whole line

This includes rows of the line above and below what the window shows, those it does not yet hold among them, that the server still keeps; the window fetches them. While they are being fetched, and if the fetch fails, the triple-click selects nothing: no part of the line is highlighted and Cmd-C leaves the clipboard as it was. Cmd-C never copies text outside the highlighted range.

### R5: A double-click selects a whole word that runs over a wrap

A word, as double-click finds it today, that continues from a row that wraps onto the next is selected and copied whole, so an address broken across rows is one word. Rows of the word that the window does not hold, above or below, are fetched, and a double-click behaves meanwhile and on failure as R4 has a triple-click.

### R6: Where it is not known that a row wraps, the break is kept

This covers a server too old to say, and a row the server no longer keeps or could not send, such as one it sent blank because it was too large for a frame. A row the window merely does not hold yet is not such a case (R4, R5).

### R7: `steg pane capture --unwrap` prints each wrapped line as one line

It works with and without `--scrollback`, follows R2 and R3, and trims trailing whitespace from each joined line only. Without `--scrollback` a line that began above the screen starts at the screen's first row. On a pane whose program has ended it works as capture does.

### R8: Without `--unwrap`, a capture is what it is today

One line for each row, trimmed as now.

### R9: A client of the API can tell which rows of a pane's screen and scrollback wrap

The attach snapshot, every later update and `pane.page` say it, and say how far a wrapping row's line runs. What a client holds is as current as the rows it holds.

### R10: A program's copy leaves selecting, Cmd-C and Cmd-V alone

- replaces: a-program-copies-to-clipboard.R9

After a program copies, Cmd-V pastes that text into a pane as it would any other text on the clipboard, and a program's copy does not change what is selected. The requirement replaced also said that selecting and Cmd-C behave as they did then; R1, R4 and R5 are now what they do.

## Design

**What the code does today.** The engine records wrapping: `Row::is_wrapped` in `third_party/ghostty-vt-patched/src/screen.rs`, which `crates/kernel/src/find.rs` already reads so that a search runs across a wrap. Nothing else reads it. `steg_sdk::Row` (`crates/sdk/src/screen.rs`) is a list of styled runs, and `build_row` and `finish_row` in `crates/kernel/src/terminal.rs` leave a row's trailing blanks unsent. `Terminal::text` asks the engine's formatter for text with unwrapping off, and `render_rows` in `crates/server/src/pane.rs` writes one line for each screen row. `crates/app/src/selection.rs` joins selected rows with a newline and finds words and lines within one row.

**The fact on the wire.** `Screen`, `ScreenUpdate::Delta` and `Page` in `crates/sdk/src/screen.rs` each gain a defaulted field (`.claude/rules/sdk.md`) listing only the rows that wrap, each with the number of columns its text runs to. The number leaves out the gap before a wide character, so a client pads the row's text with spaces to that column and appends the next row (R3). Rows are named by position in `Screen` and `Delta` and by `RowId` in `Page`. A `Delta` lists every wrapping row of the screen, not only those of the rows it carries, and a change to the list alone is a change to send. `Row` itself and the drawing of rows do not change. An older server sends no field, so nothing is joined (R6).

This intent adds these fields itself. `open-links-from-a-pane` needs none of them: it joins rows inside the kernel and owns that reading of a logical line (`crates/kernel/src/link.rs`). If it is built first, the join in `Terminal::text` may reuse its reading.

**Files.**

| File | Change |
|---|---|
| `crates/sdk/src/screen.rs` | The fields above |
| `crates/sdk/src/description/methods/pane.rs` | An `unwrap` switch on `pane.capture`, off by default; its details say what it does |
| `crates/kernel/src/terminal.rs` | Fill the fields; give `Terminal::text` a joining form that satisfies R3 |
| `crates/server/src/pane.rs`, `crates/server/src/runtime/input.rs` | Carry `unwrap` to the pane's worker and join screen rows; keep the list right when a page is trimmed |
| `crates/server/src/fit.rs` | Keep the list right when an update is cut into parts or a row is sent blank |
| `crates/app/src/model.rs`, `crates/app/src/scrollback.rs` | Hold the fact with the rows |
| `crates/app/src/selection.rs` | Join on copy; extend word and line units across wraps |
| `crates/app/src/window.rs` | Fetch the rows the window does not hold, above and below the view, of a line or word that a triple-click or double-click reaches, and select only once they are held (R4, R5) |

The CLI's flag comes from the method's description (doc-2 section 2), so no command is written by hand.

The join is made in the server for a capture and in the app for a selection, which keeps its own copy of the rows it covers. Both follow the same rule from the same fact, and the plan proves them against the same cases. The plan also measures a capture with `--unwrap` of full scrollback against one without.

**The design.** The design artifact (decision-10) was read at version `1798168242-fe7a`. Its Details page names a `selection` colour for each theme. A search of its twelve pages found nothing on which cells a selection covers, on wrapped lines, or on double- or triple-click in a pane. Nothing new is drawn: the highlight keeps its colour and covers the cells R4 and R5 select.

**What else changes on paper.** doc-2 gains `--unwrap` on `pane capture` (the command table, the recurring flags and the row on capture in its comparison with Rex), and doc-14 gains the wrap fields. decision-4 lists `--unwrap` among what does not belong in M1; see C2. No decision record is changed here.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| Line breaks that the program printed are never removed. | R2 and R6, within the limit in C1 |
| Anything the app can do, the CLI can do through the same API (doc-1, principles 1 and 3). | R7 and R9 |

## Open questions from intent

### Q1: Is the copying half part of M1?
- answer: answered

Yes, both halves are delivered together in M1, which brings `--unwrap` forward from doc-2's "M2 at the earliest". This takes the intent's recommendation; the owner has not confirmed it.

### Q2: Does a capture join wrapped lines by default, or only when asked?
- answer: answered

Only when asked, with `--unwrap` (R7, R8). This takes the intent's recommendation; the owner has not confirmed it.

### Q3: Which work adds the fact that a line wrapped?
- answer: answered

This one adds the fact to the wire, as under "The fact on the wire"; `open-links-from-a-pane` needs none there. This departs from the intent's recommendation that whichever is built first adds it, because the two need it in different places. The owner has not confirmed it.

## Areas of concern

### C1: The engine's wrap mark can outlive the text that made it
- owner: Bruk Habtu

This is about losing data, so it is for the owner. A program that wrapped a line and later rewrote one of its rows by placing the cursor, without erasing the mark, would have unrelated text joined, and a break the person saw would be gone from the copy. Whether and when the engine clears the mark on rewrite, insert, delete and scroll was not established for this spec. Proposed, and required meanwhile: join only where the mark is set, keep the break in every doubtful case (R6), and leave capture unjoined unless asked (R8). The plan tests rewriting, erasing, inserting and deleting lines, and resizing on both screens; a case where the mark is stale is brought to the owner before the work is called done.

### C2: decision-4 still says `--unwrap` is not part of M1
- owner: Bruk Habtu

Accepting this spec brings the flag into M1 while decision-4 lists it under what "none belongs in M1". Proposed: a pull request that changes only that decision record, if the owner wants the record to match.

### C3: A newer CLI's `--unwrap` is silently ignored by an older server
- owner: Bruk Habtu

The server reads the parameters it knows and, as far as the dispatch code shows, does not refuse others, so an agent could take broken lines for joined ones. No break is lost this way. Proposed: accept it until the server restarts, and leave noticing an old server to `know-when-the-server-is-old-or-failing`, whose intent speaks of the window and not of the CLI.
