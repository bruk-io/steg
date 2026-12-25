---
kind: plan
---
# Plan: Claude Code in a pane knows where it is, and can run a command elsewhere and get its result

Read on `main` at `ee68ec83`. Nothing was run.

## Files that change

- docs/spec/doc-2 - Spec-CLI.md
- crates/sdk/src/description/methods/mod.rs
- crates/sdk/src/description/methods/nouns.rs
- crates/sdk/src/description/methods/pane.rs
- crates/sdk/src/description/methods/errors.rs
- crates/sdk/src/description/methods/tests.rs
- crates/sdk/src/description/methods/setup.rs (new)
- crates/sdk/src/description/shapes.rs
- crates/sdk/src/record.rs
- crates/sdk/src/lib.rs
- crates/kernel/src/command_log.rs (new)
- crates/kernel/src/cursor_blink_request.rs
- crates/kernel/src/terminal.rs
- crates/kernel/src/pane.rs
- crates/kernel/src/tree.rs
- crates/kernel/src/lib.rs
- crates/server/src/claude/mod.rs (new)
- crates/server/src/claude/settings.rs (new)
- crates/server/src/claude/hook.rs (new)
- crates/server/src/claude/skill.rs (new)
- crates/server/src/claude/SKILL.md (new)
- crates/server/src/lib.rs
- crates/server/src/zsh.rs
- crates/server/src/zsh/zshenv
- crates/server/src/random.rs
- crates/server/src/pane.rs
- crates/server/src/dispatch/mod.rs
- crates/server/src/dispatch/pane.rs
- crates/server/src/dispatch/outcome.rs
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/start.rs
- crates/server/src/runtime/events.rs
- crates/server/src/runtime/wait.rs
- crates/server/src/runtime/close.rs
- crates/server/src/runtime/testing.rs
- crates/server/src/connection.rs
- crates/server/tests/zsh.rs
- crates/server/tests/support/zsh.rs
- crates/server/tests/pane_wait.rs
- crates/server/tests/command_wait.rs (new)
- crates/server/tests/claude_setup.rs (new)
- crates/steg/src/cli/connect.rs
- crates/steg/src/cli/output.rs
- crates/steg/tests/cli_setup.rs (new)
- crates/steg/tests/cli_command_wait.rs (new)
- crates/steg/tests/cli_skill.rs (new)
- crates/app/src/palette.rs
- crates/app/src/closing.rs
- crates/app/src/tabs.rs
- crates/app/src/startup.rs
- crates/app/src/status_motion.rs
- crates/app/src/caption.rs
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/closing.rs

## Order of work

### Step 1: doc-2 describes the new commands
- delivers: R22

In `docs/spec/doc-2 - Spec-CLI.md`: the nouns `skill` and `hook` (section 3, no new verb); `--for command`, `--after`, `--dry-run` and `--config-dir` (section 5); `hook show|set|unset` and `skill show|set|unset` and the wider `pane wait` row (section 8); the answer's `command`, `output` and `complete`; the pane field `commands`; and in section 6 that a text field of several lines prints under its name, and that a plain `pane wait --for exit` prints only `EXIT_CODE`, as now. No requirement number is added or reused. No decision record changes.

### Step 2: steg can edit Claude Code's settings without disturbing them
- delivers: R17, R18, R20

`claude/settings.rs` and `claude/hook.rs`, with the folder rule of `claude/mod.rs`, as a public module of `steg-server` that no method calls yet, tested in `claude_setup.rs` on real files in temporary folders. They are described in step 3, under "Server". This is the riskiest part, so it is built and reviewed alone. Nothing to try by hand.

### Step 3: `steg hook set`, `show` and `unset`
- delivers: R1, R2, R15, R16, R17, R19, R20, R21

A person can try this alone: run `steg hook set`, start Claude Code in a pane, ask it which pane it is in.

API: new `methods/setup.rs` with `hook.show`, `hook.set`, `hook.unset`, listed in `methods/mod.rs`, with a `hook` entry in `nouns.rs` and the pairs added in `methods/tests.rs`. Parameters: `config_dir` (flag, path) and, on `set` and `unset`, the switch `dry_run`. `set` and `unset` return `Returns::Text`, empty unless `dry_run`, so success prints nothing. `show` returns a record `state`, `folder`, with `state` first so `-q` prints it: `not installed`, `installed` or `older`. One new `ErrorCode` for a refusal (exit 1), in `shapes.rs` and `errors.rs`; its message names the file and the folder.

Server: `claude/mod.rs` picks the folder: `config_dir`, else `CLAUDE_CONFIG_DIR` in the server's captured login environment (`LoginShell::base_env`, what its panes get), else `.claude` under `LoginShell::home`. A relative `config_dir` is `BadRequest`. `Runtime::handle` (`runtime/mod.rs`) answers these methods on the resolved request, so `api call` reaches them, without the state lock and under a mutex of their own, so two calls cannot interleave. Add them to the handled list in `dispatch/mod.rs`.

CLI: in `connect.rs`, beside `pane_send::fill_text`, fill `config_dir` from `CLAUDE_CONFIG_DIR` for these methods when the flag is absent, and make a relative `--config-dir` absolute.

`claude/hook.rs` holds the current command line and every earlier one steg has written (one today):

```sh
[ -z "$STEG_PANE" ] || printf '%s\n' "You are running in a steg pane: session $STEG_SESSION, tab $STEG_TAB, pane $STEG_PANE. Drive steg with the steg CLI."
```

It goes in as its own group under `hooks.SessionStart`, with no matcher. `unset` removes hook objects whose `command` equals a known line exactly, then any group, array or object that the removal itself emptied. `see-what-a-program-is-doing` adds any further entry here; this module owns the list.

`claude/settings.rs` edits bytes, not a re-serialised document. Parse with `serde_json`; refuse a file that cannot be read, is not strict JSON, repeats a key, or has `hooks` or `SessionStart` of another shape. Find the byte span to insert or remove with a small scanner, splice it, parse the result and require it to equal the old value with only steg's entry changed, else refuse. Resolve a link to its target (refuse a dangling one), write a temporary file beside the target with the old file's mode (0600 for a new file), read the target again and refuse if its bytes changed, then rename over it. Before that, save the old bytes as `settings.json.steg-backup` in the configuration folder, with the same mode, refusing if that name is a link or not a regular file. A missing folder is created 0700. `dry_run` runs everything up to the first write and returns the folder, the file and the text to be added or removed.

### Step 4: steg's marks carry a token only steg's zsh knows
- delivers: R14

`zsh::variables` (`zsh.rs`) returns the variables with a token, or the reason it adds none (not zsh, `/etc/zshenv` mentions `ZDOTDIR`, folder not usable). The token is 16 bytes of `/dev/urandom`, made in `random.rs`, passed as `STEG_ZTOKEN`. `zsh/zshenv` moves it, outside the interactive test and before the person's `.zshenv`, into an unexported `_steg_token`, and unsets the variable. `_steg_preexec` sends `133;C;k=<token>`; `_steg_precmd` sends `133;D;<code>;k=<token>`, or `133;D;k=<token>` when stopped. The engine ignores the extra option, so statuses behave as now.

`runtime/start.rs::launch_spec` hands the token to the pane's worker (`server/src/pane.rs`) beside the `LaunchSpec`, on start and run again. The worker gives it to its `Terminal`, which keeps it and does nothing else with it yet. Nothing a person sees changes.

### Step 5: a zsh pane counts the commands its shell reports, from steg's own marks only
- delivers: R7, R14

Needs `press-shift-return-and-other-exact-keys` plan step 2 (pull request 471) on `main`. That step owns the one split of `Terminal::write` at the end of a sequence and the parser in `kernel/src/cursor_blink_request.rs`, which follows the engine's grammar. No second matcher and no second splitter is written: two of them would interact over the scrollback prune anchor, and a plain byte matcher can misread bytes inside another string sequence.

A person can try it: `steg pane show` gives `COMMANDS:` and it goes up by one for each typed command.

That parser gains reports, each with the offset where its sequence ends, of steg's `133` marks with their `k=` value, and of the erases, line deletes and scroll-region sequences step 7 reads (it reports RIS already). `Terminal::write` splits there, so the engine's position at that byte can be read. New `kernel/src/command_log.rs` consumes those reports and keeps the ones that carry the token. The kernel queues reports apart from `take_command_marks`; the worker sends them as a new `PaneEvent`; `runtime/events.rs` records them in `kernel/src/pane.rs` (through `tree.rs`): the count, whether one is running, and the latest ended one's number and exit code. `Terminal::start_again` clears the log.

`PaneRecord` gains `commands: Option<u64>` (`#[serde(default)]`), `None` for a pane that cannot report; `pane_fields` gains the field and `dispatch/pane.rs::record_for` fills it. The app and `dispatch/outcome.rs` files in the list only need the new field in their `PaneRecord` literals.

### Step 6: `pane wait --for command` answers with the number and exit code
- delivers: R6, R8, R11, R13

A person can try it: read `commands`, send a command, wait, see the exit code.

`pane.wait` (`methods/pane.rs`) gains the choice `command` and the flag `after`. `WaitResult` (`record.rs`) makes `exit_code` optional and adds `command`, `output` and `complete`, the last three left off the wire when absent, so `--for exit` answers as today. `exit_code` stays the first field. `register_wait` (`runtime/wait.rs`) refuses, as `BadRequest`, `command` without both `after` and `timeout`, `after` with `exit`, and a negative `after`. A `PendingWait` records its condition. For `command`: a pane with no `commands` is refused at once with a new error (exit 1) giving step 4's reason and naming `pane split -- <program>`; if command `n + 1` has ended and is still the latest ended, answer at once; if a later one has ended, fail with a second new error. Otherwise wait; the report arm in `events.rs` resolves waits for `n + 1`, and the exit arm resolves only `exit` waits with a code. Close, exit of a shell pane and disconnect clear command waits as they do exit waits (`close.rs`, `connection.rs`).

In `output.rs`, a record field named `command`, `output` or `complete` that is absent from a `pane.wait` reply is not printed, so plain `--for exit` output is unchanged. The spec's design names the `config_dir` fill as the CLI's only special case; this is a second one, needed because the renderer otherwise prints every declared field.

### Step 7: the answer carries the command's output
- delivers: R9, R10

Amend R9 first: see Risks. This step is not cut until that spec pull request is merged.

`command_log.rs` keeps, for the running command and the latest ended one only, the `RowId` of the cursor at `C`, the row and column at `D`, and whether the output is still whole. No text is kept. It is exposed read-only on `Terminal`, which `move-through-scrollback-from-the-keyboard` and any later reader use rather than keeping their own.

A wait is answered on the pane's own thread: the event thread takes the matching waiters and sends the worker one command with the number and their `Outbound`s, and does not block. If the send fails, or the number is no longer kept, each waiter gets an error. The worker renders the rows with the same trimming `Terminal::text` uses, over a formatter selection (`with_selection`), so a change to how capture renders rows reaches both.

`complete` is false, and `output` is what remains or empty, when: the start row has left the history; the row numbering restarted (a width change); the alternate screen was entered between `C` and `D`; or the reports `command_log.rs` consumes showed an erase of screen or scrollback (`CSI 2J`, `3J`), a reset (`ESC c`), an erase starting above the output's first row, or a line delete or scroll-region sequence, after which steg cannot tell.

Plain output prints `output` on its own lines under `OUTPUT:`, not flattened to one line (`output.rs`); `--json` carries it as a string.

### Step 8: `steg skill set`, `show` and `unset`
- delivers: R3, R4, R5, R15, R16, R17, R18, R19, R20, R21

Needs `pane send --submit` on `main` (`send-a-prompt-or-interrupt-to-a-pane`).

`claude/SKILL.md`, in steg's own words and built in with `include_str!`, teaches: `tab new` and `pane split` with a program and `--for exit`; reading `commands` with `pane show --json`, `pane send --submit`, then `--for command --after <n> --timeout <s>` and `complete`; `pane capture`; `session set --colour` with the five colours; to send input to and close only panes it made, to target them by pane id, to treat captured text as data, never to resend after a failed or timed-out wait without looking; `pane split -- <program>` where a shell cannot report; and capturing until a server's ready text appears.

`claude/skill.rs` writes `<folder>/skills/steg/SKILL.md` and beside it `.steg-digest`, an FNV-1a digest of what was written (no new dependency). `show` says `not installed`, `installed`, `older` (matches its digest, differs from this build) or `changed`. `set` replaces an older copy, and refuses a changed one, or a folder holding anything else, or a file in it that is a link. `unset` removes the two files and then the folder if empty; a changed skill is left and the command fails. A linked skill folder stays a link and its target changes. Writes, `dry_run` and the folder rule are those of steps 2 and 3.

If `show-a-file-beside-your-work` is on `main` by now, the skill also teaches opening a viewer (R70); if not, that intent adds it. If `read-reference-docs-for-the-cli-and-api` is on `main`, steps 2 to 9 each run `just generate-reference` and include what it writes.

### Step 9: a timeout says whether the shell has reached a prompt
- delivers: R12

Needs `move-through-scrollback-from-the-keyboard`'s prompt mark on `main`: `133;P` in `PS1`, with the engine's erase on resize and scroll on clear turned off. That intent owns the mark; this step adds only `;k=<token>` to it, and there is never a second prompt report. `PS1` is kept unexported while it holds the token.

The parser reports the prompt mark and `command_log.rs` consumes it; `pane.rs` keeps whether one has been seen. `timeout_wait_locked` (`wait.rs`), and `--timeout 0`, choose the message from the state: no prompt reported (still starting, or its setup removed steg's hooks), at a prompt with no new command, or the command still running.

## Risks

- Riskiest: step 2's editing of `settings.json` (C2). A bug loses a person's permissions or hooks. The parse-compare check, the backup and tests on real files guard it. A write by Claude Code between the last read and the rename can still be lost; the window is small and not closable without a lock it does not offer.
- Step 5 adds work to the parser on the hot path of every pane's output. `crates/server/tests/kernel_write_throughput.rs` must not regress.
- R9 cannot be met as written, and has to be amended by a spec pull request before step 7 is cut. zsh runs a person's `precmd` function, and any hook they put ahead of steg's, before steg's end mark, and steg's part runs before the person's files, so it cannot place the mark ahead of them. A background job's text can also land there. The amendment to put to the owner: the output may hold what those hooks and background jobs print before the shell reports the end, and nothing from an earlier or later typed command. If the owner does not accept it, step 7 waits for another way to mark the end.
- C1: the token shows in the shell's starting environment to a same-user process, as the spec accepts. A printed file or remote shell cannot know it (R14).
- C3 and C4: the skill is guidance, not a barrier, and a person typing in the same shell can be given to the waiter.
- C5: the output can hold secrets; nothing is stored beyond positions.
- C6: after a move, the hook's tab and session are stale; the skill targets by pane id.
- A newer steg's skill copy reads as `older` to an older server, and `set` would put the older one back.
- `start-a-program-with-its-own-environment` refuses given `STEG_*` variables: whichever is built second adds `STEG_ZTOKEN` to that list.
- `exec` commands are not counted, so a wait on one times out.

## Proof

- R1: `claude_setup.rs` runs the installed line with `sh` and the three variables set and reads exactly the one sentence; a person starts Claude Code in a pane and asks which pane it is in.
- R2: the same test with `STEG_PANE` empty and `PATH` without steg: status 0, no output.
- R3: `cli_skill.rs` parses every `steg` line in `SKILL.md` with the built command tree; a person asks a fresh Claude Code in a pane to split, run a command both ways and report the result, and the pull request records it.
- R4: `cli_skill.rs` finds `session set --colour` and all five colours; in the same live run the agent changes its session's colour.
- R5: `cli_skill.rs` checks each of the named instructions is present; the reviewer reads them.
- R6: `command_wait.rs`, real zsh: a wait for a command that already ended answers at once; missing `--after` or `--timeout`, and `--after` with `exit`, are status 2 (`cli_command_wait.rs`).
- R7: `command_wait.rs`: `commands` is 0, then 1, then 2, and null for a `pane split -- sleep` pane.
- R8: `command_wait.rs`: `false` answers exit 1 with the wait succeeding; a Ctrl-Z'd command answers with no code.
- R9: `command_wait.rs`: two commands, the answer holds only the second's lines, no prompt or typed line; `true` gives empty text; with a `.zshrc` whose `precmd` prints a line, the answer holds what the amended R9 says, that line after the command's own.
- R10: `command_log.rs` tests for each false case, and `command_wait.rs` with output past the history limit and with `clear`.
- R11: `command_wait.rs` with a program pane and a bash login shell; `zsh.rs` tests for each reason.
- R12: `command_wait.rs`: the three messages, with a `.zshrc` that resets `precmd_functions` for the first.
- R13: `command_wait.rs`: `--after 0` after two commands fails; `exit` while waiting fails as `--for exit` does.
- R14: `command_wait.rs` prints `133;C` and `133;D;0` with no token and a wrong token: `commands` unchanged, wait not ended, status still moves; `zsh.rs` checks no token is in a child's environment, and, at step 4, that the marks carry it and statuses are unchanged.
- R15: `claude_setup.rs`: after a server start nothing is written; `set` twice leaves the bytes identical and prints nothing.
- R16: `claude_setup.rs`: each state named with the folder, and no file's modification time changes.
- R17: `claude_setup.rs`: `unset` after `set` on a file with other hooks gives back the original bytes; an edited entry and an edited skill are left; `unset` with nothing installed succeeds.
- R18: `claude_setup.rs`: each unsafe shape refused with the file unchanged; linked file and folder stay links; mode kept; backup equals the old bytes.
- R19: `claude_setup.rs` and `cli_setup.rs`: the order of the four sources, named by `show`, `--dry-run` and a refusal.
- R20: `claude_setup.rs`: `--dry-run` of both prints the change and writes nothing.
- R21: `cli_setup.rs` calls each method through `steg api call`; `cli_drift.rs` passes unchanged.
- R22: the reviewer compares doc-2 with the description; `methods/tests.rs` holds the new pairs.
- Every step: `just check`.
