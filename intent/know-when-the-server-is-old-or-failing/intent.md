---
kind: intent
author: Bruk Habtu
---
# Intent: A person can tell that the running server is out of date, or find out why it failed

## Problem

An agent drafted this intent, on 2026-12-25. Nobody has asked for it in words that are recorded: it is a follow-up to work already done, and every outcome, constraint and recommendation below is the draft's proposal until this pull request is merged.

The server outlives the window and the command line, which is what doc-1 asks of it (section 6: "Sessions survive the app"). Two things follow that a person cannot see.

**An old server looks like a current one.** After a rebuild the server that was already running keeps running, and new abilities and fixes are missing with no sign. Pull requests say so one at a time: "A server that is already running does not have the method until it is restarted" (#328), "A server already running keeps saying "shell" until it is restarted" (#343), "The running server must be restarted to pick this up" (#368). The person has to remember to quit the app, stop the server and open it again.

The version cannot tell the two apart today. `steg server show` gives a version, and it is `steg/` followed by the package version (`crates/server/src/dispatch/server.rs`), which is `0.1.0` for every build so far. doc-8 R39 says "A mismatched client and server either work together or fail with a message naming both versions"; a server from an older build does work together, so R39 gives the person nothing to see.

**After a fault there is nothing to read.** The server writes no log of its own (`crates/server/src/listen.rs`: "this crate prints nothing"), and a server that the app or the CLI starts has its output discarded (`crates/sdk/src/local_socket.rs`: standard output and standard error go to null). So after a hang or a crash there is no record of what happened. Pull request #386, open when this was written, passes on the reason a server could not start; that part is not repeated here.

For comparison only, and not as something asked for: Rex's documentation has `rex server logs`, which shows the server's log however it was started, and says that a client needing something an older server lacks tells the person "this server is too old for ..." and which version it needs.

The design artifact (decision-10, version 1798168242-fe7a) draws "The steg server has stopped", with "Start again", on card 01 of `project/States.dc.html`. A search of its pages found no notice for an older server, no restart step and nothing about a log.

## Proposed outcome

- When the running server is from an older build than the app, the window says so.
- When the running server is from an older build than the CLI, the CLI says so, without changing what it prints on standard output or its exit status.
- Restarting the server is a step the person takes on purpose, and before it happens they are told what will end.
- The server is never restarted or stopped because it is old, unless the person says so.
- After the server has failed, a person can find a log that shows when it started, from which build, and any error or panic it reported before it ended. A log with no stop recorded shows that it did not end normally.
- Python and other API clients can learn what the app and the CLI learn about the server's build (doc-1, principle 1).

## Affected users and systems

- The one person who uses steg every day, above all after rebuilding it.
- Coding agents and scripts that use the CLI in their terminals.
- The server, the sdk, the CLI, the app and the UI components (`steg-server`, `steg-sdk`, `steg`, `steg-app`, `steg-ui`).
- Release M1 is proposed; no requirement names either the notice or the log.

## Constraints

- A log holds no pane contents, no typed text and no environment values.
- A log does not grow without limit.
- Neither an old server nor a failure to write a log ends a session or a program.
- A client and a server from different builds that work together today still work together (doc-8 R39).
- `--json` and `-q` output on standard output are not changed by the notice.
- The window never starts a server by itself after it has stopped (`a-window-to-work-in` R62).
- What the person is told before a restart is true of the build they have. `restore-layout-after-restart` proposes that sessions, tabs and splits come back and that running programs do not. If it is built first, the words say the programs end and the layout returns; if this is built first, that intent changes the words.

## Open questions

### Q1: Is this one piece of work or two?

The notice and the log are separate halves that share a moment: the person wondering what the server is doing. Recommendation: keep one intent, and let the spec cut them into slices that can each be used alone, the notice first.

### Q2: Is this wanted in M1?

No M1 requirement names either half. Recommendation: M1, because the notice bears on using steg daily while it is still being rebuilt often.

### Q3: What makes a server "older"?

The package version does not change between builds. An audit of the code, kept outside the repository, also proposes comparing the API's major version, which answers whether the two can talk and not whether one is older. Recommendation: the spec adds something that identifies the build and leaves the protocol version and R39 as they are.

### Q4: What if the server is newer than the app or the CLI?

A window left open across a rebuild would be in that state. Recommendation: say which side is older, with no restart step for the server.

### Q5: How are the notice and the restart step drawn?

The design draws neither. Recommendation: draw them in the design artifact before the spec fixes their look.

### Q6: Where does the log live, how large may it grow, and how is it reached?

doc-13 R60 says "Config, state, and sockets follow XDG paths". Recommendation: a file under the XDG state folder, of a bounded size the spec names, with a CLI command that shows where it is and what it holds.

### Q7: What goes into the log?

Recommendation: starts and stops with the build, errors and panics. Names of folders, commands and labels can be personal, so the spec says which of them may appear.

A hang or a kill writes nothing by itself. Should the log also record something that lets a person see where a hung server stopped, such as requests that have not finished? Recommendation: not at first; say so plainly in the spec.
