---
kind: task
step: 8
delivers: [R15, R16, R17, R18]
depends: [09-register-action]
size: 5
---
# Task: action run runs a plugin's action and prints what it returned

## What to build

Read `intent/extend-steg-with-a-python-program/spec.md` for the requirements named here and `intent/extend-steg-with-a-python-program/plan.md` for the step.

**Must be on `main`, built, first** (another intent's work; if it is not, stop and say so): `bring-work-in-front-of-the-person`, built (`crates/server/src/runtime/show.rs`).

Plan step 8, without `--timeout` (task `11-action-timeout`): R15's action exception, R16, R17 and R18. Size 5: it is the plan's riskiest step, a request answered by another client. Keep the pending invocations in one place with a test for each ordering.

- **Methods**: `action.run` (name, `--pane`) and `action.finish`, in `methods/action.rs`, answered and routed as `action.register` is (`connection.rs`, `runtime/actions.rs`, `INTERCEPTED_BEFORE_DISPATCH`, `api.call`). `finish` fails from a connection that is not a proven plugin.
- **Running.** `run` records a pending invocation with a new id and sends `action.invoked` (id, action, session, tab, pane) to the owner's subscription alone, with the function `crates/server/src/runtime/show.rs` uses to send one event to one client past its filters. The reply to the caller is queued when `action.finish` arrives, so no read loop blocks, the caller's own other requests included. It answers the result, the traceback as an error, or an error when the owner goes away first. It is sent once and never retried. A name no running plugin holds is `no_such_target`; a built-in name's message says only plugin actions can be run. A connection of kind `plugin` is refused any action but one registered under its own proven name.
- **Context.** With `--pane`, that pane and its tab and session; otherwise the caller's defaults; otherwise none.
- **CLI.** `crates/steg/src/cli/output.rs` prints the returned value, and nothing for none.
- **Library.** The `@server.action` handler takes the context and returns a JSON value or None. A raised exception is logged, sent back as the traceback, and the plugin keeps running.
- doc-2 sections 3 and 8: `action run`'s `--pane` and `action finish`. doc-14: `action.invoked`.

If `read-reference-docs-for-the-cli-and-api` is built on `main` when this is built: run `just generate-reference` and commit the pages and, if `crates/steg/tests/reference_marks.rs` is there, give each new method parameter an entry in its table (a case that shows its effect, or a pointer to its mark). `action.finish` works only from a proven plugin's connection, so its parameter cases run from a plugin that the test server's config lists (only a process the server started holds a token). None of the mark reasons fits "a plugin only": do not mark them; if a case cannot be made this way, stop and tell the owner.

Try it: `steg action run git-tools:hello`.

## Done when

- `plugin_actions.rs` and `crates/steg/tests/plugins.rs`: a result, no result, a raise (exit 1, traceback, plugin still running and the traceback in its log), the owner gone, an unknown and a built-in name with their statuses.
- One invocation is counted per run; a second `finish` and a `finish` for a caller that has gone are handled without error to anyone else.
- The caller's other requests are answered while a run is pending.
- Context is right from inside a pane, with `--pane`, and empty from outside with none.
- A plugin running another's action is refused, directly and through `api.call`; its own works.
- doc-2 and doc-14 are updated.
- `just check` passes.
