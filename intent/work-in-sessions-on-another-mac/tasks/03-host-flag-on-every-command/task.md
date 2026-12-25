---
kind: task
step: 3
delivers: [R1, R9, R11, R12, R13, R15, R17]
depends: [01-relay-and-ssh-command-line, 02-save-list-and-forget-hosts]
size: 5
---
# Task: --host runs any command on a saved Mac over SSH

## What to build

Step 3 of `intent/work-in-sessions-on-another-mac/plan.md` (R1, R9, R11, R12, R13, R15, R17 in `spec.md`). It builds on `crates/sdk/src/ssh.rs` and `server start --on-demand --stdio` (task 01) and `host.show` (task 02).

1. `crates/steg/src/cli/tree.rs` gains the global `--host <label>`.
2. New `crates/steg/src/cli/remote.rs`: ask the local server for the record with `host.show` (starting it unless `--no-autostart`), then start `ssh` with `ssh.rs`'s arguments, one end of a `UnixStream::pair` as its standard input and output, and standard error in an unlinked, owner-only file, as `complaints_file` in `crates/sdk/src/local_socket.rs` does. Wait for the child when the command ends.
3. `local_socket.rs` makes its existing handshake callable on a stream already connected, with a time limit given by the caller. Over SSH it is 30 seconds, not the local 10: it covers `ConnectTimeout=10`, signing in, the remote shell and the relay starting that Mac's server. At the limit the `ssh` child is killed, and its standard error file is read before the failure is worded. There is no second attempt over SSH.
4. `connect_and_handshake` in `cli/connect.rs` takes where to connect, so `run`, `api_call::run` and `watch` change in one place. With a host it sends a hello with no session, tab or pane, so a command behaves as one run outside any pane. `STEG_SERVER` still selects which local server's hosts are read; it plays no part in reaching the other Mac.
5. `server start` refuses `--host` with status 2, and so do `api call` of `server.start` or of any `host.` method, and the `host` commands (`main.rs`). `version`, `completion` and help contact no server.
6. Failures before the hello are worded from `ssh.rs`'s reading, all status 4: 255 gives what `ssh` said, then says to connect once with `ssh <destination>` or load the key into the agent; 127 says `steg` was not found on the named host, to install it there or give its place with `host set --binary`; bytes that are not a frame say that something on the other Mac prints on connect. An older local server that does not know `host.show` gets words saying to restart it, and what that restart ends.
7. After a call was written, a lost connection says it may or may not have taken effect, status 4, and nothing is sent again. `event watch` ends with status 4.
8. `docs/spec/doc-2 - Spec-CLI.md` sections 5 and 6 say this. Update `cli/exit.rs` and `cli_exit_statuses.rs` as needed.
9. `steg log show`, if it is on `main`: it is dispatched from `main.rs` on its own, and reads this Mac's log files when no server answers or the server refuses the method. `crates/steg/src/cli/log.rs` also takes where to connect. With `--host` it starts no server there (`--no-autostart` is passed on) and never reads local files: a failed connection is status 4 with the words of item 6, and a server that refuses the method is status 4 too.
10. Arguments the CLI fills in from this Mac, for those on `main`. The spec is silent here; this is the proposal, and merging this task accepts it. With `--host`, a relative `--file` (`show-a-file-beside-your-work`; `-` still reads standard input) or a relative `--config-dir` (`let-an-agent-drive-steg-unaided`) is status 2 with words asking for a full path on the other Mac, and `config_dir` is not filled from this Mac's `CLAUDE_CONFIG_DIR`.

Version mismatches beyond what the hello already refuses are task 04. If the run on two real Macs showed the keychain problem of spec C4, the owner has been told before this starts.

Tests use a stand-in `ssh` first on `PATH` that records its arguments and runs the remote command in a second temporary environment, so no network or `sshd` is used. The script unsets `STEG_SERVER`, so that second environment sets `TMPDIR` or `XDG_RUNTIME_DIR` to a temporary folder: no test may reach the default socket.

It is a 5 for a child process, two time limits, several kinds of failure and a change every command passes through. It is not split: the flag cannot safely ship without its failure wording and the no-resend rule, and they live in the same function.

If `read-reference-docs-for-the-cli-and-api` is on `main` (`crates/steg/tests/reference_marks.rs` exists), run `just generate-reference`, commit the pages, and add its cases for anything this task changes in the API description; the pages also list the new `--host` flag.

## Done when

- `cli_remote.rs` (new) shows list, show, new, `pane send`, `api call` and `event watch` giving the same output, `--json`, `-q` and status with `--host` as run directly.
- `server start`, `host` commands and `api call` of `server.start` or a `host.` method give status 2 with `--host`.
- With `STEG_SESSION`, `STEG_TAB` and `STEG_PANE` set, the far side's hello has none of them, and a targetless write is refused as outside a pane.
- Sent text never appears in `ssh`'s arguments.
- A stand-in that exits 255 gives status 4 and the advice with no prompt read; one that exits 255 after about 10 seconds gives what it wrote, not a bare timeout; one that is slow but succeeds within the limit works.
- A stand-in with no `steg` gives status 4 and the words.
- A channel cut after a `tab new` gives status 4 and the words, exactly one tab, and `ssh` run once; a cut `event watch` gives 4.
- One client through `ssh` and one direct see each other's label, new pane and output, and the size follows the latest typist.
- A test with the other end not read shows a pane on the far server and one on the local server go on writing.
- If `log show` is on `main`, `cli_remote.rs` shows that `log show --host` gives the other side's log when its server is reached, and status 4 with none of this Mac's log when it is not.
- For whichever of `--file` and `--config-dir` is on `main`, `cli_remote.rs` shows that a relative path with `--host` is status 2 with nothing sent, and that `config_dir` is not filled from `CLAUDE_CONFIG_DIR`.
- doc-2 sections 5 and 6 are updated.
- `just check` passes.
