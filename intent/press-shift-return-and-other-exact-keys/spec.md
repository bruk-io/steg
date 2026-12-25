---
kind: spec
---
# Spec: Shift-Return and other key combinations reach programs exactly

## Requirements

In these requirements "the protocol" is the kitty keyboard protocol as its publication gives
it (<https://sw.kovidgoyal.net/kitty/keyboard-protocol/>), and "level 1" is its flag 1,
"disambiguate escape codes". The protocol "is in force" in a pane while the program in front
there has asked for level 1. `CSI` is the two bytes `ESC [`.

### R1: A program that asks whether the protocol is there is told that level 1, and no other, is on

`CSI ? u` is answered `CSI ? 1 u` when the protocol is in force and `CSI ? 0 u` when it is
not, however many flags the program asked for.

### R2: A program turns the protocol on and off as the publication gives, on each screen separately

Push (`CSI > flags u`), pop (`CSI < n u`) and set (`CSI = flags ; mode u`) are honoured, and
the main and alternate screens each keep their own. A request without flag 1 leaves the
protocol off.

### R3: With the protocol in force, Enter, Tab and Backspace held with a modifier differ from the bare key

Each sends `CSI 13 ; n u`, `CSI 9 ; n u` or `CSI 127 ; n u`, where `n` is 1, plus 1 for
Shift, 2 for Alt and 4 for Ctrl. Shift-Return is `CSI 13 ; 2 u`. Without a modifier they
send the bytes they send today.

### R4: With the protocol in force, a text key held with Ctrl or Alt is reported as that key and its modifiers

It sends `CSI code ; n u`, where `code` is the key's character without Shift (lower case for a
letter). Ctrl-I is `CSI 105 ; 5 u`, which is not what Tab sends; Ctrl-Shift-C is
`CSI 99 ; 6 u`, which is not what Ctrl-C sends. Shifted punctuation is the exception in C5.

### R5: With the protocol in force, Escape cannot be mistaken for the start of another sequence

It sends `CSI 27 u`, or `CSI 27 ; n u` with a modifier.

### R6: With the protocol in force, the other named keys keep every modifier held with them

The arrows, Home, End, Page Up, Page Down, Insert, Delete and F1 to F12 send the
publication's form with its modifier number, Insert and the function keys included, which
drop their modifiers today. Without a modifier they send what they send today, the
application cursor form of `a-terminal-to-use-every-day.R10` included.
Cmd combinations still reach no program, with the protocol in force or not.

### R7: Typing text sends the same bytes with the protocol in force as without it

A character typed with no modifier or with Shift alone, one composed by a dead key or an input
method, and one that Option types where Option is set to type characters, are sent as their
own text. Where Option acts as Alt, as it does today, it counts as Alt in R3 to R6.

### R8: A program that has not asked for the protocol gets today's bytes for every key, modified keys included

- replaces: a-terminal-to-use-every-day.R9

This keeps all of that requirement for such a program, and ends it only for one with the
protocol in force, where R3 to R6 hold instead. With an arrow, Home, End, Page Up, Page Down
or Delete, Ctrl, Alt and Shift send the xterm form: `CSI 1 ; n <letter>` for the arrows, Home
and End, and `CSI <code> ; n ~` for the others. Alt alone with Left, Right and Backspace
sends `ESC b`, `ESC f` and `ESC DEL`. Shift-Tab sends `CSI Z`. Alt with a printable key sends
`ESC` and the key. Every other key sends what it sends today. A later accepted spec that changes some of these on purpose, as
`type-as-in-any-mac-terminal` proposes, changes them here too.

### R9: Once the program that asked is no longer in front, keys are sent as if it had never asked

After it has ended, crashed, been killed or been stopped and the shell in the pane is back in
front, every key typed there sends what R8 gives, with nothing for the person to do: Ctrl-C
interrupts, and Ctrl-D and Ctrl-R work, as before it ran. This holds in a shell with steg's
prompt marks and in one without them. A stopped program that is brought back has the protocol
as it left it. A program on another host, or one that shares its process group with what
stays in front, is in C3.

### R10: `pane send --key` accepts the modified keys that the protocol tells apart

A modified key is written as `ctrl`, `alt` and `shift`, each joined to what follows by `+`,
in front of one of today's key names or one printable ASCII character: `shift+enter`,
`ctrl+i`, `ctrl+shift+c`, `alt+left`. Anything else is bad usage, status 2, and the message
says what is accepted. The same names work through the API.

### R11: `pane send` of a key to a program with the protocol in force sends what the keyboard would

The bytes are those of R3 to R6 for that key and those modifiers, as the program in the
target pane has asked at the moment of the send.

### R12: `pane send` refuses a modified key whose modifier the program in the pane could not receive

When the protocol is not in force and the bytes would be the same as for that key with one of
its modifiers left off (`shift+enter`, `ctrl+tab`, `ctrl+shift+c`), nothing is sent and the
command fails with status 1, saying why. A modified key that has its own bytes (`ctrl+c`,
`shift+tab`, `ctrl+i`) is sent. Today's unmodified names send what they send today.

### R13: In Claude Code, Shift-Return starts a new line and does not send the prompt

Run directly in a steg pane, not inside tmux, with Claude Code 2.1.269 or later and nothing
set up by the person. Checked by the owner in the running app.

## Design

The intent draws nothing and changes no layout, so nothing here comes from the design
artifact.

**What a program has asked for.** The engine already keeps the protocol's flags for each
screen (`third_party/ghostty-vt-patched/src/terminal.rs`, `kitty_keyboard_flags`) and already
answers `CSI ? u`. `is_reply_to_pass_on` in `crates/kernel/src/terminal.rs` drops that answer
today. It will pass it on with every flag but 1 cleared (R1). `start_again` in the same file
already clears the flags when a pane's program is run again.

**Which program asked (R9).** The publication keeps Enter, Tab and Backspace unchanged so
that `reset` can still be typed after a crash, but Ctrl-C and Ctrl-D do change, so level 1
alone does not meet the intent's third outcome. The server can already read a pane's
foreground process group (`crates/server/src/pty.rs`, `foreground_pgid`). It notes the group
in front when the flags came to be, and treats the protocol as in force only while that group
is in front. steg's zsh integration also reports the end of a command
(`crates/server/src/zsh/zshenv`, `OSC 133;D`). There the flags are dropped outright, which
covers a program that exited before the server read what it wrote.

**Telling the app.** `Screen` and the `Delta` update in `crates/sdk/src/screen.rs` gain one
boolean, "the protocol is in force", carried as `application_cursor_keys` already is, through
`crates/server/src/fit.rs` and `crates/app/src/model.rs`. It defaults to off when absent. A
change in it alone produces an update. doc-14 gains the field. The protocol version does not
change, as decision-2 section 7 and doc-14 did not change it for earlier fields (C4).

**One encoder.** The app turns a keystroke into bytes in `crates/app/src/keys.rs`, and the
server has only the unmodified table in `crates/sdk/src/keys.rs`. The encoding, legacy and
level 1, moves to the sdk as pure code so that the app (`keys.rs`, and `key_bytes_for_model`
in `crates/app/src/window.rs`) and `pane send` (`send_bytes` in
`crates/server/src/runtime/input.rs`) share it. The vendored ghostty has a key encoder of its
own (MIT). The app may not depend on the kernel (doc-16), so it is not called from the app,
but its output is what the sdk's encoder is checked against in kernel tests, along with the
publication. No GPL terminal's code is read.

**Key names.** `pane.send`'s `key` is a closed list of choices today
(`crates/sdk/src/description/methods/pane.rs`). With modifiers the list is too long to print,
so the description needs a kind that states the modifiers and the names. If the spec of
`send-a-prompt-or-interrupt-to-a-pane` is accepted first with another way of writing a
modified key, R10 follows it and that way replaces this one.

**Order.** The answer to `CSI ? u` must not reach programs before the app and `pane send`
encode the keys, so it ships with them or after them.

**What this does to the product specs.** doc-9 R14 stays, and this builds level 1 of the
protocol it lists. doc-10 R29 stays and is served. doc-1's rule that the CLI can do what the
app can is met by R10 and R11. doc-2 section 9 fixes the list of names `--key` takes and
section 5 lists the flag, so doc-2 needs a change (C1). No requirement in `docs/spec/` is
ended. No decision record needs changing: decision-3 already records that the engine handles
the protocol.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| This work changes no bytes sent to a program that has not asked for the protocol. `type-as-in-any-mac-terminal`, proposed separately, does change what Option with a character and Cmd with Left, Right and Backspace send, and its choice about Option should hold under the protocol too. | R8 and R9; R7 for Option under the protocol. R12 sends nothing in the one case it refuses, which no `pane send` can ask for today |
| A program is not told the protocol is supported until the keys it asked for are sent that way. | R1 answers with level 1 alone, and Design (order). C4 is the case of an older app |
| No code is read from or adapted from a GPL terminal (doc-13 R59). | Design (one encoder): written from the publication and checked against the MIT-licensed engine already vendored |
| The spec documents and decision records already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none. | This spec cites them and rewrites none. doc-2 still needs a later change of its own, C1 |

## Open questions from intent

### Q1: How much of the protocol is wanted?
- answer: answered

The drafter's recommendation is taken, and the owner has not confirmed it: level 1 only, and a
program that asks for more is told that only this is on (R1, R2).

### Q2: Must the CLI be able to send these keys too?
- answer: answered

The drafter's recommendation is taken, and the owner has not confirmed it: yes (R10, R11).
One departure from "what a person at the keyboard gets" is R12, which is carried in C2.

### Q3: Which programs will it be judged with?
- answer: carried

Claude Code judges Shift-Return (R13), which is the drafter's recommendation, not confirmed by
the owner. What each program asks for, read 2026-12-25 without running any of them:

- **Claude Code.** Its terminal page (<https://code.claude.com/docs/en/terminal-config>) says
  terminals that support the kitty keyboard protocol work without setup from 2.1.269. The
  installed copy is 2.1.358. Which sequences it sends, and how it decides, were not confirmed.
- **Neovim 0.12.6.** Its help (`tui.txt`, `tui-csiu`) says it asks `CSI ? u`, then pushes
  flags 3, so it gets level 1. It falls back to `modifyOtherKeys` without an answer.
- **Vim 9.1.** Its help (`options.txt`, `keyprotocol`) says a `TERM` containing `xterm`, which
  is steg's, gets `modifyOtherKeys`, not this protocol. It gains nothing here.
- **tmux 3.8.** Its manual says programs inside it ask through `modifyOtherKeys` modes, and it
  asks the outer terminal through its `extkeys` feature. It names no use of this protocol.
- **htop.** Not checked: it is not installed (the `htop` command here is an alias for `btop`),
  and nothing in the intent's outcomes rests on it.

Whether `modifyOtherKeys` is added is carried to C6.

## Areas of concern

### C1: doc-2 fixes the key names, and the intent says accepted documents stay as they are
- owner: Bruk Habtu

doc-2 section 9 gives `--key` a closed list and calls any other name bad usage. R10 adds to
it. The intent says accepted spec documents stay as they are, and its Q2 says whichever of the
two intents is built first changes doc-2. Proposed: read the constraint as "this spec rewrites
none", and have the plan change doc-2 in a pull request the owner merges before R10 is built.

### C2: A modified key sent to a program that did not ask could run or send something by accident
- owner: Bruk Habtu

Sent as a person's keyboard would send it, `shift+enter` to such a program is Return, which
runs a half-written command or sends a half-written prompt, and `ctrl+shift+c` interrupts. An
agent cannot see the screen change before it happens. R12 requires the safest behaviour,
refusing, until the owner says otherwise. The other choice is to send what the keyboard would.

### C3: The protocol can stay on where the server cannot see the program end
- owner: Bruk Habtu

Over `ssh`, or under a script without job control, the program that asked can die while its
process group stays in front. Ctrl-C and Ctrl-D then reach the next thing as `CSI u` text and
do not interrupt or end it. Enter, Tab and Backspace still work, so typing `reset` clears it,
as the publication intends. Proposed: accept this. It is what other terminals with the
protocol do.

### C4: An older app attached to a newer server sends today's bytes after the program was told level 1 is on
- owner: Bruk Habtu

The server answers programs whatever is attached, and an app built before this does not know
the new field. Shift-Return is then Return, as today, and nothing else is broken. It lasts
until the app is rebuilt. Proposed: accept it. Raising the protocol version would instead
refuse the old app altogether.

### C5: Ctrl or Alt with shifted punctuation cannot be reported exactly
- owner: Bruk Habtu

GPUI hands the app the shifted character with Shift already cleared (`key_to_bytes`'s step 8
in `crates/app/src/keys.rs`), so Ctrl-Shift-period arrives as Ctrl with `>`. The protocol wants
the unshifted key and Shift. Proposed: report what GPUI gives, and leave the rest until a
program needs it. The numeric keypad is likewise reported as the main keys.

### C6: Vim, and anything inside tmux, ask for exact keys another way and still get none
- owner: Bruk Habtu

Vim and tmux use xterm's `modifyOtherKeys`, which steg does not send, so in them Shift-Return
and Ctrl-I stay as today, Claude Code inside tmux included. The intent leaves it to Bruk
whether the other way is added. Proposed: not in this intent; a further one if he uses either
this way.
