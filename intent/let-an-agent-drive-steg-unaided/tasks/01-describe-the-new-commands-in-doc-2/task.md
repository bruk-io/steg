---
kind: task
step: 1
delivers: [R22]
size: 2
---
# Task: doc-2 describes the hook and skill commands and waiting for a typed command

## What to build

Plan step 1. A documentation change only, in `docs/spec/doc-2 - Spec-CLI.md`, made before any of these commands is built (spec R22). Read the spec's R6 to R21 in `intent/let-an-agent-drive-steg-unaided/spec.md` for what each one does.

- Section 3: the nouns `skill` and `hook`. No new verb.
- Section 5: `--for command`, `--after`, `--dry-run` and `--config-dir`.
- Section 8: `hook show|set|unset`, `skill show|set|unset` and the wider `pane wait` row.
- The `pane.wait` answer's `command`, `output` and `complete`, and the pane field `commands`.
- Section 6: a text field of several lines prints under its name, and a plain `pane wait --for exit` prints only `EXIT_CODE`, as now.

R9 (what exactly `output` holds) is waiting for a spec amendment: the plan's Risks say it cannot be met as written. Name the `output` field, but write no promise about what is or is not in it.

## Done when

- doc-2 names the `hook` and `skill` nouns, their three verbs each, and no new verb.
- doc-2 names `--for command`, `--after`, `--dry-run`, `--config-dir`, `command`, `output`, `complete` and `commands`.
- Section 6 says how a several-line text field prints and that plain `--for exit` output is unchanged.
- No requirement number is added or reused, and no decision record changes.
- doc-2 makes no promise about which text `output` may hold.
