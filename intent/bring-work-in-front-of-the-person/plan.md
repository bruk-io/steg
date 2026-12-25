---
kind: plan
---
# Plan: A command can show a session in the window

## Files that change

- crates/sdk/src/description/methods/event.rs
- crates/sdk/src/description/methods/session.rs
- crates/sdk/src/description/methods/errors.rs
- crates/sdk/src/description/methods/tests.rs
- crates/sdk/src/description/shapes.rs
- crates/sdk/src/tree_event.rs
- crates/kernel/src/client.rs
- crates/kernel/src/tree.rs
- crates/server/src/connection.rs
- crates/server/src/dispatch/client.rs
- crates/server/src/dispatch/outcome.rs
- crates/server/src/dispatch/session.rs
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/show.rs (new)
- crates/server/src/runtime/viewing.rs (new)
- crates/server/src/runtime/attach.rs
- crates/server/src/runtime/close.rs
- crates/server/src/runtime/moving.rs
- crates/server/src/runtime/events.rs
- crates/server/src/runtime/lifecycle.rs
- crates/server/src/runtime/input.rs
- crates/server/tests/show.rs (new)
- crates/server/tests/events.rs
- crates/server/tests/runtime.rs
- crates/server/tests/dispatch/client.rs
- crates/server/tests/dispatch/cross_cutting.rs
- crates/steg/tests/cli_session_focus.rs (new)
- crates/steg/tests/cli_send_and_watch.rs
- crates/app/src/shown.rs (new)
- crates/app/src/lib.rs
- crates/app/src/window.rs
- crates/app/src/caption.rs
- crates/app/scenarios/shown-by-command.toml (new)

## Order of work

Every step ends with `just check`. One builder, in this order.

**What must be on `main` first.**

- Steps 1 to 4 need nothing.
- Step 5 should follow a pull request that changes only decision-4 row B1, so that only a new pane or tab takes focus by default (spec C4). That is its own pull request, not written here. The matching edit to doc-2 section 5 follows it.
- Step 6 needs `a-program-copies-to-clipboard` built. It is not: nothing on `main` sends `pane.copied` or writes a program's copy to the clipboard.

**What neighbouring specs share.** This plan owns the addressed request, the four client events and `last_active`. No other intent should add them. `open-more-than-one-window` later replaces R9 (its R16) and R12 (its R17), and `work-in-sessions-on-another-mac` R24 replaces that R16. So keep "may this session copy" and "note that this client was active" in one function each.

### Step 1: `client list` says when each client was last active
- delivers: R12

`crates/kernel/src/client.rs`: `Client` gains `last_active: Option<Duration>`, the time since the Unix epoch. `crates/kernel/src/tree.rs`: add `Tree::note_active(client, at)`, which keeps the later of the two. The kernel reads no clock. The activity tick that decides which size is in force does not change.

The server reads the wall clock and calls `note_active` in one helper, at four places: when a client connects (`Runtime::connect_client` in `runtime/lifecycle.rs`, under the same lock), when input arrives on an attachment (`Runtime::send_input`), when `declare_size` or `declare_pane_size` succeeds (`runtime/input.rs`), and after a successful `pane.send`, noted in `crates/server/src/connection.rs` where the client is known.

`dispatch/client.rs` and `dispatch/outcome.rs` write it as `YYYY-MM-DDTHH:MM:SSZ`. No crate the server may use formats dates (`boundaries.toml`), so write the civil-from-days conversion by hand in `dispatch/client.rs` and test a leap day and a year end. Update the doc comments that say the field is always empty.

To try: `steg client list` with the app open.

### Step 2: `event watch` shows clients connecting, leaving and viewing
- delivers: R13, R14

`crates/sdk/src/tree_event.rs` and `description/methods/event.rs` gain `client.connected`, `client.disconnected` (`client`, `kind`), `client.started_viewing` and `client.stopped_viewing` (`client`, `session`). The count in `description/methods/tests.rs` goes from 17 to 21.

`runtime/lifecycle.rs` sends the first two with `broadcast_to_every_subscriber`, inside the lock that makes the change. Every way a connection ends already passes through `Runtime::disconnect_client`.

`runtime/viewing.rs` (new) takes a snapshot of which sessions each client views (`Tree::sessions_viewed`) before a change and broadcasts the difference after it, scoped to each session, the way `runtime/arrangement.rs` does for layout. Use it everywhere viewing can change: attach and detach (`runtime/attach.rs`), closing (`runtime/close.rs`), `pane.move` (`runtime/moving.rs`), a program's own exit (`apply_event_locked` in `runtime/events.rs`) and `disconnect_client`, where `stopped_viewing` goes out before `disconnected`.

In `crates/app`, the new variants join the exhaustive matches in `window.rs` (`note_rerun`, and `qualifies_for_reconciliation` as `false`) and `caption.rs`, and do nothing.

To try: `steg event watch --all`, then open and close the app.

### Step 3: The window knows how to obey a request to show a session
- delivers: R6, R7, R8

The app half comes first, because an app that obeys without R7 and R8 could send keys to a program the person cannot see. Nothing on `main` sends the event until step 4.

- `crates/sdk/src/tree_event.rs` and `description/methods/event.rs` gain `session.focus_requested` (`session`, optional `pane`), and the count in `description/methods/tests.rs` becomes 22. Its description says only the addressed window is sent it, so `--for session.focus_requested` prints nothing.
- `crates/app/src/shown.rs` (new) holds the two times (5 seconds, 1 second) and one pure function from what the window is doing and the time now to obey or drop (R7). Its inputs: the last key, paste or committed text, with the pane it went to if it was Return with no modifier; palette open (which covers an unanswered question); find open; input method composing; a mouse button or split border held; a person's choice on its way (`hold`, `asked_session`, `asked_tab` or `new_session`).
- `window.rs` records the last input from `on_key_down`, `paste` and `replace_text_in_range`, reading `self.clock`, never `Instant::now`. The new variant joins the matches beside step 2's.
- On the event, a request for the session already shown does nothing. A dropped one is forgotten. An obeyed one sets `asked_session` without `start_hold`, records a pending request and starts a reconciliation cycle, which reads the session whole before anything changes.
- **The finished read is not committed where it lands.** The window keeps it, asks for a repaint, and commits it inside `render`, before building the frame's elements, so the commit and the first frame that draws the session are one. Input and drawing run one at a time on the app's main thread, so there is no moment between them.
- Until that `render`, the old session is shown and takes input. Any key, paste, committed or marked text, or mouse press clears the request, `asked_session` and a read waiting to be committed, then goes on as usual to what is on screen (R8). A read still under way is then stale.
- For 1 second from that `render`, `on_key_down`, `on_key_up`, `paste`, `replace_text_in_range` and `replace_and_mark_text_in_range` send nothing to a program and keep nothing. A mouse press is not dropped: it lands on the session the person now sees, as R8 names only keys, pastes and committed text.
- Call nothing that activates, raises or unhides the window (R6).

Tested against the app's fake server. Nothing to try by hand.

### Step 4: `session focus` makes a window show a session
- delivers: R1, R2, R3, R4, R5

This switches step 3 on.

- `shapes.rs` and `errors.rs` gain an error code `ClientCannotShow` with exit status 1, for a client that is not a window or is not listening (R3). No existing code with status 1 means this.
- `runtime/show.rs` (new) is called from `Runtime::handle` in `runtime/mod.rs` for `session.focus`, so `api.call` reaches it too. It resolves the session with `target_session`, except that with no target and a `default_pane` still in the tree it takes the session that owns that pane now (R5: a moved pane's `STEG_SESSION` is stale). Outside a pane with no session, `target_session` already refuses with `BadRequest`, status 2; keep `session.focus` as `false` in `dispatch/lookup.rs`.
- It then chooses the client. With `--client`: `Tree::resolve_client`, then check the kind is `app` and its `Subscriber` has a filter. Without: the only `app` client. None is `NoSuchTarget` and more than one is `AmbiguousTarget`, both status 3, with a message saying which, and one candidate line per window giving identifier, label and the sessions it views.
- It queues the event on that subscriber alone, past its session and name filters, and answers once queued. `context.default_pane` goes in `pane`. Nothing else is broadcast.
- The `focus` arm in `dispatch/session.rs` stays `not_implemented_yet`, naming the runtime as `event.watch` does. Update that case and its neighbours in `tests/dispatch/cross_cutting.rs`.

To try: with the app open on one session, run `sleep 6; steg session focus <other>` in it and watch it change; run it again and type during the wait.

### Step 5: `session new --focus` opens the new session in the window
- delivers: R10, R11

`runtime/show.rs` handles `session.new` when `focus` is present and true: choose the window first, as in step 4, then call `start_and_dispatch`, then queue `session.focus_requested` for the new session, so it follows `session.created`. A refusal makes nothing. If the window leaves between the choice and the send, the session is still made and its identifier returned. Without `focus`, and with `false`, `session.new` is unchanged.

`description/methods/session.rs`: the help for `session new --focus` says it shows the session in a window and is off unless given. The app's own `session.new` sends no `focus` and stays as it is.

To try: `steg session new --focus` from a pane.

### Step 6: a session a command put in the window cannot copy until the person acts
- delivers: R9

Waits for `a-program-copies-to-clipboard` to be built (see above). `window.rs`: a commit that came from a command marks the shown session. A key, paste or click that is not dropped under step 3 clears the mark; so does the person choosing a session. Where the app handles `pane.copied`, it writes nothing while the mark is set. The text is dropped, not kept. That handler also has to meet the clipboard spec's R3 for any pane of the shown session.

## Risks

- Step 3 is the riskiest. `window.rs` assumes a change of session is the person's and holds their typing for it; a command's request must take the same reading path with none of that hold. A missed way for a cycle to end would leave a request pending, or input dropped for good. Every end (commit, abandoned read, input, session closed, disconnect) has to clear it.
- The commit waits for `render`, so a window that is not being drawn (minimised, or wholly hidden, if the system stops its frames) shows the session only when it is next drawn. Its conditions under R7 are judged when the request arrives, and the second of dropped input starts at that draw.
- Plans written before step 3 was split (`open-more-than-one-window`, `read-reference-docs-for-the-cli-and-api`) name this plan's steps by the old numbers: their step 3 is steps 3 and 4 here, their 4 is 5, their 5 is 6.
- Step 2 changes what every watch receives: each `steg` command now makes two events. Tests that read events in a fixed order, or assert that nothing arrives, will need to skip them (`tests/events.rs`, `tests/runtime.rs`, `cli_send_and_watch.rs`). A watch that falls 256 frames behind is disconnected, and now gets there sooner.
- R14: the app attaches the new tab's panes before detaching the old, so a tab change sends nothing. Closing every pane it views sends `stopped_viewing` and then `started_viewing`, which R14 allows. Re-attaching a single ended pane detaches first and would send the same pair; test it.
- An older `steg` cannot read the new error code and will report a bad reply in place of the message.
- C1: any program on this account can move the window, and the pane it names is its own word. R6 to R9 are what the plan has; nothing more.
- C2: typing is lost for 1 second by design, a pause over 5 seconds still lets the window move, and `tab focus` and `pane focus` still move the keyboard within a session.
- C3: status 0 means the window was asked. An older app skips the event and the command still succeeds.
- C4: two documents say a new session takes focus by default until the pull request above lands.

## Proof

- R1: app tests in `window.rs` with its fake server: the event shows the session's current tab and pane, what is typed after goes there, from an ended session too, and no `tab.focus`, `pane.focus` or close is sent; the shown session named again sends nothing. And the scenario `shown-by-command.toml`, run with `just capture-scenario shown-by-command`.
- R2: `tests/show.rs`: with one window it is sent; with none and with two the answer has status 3, no window receives anything, and two are listed with identifier, label and session. `cli_session_focus.rs` checks the printed text and exit status.
- R3: `tests/show.rs`: an unknown and an ambiguous `--client` give status 3; a CLI client and an `app` client with no `event.watch` give status 1 and the message.
- R4: `tests/show.rs`: two windows and a `--all` watch; only the named window receives the event.
- R5: `cli_session_focus.rs`: outside a pane with one session, status 2; with the pane variables set, that pane's session, also after `pane move` to another session.
- R6: the reviewer reads that the path calls no activate, raise or unhide. The owner checks with another app in front.
- R7: unit tests in `shown.rs`, one for each condition, both sides of 5 seconds, and the Return exception against another pane, a modifier and a later key. App tests that a dropped request is not applied once the condition ends.
- R8: app tests with a set clock: a key, a paste and a click while pending leave the old session shown and reach its pane; a key and a click delivered after the read has landed and before the window is drawn do the same; after the draw, input at 0.9 seconds reaches no program and is not sent later, and at 1.1 seconds it does.
- R9: app tests: a copy after a command's change leaves the test clipboard alone; after a click or key it is written; after the person's own choice it is written.
- R10: `tests/show.rs`: the identifier comes back, the window receives `session.created` then the request; with no `focus` and with `false` no window receives a request. `cli_session_focus.rs` checks `--focus`, `--no-focus` and neither.
- R11: `tests/show.rs`: with no window and with two, status 3, and `session list` and the started programs are unchanged.
- R12: kernel tests for `note_active`; server tests that the time is set on connect and moves on input, a declared size and `pane.send`; `tests/dispatch/client.rs` for `list` and `show` in ISO 8601.
- R13: `tests/events.rs`: a watch of one session hears a client connect and leave, by close and by a dropped socket; `--for pane.bell` does not.
- R14: `tests/events.rs`: attach, detach, a second pane, closing, `pane.move`, a program's exit and a disconnect; a tab change in one session sends neither.
- The intent's own measure (Q6), by the owner: an agent in one session shows them another in the open window.
