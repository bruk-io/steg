---
kind: spec
---
# Spec: A person can work in sessions on another Mac over SSH, and come back after a dropped connection

"This Mac" is the one the person is at. "The other Mac" is the one reached over SSH.

This spec takes the intent's recommendation on each open question that had one. **The owner has not confirmed any of them.** It delivers doc-13 R55 to R57 and doc-8 R7 (all M3).

## Requirements

### R1: A command given `--host <label>` acts on the saved Mac's server, over SSH

The connection is the person's own `ssh`, with their SSH config, keys and agent. Output, `--json`, `-q` and exit statuses are those of the same command run on the other Mac. Every command that talks to a server takes it, `api call` and `event watch` among them; `host` commands and `server start` refuse it with status 2 (doc-13 R55, R56; doc-2 section 5).

### R2: The other Mac needs only the `steg` binary and opens no port

Its server is started on demand by the connection, unless `--no-autostart` is given, and listens on its local socket only (doc-13 R55, doc-8 R5).

### R3: The connection reaches the same server a terminal on the other Mac reaches

A session made at the other Mac's own screen is listed from this Mac, and the reverse. A connection over SSH never uses or makes a socket in the shared `/tmp`.

### R4: A saved host is still saved after steg's server or the Mac restarts

A host is a label, the SSH destination it stands for (the label itself when none is given) and, optionally, where `steg` is on that Mac. No configuration file is needed or written. Saved hosts are kept per socket: a server on the default socket and one on any other neither read nor change each other's, as with `know-when-the-server-is-old-or-failing` R20 and `restore-layout-after-restart` R25 (open specs).

### R5: Hosts are listed, shown, saved and forgotten from the CLI and the API

`host list`, `host show <label>`, `host set <label> [--destination <name>] [--binary <path>]` and `host unset <label> --label`, which forgets it. A label follows doc-2 section 4's label rules and is not `local`.

### R6: A saved host is not repointed by accident

`host set` that would change the destination or binary of a saved host is refused with status 1 without `--force`, and says what is saved now. `host list` and `host show` print both.

### R7: A hosts file that cannot be read is never overwritten

Every `host` command says where the file is and what is wrong, and changes nothing. A save that fails part way leaves the file as it was. A file or folder that is a symbolic link, is not of the right kind, is owned by another user or can be written by others is neither read nor written, and is reported the same way.

### R8: `host check <label>` says whether that Mac can be used

It says one of: usable, SSH failed (with what `ssh` said), `steg` not found, or versions do not match. It starts no server there; when none is running, it says so and that versions were not compared.

### R9: Nothing from this Mac's context chooses a target on another Mac

With `--host`, the CLI sends none of `STEG_SESSION`, `STEG_TAB` or `STEG_PANE`, and uses no `STEG_SERVER`. An identifier from this Mac names nothing on another server, or could collide with one there and name an unrelated pane. A command with `--host` behaves as one run outside any pane (`writes-need-a-real-target` R1).

### R10: A saved host cannot add an option to `ssh` or a command to the other Mac's shell

A destination that begins with `-` is refused, the destination is passed after `--`, and a binary path reaches the other Mac as one quoted word. Target strings and text to send travel in the protocol, never on a command line.

### R11: Steg never prompts for the destination, and fails saying what SSH needs

For the host that is the destination, a password, a passphrase or an unconfirmed host key fails the command with status 4 and a message that says to connect once with `ssh <destination>` or to load the key into the agent. The window says the same.

### R12: Steg never accepts an unknown or changed host key from the destination, and forwards nothing to it

This holds whatever the SSH config says. Steg's connection forwards no agent, no X11 and no port to the destination.

R11 and R12 do not reach a jump host. For a destination the SSH config reaches through `ProxyJump`, or through a `ProxyCommand` that runs `ssh`, the connection to each jump host follows the person's config alone (ssh(1): settings given on the command line generally apply to the destination and not to jump hosts). It may ask for a password or a passphrase through a terminal or an askpass program where there is one, and it accepts an unknown host key if that config says to. C2 carries this to the owner.

### R13: A missing `steg` on the other Mac is told apart, with what to do

The message names the host, says `steg` was not found, and says to install it there or give its place with `host set --binary`.

### R14: A version mismatch is told apart, with what to do

The message names the host and both versions, says which Mac has the older one, and says what to do there. When the running server is the old side, it says that restarting it ends every program running there, and whether the sessions and layout come back: they do only where that server restores them (`restore-layout-after-restart`, an open spec, which owns this), and the words are true of the build running there (`know-when-the-server-is-old-or-failing` R10). Steg copies, installs, stops and restarts nothing by itself (doc-8 R39).

### R15: A call whose connection drops is never sent again

The command fails with status 4 and says that it may or may not have taken effect. `event watch` ends with status 4.

### R16: Steg connects to another Mac only when the person asks

A command naming the host, `host check`, or choosing the host in the window. Opening the app, listing hosts and saving a host make no connection. Reconnecting (R20) continues what the person asked for (doc-13 R58).

### R17: The same session can be open on both Macs at once

A tab, pane, label, colour or output changed on one appears on the other as it happens. A terminal takes the size doc-15 R91 gives it (doc-8 R7, decision-6).

### R18: The window can switch to a session on a saved host and work in it

Every saved host and this Mac can be chosen, and a chosen host's sessions are those the window lists. Every window action on such a session, typing, splitting, making a tab or a session, closing, the palette and find, acts on the other Mac. A host with no session shows the empty window; none is made without the person asking. The app opens on this Mac.

### R19: The window shows which machine the session on screen is on

It is readable without opening anything, for this Mac and for any other.

### R20: A lost connection is shown, and the window reconnects by itself

While the window shows that host, it says the connection is lost and retries without being asked, after 1, 2, 4, 8, 16 and then every 30 seconds. On success it shows the session as it now is, with its layout, screens and scrollback. A network that goes silent is noticed within 20 seconds (doc-13 R57).

### R21: Nothing typed while disconnected is ever sent

Keys, pastes, drops and window actions made while the connection is down are discarded, not queued.

### R22: Reconnecting starts nothing and mistakes no new session for an old one

A reconnect starts no server and makes no session. When the other Mac's server has stopped or been replaced, the window says that every program running there ended. Sessions and layout return when the server there restored them (`restore-layout-after-restart`, an open spec, which owns this and what the window then says). The window applies nothing it remembered by identifier about the old server to the new one. It goes back to the session it was showing only when that session was restored, found by the lasting key that spec gives each session.

### R23: A dropped or slow connection ends, freezes or delays nothing else

Programs on both Macs run on at full speed, local sessions answer as before, and the window stays responsive, including switching back to this Mac while a connection is being attempted.

### R24: A program on another Mac does not write this Mac's clipboard
This is to replace `open-more-than-one-window` R16, the latest form of `a-program-copies-to-clipboard` R3 after `bring-work-in-front-of-the-person` R9. Neither of those specs is merged, so no `replaces` line can name R16 yet: it is added here once they are, before this spec is accepted (C10). The whole rule, restated with what this spec adds:

With several windows, a program's copy reaches the clipboard only from the session the window in front shows. A copy from a session shown only in another window is dropped, not kept. A session that a command put in a window cannot copy until the person has typed or clicked in that window while it shows that session (`bring-work-in-front-of-the-person` R9). A copy from a session on another Mac is dropped, silently, wherever it is shown.

The rest of `a-program-copies-to-clipboard` applies to the copies this allows, as the specs that have changed it leave it. The person's own selecting and Cmd-C work on a remote pane as on a local one. Dropping remote copies is the safest behaviour until C1 is decided.

### R25: A file dropped on a remote pane inserts nothing, and the window says why

Applies once `drop-a-file-onto-a-pane` is built; whichever of the two is built second delivers it.

### R26: Whatever the window does with another Mac's sessions, the CLI does with `--host`

There is no method or channel that only the app uses (doc-8 R36).

### R27: Everything the window adds here is drawn in the design first

Choosing a host, showing the machine, the lost and returning connection, a stopped remote server, a failure to connect and the refused drop each match a board in the design artifact before they are built.

## Design

**Order of work.** The CLI slice comes first and is usable alone: R1 to R17 (R17 shown with the CLI and the local window). The window slice is R18 to R27 and waits for the design (C7). Before either, one run on two real Macs checks what nothing has checked: the protocol over a real `ssh` channel (decision-2 section 8, doc-14's open question), the socket the other side finds (R3) and C4. One of its runs reaches the other Mac through a jump host (which may be a second name for that Mac), and records what is asked, what an unknown jump host key does and how a failure there is reported, with a key that needs a passphrase and with `StrictHostKeyChecking accept-new` for the jump host.

**Transport.** A new pure module in `crates/sdk` (`crates/sdk/src/ssh.rs`, new) builds the `ssh` argument list and reads how it ended. It does no I/O, so doc-16 R102 and R103 stand as written. The CLI (`crates/steg/src/cli/connect.rs`) and the app (`crates/app/src/startup.rs`) each start `ssh` with one end of a Unix socket pair as its standard input and output, and keep the other. Both already work on a `UnixStream`, so what reads and writes it does not change. Standard error goes to an unlinked, owner-only file, as `complaints_file` in `crates/sdk/src/local_socket.rs` does.

The arguments are `-T`, then `-o` for `BatchMode=yes`, `StrictHostKeyChecking=yes`, `ForwardAgent=no`, `ForwardX11=no`, `ClearAllForwardings=yes`, `PermitLocalCommand=no`, `RemoteCommand=none`, `ControlMaster=no`, `ControlPath=none`, `ConnectTimeout=10`, `ServerAliveInterval=5` and `ServerAliveCountMax=3`, then `--` and the destination. Options on the command line win over the config for the destination, and everything else in it, proxies included, applies. They do not reach a jump host (R12). A shared control socket is not used, since a master already open carries its own forwardings and was not held to these options.

**The far side.** The remote command is a short `/bin/sh` script. It takes the saved binary, or else `steg` on `PATH`, `$HOME/Applications/steg.app/Contents/MacOS/steg`, then the same under `/Applications` (`just build-app` puts the binary inside the app, which is on no `PATH`). It runs `steg server start --on-demand --stdio` (a new switch), which finds or starts that Mac's server as any client does and copies bytes both ways, with no protocol code. `--no-autostart` is passed on. An SSH session may lack `TMPDIR`, which `crates/sdk/src/paths.rs` uses to place the socket, so the relay asks macOS for the user's own temporary folder when it and `XDG_RUNTIME_DIR` are unset.

**How an end is read.** `ssh` status 255 is SSH failing or the connection lost. 127 is `steg` not found (R13). A `steg` too old to know `--stdio` exits 2 and is reported as a version mismatch. Status 0 after the hello is the server having closed (R22). A protocol mismatch comes back in the hello as it does locally (`crates/sdk/src/wire/handshake.rs`). Bytes before the hello are reported as something on the other Mac printing on connect.

**Which server answered.** The window compares the server hello's `started` on reconnect (R22). The merged plan of `a-window-to-work-in` (step 45) adds it, optional when read, so this adds nothing to the hello; whichever is built first adds it.

**Saved hosts.** The local server owns them, through `host.list`, `host.show`, `host.set`, `host.unset` and `host.check` in the sdk's description. `host.check` is carried out by the calling client, as `server.start` is. The file is in `$XDG_STATE_HOME/steg/`, or `~/.local/state/steg/` when that is unset or not an absolute path (doc-13 R60), with the folder and symbolic link rules of `know-when-the-server-is-old-or-failing` R18: the folder is made with mode 0700 and the file with mode 0600, and R7 says what is refused. It is written whole to a temporary name and renamed. The default socket's file is `hosts.json`; another socket's is `hosts-<hash of the socket path>.json`, so servers on different sockets keep their own (R4). A `--host` command asks the local server for the record, then connects.

**The window.** It holds one client for each server it uses (decision-5, doc-15 R87): this Mac's, and the other's while it shows that host. Everything it keys by session, tab or pane is keyed by host as well. The bar lists one host's sessions at a time, as the design's Organisms page words it ("The sessions on this host, in order"). Copy updates from a remote attachment are ignored in the app (R24).

**The design artifact** (decision-10), version `1798168242-fe7a`, its twelve pages searched: IconSet has "This machine" and "Another machine" icons; App's side bar shows "local" beside the session's name; Organisms says the line quoted above; States draws a stopped server with "Start again". Nothing found draws choosing a host, a lost connection or reconnecting.

**What changes elsewhere.** doc-2 gains `server start --stdio`, the `host` rows of section 8, `--force` on `host set` (R6) and `--host`'s limits (R1). `architecture/` loses `#planned` from the SSH link when it is built. R24 is to end `open-more-than-one-window` R16 (C10). No requirement in `docs/spec` is ended or reworded. No decision record needs changing: this takes the answer decision-4 A6 recommended and left to M3, and see C5 for decision-9.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| Using steg on one Mac works as it does now, with no configuration and no saved host. | Without `--host` or a chosen host nothing changes; no hosts file is needed (R4, R16). R24 narrows only copies from another Mac |
| SSH is the only remote transport, and no steg server listens on a network port. | R1, R2; the relay reaches the local socket |
| Steg makes no network call the person did not ask for (R58). | R16 |
| A dropped or slow connection ends, freezes or delays no program on either Mac, and no local session. | R23, on the server's existing back-pressure (decision-2 section 6) |
| Whatever the window can do with another Mac's sessions, the CLI can do through the same API (doc-1, principles 1 and 3). | R26; see C6 for choosing what the window shows |
| The accepted spec documents and decision records keep their requirement numbers. This intent's spec cites them and rewrites none. | They are cited by number and none is rewritten; the one requirement to be ended is an intent's (R24) |

## Open questions from intent

### Q1: Is this still M3, after the Python work?
- answer: answered

M3, recorded now and planned after M1 and what comes before M3 are done (the intent's recommendation; the owner has not confirmed it).

### Q2: Which `host` commands are there?
- answer: answered

decision-4 A6's shape: `list`, `show`, `set`, `check`, with no `add` or `remove`. A6 names no way to forget a host, so this spec uses `unset --label` from the closed verb set (R5). The owner has confirmed neither.

### Q3: What do choosing a host and reconnecting look like?
- answer: carried

Design first, and no window part before it (the recommendation, unconfirmed; R27). The look itself is carried to C7. The bar lists one host's sessions at a time, from the Organisms page's words; the owner has not confirmed that.

### Q4: How is steg installed and upgraded on the other Mac?
- answer: answered

The person installs it; steg only reports (R13, R14; recommendation, unconfirmed). Builds are told apart by the build identity `know-when-the-server-is-old-or-failing` adds. Its spec is not merged as this is written; without it, R14 can name only protocol versions, and two builds that share one work together.

### Q5: Should the window show that someone else is attached to a session?
- answer: answered

Not in this intent (recommendation, unconfirmed).

### Q6: Are opening links and copying files back to this Mac wanted, as in Rex?
- answer: answered

Neither is in this intent, and a drop on a remote pane is refused (R25; recommendation, unconfirmed).

### Q7: What happens when SSH needs a password or a host key confirmed?
- answer: answered

It fails and says what SSH needs; the person sorts it out with `ssh` first (R11; recommendation, unconfirmed).

### Q8: Is this one intent?
- answer: answered

One intent, CLI first and window second; R17 may be split out if it proves separable (recommendation, unconfirmed).

### Q9: Where are saved hosts kept?
- answer: answered

A file of steg's own under the XDG state path (R4; recommendation, unconfirmed). See C5.

## Areas of concern

### C1: A program on another machine could put text on this Mac's clipboard
- owner: Bruk Habtu

Security. `a-program-copies-to-clipboard` lets any pane of the shown session copy, without asking. Carried to a remote session, a program on another machine could replace what the person is about to paste, perhaps into a local shell. Terminals commonly allow copying over SSH, and agents working remotely would use it. Meanwhile it is dropped (R24). Should remote copies be allowed, always or by a setting per host?

### C2: Steg overrides parts of the person's SSH config
- owner: Bruk Habtu

Security. R55 says their config is used; R12 refuses the destination's unknown host key even when the config would accept it, turns forwarding off and does not share their control socket, so each command pays for a connection of its own. A person who relies on `accept-new` must first connect once with `ssh`. Panes get the other Mac's own SSH agent, never the client's (doc-8 R99), so work there that needs this Mac's keys will not have them. None of this strictness reaches a jump host (R11, R12): there the person's config decides, so a prompt can appear, or hang a command, and `accept-new` or `no` accepts an unknown key. Making steg's options reach every hop would mean steg working out the hops and building the proxy command itself. Proposed: keep it strict for the destination, and leave jump hosts to the person's config unless the owner wants every hop held to it.

### C3: Anything that can use steg on this Mac can use the other Mac
- owner: Bruk Habtu

Security. A program or agent in a local pane can run `steg ... --host`, including `close --force` and `server stop --force`, and can save or, with `--force`, repoint a host, after which the person's typing goes somewhere else. Such a program can already run `ssh` with the same keys; what `host set` adds is the power to change where a label the person trusts leads. No narrower rule fits, since a person at a steg prompt is also in a pane. Meanwhile: R6, R19 and the other Mac's own `--force` rules. Is that enough?

### C4: A server started over SSH may not have what one started at the screen has
- owner: Bruk Habtu

Not tried. macOS can deny a process started from an SSH session the login keychain and other things the logged-in desktop has. If this connection starts the server, its programs, coding agents among them, may be unable to sign in, and keep that handicap when the person sits down at that Mac. The first run on two Macs checks it. If it is so, propose that steg says so when it starts a server this way.

### C5: decision-9 says the Python config is the only file
- owner: Bruk Habtu

This adds `hosts.json`. The spec reads decision-9 as being about settings, and saved hosts as state (doc-13 R60 names both), so the record stands. If the owner reads it as forbidding any second file the person's choices go into, either the record changes, in a pull request of its own, or hosts move into the Python config and `host set` goes.

### C6: Choosing the host a window shows has no command
- owner: Bruk Habtu

doc-1 principle 3 asks that every UI action have an API equivalent. `session focus --host` can reach a window already connected to that host, through the other Mac's server, but nothing asks a window showing this Mac to go to another. Which session a window shows is the app's (doc-15 R87). No spec delivers this: the spec of `bring-work-in-front-of-the-person` does not take it, and this one adds nothing for it, so it stands undelivered. The owner decides whether it becomes a requirement here or an intent of its own.

### C7: The design draws no part of this in the window
- owner: Bruk Habtu

R18 to R22 and R25 need boards: choosing a host, the machine's name, a lost connection, a returning one, a stopped remote server, a failed first connection. A remote "Start again" also needs saying: meanwhile only choosing the host again, which is the person asking, starts a server there.

### C8: Coming back can resize the other person's terminals
- owner: Bruk Habtu

doc-15 R91 gives a terminal the size of the client that last typed or declared a new size. A window that reconnects declares its sizes and becomes that client with nobody touching it. Nothing is lost. Proposed: accept it, and revisit if it is seen to disturb.

### C9: Two recommendations rest on work not yet accepted or measured
- owner: Bruk Habtu

`know-when-the-server-is-old-or-failing` (R14) may change before it is merged, and nothing has run the protocol over a real SSH channel (decision-2). Either may force a change here.

### C10: The clipboard rule has to be merged in order
- owner: Bruk Habtu

`a-program-copies-to-clipboard` R3 is changed by `bring-work-in-front-of-the-person` R9, then by `open-more-than-one-window` R16, then by R24 here, which is M3 and last. A requirement can be replaced only once, so each must replace the one before it. Merge those two specs first, then add `replaces: open-more-than-one-window.R16` to R24. Until then this spec records no replacement, and should not be merged.
