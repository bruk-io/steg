---
kind: task
step: 2
delivers: [R17]
depends: [01-action-list-and-key-rules]
size: 3
---
# Task: steg action list shows every action and its keys

## What to build

Plan step 2. A person can try it: `steg action list` and `steg action list --json`, with no window open.

- `crates/sdk/src/record.rs`: `ActionRecord` (name, title, keys as a list).
- `crates/sdk/src/description/methods/action.rs` (new): `action.list`; the noun's line in `nouns.rs`; `mod.rs`; the method count and the noun and verb pair in `methods/tests.rs` (49 to 50 when this was cut).
- Server: `State` in `crates/server/src/runtime/mod.rs` holds the keys in force, starting as the shipped ones from `crates/sdk/src/action.rs`. `Runtime` answers `action.list` itself, as it does `pane.list`, so `dispatch`'s signature does not change. `crates/server/src/dispatch/action.rs` (new) builds the outcome (`outcome.rs`), and `dispatch/mod.rs` lists it among the methods intercepted before dispatch. No method sets a key.
- The CLI is generated from the description.
- `crates/steg/tests/cli_action_list.rs` (new) runs against `fixture_server` with a throwaway home, never the shipped binary, which would read the person's own `config.py`. `crates/steg/Cargo.toml` gives it a `[[test]]` entry with `required-features = ["fixtures"]`, and `--test cli_action_list` is added to the fixtures line of `check-packages` in `justfile`.
- `docs/spec/doc-2 - Spec-CLI.md` gains `action list` in section 8 and drops it from "Later releases add".

Requirements named here are in `intent/bind-your-own-keys/spec.md`; this is from `plan.md` in the same folder. The plan says nothing in this intent starts before `keep-settings-in-a-python-config` is built (spec C5); steps 1 to 4 read nothing of it and start earlier only if the owner says so.

## Done when

- `steg action list` prints every action with its title and shipped keys, and `--json` gives the same, with no window open.
- No API method sets a key.
- `cli_action_list` runs under `just check` against `fixture_server` with a throwaway home.
- doc-2 lists `action list` in section 8 and no longer under later releases.
- `just check` passes.
