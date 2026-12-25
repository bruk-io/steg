---
kind: task
step: 4
delivers: [R1, R2, R3, R4, R5]
depends: [05-obey-a-request-to-show-a-session]
size: 5
---
# Task: session focus makes a window show a session

## What to build

Step 4 of `intent/bring-work-in-front-of-the-person/plan.md` (R1 to R5). This switches on the window behaviour of task `05-obey-a-request-to-show-a-session`.

It is a 5 because it crosses the server's runtime, the error codes and the CLI, and picks both a session and a client. It is not split: a command that could not refuse a wrong client or session would be unsafe to have on `main`.

- `crates/sdk/src/description/shapes.rs` and `description/methods/errors.rs` gain `ClientCannotShow`, exit status 1, for a client that is not a window or is not listening. No existing status 1 code means this. An older `steg` cannot read the new code and reports a bad reply; that is accepted.
- `crates/server/src/runtime/show.rs` (new) is called from `Runtime::handle` in `runtime/mod.rs` for `session.focus`, so `api.call` reaches it too. It resolves the session with `target_session` (`dispatch/lookup.rs`), except that with no target and a `default_pane` still in the tree it takes the session that owns that pane now (a moved pane's `STEG_SESSION` is stale). Outside a pane with no session, `target_session` already refuses with `BadRequest`, status 2; keep `session.focus` as `false` in `dispatch/lookup.rs`.
- It then chooses the client. With `--client`: `Tree::resolve_client` (`crates/kernel/src/target.rs`), then check the kind is `app` and its `Subscriber` has a filter. Without: the only `app` client. None is `NoSuchTarget` and more than one is `AmbiguousTarget`, both status 3, with a message saying which and, for more than one, a candidate line per window giving identifier, label and the sessions it views. Keep the choice of window in one function: task 07 and later intents use it.
- It queues `session.focus_requested` on that subscriber alone, past its session and name filters, and answers once queued. `context.default_pane` goes in `pane`. Nothing else is broadcast.
- The `focus` arm in `crates/server/src/dispatch/session.rs` stays `not_implemented_yet`, naming the runtime as `event.watch` does. Update that case and its neighbours in `crates/server/tests/dispatch/cross_cutting.rs`.

Status 0 means the window was asked, not that it changed (spec C3).

To try: with the app open on one session, run `sleep 6; steg session focus <other>` in it and watch it change; run it again and type during the wait. Run it once more with another app in front: the window changes what it shows, and steg neither comes forward nor takes the keyboard (R6). Then the intent's own case (spec Q6), by the owner: an agent in one session shows them another in the open window.

## Done when

- With one window it is sent; with none and with two the status is 3, no window receives anything, and two are listed with identifier, label and session (`crates/server/tests/show.rs`, new).
- An unknown and an ambiguous `--client` give status 3; a CLI client and an `app` client with no `event.watch` give status 1 and a message saying so.
- With two windows and a `--all` watch, only the named window receives the event.
- `crates/steg/tests/cli_session_focus.rs` (new) checks the printed text and exit status, status 2 outside a pane with no session named (even with one session), and the pane's session inside a pane, also after `pane move` to another session.
- The scenario `crates/app/scenarios/shown-by-command.toml` (new) passes with `just capture-scenario shown-by-command`, and its capture is on the pull request.
- With another app in front, `steg session focus` changes what the window shows, and steg neither comes forward nor takes the keyboard (R6). The result is recorded on the pull request.
- The owner has tried the case of an agent in one session showing them another session (spec Q6), and the pull request records it.
- `just check` passes.
