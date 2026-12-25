---
kind: task
step: 3
delivers: [R8, R9]
size: 3
---
# Task: Cmd-Left and Cmd-Right move to the ends of the line

## What to build

Step 3 of `intent/type-as-in-any-mac-terminal/plan.md` (spec R8, R9, R13). Today `key_to_bytes` in `crates/app/src/keys.rs` drops every Cmd key at rule 1, so Cmd-Left and Cmd-Right do nothing. It does not need tasks 01 or 02.

- Before rule 1, handle Cmd with no Shift, Ctrl or Option (and no `function`) on `left` and `right`. `key_to_bytes` also takes whether the pane is on the alternate screen: on the main screen send `0x01` (Left) and `0x05` (Right); on the alternate screen send what bare `home` and `end` send, honouring application cursor keys.
- In `crates/app/src/window.rs`, `key_bytes_for_model` passes `model.alternate_screen()`; where there is no model yet, `type_key` passes `false`.
- Cmd with any further modifier still sends nothing. `action_for` still runs before `key_to_bytes`, so bound Cmd keys are unaffected.
- Update the module doc and the rule that says Cmd is never sent. If `press-shift-return-and-other-exact-keys` has already changed `key_to_bytes`, keep its outcomes.
- New `crates/server/tests/line_keys.rs`, using `crates/server/tests/support/zsh.rs`: in a real server with a throwaway home, type a line, send Left a few times, send `0x01` or `0x05`, type a mark, run the line and read what it wrote. Run it in the zsh steg starts, with an empty `.zshrc`, and in `/bin/bash` started from that shell with the same throwaway home.

zsh's vi bindings are not covered: there Ctrl-A and Ctrl-E insert a control character, which the spec leaves as is (C2).

## Done when

- Tests in `keys.rs` cover Cmd-Left and Cmd-Right on both screens with application cursor keys on and off.
- Tests in `keys.rs` show Cmd-Left and Cmd-Right with Shift, Ctrl or Option also held send nothing, and the existing bound-key tests pass with their expectations unchanged.
- A window test shows neither key reaches a pane while the palette or the find field is open.
- `crates/server/tests/line_keys.rs` passes with a real `/bin/zsh` and a real `/bin/bash`, moving from the middle of a line to each end.
- The pull request says that a person has pressed Cmd-Left and Cmd-Right at a prompt in the built app, or that nobody has yet.
- `just check` passes.
