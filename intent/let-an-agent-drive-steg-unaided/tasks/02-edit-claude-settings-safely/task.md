---
kind: task
step: 2
delivers: [R17, R18, R20]
size: 5
---
# Task: steg edits Claude Code's settings.json without disturbing what is there

## What to build

Plan step 2. New `crates/server/src/claude/` with `mod.rs`, `settings.rs` and `hook.rs`, a public module of `steg-server` (`crates/server/src/lib.rs`) that no method calls yet. New tests in `crates/server/tests/claude_setup.rs` on real files in temporary folders. Never touch the real `~/.claude`. Spec R17, R18, R20 and concern C2. A 5 because a bug here loses a person's permissions or hooks, and it is built and reviewed alone. Not split: parsing, splicing, backup and rename are one write path, and a part of it is not safe on its own.

`mod.rs` picks the folder: the given `config_dir`, else `CLAUDE_CONFIG_DIR` in the server's captured login environment (`LoginShell`, `crates/server/src/runtime/login.rs`, what its panes get), else `.claude` under `LoginShell::home`. A relative `config_dir` is refused.

`hook.rs` owns the list of command lines steg has written, the current one and every earlier one (one today):

```sh
[ -z "$STEG_PANE" ] || printf '%s\n' "You are running in a steg pane: session $STEG_SESSION, tab $STEG_TAB, pane $STEG_PANE. Drive steg with the steg CLI."
```

It goes in as its own group under `hooks.SessionStart` in `settings.json`, with no matcher. Removing takes out hook objects whose `command` equals a known line exactly, then any group, array or object that the removal itself emptied. Installing twice changes nothing.

`settings.rs` edits bytes, not a re-serialised document. Parse with `serde_json`; refuse a file that cannot be read, is not strict JSON, repeats a key, or has `hooks` or `SessionStart` of another shape. Find the byte span to insert or remove with a small scanner, splice it, parse the result and require it to equal the old value with only steg's entry changed, else refuse. Resolve a link to its target (refuse a dangling one), write a temporary file beside the target with the old file's mode (0600 for a new file), read the target again and refuse if its bytes changed, then rename over it. Before the rename, save the old bytes as `settings.json.steg-backup` in the configuration folder, with the same mode, refusing if that name is a link or not a regular file. A missing folder is created 0700. A dry run does everything up to the first write and returns the folder, the file and the text to be added or removed.

## Done when

- In `claude_setup.rs`, removing after installing on a file with other hooks gives back the original bytes; an edited steg entry is left; removing when nothing is installed succeeds and changes nothing.
- Each unsafe shape (unreadable, not strict JSON, repeated key, wrong `hooks` or `SessionStart` shape, dangling link, bytes changed during the write, backup name a link or not a regular file) is refused with the file unchanged.
- A linked settings file stays a link, the mode is kept, the backup equals the old bytes, and a new folder is 0700 and a new file 0600.
- A second install leaves the bytes identical.
- A dry run of install and of removal returns the change and writes nothing.
- A test runs the installed line with `sh` and the three variables set and reads exactly the one sentence; with `STEG_PANE` empty and no `steg` on `PATH` it exits 0 with no output.
- No API method or CLI command calls the module yet.
- `just check` passes.
