---
kind: task
step: 1
delivers: [R8]
size: 2
---
# Task: Move the app's key encoding into the sdk with no change in bytes

## What to build

Read `intent/press-shift-return-and-other-exact-keys/spec.md` and `plan.md` first. "The protocol" is the kitty keyboard protocol as <https://sw.kovidgoyal.net/kitty/keyboard-protocol/> gives it, "level 1" is its flag 1, and `CSI` is `ESC [`.

Plan step 1. A move with no change in bytes.

In `crates/sdk/src/keys.rs` add a pure function that takes a key name or character, the Ctrl, Alt and Shift flags, and whether application cursor keys are on, and returns the bytes or nothing. Move into the sdk, from `crates/app/src/keys.rs`, `control_byte`, `alt_word_motion_bytes`, `modified_named_key_bytes` and `bare_cursor_key_bytes`, and export the new function from `crates/sdk/src/lib.rs`. A later task adds a further argument, whether the protocol is in force; do not add it now.

`key_to_bytes` in the app keeps what only the app knows (Cmd and fn, what a keystroke's text is, which of Option's characters count) and calls the encoder. `named_key_bytes` and `key_names` stay as they are for `pane send`. The sdk takes the modifiers as its own plain values, not GPUI's type.

`intent/type-as-in-any-mac-terminal` also rewrites `crates/app/src/keys.rs`. The two are not built at the same time. If it has landed, keep its outcomes, its `option-key` setting and Cmd keys included; this work only takes "Alt is held" from the app.

There is nothing new to try: nothing looks different.

## Done when

- The four functions are gone from `crates/app/src/keys.rs`, and `key_to_bytes` gets their bytes from the sdk encoder.
- The existing table tests in `crates/app/src/keys.rs` pass with no change to them.
- `named_key_bytes` and `key_names` give what they gave before.
- `just check` passes.
