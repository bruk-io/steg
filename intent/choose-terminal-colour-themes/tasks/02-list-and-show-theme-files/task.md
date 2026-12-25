---
kind: task
step: 2
delivers: [R2, R3, R4, R5]
depends: [01-list-and-show-built-in-themes]
size: 5
---
# Task: List and show a theme file from steg's themes folder

## What to build

Plan step 2: spec R2 to R5 (`intent/choose-terminal-colour-themes/spec.md`; read them and concern C1 before starting). It builds on the record, noun and methods of task 01. The plan reads a theme file as not being a settings file under decision-9 (spec C2); no decision record changes here.

- `crates/kernel/src/theme.rs` (new): a pure parser from bytes to nineteen colours or a reason, with no I/O. It reads `background`, `foreground`, `selection-background` and `palette = N=COLOR` for N 0 to 15, in Ghostty's `key = value` form, `#` starting a comment line. A colour is `#RRGGBB` or `RRGGBB`. The last of a repeated key wins. Any of the nineteen missing or in another form makes the file not usable. Every other line is ignored. A reason names the line number and key, or the missing key, and never quotes the file.
- `crates/server/src/paths.rs`: one function for steg's config folder: `$XDG_CONFIG_HOME/steg` from the login environment (`LoginShell::base_env`, `crates/server/src/runtime/login.rs`), else `<login home>/.config/steg`; an empty value counts as unset. If `keep-settings-in-a-python-config` already added it, call that one. Themes are in `themes/` under it.
- `crates/server/src/themes.rs` (new): list the folder and read one file. An entry is checked with `symlink_metadata` (regular file, at most 64 KiB), then opened with `O_NOFOLLOW` and `O_NONBLOCK` (`nix::fcntl::OFlag`), checked again on the open file, and read to at most 64 KiB and one byte. The folder itself may be a link. Nothing is created or written. A built-in name shadows a file of that name. Built in come first, then files by name. A missing folder is an empty list. A stray file such as `.DS_Store` is listed as not usable.
- `crates/server/src/runtime/mod.rs` answers `theme.list` and `theme.show` as it answers `pane.page`, with its own arm that reads the folder outside the state lock, so a slow folder does not stall typing. `api.call` reaches the same arm.
- Tests: parser tests in the kernel, `crates/server/tests/themes.rs` (new) with a temporary login home, and `crates/steg/tests/cli_themes.rs` (new).

## Done when

- A Ghostty theme put in `~/.config/steg/themes/` while the server runs is in `steg theme list`, and `steg theme show <name>` gives its nineteen colours, with and without `--json`.
- There is a kernel parser test for each rule of R3.
- Server tests cover no folder, a file named "steg dark", and `XDG_CONFIG_HOME` set in the login environment.
- Server tests show that a linked file, a named pipe, an over-size file, binary bytes and a file with `command` and `config-file` lines run and open nothing else, that each unusable one is listed with a reason holding none of the file's text, and that the other themes still work.
- A test shows the folder's names and contents unchanged after every theme method.
- The folder is read outside the state lock and the open does not block.
- `just check` passes.
