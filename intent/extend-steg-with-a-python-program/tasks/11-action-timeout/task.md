---
kind: task
step: 8
delivers: [R15, R16, R17, R18]
depends: [10-run-action]
size: 2
---
# Task: action run --timeout gives up and says the action may still be running

## What to build

Read `intent/extend-steg-with-a-python-program/spec.md` for the requirements named here and `intent/extend-steg-with-a-python-program/plan.md` for the step.

Plan step 8, the `--timeout` part (R16). Task `10-run-action` built the rest.

- Add `--timeout` to `action.run` in `crates/sdk/src/description/methods/action.rs`. It is kept by the client, as for a watch (`crates/steg/src/cli/connect.rs`, `cli/watch.rs`): it exits with the `TimedOut` status and says the action may still be running.
- The invocation is not cancelled and not run again; a late `action.finish` is dropped quietly.
- Add the flag to doc-2.

If `read-reference-docs-for-the-cli-and-api` is built on `main` when this is built: run `just generate-reference` and commit the pages and, if `crates/steg/tests/reference_marks.rs` is there, give each new method parameter an entry in its table (a case that shows its effect, or a pointer to its mark); here that is `--timeout`.

Try it: run an action that sleeps with a one-second timeout.

## Done when

- `crates/steg/tests/plugins.rs`: `--timeout` exits with the `TimedOut` status and the message.
- A late `finish` after a timeout harms nothing, and the action ran once.
- doc-2 names the flag.
- `just check` passes.
