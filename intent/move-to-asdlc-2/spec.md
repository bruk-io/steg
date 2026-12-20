---
kind: spec
---
# Spec: Steg's work is tracked with asdlc 2, and nothing of the old board's tool remains

## Requirements

This is a small intent. It is built on one branch, `change/move-to-asdlc-2`, planned first
rather than cut into tasks.

### R1: Root `CLAUDE.md` tracks work under `intent/` and says nothing of a board

It describes work as documents under `intent/<slug>/`, each accepted by a person merging
its pull request, and names `asdlc` commands (`asdlc intent new`, `spec new`, `plan new`,
`task new`, `task start`) as how they are made. It says nothing of a board, a board tool,
or a slash command for accepting or approving.

### R2: The rules, skills and review policy load with no plugin and no asdlc 1 hook

Claude Code loads them straight from the repository: rules under `.claude/rules/`, skills
under `.claude/skills/`, with no `.claude-plugin/`, no `plugins/` folder, and no hook that
asdlc 1 used to register them. The review policy is the skill
`.claude/skills/reviewing-a-pull-request/SKILL.md`.

### R3: `asdlc task start` can start a task in steg

`.asdlc/checks` is a tracked file on `main`, read by asdlc before it starts a task, and
holds the one line `just check`.

### R4: The product's spec documents and decision records keep their ids and requirements, only their location moves

The 12 spec documents are under `docs/spec/` (`doc-1` through `doc-17`, by id) and the 11
decision records are under `docs/decisions/`, each at the same id, with the same
requirement numbers as before the move. No requirement's wording changed in the move.

### R5: The old board's tasks are kept, unchanged, under `docs/history/board/`

Every file that was a task, milestone, draft or archived document on the old board is
under `docs/history/board/`, byte-for-byte as it read before the move, so a `TASK-n` id
cited in a code comment still resolves. Nothing is added there after the move.

### R6: No `backlog/` folder, and no file outside `docs/history/board/` names the old board's tool

There is no `backlog/` folder anywhere in the repository. Outside `docs/history/board/`,
no file names the old board's tool or says that work or a spec lives on a board; a code
comment that used to cite evidence recorded through that tool's command now says it was
recorded as a pull request comment instead.

### R7: The asdlc 1 configuration and the old plugins are gone

`plugins/`, `asdlc.toml`, `devs/` and `.claude-plugin/marketplace.json` do not exist in
the repository.

### R8: Task worktrees are made inside the project, needing no permission rule for a folder outside it

`.gitignore` excludes `.claude/worktrees/`, where a task's or an agent's worktree is made,
from version control; the repository keeps no local settings file of its own (no
`.claude/settings.json`, no `.claude/settings.local.json`).

## Design

### The top level (R1, R7)

`CLAUDE.md` opens by saying work is tracked with asdlc 2, as documents under `intent/<slug>/`,
each added on a branch named for it and accepted by a merge; it lists the `asdlc` commands
that make those documents and says agents never merge. It no longer mentions the old board,
`backlog/`, or a slash command for accepting or approving. `plugins/`, `asdlc.toml`, `devs/`
and `.claude-plugin/marketplace.json` are deleted outright, not moved: asdlc 1 was their only
reader and asdlc 2 reads none of them.

### Rules and skills, with no plugin (R2)

`.claude/rules/` and `.claude/skills/` hold what `plugins/team/` and `plugins/bruk-io-steg/`
held, so Claude Code loads them directly with no plugin and no hook. Some files are pure
renames that git tracked as such (`plugins/bruk-io-steg/rules/binary.md` to
`.claude/rules/binary.md`; `plugins/team/skills/cli-design/SKILL.md` to
`.claude/skills/cli-design/SKILL.md`); others fold two plugins' files into one, for example
`.claude/rules/testing.md` and `.claude/rules/testing-python.md` (new files combining
`plugins/team/rules/testing.md` and `plugins/bruk-io-steg/rules/testing-python.md`), and
`.claude/rules/kernel.md` and `.claude/rules/sdk.md` (existing files, each gaining the lines
that used to live only in the plugin's copy). The review policy becomes
`.claude/skills/reviewing-a-pull-request/SKILL.md`, replacing `plugins/team/review.md`; it
still has every pass that policy had (bugs, security, compliance, evidence, size, nits), plus
the "Steg" section folding in what used to be the plugin's own additions. `.claude/rules/
testing.md` and `.claude/rules/testing-python.md` (new, combining `plugins/team/rules/
testing.md` with `plugins/bruk-io-steg/rules/testing-python.md`), `.claude/rules/tools.md`
(new, from `plugins/bruk-io-steg/rules/tools.md`) and `.claude/skills/testing/SKILL.md`
(new, 196 lines, combining `plugins/team/skills/testing/SKILL.md`'s policy with the evidence
procedure that used to run through the old board tool's own commands) carry the same content
forward, rewritten to cite `.claude/` paths and pull-request comments instead of a plugin
path or that tool's commands. The contract for an intent that spans repositories or layers is
now the "Contract" section of that intent's own `spec.md`, written up in `.claude/skills/
writing-a-contract/SKILL.md` and its companion `contract.md` (renamed from `plugins/team/
templates/contract.md`) - a section, not a new file under `intent/`, because the branch guard
lets no branch add another file there.

Every comment that used to cite evidence recorded through the old board tool's own command
(`crates/server/tests/attach.rs`, `crates/server/tests/runtime.rs`,
`crates/server/tests/openpty_race.rs`, `crates/server/src/signal.rs`,
`crates/server/src/pane.rs`, `justfile`'s `test-openpty-race-control` recipe,
`spikes/task-1.2-wire-protocol/README.md` and its `reattach-demo` script) now says the
evidence and the reviewer's verdict were posted as pull request comments instead - matching
how `reviewing-a-pull-request/SKILL.md` and `.claude/skills/testing/SKILL.md` say a review and
its evidence are posted. None of these edits changes what the surrounding code does; each is a
doc comment, a module comment or a shell comment.

### `.asdlc/checks` and CI (R3)

`.asdlc/checks` is a new, tracked file holding `just check`, exempted from `.gitignore`'s
`.asdlc/*` so asdlc can read it from `main` before starting a task. `.github/workflows/ci.yml`
gained a `paths-ignore` for `docs/**` and `intent/**` on both the pull-request and push
triggers: an intent, a spec, a plan or a set of tasks is a pull request that changes only
Markdown under `intent/`, and asdlc 2 brings four of those before any code, judged by
`asdlc document check` and `asdlc branch check`, not by `just check`; a push or pull request
that touches `docs/**` together with code still runs the full job, since `paths-ignore` only
skips when every changed file matches. `just check` passed on this branch.

### `docs/spec/`, `docs/decisions/` and `docs/history/board/` (R4, R5)

`backlog/docs/doc-1` through `doc-17` move to `docs/spec/`, and `backlog/decisions/decision-1`
through `decision-11` move to `docs/decisions/`, each a pure rename with no content change,
except `doc-1`: one sentence in its section 6 is reworded, from "On the board each is its own
milestone, and M1's milestone holds what is left after them" to "Each is tracked as an intent
of its own under `intent/`, written when it is reached, and the rest of M1 follows them." That
is prose describing how the stopping points are tracked, not requirement text: no requirement
number, requirement wording or document id changed anywhere in the move, in `doc-1` or
elsewhere.

`backlog/` itself (its milestones, tasks, drafts and archive, and `config.yml`) moves whole to
`docs/history/board/`, again a pure rename with no content change, so every `TASK-n` id in a
code comment (crates/kernel, crates/server, crates/sdk, crates/steg, crates/app, and
`tools/src/steg_tools/affected.py`'s tests) still resolves to a file there. `docs/README.md`
(new) says `docs/history/board/` is frozen history and nothing is added to it.

Every crate's own `CLAUDE.md` (`crates/app`, `crates/kernel`, `crates/sdk`, `crates/server`,
`crates/steg`, `crates/ui`) and the rule files that cite a spec or a decision by path
(`.claude/rules/architecture.md`, `.claude/rules/binary.md`, `.claude/rules/kernel.md`,
`.claude/rules/sdk.md`, `.claude/rules/server.md`, and `crates/sdk/src/wire/mod.rs`'s own doc
comment) were repointed from `backlog/docs/...` and `backlog/decisions/...` to
`docs/spec/...` and `docs/decisions/...`.

### No `backlog/` folder, nothing naming the old board's tool (R6)

`tools/src/steg_tools/affected.py` and its test no longer call the moved folder "the board";
its docstring now reads "docs, intent, the old board, rules", and its tests assert `"none"`
for a change confined to `docs/history/board/`, `docs/spec/` or `intent/`. A search of the
repository for the old board's tool by name, and for the folder it kept, found no hits outside
`docs/history/board/` (where "backlog" also appears only in a networking sense - a socket's
listen backlog, an outbound queue's backlog - in `crates/app/src/client.rs`,
`crates/server/src/pane.rs`, `crates/server/src/outbound.rs`, `crates/server/src/error.rs`,
`crates/server/src/listen.rs`, `crates/server/src/runtime/close.rs`,
`crates/server/tests/runtime.rs`, `crates/server/tests/attach.rs`,
`crates/server/tests/accept_backoff.rs`, `crates/server/tests/routing.rs`,
`crates/steg/tests/cli_connection_arbitration.rs` and `crates/steg/tests/server_start.rs` -
none of it is the old board).

### Worktrees inside the project (R8)

`.gitignore` gained `.claude/worktrees/` (and `.claude/settings.local.json`), so a task's or an
agent's worktree is made inside the project; this spec itself was written from one
(`.claude/worktrees/agent-aed8515d5d82aecd5`). The repository tracks no local settings file of
its own, on this branch or before it. The intent's outcome goes further than this: "a worker
can build a task in steg with no permission rule that names a folder outside the project" is
also a statement about where permission rules live, and that half is Bruk's own user settings,
which is outside this repository and this branch - see area of concern C1.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| No change to what any crate does: comments, documents, rules and configuration only. | R1-R8 together: every file the branch touches is a document, a comment, a rule, a skill or configuration (`CLAUDE.md`, `.claude/`, `.asdlc/`, `.github/`, `docs/`, `.gitignore`, `justfile`, crate `CLAUDE.md` files, and doc-comments in `crates/sdk/src/wire/mod.rs`, `crates/server/src/pane.rs`, `crates/server/src/signal.rs`, `crates/server/tests/attach.rs`, `crates/server/tests/openpty_race.rs`); `tools/src/steg_tools/affected.py` and its test change only a docstring and added test cases for the new paths, not the selection logic itself. |
| No requirement text, requirement number or document id changes. | R4. Every spec and decision move is a pure rename (0 content diff) except `doc-1`'s one reworded sentence in section 6, which is prose about how stopping points are tracked, not requirement text - see Design, "`docs/spec/`, `docs/decisions/` and `docs/history/board/`". |
| `just check` passes. | `just check` ran green on this branch. |
| Every rule and every pass of the review policy that exists today still exists afterwards. | R2. Every pass (bugs, security, compliance, evidence, size, nits) and the "Steg" section are in `.claude/skills/reviewing-a-pull-request/SKILL.md`; every rule file that existed under `plugins/team/` or `plugins/bruk-io-steg/` has its content in a file under `.claude/rules/`, listed in Design. |
| The three pull requests open under old task names (99, 100, 101) stay mergeable. | Verified directly: `gh pr diff <n> --repo bruk-io/steg --name-only` for 99 (`crates/app/src/model.rs`, `crates/kernel/src/terminal.rs`), 100 (`crates/sdk/src/local_socket.rs`, `crates/sdk/src/wire/connection.rs`, `crates/sdk/src/wire/handshake.rs`, `crates/server/src/connection.rs`, `crates/server/src/dispatch/mod.rs`, `crates/steg/src/cli/connect.rs`, `crates/steg/tests/cli_terminal_context.rs`) and 101 (`crates/app/src/terminal_element.rs`) touch none of the 281 paths this branch moves, deletes or edits. |

## Open questions from intent

The intent has no open questions.

## Areas of concern

### C1: The intent's outcome about permission rules is only half delivered by this repository
- owner: Bruk

The intent's outcome reads "a worker can build a task in steg with no permission rule that
names a folder outside the project." This branch delivers the half a repository can hold:
worktrees made inside the project (`.gitignore`'s `.claude/worktrees/`) and no local settings
file for a permission rule to live in. The other half - the git deny rules that used to sit in
that local settings file - now lives in Bruk's own user settings, outside this repository and
outside anything a command run against this branch can check. R8 is written to what this
branch delivers and can be checked here; whether the permission rules were in fact moved to
Bruk's user settings, and stay reduced the way he wants, is something only Bruk can confirm
and keep current, not this spec or a future review of this repository.

### C2: `docs/history/board/` staying frozen is a policy, not a mechanism
- owner: Bruk

`CLAUDE.md` and `docs/README.md` say nothing is added under `docs/history/board/`, but nothing
in `just check`, CI or a hook refuses a file added there - the same way nothing stopped
`backlog/` growing by about 150 task files before this move. If that matters enough to enforce,
rather than state, it is a decision for Bruk to make and a follow-up to raise, not something
this intent's outcome asked for or this branch built.
