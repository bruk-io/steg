---
kind: plan
---
# Plan: Steg's work is tracked with asdlc 2, and nothing of the old board's tool remains

## Files that change

`asdlc document check` only asks that this section is not empty; it does not ask for one
line per renamed file (the one rule that reads it, in `asdlc`'s own `documents.py`, checks
the section is filled and nothing more). The 221 files this branch moves out of `backlog/`
are listed below as the three folder moves they are, not file by file.

- CLAUDE.md
- .gitignore
- .asdlc/checks (new)
- .github/workflows/ci.yml
- justfile
- .claude-plugin/marketplace.json (deleted)
- asdlc.toml (deleted)
- devs/README.md (deleted)
- devs/bruk.yaml (deleted)
- devs/example.yaml (deleted)
- plugins/bruk-io-steg/.claude-plugin/plugin.json (deleted)
- plugins/bruk-io-steg/README.md (deleted)
- plugins/bruk-io-steg/commands.toml (deleted)
- plugins/bruk-io-steg/layers.toml (deleted)
- plugins/bruk-io-steg/rules/app.md (deleted, folded into .claude/rules/app.md (new))
- plugins/bruk-io-steg/rules/binary.md (deleted, renamed to .claude/rules/binary.md (new))
- plugins/bruk-io-steg/rules/kernel.md (deleted, folded into .claude/rules/kernel.md)
- plugins/bruk-io-steg/rules/sdk.md (deleted, folded into .claude/rules/sdk.md)
- plugins/bruk-io-steg/rules/server.md (deleted, folded into .claude/rules/server.md)
- plugins/bruk-io-steg/rules/testing-python.md (deleted, folded into .claude/rules/testing-python.md (new))
- plugins/bruk-io-steg/rules/testing-rust.md (deleted, folded into .claude/rules/testing-rust.md)
- plugins/bruk-io-steg/rules/tools.md (deleted, folded into .claude/rules/tools.md (new))
- plugins/team/.claude-plugin/plugin.json (deleted)
- plugins/team/README.md (deleted)
- plugins/team/review.md (deleted, replaced by .claude/skills/reviewing-a-pull-request/SKILL.md (new))
- plugins/team/rules/testing.md (deleted, folded into .claude/rules/testing.md (new))
- plugins/team/rules/testing-python.md (deleted, folded into .claude/rules/testing-python.md (new))
- plugins/team/skills/cli-design/SKILL.md (deleted, renamed to .claude/skills/cli-design/SKILL.md (new))
- plugins/team/skills/testing/SKILL.md (deleted, folded into .claude/skills/testing/SKILL.md (new))
- plugins/team/skills/writing-a-contract/SKILL.md (deleted, folded into .claude/skills/writing-a-contract/SKILL.md (new))
- plugins/team/templates/contract.md (deleted, renamed to .claude/skills/writing-a-contract/contract.md (new))
- .claude/rules/app.md (new)
- .claude/rules/architecture.md
- .claude/rules/binary.md (new)
- .claude/rules/kernel.md
- .claude/rules/sdk.md
- .claude/rules/server.md
- .claude/rules/testing-python.md (new)
- .claude/rules/testing-rust.md
- .claude/rules/testing.md (new)
- .claude/rules/tools.md (new)
- .claude/skills/cli-design/SKILL.md (new)
- .claude/skills/reviewing-a-pull-request/SKILL.md (new)
- .claude/skills/testing/SKILL.md (new)
- .claude/skills/writing-a-contract/SKILL.md (new)
- .claude/skills/writing-a-contract/contract.md (new)
- crates/app/CLAUDE.md
- crates/kernel/CLAUDE.md
- crates/sdk/CLAUDE.md
- crates/server/CLAUDE.md
- crates/steg/CLAUDE.md
- crates/ui/CLAUDE.md
- crates/sdk/src/wire/mod.rs
- crates/server/src/pane.rs
- crates/server/src/signal.rs
- crates/server/tests/attach.rs
- crates/server/tests/openpty_race.rs
- crates/server/tests/runtime.rs
- spikes/task-1.2-wire-protocol/README.md
- spikes/task-1.2-wire-protocol/reattach-demo
- tools/src/steg_tools/affected.py
- tools/tests/unit/test_affected.py
- backlog/docs/doc-1 through doc-17 (12 files) -> docs/spec/doc-1 through doc-17, pure renames, except doc-1
- docs/spec/doc-1 - Spec-steg-the-overview.md (the renamed doc-1, with its one reworded sentence in section 6)
- backlog/decisions/decision-1 through decision-11 (11 files) -> docs/decisions/decision-1 through decision-11, pure renames
- backlog/tasks/*, backlog/archive/*, backlog/milestones/*, backlog/drafts/*, backlog/config.yml (198 files) -> docs/history/board/, same relative paths, pure renames
- docs/README.md (new)

## Order of work

### Step 1: `.asdlc/checks` and CLAUDE.md
- delivers: R1, R3

Add `.asdlc/checks` holding the one line `just check`, and carve its name out of
`.gitignore`'s `.asdlc/` entry (`.asdlc/*` plus `!.asdlc/checks`) so it is tracked. Rewrite
`CLAUDE.md`'s opening section: work is tracked with asdlc 2 as documents under
`intent/<slug>/`, each added on a branch named for it and accepted by a person's merge;
list the `asdlc` commands that make those documents (`intent new`, `spec new`, `plan new`,
`task new`, `task start`) and say agents never merge; name `.asdlc/checks` as what a task
must pass. Drop the old board paragraph and the old release-tracking paragraph that named
it, replacing the release paragraph with one that cites the spec's overview (`doc-1`,
section 6) and says the stopping points are tracked as intents, not board milestones. Say
nothing of a board, `backlog/`, or a slash command for accepting or approving.

### Step 2: Rules into `.claude/rules/`
- delivers: R2

Move `plugins/bruk-io-steg/rules/binary.md` to `.claude/rules/binary.md` as a pure rename.
Add `.claude/rules/app.md`, `.claude/rules/testing.md`, `.claude/rules/testing-python.md`
and `.claude/rules/tools.md` as new files: `app.md` from `plugins/bruk-io-steg/rules/app.md`;
`testing.md` combining `plugins/team/rules/testing.md` with the testing-rust additions that
used to live only in `plugins/bruk-io-steg/rules/testing-rust.md`; `testing-python.md`
combining `plugins/team/rules/testing-python.md` with `plugins/bruk-io-steg/rules/
testing-python.md`; `tools.md` from `plugins/bruk-io-steg/rules/tools.md`. Extend the
existing `.claude/rules/kernel.md`, `.claude/rules/sdk.md`, `.claude/rules/server.md` and
`.claude/rules/testing-rust.md` with the lines that used to live only in the plugin copies
(`plugins/bruk-io-steg/rules/kernel.md`, `sdk.md`, `server.md`, `testing-rust.md`). Delete
every file this folds in once its content is carried forward: all of `plugins/bruk-io-steg/
rules/` and `plugins/team/rules/testing.md`, `plugins/team/rules/testing-python.md`.

### Step 3: Skills and the review policy into `.claude/skills/`
- delivers: R2

Move `plugins/team/skills/cli-design/SKILL.md` to `.claude/skills/cli-design/SKILL.md` and
`plugins/team/templates/contract.md` to `.claude/skills/writing-a-contract/contract.md`, both
pure renames. Add `.claude/skills/reviewing-a-pull-request/SKILL.md`, replacing `plugins/
team/review.md`, keeping every pass that policy had (bugs, security, compliance, evidence,
size, nits) plus a new "Steg" section folding in what used to be the plugin's own additions.
Add `.claude/skills/testing/SKILL.md`, combining `plugins/team/skills/testing/SKILL.md`'s
policy with the evidence procedure that used to run through the old board tool's own
commands, rewritten to say evidence is posted as a pull request comment. Add `.claude/
skills/writing-a-contract/SKILL.md` from `plugins/team/skills/writing-a-contract/SKILL.md`,
updated to say the contract for an intent that spans repositories or layers is the
"Contract" section of that intent's own `spec.md`, not a new file under `intent/` (the
branch guard lets no branch add another file there). Delete `plugins/team/review.md`,
`plugins/team/skills/testing/SKILL.md` and `plugins/team/skills/writing-a-contract/
SKILL.md` once their content is carried forward.

### Step 4: Remove what only asdlc 1 read, and fix what pointed at it
- delivers: R6, R7

Delete `.claude-plugin/marketplace.json`, `asdlc.toml`, `devs/README.md`, `devs/bruk.yaml`,
`devs/example.yaml`, and what is left of `plugins/` after steps 2 and 3
(`plugins/bruk-io-steg/.claude-plugin/plugin.json`, `plugins/bruk-io-steg/README.md`,
`plugins/bruk-io-steg/commands.toml`, `plugins/bruk-io-steg/layers.toml`,
`plugins/team/.claude-plugin/plugin.json`, `plugins/team/README.md`) outright, not moved:
asdlc 1 was their only reader. Update `.github/workflows/ci.yml`'s `paths-ignore` comment to
stop crediting "the board" for pushing to main on every action, since nothing does that any
more. Reword the comments in `crates/server/src/pane.rs`, `crates/server/src/signal.rs`,
`crates/server/tests/attach.rs`, `crates/server/tests/openpty_race.rs`,
`crates/server/tests/runtime.rs`, `justfile`'s `test-openpty-race-control` recipe,
`spikes/task-1.2-wire-protocol/README.md` and its `reattach-demo` script so each now says
the evidence (and, where it names one, the reviewer's verdict) was posted as a pull request
comment or a pair of them, instead of citing the old board tool's own recording command.
None of these edits changes what the surrounding code does.

### Step 5: Move `backlog/` into `docs/`
- delivers: R4, R5

Rename `backlog/docs/doc-1` through `doc-17` (the 12 that exist) to `docs/spec/`, and
`backlog/decisions/decision-1` through `decision-11` to `docs/decisions/`, each a pure
rename with no content change. Rename the rest of `backlog/` (`tasks/`, `archive/`,
`milestones/`, `drafts/`, `config.yml`) to `docs/history/board/` at the same relative
paths, again a pure rename with no content change, so every `TASK-n` id already cited in a
code comment still resolves to a file there.

### Step 6: Point every `backlog/` reference at `docs/`
- delivers: R4, R6

Repoint every file that cited the old `backlog/docs/...` or `backlog/decisions/...` paths
to `docs/spec/...` and `docs/decisions/...`: `CLAUDE.md`; `.claude/rules/app.md`,
`architecture.md`, `binary.md`, `kernel.md`, `sdk.md`, `server.md`; `.claude/skills/
cli-design/SKILL.md`; every crate's own `CLAUDE.md` (`crates/app`, `crates/kernel`,
`crates/sdk`, `crates/server`, `crates/steg`, `crates/ui`); `crates/sdk/src/wire/mod.rs`'s
own doc comment. Update `tools/src/steg_tools/affected.py`'s docstring, which used to call
the moved folder "the board", to read "docs, intent, the old board, rules"; extend
`tools/tests/unit/test_affected.py` with cases for a change confined to
`docs/history/board/`, `docs/spec/` and `intent/`, each still selecting no crate, alongside
the existing `backlog/tasks/task-1.md` case rewritten to `docs/history/board/tasks/
task-1.md`. Run a repository-wide search for the old board's tool by name and for
`backlog/`; everywhere outside `docs/history/board/` should come back empty (what remains
there is "backlog" in a networking sense - a socket's listen backlog, an outbound queue's
backlog - in `crates/app/src/client.rs`, `crates/server/src/pane.rs`,
`crates/server/src/outbound.rs`, `crates/server/src/error.rs`, `crates/server/src/
listen.rs`, `crates/server/src/runtime/close.rs`, and the server and steg test files that
exercise them).

### Step 7: `docs/README.md` and CI's `paths-ignore` for `docs/`
- delivers: R5

Add `docs/README.md` saying `docs/history/board/` is frozen history and nothing is added to
it. Update `.github/workflows/ci.yml`'s push and pull-request `paths-ignore` from
`backlog/**`/`plugins/**` to `docs/**`/`intent/**`, with a comment explaining that `docs/`
and `intent/` carry no code `just check` runs, confirmed by `tools/`'s own selection logic,
not assumed; a push or pull request that touches both documentation and code still runs the
full job, since `paths-ignore` only skips when every changed file matches.

### Step 8: The overview sentence and CI skip for document-only pull requests
- delivers: R4

Reword the one sentence in `docs/spec/doc-1 - Spec-steg-the-overview.md`'s section 6 from
"On the board each is its own milestone, and M1's milestone holds what is left after them"
to prose that says each stopping point is tracked as an intent of its own under `intent/`,
written when it is reached, and the rest of M1 follows them - no requirement number or
wording changes. Add `paths-ignore` to the pull-request trigger in `.github/workflows/
ci.yml` (`docs/**`, `intent/**`), matching the push trigger from step 7, so a pull request
that only adds or changes an intent's documents - which is how asdlc 2 brings an intent, a
spec, a plan or a set of tasks to review - does not run the full build; `asdlc document
check` and `asdlc branch check` judge those pull requests instead.

### Step 9: Ignore the worktrees Claude Code makes inside the project
- delivers: R8

Add `.claude/worktrees/` and `.claude/settings.local.json` to `.gitignore`, so a task's or
an agent's worktree is made inside the project instead of a sibling folder that needs its
own permission rules, and the repository still tracks no local settings file of its own.

## Risks

- The bulk move in Step 5 is the riskiest step: 221 files move out of `backlog/` in one go,
  and a mis-typed destination would silently break a `TASK-n` id cited in a code comment
  (R5) or shift a spec's id (R4). Mitigated by relying on git's own rename detection (every
  move in this plan shows as a 100%-similarity rename, not an add plus a delete) and by
  `asdlc document check` catching a moved spec id that stopped matching its citations.
- Step 6's pointer sweep touches many small files one line at a time; missing one leaves a
  dangling reference to `backlog/`. Mitigated by the repository-wide search in that step and
  by R6's own check in this plan's proof, run again after the merge.
- C1 (from the spec): the intent's outcome about permission rules is only half delivered by
  this repository - the git deny rules that used to need a sibling-folder path are in Bruk's
  own user settings, outside anything this branch or a review of it can check. Step 9
  delivers only the half a repository can hold.
- C2 (from the spec): nothing in `just check`, CI or a hook stops a file being added under
  `docs/history/board/` after this move, the same way nothing stopped `backlog/` growing
  before it. `CLAUDE.md` and `docs/README.md` state the policy; no step in this plan builds
  a mechanism for it, because the spec says that is a decision for Bruk, not something this
  intent's outcome asked for.
- Renumbering or re-wording a requirement by accident while moving `docs/spec/` and
  `docs/decisions/` would break the intent's constraint that no requirement text, number or
  document id changes. Mitigated by every move being a pure rename except the one sentence
  named in Step 8, and by the constraint table in the spec itself, which is carried forward
  unchanged.

## Proof

- R1: `CLAUDE.md`'s opening section names `intent/<slug>/`, the `asdlc` commands, and says
  agents never merge; `grep -n -i -E "backlog|board|slash command" CLAUDE.md` finds nothing.
- R2: `ls .claude/rules .claude/skills` shows the rule and skill files named in this plan;
  `test -d plugins` and `test -d .claude-plugin` both fail (no such folder); `.claude/
  skills/reviewing-a-pull-request/SKILL.md` has a "Passes" section (bugs, security,
  compliance, evidence, size, nits) and a "Steg" section.
- R3: `git ls-files .asdlc/checks` prints it (tracked despite `.gitignore`'s `.asdlc/*`);
  its one line is `just check`.
- R4: `git diff --stat <merge-base> HEAD -- docs/spec docs/decisions` shows every file as a
  100%-similarity rename from `backlog/docs/...` or `backlog/decisions/...`, except
  `docs/spec/doc-1 - Spec-steg-the-overview.md`, which shows the one line changed in
  section 6; no requirement heading or id differs (`asdlc document check` would flag one
  that did).
- R5: `git log --follow --stat -- 'docs/history/board/tasks/*'` shows pure renames from
  `backlog/tasks/`; a `TASK-n` id already cited in a crate's code, for example `TASK-1.127`
  (`crates/kernel`), still resolves: `ls docs/history/board/tasks/ | grep '1\.127'` finds it.
- R6: `git ls-files backlog` prints nothing; a case-insensitive `git grep` for the old
  board tool's own file and command names finds nothing outside `docs/history/board/`.
- R7: `test -e plugins -o -e asdlc.toml -o -e devs -o -e .claude-plugin/marketplace.json`
  fails (none exist).
- R8: `grep -n "worktrees\|settings.local" .gitignore` shows both entries; `git ls-files
  .claude/settings.json .claude/settings.local.json` prints nothing.
- All requirements together: `just check` passes on this branch, and `asdlc document check`
  and `asdlc branch check` print nothing.
