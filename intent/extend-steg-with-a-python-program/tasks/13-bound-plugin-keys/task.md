---
kind: task
step: 10
delivers: [R21, R22, R26, R27]
depends: [12-palette-actions]
size: 5
---
# Task: A key bound in the config runs a plugin action

## What to build

Read `intent/extend-steg-with-a-python-program/spec.md` for the requirements named here and `intent/extend-steg-with-a-python-program/plan.md` for the step.

Plan step 10, first part: R21, R26 and R27 for config and shipped keys. Task `14-suggested-keys` adds the plugin's suggestion (R22). Size 5: sdk, server and app each change. It is not split further, since a binding that is accepted and not swallowed would type into the pane.

- **Checking the config** (`crates/sdk/src/action.rs`): the functions that report an unknown action take the listed plugin names and accept `<plugin>:<name>` for a listed one, whether or not it runs. Every other rule of `bind-your-own-keys` is unchanged and all errors are reported together.
- **A bound action nobody has registered.** `action.list` shows only running plugins' actions, so it gains a switch that also returns each name the config binds that nobody has registered, with an empty title. The app passes it and lists no palette row for those.
- **App.** `crates/app/src/actions.rs` and `window.rs` look a press up among the built-ins, then the plugin bindings. A match sends `action.run` as the palette does, or nothing when nobody has registered it; either way no program receives the key.
- `steg action list` shows the keys; no method sets one.
- doc-2: the `action list` switch.

A visible key is drawn in the cap the row already has; no new drawing.

If `read-reference-docs-for-the-cli-and-api` is built on `main` when this is built: run `just generate-reference` and commit the pages and, if `crates/steg/tests/reference_marks.rs` is there, give each new method parameter an entry in its table (a case that shows its effect, or a pointer to its mark) (the `action list` switch).

Try it: bind `cmd-shift-g` in the config; press it with the plugin running, then stopped.

## Done when

- Unit tests: a listed plugin's unregistered name is accepted, an unlisted one refused, three errors reported together.
- An app test: a bound key runs the action, and after the action goes the pane receives nothing for the key.
- `crates/steg/tests/plugins.rs`: `action list --json` with no window shows a shipped and a config key.
- The palette lists no row for an unregistered bound name.
- `cli_drift.rs` shows no method that sets a key, and doc-2 names the switch.
- `just check` passes.
