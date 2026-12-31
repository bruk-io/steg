---
kind: plan
---
# Plan: A person or agent can interrupt a program, or paste a prompt and submit it, with one command

## Files that change

- docs/spec/doc-2 - Spec-CLI.md
- crates/sdk/src/keys.rs
- crates/sdk/src/paste.rs (new)
- crates/sdk/src/lib.rs
- crates/sdk/src/description/shapes.rs
- crates/sdk/src/description/request.rs
- crates/sdk/src/description/methods/pane.rs
- crates/sdk/src/description/methods/shared.rs
- crates/sdk/src/description/methods/errors.rs
- crates/sdk/src/description/methods/tests.rs
- crates/sdk/src/wire/connection.rs
- crates/server/src/dispatch/pane.rs
- crates/server/src/runtime/input.rs
- crates/server/src/pane.rs
- crates/server/src/program_input.rs
- crates/server/tests/pane_send.rs
- crates/steg/src/cli/tree.rs
- crates/steg/src/cli/params.rs
- crates/steg/tests/cli_send_and_watch.rs
- crates/steg/tests/cli_drift.rs
- crates/app/src/window.rs
- crates/app/src/ime.rs

## Order of work

Before the build. The spec, "What must land first":

- Nothing from another intent. The code below is all on `main`.
- Step 1 merges before any other step (R21).
- A pull request that holds only a change to `docs/decisions/decision-1 - The-one-description-stegs-API-is-defined-in.md` merges before step 5: the parameter table gains `repeats` (false when absent; the parameter may then be one value or a list of them, and its CLI flag may be given more than once). Steps 2 to 4 do not wait for it. This plan does not write it.

This intent owns, for its neighbours: `pane send --key` and the `+` spelling (`press-shift-return-and-other-exact-keys` widens the names later and replaces R1, R3 and R4), the paste function in `crates/sdk/src/paste.rs` (`drop-a-file-onto-a-pane` keeps calling `send_pasted_text_for_model` in the app, which calls it), and `pane send --paste` and `--submit` (`drop-a-file-onto-a-pane` waits on step 4 for `--paste`; `let-an-agent-drive-steg-unaided` uses `--submit`).

### Step 1: doc-2 describes the new `pane send`
- delivers: R21

In `docs/spec/doc-2 - Spec-CLI.md`: in section 5's flag table, list the new `--key` names on its row and add rows for `--paste`, `--submit` and `--no-paste`; in section 8, update the `pane send` row of the table and rewrite the `pane send` paragraph of section 9 to name `ctrl+a` to `ctrl+z` and `shift+tab`, the refusals of R11, R15 and R17, the failure of R18, that ok means queued (R19), and that one call sends one or more keys. Delete "In M1 a call sends one key". Add no requirement number.

### Step 2: `--key ctrl+c` interrupts, `--key shift+tab` goes back
- delivers: R1, R2, R3, R4

In `crates/sdk/src/keys.rs`, add `ctrl+a` to `ctrl+z` (0x01 to 0x1a) and `shift+tab` (ESC `[` `Z`) to `named_key_bytes` and `key_names`, and correct the module's comment, which says the grammar has no modifier syntax. `pane.send`'s choice is built from `key_names`, so clap, `--help` and the server's refusal follow; `ctrl-c` and `alt+x` stay unknown. `crates/app/src/keys.rs` (`control_byte`) is not changed: confirm that no keystroke GPUI names reaches the new table entries. Extend the table of documented bytes in `crates/server/tests/pane_send.rs`, which fails for a name it has no bytes for.

A person can now run `steg pane send <pane> --key ctrl+c` against a `sleep`.

### Step 3: A send that was not taken, or may not have been, fails
- delivers: R17, R18, R19

- `crates/server/src/program_input.rs`: `ProgramInput::write` returns whether the piece was taken, telling "too much unread" from "the writer thread has gone". An empty piece counts as taken. The attached-input path ignores the answer, as now.
- `crates/server/src/pane.rs`: a new `PaneCommand::Send` carrying what to send and a reply channel, and a sender for it beside `CaptureSender`. What to send is either text or a list of key names (one name until step 5), never finished key bytes: the pane's thread turns names into bytes with `named_key_bytes`, or `bare_cursor_key_bytes` for a cursor key, as the program's cursor-key mode asks, and writes them as one piece, so that an encoder which depends on what the program asked for can replace that call. The pane's thread answers not running (no current run, or the writer gone), not taken (limit reached) or taken. `PaneCommand::Input` stays for attached clients.
- `crates/server/src/runtime/input.rs`: `send_and_dispatch` queues the command while it holds the state lock, so requests keep their order, releases the lock, then waits with a limit equal to `CAPTURE_TIMEOUT`, as `capture_and_dispatch` does. Not running is `ProgramNotRunning`. Not taken is a new code, `InputNotTaken`. A timeout or a dropped reply fails with a message that the input may still arrive (`TimedOut` for the first), not with `map_pane_error`'s `EngineFailed`.
- `crates/sdk/src/description/shapes.rs` and `methods/errors.rs`: `ErrorCode::InputNotTaken`, exit status 1; `methods/pane.rs` lists it and `TimedOut` for `pane.send`, and its `details` says that ok means the input is queued, not read, and that it waits behind unread input, Ctrl-C included (C3).

### Step 4: `--paste` and `--submit`
- delivers: R7, R8, R9, R10, R11, R12, R13, R14, R15, R16

- `crates/sdk/src/paste.rs` (new), exported from `lib.rs`: move `strip_bracketed_paste_end_marker`, `wrap_bracketed_paste` and `pasted_bytes` from `crates/app/src/window.rs` and `normalize_line_endings` from `crates/app/src/ime.rs`, with their pure tests. `window.rs` and `ime.rs` call them. The app sends the same bytes as before.
- `methods/pane.rs`: two switches on `pane.send`, `paste` and `submit`, each with an off summary. Absent `paste` with `submit` true means paste. The `details` says how R11 refuses. `errors.rs` and `shapes.rs`: a new code, `PasteNotAccepted`, exit status 1.
- `crates/server/src/dispatch/pane.rs`: refuse `paste` or `submit` true with `key` as `BadRequest` (R15).
- `runtime/input.rs` and `pane.rs`: `send_bytes` no longer builds finished bytes for text; for keys it has not since step 3. In `PaneCommand::Send`, text now carries the two switches. The pane's thread reads `Terminal::bracketed_paste` at that moment, refuses when the text holds a CR or LF, a paste is asked for and the mode is off (checked on the text as given, before anything is queued), or builds one buffer and writes it as one piece: the paste (none for empty text), then one CR after the end marker for `submit`. With `paste: false` and `submit`, the text unchanged and one CR. With neither, the text unchanged.
- Standard input needs no change in `crates/steg/src/cli/pane_send.rs`: it is read when neither `--text` nor `--key` is given.
- Before the pull request is ready, the builder sends `--submit` with a prompt of several lines to Claude Code and to zsh in a steg pane and records the result (C5). If the Return is not taken as a submit, stop: the spec changes first. Do not add a delay or a second write.

A person can now paste a prompt and submit it in one command.

### Step 5: Several keys in one call
- delivers: R5, R6, R20

Waits for the decision-1 pull request.

- `shapes.rs`: `Param` gains `repeats: bool` with `#[serde(default)]`, set only on `pane.send`'s `key` in `methods/pane.rs`; `methods/shared.rs` and the `Param` literals in tests (`shapes.rs`, `request.rs`, `wire/connection.rs`) gain the field. Its summary no longer says one key a call.
- `request.rs`: `validate` takes, for a repeating parameter, one value or a non-empty list, and checks each, so one unknown name refuses the whole call. The refusal lists the names.
- `crates/steg/src/cli/tree.rs`: a repeating flag appends. `params.rs`: one value is sent as a string, as now, and several as a list.
- `dispatch/pane.rs`: the `--text` with `--key` and R15 checks test that `key` is present, not that it is a string. `runtime/input.rs` hands every name to `PaneCommand::Send` in order, and the pane's thread joins their bytes into one piece.

## Risks

- Step 4 is the riskiest. The pane's thread now decides what is sent, and whether a program reads CR after the end marker as a submit has not been run (C5).
- Step 3 makes `pane.send` wait on the pane's thread, where it answered at once before. A pane busy for more than the limit now fails a send that may still arrive (R18). Waiting with the state lock held would stall every client: it must be released.
- A program that ends between the thread's check and the write can still be answered ok, if neither the pane's thread nor the writer has seen it end. R19's wording (queued, not read) is what is true then.
- A send that used to be dropped silently now fails, which a script will see (C2). Typing and pasting in the window are still dropped silently.
- A shell that reads nothing does not get Ctrl-C (C3). `pane close --force` remains.
- Text ending in a newline, as `echo` makes it, is refused with `--submit` or `--paste` for a program without bracketed paste (C1). This plan builds the refusal the spec requires.
- A program killed with bracketed paste on leaves the mode on, so R11 can let lines through to the next one (C4).
- `press-shift-return-and-other-exact-keys` needs its own, later change to decision-1 (a value kind) and moves the key encoding to the sdk; this plan owns `PaneCommand::Send`, which already takes key names to the pane's thread, so that work only swaps the encoder.

## Proof

- R1: `crates/sdk/src/keys.rs` tests each name's byte; `crates/server/tests/pane_send.rs` sees the bytes arrive at a program reading raw input.
- R2: `pane_send.rs`: a program in the ordinary terminal mode that traps INT prints a marker after `ctrl+c`; a person runs `pane send <pane> --key ctrl+c` against `sleep 100` and sees it stop.
- R3: the same two tests as R1, expecting ESC `[` `Z`.
- R4: `pane_send.rs`: `alt+x` and `ctrl-c` are `BadRequest`, the message lists the names and nothing arrives; after step 5 also a list with one bad name. `cli_send_and_watch.rs`: exit status 2.
- R5: `pane_send.rs`: a list of keys arrives in order; `cli_send_and_watch.rs`: two `--key` flags.
- R6: `pane_send.rs`: two connections send lists at once to a raw reader, and each list arrives unbroken; a unit test in `pane.rs` sees one write for a list.
- R7: `pane_send.rs`: a program that turns mode 2004 on and dumps bytes receives the text between the markers; the same program after turning it off does not; empty text gives none.
- R8: `paste.rs` unit tests, the nested-marker case included.
- R9: `paste.rs` unit tests: CR LF, LF, a trailing ending.
- R10: `pane_send.rs`: `--paste` of one line to a program without the mode arrives bare.
- R11: `pane_send.rs`: CR, LF and a final newline are each refused for `paste` and for `submit`, status 1 by the CLI, and nothing arrives; plain `text` with a newline arrives.
- R12: `pane_send.rs`: the bytes are the paste then one CR; empty text gives only CR.
- R13: `pane_send.rs`: two connections submit at once and each text is followed by its own CR; a person checks C5 (step 4).
- R14: `pane_send.rs`: `submit` with `paste: false` of several lines, mode on and off, arrives as given then CR.
- R15: `pane_send.rs`: `BadRequest` for each switch with `key`, and for `text` with `key`; exit status 2 in `cli_send_and_watch.rs`.
- R16: the existing tests of `pane_send.rs` and `cli_send_and_watch.rs` pass unchanged, and one sends text with CR, LF and an end marker to a program with mode 2004 on and sees it unaltered.
- R17: tests in `pane.rs` with a writer that never reads, filled past the limit, answer not taken; with no current run, `ProgramNotRunning`. `program_input.rs` unit tests of what `write` returns.
- R18: a test in `pane.rs` or `input.rs` with a held worker (`held_pane`) and a short limit sees the message.
- R19: `steg pane send --help` shows both sentences.
- R20: `pane_send.rs` calls `pane.send` over the socket for every case above; `cli_drift.rs` passes; one `api call pane.send` with a list and `submit` in `cli_send_and_watch.rs`.
- R21: a person reads the diff of doc-2 against R1 to R19.

Every step ends with `just check`.
