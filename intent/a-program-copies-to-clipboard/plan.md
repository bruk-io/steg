---
kind: plan
---
# Plan: A program in a pane can copy to the Mac clipboard

## Files that change

- crates/kernel/src/terminal.rs
- crates/sdk/src/description/methods/event.rs
- crates/sdk/src/description/methods/shared.rs
- crates/sdk/src/description/methods/tests.rs
- crates/sdk/src/tree_event.rs
- crates/sdk/src/wire/connection.rs
- crates/server/src/pane.rs
- crates/server/src/lib.rs
- crates/server/tests/events.rs
- crates/server/src/outbound.rs
- crates/server/src/runtime/events.rs
- crates/server/tests/program_copy.rs (new)
- crates/app/src/window.rs
- crates/app/src/caption.rs
- crates/app/scenarios/program-copies.toml (new)

## Order of work

Land first: the current conformance fixes, as the intent's constraint says. No other intent and no decision-record change has to come before this one.

The order puts the guards in before the path they guard, so no merged step lets a copy panic the server or disconnect the window. A person can try the feature after step 3.

### Step 1: The kernel keeps what a program asked to copy
- delivers: R2, R7

In `crates/kernel/src/terminal.rs`, `Terminal` gains one waiting copy and `take_copy`, beside `take_replies` and `take_command_marks`. `drain_events` handles `Event::ClipboardWrite`: it takes the `text/plain` contents when they are valid UTF-8 and not empty, whatever the destination, and replaces whatever was waiting. Anything else leaves the waiting value alone. `start_again` clears it. `Terminal` derives `Debug`, so hold the text in a small type whose `Debug` prints only its length. `is_reply_to_pass_on` does not change.

Tests in the same file: OSC 52 naming `c`, `s`, `p` and none; line breaks, tabs, non-ASCII and leading and trailing blanks kept; an empty request, bad base64 and bad UTF-8 give nothing; two copies give the later one; `start_again` gives nothing. `a_question_about_what_steg_does_not_do_is_not_answered` gains an OSC 5522 question, and asserts that a question leaves nothing to take.

### Step 2: The server sends a copy to the clients viewing the session
- delivers: R3, R4, R8, R10, R11

**The sdk.** `pane.copied`, with `pane` and `text`, joins the description (`description/methods/event.rs`) and `TreeEvent` (`tree_event.rs`, as `PaneCopied`), with the lists of events tested in both (`description/methods/tests.rs` and the table test in `tree_event.rs`). Its summary says that only a client viewing the pane's session is sent it. `wire/connection.rs` gains `try_emit_event`, which gives nothing for an event over `MAX_PAYLOAD` as encoded; `emit_event` keeps its behaviour. The protocol version does not change; the API's version goes to 1.6, which every addition to the description raises (`description/methods/shared.rs`). In the app, the matches in `window.rs` (`note_rerun` and the one that decides whether to follow a tab) and in `caption.rs` gain the variant and do nothing with it.

**The pane's worker** (`crates/server/src/pane.rs`). After `terminal.write` in the `PaneCommand::PtyBytes` arm, `take_copy` goes into a slot the worker shares with the event thread, one for each pane, and a `PaneEvent::Copied` carrying the pane and the slot is sent only when the slot was empty. A program that copies without stopping so puts at most one event, and one text, for each pane on the unbounded channel. The slot's `Debug` prints no text, and two are equal when they are the same slot, which keeps `PaneEvent`'s derives.

**Who is sent it** (`crates/server/src/runtime/events.rs`). `apply_event_locked` empties the slot and calls one new function, `send_copy`. A client is sent the copy when `Tree::clients_viewing` for the pane's session names it and its subscriber's filter matches. It encodes once with `try_emit_event` and drops the text otherwise. `send_copy` is the only place that decides who receives a copy. The specs that narrow R3 change it and do not add a second test elsewhere (see Risks).

**The queue** (`crates/server/src/outbound.rs`). `Queues` gains one waiting copy, set by a new `Outbound::set_copy`, which replaces any waiting one. `pop_next` gives it after the control queue and before any data stream, with one limit: after it has given a copy, one waiting data frame goes out before the next copy (a flag in `Queues`, cleared when a data frame is given; with no data waiting the copy goes at once). Without this a program that keeps copying large text to a client that is reading would refill the slot after every write, and no screen update, the echo of typing among them, would ever be sent (R10). It does not count towards `CONTROL_CAP` and never shuts a client down.

Tests: unit tests in `outbound.rs` (order, replacement, a full control queue, and a slot refilled after every pop while data frames wait, which must all drain) and in `runtime/events.rs` (a viewer, a subscriber that views nothing, one viewing another session, a filtered one), and socket tests in `crates/server/tests/program_copy.rs`, described under Proof. The test program waits for a line of input before it copies, so that the client is attached first.

### Step 3: The window writes the copy to the clipboard
- delivers: R1, R5, R6, R9

In `apply_client_event` (`crates/app/src/window.rs`), the `ClientEvent::Tree` arm passes `PaneCopied`'s text to `cx.write_to_clipboard`, the call `Action::Copy` uses, in one small method of its own. It does so in every phase and does not check the pane against those drawn. It asks for no repaint. No setting, palette row or drawing is added.

Add a `gpui::test` in `window.rs` and the scenario `crates/app/scenarios/program-copies.toml`: a program prints an OSC 52 sequence whose text has two lines and characters outside ASCII, then echoes what it is sent, as `select-text.toml` does; the scenario presses `cmd-v`. Run it with `just capture-scenario program-copies`.

After this step Bruk can try it in the real window.

## Risks

- **Step 2 is the riskiest.** It adds the first event that only some subscribers get, and a second kind of waiting frame in the writer. A mistake there leaks copied text to `steg event watch --all`, or loses control frames' order.
- The app attaches the panes of a new tab or session before it detaches the old ones (`switch_tab`, `drop_panes`). While it switches sessions it views both, so a copy from either can arrive in that moment. A tab switch stays inside one session, so R3 is not affected there.
- The text must not be printed by a `Debug` of `Terminal` or `PaneEvent`. `TreeEvent` also derives `Debug`; do not add a log of one.
- An OSC 5522 write may hold up to 64 MiB in the engine before it arrives; `try_emit_event` drops what cannot be sent (R8).
- C2: any printed bytes can replace the clipboard. The plan builds R5 and R6 as written. The off switch is its own intent, `turn-off-programs-copying-to-the-clipboard`, built after this one.
- Shared with later specs, each built after this one: `turn-off-programs-copying-to-the-clipboard` adds its setting check in `send_copy` and its emptying of the waiting copy in `Outbound`; `open-more-than-one-window` (R16), `bring-work-in-front-of-the-person` (R9) and `work-in-sessions-on-another-mac` (R24) narrow which copies are written. `copy-a-wrapped-line-as-one-line` replaces R9 with its R10; if it merges first, read step 3's R9 as that. `hear-that-a-program-rang` changes the same three files (`terminal.rs`, `pane.rs`, `events.rs`), so build one after the other.
- C1: the five unconfirmed answers are built as the spec has them.
- C3: doc-14 and the event list in doc-8 R38 will be out of date. A separate documents-only pull request updates them after step 3. It is not part of these steps, and no decision record changes.
- C4 and C5 are left as proposed: DA1 is unchanged, a request naming several destinations is dropped by the engine, and tmux needs `set-clipboard on`.

## Proof

- R1: kernel tests in `terminal.rs` for the exact text and each destination; the `gpui::test` in `window.rs` reads the test clipboard after a `PaneCopied`; the stills of `just capture-scenario program-copies` show both lines and the non-ASCII characters pasted back.
- R2: `a_question_about_what_steg_does_not_do_is_not_answered` with the OSC 52 `?` and OSC 5522 questions passes; the diff adds no method and no field that carries a clipboard to the server.
- R3: `program_copy.rs`: a copy from a pane that is not current, and from a pane in another tab, reaches a client viewing the session; one from another session does not.
- R4: `program_copy.rs`: a copy made with no client attached reaches no client that attaches afterwards.
- R5: the `gpui::test` in `window.rs` shows a `PaneCopied` notifies no repaint; the scenario's stills show no prompt or mark.
- R6: `steg setting list` prints only what it did before; the diff does not touch `crates/sdk/src/setting.rs` or the palette.
- R7: kernel tests for an empty request, bad base64 and bad UTF-8.
- R8: `program_copy.rs`: 1 MiB of control characters arrives byte for byte; an event too large for a frame is not sent, the server keeps running and the client stays connected.
- R9: the existing selection tests and `just capture-scenario select-text` are unchanged; in `program-copies`, `cmd-v` pastes the program's text.
- R10: `outbound.rs` unit tests that many `set_copy` calls leave one, the last, with the connection open, and that data still drains while the slot is refilled after every pop; `program_copy.rs`: a program copies thousands of times while the client does not read, then the client is still connected, the last copy it receives is the last made, and input typed into the pane is echoed; and a second case where the client reads all through the flood, types while it runs, and receives the echo within a bound.
- R11: `program_copy.rs`: a client with `event.watch` and nothing attached is sent no `pane.copied`; unit tests that the `Debug` of the kernel's holder and the server's slot contain no text.

`just check` passes on each step.
