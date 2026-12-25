---
kind: spec
---
# Spec: A person or agent can interrupt a program, or paste a prompt and submit it, with one command

## Requirements

An agent drafted this spec. The owner has not confirmed any choice in it. Where the intent gave a recommendation it is taken, except where it touches security or losing data: those are carried to the areas of concern, and the safest behaviour is required meanwhile.

No requirement in force is ended. doc-2 R35 is built on and unchanged, `closing-an-idle-pane.R5` (`pane send` to an idle shell succeeds) and `a-terminal-to-use-every-day.R11` (the app's paste markers) still hold, and `writes-need-a-real-target.R1` still decides what a send with no target may reach. What changes is doc-2's own text about `pane send`, which is not a numbered requirement (R21 below).

### R1: `--key` accepts `ctrl+a` to `ctrl+z`

Each sends the one control byte a person's Ctrl and that letter sends: `ctrl+a` is 0x01, `ctrl+c` is 0x03, `ctrl+z` is 0x1a. Names are lower case, joined by `+`. `ctrl+i`, `ctrl+j` and `ctrl+m` send the same bytes as a keyboard sends for them today (tab, line feed, Return).

### R2: `steg pane send <pane> --key ctrl+c` interrupts the program in the pane

A program waiting at a terminal in its ordinary mode receives an interrupt, as when a person presses Ctrl-C in the window. R19 and C3 say what "ok" does not promise.

### R3: `--key shift+tab` sends what Shift-Tab sends in the window

The bytes are ESC `[` `Z`.

### R4: An unknown key name is refused with status 2 and the accepted names

This holds for any one name among several, and nothing at all is sent. Alt and every other modified key are unknown names here.

### R5: `--key` may be given more than once, and the keys arrive in the order given

### R6: No other sender's input arrives between the keys of one call

### R7: `pane send --paste` sends the text between paste markers when the program has asked for bracketed paste

The markers are ESC `[200~` before and ESC `[201~` after. What the program has asked for is read by the server at the moment the text is sent. Empty text sends no markers.

### R8: Text sent as a paste cannot end its own paste early

Every ESC `[201~` in the text is removed before the markers are added, repeating until none is left, as the app's paste does.

### R9: Text sent as a paste has its line endings sent as the app's paste sends them

CR LF and LF each become one CR. A line ending at the end of the text is kept, not trimmed.

### R10: A program that has not asked for bracketed paste is sent no paste markers

### R11: A paste of text holding a line ending is refused when the program has not asked for bracketed paste

It applies to `--paste` and to `--submit` (unless `--no-paste`). Nothing is sent, not the text and not the Return, the exit status is 1, and the message says that the program has not asked for bracketed paste and that each line could run by itself. A line ending is any CR or LF, a final one included. C1 carries this for the owner. Plain `--text` and standard input still send such text as given.

### R12: `pane send --submit` sends the text as a paste and then Return

The text is treated as `--paste` treats it (R7 to R11), and one CR follows, outside the markers. With empty text, only the CR is sent.

### R13: No other sender's input arrives between the text and the Return of one `--submit`

### R14: `--submit --no-paste` sends the text exactly as given, then Return

This is typing followed by Return, asked for by name. R11 does not apply to it.

### R15: `--paste` or `--submit` together with `--key` is bad usage, status 2

`--text` together with `--key` stays refused, as doc-2 has it.

### R16: Text sent with neither `--paste` nor `--submit` is sent exactly as given

### R17: A send whose input was not taken fails instead of answering ok

The server drops a piece whole once 64 MiB sent to a program is unread (pull request 371), and drops it when the program ends between the check and the write. Both answer ok today. Each must fail with status 1 and say which happened; the second is the API's `ProgramNotRunning`.

### R18: A send that fails without knowing whether the input was taken says so

The server may give up waiting for a pane that does not answer. The message then says the input may still arrive, so that a caller does not send it again blindly.

### R19: The help for `pane send` says that ok means the input is queued, not read

It says that input waits behind input the program has not yet read, Ctrl-C included.

### R20: A client that is not the CLI gets all of this from `pane.send`

`pane.send` takes `key` as one name or a list of names, and `paste` and `submit` as booleans. R1 to R18 hold for `api call pane.send`, where "bad usage" is the API's `BadRequest`.

### R21: doc-2 describes the new `pane send` before any of it is built

The flag table (section 5), the `pane send` row and its paragraph (section 8) list the new names, `--paste`, `--submit`, the refusals in R11, R15 and R17, and that one call sends one or more keys. The sentence "In M1 a call sends one key" goes. No requirement number is reused.

## Design

This changes nothing that is drawn. The design artifact was not read, because nothing here has a look or a layout.

**Key names** (`crates/sdk/src/keys.rs`). `named_key_bytes` and `key_names` gain `shift+tab` and `ctrl+a` to `ctrl+z`. This table is the one `pane.send`'s choice is built from, so the description, `--help` and the server's refusal follow from it. The `+` form follows Rex (`rex send-key ctrl+c`, as the intent quotes it; not checked here), and leaves `press-shift-return-and-other-exact-keys` to add `shift+enter` and the rest in the same form. The existing test that `ctrl-c` is unknown stays true. The app's own `control_byte` (`crates/app/src/keys.rs`) covers more than letters and is not changed.

**A flag that repeats.** The API description has no kind for one (`crates/sdk/src/description/shapes.rs`, `ValueKind`; the comment in `methods/pane.rs` says so). The proposal is a `repeats` field on a parameter, false by default, rather than a new kind, so that an older reader of the description is not handed a kind it cannot decode. `validate` (`description/request.rs`) then takes one value or a list and checks each; `crates/steg/src/cli/tree.rs` and `params.rs` let the flag repeat, and send one name as a string, as today, and several as a list. **decision-1 would need changing**: its parameter table and value kinds have nowhere to say that a parameter repeats. That is a pull request of its own, made before the build; this spec does not change it. decision-4 already expects the repeat ("that a parameter may repeat (`--key`)").

**Where the bytes are made.** Whether a program has asked for bracketed paste is held by the pane's terminal (`crates/kernel/src/terminal.rs`, `bracketed_paste`), which only the pane's own thread may read (`crates/server/src/pane.rs`). So `Runtime::send_and_dispatch` (`crates/server/src/runtime/input.rs`) hands the pane's thread the text and the two switches, not finished bytes. The thread reads the mode, refuses (R11) or builds one buffer, and gives it to `ProgramInput` (`crates/server/src/program_input.rs`) as one piece. One piece is written whole by one writer thread, which is what meets R6 and R13. Keys are joined into one piece the same way.

**Answering.** The thread answers back whether the piece was taken (`ProgramInput::write` says), and the server waits for it with the state lock released and a time limit, as `capture_and_dispatch` does (R17, R18). `dispatch::pane::send` (`crates/server/src/dispatch/pane.rs`) reads `key` as a string only and must read a list.

**One paste function.** The end-marker stripping, wrapping and line-ending rule move from `crates/app/src/window.rs` and `crates/app/src/ime.rs` to the sdk (a new module, no I/O), and the app and the server both call it. The app sends what it sends today, including multi-line text to a program without bracketed paste: R11 is for `pane send` only.

**Errors and versions.** `pane.send` gains two error codes, one for input not taken and one for the refusal in R11, each with exit status 1. An older client cannot read a code it does not know, and fails rather than succeeding. An older server refuses `paste`, `submit` and a list of keys as `BadRequest`, sending nothing. No change to the frames of doc-14.

**Standard input** (`crates/steg/src/cli/pane_send.rs`) is read as now: when neither `--text` nor `--key` is given, so `--submit` and `--paste` take their text from it too.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| `pane send --text`, `--key` with today's names, and standard input keep working as they do now, so existing scripts do not change. | R16, and no name is removed or re-mapped (R1, R3 only add). One change in outcome: input that was silently dropped now fails (R17) |
| Text sent without asking for a paste or a Return stays exactly as given, with nothing added. | R16 |
| An unknown key name stays bad usage, exit status 2. | R4 |
| Pasted text cannot end its own paste early and be read as typed keys, as the app's paste already ensures. | R8, by the one function the app uses |
| A program that has not asked for bracketed paste is sent no paste markers. | R10. C4 says what the server cannot know |
| Anything the CLI can do here, the API can do (doc-1: "the server is the product"). | R20 |
| doc-2 is changed before anything that departs from it is built. Requirement numbers are not reused. | R21; it is the first step of the plan. decision-1 changes first too (Design) |

## Open questions from intent

### Q1: Is this wanted, and is it M1?
- answer: answered

Yes, in M1: the intent's recommendation, taken on the owner's standing instruction. The owner has not confirmed it. Ctrl-C and submit are built ahead of several keys a call.

### Q2: What does doc-2 become?
- answer: answered

The intent's recommendation, not confirmed by the owner: doc-2 changes first (R21), with the modified key names, `--paste` and `--submit`, and `--key` more than once. `--text` with `--key` stays refused.

### Q3: Which modified keys are named?
- answer: answered

The intent's recommendation, not confirmed by the owner: Ctrl with a letter and Shift-Tab (R1, R3), written `ctrl+c` and `shift+tab`. No Alt.

### Q4: What happens to several lines when the program has not asked for bracketed paste?
- answer: carried

To C1. The intent recommends sending them without markers; that can run commands nobody meant to run, so it is carried and R11 refuses meanwhile.

### Q5: Are two known faults of `pane send` fixed here or before?
- answer: carried

Dropped input to C2, and Ctrl-C behind unread input to C3, because both lose what was sent. Meanwhile a dropped send fails (R17), which may be built first as its own fix, as the intent recommends, and the order of input is left alone.

## Areas of concern

### C1: Several lines sent to a program without bracketed paste run one by one
- owner: Bruk

The intent's Q4 recommends sending them as the app's paste does and saying so in the help. A caller who asked for a paste would then have a prompt run as shell commands, one per line. R11 refuses instead. It meets the intent's outcome, which speaks only of programs that accept bracketed paste, but it is not what the drafter of the intent recommended, and it also refuses text that merely ends in a newline, as `echo` makes it. To take the recommendation, drop R11 and say so in the help.

### C2: Input can be dropped
- owner: Bruk

R17 reports it for `pane send`. Typing and pasting in the window are dropped just as silently past the same limit, and this intent does not change that. Whether the window should say so, and whether 64 MiB is the right limit, are left to the owner.

### C3: Ctrl-C waits behind unread input
- owner: Bruk

The intent's first outcome is that the program is interrupted as if a person had pressed Ctrl-C. A program in raw mode that never reads does not get it, from the window or from `pane send` (pull request 371, "Known limit"). The two cannot both hold for such a program. Letting Ctrl-C overtake would reorder or discard what was sent before it, so the order is kept, R19 says so, and `pane close --force` remains the way out. The proposal is to leave it.

### C4: The server knows only what the terminal last heard
- owner: Bruk

A program that was killed with bracketed paste on leaves it on until something turns it off, so the next program may be sent markers it did not ask for, and R11 would let several lines through to it. A program that has only just started may not have asked yet, and is then refused. The app's paste has the same limit.

### C5: A program may not treat the Return as separate from the paste
- owner: Bruk

The bytes of `--submit` arrive together. Whether Claude Code and other full-screen programs take the CR after the end marker as a submit, not as part of the paste, has not been run. The build checks it with Claude Code and a shell; if it fails there, the spec is changed before a delay or a second write is added, since a second write would break R13.
