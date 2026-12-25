---
kind: task
step: 2
delivers: [R1, R2, R3, R4]
depends: [01-doc-2-describes-the-new-pane-send]
size: 2
---
# Task: pane send --key takes ctrl+a to ctrl+z and shift+tab

## What to build

Step 2 of `intent/send-a-prompt-or-interrupt-to-a-pane/plan.md`. After it, `steg pane send <pane> --key ctrl+c` interrupts a `sleep`.

- `crates/sdk/src/keys.rs`: add `ctrl+a` to `ctrl+z` (bytes 0x01 to 0x1a) and `shift+tab` (ESC `[` `Z`) to `named_key_bytes` and `key_names`. Correct the module comment, which says the `--key` grammar has no modifier syntax. Names are lower case, joined by `+`.
- `pane.send`'s choice (`crates/sdk/src/description/methods/pane.rs`) is built from `key_names`, so clap, `--help` and the server's refusal follow. `ctrl-c` and `alt+x` stay unknown names.
- `crates/app/src/keys.rs` (`control_byte`) is not changed. Confirm that no keystroke GPUI names reaches the new table entries, and say so on the pull request.
- `crates/server/tests/pane_send.rs`: extend the table of documented bytes; `pane_send_delivers_each_named_key_with_its_documented_bytes` fails for a name it has no bytes for.

## Done when

- A unit test in `keys.rs` checks the byte of each new name (R1, R3).
- `pane_send.rs` sees the bytes of each new name arrive at a program reading raw input (R1, R3).
- A test in `pane_send.rs` shows that a program in the ordinary terminal mode that traps INT prints a marker after `ctrl+c` (R2).
- `alt+x` and `ctrl-c` are `BadRequest`, the message lists the accepted names and nothing arrives; the CLI exits 2, tested in `crates/steg/tests/cli_send_and_watch.rs` (R4).
- The pull request records a run of `steg pane send <pane> --key ctrl+c` against `sleep 100`, which stops.
- `just check` passes.
