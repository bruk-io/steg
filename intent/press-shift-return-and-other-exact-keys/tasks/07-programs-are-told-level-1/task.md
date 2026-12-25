---
kind: task
step: 4
delivers: [R1, R13]
depends: [06-keys-sent-as-the-program-asked]
size: 3
---
# Task: A program that asks is told level 1, and pane send keys are encoded to match

## What to build

Read `intent/press-shift-return-and-other-exact-keys/spec.md` and `plan.md` first. "The protocol" is the kitty keyboard protocol as <https://sw.kovidgoyal.net/kitty/keyboard-protocol/> gives it, "level 1" is its flag 1, and `CSI` is `ESC [`.

Plan step 4 (R1, R13). It ships after `06-keys-sent-as-the-program-asked`, never before: a program is not told until its keys are sent that way.

- `crates/kernel/src/terminal.rs`: in `drain_events`, replace the engine's `CSI ? <flags> u` with `CSI ? 1 u` or `CSI ? 0 u` from the kernel's own test of "in force". Change the comment on `is_reply_to_pass_on`, and change the two kitty rows of `a_question_about_what_steg_does_not_do_is_not_answered`, which expect silence, to tests that expect these answers.
- `crates/server/src/runtime/input.rs` and `pane.rs`: a `key` is handed to the pane's thread as a name, not as finished bytes; the thread refreshes the groups, then encodes it with the sdk encoder. Of today's names only `escape` differs.
- If `intent/send-a-prompt-or-interrupt-to-a-pane` step 3 has landed, its `PaneCommand::Send` already hands names to the thread and its `ctrl+` and `shift+tab` names go through the same encoder; only swap the encoder. The build order puts this task after that step. Make no second hand-off.

The wider `--key` names (plan step 5) are not part of this task.

To try: in the rebuilt app run Claude Code directly in a pane, not in tmux, and press Shift-Return. In Neovim, map `<S-CR>` and `<C-I>` to different things. If Shift-Return still sends the prompt, capture what Claude Code asks before changing anything.

## Done when

- Kernel tests show `CSI ? u` answers 0 before any request, 1 after a push of 1 or 31, 0 after a push of 2, and 0 when the group that asked is not in front (R1).
- A server test shows `pane send --key escape` sends `CSI 27 u` to a program that pushed 1 and ESC to one that did not.
- The owner has checked that in the rebuilt app, with Claude Code 2.1.269 or later outside tmux, Shift-Return starts a new line (R13).
- `just check` passes.
