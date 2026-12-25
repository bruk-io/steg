---
kind: intent
author: Bruk Habtu
---
# Intent: A person can work in sessions on another Mac over SSH, and come back after a dropped connection

## Problem

An agent drafted this from the specs, decision records, design and code. Bruk has not asked for it as a piece of work now, and none of the words below is his unless quoted from a spec, where the spec says so. What it rests on is a requirement: doc-13 R55 to R57 and doc-8 R7, all M3. doc-1 says who steg is for now: "Bruk, on a Mac, with sessions on that Mac. Other Macs reached over SSH come in a later release."

Steg reaches only the server on this Mac.

- There is no SSH transport. doc-13 R55 asks that "the app and CLI connect to a server on another host over SSH, using the user's existing SSH config, keys, and agent", and that the remote host need "only the `steg` binary and no listening port".
- There is no saved host and no way for a command to name one. R56 asks that "hosts are saved under a label", that the app switch between them and that the CLI target one by its label. doc-2 reserves `--host <label>` and a `host` noun for M3.
- The window reaches one server. decision-5 has a window hold "one client for each server it uses".
- Nothing carries a remote session through a dropped connection. R57: "When the connection drops, the remote sessions carry on. The app reconnects by itself and restores them."
- Nothing says how the other Mac gets a steg that matches this one. decision-2 has a mismatched protocol version answered with a message naming both versions; it does not say what the person does next.
- R7 asks that "two clients can attach to the same session at once, and each sees the other's" changes. It has not been shown from two Macs. decision-6 already says who sets a terminal's size: the client most recently active in that session.
- decision-2 records that the wire protocol was tested through a relay and "Not tested: a real SSH channel".

The design (decision-10), all twelve pages searched for host, machine, remote, SSH, local and reconnect on 2026-12-25:

- The IconSet page has two icons, "This machine" ("A session on this computer.") and "Another machine" ("A session on a server elsewhere."). No other page draws either.
- The App page's side bar shows "local" beside the session's name.
- The Organisms page gives the bar, on the side and on top, "The sessions on this host, in order": it lists one host's sessions and does not say how another host's appear.
- The States page covers a server that has stopped, with "Start again". Nothing found draws choosing a host, a lost connection or reconnecting.

## Proposed outcome

- A person can save another Mac under a label, and it is still saved after steg's server or the Mac restarts.
- From the CLI, a person or script can name that label and use the sessions there as they use local ones.
- From the window, a person can switch to a session on that Mac and work in it.
- Connecting uses the person's own SSH config, keys and agent, and the other Mac opens no port for steg.
- The window shows which machine the session on screen is on.
- When the connection drops, programs on the other Mac keep running, and the window reconnects by itself and shows the session as it now is.
- When steg is missing on the other Mac, or its version does not match, the person is told which it is and what to do.
- The same session can be open on both Macs at once, each seeing the other's changes as they happen, with the terminal's size following decision-6.

Not in this intent: port forwarding (doc-13 puts it out of scope), Python extensions on a remote host, notifications (R51), floating panes (R11), and hosts that are not Macs.

## Affected users and systems

- A person using steg on one Mac with work running on another, and the coding agents that drive steg through the CLI.
- The other Mac, its `steg` binary and its SSH service.
- `steg-sdk` (the transport and protocol logic), `steg` (the CLI), `steg-server` and `steg-kernel` (two clients on one session), `steg-app` and `steg-ui` (choosing a host, showing the machine, the lost connection).
- The `architecture/` model, which already marks the remote host and its SSH link as planned.

## Constraints

- Using steg on one Mac works as it does now, with no configuration and no saved host.
- SSH is the only remote transport, and no steg server listens on a network port.
- Steg makes no network call the person did not ask for (R58).
- A dropped or slow connection ends, freezes or delays no program on either Mac, and no local session.
- Whatever the window can do with another Mac's sessions, the CLI can do through the same API (doc-1, principles 1 and 3).
- The accepted spec documents and decision records keep their requirement numbers. This intent's spec cites them and rewrites none.

## Open questions

The recommendations are the drafter's, not Bruk's.

### Q1: Is this still M3, after the Python work?

doc-13 leaves "Remote sessions being M3" as an assumption to confirm. Recommendation: keep it in M3, and accept this intent only to record it until M1 and what comes before M3 are done.

### Q2: Which `host` commands are there?

doc-13 and doc-2 leave `host add` and `host remove` open. decision-4 A6 defers the choice to M3 and recommends neither: steg only labels a host that the person's SSH config already reaches, so `host list`, `host show`, `host set` and `host check` cover it. `add` and `remove` are Rex's verbs and are not in the closed verb set of doc-2 section 3. Recommendation: A6's shape. Adding `add` or `remove` would need doc-2 changed first.

### Q3: What do choosing a host and reconnecting look like?

The design was not found to draw either. It is also open whether the bar lists one host's sessions at a time, or sessions from several hosts together. Recommendation: design both first, and build no window part until then.

### Q4: How is steg installed and upgraded on the other Mac?

Recommendation: the person installs it, and steg only reports what is missing or mismatched. Copying a binary across by itself would be a surprise. The package version is `0.1.0` for every build so far, so it cannot show a mismatch between builds. `know-when-the-server-is-old-or-failing`, proposed separately, adds something that identifies a build. This intent uses that, and does not add a second one.

### Q5: Should the window show that someone else is attached to a session?

No requirement asks for it, and it would need a design. Recommendation: not in this intent.

### Q6: Are opening links and copying files back to this Mac wanted, as in Rex?

No steg requirement found asks for either over SSH, so nobody has asked. Recommendation: not in this intent.

The other direction also needs an answer. `drop-a-file-onto-a-pane`, proposed separately, puts a file's path in the pane, and a path on this Mac is wrong for a program on the other one. Recommendation: until files can be sent across, a drop on a remote pane is refused and the window says why.

### Q7: What happens when SSH needs a password or a host key confirmed?

doc-2 says the CLI never prompts. Recommendation: the CLI fails and says what SSH needs, and the person sorts it out with `ssh` first.

### Q8: Is this one intent?

It is large. Recommendation: one intent whose spec delivers the CLI first and the window second. R7 may be split into an intent of its own if it proves separable.

### Q9: Where are saved hosts kept?

steg never writes the config file, and settings last only until the server stops (decision-9). Recommendation: a file of steg's own under the XDG state path (doc-13 R60), so that `host set` works with no configuration. Declaring hosts in the Python config could be added later.
