---
kind: spec
---
# Spec: A person can choose how much history a pane keeps

"History" is the lines that have scrolled off the top of a pane's screen. A "line" is a row as
the terminal holds it, so a long line that wraps counts once for each row.

The owner has not confirmed any answer below that is taken from the intent's recommendations.
What happens to history when the limit is lowered is left to the owner (C1).

## Requirements

### R1: `scrollback-lines` is a setting, 10,000 by default, set through the API and the CLI

`setting list`, `show`, `set` and `unset` take it as they take `appearance`, and `set` and `unset`
send `setting.changed`. With nothing set, its value and its default are both `10000`.

### R2: The limit is a whole number from 0 to 50,000

Any other value is refused with a message that names the range, and nothing changes. A value
that is accepted reads back in plain digits, so `+500` reads back as `500`.

### R3: A new pane keeps as much history as the setting says when it is made

It keeps at least that many of its newest lines of history. It may keep somewhat more, up to one
of the terminal engine's pages. A pane made by any client, in any way, follows
this.

### R4: Raising the limit applies to panes that already exist

This holds for any change that raises the value in force, whether from `set`, `unset` or
`config reload` (`keep-settings-in-a-python-config` R8). Output that arrives after the change is kept up to the new limit, in every pane, running or
ended. Nothing already dropped comes back. An ended pane that is run again keeps the new limit.

### R5: Lowering the limit drops no history

This holds for any change that lowers the value in force, whether from `set`, `unset` or
`config reload`. A pane that existed before the change keeps the limit it had, for as long
as it exists, including when it is run again. Panes made afterwards follow the lower limit.

### R6: A client can read the limit each pane keeps

A pane's record has a `scrollback_limit`, in lines, so `pane show` and `pane list` print it. It is
the highest value the setting has had while the pane has existed, starting from the value when it
was made.

### R7: The palette shows the limit among the settings

"Settings: Scrollback…" is listed with the other actions and at Cmd-comma, with the present value
at its far end, for example "10,000 lines". It follows a change made by another client. It is
there with no session open.

### R8: The limit can be chosen from the palette, and applies at once

Choosing the row opens a second step, as "Settings: Theme…" does, listing 1,000, 10,000, 25,000
and 50,000 lines, with "current" at the far end of the one in force. A value in force that is not
one of the four is listed too. Typing a whole number from 0 to 50,000 lists that number as a row.
Anything else typed matches no row, and the step says to type a number in that range.

### R9: Before choosing a lower limit, a person is told that no history is lost and which panes follow it

In the palette's step, each row lower than the value in force says "new panes only" at its far
end. The `--help` of `setting set` and of `setting unset` says that a lower `scrollback-lines`
applies to new panes only and that panes already there keep their history. Neither asks a
question.

### R10: A chosen limit lasts until the server stops

Steg writes no file. The next server starts at the config file's value, or 10,000 when the file
names none; `keep-settings-in-a-python-config` R3 and R6 say how the file applies.

### R11: Scrolling, finding and selecting reach all the history a pane keeps

With 50,000 lines kept, the window can scroll to the oldest, `pane find` and Cmd-F find text in
it, `pane page` reads it, and a selection that includes it copies it.

### R12: `pane capture --scrollback` returns all the history or says it cannot

At 50,000 lines of 80 columns of ASCII text it returns every line. When the text is too large to
send in one reply, it fails with an error that says so. It never returns part of the history as
though it were all of it.

### R13: Reading a long history holds up neither the pane nor the window

With 50,000 lines of 120 columns kept, one `pane page` read of 100 rows, and one part of a find
(`a-window-to-work-in.R43`), each take under 100 ms at the oldest end and at the newest (drafter's
choice of number). Between two reads the pane takes its input and output as usual, and the window
keeps drawing and taking keys while it waits for one.

Checked by: the time of a page and of a find part at each end of 50,000 lines, recorded on the
pull request; and a server test on 50,000 lines that input sent between two reads is written
before the second is answered.

## Design

Read on `main` at `cac30b60`. This implements doc-9 R15 and doc-10 R80 and ends neither. It ends
no requirement of an earlier intent. `a-window-to-work-in.R61` calls the theme the only setting
"for now", and `a-window-to-work-in.R36` says each further setting joins the palette with the work
that builds it. No decision record needs changing: decision-9 holds as written. decision-3 records
that the engine of its spike bounded scrollback in bytes; the kernel now sets a line limit, and a byte
limit of 0 only where the line limit is 0 (`crates/kernel/src/terminal.rs`), and the choice of engine is unaffected.

**The setting.** `crates/sdk/src/setting.rs` gains a `scrollback-lines` entry of kind `Integer`,
with the default and the maximum as named constants that the kernel and the app read.
`crates/kernel/src/setting.rs` checks the range and stores the number in plain digits;
`crates/kernel/src/error.rs` gives the refusal the range. The `--help` text of R9 goes in the
method details in `crates/sdk/src/description/methods/setting.rs`, which the CLI prints as long
help (`crates/steg/src/cli/tree.rs`).

**Each pane's limit.** `DEFAULT_SCROLLBACK_LINES` in `crates/server/src/pane.rs` goes. A pane's
limit is held on the kernel's `Pane` (`crates/kernel/src/pane.rs`), set from the setting when the
pane is made (`crates/kernel/src/tree.rs`) and only ever raised. The server passes it to the
pane's worker when it starts one (`crates/server/src/runtime/start.rs`). When the value in force rises, whether by `setting set`,
`setting unset` or `config reload`, the runtime (`crates/server/src/runtime/mod.rs`) sends each worker the new
number, on the same queue as the worker's other commands, and the kernel's `Terminal` sets it on
the engine, with one page of rows added so that at least the limit is kept, and lifting the byte
limit when it raises from 0. The engine's `set_scrollback_max_lines`
(`third_party/ghostty-vt-patched/src/terminal.rs`) takes a new value on a live terminal, and
`Terminal::split_bound` already reads the limit from the engine each time.

**Reading deep history.** A page is read on the pane's own worker (`crates/server/src/pane.rs`),
so while it is read the pane does nothing else. The doc comment on `Terminal::page`
(`crates/kernel/src/terminal.rs`) says each cell is a point lookup that the engine's authors say
"may require traversing the full scrollback page list"; it was measured at about 10,000 rows and
is "not promised beyond that depth, which is untested". The comment on `Terminal::text` records
3.7 s for paging 9,500 rows of 1,000 columns. The limit on one part of a find was also set from
measurements at 10,000 rows (`a-window-to-work-in.R43`). The plan measures both at 50,000 lines
before the maximum is built (R13); if either fails, the maximum comes down or the read path
changes, as for memory (C2).

**The record.** `scrollback_limit` is added to `PaneRecord` (`crates/sdk/src/record.rs`,
`crates/sdk/src/description/methods/pane.rs`, `crates/server/src/dispatch/pane.rs`). A client
reading an older server finds it absent.

**The window.** `crates/app/src/palette.rs` gains the row and the step, with an entry in
`crates/app/src/actions.rs`. `crates/app/src/window.rs` reads the value and follows
`setting.changed`, as it does for the theme (`crates/app/src/theme_setting.rs`), in a new
`crates/app/src/scrollback_setting.rs` (new). The window already holds only some of the rows it
has fetched (`MAX_HELD_ROWS`, `crates/app/src/scrollback.rs`), so a longer history does not grow
it.

**The design artifact** (decision-10, version `1798168242-fe7a`, the twelve pages under
`project/` searched on 2026-12-25) says nothing about a scrollback limit. Its Settings card
(`project/States.dc.html`) says "Each row shows its current value on the right. Return opens a
follow-up step with the choices." and "Applies at once and lasts for this run of the server." R7
and R8 use that row and that step, and the far-end note that marks "current". Nothing new is
drawn. The words are not the design's (C4).

**The maximum.** decision-3 section 3 measured 1,152 bytes a row at 120 columns, on the same
`ghostty-vt` version the workspace names. At that rate 50,000 lines is about 58 MB a pane. It is
also near what one reply holds: 8 MiB (`crates/sdk/src/wire/frame.rs`) over 50,000 lines is 167
bytes a line. The plan measures both again (C2, C3).

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| steg works with no configuration (doc-1, R22). | R1: with nothing set a pane keeps 10,000 lines. |
| Anything the window can do here, the CLI and the API can do too (doc-1). | R1 and R6; the palette of R7 and R8 uses the same `setting.set`. |
| There is no settings window, and steg never writes to the config file (R80, decision-9). | R7, R8 and R10. |
| Every key the app takes for itself holds Cmd, so none is taken from a program (`a-window-to-work-in` Q2). | No key is added. Cmd-comma already opens the settings (`a-window-to-work-in.R61`). |
| Finding, selecting and capturing text in history keep working within whatever is kept. | Finding and selecting: R11 and R13. Capturing: **Not met** for a history too large for one reply, which fails with an error (R12, C3). |
| The Design artifact (decision-10) says nothing about a scrollback limit: all twelve of its pages were searched on 2026-12-25. Nothing new is drawn without a design for it. | R7 to R9 use only the settings row, the follow-up step and the far-end note already drawn; see C4. |

## Open questions from intent

### Q1: One limit for all panes, or also one for a single pane?
- answer: answered

One setting for every pane, each with that allowance, taken from the intent's recommendation. The
owner has not confirmed it. A pane's limit can still differ from the setting, after the limit is
lowered (R5, R6).

### Q2: Do panes already running follow a new limit?
- answer: carried

A higher limit: yes, at once, taken from the intent's recommendation (R4); the owner has not
confirmed it. A lower limit: the recommendation is to drop the oldest lines at once. That loses
data, so it is carried to C1, and until the owner decides nothing is dropped (R5).

### Q3: What is the highest limit allowed?
- answer: answered

Refuse values above a fixed maximum, taken from the intent's recommendation; the owner has not
confirmed it. This spec chooses 50,000, from decision-3's measurement (Design, C2).

### Q4: Is the person asked before a lower limit drops history?
- answer: carried

The recommendation is no question, with the loss said where the value is chosen. It is carried to
C1. Until the owner decides, a lower limit drops nothing, and the person is told that (R9). No
question is asked and no CLI command prompts.

### Q5: How long does a chosen limit last?
- answer: answered

For this run of the server, taken from the intent's recommendation and in line with decision-9
(R10). The owner has not confirmed it.

## Areas of concern

### C1: Dropping history when the limit is lowered loses it for good, and any program in a pane could do it
- owner: Bruk Habtu

The intent recommends that a lower limit drop the oldest lines of running panes at once (Q2), with
no question asked (Q4). What is dropped cannot be got back. `steg setting set` never prompts and
runs from inside any pane, so a coding agent or a script could erase the history of every pane,
including output nobody has read, with `--value 0`. The requester's outcome "Before or when a
person lowers the limit, they are told what history is lost" does not reach a person who did not
run the command.

This spec requires the safest behaviour meanwhile: nothing is dropped (R5), and the answer to what
is lost is "nothing" (R9). The costs: doc-10 R80's "applies at once" holds for new panes only when
the limit is lowered; lowering frees no memory until old panes are closed; and it cannot be used
to clear a secret that was printed, which closing the pane does. The proposal is to keep this. If
the owner wants the recommendation instead, R5 and R9 change, and the spec should say what is
dropped where the value is chosen and in the CLI's help.

### C2: A high limit can use enough memory to end the server, and every pane with it
- owner: Bruk Habtu

History is held in memory. At about 58 MB a pane at 50,000 lines of 120 columns, twenty full panes
hold about 1.2 GB, and wider or heavily styled lines cost more. There is no bound over all panes.
The figure is from decision-3's spike and was not measured again for this spec. The plan measures
it on the current build; if a full pane at 120 columns costs much more than twice that, the
maximum comes down before it is built. More history also keeps more of whatever was printed,
secrets included, readable by any client of the server for as long as the pane exists.

### C3: Capturing all of a long history does not fit in one reply
- owner: Bruk Habtu

The constraint that capturing keeps working within whatever is kept conflicts with the 8 MiB that
one reply can hold, when lines are wide or full of characters that take several bytes. It can
happen today at 10,000 lines of a very wide pane (doc-14). A higher limit makes it more likely.
The server answers with "the answer is too large to send in one reply; ask for less"
(`crates/sdk/src/wire/connection.rs`), and `pane capture` has no way to ask for less history.
The proposal is to accept this here, leave `pane page` as the way to read all of a long history,
and give capture a way to ask for part of it in an intent of its own.

### C4: The design draws no step for choosing a number
- owner: Bruk Habtu

The design says a setting's row opens "a follow-up step with the choices" and draws that step for
the theme only. The row's title "Settings: Scrollback…", the four listed values, a typed number
appearing as a row, "new panes only" and the line shown when nothing matches are this spec's own.
The proposal is to accept them, or add a drawing to the design artifact before the palette part
is built.
