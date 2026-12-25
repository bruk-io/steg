---
kind: plan
---
# Plan: A person can work in sessions on another Mac over SSH, and come back after a dropped connection

## Files that change

- crates/sdk/src/ssh.rs (new)
- crates/sdk/src/lib.rs
- crates/sdk/src/local_socket.rs
- crates/sdk/src/paths.rs
- crates/sdk/src/record.rs
- crates/sdk/src/description/methods/host.rs (new)
- crates/sdk/src/description/methods/mod.rs
- crates/sdk/src/description/methods/nouns.rs
- crates/sdk/src/description/methods/server.rs
- crates/sdk/src/description/methods/errors.rs
- crates/sdk/src/description/methods/tests.rs
- crates/sdk/src/description/shapes.rs
- crates/sdk/src/wire/handshake.rs
- crates/sdk/src/wire/connection.rs
- crates/sdk/tests/connection.rs
- crates/server/src/hosts.rs (new)
- crates/server/src/state_dir.rs (new)
- crates/server/src/lib.rs
- crates/server/src/config.rs
- crates/server/src/connection.rs
- crates/server/src/listen.rs
- crates/server/src/runtime/mod.rs
- crates/server/src/dispatch/mod.rs
- crates/server/src/dispatch/outcome.rs
- crates/server/tests/routing.rs
- crates/server/tests/handshake.rs
- crates/steg/src/main.rs
- crates/steg/src/cli/mod.rs
- crates/steg/src/cli/tree.rs
- crates/steg/src/cli/connect.rs
- crates/steg/src/cli/api_call.rs
- crates/steg/src/cli/exit.rs
- crates/steg/src/cli/relay.rs (new)
- crates/steg/src/cli/remote.rs (new)
- crates/steg/src/cli/host.rs (new)
- crates/steg/tests/support/mod.rs
- crates/steg/tests/cli_relay.rs (new)
- crates/steg/tests/cli_hosts.rs (new)
- crates/steg/tests/cli_remote.rs (new)
- crates/steg/tests/cli_exit_statuses.rs
- crates/app/src/lib.rs
- crates/app/src/startup.rs
- crates/app/src/client.rs
- crates/app/src/window.rs
- crates/app/src/palette.rs (only if the board puts the choice of host in the palette)
- crates/app/src/remote.rs (new)
- crates/app/src/reconnect.rs (new)
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/hosts.rs (new)
- crates/app/src/window/attachment_tests/palette/reconnect.rs (new)
- crates/app/examples/capture_scenario/main.rs
- crates/app/examples/capture_scenario/scenario.rs
- crates/app/scenarios/remote-host.toml (new)
- crates/app/scenarios/lost-connection.toml (new)
- crates/ui/src/organisms/bar.rs
- docs/spec/doc-2 - Spec-CLI.md
- docs/spec/doc-14 - Spec-wire-protocol.md
- architecture/models/landscape.c4
- architecture/deployment/steg.c4

## Order of work

Steps 1 to 4 are the command line. Steps 5 to 9 are the window and wait on C7.

What must exist first, and is nobody's task:

- **Before step 2, the owner's run on two real Macs**, which the spec asks for. It needs the owner's machines and keys. With step 1 built, a probe in a throwaway worktree, not committed, prints `ssh.rs`'s arguments, starts `ssh` with them, sends a hello and `server.show`, and attaches to a pane. Record on step 1's pull request: that the protocol crosses the channel unchanged; which socket is found, with a session made at that Mac's screen; that `ssh` returns when the probe ends although a server was left running; whether a program in a server started this way can read the login keychain (C4); and, through a jump host, what is asked, what an unknown jump host key does and how a failure there is reported, with a key that needs a passphrase and with `StrictHostKeyChecking accept-new` for the jump host. If C4 is so, stop and tell the owner before step 3.
- **Before steps 5 to 9, the boards (C7).** The owner has boards drawn in the design artifact (decision-10) for: how a host is chosen, the machine's name (this Mac and another), a lost connection, a returning one, a stopped remote server, a failed first connection and the refused drop. Each of those steps cites the board and version it builds, and no value is invented (R27).

What neighbouring intents share, and who owns it:

- The state folder (`paths.rs` functions, `server/src/state_dir.rs`), the build identity (`sdk/src/build_info.rs`) and the words for what a restart ends (`sdk/src/ending.rs`) belong to the plan of `know-when-the-server-is-old-or-failing` (its steps 4, 1 and 2). This plan calls them and writes no second copy. Step 1 of the plan of `restore-layout-after-restart` also adds the state folder, under the same names, and whichever is built first writes it. If neither is on `main`, step 2 adds it as those two steps describe it; step 4 names protocol versions only and words a restart as ending every program with nothing coming back.
- Which session a window shows, and the one function that says whether a session may copy, belong to `open-more-than-one-window` and `a-program-copies-to-clipboard`. Step 6 adds one condition to that function.
- `ServerHello.started` belongs to this plan, and step 8 adds it: optional when read, the moment the server started, as `a-window-to-work-in` plan step 45 described it. The plan of `restore-layout-after-restart` (pull request 479) replaces that step with a lasting key and adds no `started`.
- Drops belong to `drop-a-file-onto-a-pane`. Step 9 adds only the remote refusal.
- What a restart restores, and the lasting key, belong to `restore-layout-after-restart`.

### Step 1: The relay on the other Mac and the `ssh` command line
- delivers: R2, R3

`description/methods/server.rs` gains the switch `stdio` on `server.start`. In `crates/steg/src/main.rs`, `--stdio` goes to `cli/relay.rs` (new) and not to `run_server_start`; without `--on-demand` it is status 2. The relay calls `steg_sdk::connect` with `current_exe`, autostarting unless `--no-autostart`, then copies bytes both ways on two threads with no protocol code, writing and flushing each chunk (standard output is otherwise line-buffered). Nothing else is ever written to standard output. When standard input ends it shuts down its side and exits 0. With no server and `--no-autostart` it exits with a status of its own, a constant in `ssh.rs`, so that `host check` can tell it apart.

When `TMPDIR` and `XDG_RUNTIME_DIR` are both unset, the relay reads `/usr/bin/getconf DARWIN_USER_TEMP_DIR` and execs itself again with `TMPDIR` set, so that the server it starts inherits it and computes the same default socket (no `unsafe` `set_var`). If that fails it exits with the reason. It never goes on to the `/tmp` fallback of `socket_path`.

`crates/sdk/src/ssh.rs` (new), pure and exported from `lib.rs`: the argument list exactly as the spec's Design gives it (the options, `--`, the destination, one remote command), the `/bin/sh` script, the quoting, and the reading of how `ssh` ended. The script takes the saved binary, else `steg` on `PATH`, else the two app bundle paths, else exits 127. It unsets `STEG_SESSION`, `STEG_TAB`, `STEG_PANE` and `STEG_SERVER`, runs `server start --on-demand --stdio` (with `--no-autostart` when given), and when that exits 2 it also writes the binary's `version` to standard error. The whole remote command is one line, with the script and the binary each quoted as one word for the login shell. A destination that begins with `-` is refused here as well as in step 2.

Proved by `cli_relay.rs` and unit tests. What only real Macs show is the owner's run, above.

A person can try: `steg server start --on-demand --stdio`, and the probe on two Macs.

### Step 2: Save, list and forget hosts
- delivers: R4, R5, R6, R7, R10, R16

`description/methods/host.rs` (new) declares `host.list`, `host.show`, `host.set` (`--destination`, `--binary`, `--force`) and `host.unset --label`, with `HostRecord` in `record.rs` and the noun in `nouns.rs`; `host.check` comes in step 4. `errors.rs` and `shapes.rs` gain one code, "already saved", exit status 1, for a `set` that would change a saved destination or binary without `--force`; its message gives what is saved. A `set` that changes nothing succeeds. An unknown label is `NoSuchTarget`.

`crates/server/src/hosts.rs` (new): pure checks and the file format, and a thin reader and writer on `state_dir.rs`. The label follows `crates/kernel/src/label.rs` and is not `local`. A destination that begins with `-` or is empty, and a binary with a line break or other control character, are refused; the same checks run on what is read, so a hand-edited file gets no further. The file is `hosts.json` for the default socket and `hosts-<hash>.json` for another, by the same naming function as the log. It is written to a temporary name with mode 0600 and renamed, under one lock so that two clients cannot lose each other's save. A file or folder that is a link, the wrong kind, another user's or writable by group or others is neither read nor written, and every method answers with the path and the fault. `host.*` is answered in `connection.rs`, outside the runtime's lock, and listed with the intercepted methods in `dispatch/mod.rs`, as that plan does for `log.show`. `config.rs` and `listen.rs` carry the file's path; it is `None` by default so tests write nothing. Every test in `crates/steg/tests` that runs the binary sets `XDG_STATE_HOME` to a temporary folder.

The `host` commands are generated from the description. `main.rs` gives the new `--host` flag (step 3) status 2 on them. doc-2 sections 3, 5 and 8 gain the `host` rows and `--force`.

A person can try: `steg host set work --destination me@work`, restart the server, `steg host list`.

### Step 3: `--host` on every command
- delivers: R1, R9, R11, R12, R13, R15, R17

`cli/tree.rs` gains the global `--host <label>`. `cli/remote.rs` (new) asks the local server for the record with `host.show` (autostarting it unless `--no-autostart`), then starts `ssh` with `ssh.rs`'s arguments, one end of a `UnixStream::pair` as its standard input and output, and standard error in an unlinked, owner-only file, as `complaints_file` does. `local_socket.rs` makes its existing handshake callable on a stream already connected, with a time limit given by the caller. Over SSH it is 30 seconds, not the local 10: it has to cover `ConnectTimeout=10`, signing in, the remote shell and the relay starting that Mac's server, which has 10 seconds of its own. On the limit the `ssh` child is killed, and its standard error file is read before the failure is worded, so what `ssh` said is kept. There is no second attempt over SSH. The child is waited for when the command ends.

`connect_and_handshake` (`connect.rs`) takes where to connect, so `run`, `api_call::run` and `watch` change in one place. With a host it sends a hello with no session, tab or pane. `STEG_SERVER` still selects which local server's hosts are read, since R4 keeps them per socket; it plays no part in reaching the other Mac (this is how this plan reads R9 with R4). `server start` refuses `--host` with status 2, and so does `api call` of `server.start` or of any `host.` method. `version`, `completion` and help contact no server.

A failure before the hello is worded from `ssh.rs`'s reading: 255 gives what `ssh` said, then to connect once with `ssh <destination>` or load the key into the agent; 127 says `steg` was not found on the named host and to install it or give `host set --binary`; bytes that are not a frame say that something on the other Mac prints on connect. All are status 4. After a call was written, a lost connection says it may or may not have taken effect, status 4, and nothing is sent again; `event watch` ends with status 4. doc-2 sections 5 and 6 say this.

A person can try: `steg session list --host work`, `steg pane send --host work ...`, and watch it appear at that Mac.

### Step 4: `host check` and a version mismatch
- delivers: R8, R14, R16

`host.check` joins `host.rs` and is carried out by the calling client, as `server.start` is: the server's own answer to it is "not implemented", and `main.rs` sends it to `cli/host.rs` (new). It connects with `--no-autostart` and prints one outcome: usable; SSH failed, with what `ssh` said; `steg` not found; versions do not match; or usable with no server running and versions not compared (the relay's own status). Anything but usable is status 4.

A mismatch, for `check` and for every `--host` command, comes from three places: a refusal in the hello; exit 2 from a `steg` too old for `--stdio`, with the version it printed; and, when `build_info.rs` is on `main`, a different build identity in a hello that was accepted. The message names the host and both versions, says which Mac is older and what to do there. When the running server is the older side it says that restarting ends every program there and, through `ending.rs`, what comes back. A different build with one protocol version still works and only gets the line, as that plan's R4 does locally. Nothing is copied, installed, stopped or restarted.

A person can try: `steg host check work` against a Mac with an old `steg`, none, and a current one.

### Step 5: The app can connect to a saved host
- delivers: R11, R23, R27

Waits on C7. `app/src/remote.rs` (new) starts `ssh` with `ssh.rs`, as `cli/remote.rs` does, with the same 30 second limit and reading of standard error, and owns the child. `startup.rs` takes where to connect. It runs on its own thread as now, so a slow connection blocks nothing, and `interrupt` also kills the child. For a host it does not call `find_or_make_session`: with no session it hands back the empty window's state, and a session is made only when the person asks. A failed connection shows the sdk's wording from step 3 as drawn. The app still opens on this Mac, and nothing in the window offers a host yet. Window tests use a stand-in `ssh`.

Nothing to try by hand.

### Step 6: The window names the machine and refuses a remote copy
- delivers: R19, R24, R27

Waits on C7 and on `a-program-copies-to-clipboard` and `open-more-than-one-window` being on `main`. `bar.rs` shows the machine as drawn, for this Mac and for a host. A copy from a remote attachment is refused in the one function that decides whether a session may copy, silently. Both land before a person can reach a remote pane.

A person can try: see this Mac named in the bar.

### Step 7: The window chooses a host and works in it
- delivers: R18, R26, R27

Waits on C7. Where a host is chosen comes from the board. If it is the palette, `palette.rs` lists This Mac and the hosts of `host.list` from the local server; if it is the bar or a menu, that file changes instead and `palette.rs` does not. Each window keeps which host it shows, with one client for that server (decision-5) in addition to its client for this Mac's. Choosing a host drops the old attachment whole, with anything held, pending or remembered by session, tab or pane identifier, so no identifier crosses servers; a window test uses two servers whose identifiers collide. Choosing this Mac again is immediate, by step 5's `interrupt`. `bar.rs` lists that host's sessions. Window settings (theme, font) stay those of this Mac's server, so another machine cannot change how this window looks; the spec is silent on this. The session remembered for the next launch is written only for this Mac. `capture_scenario` gains a host served by a stand-in `ssh` on a temporary `PATH`, for `remote-host.toml`. `architecture/` loses `#planned` from both SSH links.

A person can try: choose a saved host, type, split, find, and choose This Mac again.

### Step 8: A lost connection is shown and the window reconnects
- delivers: R20, R21, R22, R27

Waits on C7. `app/src/reconnect.rs` (new), pure: the delays 1, 2, 4, 8, 16 and then 30 seconds, and what a new hello and session list mean against the old ones. `wire/handshake.rs` gains `ServerHello.started`, optional when read; `crates/server` reads the clock once as the runtime is made and `connection.rs` puts it in every reply to a hello; doc-14 names it. In `window.rs`, a `Disconnected` from a remote client enters a reconnecting state in place of `Phase::Disconnected`: the old client and writer are stopped and their queues and every held key, paste, drop and action are dropped, and input made in this state is discarded. Each try runs `ssh` with `--no-autostart`, so it starts no server and makes no session. `ServerAliveInterval` and `ServerAliveCountMax` notice silence in 15 seconds. Choosing another host ends the tries.

A hello with the same `started` shows the same session if it is still listed. Another `started`, a missing one, or no server there says that every program running there ended; the window remembers nothing by identifier and returns to the old session only by the lasting key, when `restore-layout-after-restart` is on `main`. A server is started there again only by the person choosing the host again.

A person can try: turn off the other Mac's Wi-Fi, type, turn it on.

### Step 9: A drop on a remote pane says why
- delivers: R25, R27

Waits on C7 and on `drop-a-file-onto-a-pane` being on `main`; if this intent's window is built first, that intent's build delivers R25 and this step is its input. In the `on_drop` of `window.rs` that the drop plan adds, a remote pane inserts nothing and shows the refusal as drawn.

A person can try: drop a file on a remote pane.

## Risks

- Step 7 is the riskiest: `window.rs` and `client.rs` assume one server, and identifiers of two servers collide, so anything left keyed by a bare identifier could act on the wrong pane. Dropping the whole attachment on a change of host is how this is contained.
- The owner's run is the least known part. Nothing has run the protocol over a real SSH channel (C9); if it fails, later steps change.
- The login shell on the other Mac reads the remote command. A shell that does not treat single quotes as `sh` does could break a binary path; step 1 tests `sh`, `zsh`, `bash` and, where present, `fish`.
- An SSH session and a terminal can disagree on `TMPDIR` if a shell file sets it in only one, and then they reach two servers (R3).
- An older local server does not know `host.show`; `--host` then says to restart it, with that restart's cost.
- C1: remote copies are dropped (R24) until the owner decides.
- C2: strict for the destination, forwarding off, no shared socket; jump hosts follow the person's config, as R12 says. A jump host may prompt, or hang a command until the time limit.
- C3: R6, R19 and the other Mac's `--force` rules are all that is added.
- C4: checked in the owner's run before anything is built on it. The spec's proposal, that steg says so when it starts a server this way, is the owner's to accept.
- C5: `hosts.json` is state, not configuration. If the owner reads decision-9 otherwise, the change to that record is a pull request of its own, before step 2.
- C6: nothing is built for choosing a window's host from the CLI.
- C7: steps 5 to 9 cannot be cut into tasks that build until the boards exist. A remote "Start again" is not built.
- C8: accepted as the spec proposes.
- C9: the owner's run checks the channel; the neighbour work R14 rests on may not be built, and step 4 says what is said without it.

No decision record changes.

## Proof

The CLI tests use a stand-in `ssh` first on `PATH` that records its arguments and runs the remote command in a second temporary environment, so no network or `sshd` is used. What only real Macs show is in the owner's run before step 2, repeated by the owner after steps 4 and 8.

- R1: `cli_remote.rs`: each kind of command (list, show, new, `send`, `api call`, `event watch`) gives the same output, `--json`, `-q` and status with `--host` as run directly; `server start` and `host` commands give 2.
- R2: `cli_relay.rs`: with no server the relay starts one that listens on its socket only, and with `--no-autostart` starts none. Owner: a Mac with only the `steg` binary, `lsof -i` showing no steg port.
- R3: `cli_relay.rs`: a session made directly is listed through the relay and the reverse; with `TMPDIR` and `XDG_RUNTIME_DIR` unset the socket is under the user's temporary folder and nothing appears in `/tmp`. The owner's run with a session made at the screen.
- R4: `cli_hosts.rs`: a saved host after a server restart; two sockets each see only their own; no configuration file exists.
- R5: `cli_hosts.rs`: `list`, `show`, `set`, `unset --label`, bad labels and `local`.
- R6: `cli_hosts.rs`: a changing `set` is status 1 and prints what is saved; with `--force` it changes.
- R7: unit tests in `hosts.rs` and `state_dir.rs`, and `cli_hosts.rs`: bad JSON, a symlink as file and folder, mode 0666, a non-regular file, a failed write; the bytes on disk are unchanged. Another owner is a unit test of the pure decision.
- R8: `cli_remote.rs`: each outcome with its stand-in; no server is left behind by `check`.
- R9: `cli_remote.rs`: run with `STEG_SESSION`, `STEG_TAB` and `STEG_PANE` set, the hello the far side gets has none and a targetless write is refused as outside a pane.
- R10: unit tests in `ssh.rs`: the argument list; a destination beginning with `-` refused; binary paths with spaces, quotes, `;` and `$(...)` run through `/bin/sh`, `zsh` and `bash` arrive as one word. `cli_remote.rs`: sent text never appears in `ssh`'s arguments.
- R11: `cli_remote.rs`: a stand-in that exits 255: status 4 and the advice, with no prompt read; one that exits 255 after about 10 seconds gives what it wrote, not a bare timeout; one that is slow but succeeds within the limit works. A window test: the same words, and the same two slow cases. Owner: a locked key and an unknown host.
- R12: unit test of the exact options in `ssh.rs`; on the pull request, `ssh -G` with those options over a config that says the opposite. Jump hosts: the record of the owner's run.
- R13: `cli_remote.rs`: a stand-in with no `steg`: status 4, the words.
- R14: `cli_remote.rs`: a fake server with another protocol version, a `steg` that exits 2 to `--stdio`, and another build identity; each names host, versions and the older side; no stop is sent.
- R15: `cli_remote.rs`: the stand-in cuts the channel after a `tab new`: status 4, the words, exactly one tab, `ssh` run once; `event watch` cut gives 4.
- R16: `cli_hosts.rs`: after `set`, `list`, `show` and `unset` the stand-in was never run. A window test: opening the app and the list of hosts starts no `ssh`.
- R17: `cli_remote.rs`: one client through `ssh` and one direct see each other's label, new pane and output, and the size follows the latest typist.
- R18: window tests of choosing (in `palette/hosts.rs` if the board puts it in the palette): choose a host, each listed action arrives at the second server and none at the first; an empty host makes no session; the app opens local. Stills from `remote-host.toml`.
- R19: the same stills, this Mac and another, against the boards.
- R20: unit tests of `reconnect.rs` for the delays; `palette/reconnect.rs` window test: cut, then restored, layout, screen and scrollback match. Owner: a silenced network noticed within 20 seconds.
- R21: `palette/reconnect.rs` window test: keys, paste, drop and a split made while cut never reach the server after it returns.
- R22: window test: a replaced server gets the "ended" words, no session is made, no remembered identifier is used, `ssh` carried `--no-autostart`.
- R23: window test with a stand-in that never answers: local typing and choosing This Mac work. `cli_remote.rs`: with the client's end not read, a pane on the far server and one on the local server go on writing.
- R24: window test against a clipboard of its own: a copy from a remote pane changes nothing, a local one still works.
- R25: window test: a drop on a remote pane sends nothing and shows the words.
- R26: `tests.rs` of the description and the app's calls: every method the window uses for a host is in the description and works with `--host` in `cli_remote.rs`.
- R27: each window task cites its board and artifact version, and its pull request shows a still beside it.
