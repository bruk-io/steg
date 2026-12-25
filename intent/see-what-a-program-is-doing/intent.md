---
kind: intent
author: Bruk Habtu
---
# Intent: A program can say it is working, how far it has got, or that it needs an answer

## Problem

An agent drafted this intent from the specs, the design export and the code. None of it is in the words of the person named as author, and merging the pull request is what accepts it. It rests on doc-11 (R49, R50, R52, R83, R84), decision-7 and doc-2. It asks for nothing those do not already require. It belongs to M2.

doc-1 says "Coding agents: Claude Code and similar tools running inside steg terminals, driving the workspace through the CLI" are who steg is for, and that steg should "Match existing protocols before inventing new ones. OSC 7501, ...". R49 says "Steg implements the Program Status Protocol (OSC 7501) as Superlogical publishes it".

Today:

- Steg knows only running, finished and failed (`crates/sdk/src/status.rs`). An agent waiting for an answer looks the same as one at work, and the palette's "Needs you" holds only failed panes (`intent/a-window-to-work-in/spec.md`, C-palette).
- Reports in the Program Status Protocol are not read. The vendored engine's C interface has a callback for them (`third_party/ghostty/include/ghostty/vt/terminal.h`) and its bindings name the command type (`third_party/ghostty-vt-patched/src/osc.rs`), but no crate of steg's reads either. decision-3 records that the engine does not report OSC 7501, which these files may have overtaken.
- A bell shows nothing: the kernel discards the engine's bell event (`crates/kernel/src/terminal.rs`).
- Steg's zsh integration sends no prompt-start mark (OSC 133 A) and the kernel drops one that arrives, so the protocol's rule that a new prompt ends working and waiting cannot be followed yet.
- Nobody can list what each pane last reported.

## Proposed outcome

- A program that speaks the protocol and says it needs an answer shows as waiting on its pane and, while the pane is out of view, on its tab, and not as running.
- A program that reports progress shows how far it has got on its pane and, while the pane is out of view, on its tab.
- Those are drawn and move as the design has them. Where the motion costs frames against R19, doc-10 lets the failure flakes, the bell's wave and the roll-out be dropped first.
- What R49 lists is followed as Superlogical publishes it: grammar, keys, size limits, whole-record replacement, the `id` hierarchy, record lifetime, the feature detection reply and the security rules.
- Waiting panes in any session are listed first in the palette, under "Needs you".
- Waiting ends when the person answers, the program withdraws or replaces it, the program exits, or a new shell prompt begins, and never on a timer. Opening a tab clears nothing.
- A bell shows on its pane and, while the pane is out of view, on its tab, and ends after 30 seconds, or sooner on a key press or click in that pane.
- A tab with several panes shows the most pressing status, then the next when that one ends.
- The CLI lists every pane's status records.
- The CLI can promote one pane's status to its tab, and a pane that is waiting or has failed still takes the ring. A pane may promote itself.

## Affected users and systems

- The person using steg, who sees which pane needs them.
- Coding agents and other programs in steg's panes, which report their status.
- Scripts, and later Python plugins, which read status and its changes through the same API as the app.
- The engine bindings, `steg-sdk`, `steg-kernel`, `steg-server`, the `steg` CLI, `steg-ui` and `steg-app`.

The design describes what waiting and the bell look like. It was read from the export in the repository (`design/canvas/foundations.json`, "Status"), not from the live artifact, and the spec has to read the artifact itself (decision-10).

Not part of this intent: macOS notifications (R51, M3).

## Constraints

- A program that does not speak the protocol still shows running, finished and failed as it does today (R82).
- Nothing a program reports can end, freeze or delay a terminal, and the protocol's security rules hold (R49).
- The server decides what a tab shows and when a status ends, so the app and the CLI cannot disagree (doc-14, Status).
- Every status the app shows can be read through the CLI (doc-1, principles 1 and 3).
- Status drawing and motion do not break the frame budget of R19.
- Output arriving in a pane that is out of view shows nothing (doc-11, Out of scope).

## Open questions

### Q1: What is the command for promoting a status, and is it part of the protocol?

doc-11 leaves both open. Recommendation: a CLI command under the existing grammar (decision-4), carried by steg's own API and not added to OSC 7501, so that steg does not fork a protocol it does not own.

### Q2: Does running need a lifetime, for a program that stops reporting without exiting?

doc-11 and decision-7 leave it open. The published protocol answers it: working lasts until it is replaced or cleared, the process exits, or a new shell prompt begins, with no heartbeat. Recommendation: follow that, and add no timer.

### Q3: Should plain OSC 9;4 progress count too?

No requirement asks for it, and nobody has asked. The engine raises a progress event that steg discards. Recommendation: leave it out of this intent.

### Q4: Does Claude Code send OSC 7501 itself?

Not checked. If it does not, the outcomes above show nothing for it until something sends reports for it. Recommendation: check before the spec. If it does not, making it report belongs here, through the hook that `let-an-agent-drive-steg-unaided` installs. That intent leaves the reporting to this one, so this part waits for its hook.

### Q5: Does a bell replace the status it arrives over, or sit beside it?

doc-15 leaves it open. Recommendation: as doc-15 has it, the pane returns to what it had when the bell ends.

### Q6: Does another intent have to deliver the bell first?

A separate intent, `hear-that-a-program-rang`, has been proposed for carrying the bell event, and it is not on `main`. Recommendation: if it is opened and accepted, this intent's bell outcome builds on it; if not, this intent delivers the bell whole.
