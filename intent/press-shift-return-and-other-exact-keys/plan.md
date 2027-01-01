---
kind: plan
---
# Plan: Shift-Return and other key combinations reach programs exactly

## Files that change

- crates/sdk/src/keys.rs
- crates/sdk/src/lib.rs
- crates/sdk/src/screen.rs
- crates/sdk/src/setting.rs
- crates/sdk/src/description/shapes.rs
- crates/sdk/src/description/request.rs
- crates/sdk/src/description/methods/pane.rs
- crates/sdk/src/description/methods/errors.rs
- crates/sdk/src/description/methods/tests.rs
- crates/kernel/src/terminal.rs
- crates/kernel/src/cursor_blink_request.rs
- crates/kernel/src/setting.rs
- crates/kernel/src/lib.rs
- crates/kernel/src/keyboard.rs (new)
- crates/kernel/tests/key_encoding.rs (new)
- crates/server/src/pane.rs
- crates/server/src/signal.rs
- crates/server/src/fit.rs
- crates/server/src/runtime/input.rs
- crates/server/src/dispatch/pane.rs
- crates/server/tests/pane_send.rs
- crates/server/tests/dispatch/cross_cutting.rs
- crates/server/tests/exact_keys.rs (new)
- crates/server/tests/support/zsh.rs
- crates/app/src/keys.rs
- crates/app/src/window.rs
- crates/app/src/model.rs
- crates/app/src/client.rs
- crates/app/src/startup.rs
- crates/steg/src/cli/values.rs
- crates/steg/src/cli/tree.rs
- crates/steg/src/cli/params.rs
- docs/spec/doc-2 - Spec-CLI.md
- docs/spec/doc-14 - Spec-wire-protocol.md

## Order of work

"The protocol" and "level 1" are as the spec defines them. Before step 1, nothing else has to
land. Step 5 needs other work first, named there. `type-as-in-any-mac-terminal` also rewrites
`crates/app/src/keys.rs`: the two are not built at the same time, and whichever is second
keeps the other's outcomes (its `option-key` setting stays its own; this work only takes
"Alt is held" from the app).

### Step 1: One key encoder, in the sdk
- delivers: R8

A move with no change in bytes. `crates/sdk/src/keys.rs` gains a pure function that takes a
key name or character, the Ctrl, Alt and Shift flags, whether application cursor keys are on
and (from step 3) whether the protocol is in force, and returns the bytes or nothing. Move
into it `control_byte`, `alt_word_motion_bytes`, `modified_named_key_bytes` and
`bare_cursor_key_bytes` from `crates/app/src/keys.rs`; export it from `crates/sdk/src/lib.rs`.
`key_to_bytes` keeps what only the app knows (Cmd and fn, what a keystroke's text is, which of
Option's characters count) and calls the encoder. `named_key_bytes` and `key_names` stay as
they are for `pane send`. Keep the app's table tests where they are, unchanged: they are the
proof that no byte moved. To try: nothing looks different.

### Step 2: The kernel knows what each program asked for, and which program it was
- delivers: R2, R9

The engine reports no event for `CSI > flags u`, `CSI < n u` or `CSI = flags ; mode u`, and
adding one means patching Ghostty's C interface. The kernel recognises them itself instead,
in the one parser that already follows the engine's grammar:

- `crates/kernel/src/cursor_blink_request.rs`: keep the parameters of a CSI whose marker is
  `>`, `<` or `=` and whose final is `u`, and report each such request, and RIS, with the
  offset where it ends. Its current facts and tests do not change.
- `crates/kernel/src/keyboard.rs` (new, listed in `lib.rs`): two stacks, one per screen, of at
  most eight `(flags, group)` entries. Push, pop and set behave as `FlagStack` in
  `third_party/ghostty/src/terminal/kitty/key.zig` and the publication do (push on a full
  stack drops the oldest, popping everything leaves 0, set changes the top and makes one if
  there is none). RIS empties both. "In force" is: the top entry of the active screen has
  flag 1 and its group is the one in front.
- The kernel's stacks, not the engine's flags, are the authority. The spec speaks of noting a
  group beside the engine's entries; owning both halves in one place gives the same behaviour
  and lets an entry be removed from under the top, which the engine cannot do.
- `crates/kernel/src/terminal.rs`: `write` also splits a piece where a request ends, so that
  the request is applied to the screen that is up at that byte and in order with `OSC 133;D`.
  New plain-value methods take the group in front, the pane's own group and the groups that
  are gone, and list the noted groups. Gone groups lose their entries. A command-ended mark,
  with or without a code, drops the entries noted against the pane's own group and no other.
  `start_again` empties both stacks. `write` takes a group source, a closure that answers the
  group in front and the pane's own, and asks it at the moment it applies a push or a set, so
  the first request is already noted against a known group (as `Front::output` takes a
  closure for what it may not need). Only in a terminal built with no group source do groups
  never given compare as equal, so a terminal in a test needs none. The source is taken by a
  second method, `write_from`, and `write` is `write_from` with none, so that no existing
  caller or test of `write` changes.
- `crates/server/src/signal.rs`: whether a group still has a process (`killpg` with no
  signal; only "no such process" means gone, a stopped group counts as there).
- `crates/server/src/pane.rs`: in the `PtyBytes` arm, pass `terminal.write` that source over
  `gate.groups()`, and before it hand over the gone groups. Do the same after `look_in_front`, and arm a tick when
  whether it is in force changed, so a program brought back by `fg` is not missed. When
  nothing has been asked and the piece holds no request, do no extra system call.

Nothing reads the answer yet, so there is nothing to try by hand.

### Step 3: A person's keys are sent as the program asked
- delivers: R3, R4, R5, R6, R7

- `crates/sdk/src/keys.rs`: the level 1 half of the encoder, written from the publication
  alone. `CSI code ; n u` for Enter, Tab and Backspace with a modifier, and for a text key
  with Ctrl or Alt (the unshifted code, Ctrl-digit and Ctrl-Space included); `CSI 27 u` or
  `CSI 27 ; n u` for Escape; the publication's modified forms for Insert and F1 to F12 (F3 as
  it gives it) beside the arrows and the rest. Every unmodified key but Escape keeps its
  bytes. Text with no modifier or Shift alone is text. Where GPUI gives a shifted punctuation
  character with Shift cleared, report what it gives (C5).
- `crates/sdk/src/screen.rs`: `Screen` and `ScreenUpdate::Delta` gain the boolean
  `disambiguate_keys`, false when absent. The protocol version does not change (C4).
- `crates/kernel/src/terminal.rs`: fill it in `screen` and `changes_since`, and add it to
  `ReportedFacts` so a change in it alone makes an update.
- `crates/server/src/fit.rs` carries it; `crates/app/src/model.rs` holds it, as
  `application_cursor_keys`. Fix the other places that build a `Screen` (`client.rs`,
  `startup.rs`, `window.rs`, `description/methods/tests.rs`). `docs/spec/doc-14` gains the
  field.
- `crates/app/src/keys.rs` and `window.rs`: `key_bytes_for_model` passes the flag. In
  `type_key`, a key held while the pane is not ready counts as meaning bytes if it means them
  with the protocol in force or not (Ctrl-1 does only with it). A key that was held is encoded
  by the pane's state when it is sent.
- `crates/kernel/src/terminal.rs`: while a program holds a frame back (mode 2026), a change in
  whether the protocol is in force is still sent, as the held frame again. Without it the app
  encodes by what was in force before the hold for up to a second, and a program stopped or
  killed in the middle of a frame leaves the shell getting `CSI u` keys (R9).

To try, in the rebuilt app: run `sh -c "printf '\033[>1u'; exec cat -v"`; Shift-Return shows
`^[[13;2u` and Ctrl-I shows `^[[105;5u`. Ctrl-C now arrives as `^[[99;5u` too, so end `cat` with
`kill` from another pane. The prompt then takes Ctrl-C as before.

### Step 4: A program that asks is told, and `pane send` sends today's names the same way
- delivers: R1, R13

These ship together with or after step 3, never before: a program is not told until its keys
are sent that way.

- `crates/kernel/src/terminal.rs`: in `drain_events`, replace the engine's `CSI ? <flags> u`
  with `CSI ? 1 u` or `CSI ? 0 u` from the kernel's own test, and change
  `is_reply_to_pass_on`'s comment and the two rows of
  `a_question_about_what_steg_does_not_do_is_not_answered` that expect silence to rows that
  expect these answers.
- `cursor_blink_request.rs` and `keyboard.rs`: a piece also ends at `CSI ? u`, so that the
  answer is of the screen that is up where it was asked, not where the piece ends.
- `crates/server/src/pane.rs` also refreshes the groups before a `Send`, and
  `crates/sdk/src/keys.rs` gives no bytes for Alt with a named key that has none, where it
  sent `ESC` and the key's name as text.
- `crates/server/src/runtime/input.rs` and `pane.rs`: a `key` is handed to the pane's thread
  as a name, not as finished bytes; the thread refreshes the groups, then encodes it with the
  step 3 encoder. Of today's names only `escape` differs, which is why this can ship before
  step 5. If `send-a-prompt-or-interrupt-to-a-pane` has landed, its hand-off already does
  this and its `ctrl+` and `shift+tab` names go through the same encoder.

To try: in the rebuilt app run Claude Code directly in a pane and press Shift-Return (R13,
checked by the owner). In Neovim, map `<S-CR>` and `<C-I>` to different things.

### Step 5: `pane send --key` takes the modified keys
- delivers: R10, R11, R12, R14, R15

Waits on area of concern C1 (the wider names go into doc-2 first) and on these, in order:

1. `send-a-prompt-or-interrupt-to-a-pane` built at least as far as its R1, R3, R5, R20 and
   R21. It owns `--key`, the `+` spelling and the repeating flag. This step widens its key
   table and uses its hand-off to the pane's thread; it makes no second one. It has no plan
   yet.
2. A decision-1 pull request holding nothing else, adding the new value kind (modifiers
   joined by `+`, then a named key or one printable ASCII character). It can be the same
   request as the one that intent needs for a parameter that repeats.
3. A doc-2 pull request adding the wider names to sections 5 and 8 (C1).

Then:

- `crates/sdk/src/keys.rs`: one function that reads a name into key and modifiers, and one
  that says whether the program could receive it. `description/shapes.rs`, `request.rs`,
  `methods/pane.rs`: the new kind, whose refusal says what is accepted (status 2 through the
  CLI). Every name is checked before anything is sent.
  `crates/kernel/src/setting.rs`, `crates/sdk/src/setting.rs` and
  `crates/server/tests/dispatch/cross_cutting.rs` match on `ValueKind` and need the new arm;
  `crates/steg/src/cli/values.rs`, `tree.rs` and `params.rs` pass the value through.
- `crates/server/src/pane.rs`: encode each key as the pane has asked. When the protocol is
  not in force, refuse a key whose bytes equal those of the same key with any one of its
  modifiers left off, and send none of the call's keys. That is the safer behaviour of C2.
  A new error code, status 1, in `description/methods/errors.rs` and `shapes.rs`, says which
  key and why. Change `dispatch/pane.rs` only as far as the other intent has not already.
- A printable character that is not a letter, with Ctrl or Alt held beside Shift and the
  protocol in force, is sent as the named character's code with the modifiers (R4, R11):
  `ctrl+shift+1` is `CSI 49 ; 6 u`. With the protocol not in force R12's rule applies to it as
  to any key.
- **Open, for Bruk before step 5 is cut:** `shift+` alone with such a character
  (`shift+1`). What the keyboard would send depends on its layout, which the server does not
  know, and R10 and R11 accept the name and promise the keyboard's bytes. Proposed: amend R10
  and R11 to leave it out. Until then the plan has it refused with status 1 and nothing sent,
  with the protocol or not.

To try: `steg pane send <pane> --key shift+enter` at a shell is refused; at Claude Code it
starts a new line.

## Risks

- Step 2 is the riskiest. A wrong stack or a wrong group leaves a shell where Ctrl-C does not
  interrupt. It is tested against the engine's flags and with a real zsh before any key
  changes.
- The split in `write` sits beside the scrollback pruning count. A request forces a split, so
  the pruning tests must pass unchanged, and output full of requests costs more.
- One hole the spec's design leaves: in a shell without prompt marks, a program that asks and
  has already left the front when the server reads its output is noted against the shell's own
  group. `reset` clears it. It needs a program that exits at once without popping.
- C3: over `ssh` or a script without job control the protocol can stay on. Accepted as the
  spec proposes; nothing here tries to detect it.
- C4: an older app sends today's bytes after a program was told 1. Rebuild the app with the
  server from step 3 on.
- C5 and C6: not addressed, as the spec proposes. Vim and tmux gain nothing.
- R13 rests on what Claude Code does with the answer, which nobody has run. If Shift-Return
  still sends the prompt after step 4, capture what it asks before changing anything.
- A new value kind cannot be decoded by an older reader of the description.
- Step 5 may wait a long time on the other intent. Steps 1 to 4 deliver the intent's four
  outcomes without it.

## Proof

- R1: kernel tests in `terminal.rs`: `CSI ? u` answers 0 before any request, 1 after a push of
  1 or 31, 0 after a push of 2, and 0 when the group that asked is not in front.
- R2: kernel tests in `keyboard.rs` for push, pop, set and its three modes, a full stack and
  RIS, on each screen; a generated run of requests compared with the engine's
  `kitty_keyboard_flags` when no group changes; a request split across two writes.
- R3: a table test in `crates/sdk/src/keys.rs` of the three keys with each of the seven
  modifier sets, and unmodified.
- R4: the same table for letters, digits, punctuation and Space, `ctrl+i` against Tab and
  `ctrl+shift+c` against `ctrl+c`.
- R5: rows for Escape, bare and modified.
- R6: rows for every arrow, Home, End, the page keys, Insert, Delete and F1 to F12, bare
  (application cursor form included) and modified. A kernel test compares the sdk's bytes for
  R3 to R6 with `ghostty_vt::key::Encoder` under flag 1, and the publication decides a
  difference.
- R7: app table rows giving the same bytes with the flag on and off for plain, shifted,
  composed and Option-typed text.
- R8: the existing table tests in `crates/app/src/keys.rs` pass unchanged after step 1 and,
  with the flag off, after step 3.
- R9: `crates/server/tests/exact_keys.rs` with a real `/bin/zsh` (`support/zsh.rs`): a program
  pushes, is stopped with Ctrl-Z, the flag on the attached screen goes false, another command
  runs, `fg` brings it back and the flag is true without a second push; the same program
  killed leaves it false. The same with `/bin/sh` without marks. A kernel test for a gone
  group under the top of the stack. A kernel test that the first push into a new terminal
  with a group source is noted against the group in front, and that its entry goes when that
  group is gone.
- R10: `request.rs` tests for accepted and refused names; `crates/server/tests/pane_send.rs`
  for one bad name among good ones, nothing received, through the API; the CLI exits 2.
- R11: `pane_send.rs`: after the program in the pane pushes 1, the bytes it reads for
  `shift+enter`, `escape`, `ctrl+c`, `alt+left` and `ctrl+shift+1` are those of the sdk table.
- R12: `pane_send.rs`: without a push, `shift+enter`, `ctrl+tab` and `ctrl+shift+c` exit 1,
  also beside a good key, and the program reads nothing; `ctrl+shift+1` and `shift+1` likewise; `ctrl+c`, `shift+tab` and `ctrl+i`
  arrive.
- R13: the owner, in the rebuilt app, with Claude Code 2.1.269 or later outside tmux:
  Shift-Return starts a new line.
- R14: a table test for `ctrl+a` to `ctrl+z` (0x01 to 0x1a) and `pane_send.rs` for one of
  them.
- R15: `pane_send.rs`: `shift+tab` reads as `ESC [ Z`.
