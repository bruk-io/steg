---
kind: task
step: 4
delivers: [R10, R11, R12, R13]
depends: [03-cmd-left-and-right]
size: 3
---
# Task: Cmd-Backspace deletes to the start of the line

## What to build

Step 4 of `intent/type-as-in-any-mac-terminal/plan.md` (spec R10 to R13). It needs task 03, which gives `key_to_bytes` the alternate-screen argument and adds `crates/server/tests/line_keys.rs`. This builds the safer behaviour the spec requires until the owner decides C1.

- `crates/app/src/keys.rs`: Cmd alone with `backspace` sends `0x18 0x7f` on the main screen and nothing on the alternate screen. Ctrl-U is never sent for it. On the alternate screen `type_key` (in `crates/app/src/window.rs`) returns `false`, as every Cmd key does today; a key held for a pane not yet ready and replayed onto the alternate screen sends no bytes. Correct the comment in `type_key` that says the modes never change whether a key means any bytes, the module doc and the rule that says Cmd is never sent.
- `crates/server/src/zsh/zshenv`: inside the `interactive` block, add a function to `precmd_functions` after `_steg_precmd`. It runs once, before the first prompt and so after the person's files: for each of the `emacs` and `viins` keymaps, where `^X^?` is `undefined-key`, bind `backward-kill-line`; then remove itself from `precmd_functions`. It runs under `emulate -L zsh`. Add only this function and leave the rest of the file alone.
- Extend `crates/server/tests/line_keys.rs` for zsh in emacs and in `bindkey -v`, and for bash, with the cursor mid-line.
- Extend `crates/server/tests/zsh.rs` for a `.zshrc` that binds Ctrl-X Delete itself, and compare `bindkey -L` of each keymap with steg's part and with it blocked (the `blocked` helper there).

## Done when

- Tests in `keys.rs` show Cmd-Backspace sends `0x18 0x7f` on the main screen and nothing on the alternate screen (R11), and nothing new with Shift, Ctrl or Option also held (R13).
- A window test shows it does not reach a pane while the palette or the find field is open, and one that a held Cmd-Backspace replayed onto the alternate screen sends nothing.
- `line_keys.rs` shows, with a real `/bin/zsh` in emacs and in vi insert bindings and with a real `/bin/bash`, that the text before the cursor is deleted and the text after it stays (R10).
- `zsh.rs` shows a person's own Ctrl-X Delete binding is kept and every other binding is the same with and without steg's part (R12).
- The pull request says which programs Cmd-Backspace was tried in (Claude Code among them) and what it did, for C1, or that nobody has tried it yet.
- `just check` passes.
