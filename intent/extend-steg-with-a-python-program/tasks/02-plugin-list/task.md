---
kind: task
step: 2
delivers: [R13]
depends: [01-python-checked]
size: 3
---
# Task: The config lists plugins and plugin list shows them

## What to build

Read `intent/extend-steg-with-a-python-program/spec.md` for the requirements named here and `intent/extend-steg-with-a-python-program/plan.md` for the step.

**Must be on `main`, built, first** (another intent's work; if it is not, stop and say so): `keep-settings-in-a-python-config`, built.

Plan step 2: R13's `list` only, with name, path and the state `stopped`. Nothing runs yet.

- **Config.** `python/steg/config.py` gains `Plugin(name, path)` and `Config.plugins`, a list, empty by default. `crates/server/src/config_file.rs` reads the list as data. A name that is not lower-case letters, digits and hyphens, a name used twice, or a path that is neither absolute nor starts with `~` is a config error, so the load changes nothing. `~` is the login environment's home.
- **API and CLI.** `plugin.list` in `crates/sdk/src/description/methods/plugin.rs` (new; register it in `methods/mod.rs`), its record in `record.rs`, the noun in `methods/nouns.rs`, the arm in `crates/server/src/dispatch/plugin.rs` (new; wired in `dispatch/mod.rs`). The CLI command follows the description.
- Add `plugin list` to `docs/spec/doc-2 - Spec-CLI.md`.

If `read-reference-docs-for-the-cli-and-api` is built on `main` when this is built: run `just generate-reference` and commit the pages and, if `crates/steg/tests/reference_marks.rs` is there, give each new method parameter an entry in its table (a case that shows its effect, or a pointer to its mark).

Try it: list a script in the config, restart the server, run `steg plugin list`.

## Done when

- `steg plugin list` prints each listed plugin's name, path and `stopped`, and with `--json`.
- Tests show each of a bad name, a repeated name and a relative path is a config error that changes nothing.
- With no plugin listed the list is empty.
- doc-2 names `plugin list`.
- `just check` passes.
