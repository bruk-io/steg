---
kind: task
step: 2
delivers: [R6]
size: 3
---
# Task: Every negated switch's help text describes what turning it off does

## What to build

The plan's step 2, independent of step 1 and step 3: it touches only the API
description and the CLI tree, and needs nothing built there.

**Found by Bruk**: `steg pane close --help`'s `--no-force` line restates "Close it even
though a program is still running" - the `--force` side's own sentence, not the opposite
fact. `crates/steg/src/cli/tree.rs`'s `add_switch` (around `:166-184`) builds the
`--no-<flag>` `Arg`'s `.help(...)` from the exact same `param.summary` the `--<flag>`
`Arg` uses, for every parameter the API description gives `Role::Switch` - so the defect
is the shared mechanism, not one flag, and the fix is written once and reaches every one
of them.

**Add the field.** `crates/sdk/src/description/shapes.rs`'s `Param` (around `:134-148`)
gains `#[serde(default)] pub off_summary: Option<String>` - `#[serde(default)]` to match
this crate's own existing precedent for an additive, optional wire field (`ClientHello`'s
`label`/`session`/`tab`/`pane`, `crates/sdk/src/wire/handshake.rs:46-52`). `Param`
derives no `#[serde(deny_unknown_fields)]`, so an older client reading a newer server's
`api show`/`api list` output ignores the unknown key; `#[serde(default)]` is what makes a
newer client reading an older server's output (lacking the key) deserialise it as `None`
- the same fallback `add_switch` already falls back to for a switch that never sets it.
This is never gated by the handshake: `ServerHello.api`'s own doc already says a client
can be newer in methods without a framing mismatch, and the wire `protocol: u32` check
this field never touches.

Add a small builder so every existing `Param` constructor keeps its shape:
```rust
impl Param {
    pub(super) fn with_off_summary(mut self, off_summary: &str) -> Self {
        self.off_summary = Some(off_summary.into());
        self
    }
}
```
`switch()` (`crates/sdk/src/description/methods/shared.rs`, around `:71-78`) keeps its
existing two-argument shape; every other `Param` constructor in that file (`flag`,
`program`, and any target/method constructor with a literal `Param { ... }`) gets
`off_summary: None` added to its literal - the only change the new field forces on them.

**Set it only where the on-state text does not read sensibly negated**, each with
`.with_off_summary(...)`:
- `pane.close`'s `force` (`crates/sdk/src/description/methods/pane.rs`, around `:133`):
  on-text "Close it even though a program is still running"; off-text the opposite fact
  stated plainly, e.g. "Refuse while a program is still running (the default)".
- `tab.close`'s `force` (`crates/sdk/src/description/methods/tab.rs`, around `:122`) and
  `session.close`'s `force` (`crates/sdk/src/description/methods/session.rs`, around
  `:104`): the same wording, each file's own switch.
- `server.stop`'s `force` (`crates/sdk/src/description/methods/server.rs`, around `:61`):
  the same shape - "Stop it even though sessions exist" negated to the refusal fact.

Every other `Role::Switch` param in the description (`client.list`'s/`event.watch`'s
`all`, `server.start`'s `on_demand`, `pane.split`'s/`session.new`'s/`tab.new`'s `focus`,
`pane.focus`'s `wrap`, `pane.set`'s/`pane.unset`'s `zoomed`, `session.unset`'s/
`tab.unset`'s/`pane.unset`'s `label`, and `pane.capture`'s `scrollback`) keeps
`off_summary: None` - confirm this by reading every `switch(...)` call in
`crates/sdk/src/description/methods/`, not by trusting this list.

**Wire it into the CLI.** `add_switch` reads
`param.off_summary.as_deref().unwrap_or(&param.summary)` for the `--no-<flag>` `Arg`'s
`.help(...)`, in place of `param.summary.clone()`. The on-flag's own `.help(...)` is
untouched.

**Out of scope, so the fix is not stretched to cover it:** `--autostart`/
`--no-autostart` (`tree.rs`, around `:27-60`) and `--json`/`--quiet`/`--verbose`/
`--colour` are hand-written `Arg`s, not generated from a `Param` at all (confirmed by
`description::methods`'s own test that no method declares a CLI-only flag as a
parameter) - they already have genuinely different on/off help text and sit outside
`add_switch`'s mechanism entirely.

**Test, `crates/steg/tests/cli_drift.rs`, beside the existing switch tests (around
`:132-...`).** Build the tree with `build(&api)`; for every method and every one of its
`Role::Switch` params, find the generated subcommand, then the two `Arg`s by id
(`param.name.as_str()` and `format!("{}__no", param.name)`, `add_switch`'s own id
scheme), and assert `on.get_help() != off.get_help()`. Write and commit this test before
any of the four `.with_off_summary(...)` call sites above, confirm it fails (no switch
sets `off_summary` anywhere yet, so the assertion is vacuously true and would pass for
the wrong reason otherwise - checking it fails first is what proves it is not vacuous),
then land the four call sites and confirm it passes.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or
  comment.

## Done when

- `Param` carries `off_summary: Option<String>` with `#[serde(default)]`, and every one
  of the API description's 17 `Role::Switch` parameters sets its own `off_summary`
  explicitly, widened from the four below (see "Amended 2026-12-20").
- `pane.close`'s, `tab.close`'s, `session.close`'s and `server.stop`'s own `force`
  switches each carry a distinct `off_summary` that states the refusal fact, not the
  `--force` sentence restated.
- `add_switch` in `crates/steg/src/cli/tree.rs` reads `off_summary`, falling back to
  `summary`, for the `--no-<flag>` help text only; the on-flag's help is unchanged.
- `crates/steg/tests/cli_drift.rs` has a new test asserting `on.get_help() !=
  off.get_help()` for every `Role::Switch` param in the whole generated tree, written and
  confirmed to fail before the four call sites existed, and passing after they do - both
  states recorded on the pull request, not only the final green run. It also asserts that
  no switch in the build's own description lacks an `off_summary` of its own (see
  "Amended 2026-12-20").
- `steg pane close --help`'s `--no-force` line no longer repeats the `--force` sentence,
  shown on the pull request as real CLI output.
- No new workspace dependency, and no change to `--autostart`/`--json`/`--quiet`/
  `--verbose`/`--colour`, which stay hand-written `Arg`s outside this mechanism.
- No image is owed on this pull request: nothing here changes a drawing.
- `just check` passes on this task's own branch.

## Amended 2026-12-20

Widened from the four `force` switches this task named to every `Role::Switch`
parameter in the whole API description (17 in all), each setting its own
`off_summary`, with a second assertion in
`a_switchs_off_help_describes_what_turning_it_off_does` that no switch in the build's
own description lacks an off sentence. The task as written named four switches while
also requiring the same `on.get_help() != off.get_help()` test across the whole
generated tree, which no build could satisfy at once: `off_summary: None`'s own
fallback makes an untouched switch's on and off help identical by construction - a
genuine self-contradiction in this document, caught and reported on the pull request
before the fix was widened. `closing-an-idle-pane.R6` ("Every negated switch's help
text describes what turning it off does") already said every switch, not four, so
this widening brings the task back in line with the requirement already in force,
rather than changing what R6 asks for.

This changed the two "Done when" lines above about `off_summary`'s own default and the
`cli_drift.rs` test's scope, reworded to say 17 switches rather than four, and to add
the "no switch lacks an `off_summary`" assertion.

The orchestrator decided this, standing in for the owner, on 2026-12-20. Built in pull
request 157 (bruk-io/steg).
