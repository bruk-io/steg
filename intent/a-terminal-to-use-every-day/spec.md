---
kind: spec
---
# Spec: Steg works as a terminal Bruk can use every day

## Requirements

### R1: The app opens like any other macOS app, from the Dock or Spotlight

A `.app` bundle, built locally for this machine (Q2), holds the GPUI window binary
(`steg-app`) and the `steg` binary side by side in `Contents/MacOS/`. `crates/app/src/
startup.rs`'s own `resolve_binary` already looks for `steg` beside its own binary before
falling back to a missing-binary error; placing both there means the window finds and
autostarts the server with no new environment variable and no checkout. Checked by Bruk:
he opens the built bundle from the Dock or by name from Spotlight and a window opens.

### R2: A shell pane reads the person's own `.zshrc`

An alias, a function or a prompt set only in `~/.zshrc` shows in a pane whose program is
the person's own shell (`steg_sdk::Program::Shell`). This is the per-pane shell's own
start (`crates/server/src/runtime/start.rs`'s `launch_spec`), a different shell
invocation from the server's own once-per-start environment capture (`crates/server/src/
login_env.rs`), which stays exactly as `crates/server/CLAUDE.md` already records it -
login, not interactive, so it alone never sources `.zshrc` either. This requirement does
not touch that capture or its own test (area of concern C1). Checked by a functional test
shaped like `runtime/start.rs`'s existing `a_shell_pane_not_only_a_command_pane_gets_the_
same_composed_environment`: a throwaway `$HOME` with a `.zshrc` exporting a marker, a real
shell pane, the marker read back from the pane's own screen.

### R3: The wheel or trackpad scrolls a pane's view back through its kept output

Scrolling moves only what the window currently draws. It never sends anything to the
pane's program and never changes the live screen the server reports to any other client
attached to the same pane. How far back the view can go is bounded by what the server
keeps (doc-9 R15, 10,000 lines by default) and by which of area of concern C2's two
options the plan builds. Checked by test: the app's model, given rows behind the live
screen, draws them in place of the current screen with no call to the writer.

### R4: A client can read whether a pane's program has turned mouse reporting on

And in which protocol. This is new surface: the kernel reads it from the engine's own
tracked state (`crates/kernel/src/terminal.rs`), and the sdk carries it on `Screen`/
`ScreenUpdate` (`crates/sdk/src/screen.rs`), the same way `Cursor` already travels on
both. Whether the engine's own public bindings expose a way to read this at all is
confirmed only once the plan reads them, not assumed here from decision-3's feature table
alone (area of concern C4).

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
text (R7). Neither reaches the pane's program, which never asked for either.

### R7: A person can select text with the mouse and copy it

Selecting a range of text in a pane with the mouse, then copying it to the system
clipboard with the same gesture (Cmd-C) that already pastes with Cmd-V
(`crates/app/src/main.rs`'s `is_paste_keystroke`). Screen-only selection is a plain app
concern: `crates/app/src/model.rs`'s `Model` already holds the drawn rows as styled runs,
so highlighting and extracting text needs no kernel or server change. Selecting into
scrollback inherits area of concern C2's answer (area of concern C5).

### R8: A cursor move with no cell change still reaches the window at once

An arrow key or a non-erasing backspace redraws the cursor in the same frame it moves,
rather than waiting for the next typed character.
- delivered by: pull request 99

Already built (`crates/app/src/model.rs`, `crates/kernel/src/terminal.rs`) and waiting on
Bruk's own live run, not rebuilt by this cut.

### R9: Ctrl, Alt and Shift reach the terminal together with a named key

Held with a named key that already reaches the terminal unchanged - the arrow keys, Home,
End, Page Up, Page Down, Delete - the combination sends a byte sequence the program can
tell apart from the bare key, rather than the modifier being dropped. This supersedes the
deliberate choice `crates/app/src/keys.rs`'s own module doc states today ("every other
named key's own modifiers are dropped, not encoded") and the test row that proves it
(`ctrl-left (modifier dropped, arrow still sent)`, `every_row_in_the_plans_own_table_maps_
as_the_plan_says`): both the doc comment and that row's own expected bytes are updated by
this requirement, not left in place as a weakened check
(`.claude/rules/testing.md`). Uses the published xterm modifier convention (`CSI 1 ; n
<letter>`, where `n` is `1 + shift·1 + alt·2 + ctrl·4`) - the same kind of public,
documented sequence `keys.rs`'s own module doc already cites every other mapping in the
file against. Confirmed against this machine's own zsh default `bindkey` table, which
already binds `^[[1;5C`/`^[[1;5D` - exactly this convention's encoding of Ctrl-Right/
Ctrl-Left - to `forward-word`/`backward-word`, the "moving by word at a prompt" case the
intent names. Lives in `crates/app/src/keys.rs`, not the sdk: `pane send --key`'s own
grammar (doc-2) has no modifier syntax, so `steg_sdk::named_key_bytes` is unchanged.

### R10: vim, tmux, htop and less are each usable for ordinary work in a pane

Moving around with the keyboard, scrolling, and the mouse where the program itself reads
it. A composite of R3, R5, R6, R7, R8 and R9: checked by Bruk, who opens each of the four
in a pane and works in it for a few minutes; this requirement is met when nothing about
scrolling, the mouse, selection or key handling stops him in any of the four.

## Design

### Opening the app (R1)

A new recipe in the `justfile` (a verb `check-recipes` already requires be on its list,
`tools/src/steg_tools/recipes.py` - the plan names and adds one, e.g. `build-app`)
assembles `target/<profile>/steg-app.app/Contents/MacOS/{steg-app,steg}` and a minimal
`Info.plist` (`CFBundleExecutable: steg-app`, a bundle identifier, `CFBundleName: steg`).
No icon resource: doc-10 already puts "an icon for the app, the menu bar and the Dock"
out of scope, so the bundle carries none and macOS shows its own generic application
icon - nothing here asks for one. No code signing or notarisation step (Q2).

### The shell (R2)

`crates/server/src/runtime/start.rs`'s `launch_spec` resolves `Program::Shell` to
`vec![self.login.argv0.clone()]` today - the bare shell path, attached to a real
pseudo-terminal, with no `-l` and no `-i`. Whether that already starts an interactive
shell (and so already sources `.zshrc`, since a shell with both its input and output
connected to a terminal and no command argument is ordinarily interactive by convention,
login or not) or needs an explicit `-i` added to that `Vec` is what R2's own test settles;
either way nothing here changes `crates/server/src/login_env.rs`'s own capture shell,
which stays `-l` without `-i` exactly as recorded (area of concern C1).

### Scrollback (R3, R6, C2, C3)

`crates/app/src/terminal_element.rs`'s `paint_grid` already walks only as many of
`model.rows()` as `metrics.visible_rows()` calls for. Scrolling back is drawing a
different window into a larger row set the app holds, not a new painting mechanism:
a new piece of per-window state (a new module, e.g. `crates/app/src/scrollback.rs`)
holds whatever rows behind the live screen the app has fetched and the current offset,
and `AppWindow`'s render path swaps which rows `terminal_element::terminal` is given
when the offset is non-zero. Where those rows come from is area of concern C2; whether
more than one attachment to the same pane can each hold a different offset is area of
concern C3 - today's app only ever makes one attachment per pane, so this does not have
to be answered to build this requirement, only acknowledged as unanswered for later.

### Mouse (R4, R5, R6, C4)

Three crates, three jobs. `crates/kernel/src/terminal.rs`'s `Terminal` gains a method
reading the engine's own currently-tracked mouse-report mode (none of its existing `pub
fn`s expose this today) - kernel-owned, since the kernel is where the engine's own state
already lives, same as `cwd`/`title`/`alternate_screen`. `crates/sdk/src/screen.rs`'s
`Screen` (and so `ScreenUpdate::Full`/`Delta`) gains a field for it, serialised the same
way `Cursor` already is - sdk-owned, since this is a shape that crosses the API (doc-16
R105). The app reads that field in its `Model` and a new module beside `keys.rs`
(app-owned: this is keystroke-shaped logic, a pure mapping from a mouse event and the
current mode to bytes or to a local scroll/selection decision, with no dependency this
crate does not already have) encodes a press, release, drag or wheel event into the byte
sequence the mode calls for, sent the same way `Writer::send_input` already sends
keyboard input (R5's own doc above).

### Selection and copy (R7, C5)

App-only for the screen itself: `crates/app/src/model.rs`'s `Model` already holds every
drawn row as styled runs, so a selection is a pair of (row, column) bounds the app keeps
alongside the model, used both to paint a highlight in `terminal_element.rs` and to build
the plain text `cx.write_to_clipboard` takes on copy - the same clipboard gpui API
`cx.read_from_clipboard` already uses for paste (`crates/app/src/main.rs`). No kernel or
server change for a selection that never leaves the screen. A selection dragged into
scrollback needs whatever rows C2 settles on to already be fetched, which is the only way
this requirement depends on that concern.

### The cursor fix (R8)

Nothing to design: pull request 99 is the whole of it, already built, waiting only on
Bruk's own live run before it merges.

### Keyboard modifiers (R9)

`crates/app/src/keys.rs`'s `key_to_bytes` gains a new step between its existing step 2
(the C0 control-code table) and step 3 (the named-key table): when `modifiers.control`,
`modifiers.alt` or `modifiers.shift` is held together with a key `named_key_bytes` would
otherwise map unmodified, and at least one of those three is set, the xterm `CSI 1 ; n
<letter>` sequence is sent instead of the bare one. `steg_sdk::named_key_bytes` itself is
untouched - `pane send --key` has no modifier grammar to drive it with one (doc-2) - so
this table is new, app-only code beside it, not a change to the sdk's shared function.

### Using real programs (R10)

Nothing new to design beyond R3, R5, R6, R7, R8 and R9 together; this requirement is the
acceptance check across all of them, run by Bruk, not a piece of code of its own.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| The spec documents (`docs/spec/`) and decision records (`docs/decisions/`) already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none. | This spec cites doc-9 R14, R15, R17, R19, R92; doc-10 R29, R79; doc-8 R99; doc-13 R59; doc-16 R98, R101-R106; decision-3's feature matrix - and rewrites none of their text. R4/R5 and R9/R10 build only part of R14 (mouse reporting, not bracketed paste, the kitty keyboard protocol or OSC 52) and part of R17 (selection and copy, not find in scrollback or clickable links) - the rest of each stays open for a later cut. |
| The app's design is the Design artifact (decision-10); components are built on GPUI directly (decision-11). Nothing from Zed's GPL crates enters the build. | Every new piece of app UI this spec names (the scroll view, the selection highlight, mouse handling) is built on GPUI's own API, the same way `terminal_element.rs` already is; nothing here adds a dependency on Zed's terminal or editor crates. A sibling intent moves GPUI itself to a pinned commit of Zed's own repository for off-screen drawing (area of concern C6) - that is a permissively licensed dependency's own source, the question this constraint is about, and is that intent's to settle, not rewritten here. |
| Workers do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard on Bruk's machine. Bruk does the live checks himself. | R1 and R10 name exactly what Bruk does and looks at; nothing in this spec's design asks a worker to run, inject input into, screenshot or read the clipboard of a live app. |
| A pull request that changes how the app looks carries an image, and a recording when it moves. | Open question Q1. |
| macOS only. | The bundle recipe (R1's design) produces a macOS `.app` and nothing else; no new code in this spec is written for another platform. |
| This intent is taken ahead of M1a and M1b, in the order `CLAUDE.md` sets for the stopping points, at Bruk's ask: he wants to use steg daily now. It takes select and copy, and key handling, out of M1b's list early, and adds no requirement to M1 and moves none out. | This intent's own existence and this spec's requirements are exactly that reordering; R7 and R9 are the select/copy and key-handling pieces named as taken early, and nothing here adds a requirement to M1 or removes one. |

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
(Bruk). R10's own per-program check is the same judgement run narrowly, on four named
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
carries the accepted-limit comment. If that reading is wrong - if R99 means every shell
steg ever starts must stay non-interactive - R2 cannot be built without first reopening
R99, which this spec does not do. Options: (a) keep R99 scoped to the capture, as read
here, and build R2 against the per-pane shell alone, leaving the capture and its test
untouched; (b) treat R99 as covering the per-pane shell too, in which case R2 conflicts
with an M1 requirement in force and needs its own decision from Bruk before a plan can
be written for it.

### C2: Where the rows a scrolled-back view draws come from
- owner: Bruk

`crates/kernel/src/terminal.rs`'s `Terminal::page`/`oldest_row` (built under TASK-1.115's
own kernel half) already fetch scrollback by absolute row identity, with styled runs, but
nothing exposes them over the wire: `RowId`/`Page` in `crates/sdk/src/screen.rs` are
deliberately not `serde`-derived yet, and `crates/sdk/src/description/methods/pane.rs`
has only `pane.capture --scrollback`, which returns plain, trimmed text, read whole, with
no styling and no row identity. Two ways to answer R3:
(a) Add a paging method to the API (a new `pane.page`-shaped method, `RowId`/`Page` made
serialisable, a server dispatch handler, an app request path) - full fidelity (colour,
style, stable row identity across pruning), at the cost of being the largest piece of
wire work in this cut, touching the sdk, the server and the app.
(b) Reuse `pane.capture --scrollback` from the app - no wire change, but plain text only:
no colour or style, so a scrolled-back row would draw differently from a live one in the
same window, and no row identity to key a selection or a future page boundary on.
Either way, whichever rows this draws still have to be fed through
`terminal_element.rs`'s own painting path inside R19's 12 ms budget.

### C3: Whether a pane's scroll position is kept once per attachment, or once per pane
- owner: Bruk

Tied to C2. Today the app makes exactly one attachment per pane, so "the view's current
offset" has only ever one place to live - this app's own new state (R3's design) - and
nothing forces an answer yet. If C2 is answered with (a), a server that paginates by row
identity may also need to know, per attachment, how far back each client has scrolled;
if answered with (b), there is no server-side concept of position at all, only the app's
own. Whichever way C2 goes, this spec leaves "can two clients attached to the same pane
scroll independently" unanswered rather than guessed, since doc-8 R7 (two clients on one
session) is M3, not this cut's.

### C4: Whether the terminal engine's own bindings expose mouse-report mode at all
- owner: Bruk

`crates/kernel/src/terminal.rs` exposes no method today for reading the engine's
currently-set mouse-reporting mode; decision-3's own feature matrix records "mouse
reporting (1000/1006) | handled" for both candidate engines, but that is about the
engine parsing a program's own request to turn reporting on, not about a caller being
able to ask it back. Whether `ghostty-vt`'s public Rust API exposes a way to read that
state at all - the one piece of this spec this task was scoped not to check, by reading
only what the kernel exposes - is confirmed only once the plan reads the engine's own
bindings directly. If it does not, R4 needs the kernel to track the mode itself, by
watching for the same DEC private-mode sequences (1000, 1002, 1003, 1006) as they are
written, which is more code and a second place that state can drift from the engine's
own.

### C5: Selecting into scrollback depends on C2's answer
- owner: Bruk

R7's own screen-only selection needs nothing from C2. Dragging a selection up past the
top of the live screen, into scrollback, needs those rows already fetched and held the
same way the live screen's rows are - whichever shape C2 settles on for R3 is what this
extension draws from; this spec does not choose a shape for scrollback twice.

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
move later. A worker building a task from this spec should expect that move to land
underneath it, not treat today's pin as fixed for the life of this cut.
