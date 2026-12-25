---
kind: spec
---
# Spec: Claude Code, vim, htop and tmux draw whole, know the theme, and are shown to work

An agent drafted this spec. Bruk has not confirmed any choice in it, including every place it takes an intent recommendation.

It ends no requirement in force and rewrites none. It delivers part of doc-9 R14 (the acceptance set); R14 is met only when the check passes with the lines the other R14 intents add. It takes up two concerns that `a-window-to-work-in` carried: C-focus-report, and the asking half of C-program-colours. No decision record needs to change (see C4).

## Requirements

### R1: The repository holds a written check of vim, htop, tmux and Claude Code that can be run again

For each program it lists what is looked for, a line at a time, each with a pass or fail answer: it starts and draws its whole screen; it redraws at the new size after the pane is resized; no redraw is seen half drawn; quitting puts back what was there before; truecolour, mouse and pasted text work where the program uses them; and, where the program uses them, it is told of focus and learns the colours.

### R2: The lines that need no window are run by one command against the real programs

A program that is not installed, or a line that cannot be run, is a failure, never a silent skip.

### R3: Running the automated check touches nothing of the person's own

It uses a steg server, a home directory and a tmux server made for the run, and removes them. It reads none of the person's program settings or files, reaches none of their sessions, signals or kills no process it did not start, and uses no account or credential.

### R4: Each run's result is recorded in the repository, with no screen contents

A record says the date, the commit, each program's version, and pass, fail or not run for each line. It holds no screen text, screenshot, recording, path under a home directory or host name.

### R5: Claude Code and the lines that need a window are a short list Bruk goes through himself

Until he has, those lines read "not run". Nobody else records them as passed.

### R6: vim, htop, tmux and Claude Code pass every line of the check

### R7: No part of a redraw marked as one frame is shown before the frame is complete

While a program holds mode 2026 on, what attached windows and CLI clients are shown, a client that attaches, and `pane capture` of the screen all give the screen as it was when the mark began. `pane capture --scrollback`, find and history pages are exempt: they read the terminal as it stands, the screen's rows included (C7).

### R8: A completed marked frame is shown even when the next one begins at once

A program that ends one frame and starts another in the same write, over and over, is seen to change.

### R9: A mark that is never ended holds a pane for no more than one second

After one second the pane shows everything written so far. Turning the mark on again while it is on does not restart the second. A resize, a reset and the program ending also end the mark, and nothing the program wrote is lost.

### R10: A program that asks whether steg supports mode 2026 or mode 1004 is told

Other modes a program asks about are answered, or not, as they are now.

### R11: A pane with focus reporting on is told when it gains and when it loses the keyboard

A pane has the keyboard when it is the current pane of the current tab of a session shown by a window that macOS has given the keyboard. It is sent `CSI I` on gaining it and `CSI O` on losing it, once for each change, whether the change came from the window, the CLI, a split or close, another tab or session, or the window's process ending. An open palette or find field does not count as losing it.

### R12: A program that turns focus reporting on is told where it stands at once

One report of the present state is sent when the mode goes from off to on. Where no window has ever said whether it holds the keyboard, nothing is sent.

### R13: A focus report does nothing but reach the program

It is not the person's input: it does not change which client is latest, so no pane changes size, and it clears no pane's status. A pane whose program has not turned reporting on is sent nothing.

### R14: A program that asks for the text or ground colour is told the window's terminal theme's

OSC 10 is answered with the theme's text colour and OSC 11 with its background colour, for the light or dark theme the latest window viewing the session is drawing with. A colour the program set for itself with OSC 10 or 11 does not change the answer, since the window does not draw it. See C1 for the ground.

### R15: Before any window has shown a session, a colour question there goes unanswered

Once one has, the latest such window's colours are kept after it closes, until another says otherwise or the server stops.

### R16: A reply to a program is built from numbers alone and holds no line ending

No text that a program or a client supplied is written back to a program. A colour reply is made from typed red, green and blue values, so nothing printed or declared can turn a reply into a command that runs.

## Design

**The check** (R1-R5). `docs/acceptance/full-screen-programs.md` (new) holds the lines, which of them a machine runs, the list for Bruk, and the results. The automated lines are tests beside `crates/server/tests/terminal_replies.rs`, in a new file, that start vim, htop and tmux in a real pane and read its screen and input. A new `just` recipe runs them, outside `just check`, since they need programs installed. vim runs with its own defaults from an empty home, tmux with a socket of its own, and the test sends htop nothing but the keys to quit. Claude Code has no automated line: it needs a signed-in account, and no worker is given one. vim is the automated witness for focus and colours, since it can write down what it was told.

**Marked frames** (R7-R9). The vendored binding has a callback that runs as a hold begins (`set_render_hold` in `third_party/ghostty-vt-patched/src/terminal.rs`), when the engine holds exactly the frame to leave up. `crates/kernel/src/terminal.rs` keeps that frame and gives it from `screen` and `changes_since` while mode 2026 is on; how it is taken without spoiling the one render state's dirty tracking is the plan's to settle. The kernel has no clock (R110), so the pane's worker in `crates/server/src/pane.rs` times each hold and ends it after one second by turning the mode off; one second is what the binding says Ghostty uses. Resize already ends a hold in the engine. History pages, find and `pane capture --scrollback` read the terminal as now (R7, C7).

**Questions** (R10, R14, R16). `is_reply_to_pass_on` in `terminal.rs` drops the engine's mode and colour replies today. It passes the mode reply for 2026 and 1004 only, and OSC 10 and 11 replies only when colours have been declared, carrying the declared values. OSC 4, OSC 12 and the colour-scheme question (`CSI ? 996 n`) stay unanswered: the intent asks for none of them.

**What the window says** (R11-R15). The server cannot know either fact, so the app declares them, as it declares a tab's size with `tab.declare-size`: for the session it shows, whether its window has the keyboard, and the text and background colours it draws with. Both are new methods in `crates/sdk/src/description/methods/session.rs`, named after `tab.declare-size`: `session.declare-keyboard` and `session.declare-theme-colours` (not `declare-colour`, since a session's `colour` is a property of its own). Both need an attached client: they are refused from a client that does not view the session, so a one-off CLI call cannot set them. The server works out the pane from its own tree (decision-5) and tells a pane worker when its answer changes. A window that closes or disconnects no longer has the keyboard. "Latest" for colours is decision-6's order among the clients that have declared colours. The app declares on showing a session, on activation changes, on a change of light or dark and on a change of the chosen terminal theme (`choose-terminal-colour-themes`, pull request 443, not accepted). A program that asks in the instant between a session being made and the window declaring gets no answer. An older app declares nothing, so its programs see today's behaviour; a newer app ignores an older server's refusal.

Files: `crates/kernel/src/terminal.rs`, `crates/kernel/src/tree.rs`, `crates/sdk/src/description/methods/session.rs`, `crates/server/src/pane.rs`, `crates/server/src/dispatch/session.rs`, `crates/server/src/runtime/`, `crates/app/src/window.rs`.

**Documents this changes.** Every API method is a command (doc-2 R32), so `session declare-keyboard` and `session declare-theme-colours` are added to doc-2: to the verbs one noun owns (section 3), to section 8's table, and to its paragraph on commands that need an attached client, since from a command line both fail with status 1. doc-14 gains both beside `tab.declare-size` as things a viewing client declares. The list of methods pinned to doc-2 in `crates/sdk/src/description/methods/tests.rs` follows, and the reference pages of `read-reference-docs-for-the-cli-and-api`, once built, mark both as not usable from the command line.

**Terminal name.** `TERM=xterm-256color` and `COLORTERM=truecolor` stay (`crates/server/src/runtime/start.rs`).

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| A program that asks for none of this behaves as it does now. | R11 to R14 send nothing unless a program turns a mode on or asks; R7 to R9 act only on a marked frame. |
| A question steg cannot answer truthfully stays unanswered. | R10, R12, R15 and the unanswered questions in Design. The ground colour is the theme's, not the exact pixels: see C1. |
| The spec documents and decision records already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none. | No requirement here replaces one and no existing requirement is reworded. doc-2 and doc-14 gain entries for the two new methods (Design, "Documents this changes"); no decision record changes. |
| The kernel stays free of I/O and of the clock (`.claude/rules/kernel.md`, doc-16 R110). | The server times a hold (Design, "Marked frames"); the kernel only keeps the frame. |
| Workers do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard on Bruk's machine. | R2 runs without a window; R5 leaves the rest to Bruk. |

## Open questions from intent

### Q1: What answers a colour query when no window is attached, or when two windows show different themes?
- answer: answered

The intent's recommendation, not confirmed by Bruk: the latest window's theme, kept after it leaves, and no answer before any window (R14, R15). It is kept per session, as decision-6 keeps "latest".

### Q2: Has a half-drawn redraw been seen, or only read in the code?
- answer: answered

Only read in the code, as far as the intent records. The check looks for it (R1), and R7 to R9 are in scope either way.

### Q3: Which terminal name should steg give programs?
- answer: answered

The intent's recommendation, not confirmed by Bruk: keep both names unless the check shows one holding a feature back. If it does, that comes back to him as a change of this spec.

### Q4: How is each program's check run, and who judges it?
- answer: answered

The intent's recommendation, not confirmed by Bruk: tests for what needs no window, a short list he goes through for the rest (R2, R5).

### Q5: Does being told about focus follow the window as well as the pane?
- answer: answered

The intent's recommendation, not confirmed by Bruk: both (R11).

## Areas of concern

### C1: No single colour is exactly the ground a pane is drawn on
- owner: Bruk

A pane is a see-through fill over a ground washed with the session's colour (`pane_fill` in `crates/app/src/window.rs`, `crates/ui/src/foundations/wash.rs`), so the pixels vary across the window, between sessions and with focus. "Is told" and "stays unanswered unless truthful" pull apart here. Proposed, and written into R14: answer with the terminal theme's named background (`bg` of "steg dark" or "steg light" in `crates/ui/src/foundations/generated.rs`), which a program uses to choose light or dark. If only the exact pixel is truthful, OSC 11 stays unanswered.

### C2: Replies are typed into whatever reads the pane
- owner: Bruk

Security, carried. A printed file holding a question makes the terminal type the reply at the shell, as happens today with the cursor-position question; colour and mode replies add to what can be typed. A program that dies with focus reporting on leaves reports being typed at the prompt until the pane is reset, as in other terminals. Required meanwhile: R13 and R16, and nothing is sent unasked. Any client that can declare colours or the keyboard can already send a pane input, so the two new methods give no new reach.

### C3: The check could leak or damage what is on Bruk's machine
- owner: Bruk

Security and data, carried. The repository is public, and htop or Claude Code on screen can show command lines, file contents and secrets. An automated Claude Code run would need his account and could change files. Required meanwhile: R3, R4 and R5.

### C4: The server learns which window has the keyboard
- owner: Bruk

decision-5 and doc-15 R90 say a server does not track what is visible, and doc-15 says no server knows what a window shows. In M1 a window views exactly the session it shows (R87), and the declaration says where the keyboard is, not what is in view. This spec reads that as no change to either. If Bruk reads it otherwise, decision-5 needs a record change first, in its own pull request.

### C5: Claude Code may not use a feature it has not recognised this terminal for
- owner: Bruk

It may decide on synchronised output or colours from the terminal's name rather than by asking. Nothing on `main` shows which. The check (R6) finds out; Q3 says what happens then.

### C6: The one-second limit and the report sent on turning focus on are this draft's choices
- owner: Bruk

The intent asks only that a pane not be left frozen. One second (R9) is what the binding says Ghostty uses. Sending the present state at once (R12) follows Ghostty (`third_party/ghostty/src/termio/stream_handler.zig`, `.focus_event`).

### C7: Some reads can show a marked frame half drawn
- owner: Bruk

`pane capture --scrollback` prints the history and the live screen in one read (`Terminal::text`), so during a hold on the main screen it can print the half-drawn frame while a plain `pane capture` prints the held one. A find, or a history page that reaches the screen's rows, does the same. R7 states this as an exception, because holding them means keeping the history as it was too, or joining held rows to a history that has moved on. Proposed: leave it, for no longer than R9's one second. The other choice is to require the screen part of these reads from the held frame.
