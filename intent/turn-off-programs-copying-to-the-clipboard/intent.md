---
kind: intent
author: Bruk Habtu
---
# Intent: A person can stop programs in panes from copying to the Mac clipboard

## Problem

An agent drafted this intent. Bruk asked for it in these words, "add a new intent for the off", after being told that any printed output can silently replace the clipboard. The words above the open questions that are not quoted are the agent's, and Bruk has not confirmed them.

The accepted spec for `a-program-copies-to-clipboard` lets a program in any pane of the session a window shows copy to the Mac clipboard with OSC 52 (R3), shows nothing when it does (R5), and has no setting to stop it (R6). Its concern C2 says what that costs: "The terminal cannot tell a program's own request from the same bytes inside a file shown with `cat`, or in the output of another machine over ssh. So a hostile file can put a command on the clipboard for the person to paste into a shell later". C2 also says that if this is not acceptable, "the smallest change is an off switch, which would replace R6."

That spec is merged and, as read on `main` on 2026-12-25, not yet built: the kernel still drops a program's request to copy (`crates/kernel/src/terminal.rs`).

## Proposed outcome

- A person can turn programs' copying off, and on again, from the settings in the palette.
- A person, or a program, can do the same with `steg setting set` and `steg setting unset`.
- While it is off, nothing a program prints changes the clipboard.
- Cmd-C and Cmd-V work as they did before, whether it is off or on.
- A change applies at once to panes already running and windows already open.
- Copying is on unless someone turns it off.

## Affected users and systems

- A person using steg on one Mac, and the programs and coding agents in its panes.
- The setting is one of the server's settings (doc-10 R80, decision-9). Today there is one, `appearance` (`crates/sdk/src/setting.rs`).
- The drafter expects `steg-sdk`, `steg-kernel`, `steg-server`, the `steg` CLI and `steg-app` to be looked at. The spec decides which change.
- Release: M1, with the copying it switches off (doc-9 R14). This placing is the drafter's.
- The design draws settings as actions in the palette, on the settings card (`design/canvas/gen_system.py`, "Settings"; decision-10). The exported copy under `design/` was searched on 2026-12-25 and does not mention the clipboard.

## Constraints

- Every change a person can make in the app has an equivalent in the API (doc-1).
- Steg works with no configuration (doc-1).
- There is no settings window, and steg never writes to the config file (doc-10 R80, decision-9).
- This depends on `a-program-copies-to-clipboard` being built. It ends that spec's R6 and says so, and leaves its other requirements in force.
- Selecting with the mouse, Cmd-C and Cmd-V keep working as they do now.

## Open questions

The recommendations are the drafter's, not Bruk's.

### Q1: Is it acceptable that "off" returns to "on" when the server stops?

Before the config file exists, a setting is an override that "lasts for this run of the server" (decision-9). A person who turned copying off would have it on again after a restart, without a word. Recommendation: accept that for now and keep to decision-9, since keeping this one setting longer would need a change to that decision.

### Q2: Is there one switch for everything, or also one for each session or pane?

Recommendation: one for everything. Nobody has asked for more.

### Q3: Is the person shown that a copy was refused?

Recommendation: no, to begin with. The clipboard spec shows nothing when a copy succeeds (R5), and showing something needs a design first.

### Q4: What does the row in the palette say?

The design's settings card does not draw this setting, so its wording is not settled. Recommendation: a row in the same form as "Settings: Theme", with its value at the far end, and the words agreed in the spec.

### Q5: Should copying be on until someone turns it off?

Recommendation: yes. It is what the accepted clipboard spec gives, and what Bruk asked for is a way to turn it off.
