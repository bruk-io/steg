---
kind: spec
---
# Spec: Steg works as a terminal Bruk can use every day

## Requirements

### R1: The app opens like any other macOS app, from the Dock or Spotlight

A `.app` bundle, built locally for this machine (Q2) with the release profile (`cargo
build --release`), holds the GPUI window binary (`steg-app`) and the `steg` binary side
by side in `Contents/MacOS/`. `crates/app/src/startup.rs`'s own `resolve_binary` already
looks for `steg` beside its own binary before falling back to a missing-binary error;
placing both there means the window finds and autostarts the server with no new
environment variable and no checkout. The build recipe also copies the finished bundle
into `~/Applications/steg.app` (making that folder first if it does not exist) -
Spotlight only finds an app where it indexes, and a fresh `target/release/` folder inside
the repository is not one of those places. Checked by Bruk: he opens the copy in
`~/Applications` from the Dock or by name from Spotlight and a window opens.

### R2: A shell pane reads the person's own `.zshrc`

An alias, a function or a prompt set only in `~/.zshrc` shows in a pane whose program is
the person's own shell (`steg_sdk::Program::Shell`). The intent's own problem statement
("started as a login shell that is not interactive") describes the server's once-per-
start environment capture (`crates/server/src/login_env.rs`), not this pane's own shell,
which `crates/server/src/runtime/start.rs`'s `launch_spec` starts separately, as a bare
`vec![argv0]` with no `-l` and no `-i` (area of concern C1, decided). Whether that bare
invocation, attached to a real pseudo-terminal with no command argument, already behaves
as an interactive shell and so already sources `.zshrc` - in which case this requirement
needs no change to `launch_spec` at all, only the test that proves it - or needs an
explicit `-i` added, is exactly what this requirement's own test settles; this spec
commits to the observable outcome, not to a particular line of code. Checked by a
functional test shaped like `runtime/start.rs`'s existing `a_shell_pane_not_only_a_
command_pane_gets_the_same_composed_environment`: a throwaway `$HOME` with a `.zshrc`
exporting a marker, a real shell pane, the marker read back from the pane's own screen.

### R3: The wheel or trackpad scrolls a pane's view back through its kept output

Scrolling moves only what the window currently draws. It never sends anything to the
pane's program and never changes the live screen the server reports to any other client
attached to the same pane. New output arriving while the view is scrolled back does not
move it - the person stays looking at what they scrolled to. Typing a key or pasting
returns the view to the live screen first, the same way most terminals do, since a key
typed while looking at scrollback is almost always meant for the live prompt. Scrolling
down past the bottom of the kept offset returns to the live screen too, so there is
always a way back with no separate command. How far back the view can go is bounded by
what the server keeps (doc-9 R15, 10,000 lines by default) and by area of concern C2's
decided answer. Checked by test: the app's model, given rows behind the live screen,
draws them in place of the current screen with no call to the writer; given new rows
while scrolled back, keeps the same offset; given a key or a paste, returns to offset
zero.

### R4: A client can read the input modes a pane's program has turned on

Mouse reporting, and in which protocol; bracketed paste; application cursor keys (DECCKM,
area of concern C4; R10); and whether the alternate screen is active. The last of these
is already tracked by the kernel (`Terminal::alternate_screen`, used today only inside
`pane.capture --scrollback`'s own choice of which screen to read) but not yet carried to
a client; the other three are new kernel state. All four travel to the app the same way:
the kernel reads or tracks each one (`crates/kernel/src/terminal.rs`), and the sdk
carries all four on `Screen`/`ScreenUpdate` (`crates/sdk/src/screen.rs`), the same way
`Cursor` already travels on both. Whether mouse mode, bracketed paste and DECCKM are read
straight from the engine's own tracked state, or watched for by the kernel itself from
the DEC private-mode sequences that turn each on and off, is area of concern C4's own
resolution - the plan's first step, not guessed here.

### R5: A pane whose program has mouse reporting on (R4) gets real mouse reports

A click, drag or wheel gesture over such a pane reaches the program as the byte sequence
its own mode expects, in place of a local scroll or selection. Encoded by the app, in a
new module beside `crates/app/src/keys.rs` with the same plain-function shape, and sent
over the attachment's existing stream: `crates/app/src/client.rs`'s `Writer::send_input`
already carries ordinary keyboard input there, and a client can already send arbitrary
bytes on an open stream (`steg_sdk::Connection::send_data`) - no new wire method for
sending.

### R6: A mouse gesture over a pane with no mouse reporting on scrolls or selects instead

The wheel or trackpad scrolls the view (R3); a drag held with the primary button selects
text (R7). On the alternate screen (a full-screen program such as `less` or `man`) with
no mouse reporting on, the wheel instead sends the program plain Up/Down arrow key
presses, the way other terminals already do, rather than scrolling steg's own scrollback
- the alternate screen has none of its own to scroll into. Holding Shift while dragging
always selects locally, even over a pane whose program has mouse reporting on (R5) - the
person's own way to select text in a program that would otherwise take the drag for
itself, matching the same gesture other terminals give for exactly this.

### R7: A person can select text with the mouse and copy it

Selecting a range of text in a pane with the mouse, then copying it to the system
clipboard with the same gesture (Cmd-C) that already pastes with Cmd-V
(`crates/app/src/main.rs`'s `is_paste_keystroke`). A double-click selects the word under
the pointer; a triple-click selects the whole line. A selection is dropped, rather than
left pointing at the wrong text, the moment the screen changes under it. Copying trims
the trailing blank cells from each selected line and joins lines with a newline; joining
a soft-wrapped line with the one that follows it as if it were never wrapped is an
explicit non-goal of this cut - nothing in `steg_sdk::Row` or `CellStyle` today records
that a line was wrapped rather than ended, so this spec does not guess at a shape for
that. Screen-only selection is a plain app concern: `crates/app/src/model.rs`'s `Model`
already holds every drawn row as styled runs, so highlighting and extracting text needs
no kernel or server change. Selecting into scrollback (area of concern C5, decided: in
this cut) inherits area of concern C2's decided answer.

### R8: A cursor move with no cell change still reaches the window at once

An arrow key or a non-erasing backspace redraws the cursor in the same frame it moves,
rather than waiting for the next typed character.
- delivered by: pull request 99

Already built (`crates/app/src/model.rs`, `crates/kernel/src/terminal.rs`) and waiting on
Bruk's own live run, not rebuilt by this cut.

### R9: Ctrl, Alt and Shift reach the terminal together with a named key

Held with a named key that already reaches the terminal unchanged - the arrow keys, Home,
End, Page Up, Page Down, Delete - the combination sends a byte sequence the program can
tell apart from the bare key, rather than the modifier being dropped. Shift held with Tab
already sends `CSI Z` (`named_key_bytes`'s own `shift` parameter) - unchanged, cited here
as already covering the one case the intent names for Tab, not rebuilt. For the rest, two
shapes of the published xterm convention, by the bare key's own ending: a key whose bare
form ends in a letter (the arrows' `A`/`B`/`C`/`D`, Home's `H`, End's `F`) takes the
modifier as `CSI 1 ; n <letter>`; a key whose bare form ends in `~` (Page Up, Page Down,
Delete) takes it as `CSI <code> ; n ~`, the modifier parameter before the tilde, never
after a letter that is not there. Either way `n` is `1 + shift·1 + alt·2 + ctrl·4`.
Confirmed against this machine's own zsh default `bindkey` table, which already binds
`^[[1;5C`/`^[[1;5D` - exactly this convention's own Ctrl-Right/Ctrl-Left - to `forward-
word`/`backward-word`, the "moving by word at a prompt" case the intent names.

Alt (Option) with Left and Right is the one named-key pair that does not use that
convention: it sends `ESC b` and `ESC f` (word back, word forward) instead, matching what
macOS's own Terminal.app already sends by default. zsh's own default bindings do not bind
the xterm Alt form at all (confirmed on this machine: no `^[[1;3...` binding exists, only
`^[b`/`^[f`), so the xterm form would silently do nothing at a prompt, which is not
"moving by word." Alt-Backspace sends `ESC DEL` (delete word back) for the same reason.
Every other modifier combination on these keys, including Alt with the others, uses the
xterm convention above.

A related, already-present gap this requirement also closes, since R12 cannot pass
without it: Alt held with a plain printable key does not today send an `ESC`-prefixed
Meta byte at all. `crates/app/src/keys.rs`'s `key_to_bytes` falls through to `key_char`'s
own bytes, and for Alt the macOS backend sets `key_char` to the Option layer's own
composed character (confirmed directly in the pinned `gpui-0.2.2` source, `src/platform/
mac/events.rs`'s `parse_keystroke`: alt-only sets `key_char` from `chars_for_modified_
key(..., OPTION_MOD)` - "∫" for Alt-b, not "b" - while leaving `key` itself as the plain,
unmodified character). This requirement sends `ESC` followed by `key`'s own bytes
instead, whenever Alt is held with no Control and the key is not one `named_key_bytes`
already maps - the ordinary Meta convention every emacs-mode shell binding (zsh's own
default `^[b`/`^[f` among them) already expects, and the same convention Alt-Left/Alt-
Right/Alt-Backspace above are written to match by hand for keys that have no `key_char`
of their own.

This supersedes the deliberate choice `crates/app/src/keys.rs`'s own module doc states
today ("every other named key's own modifiers are dropped, not encoded") and the test row
that proves it (`ctrl-left (modifier dropped, arrow still sent)`, in `every_row_in_the_
plans_own_table_maps_as_the_plan_says`): both the doc comment and that row's own expected
bytes are updated by this requirement, not left in place as a weakened check
(`.claude/rules/testing.md`). Lives in `crates/app/src/keys.rs`, not the sdk: `pane send
--key`'s own grammar (doc-2) has no modifier syntax, so `steg_sdk::named_key_bytes` is
unchanged.

### R10: A bare arrow key honours whether the program has asked for application cursor keys

`vim`, `less` and every other program built on a curses-style library ask the terminal
for "application cursor keys" (DECSET mode 1, DECCKM) as part of entering their own full-
screen mode - confirmed on this machine: `infocmp xterm-256color`'s own `smkx` capability
is `\E[?1h\E=`, the mode steg's own `TERM` (`PANE_TERM`, `xterm-256color`) tells every
program to expect, and that same terminfo's `kcuu1`/`kcud1`/`kcuf1`/`kcub1` (what an arrow
key must send for the program to recognise it as one) are the `SS3` form (`\EOA` and so
on), not the `CSI` form steg sends today unconditionally. A bare, unmodified arrow key
sends the `SS3` form while the program has asked for it and the `CSI` form otherwise; a
modified arrow key (R9) always sends the `CSI` form with its own modifier parameter,
whichever mode is on - the `SS3` form has no parameter slot for one, xterm's own
convention, not steg's choice. Depends on R4's own DECCKM surface. Without this, an arrow
key pressed while `vim` or `less` is reading raw input is not recognised as an arrow key
at all, by their own terminfo - this is why R12 (vim and less usable) names it as a
requirement here rather than leaving it assumed.

### R11: A paste is wrapped in bracketed-paste markers when the program has asked for them

Part of doc-9 R14's own feature list ("bracketed paste"), not built today:
`crates/app/src/main.rs`'s `send_pasted_text` sends a paste's text plain, with no
markers, regardless of what the program asked for - a program that turns bracketed paste
on (DECSET 2004) and a person who pastes several lines at a zsh prompt sees them run one
at a time, as separate commands, rather than inserted as one block. When R4 reports
bracketed paste is on for a pane, a paste is sent as the text between the standard
markers (`CSI 200 ~` before, `CSI 201 ~` after); when it is off, a paste is sent exactly
as today.

### R12: vim, tmux, htop and less are each usable for ordinary work in a pane

Moving around with the keyboard, scrolling, and the mouse where the program itself reads
it. A composite of R3, R5, R6, R7, R8, R9, R10 and R11: checked by Bruk, who opens each of
the four in a pane and works in it for a few minutes; this requirement is met when
nothing about scrolling, the mouse, selection, key handling or paste stops him in any of
the four.

## Design

### Order of work (C6, decided)

The sibling intent's own first task (moving GPUI to its own pinned commit of Zed's
repository) lands on `main` before any of this cut's window-touching code is built. Work
in this cut that does not touch app window code starts at once: R2's shell test, C2's
paging method in the sdk and server, R4's kernel and sdk mode surface, the pure key and
mouse byte encoders (R9, R10, R11), and R1's bundle recipe. Work that touches the window
itself - R3's scroll view, R5's mouse event handling, R7's selection painting - starts
only once the GPUI move is on `main`.

### Opening the app (R1)

A new recipe in the `justfile` (a verb `check-recipes` already requires be on its list,
`tools/src/steg_tools/recipes.py` - the plan names and adds one, e.g. `build-app`) builds
both binaries with `cargo build --release`, assembles `target/release/steg-app.app/
Contents/MacOS/{steg-app,steg}` and a minimal `Info.plist` (`CFBundleExecutable: steg-
app`, a bundle identifier, `CFBundleName: steg`), then copies the whole bundle to
`~/Applications/steg.app`, making that folder first if it does not exist - the step that
makes "opens from Spotlight" true, since Spotlight does not index a build output folder
inside the repository. No icon resource: doc-10 already puts "an icon for the app, the
menu bar and the Dock" out of scope, so the bundle carries none and macOS shows its own
generic application icon - nothing here asks for one. No code signing or notarisation
step (Q2).

### The shell (R2, C1 decided)

`crates/server/src/runtime/start.rs`'s `launch_spec` resolves `Program::Shell` to
`vec![self.login.argv0.clone()]` today - the bare shell path, attached to a real
pseudo-terminal, with no `-l` and no `-i`. Area of concern C1 (decided: option (a)) reads
doc-8 R99 as naming only `crates/server/src/login_env.rs`'s own capture shell, not this
one, so this requirement is free to build against the per-pane shell alone. Whether that
bare invocation already behaves interactively, and so already sources `.zshrc`, is
unknown until R2's own test is written and run; if it does, this requirement needs no
change to `launch_spec` at all, only the test. `login_env.rs`'s own capture and its own
test stay exactly as they are either way.

### Scrollback (R3, R6, C2 decided, C3 decided)

`crates/app/src/terminal_element.rs`'s `paint_grid` already walks only as many of
`model.rows()` as `metrics.visible_rows()` calls for. Scrolling back is drawing a
different window into a larger row set the app holds, not a new painting mechanism: a new
piece of per-window state (a new module, e.g. `crates/app/src/scrollback.rs`) holds
whatever rows behind the live screen the app has fetched and the current offset, and
`AppWindow`'s render path swaps which rows `terminal_element::terminal` is given when the
offset is non-zero; the same state is what a new key press or paste resets to zero, and
what new output while scrolled back leaves untouched. C2 (decided: option (a)): those rows
come from a new paging method on the API - `crates/sdk/src/screen.rs`'s `RowId`/`Page`
gain `serde` derives, `crates/sdk/src/description/methods/pane.rs` gains a `pane`-scoped
method shaped like `pane.attach` and `pane.capture` (a target, a starting `RowId`, a row
count; returns the `Page` the kernel's own already-built `Terminal::page`/`oldest_row`
produce), `crates/server/src/dispatch/pane.rs` gains its dispatch arm, and the app calls
it from `scrollback.rs`. The old board's TASK-1.115 already settled the shape of this
exchange, as history: "a request names the rows it wants and the answer says which rows
it holds and which no longer exist" (its own AC #1) - never built, kept only as the
already-worked-through shape this method follows, not edited. C3 (decided): the offset
itself is the app's own view state, nothing the server holds - this cut makes exactly one
attachment per pane, so there is no second client's own offset to keep apart from the
first, and this spec adds no server-side position of any kind.

### Input modes (R4, R5, R6, R10, R11, C4)

Three crates, one shape, four facts. `crates/kernel/src/terminal.rs`'s `Terminal` gains
the four accessors R4 names - `alternate_screen` already exists and needs no change, the
other three (mouse mode, bracketed paste, DECCKM) are new - kernel-owned, since the
kernel is where the engine's own state already lives, same as `cwd`/`title`.
`crates/sdk/src/screen.rs`'s `Screen` (and so `ScreenUpdate::Full`/`Delta`) gains a field
for each, serialised the same way `Cursor` already is - sdk-owned, since these are shapes
that cross the API (doc-16 R105). The app reads all four from its `Model`: a new module
beside `keys.rs` (app-owned, the same pure-function shape) encodes a mouse event into
bytes or a local scroll/selection decision (R5, R6); `keys.rs` itself reads DECCKM for a
bare arrow (R10); `main.rs`'s `send_pasted_text` reads bracketed paste (R11). C4 (its own
resolution, decided as a process, not yet as a fact): the plan's first step reads
`ghostty-vt`'s own public bindings directly to check whether mouse mode, bracketed paste
and DECCKM are already exposed there; if they are, the kernel reads them from the engine.
If they are not, the kernel falls back to tracking the relevant DEC private-mode
sequences itself (1000/1002/1003/1006 for mouse, 2004 for bracketed paste, 1 for DECCKM)
as they are written - the allowed fallback, at the cost of a second place that state can
drift from the engine's own. The plan states, for each of the three, which of the two it
found.

### Selection and copy (R7, C5 decided)

App-only for the screen itself: `crates/app/src/model.rs`'s `Model` already holds every
drawn row as styled runs, so a selection is a pair of (row, column) bounds the app keeps
alongside the model, used both to paint a highlight in `terminal_element.rs` and to build
the plain text `cx.write_to_clipboard` takes on copy - the same clipboard gpui API
`cx.read_from_clipboard` already uses for paste (`crates/app/src/main.rs`). A double-click
and a triple-click are gpui's own click-count on a mouse-down event, read the same way the
new mouse module (above) reads any other click. No kernel or server change for a
selection that never leaves the screen. C5 (decided: in this cut): a selection dragged
into scrollback needs the same rows C2's paging method fetches for R3, built after that
method and the scroll view exist, not before - the order C6 already sets for window-
touching work.

### The cursor fix (R8)

Nothing to design: pull request 99 is the whole of it, already built, waiting only on
Bruk's own live run before it merges.

### Keyboard modifiers (R9, R10)

`crates/app/src/keys.rs`'s `key_to_bytes` gains two new steps. First, between its
existing step 2 (the C0 control-code table) and step 3 (the named-key table): when a
modifier is held together with a key the named-key table or the arrow table would
otherwise map unmodified, the xterm sequence R9 describes is sent instead, except Alt-
Left/Alt-Right/Alt-Backspace, which are matched before that table at all and sent as
`ESC b`/`ESC f`/`ESC DEL`. Second, at the very end, in place of today's bare
`key_char.map(...)`: when Alt is held with no Control and the key is not otherwise
mapped, `ESC` followed by `key`'s own bytes is sent instead of `key_char`'s. A bare arrow
additionally reads R4's own DECCKM field to choose `SS3` or `CSI` (R10) before any
modifier is considered. `steg_sdk::named_key_bytes` itself is untouched throughout -
`pane send --key` has no modifier grammar to drive it with one (doc-2) - so every table
this requirement adds is new, app-only code beside it, not a change to the sdk's shared
function.

### Bracketed paste (R11)

`crates/app/src/main.rs`'s `send_pasted_text` reads R4's own bracketed-paste field before
building its one `send_input` call: wrapped in the standard markers when it is on,
exactly as today when it is off. No change to how the clipboard is read, only to what is
sent.

### Using real programs (R12)

Nothing new to design beyond R3 through R11 together; this requirement is the acceptance
check across all of them, run by Bruk, not a piece of code of its own.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| The spec documents (`docs/spec/`) and decision records (`docs/decisions/`) already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none. | This spec cites doc-9 R14, R15, R17, R19, R92; doc-10 R29, R79; doc-8 R99; doc-13 R59; doc-16 R98, R101-R106; decision-3's feature matrix - and rewrites none of their text. R4/R5/R10/R11 and R9 build only part of R14 (mouse reporting, application cursor keys and bracketed paste, not the kitty keyboard protocol or OSC 52) and part of R17 (selection and copy, not find in scrollback or clickable links) - the rest of each stays open for a later cut. |
| The app's design is the Design artifact (decision-10); components are built on GPUI directly (decision-11). Nothing from Zed's GPL crates enters the build. | Every new piece of app UI this spec names (the scroll view, the selection highlight, mouse handling) is built on GPUI's own API, the same way `terminal_element.rs` already is; nothing here adds a dependency on Zed's terminal or editor crates. A sibling intent moves GPUI itself to a pinned commit of Zed's own repository for off-screen drawing (area of concern C6, decided as an ordering question) - that is a permissively licensed dependency's own source, the question this constraint is about, and is that intent's to settle, not rewritten here. |
| Workers do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard on Bruk's machine. Bruk does the live checks himself. | R1 and R12 name exactly what Bruk does and looks at; nothing in this spec's design asks a worker to run, inject input into, screenshot or read the clipboard of a live app. |
| A pull request that changes how the app looks carries an image, and a recording when it moves. | Open question Q1. |
| macOS only. | The bundle recipe (R1's design) produces a macOS `.app` and nothing else; no new code in this spec is written for another platform. |
| This intent is taken ahead of M1a and M1b, in the order `CLAUDE.md` sets for the stopping points, at Bruk's ask: he wants to use steg daily now. It takes select and copy, and key handling, out of M1b's list early, and adds no requirement to M1 and moves none out. | This intent's own existence and this spec's requirements are exactly that reordering; R7 is the select/copy piece and R9, R10 and R11 are the key-handling and paste pieces named as taken early, and nothing here adds a requirement to M1 or removes one. |

## Open questions from intent

### Q1: How does a change in this cut that alters how the app looks get its image and recording, when workers may not capture the screen and the recording tool is not in this cut?
- answer: answered

Answered by Bruk, updating the intent's own first proposal: the tool that draws the app
with no window and writes stills and a recording is covered by a separate, now-accepted
intent, `record-the-app-without-a-window` (merged to `main` as this spec was being
written), which moves GPUI to a pinned commit of Zed's own repository so it can draw off
screen. That intent's own spec and the tool it describes are not built yet and are not
part of this cut. Until the tool lands, a pull request in this cut that changes how the
app looks lists exactly what to look at and how to reach it, and waits for Bruk to look
himself; once it lands, such a pull request gets its image and recording from that tool
instead. Either way, the behaviour itself is proved by the tests below the window this
spec's requirements name (the model, the element, the kernel, the server), which workers
can run. Because that sibling intent changes GPUI underneath this one, see area of
concern C6.

### Q2: Is the app bundle only for this machine (built locally, unsigned), or signed and notarised?
- answer: answered

Built locally, unsigned, for this machine only (Bruk). Signing and notarising are out of
this cut; nothing in doc-13's distribution requirements asks for either yet.

### Q3: How will Bruk judge that this cut is reached?
- answer: answered

Bruk has done a day of his own work in steg and has filed nothing that stopped him
(Bruk). R12's own per-program check is the same judgement run narrowly, on four named
programs, before the whole day is asked for.

## Areas of concern

### C1: The shell requirement sits next to a recorded, accepted limit on the server's own environment capture
- owner: Bruk

`crates/server/CLAUDE.md` and `crates/server/src/login_env.rs`'s own module doc already
record, as accepted, that the server's once-per-start environment capture runs the login
shell as `-l` without `-i`, so it never sources `.zshrc` - proved by its own test,
`capture_login_environment_sources_the_login_profile_not_the_interactive_one`, which
asserts a `.zshrc`-only marker does *not* appear. That capture feeds every pane's
environment (doc-8 R99: "takes its environment from a login shell"), command panes and
shell panes alike; R2 is about a different shell, the one a shell pane itself runs,
started separately in `runtime/start.rs`. The two cannot be told apart by reading R99's
own wording alone - "a login shell" - which this spec reads as naming the capture, not
the per-pane shell, since only the capture is about the server's own startup and only it
carries the accepted-limit comment. Options were: (a) keep R99 scoped to the capture, as
read here, and build R2 against the per-pane shell alone, leaving the capture and its
test untouched; (b) treat R99 as covering the per-pane shell too, in which case R2
conflicts with an M1 requirement in force and needs its own decision from Bruk before a
plan can be written for it.

**Decided (option (a)):** doc-8 R99 names the server's own environment capture; the
per-pane shell `runtime/start.rs` starts is not covered by it. The intent's own problem
statement, re-read, describes the capture too ("started as a login shell that is not
interactive"), not the per-pane shell - R2's own design is written to that corrected
record. Whether the per-pane shell already sources `.zshrc` today, needing no change to
`launch_spec` at all, is left for R2's own test to find out, not guessed here either way.

### C2: Where the rows a scrolled-back view draws come from
- owner: Bruk

`crates/kernel/src/terminal.rs`'s `Terminal::page`/`oldest_row` (built under TASK-1.115's
own kernel half) already fetch scrollback by absolute row identity, with styled runs, but
nothing exposes them over the wire: `RowId`/`Page` in `crates/sdk/src/screen.rs` are
deliberately not `serde`-derived yet, and `crates/sdk/src/description/methods/pane.rs`
has only `pane.capture --scrollback`, which returns plain, trimmed text, read whole, with
no styling and no row identity. Two ways to answer R3 were on offer:
(a) Add a paging method to the API (a new `pane.page`-shaped method, `RowId`/`Page` made
serialisable, a server dispatch handler, an app request path) - full fidelity (colour,
style, stable row identity across pruning), at the cost of being the largest piece of
wire work in this cut, touching the sdk, the server and the app.
(b) Reuse `pane.capture --scrollback` from the app - no wire change, but plain text only:
no colour or style, so a scrolled-back row would draw differently from a live one in the
same window, and no row identity to key a selection or a future page boundary on.
Either way, whichever rows this draws still have to be fed through
`terminal_element.rs`'s own painting path inside R19's 12 ms budget.

**Decided (option (a)):** the paging method on the API, with styled rows and row
identity, so a scrolled-back row looks like a live one, not a plain-text approximation of
it. The old board's TASK-1.115 already settled the shape of the wire exchange (its own
AC #1, "a request names the rows it wants and the answer says which rows it holds and
which no longer exist"), as history - cited by task number only, never built, never
edited.

### C3: Whether a pane's scroll position is kept once per attachment, or once per pane
- owner: Bruk

Tied to C2. Today the app makes exactly one attachment per pane, so "the view's current
offset" has only ever one place to live - this app's own new state (R3's design) - and
nothing forced an answer on its own. If C2 were answered with (b) instead, there would be
no server-side concept of position at all, only the app's own.

**Decided:** the scroll offset is the app's own view state; the server holds no scroll
position of any kind in this cut, whichever way C2 went. Whether two clients attached to
the same pane could keep independent offsets stays unanswered, since this cut only ever
makes one attachment per pane and doc-8 R7 (two clients on one session) is M3, not this
cut's.

### C4: Whether the terminal engine's own bindings expose mouse-report mode, bracketed paste and DECCKM at all
- owner: Bruk

`crates/kernel/src/terminal.rs` exposes no method today for reading the engine's
currently-set mouse-reporting mode, bracketed-paste mode, or application-cursor-keys
mode; decision-3's own feature matrix records "mouse reporting (1000/1006) | handled" for
both candidate engines, but that is about the engine parsing a program's own request to
turn a mode on, not about a caller being able to ask it back. Whether `ghostty-vt`'s
public Rust API exposes a way to read any of this state at all - the one piece of this
spec this task was scoped not to check, by reading only what the kernel exposes - is
confirmed only once the plan reads the engine's own bindings directly.

**Decided (as a process, not yet as a fact):** the plan's first step reads the engine's
own bindings directly for all three. Where the engine exposes the state, the kernel reads
it from there - the preferred answer. Where it does not, the kernel is allowed to fall
back to tracking the relevant DEC private-mode sequences itself (1000/1002/1003/1006 for
mouse, 2004 for bracketed paste, 1 for DECCKM) as they are written, at the cost of a
second place that state can drift from the engine's own. The plan states, for each of the
three, which of the two it found - this spec does not guess which.

### C5: Selecting into scrollback depends on C2's answer
- owner: Bruk

R7's own screen-only selection needs nothing from C2. Dragging a selection up past the
top of the live screen, into scrollback, needs those rows already fetched and held the
same way the live screen's rows are - whichever shape C2 settled on for R3 is what this
extension draws from.

**Decided:** selecting into scrollback is in this cut, not deferred - built after C2's
paging method and R3's scroll view exist, in that order, not before either.

### C6: A sibling intent moves GPUI itself while this one is being built
- owner: Bruk

`record-the-app-without-a-window` (its intent accepted onto `main` as this spec was being
written) moves GPUI to a pinned commit of Zed's own repository so the app can be drawn
with no window, for Q1's own stills and recordings. Its own constraints already say "the
first cut of the daily terminal is being specified at the same time and changes the same
app; this work must not block it" - the same ordering risk named here, read from the
other side. Its own spec and the tool itself are not built yet; this cut's new app code
(R3's scroll view, R5's mouse handling, R7's selection) is written against the GPUI
version pinned today (`crates/app/CLAUDE.md`), which that sibling intent's own work will
move later.

**Decided (ordering):** the sibling intent's own first task (moving GPUI to the pinned
commit) lands on `main` before any of this cut's window-touching code is built - see
"Order of work" under Design. Work that does not touch the window starts at once; work
that does (R3's scroll view, R5's mouse event handling, R7's selection painting) starts
only once that move is on `main`, rather than being built twice.
