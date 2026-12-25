---
kind: spec
---
# Spec: A person or agent can show a file in a pane beside the current one

An agent drafted this spec from an intent an agent drafted. Where it takes a recommendation or makes a choice of its own, the owner has not confirmed it.

A "viewer pane" below is a pane made by `steg pane split --file`. It is "of a file" or "of piped content".

## Requirements

### R1: `steg pane split --file <path>` shows the file in a new pane beside the target

With no target that is the pane the command ran in. The new pane is to the right unless `--direction` says otherwise, runs `less` with no configuration, and its identifier is printed (doc-12 R63).

Checked by: a command-line test in a steg pane that reads the file's first line back from the new pane with `pane capture`, with no config and no setting.

### R2: `--tab` shows the file in a new tab

The tab is made in the target pane's session and holds only the viewer pane.

Checked by: a command-line test.

### R3: Showing a file leaves focus where it was unless `--focus` is given

With or without `--tab`, and when a pane is reused, neither the current pane nor the current tab changes, and keys typed in the window go where they went before. With `--focus` the viewer pane, and its tab, become current. An API request with `file` or `content` and no `focus` does not move focus. A split with no file keeps its default of taking focus (doc-12 R64, decision-4 B1).

Checked by: server tests of each case, and of a split with no file.

### R4: A relative path is read from the folder the command is run in

The same file is shown whatever folder the server or the target pane is in.

Checked by: a command-line test run from a folder that is neither.

### R5: A file that cannot be shown as text makes nothing

A path that is missing, that the person cannot read, that is not a regular file (a folder, a device, a named pipe), or whose first 64 KiB hold a zero byte or are not UTF-8 (a character cut at the end allowed) is refused with status 1 and a message that says which. No pane or tab is made, and nothing already shown changes.

Checked by: a server test of each case, with the tree compared before and after.

### R6: Any text file is shown, whatever its name

No list of extensions decides it. An empty file is text. Markdown and diffs show as their plain text.

Checked by: a test of a file with no extension, one with an unknown one, an empty one and a `.md` one.

### R7: Showing a file already shown in the same tab reuses its pane

The command prints that pane's identifier and makes no pane. A running viewer is left as it is, with its place, scroll position and label. "The same file" is the same after links and `..` are resolved. The tab is the target pane's. `--no-reuse` makes another pane, and `--tab` always makes a new tab. If two panes of the tab show the file, the first in the tab's order (doc-15 R112) is the one (doc-12 R67).

Checked by: server tests of a second show by the same path and by a link to it, of the same file in another tab, of `--no-reuse`, of `--tab`, and of two requests made at once, which make one pane.

### R8: Reusing a viewer pane whose viewer has ended shows the file again

The viewer is started again in the same pane, which keeps its identifier and place.

Checked by: a test that quits the viewer, shows the file again and reads it from the same pane.

### R9: `steg pane set --file <path>` replaces what a viewer pane shows

The pane keeps its identifier and place, shows the new file from its start, and counts as showing that file for R7. It works whether or not the old viewer has ended, and it is how a changed file is read again. A file refused by R5 leaves the pane as it was, its other properties included (doc-12 R67).

Checked by: server tests of a running and an ended viewer, of the same file after it has changed, and of each refusal.

### R10: `pane set --file` on any other pane is refused

A shell pane, or a pane started with a program of its own, is refused with status 1. Its program keeps running and nothing about it changes. No flag overrides this.

Checked by: a server test with a shell running a foreground job and with a command pane, each still running afterwards.

### R11: `--file - --type <name>` shows what is piped in

It works on `pane split` and `pane set`. `--type` is required and the name is kept on the pane's record. With no config every name is shown as plain text. Content with a zero byte or that is not UTF-8 is refused with status 1 (doc-12 R68).

Checked by: command-line tests of both commands, of the recorded type, and of each refusal.

### R12: Piped content over 1 MiB is refused

The refusal is status 1 and says the limit. Nothing is made or changed, and no part of the content is shown.

Checked by: a test at the limit and one byte over.

### R13: steg writes piped content to no file

It is held in the server's memory, for that pane, until the pane closes, shows something else or the server stops. No file on disk holds it at any time, and no log holds any of it.

Checked by: a test that shows a marked string and searches the server's runtime, temporary and home folders for it while the viewer runs, after it ends and after the pane closes, and an inspection of the code path for any write of it.

### R14: Piped content always gets a new pane

`pane split --file -` never reuses one. To change what a pane shows, name it in `pane set --file -` (doc-12 R67, R68).

Checked by: a test that pipes the same content twice and finds two panes.

### R15: Nothing in a viewer pane can edit a file, run a program or open another file

This holds for the keys typed or sent to it, whatever the person's `LESS*` variables, lesskey files, `VISUAL` or `EDITOR` say. The viewer writes no file, a history file included (doc-12 R71).

Checked by: a server test with a hostile environment and lesskey file that sends the keys for edit, examine, shell, pipe and log, and finds no new process and no new or changed file.

### R16: What a shown file holds cannot command the terminal

An escape sequence or control character in a file or in piped content is shown as visible text. It sets no colour or title, writes nothing to the clipboard and draws no link, whatever the person's `LESS*` variables say and whatever is typed or sent to the viewer, an option changed from inside it included.

Checked by: a test showing content with a colour sequence, a title sequence, OSC 8, OSC 52 and U+009B, run with `LESS=-r` set and then with `-r` and `-R` typed into the viewer, that reads the screen, the pane's title and what a client is told to copy.

### R17: A viewer pane is closed with `steg pane close`

While the viewer runs, this is a pane with a program of its own, so it needs `--force` and the window asks first, as for any such pane. Once the viewer has ended it closes without.

Checked by: a command-line test of each case.

### R18: The API does all of this, and a pane's record says what it shows

`pane.split` and `pane.set` take the file or the content, and the type. `pane.show` and `pane.list` give a viewer pane its file's resolved path, or that it shows piped content, and the type. Content is never in a record or an event.

Checked by: server tests through the API of R1, R9 and R11, and of the records.

### R19: A wrong mix of flags is bad usage and does nothing

Status 2 for: `--file` with a program after `--` or with `--cwd`; `--tab` with `--direction`; `--file -` without `--type`; `--type` without `--file -`; and `--tab`, `--reuse` or `--no-reuse` without `--file`.

Checked by: a command-line test of each, with the tree unchanged.

### R20: `--help` explains the new flags

The help of both commands says what `--file` shows, that focus does not move by default with it, and how `-` and `--type` are used.

Checked by: a command-line test of the two help texts.

## Design

**A viewer pane is a command pane.** Its program is `/usr/bin/less`, named by that path so that nothing on `PATH` stands in for it, given the file after `--` and never through a shell. So it stays when it ends (doc-15 R97), `pane start` and the window's Return run it again (`a-window-to-work-in` R50, R52), and closing it follows `closing-an-idle-pane` R3 unchanged. No requirement is ended.

**What it shows** is a fact of the pane, held by the kernel (`crates/kernel/src/pane.rs`, `tree.rs`): a resolved path, or piped content with its type. It is what R7, R9, R10 and R18 read. Finding a pane to reuse and making one happen under the server's one lock.

**The viewer's environment** is the pane's usual one (`crates/server/src/env.rs`, `runtime/start.rs`) with every variable whose name starts `LESS` removed, then `LESSSECURE=1` and `LESSCHARSET=utf-8` set. The `less` manual on macOS (less 668, `man less`, SECURITY) says secure mode turns off edit, examine, glob, history, lesskey, lessopen, logfile, osc8, pipe, shell, stop and tags. It was read, not tried: R15 and R16 are the proof. `less` needs `-f` or the like so that it does not stop to ask about a file with control characters.

**The environment is not enough for R16.** The same manual says an option can be changed from inside `less` by typing `-` and its letter, and secure mode does not list that, so `-r` typed or sent would pass control characters through. The proposal is that steg gives `less` the content with control characters already written out as text, by the same road as piped content below, for files too. Turning the option keys off is the other way, if `less` allows it in secure mode. The plan chooses, and R16 holds either way. If `less` is given a copy, the pane still shows and reports the file's own path.

**Piped content** cannot go to `less` on its standard input, which is the pane's terminal (`crates/server/src/pty.rs`). The proposal is a named pipe in a folder only the owner can read, removed once `less` has opened it and filled again for each run. That `less` reads one well has not been tried; the plan proves it, or finds another way that meets R13.

**Changes, by file.**

- `crates/sdk/src/description/methods/pane.rs`: `file`, `content`, `type`, `tab` and `reuse` on `pane.split`; `file`, `content` and `type` on `pane.set`. `focus` defaults off when a file or content is given. `crates/sdk/src/record.rs`: the new record fields, placed by `a-command-line-a-person-can-read` R5 and only added.
- `crates/server/src/viewer.rs` (new): the checks of R5, R11 and R12, the viewer's arguments and environment, and feeding piped content.
- `crates/server/src/runtime/start.rs` and `dispatch/pane.rs`: split, new tab, reuse and replace. Replacing ends the old viewer before the new one starts.
- `crates/steg/src/cli/`: resolves a relative path, reads standard input for `--file -`, and refuses the mixes of R19. No command is added.
- The app is not changed. The pane it draws is an ordinary one.
- The design artifact (decision-10, version `1798168242-fe7a`): a text search of its twelve pages under `project/` on 2026-12-25 found no drawing of a viewer. The nearest passages are about the config file: `project/States.dc.html`, "Settings", says "the last row opens it in a pane", and `project/App.dc.html`, `openSettingsFile`, adds a tab with a pane titled `config.py`; that is `keep-settings-in-a-python-config` R20, an editor and not a viewer. doc-10's table of what belongs to which release lists "Showing a file in a pane | M2 | doc-12" under "In the design", but no drawing of it was found, so this spec takes no appearance from the design.

**Against the documents.** This delivers doc-12 R64, R67, R68 and R71, and R63 in part: the viewer is built in, not chosen by the file's type, until R69 is built. That also departs, until then, from doc-12 R65's "R63 runs whatever program the config maps to the file's type", and from the same words in doc-2 section 8 and decision-4 A5. doc-2 says a reused pane is left alone; R8 starts an ended one again. None of those documents is edited here, and no decision record needs to change: decision-4 A5's flags are built as written, and its viewer from the config is what R69 adds.

**Neighbours.** Whichever of this and `let-an-agent-drive-steg-unaided` is built second teaches the skill to open a viewer (R70). If `start-a-program-with-its-own-environment` adds `--env` to `pane split`, `--env` with `--file` is bad usage, so that it cannot undo R15 or R16. If `restore-layout-after-restart` is built, it saves no piped content.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| A viewer is a terminal program in an ordinary pane; the app draws no new kind of pane (doc-12). | R1 and Design: `less` in a command pane; the app is not changed |
| No new verb or noun is added to the CLI (doc-2 section 8, decision-4 A5). | R1, R9, R11, R17: flags on `pane split` and `pane set`, and `pane close` |
| What the command does is available through the API, and the pane it opens shows in the window (doc-1 section 3). | R18; the pane is an ordinary one in the server's tree, which the window draws |
| Steg works with no configuration (doc-1 section 3). | R1 and R6 |
| No Python runs inside the server or the app (R72). | Design: the viewer is a separate program and no Python is involved |
| The spec documents and decision records keep their requirement numbers and are not rewritten by this intent. | Design, "Against the documents": departures are recorded here and nothing is edited |

## Open questions from intent

### Q1: How does this arrive when there is no config yet?
- answer: answered

Built now, with a built-in viewer that the config can later override (R1). This is the intent's recommendation, taken on the owner's standing instruction; the owner has not confirmed it for this question. C4 says what it leaves undelivered.

### Q2: Which program is the default viewer?
- answer: answered

`less`, for every text type, locked so that it cannot start an editor or a shell (R1, R15). The intent's recommendation, not confirmed by the owner. R16 is this spec's addition.

### Q3: What should happen to a file that is not text, or whose type is not recognised?
- answer: answered

A file that is not text is refused, and any text type is shown (R5, R6). The intent's recommendation, not confirmed by the owner. What counts as text is this spec's choice.

### Q4: Does piped content reuse a pane?
- answer: answered

No: a new pane each time, and `pane set --file -` replaces a named one (R14, R11). The intent's recommendation, not confirmed by the owner.

### Q5: Does the window need its own way to show a file?
- answer: answered

No: the CLI and the API only. The intent's recommendation, not confirmed by the owner.

## Areas of concern

### C1: Piped content may be private, and showing it keeps a copy
- owner: Bruk

Until decided otherwise the spec requires the safest behaviour: memory only, never a file, gone with the pane (R13). The cost is that it is lost if the server stops, and it rests on a way of feeding `less` that is untried. A temporary file would be simpler and would leave the content on disk. As with anything on a screen, any client of the owner's server can read it with `pane capture`.

### C2: The viewer is a general program reading files nobody has checked
- owner: Bruk

A file from a cloned repository may be written to attack the terminal, and `less` can edit, run and pipe unless stopped. R15 and R16 require it stopped. A key inside `less` can turn raw control characters back on, so R16 needs more than settings, and any way of meeting it adds work and code of steg's own. The other cost is that the person's own `less` options and keys do not apply in a viewer pane, and colour in piped output shows as escape codes.

### C3: A reused pane can show a file as it was
- owner: Bruk

doc-12 R67 reuses the pane, and doc-2 section 8 says the pane is left alone. A viewer does not follow its file (R66 is Later), so an agent that edits a file and shows it again may leave the old text in front of the person. The spec follows doc-2. `pane set --file` reads it again. The other choice, restarting a running viewer on reuse, loses the person's place.

### C4: R63 is delivered only in part
- owner: Bruk

The viewer is not chosen by the file's type, so Markdown and diffs are plain text, and `--type` changes nothing until R69. Waiting for the config would avoid this and leave nothing to use until then.

### C5: Closing a running viewer is treated as closing a running program
- owner: Bruk

A viewer of a file holds nothing that would be lost, yet `pane close` needs `--force` and the window asks. The spec keeps `closing-an-idle-pane` R3 as it is: piped content exists nowhere else, and an agent in the habit of `--force` is the price. Letting a viewer of a file close without asking would end that requirement.
