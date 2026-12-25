---
kind: task
step: 3
delivers: [R3, R4, R5, R6, R7]
depends: [01-one-key-encoder-in-the-sdk]
size: 3
---
# Task: The sdk encoder gives the level 1 bytes

## What to build

Read `intent/press-shift-return-and-other-exact-keys/spec.md` and `plan.md` first. "The protocol" is the kitty keyboard protocol as <https://sw.kovidgoyal.net/kitty/keyboard-protocol/> gives it, "level 1" is its flag 1, and `CSI` is `ESC [`.

The encoder part of plan step 3 (R3 to R7). It builds on the sdk function of `01-one-key-encoder-in-the-sdk`. Nothing passes it "in force" yet, so there is nothing to try by hand.

In `crates/sdk/src/keys.rs`, the encoder takes one more argument, whether the protocol is in force, and gains the level 1 half, written from the publication alone:

- `CSI code ; n u` for Enter (13), Tab (9) and Backspace (127) with a modifier, and for a text key with Ctrl or Alt (the unshifted code, Ctrl-digit and Ctrl-Space included). `n` is 1, plus 1 for Shift, 2 for Alt, 4 for Ctrl.
- `CSI 27 u` or `CSI 27 ; n u` for Escape.
- The publication's modified forms for Insert and F1 to F12 (F3 as it gives it) beside the arrows, Home, End, the page keys and Delete.
- Every unmodified key but Escape keeps its bytes. Text with no modifier or Shift alone is text.

Where GPUI gives a shifted punctuation character with Shift cleared, report what it gives (spec C5). The app passes "not in force" here. No code is read from or adapted from a GPL terminal; a kernel test checks the sdk's bytes against the vendored `ghostty_vt::key::Encoder`, and the publication decides a difference.

## Done when

- A table test in `crates/sdk/src/keys.rs` covers Enter, Tab and Backspace with each of the seven modifier sets and unmodified (R3).
- The table covers letters, digits, punctuation and Space, `ctrl+i` against Tab and `ctrl+shift+c` against `ctrl+c` (R4), and Escape bare and modified (R5).
- It covers every arrow, Home, End, the page keys, Insert, Delete and F1 to F12, bare (application cursor form included) and modified (R6).
- A kernel test compares those bytes with `ghostty_vt::key::Encoder` under flag 1, and each difference that remains is explained from the publication.
- The app's existing table tests pass unchanged.
- `just check` passes.
