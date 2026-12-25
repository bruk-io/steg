---
kind: task
step: 1
delivers: [R2, R3]
size: 5
---
# Task: server start --stdio relays to this Mac's server, and the sdk builds the ssh command line

## What to build

Step 1 of `intent/work-in-sessions-on-another-mac/plan.md` (R2, R3, and the argument list and quoting that R10 and R12 in `spec.md` ask for). "This Mac" is the one the person is at; "the other Mac" is the one reached over SSH. Nothing here runs `ssh` yet.

1. `crates/sdk/src/description/methods/server.rs`: add the switch `stdio` to `server.start`. In `crates/steg/src/main.rs`, `server start --on-demand --stdio` goes to a new `crates/steg/src/cli/relay.rs` and not to `run_server_start`. `--stdio` without `--on-demand` is status 2.
2. The relay calls `steg_sdk`'s `connect` (`crates/sdk/src/local_socket.rs`) with `current_exe`, starting a server unless `--no-autostart` is given, then copies bytes both ways on two threads with no protocol code, writing and flushing each chunk (standard output is otherwise line-buffered). Nothing else is ever written to standard output. When standard input ends it shuts down its side and exits 0. With no server and `--no-autostart` it exits with a status of its own, a constant in `ssh.rs`, so that task 04's `host check` can tell that case apart.
3. When `TMPDIR` and `XDG_RUNTIME_DIR` are both unset, the relay reads `/usr/bin/getconf DARWIN_USER_TEMP_DIR` and execs itself again with `TMPDIR` set, so the server it starts inherits it and computes the same default socket. No `unsafe` `set_var`. If that fails it exits with the reason. It never goes on to the `/tmp` fallback of `socket_path` (`crates/sdk/src/paths.rs`). The choice is a pure function in `relay.rs`: it is given `TMPDIR`, `XDG_RUNTIME_DIR` and the folder lookup, and answers to go on, to exec again with a given environment, or to fail. Only its caller runs `getconf`.
4. New `crates/sdk/src/ssh.rs`, pure (no I/O) and exported from `lib.rs`: the argument list, the `/bin/sh` script, the quoting, and the reading of how `ssh` ended.
   - Arguments: `-T`, then `-o` for each of `BatchMode=yes`, `StrictHostKeyChecking=yes`, `ForwardAgent=no`, `ForwardX11=no`, `ClearAllForwardings=yes`, `PermitLocalCommand=no`, `RemoteCommand=none`, `ControlMaster=no`, `ControlPath=none`, `ConnectTimeout=10`, `ServerAliveInterval=5`, `ServerAliveCountMax=3`, then `--`, the destination and one remote command.
   - Script: take the saved binary if one is given, else `steg` on `PATH`, else `$HOME/Applications/steg.app/Contents/MacOS/steg`, else the same under `/Applications`, else exit 127. Unset `STEG_SESSION`, `STEG_TAB`, `STEG_PANE` and `STEG_SERVER`, run `server start --on-demand --stdio` (with `--no-autostart` when asked), and when that exits 2 also write the binary's `version` to standard error.
   - The whole remote command is one line, with the script and the binary each quoted as one word for the login shell. A destination that begins with `-` is refused here.
   - Reading the end: 255 is SSH failing or the connection lost; 127 is `steg` not found; 2 is a `steg` too old for `--stdio`; the relay's own status is no server running; 0 after the hello is the server having closed.

Add `crates/steg/tests/cli_relay.rs`, using `crates/steg/tests/support/mod.rs`.

**No test may reach the default socket.** `getconf DARWIN_USER_TEMP_DIR` gives the person's real temporary folder whatever a test's environment says, so a relay run with `TMPDIR` and `XDG_RUNTIME_DIR` unset would connect to their live server, or start a test build on their default socket. No test runs the relay or the script that way, and no clean-up stops a server on that socket. Every test that runs the relay sets `STEG_SERVER`, `TMPDIR` or `XDG_RUNTIME_DIR` to a temporary place; the script unsets `STEG_SERVER`, so a test that runs the script sets `TMPDIR` or `XDG_RUNTIME_DIR`. The real case with no `TMPDIR` is left to the person's run on two Macs.

It is a 5 for the two sides of one contract (script and relay), the shell quoting, and the socket an SSH session would find. It is not split: the script's statuses and arguments are only right against the relay they run.

If `read-reference-docs-for-the-cli-and-api` is on `main` (`crates/steg/tests/reference_marks.rs` exists), run `just generate-reference`, commit the pages, and add its cases for the `stdio` parameter.

Note for the person: before task 02 is started, the plan asks for your own run on two real Macs. With this task built, a probe in a throwaway worktree, not committed, prints `ssh.rs`'s arguments, starts `ssh` with them, sends a hello and `server.show`, and attaches to a pane. Record on this task's pull request: that the protocol crosses the channel unchanged; which socket is found, with a session made at that Mac's screen; that `ssh` returns when the probe ends although a server was left running; whether a program in a server started this way can read the login keychain (spec C4); and, through a jump host (which may be a second name for that Mac), what is asked, what an unknown jump host key does and how a failure there is reported, with a key that needs a passphrase and with `StrictHostKeyChecking accept-new` for the jump host. The builder does not do this run.

## Done when

- `server start --stdio` without `--on-demand` is status 2.
- `cli_relay.rs` shows that with no server the relay starts one that listens on its socket only, and with `--no-autostart` starts none and exits with the constant from `ssh.rs`.
- `cli_relay.rs` shows that a session made directly is listed through the relay, and the reverse.
- A unit test gives the pure function no `TMPDIR`, no `XDG_RUNTIME_DIR` and a made-up folder, and shows that the environment for the second exec holds that `TMPDIR` and that `socket_path` then gives `steg.sock` under it, not under `/tmp`. A failed lookup is a failure. Nothing is connected to or started.
- No test reaches the default socket.
- A unit test in `ssh.rs` asserts the exact argument list, and a destination beginning with `-` is refused.
- Binary paths with spaces, quotes, `;` and `$(...)`, run through `/bin/sh`, `zsh`, `bash` and, where present, `fish`, arrive as one word.
- The pull request shows `ssh -G` with those options over a config that says the opposite.
- `ssh.rs` does no I/O.
- `just check` passes.
