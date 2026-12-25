---
kind: intent
author: Bruk Habtu
---
# Intent: Claude Code in a pane knows where it is, and can run a command elsewhere and get its result

## Problem

An agent drafted this intent. Its basis is requirements already written, R53 and R54 in doc-12 (both M2). The words below are not the owner's. It rests on doc-1, doc-2, doc-12, the code on `main` (read 2026-12-25, not run) and Rex's published Agent Skill page.

doc-1 says steg is for one person and the coding agents working in their terminals. Two requirements say what an agent gets:

- R53: "Steg ships a skill for Claude Code that teaches the CLI, and a session-start hook that tells the agent which session and pane it is in. The skill covers setting the session's colour, so a running agent can change the colour of its own session."
- R54: "Using only the CLI, an agent can open a tab, split a pane, run a command in another pane, read that pane's screen, and wait for the command to finish."

Today steg ships no skill and no hook. A pane has `STEG_SESSION`, `STEG_TAB` and `STEG_PANE` in its environment and `steg` on its `PATH`, but nothing tells an agent to look.

Part of R54 works already: a program given to `tab new` or `pane split` can be waited for with `pane wait --for exit`, which reports its exit code, and its pane can then be captured.

A command typed at a shell in another pane is harder. `pane wait` waits only for the pane's program, which there is the shell. For a zsh pane the server notices when a typed command starts and ends, and reports the pane's status as finished, or failed with the exit code. A caller can watch for that with `event watch`, but no one command waits for it, and `pane capture` gives the screen or all the scrollback, not that command's output alone.

Rex, the tool steg follows in spirit, installs a skill and a session hook with `rex skill setup`, reports them with `rex skill status` and removes them with `rex skill remove`. It also has `rex run --wait`.

## Proposed outcome

From R53 and R54:

- A new Claude Code session started in a steg pane knows it is in steg, and which session, tab and pane it is in, without being told by the person.
- Asked to, that agent opens a tab, splits a pane, runs a command there and reads the result, using only the `steg` CLI and no instructions beyond what steg installed.
- With the CLI alone, a command run at a shell in another pane can be waited for, with a time limit.
- That agent can change the colour of its own session.

Not required by any requirement; the drafter's additions, after Rex:

- Waiting for a command at a shell returns its exit code and its output alone. The output holds nothing from earlier commands.
- The skill and hook can each be installed, checked and removed with a `steg` command. Installing twice changes nothing the second time, and removing leaves the person's other settings as they were.

## Affected users and systems

- A person who runs Claude Code in steg panes.
- Coding agents working in a pane, and the person's scripts that drive other panes.
- The shipped skill and hook, the sdk (the API description), the kernel and server (which hold what is known about a typed command), and the `steg` CLI.
- The person's Claude Code configuration, which installing writes to.
- doc-2, which fixes the commands and what `pane wait --for` accepts.
- Neighbouring intents, proposed separately: `send-a-prompt-or-interrupt-to-a-pane` sends text and Return in one call, which running a command at a shell needs, so it comes first. `move-through-scrollback-from-the-keyboard` adds prompt marks to the same zsh integration. Whichever is built second keeps the other's marks working, and where a command's output lies in the history is recorded once.

## Constraints

- Steg still works with no configuration (doc-1): nothing here has to be installed to use steg as a terminal.
- Anything the CLI can do here, the API can do (doc-1: "the server is the product").
- `pane wait --for exit` keeps its meaning, and a wait that fails stays distinct from a command that fails (doc-2 section 6).
- Installing or removing changes only what steg installed, and never overwrites a setting the person made.
- Outside a steg pane the hook says nothing and does not stop or delay Claude Code from starting.
- A shell that cannot report its commands is told apart from one whose command is still running, so a wait does not hang in silence.
- No code, names or art are copied from Rex.
- doc-2 is changed before anything that departs from it is built.

Out of scope: opening a viewer for a document (R63), which is `show-a-file-beside-your-work`. Teaching the skill to use it (R70) belongs to whichever of the two is built second. Also out of scope: reporting that an agent is waiting for the person (R49).

## Open questions

The recommendations are the drafter's, not the owner's.

### Q1: What happens in a shell other than zsh?

Steg sets up command marks only for zsh, and not when `/etc/zshenv` mentions `ZDOTDIR`. Recommendation: keep to zsh here, refuse the wait with a clear message where no marks arrive, and tell the agent in the skill to give the command to `pane split` as its program instead.

### Q2: Should a wait also end on given text, or on a pane going quiet?

This would cover a server that is ready but never exits, and programs that report no marks. Rex's skill page shows an agent reading a tab until a server says it is listening. R54 asks only for a command to finish. Recommendation: leave both out, and let the skill show capturing the pane until the text appears.

### Q3: Are agents other than Claude Code wanted?

R53 names only Claude Code. Rex also sets up Codex, OpenCode, Pi and Antigravity CLI. Recommendation: Claude Code only.

### Q4: How is writing to the person's Claude Code settings kept safe?

Recommendation: install only when the person runs the command, never on its own; add only steg's own entry; refuse, changing nothing, if the settings file cannot be read as expected; and offer a way to see what would change. The file may be a link into a dotfiles repository, so it should stay a link.

### Q5: Should the hook also report that the agent is waiting for the person?

That is the status protocol, R49, not built. Recommendation: not here. `see-what-a-program-is-doing` builds R49 and, if Claude Code does not report by itself, adds the reporting to the hook made here. The hook is written so that it can be added to.

### Q6: Is this to be built before the rest of M1?

R53 and R54 are M2. Recommendation: leave them in M2 unless the owner is already driving agents in steg and misses this.
