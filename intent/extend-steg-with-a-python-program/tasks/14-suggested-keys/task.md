---
kind: task
step: 10
delivers: [R21, R22, R26, R27]
depends: [13-bound-plugin-keys]
size: 3
---
# Task: A plugin can suggest a key for its own action

## What to build

Read `intent/extend-steg-with-a-python-program/spec.md` for the requirements named here and `intent/extend-steg-with-a-python-program/plan.md` for the step.

Plan step 10, second part: R22, and R27's suggested key. Task `13-bound-plugin-keys` built config bindings and the app's lookup.

- **Keys in force** (pure, `crates/sdk/src/action.rs`): shipped keys, then the config, then suggestions in the order actions were registered. A suggestion is refused, with the reason, if it lacks Cmd, or is any key a built-in action ships with or has in force, or one the config binds, or one an earlier running plugin's action holds. The action is still registered.
- The server (`crates/server/src/plugins.rs`, `runtime/actions.rs`) works them out again on every registration, removal and load, so a key the config takes later is taken back, and sends `action.changed`.
- `plugin show` lists each refused key with the reason. The library's `key=` argument now takes effect.

Try it: register an action with `key="cmd-shift-g"`, press it, then bind the same key in the config and reload.

## Done when

- Unit tests in `action.rs` cover each refusal.
- `plugin_actions.rs`: `plugin show` gives the reason, the action is still registered, and a config key replaces the suggestion.
- `action list --json` with no window shows a suggested key.
- A suggested key pressed in the window runs the action.
- `just check` passes.
