---
kind: intent
author: Bruk Habtu
---
# Intent: A person gets their layout back after the server restarts or the Mac reboots

## Problem

The owner asked for this on 2026-12-25, in these words: "bring back restoring layout after restart as an intent". The word was layout. An agent drafted the rest: every outcome, constraint and recommendation below is the draft's proposal until this pull request is merged.

Today everything ends with the server. Quitting the app is safe, because the server keeps the sessions (doc-8 R2). When the server itself stops, whether by a crash, by `steg server stop --force`, by a restart to pick up a new build, or by a reboot, the next one starts with nothing, and the person makes their sessions, tabs and splits again by hand.

**This was put out of v1, and the owner has now reopened it for layout.** doc-1 section 10 lists "Sessions surviving a server restart, an upgrade, or a reboot" as out of scope, and section 7 answers intent question 6 with "not in v1", marked "An assumption to confirm". doc-8 repeats it under its own "Out of scope". Those lines need amending when the spec is written. This intent does not edit them.

**What exists today.** Read in the code on 2026-12-25:

- The server holds the whole arrangement in memory: sessions with a name, a colour and an order; their tabs; each tab's tree of splits with its ratios, its current pane and whether one pane fills it (`crates/kernel/src/session.rs`, `tab.rs`). None of it is written to disk.
- Each pane also has its name, the command it was started with, and the folder it was last known to be in (`crates/kernel/src/pane.rs`; `crates/server/src/front.rs` has where the folder comes from).
- Output is held in memory only, 10,000 lines a pane (`DEFAULT_SCROLLBACK_LINES`, `crates/server/src/pane.rs`).
- Identifiers count from the same number again in every server (`crates/kernel/src/ids.rs`).

**What cannot come back.** Programs are the server's own children, on terminals it holds. As steg is built, a running program cannot survive the server's death, and nothing survives a reboot. Something could only be started again in its place.

**What Rex does**, for comparison only ([Session Restore](https://www.superlogical.com/rex/docs/features/session-restore), read 2026-12-25). A restarted Rex server "restores all your sessions, tabs, and panes with their labels". In each pane it starts a new shell in the folder last used, unless the program is one that a trust rule allows it to resume, such as Claude Code. It never tries the same saved program twice. The page says nothing about scrollback after a server restart. A person can start without restoring, or delete what was saved. It warns that "a saved command can hold a secret", kept in plain text.

**What the design draws.** The design artifact (decision-10, version 1798168242-fe7a), card 01 of `project/States.dc.html`, says "The steg server has stopped", "Every session, and every program running in one, ended with it.", and offers "Start again". Its twelve pages were searched, and none draws a restored session.

## Proposed outcome

- After the server stops for any reason and is started again, the sessions that were open are there again, in the same order.
- Each has the same tabs, in the same order, and each tab has the same splits in the same proportions.
- The same is true after the Mac reboots, once steg is next opened or used.
- A session, tab or pane the person closed before the restart does not come back.
- Every restored pane can be typed in at once.
- A person can tell that a restored pane's earlier program ended and was not carried on.
- No command that was running is run again without the person asking.
- A person can start with none of the saved layout.
- The CLI and the API show the restored layout as the window does (doc-1, principle 1).

## Affected users and systems

- The one person who uses steg every day, above all when rebuilding it or rebooting.
- Coding agents and scripts that hold a session's or pane's identifier across a restart.
- The kernel, the server, the sdk, the CLI and the app (`steg-kernel`, `steg-server`, `steg-sdk`, `steg`, `steg-app`).
- doc-1 and doc-8, whose out-of-scope lines change, and `a-window-to-work-in` R62, whose words say every session ended.

Neighbouring intents, all open pull requests when this was written. None has to be built first.

- #402, know when the server is old or failing: the closest. It offers a restart and says beforehand what will end, and its words depend on what this brings back. Its log is a natural place to say why a restore failed.
- #401, keep more scrollback: sets how much there would be to save, if Q4 were answered yes.
- #406, keep settings in a Python config: settings that outlast the server belong there, and so would any rule about which programs may be resumed.
- #389, start a program with its own environment: gives a pane values that may be secret (see the constraints).
- #394, open more than one window: bringing back several windows is that intent's Q5, not this one.
- #414, float a pane above the splits: whichever is built second has to cover a floating pane's place.

## Constraints

- A restart never runs a saved command unasked. Run twice, a deploy, a delete or an agent's prompt can do harm, and steg cannot tell which commands are safe.
- Nothing typed, printed or held in a pane's environment is written to disk by this.
- Only the owning user can read what is saved.
- A saved layout that is damaged, or from another build, never stops the server from starting.
- A crash or a power cut while saving does not lose the layout saved before it.
- Saving never makes typing or output slower in a way a person can notice.
- Quitting and reopening the app still leaves every program running (doc-8 R2).
- The window never starts a server by itself after it has stopped (`a-window-to-work-in` R62).
- A server started on demand that has no sessions still stops by itself after 30 seconds (doc-8 R99).

## Open questions

### Q1: What runs in a restored pane?

Recommendation: a new shell, whatever ran there before. Resuming chosen programs, as Rex does for Claude Code, needs rules about what to trust and is an intent of its own.

### Q2: Is the earlier command shown, or offered to be run again?

A pane started with a command of its own comes back as a plain shell, and the person may not remember what it was. But saving a command can save a secret in plain text. Recommendation: neither save nor show it at first.

### Q3: Do working folders come back?

Recommendation: yes, each shell starts in the folder its pane was last in, or in the home folder when that is gone. Without it a restored layout is a set of identical empty shells. This does write folder names to disk.

### Q4: Does scrollback come back?

It may hold secrets, and it is much larger than a layout. Recommendation: no. Leave it to a later intent if it is missed.

### Q5: Do names, colours and the rest of the arrangement come back?

Recommendation: yes to the names a person gave to sessions, tabs and panes, to session colours, to each session's current tab, each tab's current pane, and a pane that fills its tab. Names steg generated for panes should come back too, so that a script's `@name` finds the same place. Titles and statuses belong to the ended programs and should not.

### Q6: Does an identifier from before the restart still work?

They count from the same number again, so an old one could reach a different pane. Recommendation: an identifier from before must never reach a different pane; the spec decides whether it keeps its meaning or is refused.

### Q7: Does a deliberate stop bring the layout back too?

`steg server stop --force` may mean "restart it" or "clear everything". Recommendation: restore after every kind of stop, and give the person an explicit way to discard. The spec names it.

### Q8: Is it automatic, and what starts it after a reboot?

The server starts on first use, not at login. Recommendation: restore without asking whenever a server starts, and add nothing that starts steg at login.

### Q9: Which session does the window open afterwards?

`a-window-to-work-in` has the app open `steg-app` in a new server, because the remembered session is taken to be gone. Recommendation: the session last shown, when it was restored.

### Q10: What does the window say, before and after?

The card's "Every session ... ended with it" would no longer be the whole truth, and nothing drawn marks a restored pane. Recommendation: draw both in the design artifact before the spec fixes their words or look.

### Q11: How recent must the restored layout be after a crash or a power cut?

No measure was given. Recommendation: the spec sets one, in seconds, and a planned stop loses nothing.

### Q12: Which release is this in?

Recommendation: M1, among the rest of M1 after its second stopping point. M1 is "Steg can replace the terminal on one Mac", each new build costs a layout until this exists, and it needs nothing from M2. Resuming programs would be M2 at the earliest.
