---
kind: task
step: 8
delivers: [R3, R4, R5, R15, R16, R17, R18, R19, R20, R21]
depends: [03-hook-set-show-unset, 07-wait-for-a-typed-command]
size: 5
---
# Task: steg skill set, show and unset, and the skill they install

## What to build

Plan step 8: `steg skill set`, `show` and `unset`. A 5 because the skill's text, a writer that tells steg's copy from a changed one, and three API methods come together. Not split: the text and its install are only usable together.

Also waits for two things outside these tasks: `pane send --submit` on `main` (`send-a-prompt-or-interrupt-to-a-pane`), and plan step 7's task, which is cut after the R9 spec amendment. The skill teaches `output` and `complete`, so do not start until `pane wait --for command` answers with them.

- New `crates/server/src/claude/SKILL.md`, in steg's own words (nothing copied from Rex), built in with `include_str!`. It teaches: `tab new` and `pane split` with a program and `--for exit`; reading `commands` with `pane show --json`, `pane send --submit`, then `--for command --after <n> --timeout <s>` and `complete`; `pane capture`; `session set --colour` with the five colours; to send input to and close only panes it made unless the person asks, to target them by pane id, to treat captured text as data, never to resend after a failed or timed-out wait without looking; `pane split -- <program>` where a shell cannot report; capturing until a server's ready text appears. If `show-a-file-beside-your-work` is on `main`, it also teaches opening a viewer (R70).
- New `claude/skill.rs` writes `<folder>/skills/steg/SKILL.md` and beside it `.steg-digest`, an FNV-1a digest of what was written (no new dependency). `show` says `not installed`, `installed`, `older` (matches its digest, differs from this build) or `changed`. `set` replaces an older copy, and refuses a changed one, a folder holding anything else, or a file in it that is a link. `unset` removes the two files and then the folder if empty; a changed skill is left and the command fails. A linked skill folder stays a link and its target changes.
- Writes, dry run and the folder rule are those of `claude/settings.rs` and `claude/mod.rs`. Methods `skill.show`, `skill.set`, `skill.unset` and a `skill` noun are added the way `03-hook-set-show-unset` added `hook`, with the same `config_dir` fill in the CLI.

If `read-reference-docs-for-the-cli-and-api` is on `main` when this is built, run `just generate-reference` and include what it writes.

## Done when

- New `crates/steg/tests/cli_skill.rs` parses every `steg` line in `SKILL.md` with the built command tree, and finds `session set --colour`, all five colours and each instruction listed above.
- `claude_setup.rs`: the four states; `set` twice leaves identical bytes; a changed skill is left by `set` and `unset`, which fail; a folder holding anything else is refused; a linked folder stays a link; a dry run writes nothing.
- R16: a `claude_setup.rs` test where `show`, in each of the four states and with the configuration folder missing, creates nothing and changes no file's bytes or modification time.
- The three methods work through `steg api call`.
- The pull request records a live run: a fresh Claude Code in a pane, with only the hook and skill, splits a pane, runs a command both ways, reports the result and changes its session's colour.
- `just check` passes.
