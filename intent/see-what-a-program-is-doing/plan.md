---
kind: plan
---
# Plan: A program can say it is working, how far it has got, or that it needs an answer

## Files that change

- third_party/ghostty-vt-patched/src/terminal.rs
- third_party/ghostty-vt-patched/program-status.patch (new)
- third_party/README.md
- crates/sdk/src/status.rs
- crates/sdk/src/record.rs
- crates/sdk/src/tree_event.rs
- crates/sdk/src/lib.rs
- crates/sdk/src/description/methods/pane.rs
- crates/sdk/src/description/methods/tab.rs
- crates/sdk/src/description/methods/event.rs
- crates/sdk/src/description/methods/mod.rs
- crates/sdk/src/description/methods/nouns.rs
- crates/sdk/src/description/methods/tests.rs
- crates/sdk/src/description/methods/status.rs (new)
- crates/kernel/src/lib.rs
- crates/kernel/src/terminal.rs
- crates/kernel/src/records.rs (new)
- crates/kernel/src/pane.rs
- crates/kernel/src/tab.rs
- crates/kernel/src/tree.rs
- crates/server/src/pane.rs
- crates/server/src/dispatch/mod.rs
- crates/server/src/dispatch/pane.rs
- crates/server/src/dispatch/outcome.rs
- crates/server/src/dispatch/status.rs (new)
- crates/server/src/runtime/events.rs
- crates/server/src/runtime/input.rs
- crates/server/src/runtime/arrangement.rs
- crates/server/src/runtime/mod.rs
- crates/server/tests/events.rs
- crates/server/tests/terminal_replies.rs
- crates/server/tests/zsh.rs
- crates/server/tests/dispatch/main.rs
- crates/server/tests/dispatch/pane.rs
- crates/server/tests/dispatch/tab.rs
- crates/server/tests/dispatch/status.rs (new)
- crates/steg/tests/cli_send_and_watch.rs
- crates/steg/tests/cli_output_formats.rs
- crates/ui/src/atoms/status.rs
- crates/ui/src/atoms/flakes.rs (new)
- crates/ui/src/atoms/mod.rs
- crates/ui/src/molecules/pane_caption.rs
- crates/app/src/tabs.rs
- crates/app/src/caption.rs
- crates/app/src/status_motion.rs
- crates/app/src/palette.rs
- crates/app/src/window.rs
- crates/app/src/closing.rs
- crates/app/src/startup.rs
- crates/app/examples/capture_scenario/sampler.rs
- crates/app/scenarios/status-reports.toml (new)
- crates/app/scenarios/status-bell.toml (new)
- crates/app/scenarios/status-failure-flakes.toml (new)
- docs/spec/doc-2 - Spec-CLI.md
- docs/spec/doc-14 - Spec-wire-protocol.md
- docs/spec/doc-15 - Spec-domain.md

## Order of work

**What lands first.** This is M2 work; no decision record changes.

- Step 8 needs `move-through-scrollback-from-the-keyboard`'s prompt mark on `main` (`133;P` in `PS1`, with the engine's erase on resize and scroll on clear turned off).
- Step 9 needs `hear-that-a-program-rang` on `main` (plan in pull request 453).
- Step 12, if it has to add hook entries, needs `let-an-agent-drive-steg-unaided`'s hook (plan in pull request 472).

Steps 8 and 9 do not depend on each other or on 6 and 7: if one is blocked, build the next.

**One owner for what is shared.** The prompt mark is `move-through-scrollback-from-the-keyboard`'s: this plan reads it and adds no second one. The spec lets whichever is built first add it; this plan waits instead, so `PS1` and the resize protection are written once. `pane.bell`, `Terminal::take_bell`, `crates/server/src/bell.rs` and `PaneEvent::Bell` are `hear-that-a-program-rang`'s: step 9 reads that signal and adds no second path or limit. The hook's list of command lines (`claude/hook.rs`) is `let-an-agent-drive-steg-unaided`'s. `tab.changed` is `rename-tabs-and-sessions-in-the-window`'s; `tab.status_changed`, which doc-14 names and nothing sends today, is added here.

**What an older client or server gets (R39).** `PROTOCOL_VERSION` does not change, and `Status` keeps its three values and `Failed` its required `exit_code`. An app already built decodes the first tree with that enum, so a new value would stop it opening; this is why the spec design's optional `exit_code` is not taken. Waiting, the bell, progress and kind travel in a new defaulted field, `shown: Option<Shown>`, on `PaneRecord` and on `pane.status_changed`. `Shown` (in `status.rs`) is `{ state: running|waiting|finished|failed|bell, kind: Option<permission|question|auth>, progress: Option<u8>, exit_code: Option<i32> }`. `status` is what `Status` can say of the same pane with the bell left out: null while waiting and for a reported failure, which has no code. An older client therefore shows nothing for those, never a wrong state, and skips `tab.status_changed`. A newer client of an older server finds no `shown`, reads `status`, and gets the server's ordinary error for `status list`, `--promoted` and `unset --status`. `be-told-when-a-pane-needs-you` (plan in pull request 465) reads waiting, and a reported failure, from `shown` in its step 5.

### Step 1: A program is answered, and `steg status list` shows its reports
- delivers: R1, R16

- `third_party/ghostty-vt-patched/src/terminal.rs`: register `GHOSTTY_TERMINAL_OPT_PROGRAM_STATUS` as `Event::ProgramStatus` (state, kind, progress, `id`, `app`, `title`, `msg`, copied during the callback), and add `prompt_kind` to `SemanticPromptEvent` (step 8 needs it). Put the diff in `program-status.patch`, applied after `semantic-prompt.patch`, and update the patch notes and the re-verifying commands in `third_party/README.md`.
- `crates/kernel/src/terminal.rs`: `drain_events` queues reports, taken by a new `take_reports`; `is_reply_to_pass_on` also passes `ESC ] 7501 ; ?`, and nothing else new.
- `crates/kernel/src/records.rs` (new), pure: the plain store. A report makes or replaces the record of its `id`, and `clear` removes it (empty `id`: all, which is also what the engine sends on RIS). It keeps `state`, `kind` and `progress`; `title`, `msg` and `app` are not kept until step 2 strips them, so no program's text reaches a terminal from `main` before then.
- `crates/server/src/pane.rs`: the worker sends each report to the event thread as `PaneEvent::Reports`.
- `crates/kernel/src/pane.rs` and `tree.rs`: each pane holds its `Records`.
- `status.list` in `description/methods/status.rs` (new), a `status` entry in `nouns.rs`, `dispatch/status.rs` (new), and `StatusRecord` in `crates/sdk/src/record.rs` with `pane`, `id`, `state`, `kind`, `progress`, `app`, `title`, `msg`, `shown`. `shown` is false until step 4. It is the only shape that carries the text.
- doc-2 sections 3 and 8 gain `status list`.

A person can try: `printf '\e]7501;state=working:progress=40\a'` in a pane, then `steg status list`.

### Step 2: Records follow the published rules, carry their text clean, and a flood is bounded
- delivers: R2, R16, R19

- `records.rs`, time passed in: whole-record replacement, `clear` of an `id` and everything beneath it, `app` from the nearest ancestor, 256 records with the longest-unchanged dropped. `title`, `msg` and `app` are now kept, and on the way in it strips from `id`, `app`, `title` and `msg` every control, direction and invisible formatting character (a table in this file, no new dependency). The record types' `Debug` leaves the text out. It also has `compact(pending)`: a later report for an `id` replaces an earlier pending one and moves to the end, a `clear` removes what it covers, and pending ids are capped at 256.
- `crates/server/src/pane.rs`: the reports go as one batch: at once if none went in the last 100ms, else compacted and held until the 100ms end, with a deadline in `worker_loop` only while one is held. It is sent before `PaneEvent::Exited` and dropped on a restart. This bounds the unbounded channel under a flood.

A person can try: report a `title` and a `msg`, then `steg status list`.

Before the pull request, one measurement, written on it: a flood of reports beside a `cat` pane, the echo and Ctrl-C times, with the helper `hear-that-a-program-rang` step 1 adds to `cli_send_and_watch.rs` (add it here if that has not landed).

### Step 3: What Claude Code reports is recorded

Groundwork for step 12, and the trial C5 asks for, made early. No code, and a task of its own: run the installed Claude Code in a pane of a build with step 1, have it ask for permission, and record on the pull request `steg status list` before, during and after, with its version. This decides step 12.

### Step 4: The server decides what a pane shows, and the CLI and a watch say it
- delivers: R3, R5, R6, R17, R20

- `records.rs` and `pane.rs`: one pure function from the records, steg's own status and (from step 9) the bell to `Shown`. The order within a pane is waiting, failed, bell, running, finished. steg's own running is left out while there is a waiting, running or idle record. Among records in the shown state the last updated gives kind and progress. A pane's tick for ranking moves when its state changes, not on each progress report, so two running panes do not swap the ring ten times a second.
- Restart drops every record; the program ending drops running, waiting and idle and keeps finished and failed. Nothing else in this step ends waiting.
- `crates/server/src/runtime/events.rs`: one helper reads what a pane shows before and after a change and emits `pane.status_changed` (with `status` and `shown`) only if it changed. Reports, marks, input and expiry all go through it. After `pane.exited`, a pane with records also gets `pane.status_changed`.
- `dispatch/pane.rs` fills `shown` in `record_for` (so `pane show`, `pane list` and the first tree of `event watch`). `description/methods/pane.rs` and `event.rs` describe the field and the event.
- doc-14 (the `pane.status_changed` row, `shown`) and doc-15 (status, several records in a pane).

A person can try: `steg event watch --all` beside `printf '\e]7501;state=blocked:kind=question\a'`.

### Step 5: A tab's ring follows what its panes show, and a pane sends at most ten status events a second
- delivers: R12, R17, R21

- `crates/kernel/src/tab.rs`: `rank` orders waiting, failed, bell, finished, running; ties go to the newer.
- `events.rs`: step 4's helper also reads what the tab shows and emits `tab.status_changed` (`tab`, `shown_status`) only if the ring's pane changed. `arrangement.rs` sends it when a close or a move changes a tab's ring. `tab show` keeps `shown_status`; `description/methods/tab.rs` and `event.rs` describe the event.
- R21: the helper holds the limit, so reports, typed-command marks and tab events share one budget for each pane. One change may emit two events (`pane.status_changed` and `tab.status_changed`), so the helper lets at most one change of a pane through in 200ms: at most ten events in any second. A later change inside that time is held, and when it ends the helper compares what was last sent with what the pane and tab then show and sends the difference, so the last state is always sent. The held deadline joins `next_status_deadline`, and a closed pane's is dropped.

A person can try: `steg event watch --all` beside a loop that prints `133;C` and `133;D` marks.

### Step 6: The window shows waiting and progress
- delivers: R4, R15

- `crates/app/src/tabs.rs`: `ring` takes `Shown` (falling back to `status`): waiting is `Status::Blocked`, known progress `Running { progress }`, no progress `RunningUnknown`, and waiting with no progress `Blocked { progress: 100.0 }`. C7 says the design does not draw that; `Status.dc.html` (artifact version `1798168242-fe7a`, read for this plan) has both shapes captioned "waiting, progress unknown", full, which is the same picture.
- `caption.rs` applies `shown` from the event and clears it on `pane.exited`; `window.rs` applies `tab.status_changed` to its tabs; `status_motion.rs` keys the 200ms fade on the state, not on progress; `startup.rs` and `closing.rs` follow the record.
- `palette.rs`: "Needs you" lists waiting panes of every session, then failed ones, without the current pane.
- Check the ring and bar atoms in `crates/ui/src/atoms/status.rs` against `Status.dc.html` for amber with pause bars, the six sections, the one shake and Reduce Motion, and correct what differs.
- `status-reports.toml` (new) captures waiting, progress and failed, on a tab and on a pane header.

A person can try: report `working` with progress, then `blocked`, in a tab behind the shown one; open the palette.

### Step 7: Finished and failed stop showing when the person deals with them
- delivers: R9, R10

- `records.rs`: a finished or failed record has a dismissed mark and, when finished, a 10-minute deadline. Dismissed records stay listed, with `shown` false; a new report for the `id` shows again. Waiting and running are never dismissed.
- `tree.rs`: `note_input`, `acknowledge_pane`, `next_status_deadline` and `expire_statuses` cover the records. `runtime/input.rs` and `events.rs` use step 4's helper.
- `pane unset --status` in `description/methods/pane.rs` and `dispatch/pane.rs` calls `Tree::acknowledge_pane`, which nothing in the server calls today.
- `window.rs`: a press in a pane whose `shown` is finished, failed or bell sends `pane.unset` with `status`, besides what the press already does. Clicking a tab, or a notification, sends nothing.

A person can try: fail a command, click the pane.

### Step 8: A new shell prompt ends what was running or waiting
- delivers: R7, R8

Needs the prompt mark on `main`. `crates/kernel/src/terminal.rs` queues a primary prompt start into the same ordered queue as the reports (not continuation, secondary or right prompts), and `records.rs` drops running, waiting and idle there, keeping finished and failed. `compact` drops the pending records the prompt would end. `zshenv` is not changed: `crates/server/tests/zsh.rs` proves the mark that is there reaches this in a stock zsh.

A person can try: `printf '\e]7501;state=blocked\a'` at a stock zsh prompt, then Return.

### Step 9: A bell shows, and ends after 30 seconds or a key or click
- delivers: R11, R13

Needs `pane.bell` on `main`. In the `PaneEvent::Bell` arm of `events.rs`, `Tree::note_bell(pane, now)` sets the pane's bell to end 30 seconds on (each ring sets it again), before the event goes out, through step 4's helper. A key press, a click and `unset --status` end it; its deadline joins `next_status_deadline`. Waiting and failed are not covered by it. In `status.rs` add the bell's ring (amber ring, small bell that swings once, as `Status.dc.html` draws; the atom's note that the design has none is wrong) and check the full amber bar with the bell in its middle; with Reduce Motion neither moves. `tabs.rs` maps `bell`; `status-bell.toml` (new) captures it. This completes R13. doc-15's bell question is answered in its text.

A person can try: `sleep 2; printf '\a'` in a pane, then look at another tab.

### Step 10: A pane's status can be given its tab's ring
- delivers: R18

`promoted` on `pane set` and `pane unset`; with no target the existing default is the caller's pane. `crates/kernel/src/pane.rs` holds the tick it was promoted at; `Tab::shown_status` gives the latest promoted pane that shows something, unless another pane is waiting or has failed, and then the ordinary order. Setting it clears the others in the tab; after a move the latest wins. Nothing is saved, so a restored pane is not promoted. doc-2 sections 5 and 8 gain the flag.

A person can try: `steg pane set --promoted` in a split, with the other pane finished.

### Step 11: The failure flakes, the bell's wave and the roll-out
- delivers: R14

As the script in `Status.dc.html` has them: flakes for 10 seconds from where a failed bar stopped, tumbling, bouncing and piling on the header's bottom edge, each lying 2 to 6 seconds (`atoms/flakes.rs`, new); the wave running out from the bell (`wavePath`); the bar rolling out of the ring when a pane comes into view and back when its status clears (`pane_caption.rs`, `status_motion.rs`; the rule is on `Organisms.dc.html`, "Status in and out of view", which the task reads first). None of them with Reduce Motion. `status-failure-flakes.toml` (new) captures them.

Measure for R19: `sampler.rs` prints how long each frame's draw takes, without the read-back. Record the 95th percentile on the pull request for several panes moving, with each of the three on and off, in a release build, against doc-9 R19's 12ms. One is left out only if its figures show it breaks that, and the figures are the measurement R14 asks for.

A person can try: fail a command in the shown pane and type while the flakes fall.

### Step 12: Claude Code's permission question shows as waiting
- delivers: R22

Waits on C5, which step 3's trial answers. If Claude Code reported `blocked` on its own, this is the trial repeated on the finished window, with a capture on the pull request, and no code. If it did not, stop and tell the owner: R22 is then met by entries added to `let-an-agent-drive-steg-unaided`'s hook, which has to be on `main`, and this plan is amended first with the hook events and files, read from Claude Code's hook documentation at that time. Nothing is guessed here.

## Risks

- **Riskiest: step 4.** One function now decides what every pane and tab shows, over today's typed-command status; R5 is held by the existing assertions passing unchanged.
- C5: R22 rests on strings in a program, not a run. Step 3 finds out early.
- C1: any program in a pane can run `steg status list`. The text is only there and never stored; narrowing it is the owner's call.
- C2: printed text can claim any status, and a printed prompt mark can end a true waiting one. Nothing it does types or moves anything.
- C3: waiting and failed are not covered by a bell, as R11 requires.
- C4: two running panes follow decision-7 (newest), not the design (least far along). If the owner wants the design's rule, that is a pull request holding only a decision record that amends decision-7 point 3, and then a change to R12. It is not written here and nothing waits on it.
- C6: with no prompt mark (other shells, `ssh`) waiting stays until the pane closes or `reset`. No way to dismiss it is added.
- C8: the limit is one constant, the 200ms in `crates/server/src/runtime/events.rs`; step 2's 100ms batch in `pane.rs` only bounds the channel. A report can reach `status list` 100ms late, and a change can reach a watch 200ms after the batch.
- The limit also holds typed-command status: a command that ends within 200ms of starting is told finished up to 200ms late.
- C9: a finished record can be dismissed by a key while a running one hides it. It stays listed.
- A prompt drawn again (Ctrl-L, `reset-prompt`, a resize) carries the mark again, so it also drops records reported by a background job while the shell sat at its prompt. The engine cannot tell a redraw from a new prompt.
- The vendored engine patch grows; a later `ghostty-vt` upgrade has one more diff to carry.
- A change to `PaneRecord` touches many test constructions in the app and server; `window.rs` is shared with most app work, so build one step at a time on a fresh `main`.

## Proof

Run with `just test`, then `just check`.

- R1: `crates/server/tests/terminal_replies.rs`: the query answered with BEL and with `ESC \`, each ended the same way; a report and a clear write nothing back.
- R2: unit tests in `records.rs` for replacement, `id` subtrees, `app` from an ancestor, the 257th record; in `terminal.rs`, invalid sequences (unknown state, over each size limit, bad `id`) queue nothing, RIS queues a clear of all, DECSTR and the alternate screen queue none.
- R3: unit tests of the pure function over each pair of states, running over finished, the last updated giving progress, idle showing nothing, typed running hidden under a waiting record.
- R4: unit tests in `tabs.rs` and `caption.rs` for known and unknown progress; the `status-reports` capture.
- R5: the existing status tests in the kernel, server, app and `zsh.rs` pass with their assertions unchanged; only record constructions gain `shown`.
- R6: kernel tests: waiting survives 24 hours, input, `acknowledge_pane`, focus changes and a bell, and ends on replace, clear, exit, restart, RIS and (step 8) a prompt.
- R7: `records.rs` for primary against continuation and secondary prompts and for the program ending; restart drops all.
- R8: `zsh.rs`: in a stock zsh a waiting record ends at the next prompt, the screen's text equals a run without reports, and a resize removes none.
- R9: kernel tests with time passed in: 599 and 600 seconds, key dismisses finished and failed, the record still listed; a tab focus changes nothing.
- R10: `dispatch/pane.rs` for `unset --status`; a `window.rs` test that a press sends it for finished, failed and bell and not for waiting.
- R11: kernel tests: 29 and 30 seconds, a second ring, key and click; no cover over waiting or failed; `events.rs` for the event order.
- R12: `tab.rs` unit tests for the order and ties; `dispatch/tab.rs` for the ring after a close and a move.
- R13: unit tests in `status.rs` for the bell ring, swing, shake and fade, still with Reduce Motion; the captures, compared by eye with `Status.dc.html` on the pull request; by a person for motion, with a recording.
- R14: recordings of the three, or the draw times for any left out.
- R15: `palette.rs` tests: waiting before failed, across sessions, current pane not listed.
- R16: `dispatch/status.rs` for every column across panes; `cli_output_formats.rs` with and without `--json`.
- R17: `crates/server/tests/events.rs`: each state reaches `pane.status_changed` and `tab.status_changed`; `pane show` and `tab show` agree. A test decodes a waiting and a reported-failed record with the old `status` enum (R39).
- R18: `tab.rs` and `dispatch/pane.rs`: promoted over running, not over waiting or failed, replaced by another, no status no effect; with no target from inside a pane.
- R19: a test that a marked string with U+202E, U+200B and controls in `title`, `msg` and `app` comes out of `status list` clean, and appears in no event, pane record, tab record or `Debug` output.
- R20: a server test: after reports and bells, the program read nothing, the current pane and tab are the same and no client was asked to show a session.
- R21: `cli_send_and_watch.rs`, two floods of 5 seconds with a watch reading, one of reports that change the tab's ring and one of printed `133;C` and `133;D` marks: counting `pane.status_changed` and `tab.status_changed` together, no more than ten status events a second and two besides, the last state seen, the watch still connected, and the other pane's echo within 1 second.
- R22: by a person, a real Claude Code permission question shows waiting on the pane and the tab, recorded on the pull request with the version.
