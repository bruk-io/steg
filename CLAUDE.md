# steg

Work is tracked with asdlc 2, as documents in this repository. An intent, its spec, its plan and its tasks are files under `intent/<slug>/`. Each is added on a branch named for it (`intent/<slug>`, `spec/<slug>`, `plan/<slug>`, `tasks/<slug>`) and is accepted when a person merges its pull request; a task is built on `task/<slug>/<task>` once its `task.md` is on `main`. Nothing stores a status: `asdlc intent list` and `asdlc task list` read it from the files and from git. Agents never merge.

- Make documents and their branches with `asdlc` (`asdlc intent new`, `spec new`, `plan new`, `task new`, `task start`), never by hand. `asdlc document check` lints them; `asdlc branch check` says whether a branch changed only what it may.
- A command that makes a branch moves the checkout it is run in. Run it in a worktree, with `--root <worktree>`, so the main checkout stays on `main`.
- `.asdlc/checks` on `main` holds what a task must pass before its pull request is ready: `just check`.

The product's spec documents (`docs/spec/`, `doc-1` the overview) and decision records (`docs/decisions/`) are still the product's spec and decisions, with their requirement numbers; an intent's `spec.md` cites them. A decision record changes only by a pull request that contains nothing else. `docs/history/board/` is the asdlc 1 board, frozen on 2026-12-05: change nothing under it and record nothing on it; it is kept only so the `TASK-n` ids cited in code comments still resolve.

Releases are defined in the overview spec (`doc-1`, section 6): M1 Local daily driver, M2 Extendable, M3 Remote and shared. M1 is reached through two stopping points, M1a Works from the command line and then M1b A window to work in, and the rest of M1 follows them. Each stopping point is one intent, written when it is reached: `works-from-the-command-line` is the first. Work them in that order.

## How much process

Size each task before starting it, and use no more than this:

| Size | What it is | Agents | Budget |
|---|---|---|---|
| Small | A fix, tooling, or a one-crate change that draws nothing new | None | 30 min |
| Medium (the usual) | One visible feature, mostly in one crate | A builder at most, and one reviewer that only reads | 75 min |
| Large | Crosses server and app, or adds ordering between requests | Planner, attacker, builder, two reviewers | 2 h |

One process builds at a time. There is no separate QA agent. No agent waits by sleeping. At
twice the budget, stop and tell the owner.

## Commands

Run project commands through `just`, never cargo directly; `just` lists them.

- `just check` - what a change must pass before it is called done: format, lint, crate boundaries, licences, the affected tests, the tools' own tests, the architecture model, and the justfile's own recipe names.
- `just test` - only the tests for the crates the change touches and the crates that depend on them. `tools/` chooses them from the diff against `origin/main`; do not choose tests by hand. `just test-all` runs everything and is for CI and for doubting the selection.
- Output is quiet: a passing step prints one line, a failing step prints the end of its output and the path of the full log under `.quiet/`. Read the log only when the tail is not enough. `STEG_VERBOSE=1` shows everything.

## Before specifying or building

- Anything that changes how the app looks or is laid out starts from the design artifact (`docs/decisions/` decision-10 links it). Read it with the Artifact tool before writing the intent, spec, plan, task or review, and cite what it says for the thing being changed, or say plainly that it is silent. No visual value is invented; a value taken from the artifact's markup is cited to the passage it came from, and a value the artifact names as a token is read by that name.
- A document's claim about what the design, another spec or the code says is checked at its source before the document is offered, and names where it was read. An earlier review or summary is not a source. Two requirements were accepted on "the design draws no padding" when it draws two.
