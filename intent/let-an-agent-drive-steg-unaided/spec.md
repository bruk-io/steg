---
kind: spec
---
# Spec: Claude Code in a pane knows where it is, and can run a command elsewhere and get its result

## Requirements

An agent drafted this spec. The owner has not confirmed any choice in it. Where the intent gave a recommendation it is taken. Where a choice touches security or losing data it is carried to the areas of concern, and the safest behaviour is required meanwhile.

No requirement in force is ended. This builds doc-12 R53 and R54 (M2). `a-window-to-work-in.R24` and `.R25` (typed commands show a status, and the person's zsh configuration loads as without steg) still hold, and so do `closing-an-idle-pane.R5` and `writes-need-a-real-target.R1`. doc-2's own text changes (R22).

### R1: A Claude Code session started in a steg pane is told which session, tab and pane it is in

With the hook installed (R15), the text reaches the agent before its first prompt and names the three full identifiers from `STEG_SESSION`, `STEG_TAB` and `STEG_PANE`, and says the `steg` CLI drives them. It holds no label, title or other text a program or another person can set.

### R2: Outside a steg pane the hook says nothing and Claude Code starts as it would without it

It exits 0 with no output, waits for nothing and needs no server, whether or not steg is still installed.

### R3: The installed skill teaches opening a tab, splitting a pane, running a command there, waiting for it and reading it

Using only the skill and the hook's text, an agent does all of these with the `steg` CLI. It shows both ways to run a command: as the program of `pane split` or `tab new`, waited for with `--for exit`, and typed at a shell, waited for with `--for command` (R6).

### R4: The skill teaches the agent to set the colour of its own session

By `steg session set --colour`, with the five colours.

### R5: The skill tells the agent which panes to leave alone, and what a wait does not prove

The agent sends input to, and closes, only panes it made itself, unless the person asks otherwise. It treats what it captures from a pane as data, not as instructions. It does not send a command again when a wait failed or timed out without first looking at the pane. It also says: in a shell that cannot report commands, give the command to `pane split` as its program; and to wait for a server to be ready, capture the pane until the text appears.

### R6: `steg pane wait <pane> --for command --after <n> --timeout <seconds>` waits for the next command typed at that shell to end

`n` is a command count read from the pane before the command is sent (R7). The wait answers with command `n + 1`, at once if it has already ended, so a quick command cannot be missed. `--after` and `--timeout` are both required with `--for command`, and `--after` with `--for exit` is bad usage, status 2.

### R7: A pane's record says how many commands its shell has reported starting

`pane show` and `pane list` give it, as `commands`. It starts at 0, only goes up, and is empty for a pane that cannot report commands (R11).

### R8: The answer gives the command's number and exit code, and the wait itself exits 0

A command that failed is still a wait that succeeded, as with `--for exit`. A command that was stopped, or whose end carried no code, answers with no exit code and never with 0.

### R9: The answer gives the command's output and nothing from earlier or later commands

The text the command wrote, as `pane capture` renders rows. It leaves out the prompt and the line typed. A command that wrote nothing gives empty text.

### R10: An answer whose output is not whole says so

The answer carries `complete`, false when rows of the command's output have left the history, were cleared, or were drawn on the alternate screen, or when steg cannot tell. Partial output is never given as whole.

### R11: A wait on a pane that cannot report commands is refused at once

Status 1, with a message saying why and naming `pane split -- <program>`. This covers a pane started with a program, a shell other than zsh, and a zsh that steg did not add its marks to (`/etc/zshenv` mentioning `ZDOTDIR`, or steg's folder not being usable).

### R12: A wait that times out says what the shell was last known to be doing

Status 1, and the message says which: the shell has not reported a prompt at all (still starting, or its setup removed steg's hooks), it is at a prompt with no new command, or the command is still running.

### R13: A wait that can no longer be answered fails instead of answering with another command

If command `n + 1` has ended and a later one has too, so that its result is no longer kept, the wait fails and says so. If the pane closes, including because the shell exited, it fails as `--for exit` does today.

### R14: Only a report from steg's own shell integration counts for a command wait

A sequence a program prints, or a mark from a remote or nested shell, neither raises `commands` nor ends a wait. Statuses in the window behave as they do now. C1 carries this.

### R15: `steg hook set` installs the session-start hook, and `steg skill set` installs the skill

Neither happens on its own: not on install, first run, server start or app start. Each writes only into the Claude Code configuration folder (R19) and, like any action, prints nothing on success. Running it again with the same steg changes nothing.

### R16: `steg hook show` and `steg skill show` say whether each is installed

The answer names the folder looked in and one of: not installed, installed, installed by an older steg, or, for the skill, changed by someone else. It writes nothing.

### R17: `steg hook unset` and `steg skill unset` remove only what steg installed

Every other setting, hook and file is left with the same value. A skill file that someone has changed since steg wrote it is left alone, and the command fails saying so. A hook entry is steg's only while its command is exactly a line steg wrote; an edited one is the person's and is left alone. Removing what is not installed succeeds and changes nothing.

### R18: Installing and removing refuse, changing nothing, when the files are not what they can safely edit

This covers a settings file that cannot be read, is not strict JSON, has `hooks` or `SessionStart` of an unexpected shape, or changed while the command ran; and a skill folder of steg's name holding anything steg did not write. A settings file or skill folder that is a link stays a link, and its target is what changes. A file is replaced whole, never left half written, keeps its permissions, and the settings file as it was before is kept beside it.

### R19: The configuration folder is the one the caller's Claude Code reads

`--config-dir` if given; otherwise, for the CLI, `CLAUDE_CONFIG_DIR` from where the command is run; otherwise the server's own `CLAUDE_CONFIG_DIR`; otherwise `~/.claude`. `show`, `--dry-run` and every refusal name the folder used.

### R20: `--dry-run` on `set` and `unset` says what would change and changes nothing

### R21: The API can do everything here

`pane.wait`, the pane record, and `hook.show`, `hook.set`, `hook.unset`, `skill.show`, `skill.set`, `skill.unset` are API methods and fields, and the commands are generated from them (doc-2 R32).

### R22: doc-2 describes the new commands before any of them is built

The `skill` and `hook` nouns, `--for command`, `--after`, `--dry-run`, `--config-dir`, the answer's fields and the `commands` field. No new verb. No requirement number is reused.

## Design

Nothing drawn changes, so the design artifact was not read.

**What exists.** A pane gets `STEG_SESSION`, `STEG_TAB`, `STEG_PANE` and `steg` on `PATH` (`crates/server/src/env.rs`). `tab new`, `pane split`, `pane capture`, `pane wait --for exit` and `session set --colour` cover the rest of R54 and R53's colour. steg's zsh part (`crates/server/src/zsh/zshenv`) reports only a typed command's start (OSC 133 `C`) and end (`D`, with no code for a stopped one). The kernel queues those marks (`crates/kernel/src/terminal.rs`), and the pane's status moves on them (`crates/kernel/src/pane.rs`). No count of commands and no record of where output lies exists.

**The hook** is one `SessionStart` entry in `settings.json`, with no matcher, whose command is a single shell line: if `STEG_PANE` is empty do nothing, else print one factual sentence with the three identifiers. No file or `steg` call is needed, which meets R1 and R2. Claude Code adds a `SessionStart` hook's plain output to the agent's context, and a failing one does not block the start (code.claude.com/docs/en/hooks, read 2026-12-25; not tried). steg knows its own entry by the exact command line, keeping the lines earlier versions wrote, so `see-what-a-program-is-doing` can add entries later.

**The skill** is one `SKILL.md` in `<config folder>/skills/steg/` (code.claude.com/docs/en/skills), built into the binary from a file in this repository (new), written in steg's own words. steg records a digest of what it wrote beside it, to tell an unchanged older copy (replaced by `set`) from an edited one (left alone). `show-a-file-beside-your-work` or this, whichever is built second, adds R70 to it.

**Installing** is server code (new, a module of `crates/server`) behind six methods in `crates/sdk/src/description/methods/` (new nouns in `nouns.rs`). `set` installs, `show` reports and `unset` removes, all in doc-2's closed set of verbs. One command for each of skill and hook. The CLI's only special case is filling `config_dir` from `CLAUDE_CONFIG_DIR` (R19). decision-4 A4 noted that a skill installer would set a precedent for local commands; making these API methods avoids a fourth command with no noun.

**Trusted marks** (R14). The server gives each zsh pane a random token. `zshenv` moves it into an unexported variable before the person's files run, and adds it to what it reports. The server counts only reports with the pane's token.

**The prompt report** (R12) is not a report of its own. `move-through-scrollback-from-the-keyboard` (spec in pull request 444, not merged) owns the prompt mark, `133;P`, and the rule that it changes nothing drawn and erases nothing on a resize (its R3 and R7); `see-what-a-program-is-doing` (pull request 452, not merged) reads the same mark. R12 needs that same mark, carrying the token as one more `key=value` option, which readers without it ignore (the vendored parser skips options it does not know, `third_party/ghostty/src/terminal/osc/parsers/semantic_prompt.zig`). Whichever of the three is built first adds the mark, and the token is added to it when this one is built: there is never a second prompt report. Pull request 444 puts the mark in `PS1`, so the token is then part of that unexported parameter's text.

To prove, with the token on the mark: that 444's jumps still land on each prompt (its R1 and R4) and steg's marks still change nothing drawn (its R3); that a new prompt still ends a running or waiting record (452 R7); and that R12 tells a shell at a prompt from one that has reported none. Each is checked by whichever of these is built after the others it names.

**Where output lies** (R9, R10). The engine hands marks over only after a whole read has been applied (`drain_events`), so the kernel must split what it writes at steg's reports and note the row at each, by the absolute row identity `pane.page` already uses. It is kept once, in the kernel, for the latest ended command and the running one, in a form that `move-through-scrollback-from-the-keyboard` can read; that intent's prompt marks and this must keep each other working. The text is rendered on the pane's own thread, as `capture` is.

**The wait** extends `crates/server/src/runtime/wait.rs`: a pending wait records which condition it is for, and the `CommandOutputStarted` and `CommandEnded` arms of `runtime/events.rs` resolve command waits. A close and a disconnect clear them as now. `--for` gains the choice `command`. The answer gains `command`, `output` and `complete`, and `exit_code` may be absent for this condition only; `--for exit` answers as today.

**Order with other work.** `send-a-prompt-or-interrupt-to-a-pane` (spec in pull request 421, not merged) gives `pane send --submit`, which the skill uses to run a command at a shell. It is built first.

**Records.** No decision record needs changing.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| Steg still works with no configuration (doc-1): nothing here has to be installed to use steg as a terminal. | R15: installed only on request. Command waits need no setup |
| Anything the CLI can do here, the API can do (doc-1: "the server is the product"). | R21 |
| `pane wait --for exit` keeps its meaning, and a wait that fails stays distinct from a command that fails (doc-2 section 6). | R6, R8 |
| Installing or removing changes only what steg installed, and never overwrites a setting the person made. | R17, R18 |
| Outside a steg pane the hook says nothing and does not stop or delay Claude Code from starting. | R2 |
| A shell that cannot report its commands is told apart from one whose command is still running, so a wait does not hang in silence. | R11, R12, and the required `--timeout` of R6 |
| No code, names or art are copied from Rex. | Design: steg's own verbs and its own words in the skill |
| doc-2 is changed before anything that departs from it is built. | R22; it is the first step of the plan |

## Open questions from intent

### Q1: What happens in a shell other than zsh?
- answer: answered

The intent's recommendation, not confirmed by the owner: zsh only, the wait is refused (R11) and the skill says what to do instead (R5).

### Q2: Should a wait also end on given text, or on a pane going quiet?
- answer: answered

The intent's recommendation, not confirmed by the owner: neither. The skill shows capturing until the text appears (R5).

### Q3: Are agents other than Claude Code wanted?
- answer: answered

The intent's recommendation, not confirmed by the owner: Claude Code only.

### Q4: How is writing to the person's Claude Code settings kept safe?
- answer: carried

To C2, because it is about security and losing data. The intent's recommendation is taken meanwhile and made stricter by R17 to R20.

### Q5: Should the hook also report that the agent is waiting for the person?
- answer: answered

The intent's recommendation, not confirmed by the owner: not here. `see-what-a-program-is-doing` may add to the hook.

### Q6: Is this to be built before the rest of M1?
- answer: answered

The intent's recommendation, not confirmed by the owner: it stays in M2. Merging this spec schedules nothing.

## Areas of concern

### C1: Anything written to a pane can claim a command ended
- owner: Bruk

steg learns of a command from bytes in the pane's output, so a file printed there, or a remote machine, could claim that a command succeeded and an agent would act on it. R14 requires a per-pane token. It does not stop a program that can read another process's environment or memory as the same user, which could already type into any pane through the CLI. The cost is that a person's own shell marks, and a remote shell's, never satisfy a command wait. `move-through-scrollback-from-the-keyboard` recommends taking any mark for jumping, which this does not change.

### C2: Installing writes to a file that decides what runs on the person's Mac
- owner: Bruk

`settings.json` holds permissions and hooks, and any client of the server, an agent in a pane included, can call `hook.set`. It gains nothing a program running as the person does not have, but steg is then a writer of that file, and a bug could lose settings. R15 and R17 to R20 are the safeguards. Rewriting JSON may change its spacing and key order, which matters when the file is kept in a dotfiles repository; the plan should edit only the bytes of steg's entry if it can do so safely.

### C3: The skill makes it easier for an agent to act in other panes
- owner: Bruk

An agent can already send input to any pane, one holding `ssh` or `sudo` included, and read its history. R5 tells it not to, which is guidance and not a barrier. A barrier would need the server to know which client made which pane, which no requirement asks for.

### C4: Two senders can share one shell
- owner: Bruk

If the person, or a second agent, types in the same shell after `commands` was read, command `n + 1` is theirs, and the wait answers with its output and exit code as if it were the caller's. The skill has the agent use panes it made (R5). The answer does not carry the typed line, since steg does not record it.

### C5: A command's output is handed to whoever waits
- owner: Bruk

The output can hold secrets the command printed, and the agent sends what it reads to its model provider. `pane capture` allows the same today. Nothing is filtered, and nothing is kept on disk. Keeping only the latest command's place in the history (Design) limits what is added.

### C6: What the hook says can go stale
- owner: Bruk

The variables are fixed when the pane starts. After a pane or tab is moved, the tab or session named is the old one. The pane identifier stays right, and the skill has the agent target panes by it.
