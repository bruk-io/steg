---
kind: task
step: 3
delivers: [R3, R4, R5, R6, R7]
depends: [04-encoder-speaks-level-1, 05-screen-says-the-protocol-is-in-force]
size: 3
---
# Task: The app sends a person's keys as the program in the pane asked

## What to build

Read `intent/press-shift-return-and-other-exact-keys/spec.md` and `plan.md` first. "The protocol" is the kitty keyboard protocol as <https://sw.kovidgoyal.net/kitty/keyboard-protocol/> gives it, "level 1" is its flag 1, and `CSI` is `ESC [`.

The app part of plan step 3 (R3 to R7). It builds on the encoder of `04-encoder-speaks-level-1` and the model's `disambiguate_keys` of `05-screen-says-the-protocol-is-in-force`.

- `crates/app/src/keys.rs` and `window.rs`: `key_bytes_for_model` passes the flag to the encoder through `key_to_bytes`.
- In `type_key`, a key held while the pane is not ready counts as meaning bytes if it means them with the protocol in force or not (Ctrl-1 does only with it). A key that was held is encoded by the pane's state when it is sent.
- Option typing characters stays text; where Option acts as Alt it counts as Alt. If `type-as-in-any-mac-terminal` has landed, its `option-key` setting and its Cmd keys keep their bytes. That intent also rewrites `keys.rs`: do not build the two at the same time.

To try, in the rebuilt app (app and server both rebuilt): run `sh -c "printf '\033[>1u'; exec cat -v"`. Shift-Return shows `^[[13;2u` and Ctrl-I shows `^[[105;5u`. Ctrl-C now arrives as `^[[99;5u` too, so end `cat` with `kill` from another pane. The prompt then takes Ctrl-C as before.

## Done when

- App table rows give the same bytes with the flag on and off for plain, shifted, composed and Option-typed text (R7).
- With the flag off, the existing table tests in `crates/app/src/keys.rs` pass with their expectations unchanged.
- A test shows a key held for a pane that is not ready is encoded by the flag in force when it is sent, Ctrl-1 included.
- The to-try run above was done and the pull request says what arrived.
- `just check` passes.
