---
kind: task
step: 1
delivers: []
size: 3
---
# Task: List and show steg's own two themes

## What to build

Plan step 1 of `intent/choose-terminal-colour-themes/plan.md`. It is groundwork: the theme record, the `theme` noun and its two methods, over the two built-in themes only, which need no file. Theme files are task 02.

- `crates/sdk/src/theme.rs` (new, exported from `lib.rs`): the record `theme.list` and `theme.show` answer: name, source (`builtin` or `file`), usable, reason, and the nineteen colours (background, foreground, selection background, palette 0 to 15). The colours are absent in a list and for a theme that is not usable.
- `tools/src/steg_tools/foundations_generate.py`: `main` also renders each entry of `themes` in `crates/ui/design/foundations.json` into `crates/sdk/src/theme_builtin.rs` (new, generated: name and nineteen colours, no `gpui` type), and `--check` compares both generated files. The `generate-foundations` recipe in the `justfile` formats the new file too. `UI_FAMILY_EXTRA_PATHS` in `tools/src/steg_tools/check_affected.py` gains the new file, so a hand edit of it runs `check-foundations`. Extend `tools/tests/unit/test_foundations_generate.py` and `test_check_affected.py`.
- `crates/sdk/src/description/methods/theme.rs` (new): `theme.list` and `theme.show`. Register it in `methods/mod.rs`, add the `theme` noun to `methods/nouns.rs`, and update the pinned list in `methods/tests.rs`.
- `crates/server/src/dispatch/theme.rs` (new), with its arms in `dispatch/mod.rs` (and `dispatch/api.rs` as the other methods need), answering "steg light" and "steg dark". The server may not depend on `steg-ui`, so it reads the sdk's generated file.
- The CLI commands come from the description; `crates/steg/src/cli/output.rs` prints the new records.
- `docs/spec/doc-2 - Spec-CLI.md`: the `theme` noun in section 3 and the two rows in section 8.

## Done when

- `steg theme list` answers "steg light" then "steg dark", each built in and usable, and `steg theme show "steg dark"` answers its nineteen colours; both work with `--json`.
- `crates/sdk/src/theme_builtin.rs` is generated from `foundations.json`, and `just check-foundations` fails when it differs from the data file.
- A change to `theme_builtin.rs` alone makes the check selection run `check-foundations`, shown by a tools test.
- doc-2 names the `theme` noun and both methods.
- `just check` passes.
