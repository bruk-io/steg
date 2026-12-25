---
kind: task
step: 5
delivers: [R2, R3, R8]
depends: [03-run-plugins]
size: 3
---
# Task: A config reload makes running plugins match the config

## What to build

Read `intent/extend-steg-with-a-python-program/spec.md` for the requirements named here and `intent/extend-steg-with-a-python-program/plan.md` for the step.

**Must be on `main`, built, first** (another intent's work; if it is not, stop and say so): `config reload` from `keep-settings-in-a-python-config`, built.

Plan step 5: R2, R3 and R8's removal by a reload.

- A pure function in `crates/server/src/plugins.rs` takes the old entries, their states and the new entries and answers what to stop, start and keep: new or not running is started, unlisted is stopped, a changed path is stopped then started, a running unchanged one is kept. It is called only after a load that succeeded, and `config reload` answers without waiting for uv. Nothing watches any file.
- `plugin.changed` (name and state) goes into `crates/sdk/src/description/methods/event.rs` and `crates/sdk/src/tree_event.rs` and is broadcast from `crates/server/src/runtime/events.rs`.
- Name `plugin.changed` in `docs/spec/doc-14 - Spec-wire-protocol.md`.

If `read-reference-docs-for-the-cli-and-api` is built on `main` when this is built: run `just generate-reference` and commit the pages (`plugin.changed` is a new event).

Try it: keep `steg event watch --all` open, add and remove entries, run `steg config reload`.

## Done when

- Unit tests of the reload function cover each case.
- `crates/server/tests/plugins.rs`: a kept plugin keeps its process id, a changed one gets a new one, a config with errors changes none.
- After editing the config or a plugin's file, or killing a plugin, nothing starts until `config reload`.
- A removed plugin and its child are gone.
- With a fake uv that sleeps, `config reload` answers at once.
- `event watch --all` shows `plugin.changed` when a state changes.
- `just check` passes.
