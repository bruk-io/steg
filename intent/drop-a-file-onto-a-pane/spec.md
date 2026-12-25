---
kind: spec
---
# Spec: A person can drop a file or screenshot onto a pane and get its path

## Requirements

An agent drafted this spec. The owner has not confirmed any choice in it. Where the intent gave a recommendation it is taken, except where it touches security or losing data: those are carried to the areas of concern, and the safest behaviour is required meanwhile.

No requirement in force is ended or changed. doc-9 R17 (copy and paste), `a-terminal-to-use-every-day.R11` (the paste markers) and `a-program-copies-to-clipboard.R9` (Cmd-C, Cmd-V and selecting behave as before) still hold.

### R1: Dropping a file on a pane pastes its absolute path at that pane's cursor

A folder is treated as a file. The path arrives as Cmd-V's text does: between the paste markers when the program has asked for bracketed paste, and without them when it has not. A pane scrolled back returns to the live screen first. Nothing else of the file is sent.

### R2: A path with any character but `A-Z a-z 0-9 / . _ -` is sent between single quotes

A single quote inside the path is written `'\''`, and each backslash `'\\'`: the quotes are closed, two backslashes written and the quotes opened again, because fish reads `\\` and `\'` as escapes inside single quotes. A path made only of the listed characters is sent bare. A shell (sh, bash, zsh or fish) receives each path as one argument that is the path, byte for byte.

### R3: Several files dropped together arrive as one paste, in the order macOS gives them

The paths are separated by one space.

### R4: What a drop sends ends with one space and never with Return

It holds no line ending at all, so a second drop does not run into the first and nothing is submitted.

### R5: A drag holding a path with a control character is refused whole

A control character is any of U+0000 to U+001F and U+007F to U+009F. No pane is marked, and a release sends nothing, not even the other files' paths. C1 carries this for the owner.

### R6: A drop sends nothing when a dropped path names no file at the moment of release

Nothing is sent for the other files either.

### R7: While files are dragged over a pane, that pane, and no other, is marked as receiving them

The pointer over a pane's header counts as over the pane. Over the bar, the side bar or the gap between panes no pane is marked. The mark goes when the drag leaves the window, ends or is cancelled. It is drawn only as the design describes it (C2); until the design does, the app takes no drop.

### R8: A drop's input goes only to the pane marked at the moment of release

With no pane marked, or if the marked pane has gone by then, nothing is sent. A drag passing over other panes sends them nothing, mouse reports included, whatever mouse mode their programs have on.

### R9: No pane is marked, and a drop does nothing, where a paste would not go to a pane's program

That is: a pane whose program has ended; while the palette or the find field is open; and while a new tab or session asked for is not yet shown. A drop puts nothing in the palette or the find field, is not held for a later pane, and does not count as the Return that runs an ended pane's program again.

### R10: The pane that takes a drop becomes the current pane

So the person sees the cursor beside the path and can go on typing. The window also comes to the front.

### R11: A drop writes, copies, moves and deletes no file, and reads no file's contents

It asks only whether each path names a file (R6). Steg asks macOS for no new permission for this.

### R12: Dropping a screenshot's thumbnail pastes the path of an image file the program in the pane can read

Checked on a real Mac, in a shell and in Claude Code, and checked again a few minutes after the drop. C3 and C4 say what happens if the check fails.

## Design

**What the design says** (decision-10; the artifact's pages were read on 2026-12-25). It draws no drop target and says nothing of dragging a file. The only thing "while dragging" found is the split handle (Molecules). The nearest thing is the Tokens page: "The active pane is marked three ways: a lighter surface, the accent ramp across its caption, and a filled cursor in the session colour." No visual value is taken from that or invented here. The mark is added to the Design artifact before the app draws it, as the intent's Q3 recommends. A proposal to start that from: draw the pane under the drag as the active pane is drawn, which needs no new value. Whatever the design settles goes into `crates/ui` by token name.

**No server or protocol change.** The app sends the bytes on the pane's input stream, as Cmd-V does.

**Making the text** (new, pure, in `crates/app`). A function from a list of paths to either the text or a refusal: the control character check (R5), the quoting (R2) and the joining (R3, R4). The paste itself goes through `pasted_bytes` in `crates/app/src/window.rs`, which wraps it when the program has asked (R1). The spec of `send-a-prompt-or-interrupt-to-a-pane` (pull request 421, not accepted) proposes moving that function to the sdk; the drop calls it wherever it then is.

**Taking the drop** (`crates/app/src/window.rs`). The pinned GPUI turns a drag from another app into a drag of `ExternalPaths`, and a release into a mouse-up (`gpui_macos/src/window.rs`, `gpui/src/window.rs`, at the revision in `Cargo.toml`), so `on_drag_move` and `on_drop` for that type serve. The window keeps which pane is marked, sets it from the pointer's position with `mouse::pane_at_point`, and clears it when the drag leaves or ends. `on_drop` sends to that pane only (R8). It must not go through `Phase::paste`, which puts text into an open palette or find field, or holds it for a pane not yet shown (R9). It does what a paste to a pane does besides: resets the scrollback view and notes that text was typed (`ended.rs`). It focuses the pane the way a click does (R10).

**What already holds.** A file drag reaches the window as mouse moves with the button down. `on_mouse_move` and `on_mouse_up` act only for a press the app took, so no mouse report goes out; R8 keeps it so, with a test.

**What is not taken.** The pinned GPUI accepts only `NSFilenamesPboardType`, so a drag that offers a promised file and no path (as some apps do) does nothing, and neither does dragged text. An image on the clipboard is not a drop (intent Q2).

**Tests.** GPUI tests can send the file drop events, so R1 to R10 are tested without Finder. The tests of R2 use names that contain a backslash, two in a row and one at the end, among them a drop of two files whose first name ends in one. That fish needs the backslash written so is reasoned from its quoting rules and has not been run. R12, and that a real drag from Finder arrives, need a Mac and a person or a capture on the real app.

**Order.** First the check on a real Mac (R12, intent Q4) and the design of the mark. Neither needs the other. No drop ships before `pane send --paste` does (see the constraint below).

**Documents.** No decision record needs changing, and neither does doc-2 or the API description. The design artifact changes (R7).

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| A drop never runs a command by itself, whatever the file is named. | R4 and R5: no byte sent can be a Return or end the paste early. R2 keeps a shell from reading anything in a name when the person presses Return |
| A drop sends input to no pane other than the one shown as receiving it. | R7, R8 and R9 |
| Pasting text, selecting text, and dragging a split handle keep working as they do now. | No change to their code paths; the drop has its own. Their existing tests stay as they are |
| What a drop does to a pane can also be done through the API (doc-1, principle 3: "every UI action has an API equivalent"). Sending text as a paste through the API is what `send-a-prompt-or-interrupt-to-a-pane`, proposed separately, adds. This constraint is met by that work, so it comes first or this intent's spec takes that part. | By that work, which comes first; this spec does not take the part. `pane send --paste` with the same text (its R7, R10 and R20, in pull request 421, not yet accepted) sends what a drop sends, and `pane focus` covers R10. A caller does its own quoting. Until it is built this constraint is not met, so no drop ships before it |

## Open questions from intent

### Q1: Which release is this in?
- answer: answered

M1: the intent's recommendation, taken on the owner's standing instruction. The owner has not confirmed it.

### Q2: Does a pasted image with no file behind it count?
- answer: answered

No: the intent's recommendation, not confirmed by the owner. This spec covers drops only.

### Q3: What does the drag highlight look like?
- answer: carried

To C2. The intent's recommendation is taken and not confirmed by the owner: it is added to the design before the app draws it (R7). What it looks like is not decided here.

### Q4: Can the program in the pane read what was dropped?
- answer: carried

To C3 and C4. Neither was checked: this spec was written without running the app. The check is the first step of the build (R12).

## Areas of concern

### C1: A file's name can carry keys
- owner: Bruk

A name may hold a newline or an escape. Sent to a program without bracketed paste, a newline is a Return, and an escape can end a paste or act as a key, so quoting alone does not keep the intent's first constraint. R5 refuses the whole drag. The cost is that such a file cannot be dropped, and that the person is told nothing beyond no pane being marked, though macOS may still show its copy pointer. The alternative is to write such a name as `$'...'`, which only some shells read.

Two smaller limits stay. A program waiting for a single key, without bracketed paste, sees the path's first character, `/` or `'`, as it would from Cmd-V. A name that is not valid UTF-8, on a disk that allows one, is altered by GPUI before steg sees it, and R6 then refuses it.

### C2: The design has no drop mark
- owner: Bruk

R7 and the intent's second constraint need a pane shown as receiving, and the design draws none. Nothing can be built that takes a drop until it does. The proposal is in Design: the pane under the drag is drawn as the active pane is. Over the pane that is already active that shows no change, which the design may want to answer.

### C3: A screenshot's file may be temporary and go away
- owner: Bruk

A thumbnail dragged before macOS has saved the screenshot may hand over a file in a temporary folder that macOS removes later, or no path at all. Then the program holds a dead path, and the only copy of the screenshot may be lost. Not checked. Meanwhile R11 stands: steg keeps no copy and deletes nothing, and R6 sends nothing for a path with no file. If the check finds the file goes away, or no path arrives, the spec is changed before any copy is made, since a copy puts screen contents on disk and somebody has to say where and for how long.

### C4: macOS may let the app have the file but not the program
- owner: Bruk

The program in the pane is run by the server, not the app, and Rex documents that macOS may then deny it a file the person dropped (the intent; not checked here). Meanwhile steg changes no permission and copies nothing: the path is sent, and the program gets whatever macOS allows it. If the check shows a dropped screenshot cannot be read, R12 cannot be met by a path alone, and the owner decides between a permission and a copy.

### C5: A path on this Mac is wrong for a program on another
- owner: Bruk

No remote pane exists today. `work-in-sessions-on-another-mac` recommends refusing a drop on a remote pane and saying why, until files can be sent across. Its spec has to require that; R1 must not reach a remote pane meanwhile.
