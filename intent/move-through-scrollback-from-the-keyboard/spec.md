---
kind: spec
---
# Spec: A person can move through a pane's history from the keyboard, prompt by prompt

The view is the part of a pane's history and screen that the window shows. The live screen is
where the view follows new output. A prompt mark is an OSC 133 sequence that says a shell prompt
starts.

An agent drafted the intent. Where this spec takes one of its recommendations, the owner has not
confirmed it. What a prompt mark may do to a pane's text when the pane changes size is left to the
owner (C1).

## Requirements

### R1: In a stock zsh, Cmd-Up moves the view to the previous shell prompt

With nothing set up by the person, the view's top row becomes the first row of the nearest prompt
that starts above the view's present top row. Every prompt zsh drew counts, including one drawn
after an empty line, and one that zsh draws again after Ctrl-L. The one exception is a prompt drawn
again with zsh's `prompt_percent` option off (Design). Pressed again, it goes one prompt further
back. Stock means macOS's zsh where steg adds its integration, as `a-window-to-work-in.R24` has it.

### R2: Cmd-Down moves the view to the next shell prompt

It goes to the nearest prompt that starts below the view's top row. When that prompt is already on
the live screen, the view returns to the live screen.

### R3: steg's prompt marks change nothing a pane shows

With the person's own prompt, theme and hooks, a zsh pane draws the same text on the same rows as
it does without the marks, with no added line. No file of the person's is changed, and a command
still shows as running, then finished or failed.

### R4: A prompt mark from any sender is a place to jump to

This covers another shell, a shell on another machine over `ssh`, and a person's own zsh setup.
The further lines of a prompt, and lines marked as continuations, are not places of their own.
steg adds no integration to any other shell.

### R5: With nowhere to go, a jump does nothing and the program receives nothing

The view does not move when the pane has no prompt marks, when there is no prompt further in that
direction, when the marked rows have been dropped from history, and while the alternate screen is
up. In each case Cmd-Up and Cmd-Down send nothing to the program. The one exception to "does not
move" is Cmd-Down from a scrolled view whose next prompt is on the live screen (R2).

### R6: Jumps still land on prompts after a pane changes width

After a resize that reflows the history, Cmd-Up and Cmd-Down reach the same prompts, each at its
first row.

### R7: Changing a pane's size erases no text because of a prompt mark

No row of a pane's screen or history is emptied by a resize on account of a mark, whether steg's
integration or anything else sent it, and whether or not an end-of-prompt or start-of-output mark
followed (C1).

### R8: Cmd-Page Up and Cmd-Page Down move the view by a page

A page is the number of rows the pane shows. Page up stops at the oldest row the pane keeps. Page
down that reaches the live screen follows it again.

### R9: Cmd-Home goes to the top of the history, and Cmd-End returns to the live screen

After Cmd-Home the oldest row the pane keeps is the view's top row. Cmd-End is the one key that
returns to the live screen from anywhere in the history, and the view then follows new output.

### R10: On a laptop keyboard, Fn with an arrow works as the key it stands for

Cmd-Fn-Up, Cmd-Fn-Down, Cmd-Fn-Left and Cmd-Fn-Right do what R8 and R9 say for Cmd-Page Up,
Cmd-Page Down, Cmd-Home and Cmd-End.

### R11: The six keys act on the pane that has keyboard focus, and on no other

They work in a pane whose program has ended. They send nothing to the program, on the alternate
screen too, and do nothing to a pane while the palette is open. A page key or a jump held down
repeats.

### R12: Typing, pasting, the wheel and mouse selection work as they did

Typing or pasting after any of the six keys returns the view to the live screen. The wheel goes on
from where a key left the view. A selection keeps the text it covers when a key moves the view.
The same keys without Cmd reach the program as they do today.

### R13: The palette lists all six with their keys

Each is in the Shift-Cmd-P list with its key in macOS's symbols, and Return on a row does what
the key does.

### R14: A client can ask where a pane's prompts are, through the API and the CLI

`steg pane prompts <target>` answers with the row each prompt starts at, newest first, one part at
a time with where to go on from. Each row is named so that `pane page` can read from it. While the
alternate screen is up the answer says so, which is distinct from a pane with no prompts.

### R15: Looking for prompts never holds up the window, a program or another pane

This holds with a pane's history full, and when the history holds no prompt at all.

### R16: doc-2 lists `pane prompts` before the command is built

Its verb table and its table of commands each name it.

### R17: Clearing the screen keeps no extra history on account of a prompt mark

Ctrl-L at a prompt, and `clear`, leave a pane's screen and history as they leave them in a pane with
no prompt marks, whoever sent the mark. This is part of R3.

Checked by: in a stock zsh pane with history, press Ctrl-L at a prompt and compare the screen's and
the history's text with the same steps without steg's marks; the same for `clear`; then run a
command and see that Cmd-Up reaches the prompt Ctrl-L drew again, and lands on no old copy of it.

## Design

Read on `main` at `cac30b60`. This implements doc-9 R18 and uses R14's prompt marks. It ends no
requirement, in docs/spec or in an earlier intent. doc-10 R29 holds: the six keys become bound.
`a-window-to-work-in.R36` covers the palette rows. No decision record needs changing.

**The marks are the engine's.** The engine already marks a row where a prompt starts, keeps the
mark through reflow, and drops it with the row (`third_party/ghostty/src/terminal/Screen.zig`,
`PageList.zig`). The vendored binding reads it (`Row::semantic_prompt`,
`third_party/ghostty-vt-patched/src/screen.rs`). So the kernel keeps no list of its own: a prompt
is a row marked as a primary prompt, not as a continuation. This also gives R4, since the engine
reads every sender's mark. `command_mark_from` in `crates/kernel/src/terminal.rs` goes on dropping
`A` and `B` as events, which R14 does not need. This records nothing about where a command's output
starts or ends; `let-an-agent-drive-steg-unaided` can add that beside it.

**zsh.** `crates/server/src/zsh/zshenv` puts a prompt-start mark at the start of the prompt itself,
as a zero-width escape (`%{...%}`) in `PS1`, so that every prompt zsh draws carries it: after an
empty line, and when zle draws the prompt again after Ctrl-L or `reset-prompt`, neither of which
runs `precmd`. A mark printed from `_steg_precmd` alone would miss those. A person's `precmd` hooks
run after steg's today and may set `PS1` again, so the hook that adds the mark has to run after
theirs; what their hooks print stays above the prompt. The mark should be `133;P` rather than
`133;A`: the engine's `A` first starts a new line when the cursor is not at the left edge
(`semanticPromptFreshLine` in `third_party/ghostty/src/terminal/Terminal.zig`), which R3 does not
allow. With `prompt_percent` off, `%{...%}` is not read, so the mark is printed from the hook and a
prompt drawn again has none (R1). The plan proves this with a theme that sets `PS1` in `precmd`.

**Resizing and clearing.** By default the engine empties the prompt and input rows at the cursor on
a resize, for a shell that draws them again (`clearPromptForRedraw` in `Screen.zig`;
`shell_redraws_prompt` starts true in `Terminal.zig`). The kernel turns this off for every pane
(R7). A mark has a second effect: when the screen is erased (`eraseDisplay`, `.complete`, in
`Terminal.zig`) and the last row with text is a prompt or its input, the engine first scrolls the
screen into history (`scrollClear`). Ctrl-L and `clear` erase the screen that way, so steg's mark
would add rows to history in every zsh pane. That is turned off for every pane too (R17). Both were
read in the code, not run. The plan chooses how, possibly with a further change to the vendored
engine, and tests resizing with a mark that carries no `redraw` option, one that asks for redraw,
and a full reset between.

**The query.** A `pane.prompts` method in `crates/sdk/src/description/methods/pane.rs`, shaped
like `pane.find` (`crates/sdk/src/find.rs`): a row to search back from, an answer in parts, and an
alternate-screen answer. It is implemented in `crates/kernel/src/terminal.rs`, dispatched by
`crates/server/src/dispatch/pane.rs` on the pane's worker (`crates/server/src/pane.rs`). The CLI
command comes from the description; its output follows `pane find`. Rows are `RowId`s, so an
answer from before a reflow is refused in the way a page is, and the client asks again.

**The window.** `crates/app/src/actions.rs` gains the six entries: "Pane: Previous prompt",
"Pane: Next prompt", "Pane: Page up", "Pane: Page down", "Pane: Scroll to top" and "Pane: Scroll
to bottom", and `Entry::shortcut` gains symbols for the four paging keys. `crates/app/src/window.rs`
runs them and keeps them from counting as typing. Paging is `Scrollback::scroll_by`
(`crates/app/src/scrollback.rs`). A jump and Cmd-Home put a named row at the top, fetching the
rows around it as `Scrollback::show` does for find, which puts it in the middle. For Cmd-Down the
window reads prompt parts from the newest back to the view's top row and takes the last one below
it. Against a server without `pane.prompts`, the two jumps do nothing and the other four work.
`crates/app/src/keys.rs` already sends no Cmd or Fn combination to a program. The plan checks what
GPUI reports for Fn with an arrow (R10).

**Previous means above the view.** From the live screen, Cmd-Up skips the prompts already on
screen and goes to the newest one above it. This spec decides that, since those prompts are in
sight.

**The design artifact** (decision-10, version `1798168242-fe7a`, all twelve pages under `project/`
searched on 2026-12-25) is silent on jumping between prompts, scrolling by key and showing that a
view is scrolled back. It says of shortcuts that steg "Uses the macOS symbols in the macOS order:
control, option, shift, command." (`project/Atoms.dc.html`). Nothing new is drawn.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| A key that is not bound reaches the terminal unchanged (R29). | R12: only the six Cmd keys are bound. |
| Every key the app takes for itself holds Cmd, so none is taken from a program (`a-window-to-work-in` Q2). | R1, R2, R8 and R9 bind keys that hold Cmd, and R10 is the same keys typed with Fn. |
| Typing and pasting still return the view to the live screen, and the wheel and mouse selection work as they do now. | R12. |
| steg works with no configuration (doc-1, R22), and no file of the person's is changed to get the prompt marks. | R1 and R3. |
| Anything the app can do, the CLI and Python can do, through the same API (doc-1). | **Not met** for moving the window's view, which no API does (C2). R14 gives every client the prompt positions, and `pane page` the rows. |
| The Design artifact (decision-10) was searched as text, all twelve pages, on 2026-12-25 and nothing was found about jumping between prompts, scrolling by key or showing that a view is scrolled back. Nothing new is drawn without a design for it. | Searched again, with the same result (Design). R13 uses the palette's existing rows; see C4. |

## Open questions from intent

### Q1: Do paging and top and bottom come with the jump?
- answer: answered

Yes, the three together (R8, R9), taken from the intent's recommendation. The owner has not
confirmed it.

### Q2: Which keys?
- answer: answered

Rex's defaults as the intent lists them: Cmd-Up and Cmd-Down, Cmd-Page Up and Cmd-Page Down,
Cmd-Home and Cmd-End, taken from the intent's recommendation. The owner has not confirmed it, or
tried them with Fn on a laptop (C3).

### Q3: What about shells other than zsh, and shells inside a pane?
- answer: answered

Jump to any prompt mark that arrives and add no other shell's integration (R4), taken from the
intent's recommendation. The owner has not confirmed it.

### Q4: What do the keys do when there is nowhere to go?
- answer: answered

The view does not move and the keys are not passed to the program (R5, R11), taken from the
intent's recommendation. The owner has not confirmed it.

### Q5: Does "the CLI and Python can do it" apply to moving a view?
- answer: answered

The API gives where the prompts are, and moving the window's view stays the app's (R14), taken
from the intent's recommendation. The owner has not confirmed it; see C2.

## Areas of concern

### C1: A prompt mark can make a resize erase text from a pane
- owner: Bruk Habtu

The engine empties rows on a resize when the cursor is in what a mark called a prompt or its
input, expecting the shell to draw them again. A shell that does not, or anything that sends a
start mark and never says output began, loses those rows: after `exec`, where steg's hook sends
no start-of-output mark, or from a remote shell or a printed file. What is erased cannot be got
back. Steg sends no prompt-start mark today, but the engine already obeys one that another sender
prints, so R4 alone does not add the risk and steg's own mark (R1) would widen it to every zsh
pane.

This spec requires the safest behaviour meanwhile: a resize erases nothing on account of a mark
(R7). The cost is that after a width change an old copy of part of a prompt can stay on screen
above the one the shell draws again, which is what steg's zsh panes can show today. The proposal
is to keep R7. If the owner wants the engine's clearing for zsh panes, it needs its own rule for
the cases above.

R17 has a cost too. A pane whose own shell already sends marks keeps the old screen in history on
Ctrl-L or `clear` today, and would no longer. The other choice is to let every zsh pane do that,
which narrows R3.

### C2: A client can find a prompt but cannot move the window to it
- owner: Bruk Habtu

doc-1 says anything the app can do, the CLI and Python can do. The window's view is held by the
app alone, and the server has no notion of it, so no command or script can scroll a window. The
intent's recommendation accepts that. The proposal is to accept it here, and to take moving a
window's view from outside as part of `bring-work-in-front-of-the-person` or an intent of its own
if it is wanted.

### C3: The keys are Rex's, and nobody has tried them here
- owner: Bruk Habtu

Home, End and the page keys need Fn on a laptop, so Cmd-Home is three keys, one of them an arrow.
Cmd-Up is often what a person presses to go to the top elsewhere, and here it goes back one
prompt. The proposal is to build these and change them if they are awkward in use.

### C4: The design draws nothing for a scrolled view, and names none of the six actions
- owner: Bruk Habtu

A jump can leave a person looking at old output with nothing on screen to say so, and new output
does not move it. Typing or Cmd-End returns. The six titles in the palette are this spec's own, as
are the symbols for the paging keys beyond "the macOS symbols". `pane prompts` is also a new word
in doc-2's verb table. The proposal is to accept these, and to draw a scrolled-back sign in the
design artifact in a later intent if it is missed.
