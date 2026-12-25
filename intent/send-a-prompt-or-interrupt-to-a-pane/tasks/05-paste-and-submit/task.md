---
kind: task
step: 4
delivers: [R7, R8, R9, R10, R11, R12, R13, R14, R15, R16]
depends: [03-a-send-not-taken-fails, 04-one-paste-function-in-the-sdk]
size: 5
---
# Task: pane send --paste and --submit

## What to build

The rest of step 4 of `intent/send-a-prompt-or-interrupt-to-a-pane/plan.md`: `pane send --paste` and `--submit` (R7 to R16 in `intent/send-a-prompt-or-interrupt-to-a-pane/spec.md`). After it a person can paste a prompt and submit it in one command. It is a 5: it spans the sdk, the server and the CLI's tests, the pane's thread now decides what is sent, and whether programs take the Return as a submit has not been run (C5). It is not split further, as the two switches share the refusal and the one buffer.

It builds on `PaneCommand::Send` (task 03) and `crates/sdk/src/paste.rs` (task 04).

- `crates/sdk/src/description/methods/pane.rs`: two switches on `pane.send`, `paste` and `submit`, each with an off summary. Absent `paste` with `submit` true means paste. The `details` says how R11 refuses.
- `methods/errors.rs` and `shapes.rs`: a new code, `PasteNotAccepted`, exit status 1.
- `crates/server/src/dispatch/pane.rs`: refuse `paste` or `submit` true with `key` as `BadRequest` (R15). `--text` with `--key` stays refused.
- `crates/server/src/runtime/input.rs` and `pane.rs`: `send_bytes` no longer builds finished bytes for text. In `PaneCommand::Send`, text carries the two switches. The pane's thread reads `Terminal::bracketed_paste` at that moment; it refuses when the text holds a CR or LF, a paste is asked for and the mode is off (checked on the text as given, before anything is queued), or builds one buffer and writes it as one piece: the paste (none for empty text), then one CR after the end marker for `submit`. With `paste: false` and `submit`, the text unchanged and one CR. With neither, the text unchanged.
- Standard input needs no change in `crates/steg/src/cli/pane_send.rs`: it is read when neither `--text` nor `--key` is given.

Before the pull request is ready, send `--submit` with a prompt of several lines to Claude Code and to zsh in a steg pane and record the result (C5). If the Return is not taken as a submit, stop: the spec changes first. Add no delay and no second write.

## Done when

- `crates/server/tests/pane_send.rs` shows: a program with mode 2004 on receives the text between the markers, the same program after turning it off does not, and empty text gives no markers (R7).
- `--paste` of one line to a program without the mode arrives bare (R10).
- CR, LF and a final newline are each refused for `paste` and for `submit`, nothing arrives, the message says the program has not asked for bracketed paste and each line could run by itself, and the CLI exits 1; plain `text` with a newline arrives (R11).
- `submit` sends the paste then one CR, and empty text gives only CR (R12).
- Two connections submit at once and each text is followed by its own CR (R13).
- `submit` with `paste: false` of several lines, mode on and off, arrives as given then CR (R14).
- Each switch with `key`, and `text` with `key`, is `BadRequest`, and the CLI exits 2 (R15).
- Text with CR, LF and an end marker, sent with neither switch to a program with mode 2004 on, arrives unaltered, and the existing tests pass unchanged (R16).
- `crates/steg/tests/cli_drift.rs` passes.
- The pull request records the run with Claude Code and with zsh, and the Return was taken as a submit in both.
- `just check` passes.
