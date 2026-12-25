---
kind: task
step: 3
delivers: [R7, R8, R9, R10, R12, R14, R16]
depends: [04-read-the-file-at-server-start]
size: 5
---
# Task: Check and reload the file from the command line

## What to build

Part of plan Step 3: `steg config check` and `steg config reload`; `config show` is task 06. A person can reload with the app open and watch the window change. Read plan Step 3 and R7, R8, R9, R10, R12 and R14 in the spec first (`intent/keep-settings-in-a-python-config/`).

- `crates/sdk/src/description/methods/config.rs` (new) describes `config.check` and `config.reload`, taking no path; `nouns.rs` gets the noun's line. `shapes.rs` and `methods/errors.rs` gain `ErrorCode::BadConfig`, exit status 1, for a bad file; its message carries the path, line and traceback.
- The CLI follows from the description.
- `crates/server/src/runtime/config.rs`: one thread that owns loading and takes requests from a channel in the order asked, so two loads never overlap and the last asked is applied last. It runs no process under the state lock.
- `crates/server/src/connection.rs` hands the methods to it, as it does `pane.wait`, and it queues the reply on the connection's `Outbound`. They join `INTERCEPTED_BEFORE_DISPATCH` in `dispatch/mod.rs`.
- `check` loads and discards. `reload` loads, calls `Settings::load` under the lock and gives what changed to `settings_changed_locked`. A failure changes nothing and is kept, with whether an earlier config is in force. A missing file clears the file's values.
- The load at server start keeps its failure the same way, for `config show` (task 06).
- The window needs no change to follow a reload.
- `docs/spec/doc-2 - Spec-CLI.md`'s noun table and command section gain `config check` and `config reload`.

A 5 because it adds a thread, ordering between requests and a reply made apart from dispatch. It is not split further: `check` and `reload` share all of it.

## Standing limits

- Run project commands only through `just`. Do not launch the app in a window, inject input or touch the clipboard; the headless `just capture-scenario` is allowed.
- No test or capture writes the developer's own `config.py`. New tests use `ServerConfig` or `fixture_server` with a throwaway home, never the shipped `steg` binary, which reads the real one.

## Done when

- `crates/steg/tests/cli_config.rs`: `check` and `reload` exit 0 with no output for a good and an absent file, 1 with path and line for a raising one, and `setting show` is unchanged after each failure.
- `crates/server/tests/config.rs`: a watcher sees `setting.changed`, a running program keeps running, removing the file returns the default, and an override survives a reload.
- After `config check` and after `config reload`, for a good and for a bad file, the config folder lists what it did before and the file's bytes and modification time are unchanged.
- If `scrollback-lines` is on `main`, a test shows a reload that raises `scrollback_lines` reaching running panes, and one that lowers it applying to new panes only.
- If `program-clipboard` is on `main`, a test shows a reload to `program_clipboard="off"` dropping a waiting copy.
- One case each for unreadable, raises, `sys.exit`, no `config`, unknown field, refused value, one good field beside a bad one and over the limit, with and without an earlier load.
- Editing the file changes nothing until `reload`, and neither method takes a path (description test).
- While a slow file loads, `setting show` and pane output answer; two reloads answer in order and the second's values stand.
- With neither uv nor Python, `reload` names uv, `python3` and 3.14, and an earlier config stays.
- The pull request names, for the person to try, `config reload` with the window open and the appearance changing.
- doc-2 lists both commands, and `just check` passes.
