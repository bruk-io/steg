---
kind: intent
author: Bruk Habtu
---
# Intent: Steg's work is tracked with asdlc 2, and nothing of the old board's tool remains

## Problem

Steg was tracked on an asdlc 1 board kept in the repository under `backlog/`, edited through a board tool. On 5 December 2026, Bruk asked: "Can we move over to the new asdlc binary and plugin? I've made a lot of changes to it and it will let us be more self driven". The `asdlc` command on his machine has been version 2 since 24 November 2026, so the old board commands and his slash commands for accepting and approving no longer run. He said: "let's just finish our migration to the new asdlc first".

The repository still describes the old way: root `CLAUDE.md`; the team's rules, skills and review policy under `plugins/team/` and `plugins/bruk-io-steg/`, which reached agents only through a hook of asdlc 1 that no longer exists, so they reach nobody now; `asdlc.toml`, `devs/` and `.claude-plugin/marketplace.json`, which only asdlc 1 read.

On 19 December 2026, Bruk said that things have changed in the asdlc plugin and the old board's tool is no longer used, and asked for every mention of it to be removed.

The product's spec (12 documents) and its decision records (11) live inside `backlog/`, beside about 150 old task files. About 200 source files carry comments citing old task ids such as TASK-1.34.

asdlc 2 starts no task until `.asdlc/checks` is on main; steg ignores `.asdlc/` in `.gitignore` today.

Task worktrees were kept in a sibling folder outside the project, which needed a long list of local permission rules. Bruk said: "I kinda want to reduce the amount of permissions required to do work".

## Proposed outcome

- Root `CLAUDE.md` says work is tracked as documents under `intent/`, accepted by a merge, and says nothing of a board.
- The rules, skills and review policy load in Claude Code with no plugin and no hook of asdlc's: rules under `.claude/rules/`, skills under `.claude/skills/`.
- `asdlc task start` can start a task in steg: `.asdlc/checks` is on main and holds `just check`.
- The spec documents are under `docs/spec/` and the decision records under `docs/decisions/`, unchanged in their requirements and ids.
- The old board's tasks are kept, unchanged, under `docs/history/board/`, so an old task id in a code comment still resolves; nothing is added there.
- There is no `backlog/` folder, and no file outside `docs/history/board/` names the old board's tool or says work or a spec lives on a board.
- `plugins/`, `asdlc.toml`, `devs/` and `.claude-plugin/marketplace.json` are gone.
- A worker can build a task in steg with no permission rule that names a folder outside the project.

## Affected users and systems

Bruk; every agent that works in steg (workers, reviewers, the orchestrator); the repository's documents, rules, skills, CI configuration and comments. No product behaviour.

## Constraints

- No change to what any crate does: comments, documents, rules and configuration only.
- No requirement text, requirement number or document id changes.
- `just check` passes.
- Every rule and every pass of the review policy that exists today still exists afterwards.
- The three pull requests open under old task names (99, 100, 101) stay mergeable.

## Open questions

