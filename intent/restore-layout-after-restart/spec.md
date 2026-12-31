---
kind: spec
---
# Spec: A person gets their layout back after the server restarts or the Mac reboots

This spec was drafted by an agent. Where the intent left a recommendation, it is taken here and the owner has not confirmed it. The questions about security and losing data are in "Areas of concern", with what is required until the owner decides.

"The saved layout" is what the server writes to disk so that a later server can restore it. "A restored pane" is a pane a server made from the saved layout.

## Requirements

### R1: A new server has the sessions that were open, in the same order

This holds after `steg server stop --force`, a restart to run a new build, a `SIGTERM`, a crash and a reboot. It holds whatever starts the server: the window, a CLI command or `steg server start`. Nothing asks first, and nothing starts steg at login. The first request a client makes is answered with the restored sessions already there.

### R2: Each restored session has the same tabs and each tab the same splits, in the same order and proportions

### R3: Names, colours, current choices and filled panes come back

The labels of sessions, tabs and panes, each pane's generated name, each session's colour, each session's current tab, each tab's current pane, and a pane that fills its tab. Titles, statuses and screen contents do not. A saved label that steg would now refuse is dropped, and the rest is restored.

### R4: A session, tab or pane closed before the restart does not come back

A close asked for by a person, the CLI or the API is in the saved layout within 2 seconds. A pane that closed because its program ended is left out once the server has gone on running for 5 seconds after it.

### R5: A pane whose program the stop or the shutdown ended does come back

A program that ends because the server is stopping, or in the 5 seconds before the server is told to stop or is killed, does not remove its pane from the saved layout.

### R6: A change to the layout is saved within 2 seconds, and a planned stop loses nothing

A planned stop is `steg server stop`, or `SIGTERM`, `SIGINT` or `SIGHUP` sent to the server. A crash or a power cut loses at most the changes of the last 2 seconds, and the closes R4 holds back.

### R7: Every restored pane runs a new shell and can be typed in at once

It is the shell a pane made with no command runs, whatever ran in the pane before. It is started when the server starts, with no client needed.

### R8: Restoring runs no command that was running before, and the saved layout holds none

No command line, argument or program name of any pane is saved or shown.

### R9: A restored shell starts in the folder its pane's process was last in, or else in the home folder

The folder is the one macOS reports for the pane's own process. A folder a program printed, such as one sent by an escape sequence, is not saved. The home folder is used when the saved one is gone or cannot be entered.

### R10: A pane whose shell cannot be started is still in the layout

The pane is there, says why, and stays in the saved layout. The other panes are restored.

### R11: The CLI and the API say which panes were restored

A pane's record says that it was restored, which means its earlier program ended and was not carried on. It stops saying so once something is typed into the pane, or once `pane send` reaches it (R13).

### R12: An identifier from before a restart is refused, and never reaches anything

No session, tab, pane or client in a new server has an identifier that an earlier server on the same Mac and socket used, whether or not anything was restored, and whether or not the saved layout was discarded or unreadable. Names and positions find the same place as before.

### R13: `pane send` to a restored pane nobody has typed in is refused unless the caller says so

- replaces: closing-an-idle-pane.R5

`pane send` to an idle shell still succeeds, except a restored one that still says so (R11). There it fails with status 1, sends nothing, and says that the pane was restored and that `--force` sends anyway. Typing in the window is not `pane send` and is never refused.

### R14: `steg server start --no-restore` starts with none of the saved layout

The server has no sessions, and the saved layout it did not restore is kept beside the new one, not deleted. With a server already running on that socket, the command fails and changes nothing.

### R15: The saved layout holds only the arrangement, the names and the folders

It holds what R2, R3 and R9 name and what R17 needs to find a session again. It holds nothing typed into a pane, nothing a program printed, no environment, no command, no title and no status.

### R16: Only the owning user can read or write what is saved

The folder has mode 0700 and each file mode 0600, from the moment it exists. A file or folder that is a symbolic link, is owned by another user, or can be written by others is neither read nor written, and the server says so (R20).

### R17: The app opens the session it showed last, when that session was restored

- replaces: a-window-to-work-in.R23

A session is still there after quitting and reopening the app, with its programs running. The app opens the session an app window showed last, whether the window was closed or the app quit, with that session's current tab and pane. This also holds when the server has been restarted since and the session was restored, however many restarts there were in between. When there is none to go back to (a first run, a session that has ended, or one that was not restored), it finds or makes the session labelled `steg-app`. A different session of a later server is never taken for the one shown last.

### R18: When the server stops, the window says so truthfully and offers to start it again

- replaces: a-window-to-work-in.R62

In place of whatever the window showed, an ended program's output and the empty window included, the window says that the server has stopped, that every running program ended with it, and that the layout comes back, and it has the button "Start again". It does not say the sessions are gone. The bar lists no session and keeps its "+", muted, which does nothing. An open palette, find field or question closes. "Start again", by a click or Cmd-N, starts a server as opening the app does, or finds one that is up, and opens a session by R17's rule. The window never starts a server by itself. If none can be started, the window stays, says why, and the button can be used again. What is typed as the server stops, or while the button waits, goes nowhere. What is typed after "Start again" is held for the new session.

### R19: The window marks a restored pane as the design draws it

A person can tell at the pane, without the CLI, that its earlier program ended. The mark, its words and when it goes are drawn in the design artifact before this is built.

### R20: A saved layout that cannot be used never stops the server, and is not lost

When the saved layout is damaged, cut short, in a format this build does not know, or refused by R16, the server starts with no sessions. It leaves what it could not use on disk under another name, or untouched where R16 refused it, and `steg server show` says that nothing was restored, why, and where the file is.

### R21: A newer build restores what the build before it saved

Restoring depends on the format of the saved layout, never on which build wrote it.

### R22: A crash or a power cut while saving keeps the layout saved before it

A failed write, such as on a full disk, also keeps it. The server goes on, and `steg server show` says that saving is failing.

### R23: The layout last restored from stays on disk

After a restore, the file that was read is kept unchanged until a later server restores a layout that holds at least one session.

### R24: Saving never holds up typing or output

A save that is slow or never finishes delays no input, no screen update and no API reply.

### R25: Servers on different sockets never read or write each other's saved layout

A server started for a test, a capture or a second socket neither restores nor changes the person's own.

## Design

**Where it is saved.** `$XDG_STATE_HOME/steg/`, or `~/.local/state/steg/` when that is unset or not an absolute path, which is where the draft spec of `know-when-the-server-is-old-or-failing` puts its log. The file for the default socket has a fixed name, and any other socket's file is named from a hash of its path. "Default" is what `socket_path` (`crates/sdk/src/paths.rs`) gives with no explicit value, so that a `steg` run inside a pane, where `STEG_SERVER` is set, lands on the same file.

**Format.** One file with a format number: sessions in order, each with its label, colour, current tab, a lasting key (below) and its tabs; each tab with its label, layout tree and ratios, current pane and filled pane; each pane with its label, generated name and folder. A later format reads the one before it (R21). It is written to a temporary file, flushed to the disk, renamed over the old one, and the folder flushed.

**Server.** `crates/server/src/saved.rs` (new) reads and writes the file. `crates/kernel/src/tree.rs`, `session.rs`, `tab.rs` and `pane.rs` gain a way to build a tree from given values, with no I/O (doc-16 R105). Restore happens in `listen::run` (`crates/server/src/listen.rs`) after the socket is bound and before the accept loop, and starts each shell as `crates/server/src/runtime/start.rs` does for a new one. The record of what to save is copied under the state lock and written on a thread of its own, outside it (R24).

**Why a stop needs care.** `Runtime::stop` (`crates/server/src/runtime/lifecycle.rs`) ends every program, and a shell pane whose program ends is closed (`closes_on_exit`, `crates/kernel/src/pane.rs`; `PaneEvent::Exited`, `crates/server/src/runtime/events.rs`). Saved as it happens, a stop would save an empty layout. So the last save is made before any program is ended and nothing is saved after it, and a close caused by a program ending is held for 5 seconds before it is saved (R4, R5). The server handles no signal today: it gains handlers for `SIGTERM`, `SIGINT` and `SIGHUP` that take the same path.

**Folders.** A pane's folder today may be one the program reported (`crates/server/src/front.rs`). The server also keeps the one macOS gives for the pane's own process, and only that one is saved (R9).

**Identifiers.** `Ids` (`crates/kernel/src/ids.rs`) starts at zero in every server. It takes a starting value instead. The server keeps a high-water mark in a file of its own beside the layout, reserves a block above it before minting, and starts at the larger of that mark and the current time in seconds times 256, so that a lost or damaged mark, or an upgrade from a build with none, does not reuse an identifier. `--no-restore` does not remove it.

**Finding the last session again.** Identifiers change (R12), so each session has a lasting key,
random, saved and restored, and carried in its record (`SessionRecord`, `crates/sdk/src/record.rs`).
It is not a target and names nothing on the command line.

What the app keeps is the record step 45 of the plan of `a-window-to-work-in` defines,
`~/Library/Application Support/steg/last-session.json`, which holds the server's `started` and the
session's identifier and so matches only within one run of a server. This spec owns the rule and the
record from here: in the same file, the lasting key replaces `started` and the identifier, and
`crates/app/src/startup.rs` looks the key up among the server's sessions. A record in the old form,
and a server that sends no key, give R17's fallback: the session labelled `steg-app`. Step 45 may be
built first and is then changed here, or is skipped; until one of the two is built,
`find_or_make_session` only ever looks for `steg-app`. With several windows, which one "showed last"
is what `open-more-than-one-window` R12 says: the window that was in front.

**API and CLI.** `PaneRecord` gains a `restored` field and `ServerRecord` what was restored, kept aside or failing. `pane send` gains `--force`. `server start` gains `--no-restore`, which `crates/steg` passes to the server. The app's keystrokes go on the attachment's own stream (`send_input`, `crates/app/src/client.rs`), not `pane.send`, so R13 does not touch them.

**The design artifact.** At version 1798168242-fe7a, `project/States.dc.html` says "The steg server has stopped", "Every session, and every program running in one, ended with it." and offers "Start again". A search of the twelve `project/*.dc.html` pages for a restored, restarted or resumed session found none. It draws nothing for a restored pane. The new second sentence (R18) and the mark (R19) are drawn there before a window task is cut for them. The server, CLI and API work does not wait. A build that restores does not ship with the old sentence. Decided by Bruk, 2026-12-31: until plan step 10 is designed and built, the window's current words when the server stops, "the server closed the connection", are accepted as interim (C5).

**Documents this changes.** For the layout only, this ends doc-1 section 10's "Sessions surviving a server restart, an upgrade, or a reboot", section 7's "not in v1" answer to intent question 6, and the first line of doc-8's "Out of scope". Programs and screen contents still do not survive. doc-2 gains `server start --no-restore` and `pane send --force`. Those are edited in a pull request of their own. No decision record needs changing: decision-9 still forgets settings at a stop, and decision-12's generated name stays with its pane, a restored pane being the same pane in a new server.

**Release.** M1, among the rest of M1 after its second stopping point.

**Neighbours.** `know-when-the-server-is-old-or-failing` R10 and R12, not accepted when this was written, say that nothing comes back: whichever is built second changes those words. `float-a-pane-above-the-splits` and this: whichever is built second saves and restores a floating pane's place. A settings change such as scrollback length is still forgotten at a stop.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| A restart never runs a saved command unasked. Run twice, a deploy, a delete or an agent's prompt can do harm, and steg cannot tell which commands are safe. | R7, R8 and R13 |
| Nothing typed, printed or held in a pane's environment is written to disk by this. | Not met as written for names: a label is typed, and R3 saves it. See C1. Otherwise R8, R9 and R15 |
| Only the owning user can read what is saved. | R16 |
| A saved layout that is damaged, or from another build, never stops the server from starting. | R20 and R21 |
| A crash or a power cut while saving does not lose the layout saved before it. | R22 and R23 |
| Saving never makes typing or output slower in a way a person can notice. | R24 |
| Quitting and reopening the app still leaves every program running (doc-8 R2). | R17: the app's quit stops no server, and nothing here changes that |
| The window never starts a server by itself after it has stopped (`a-window-to-work-in` R62). | R18, which replaces R62 and keeps this |
| A server started on demand that has no sessions still stops by itself after 30 seconds (doc-8 R99). | Unchanged: a server that restored nothing has no sessions. One that restored sessions stays up, as R99 says of any session |

## Open questions from intent

### Q1: What runs in a restored pane?
- answer: answered

A new shell (R7). The intent's recommendation; the owner has not confirmed it.

### Q2: Is the earlier command shown, or offered to be run again?
- answer: answered

Neither saved nor shown (R8). The intent's recommendation; the owner has not confirmed it.

### Q3: Do working folders come back?
- answer: carried

Yes, as the intent recommends and the owner has not confirmed (R9). Writing folder names to disk is a matter of security: C2.

### Q4: Does scrollback come back?
- answer: answered

No (R3, R15). The intent's recommendation; the owner has not confirmed it.

### Q5: Do names, colours and the rest of the arrangement come back?
- answer: answered

Yes, and not titles or statuses (R3). The intent's recommendation; the owner has not confirmed it. What it means for saved text is C1, and for scripts C3.

### Q6: Does an identifier from before the restart still work?
- answer: carried

It is refused (R12), which is the safest of the two the intent allows. It is about acting on the wrong thing, so it is the owner's: C3.

### Q7: Does a deliberate stop bring the layout back too?
- answer: carried

Every kind of stop restores (R1), and `steg server start --no-restore` starts clean (R14). The recommendation; the owner has not confirmed it, or the flag. What discarding keeps is C4.

### Q8: Is it automatic, and what starts it after a reboot?
- answer: answered

Restored without asking whenever a server starts, and nothing starts steg at login (R1). The intent's recommendation; the owner has not confirmed it.

### Q9: Which session does the window open afterwards?
- answer: answered

The one last shown, when it was restored (R17). The intent's recommendation; the owner has not confirmed it.

### Q10: What does the window say, before and after?
- answer: carried

The design is silent on it. R18 and R19 say what must be told, and the words and look wait for the artifact, as the intent recommends: C5.

### Q11: How recent must the restored layout be after a crash or a power cut?
- answer: carried

2 seconds, with a planned stop losing nothing (R6). The intent asks the spec for a number; this one is the drafter's and bears on losing data: C6.

### Q12: Which release is this in?
- answer: answered

M1, after its second stopping point. The intent's recommendation; the owner has not confirmed it.

## Areas of concern

### C1: Names a person typed are written to disk
- owner: Bruk

The intent says nothing typed is written to disk, and recommends bringing back the names a person gave. Both cannot hold, since a label is typed, by a person or by a script through `pane set --label`. Proposed: read the constraint as pane input, output, scrollback and environment, and save labels. Until the owner decides: labels are saved only in the owner-only file of R16, and nothing else that was typed or printed is saved. If the answer is no, R3 loses the labels.

### C2: Folder names are on disk in plain text
- owner: Bruk

A folder name can name a client or a project, and it stays on disk, and in any backup of the home folder, after the session is closed, in the kept copies of R14, R20 and R23. Required meanwhile: R16, only the process's own folder (R9), and nothing a program printed. One cost: a pane that was in an `ssh` session comes back in the folder of the local shell.

### C3: Identifiers get longer, and a script can still reach a restored shell by name
- owner: Bruk

The new identifiers are also longer, for everyone and from the first run of a build that has
this. They are printed as eight hex digits counting from `00000000` today, such as `00000003`.
Starting from the time (Design) makes them ten digits with no leading zeros, such as `6b2e04c700`,
and each is shown by the CLI and typed as a target. Starting from the time only when the high-water
mark is damaged would not help much: a Mac with no mark yet, which is every one at the upgrade, has
to start above what earlier builds used, and they kept no record of it.

An identifier is refused (R12), but `@name`, a label or a position finds the same place, as the intent wants. A script that was sending an agent's prompt there would now be typing at a shell, which runs what it is given. Proposed, and required meanwhile: `pane send` is refused until someone has typed there or `--force` is given (R13). That ends `closing-an-idle-pane` R5 for restored panes, which the intent did not ask. `steg api call pane.send` is refused the same way. A held identifier failing is also a cost to scripts, which must look the pane up again.

### C4: Nothing deletes what was saved, and nothing restores a kept copy
- owner: Bruk

`--no-restore` keeps the old layout (R14) so that a mistyped start loses nothing, but then steg has no command that removes saved names and folders, and none that restores from a copy kept by R14, R20 or R23. Proposed, and required meanwhile: nothing is deleted by steg except a copy replaced by a newer one of its own kind, so at most one of each is on disk, and a person removes or renames the files by hand. A command for either is a new intent.

### C5: The design draws no restored pane and no new stopped message
- owner: Bruk

R18 and R19 cannot be built until the artifact draws them, and until then a build that restores would leave a window saying every session ended. No wording or look is invented here. Decided by Bruk, 2026-12-31: until plan step 10 is designed and built, the window's current words when the server stops, "the server closed the connection", are accepted as interim.

### C6: 2 and 5 seconds are the drafter's numbers
- owner: Bruk

R4 and R5 trade one loss for another: a person who types `exit` and stops the server within 5 seconds gets an empty shell back, and a shorter hold risks losing panes at a shutdown. The longer is proposed, since an extra pane is closed in a moment and a lost layout cannot be rebuilt.

### C7: How macOS ends programs at a reboot is not verified
- owner: Bruk

It was not checked whether macOS signals the server before, after or with the panes' shells, or gives it time to write. If shells end more than 5 seconds before the server is told, R5 does not protect them, though R23 keeps the last file read. The plan proves R1 and R5 on a real reboot and a real logout before this is called done, which needs a person. Decided by Bruk, 2026-12-31: the real reboot and the real logout may be done after pull request #564 is merged, with the installed app.

### C8: A start that goes wrong can still cost the layout
- owner: Bruk

If every restored shell ends at once, from a broken startup file, the panes close as any exited shell does, and 5 seconds later the saved layout is empty. R23 keeps the file that was read, but the person has to put it back by hand. Whether restored panes should stay open when their shell ends early is the owner's to say; proposed: rely on R23.

### C9: Restored panes have none of the variables they were given
- owner: Bruk

`start-a-program-with-its-own-environment`, whose spec is not accepted, carries this: a variable that pointed a tool at test data is absent after a restart, and the same command may act on real data. Required meanwhile: nothing from an environment is saved (R15), no command is run unasked (R8), and the pane says it was restored (R11, R19).
