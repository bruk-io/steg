---
kind: task
step: 2
delivers: [R2, R9]
size: 5
---
# Task: The kernel recognises keyboard protocol requests and keeps a stack for each screen

## What to build

Read `intent/press-shift-return-and-other-exact-keys/spec.md` and `plan.md` first. "The protocol" is the kitty keyboard protocol as <https://sw.kovidgoyal.net/kitty/keyboard-protocol/> gives it, "level 1" is its flag 1, and `CSI` is `ESC [`.

The first part of plan step 2 (R2): the kernel learns what was asked. Which process group asked is the next task. Nothing reads the answer yet, so there is nothing to try by hand.

The engine reports no event for `CSI > flags u`, `CSI < n u` or `CSI = flags ; mode u`, so the kernel recognises them itself, in the one parser that already follows the engine's grammar:

- `crates/kernel/src/cursor_blink_request.rs`: keep the parameters of a CSI whose marker is `>`, `<` or `=` and whose final is `u`, and report each such request, and RIS, with the offset where it ends. Its current facts and tests do not change.
- `crates/kernel/src/keyboard.rs` (new, listed in `lib.rs`): two stacks, one per screen, of at most eight `(flags, group)` entries. Push, pop and set behave as `FlagStack` in `third_party/ghostty/src/terminal/kitty/key.zig` and the publication do: push on a full stack drops the oldest, popping everything leaves 0, set changes the top and makes one if there is none. RIS empties both. The group is an opaque value here. "In force" is: the top entry of the active screen has flag 1 and its group is the one in front. In a terminal with no group source, groups never given compare as equal.
- `crates/kernel/src/terminal.rs`: `write` also splits a piece where a request ends, so that the request is applied to the screen that is up at that byte and in order with `OSC 133;D`. `start_again` empties both stacks.

The kernel's stacks, not the engine's flags, are the authority.

This is a 5: it is the riskiest part of the plan, the stacks must agree with the engine, and the new split in `write` sits beside the scrollback pruning count. It is not split further because the stacks cannot be checked against the engine until requests reach them in order.

## Done when

- `keyboard.rs` tests cover push, pop, set in its three modes, a full stack and RIS, on each screen.
- A kernel test compares a generated run of requests with the engine's `kitty_keyboard_flags`, with no group change.
- A kernel test shows a request split across two writes is applied.
- The existing tests of `cursor_blink_request.rs` and of scrollback pruning pass unchanged.
- `CSI ? u` is still not answered.
- `just check` passes.
