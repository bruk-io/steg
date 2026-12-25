---
kind: spec
---
# Spec: A program can say it is working, how far it has got, or that it needs an answer

In this spec a report is one OSC 7501 sequence, and a record is what a pane keeps under one report `id`. The protocol is as Superlogical publishes it (`https://www.superlogical.com/rex/docs/build/program-status`, read on 2026-12-25). "Waiting" is its `blocked`, "finished" its `done`, "failed" its `error` and "running" its `working`. "The design" is the artifact of decision-10, version `1798168242-fe7a`, read on 2026-12-25.

## Requirements

### R1: A program that asks whether steg takes status reports is told yes

A pane answers `OSC 7501 ; ?` with the protocol's reply, ended as the query was ended. It writes nothing else back to a program because of a report or a record.

### R2: A valid report makes, replaces or clears a record in its pane, and an invalid one changes nothing

Keys, states, kinds, size limits, whole-record replacement, the `id` hierarchy, `clear`, and `app` taken from the nearest ancestor are as published. A pane keeps up to 256 records; a new one beyond that removes the one updated longest ago. A full reset (RIS) removes every record; a soft reset and a change of screen remove none.

### R3: A pane with records shows the most pressing of them

Among one pane's records the order is waiting, failed, running, finished, so that a record still running is not hidden by one that has finished (a bell: R11; C9). Where several records are in the state shown, the one updated last gives the progress and kind. `idle` shows nothing. While a pane has a waiting, running or idle record, the "running" that steg works out by itself (R82) is not shown for it, so a waiting pane does not look as if it is running.

### R4: A running or waiting report with progress shows that progress

On the pane's header and, when the pane gives its tab the ring, on the tab. A report without progress shows the unknown form.

### R5: A pane that reports nothing shows running, finished and failed as it does today

### R6: Waiting ends only when the program says so or is gone

It ends when the program replaces or clears the record, when the pane's program exits or is started again, when a new shell prompt begins, or on a full reset. No timer, key press, click, focus change or `pane unset --status` ends it. An answer typed by the person ends it when the program reports what it does next.

### R7: The end of a program or a new shell prompt drops running, waiting and idle records, and keeps finished and failed ones

A continuation or secondary prompt is not a new prompt. Starting an ended pane's program again drops every record.

### R8: In a stock zsh, steg learns of each new prompt, and doing so changes nothing a pane shows and erases nothing

No line is added, and a change of the pane's size removes no text on account of the mark.

### R9: A reported finished or failed status stops showing by R83's rules, and its record stays listed

Finished stops showing on a key press or click in the pane, or after 10 minutes. Failed stops showing on a key press or click, never on a timer. Opening a tab clears nothing. The record stays until the program replaces or clears it, or R2 or R7 removes it.

### R10: A click in a pane, or `steg pane unset --status`, ends what that pane shows of finished, failed or a bell

doc-14 and doc-2 already say this, and neither is built.

### R11: A bell shows on its pane and ends after 30 seconds, or sooner on a key press or click there

Each further ring starts the 30 seconds again. When it ends the pane shows what it would have shown without it. A pane that is waiting or has failed goes on showing that while it rings (C3).

The `pane.bell` event, and its limit of one a second for each pane, are `hear-that-a-program-rang.R1` and `R4` (pull request #435), which is merged first. This replaces that spec's R9: the `- replaces:` line is added to this requirement once that spec is on `main`, and before this one is merged, since `asdlc document check` refuses the reference until then. What R9 keeps still holds: the other events, and a watch with no `--for`, behave as before apart from including `pane.bell`, and a bell changes no pane's or tab's label. What ends is that a bell changes no status or record and draws nothing.

### R12: A tab shows one ring, for the most pressing of its panes, and the next when that one ends

The order is waiting, failed, bell, finished, running. Between two panes in the same state the newer wins, running panes included, as decision-7 point 3 has it (C4). The selected tab shows no ring, and a session never shows one.

### R13: Waiting, progress and the bell are drawn and move as the design has them

Ring and bar: amber with pause bars for waiting; the six-section ring and ramp bar for known progress; a bell in an amber ring that swings once, and a full amber bar with the bell in its middle. A change of status fades in over 200ms; a failure turns red at once and its ring shakes once. With Reduce Motion on nothing moves. Finished and failed look as they do now. (Design: `Status.dc.html`; `Tokens.dc.html`, the status rules.)

### R14: The failure flakes, the bell's wave and the roll-out are drawn as the design has them, or each one left out has a measurement showing it breaks R19

### R15: The palette lists waiting panes of every session first under "Needs you", then failed ones

The pane the window is in is not listed there, as now.

### R16: `steg status list` lists every pane's records

Each row gives the pane, `id`, state, kind, progress, `app`, `title`, `msg` and whether the pane is showing it. An API method gives the same to any client.

### R17: Every status the app shows on a pane or a tab can be read with the CLI, and a watch is told when it changes

`pane show`, `pane list` and `pane.status_changed` give what a pane shows: running, waiting (with its kind), finished, failed or bell, and the progress if any. `tab show` and `tab.status_changed` give the pane that has the tab's ring.

### R18: `steg pane set --promoted` gives a pane's status the tab's ring, and `steg pane unset --promoted` takes it back

With no target it is the caller's own pane. While another pane in the tab is waiting or has failed, the ring follows R12. A tab has at most one promoted pane, and promoting another replaces it. Promotion lasts until it is unset, the pane closes or the server stops: a restored pane is not promoted, since `restore-layout-after-restart.R3` (pull request #450) keeps no status and this adds nothing to what it saves. A promoted pane with no status changes nothing.

### R19: Text from a report reaches a client only from the listing of R16, with no control, direction or invisible formatting characters

`title`, `msg` and `app` are in no event and no pane or tab record. They are kept in memory only, and written to no file or log.

### R20: A status never types into a pane, moves focus or changes which session a window shows

### R21: A program that reports without stopping does not hold up typing or output, or get a client that keeps reading disconnected

One pane sends at most ten status events in a second, and its last state is always sent.

### R22: When Claude Code in a steg pane asks the person for permission, the pane shows waiting

## Design

**Where things stand.** `Status` (`crates/sdk/src/status.rs`) has `Running`, `Finished` and `Failed { exit_code }`. The engine already parses OSC 7501, checks the limits and offers a callback (`third_party/ghostty/src/terminal/osc/parsers/program_status.zig`, `third_party/ghostty/include/ghostty/vt/terminal.h`), and the `ghostty-vt-sys` bindings have it. The wrapper in `third_party/ghostty-vt-patched/src/terminal.rs` does not register it. The engine answers the query only while a callback is set, and the kernel's `is_reply_to_pass_on` (`crates/kernel/src/terminal.rs`) would drop the answer, so both change for R1.

**Records and what shows.**
- `third_party/ghostty-vt-patched/src/terminal.rs` queues a report as an event.
- `crates/kernel/src/terminal.rs` passes it on, with the new-prompt mark it drops today (the engine reports `133;A`, `N` and `P` alike, with the kind of prompt).
- `crates/kernel/src/pane.rs` keeps the records beside today's status, and works out what the pane shows: the most pressing of the reported records still showing, steg's own finished or failed, and the bell. Storing, stripping the text (R19) and the 256 cap are here.
- `crates/kernel/src/tab.rs` ranks panes for R12 and R18.

The record and the showing are separate: ending the showing (R9) does not remove the record.

**The shell.** `crates/server/src/zsh/zshenv` sends `133;P` from `_steg_precmd`, before its early return. `move-through-scrollback-from-the-keyboard`'s spec (pull request #444, not merged) asks for the same mark and the same protection on a resize; whichever is built first adds both. `A` is not used, since the engine starts a new line for it.

**Bell.** `hear-that-a-program-rang`'s spec (pull request #435, not merged) carries the bell from the kernel to the server. It merges first and owns `pane.bell` and its limit; the status is built on that signal. It says a bell changes no status and draws nothing; R11 and R13 end that.

**API and CLI.**
- `crates/sdk/src/status.rs` and `record.rs` gain waiting and bell, progress and kind. A reported failure has no exit code, so `Failed`'s becomes optional. This changes what travels, so R39 applies and the plan says what an older client gets.
- `crates/sdk/src/description/methods/` gains the `status.list` method, and `pane.set` and `pane.unset` gain `promoted`; `pane.unset` gains `status`. The CLI is generated from these.
- `crates/server/src/runtime/events.rs` owns the lifetimes and the event limit; `crates/server/src/dispatch/pane.rs` the new flags. `Tree::acknowledge_pane` exists and nothing in the server calls it.

**Window.** `crates/ui/src/atoms/status.rs` has waiting, progress and the bell bar; its ring has no bell form, though `Status.dc.html` draws one, and its flakes are not built. `crates/app/src/tabs.rs`, `caption.rs`, `status_motion.rs` and `palette.rs` map the new values. The app sends `pane.unset` with `status` on a click.

**What this changes in accepted documents.** No requirement in `docs/spec` is ended. R11 ends `hear-that-a-program-rang.R9`, whose `replaces` line waits for that spec to be on `main`. R49, R52 (listing) and R84 are met, and R50, R82 and R83 extended to their second release. It narrows nothing in `a-window-to-work-in.R24` for a command that reports nothing; one that reports shows what it says (R3). It does what that spec's C-palette left for later. It answers doc-11's two open questions and doc-15's one on the bell. doc-2 needs `status list` and `--promoted` written in its command tables, and doc-14 and doc-15 their status sections brought up to date.

**Decision records.** None is changed here. The design's order among running panes would need decision-7 changed first (C4). Its two "still open" points are answered here. decision-3's table says the engine does not report OSC 7501; that was a finding on its date, which the vendored engine has overtaken.

**Not included.** macOS notifications (`be-told-when-a-pane-needs-you`) and OSC 9;4.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| A program that does not speak the protocol still shows running, finished and failed as it does today (R82). | R5 |
| Nothing a program reports can end, freeze or delay a terminal, and the protocol's security rules hold (R49). | R1, R2, R19, R20, R21; C1 and C2 say what is left to the owner |
| The server decides what a tab shows and when a status ends, so the app and the CLI cannot disagree (doc-14, Status). | R9, R10, R12, R18; the design puts records, lifetimes and ranking in the kernel and server |
| Every status the app shows can be read through the CLI (doc-1, principles 1 and 3). | R16, R17 |
| Status drawing and motion do not break the frame budget of R19. | R14; the plan measures R13's drawing against doc-9 R19 |
| Output arriving in a pane that is out of view shows nothing (doc-11, Out of scope). | Only a report, a prompt mark, a bell or an exit changes a status (R2, R7, R11) |

## Open questions from intent

### Q1: What is the command for promoting a status, and is it part of the protocol?
- answer: answered

`steg pane set --promoted` and `unset --promoted` (R18), by steg's own API and not OSC 7501, as doc-2 has a property as a flag of `set` and `unset`. This takes the intent's recommendation; the owner has not confirmed it. The design says nothing of promotion.

### Q2: Does running need a lifetime, for a program that stops reporting without exiting?
- answer: answered

No timer (R6, R7), as the published protocol has no heartbeat. This takes the intent's recommendation; the owner has not confirmed it.

### Q3: Should plain OSC 9;4 progress count too?
- answer: answered

Not in this intent. This takes the intent's recommendation; the owner has not confirmed it.

### Q4: Does Claude Code send OSC 7501 itself?
- answer: answered

From the installed program, Claude Code 2.1.358 on this Mac: it holds a probe that sends `OSC 7501 ; ?`, and a report that clears its status. So it appears to report on its own once a terminal answers (R1), and no reporting is added to the hook. Which states it reports, and what else it needs from a terminal first, were not observed. See C5.

### Q5: Does a bell replace the status it arrives over, or sit beside it?
- answer: answered

The pane returns to what it had (R11), taking the intent's recommendation, which the owner has not confirmed. It departs from it for waiting and failed, which the bell does not cover (C3).

### Q6: Does another intent have to deliver the bell first?
- answer: answered

`hear-that-a-program-rang` is now on `main`, so by the intent's own rule this builds on it. Its spec is pull request #435, not merged.

## Areas of concern

### C1: Any program in a pane can read what another pane's program reported
- owner: Bruk Habtu

The protocol says there is no way to read records. That holds for escape sequences, but R52 and the intent ask for a CLI listing, and a program in a pane can run it. A message may name a command, a path or a secret. Such a program can already run `pane capture`, which reads more. The safest behaviour is required meanwhile: the text comes only from the listing and is never stored (R19). Proposed: keep the listing with its text. If the owner wants less, the listing drops `title` and `msg`, or panes are refused it.

### C2: Anything printed in a pane can claim to be waiting, finished or failed
- owner: Bruk Habtu

A printed file or a remote host can send a report. It can make a pane look as if it needs the person, or fill "Needs you", and with `be-told-when-a-pane-needs-you` raise a notification. The protocol accepts this. Meanwhile a status only shows: it types nothing and moves nothing (R20). The same is true of a printed prompt mark, which can drop a true waiting status (R7).

### C3: A bell over a waiting or failed pane
- owner: Bruk Habtu

doc-15 says the bell can arrive in any state and the pane then returns to what it had, and calls replace-or-beside open. An agent that rings as it asks would show a bell for 30 seconds and drop out of "Needs you" if the bell replaced the status. Proposed, and required by R11: waiting and failed are not covered, as they rank above the bell in decision-7's order.

### C4: decision-7 and the design order two running panes differently
- owner: Bruk Habtu

decision-7 point 3 says "how pressing, then newest". The design says the ring shows the running pane least far along, and unknown if any is unknown. Both cannot hold for two running panes. R12 follows decision-7, which is in force, so it departs from the design here. To take the design's rule, a pull request holding only a record that amends decision-7 is merged, and R12 is then changed.

### C5: Claude Code may not report what R22 needs
- owner: Bruk Habtu

Q4 rests on strings read in the program, not on a run. The plan runs it early. If Claude Code does not report a permission question, R22 is met by adding reports to the hook of `let-an-agent-drive-steg-unaided` (pull request #437, not merged), which then has to be built first.

### C6: Waiting can stay after it stopped being true
- owner: Bruk Habtu

With no timer, a program that stops waiting and says nothing stays waiting until it exits or a prompt begins. In a shell other than steg's zsh, or over `ssh`, no prompt mark may arrive. Nothing is lost by it, and closing the pane or `reset` ends it. Proposed: accept, and add a way to dismiss it only if it is met in use.

### C7: The design does not draw waiting without progress
- owner: Bruk Habtu

A waiting report may carry no progress, and the design shows the waiting arc only stopped at where the task had got to. Proposed: draw it full, as steg draws a failed command with no progress today (`crates/app/src/tabs.rs`). It is not the design's.

### C8: The limit of ten events a second is new
- owner: Bruk Habtu

Nothing accepted gives a figure for R21. Proposed: ten, which still shows progress moving.

### C9: The order among one pane's own records is new
- owner: Bruk Habtu

decision-7 and doc-15 speak of one status for each pane, and neither covers several records in one. R3 puts running above finished, so that a deploy with one region done and another at 40% shows the progress, and keeps failed above running. It follows that a finished record is not seen while another in its pane runs, and may stop showing (R9) without having been seen. The listing (R16) still has it.
