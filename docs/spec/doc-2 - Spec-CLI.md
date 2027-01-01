---
id: doc-2
title: 'Spec: CLI'
type: specification
created_date: '2026-11-14T01:18:00Z'
updated_date: '2026-11-21T20:36:00Z'
---
- Intent: TASK-1, "A terminal like Rex, built in Rust and GPUI and extendable through Python".
- One of steg's specs. doc-1 is the overview: it has the vocabulary, the release table and the list of specs. Requirement numbers are steg-wide and never reused, so R19 means the same thing in every document.
- Rests on: decision-4 (steg's grammar; Rex where undecided), decision-1 (commands are generated from the API description), decision-5 (the client noun and the three focus commands).
- Status: draft. Reorganised from the single spec on 2026-11-15; every requirement here was moved without rewording, except that references to documents since retired now point at the decision records and at doc-10.

## Scope

The `steg` command: its grammar, nouns and verbs, targets, flags, output and exit statuses, and the first release's commands. Sections 1 to 10 below are the specification a builder reads.

## Requirements

These say what the CLI can do. Command names, flags, variable names and exit codes are
left to CLI design (section 7).

- R32 (M1). The `steg` CLI exposes everything the API exposes. Its commands are generated
  from the API description, so the two cannot drift. One kind of method is the stated
  exception: a method whose reply is followed by items on a stream of its own (`pane attach`;
  the description marks it) is listed and described by the CLI, and reachable through
  `api call`, but has no rendering of the stream as a command, because a terminal's screen
  updates are for a program to consume (decided by Bruk on 2026-11-16 with TASK-1.47's plan).
- R33 (M1). Inside a steg terminal the CLI acts on that session and pane by default,
  from context the terminal's environment provides. Anything else can be targeted
  explicitly.
- R34 (M1). Output is readable by a person by default and available as JSON. The exit
  status tells a script apart: success, failure, bad arguments, a missing or ambiguous
  target, an unreachable server, and an interruption.
- R35 (M1). The CLI can send text and keys to a pane, capture a pane's screen and
  scrollback as text, and wait for an event such as a program exiting.

The steg CLI is written in Rust and ships in the same binary as the server (R61). Its commands are generated from the API description (R32), never written by hand.

## 1. What it is designed for

In this order when they pull apart:

1. **Predictable.** One grammar, a closed set of verbs, no aliases, no behaviour that depends on whether a person is watching. Colour is the one exception (section 6).
2. **Composable.** One command does one thing. Results go to stdout in a form the next program can use, content comes in on stdin, and the exit status says what happened.
3. **Fast.** Quick enough to sit in a shell loop, a key binding, or an agent's inner loop.

Agents and scripts are the main users. A person at a prompt is served by the same rules, not by a second, friendlier mode.

## 2. Grammar

```
steg <noun> <verb> [target] [flags]
```

- Every command has a noun and a verb. `steg <noun>` alone lists that noun's verbs, and `steg` alone lists the nouns; both succeed, with status 0 (confirmed by Bruk on 2026-11-16 with TASK-1.49's plan: listing is what was asked for, so it is not a usage error), each word printed next to its own one-line description.
- The one positional is the target: the thing the verb acts on. No command has a second, with one exception: a program to run is given after `--`, as in `steg pane split -- htop -d 5`.
- Everything else is a flag.
- There are no aliases and no abbreviations: `steg pane list`, never `steg ls`.
- Three commands are not API methods, work with no server running, and so have no noun: `steg version`, `steg completion <shell>`, and `--help` (`-h`) on the bare program or on any command. They are subcommands, as Rex has them. Nothing else is added to this list without changing this document.

### How a command comes from the API

A command is the API method of the same name, mechanically: the method `pane.split` is `steg pane split`, its target parameter is the positional, and each other parameter is the flag of the same name with underscores turned into hyphens. A boolean parameter is a switch. Nothing is renamed by hand, so there is no table of names to drift, and a method the CLI does not expose is a failing test (R32).

A new command is therefore a new API method, named so that its noun and verb obey this document.

The description describes itself: `api.list` and `api.show` are methods like any other, so `steg api list` prints every method, one per line, and `steg api show <method>` prints one in full, with its parameters and documentation (R37). `steg api call <method>` calls any method by name: its parameters are read as one JSON object on standard input, and its result is printed as JSON. It is for agents, and for a method a plugin adds before the CLI knows it. It is never the documented way to do something that has a command of its own.

## 3. Nouns and verbs

### Nouns

| Noun | What it is | Release |
|---|---|---|
| `session` | A named, long-lived workspace on one host | M1 |
| `tab` | An ordered page within a session | M1 |
| `pane` | A region of a tab running one thing | M1 |
| `server` | The steg server on this host | M1 |
| `event` | Something the server reports as it happens | M1 |
| `api` | The API's own description, and a way to call any method | M1 |
| `client` | One connection to the server: a window of the app, a CLI call, a plugin | M1 |
| `setting` | A value the server remembers, overriding its default until changed again or until the server stops (decision-9). Not the configuration file | M1 |
| `theme` | A set of colours the terminal can be drawn with | M2 |
| `config` | The user's configuration | M2 |
| `plugin` | A Python plugin the config lists | M2 |
| `action` | A named operation, built in or from a plugin | M2 |
| `status` | A program status record from OSC 7501 | M2 |
| `host` | A saved steg server on another machine | M3 |

### The closed set of verbs

Each noun takes the verbs that apply to it. Section 8 is the authoritative set for the first release.

| Verb | Meaning | Prints on success |
|---|---|---|
| `list` | Every one of the noun in scope, one per line | The records |
| `show` | One of the noun, in full | The record |
| `new` | Create one. The target is where it is created | The new identifier, alone on a line |
| `close` | End one, and whatever runs in it | Nothing |
| `move` | Change its position or its parent | Nothing |
| `set`, `unset` | Change or clear its properties, each a flag | Nothing |
| `focus` | Make it the one that receives input | Nothing |
| `start`, `stop` | A long-running thing's lifecycle | Nothing |
| `check` | Validate without changing anything | Findings, if any |
| `watch` | Stream changes until interrupted | One record per line |
| `wait` | Block until a named condition, then exit | The event that ended the wait |

A label, a colour and a zoomed state are properties, so they are `set` and `unset`, not verbs of their own: `steg pane set --label logs`, `steg session set --colour violet`, `steg pane set --zoomed` and `steg pane set --no-zoomed`. There is no `rename`, no `zoom` and no toggle.

### Verbs one noun owns

| Command | Meaning | Prints on success |
|---|---|---|
| `pane split` | Split the target pane and run a program in the new one | The new pane's identifier |
| `pane resize` | Move the border of the target pane | Nothing |
| `pane swap` | Exchange the target with the pane given by `--with` | Nothing |
| `session declare-keyboard` | Declare whether the caller's window, showing the target session, has the keyboard | Nothing |
| `session declare-theme-colours` | Declare the text and background colours the caller's window, showing the target session, draws with | Nothing |
| `tab declare-size` | Declare the caller's own size for the target tab, in columns and rows | Nothing |
| `pane declare-size` | Declare the caller's own size for the target pane, in columns and rows | Nothing |
| `pane send` | Send text or keys to the program in the target | Nothing |
| `pane capture` | Print the target's screen, and scrollback when asked | The text |
| `pane page` | Fetch a page of the target's scrollback rows | The rows found, as JSON |
| `pane find` | Find text in the target, scrollback included, one part at a time | The matches, and where to go on from, as JSON |
| `pane attach` | Open a stream to the target pane's screen | The stream's identifier and the opening snapshot, as JSON |
| `pane detach` | End this connection's attachment to the target pane | Nothing |
| `config reload` | Apply the configuration | Nothing |
| `action run` | Run the named action | What the action returns, if anything |
| `api call` | Call the named API method with parameters from standard input | The method's result, as JSON |

Adding a verb to either table is a change to this document.

## 4. Targets

A target names one session, tab or pane, written tmux-style, most specific last:

```
[session:][tab.]pane        for a pane
[session:]tab                for a tab
session                      for a session
```

A target containing `/` is refused outright, status 2, with a message naming what to type
instead: use `:` between a session and what follows it, `.` between a tab and a pane, never
`/`.

- Each part, unless marked `@` (below), is tried in this order, stopping at the first kind that matches: a full identifier, exact string match; a name - a person's own label or a pane's generated name (every pane with no label has one, decision-12) - matched without regard to case; a one-based position (1, 2, ...), only when the whole part is nothing but ASCII digits and fewer than eight characters long. A part of eight or more characters is tried only as a full identifier or a name, never as a position: an identifier is always printed at least eight hexadecimal digits wide, so the length guard is what keeps the two from ever being misread as each other.
- A part written `@<hex>` - any width, leading zeros dropped - means exactly the identifier with that raw value. Given with no prefix at all, it is found anywhere on the server, ignoring the caller's own context entirely: `@1a2b` finds that identifier wherever it is. Given behind an explicit session or tab part, it resolves only inside what that part itself resolved to, never merely alongside it: `work:2.@1a2b` finds pane `1a2b` only if it really is in tab `2` of session `work`, and fails - `NotFound` - if that same pane is really in a different tab, even though the bare sigil with no prefix at all would have found it there. (A session's or a client's own target is never preceded by anything, so its sigil is always server-wide.) It never falls through to a name or a position match, and it never reports more than one match: two things cannot share a raw id.
- A bare pane name - one unmarked part with no session or tab part given at all, including a lone leading `.` with nothing before it - is looked up across every pane on the server, not only the current tab's own: `quirky-hopper` finds that pane wherever it is. An explicit session or tab part narrows the search to that scope instead, and does not fall back to the whole server: `work:logs.quirky-hopper` looks only inside tab `logs` of session `work`, and fails if the pane is really elsewhere even though the bare name would have found it.
- A part left out, for the level it is missing, comes from the context - and only for that level, regardless of whether the part given is name-shaped or a position. A `tab` target's own left-out session comes from the context: a name (`logs`) and a position (`2`) are refused exactly the same way without one, and both resolve within it once there is one. A `pane` target's own left-out tab comes from the context too, to scope the ordinary id-then-name-then-position attempt (above) against that tab's own panes - but only a name can do without a tab in context at all: an unmarked pane name resolves either way, falling through to the whole-server search above the moment the scoped attempt fails, or there is no tab to try at all - even a tab that is in context but does not hold that pane still falls through; a bare position, or an unmarked identifier-shaped part, needs a tab in context and fails outright without one, naming `tab` as what is missing - neither ever widens to the whole server the way a name does. One case never reads the context at all, rather than filling it in: when a session part is given explicitly and the tab part is not, the context is never consulted - the named session's own tabs, every one of them, are searched directly, by the same order this bullet's own first sentence already gives (id, then name, then position - never, for position, since it needs a tab a session-only prefix cannot supply): a sigil or a name is found if it is anywhere in the named session; a position fails outright, naming `tab`, with no tab in context able to rescue it the way one could before. A target with nothing left to fill in (`work:2.logs`) needs no context at all.
- With no target at all, the command acts on where it was run: the current pane, tab or session.
- A target that matches nothing, or more than one thing, fails with status 3; nothing is done. The message also lists the candidates themselves on stderr, not only how many there were. For a name that matches nothing, the candidates are those in the scope that was searched: for `work:nosuch`, every pane of session `work`. An identifier that matches nothing, marked or not, has no candidates, and the message does not count them. (Decided on 2026-12-24. For a name behind a session alone it replaces "with no candidates" in `a-marked-id-stays-within-its-own-prefix` R2.)
- A label may not contain `/`, `:` or `.`; may not begin with `@`; may not be all digits; may not be eight or more characters of nothing but hexadecimal digits; and a pane's label may not equal any pane's label or generated name - including a generated name currently shadowed by that same pane's own label, not only whichever one is its current name - without regard to case; so a path always reads one way, a label can never be misread as a full identifier, and two names that would otherwise fold to one and the same text are refused when the second is set, rather than left to be reported ambiguous later. That last rule is for panes only: a session or a tab may share a pane's name, since each kind is looked up by itself.
- A target may also be written `steg://local/<target>`, where `<target>` is the same tmux-style string and `local` is a reserved word naming this host - accepted and printed wherever a target is.

For `new`, the target is the parent the new thing is created in. `steg tab new work` creates a tab in the session labelled work.

Focus is a path down the server's tree (doc-1, R85): `pane focus` makes the pane current in its tab and its tab current in its session, and `tab focus` makes the tab current in its session. Neither changes what any client views or which session a window shows (R88).

Not yet built: no task yet (the old board's `TASK-1.109`). `session focus` is different in kind: which session a window shows belongs to the app, so it is a request to one client to show that session. With `--client` it goes to that client. Without, it goes to the app's client when exactly one is connected, as in Rex; with none, or more than one, it fails with status 3 and lists the candidate clients. A client is named like anything else: by a full identifier, a sigil-marked id, a label or a position - never a suffix, and it has no generated name of its own.

One exception: with `--direction`, the target of `pane focus` is the pane the move starts from, and the pane that gains focus is its neighbour. At the edge of the layout focus does not move and the command exits 0; `--wrap` continues from the other side.

Every parameter whose value is a target - the main positional on `session`/`tab`/`pane`/`event watch`, and a target-shaped flag such as `pane swap --with`, `pane move --to`, `tab move --to`, `session focus --client` - names these forms in its own generated `--help` text, in one added sentence (a full identifier, a sigil-marked id, a name, a position, and `steg://`). `setting show`/`setting set --value`/`theme show`/`api show`/`api call`'s own target-shaped parameter is read as text, not this grammar, and gets no such sentence.

### The partial-target table

A leading `:` or `.` on a single given part is always optional, and, when given, must match the level it claims (a lone `.2` on a session command is bad usage, not read as anything). Giving two or three parts always needs the separators between them; there is no form where a separator is dropped while more than one part is given.

| Command's own kind | Example | Reads as |
|---|---|---|
| session | `work` | the session, full stop - no separator ever applies |
| tab | `logs` or `2` | the tab, in the current session (context) |
| tab | `:2` | same as `2` - the optional leading `:` |
| tab | `work:logs` | session `work`, tab `logs`, both explicit |
| pane | `quirky-hopper` | the pane named that, anywhere on the server |
| pane | `2` or `.2` | pane position 2, in the current tab (context) |
| pane | `2.1` | tab 2 (current session, context), pane 1 of it |
| pane | `1:2.1` | session 1, tab 2, pane 1, fully explicit |
| pane | `work:logs.quirky-hopper` | session `work`, tab `logs`, the pane named that *within* it |
| pane | `work:1` | `IncompleteTarget`, naming `tab` - a session-only prefix never supplies the one a position needs |
| pane | `work:quirky-hopper` (or `work:@1a2b`, or `work:0000000c`) | the pane, anywhere in session `work`, never the caller's own context tab |

### Context

Inside a steg terminal the server sets these, and the CLI reads them. They carry identifiers, never labels.

| Variable | Holds |
|---|---|
| `STEG_SERVER` | How to reach the server this terminal belongs to |
| `STEG_SESSION` | The session this terminal is in |
| `STEG_TAB` | Its tab |
| `STEG_PANE` | Its pane |
| `STEG_BIN_DIR` | The directory holding the server's own `steg` binary |

The server also puts that directory at the front of `PATH` in every terminal it opens, so the `steg` a program finds is the one that matches its server.

Outside a steg terminal there is no context, but a command that needs a target and is given none still works one out before failing: the server's own one session, if it holds exactly one; otherwise the one session the single connected app window is showing, if there is exactly one app window and it shows exactly one session. With neither, the command fails with status 2, naming every session on the server as a candidate.

## 5. Flags

- Long flags are lowercase words joined by hyphens.
- A boolean flag is a switch: `--zoomed`, never `--zoomed=true`. A state that can be on has a `--no-` flag to turn it off, and both are always accepted.
- A flag that takes a value always takes one. `--flag value` and `--flag=value` both work.
- Flags may come before or after the target. A bare `--` ends the flags.
- A flag means the same thing on every command that has it.
- A property is a flag named after the property, accepted by `set` and `unset`, and listed per noun in section 8: `--label`, `--zoomed` and `--no-zoomed`. `--colour` is accepted only by `set`, since a session always has a colour, and `--status` only by `unset`, since only the server sets one. On `unset`, the `--no-` form leaves the property as it is.
- The only short flags are `-h`, `-q` and `-v`.

### Flags every command has

| Flag | Meaning |
|---|---|
| `-h`, `--help` | Usage for this exact command, on stdout, status 0. Contacts no server |
| `--json` | Machine-readable output (section 6) |
| `-q`, `--quiet` | Print less, as in Rex: identifiers only. Where a command prints records, `-q` prints each one's full identifier alone on a line; where it prints one new identifier, that is unchanged; where it prints nothing, nothing. With `--json`, the identifiers are one JSON array, of one element for `show` and for a command that creates something |
| `-v`, `--verbose` | Diagnostics on stderr |
| `--no-color` | No colour. Colour is also off when stdout is not a terminal or `NO_COLOR` is set |
| `--no-input` | Never read from the terminal. This is already the default |
| `--autostart`, `--no-autostart` | Start a server that is not running, which is the default, or exit 4 without starting one. `server stop` never starts one (section 8) |
| `--host <label>` | Act on a saved host in place of the one in the context (M3) |

`steg version` prints the version and contacts no server.

### Flags that recur

| Flag | On | Meaning |
|---|---|---|
| `--label <text>` | `new`, `set` | The thing's label |
| `--label` | `unset` | Clears the label. A switch with no value, as `--zoomed` is on `unset` (decided by Bruk on 2026-11-16 with TASK-1.49's plan; it took a value that was discarded before) |
| `--position <n>` | `new`, `move` | Where it goes among its siblings |
| `--to <target>` | `move` | The new parent |
| `--direction <left, right, up or down>` | `pane split`, `pane resize`, `pane focus` | Which way. `pane split` splits to the right without it |
| `--status` | `pane unset` | Clears a finished or failed status: the person has dealt with the pane (doc-11 R83). A running status stays, and a pane with none is not an error |
| `--cwd <path>` | `session new`, `tab new`, `pane split` | The new program's working directory |
| `--text <text>` | `pane send` | Text to send, in place of standard input |
| `--key <name>` | `pane send` | A key to send, by name (section 9 lists them, `ctrl+a` to `ctrl+z` and `shift+tab` among them). May be given more than once |
| `--paste` | `pane send` | Send the text as a paste (section 9) |
| `--submit` | `pane send` | Send the text as a paste, then Return (section 9) |
| `--no-paste` | `pane send` | With `--submit`, send the text exactly as given, then Return (section 9) |
| `--scrollback` | `pane capture` | Include scrollback, not just the screen |
| `--unwrap` | `pane capture` | Print a line that wrapped as one line. A line break the program printed is kept, within the limits under this table |
| `--for` | `wait`, `event watch` | For `event watch`, which events to keep: the names come from the API description's event records (R38). For `pane wait`, what to wait for: in M1 the only condition is `exit`, the pane's program ending; it is a condition of its own and not an event name. Either way the CLI checks the word before any request, and an unknown one is status 2 |
| `--timeout <seconds>` | `wait`, `watch` | Give up after this long, with status 1. For `pane wait`, `0` and negative values are in section 6 |
| `--by <cells>` | `pane resize` | How far to move the border, in character cells |
| `--run <n>` | `pane start` | The run whose ending was seen, counted from 1, as `pane attach` gives it. Refused if the pane has been run since |
| `--with <target>` | `pane swap` | The pane to exchange places with |
| `--all` | `event watch`, `client list` | Every session on the host, not just the target's; or command line clients as well |
| `--force` | `close`, `server stop` | Do it even though programs are still running (`close`) or sessions exist (`server stop`) |
| `--focus`, `--no-focus` | `session new`, `tab new`, `pane split` | Whether the new thing takes focus. It does by default |
| `--wrap` | `pane focus` | With `--direction`, continue from the other side at the edge |
| `--client <target>` | `session focus` | The client that is asked to show the session |

Known limits of `pane capture --unwrap`, accepted by the owner on 30 December 2026:

- **Two unrelated lines can come out joined.** A program that redraws only the changed cells of a row that really wrapped can leave the join standing when the two rows no longer hold one line. Neovim with line numbers and a sign column does this on some screens.
- **Some wrapped lines stay split.** A real wrapped line shown in vim, less or nano is not joined, and nor is a command typed at a shell prompt past the edge of the pane. A program's output is.

Both are to be reconsidered before a drag copy, which would join by default, is built (`copy-a-wrapped-line-as-one-line` task 03).

## 6. Input, output and exit status

- **stdout is the result and nothing else.** Diagnostics, warnings and progress go to stderr.
- **An action prints nothing on success.** A command that creates something prints its full identifier alone on one line, so `steg pane split` can be captured into a variable.
- **A list prints as a readable, aligned table, with full identifiers.** One upper-case header line naming each field, then one row per record, every column padded with spaces to its own widest value (header included, counted in characters), two spaces between columns. Reversed on 2026-12-20 from the earlier "no header line and no alignment, ever" rule (decision-4's A2 and B10): the table's own bytes are still the same piped or not, so this document's own first principle ("no behaviour that depends on whether a person is watching," section 1) still holds - only colour depends on that now. Nothing is dropped or truncated for a narrow terminal: a row too wide wraps instead, since steg never reaches for a pager (below) or drops a column. steg now follows Rex in printing a table meant for reading, while keeping full identifiers rather than Rex's own short ones.
- **Colour is the only thing that depends on where output goes.** It is off when stdout is not a terminal, when `NO_COLOR` is set, or with `--no-color`.
- **`--json` is a contract.** Full identifiers, the field names of the API, fields only ever added. `list` prints one JSON array, `show` one object, and `watch` one object per line. The first line of `event watch` is the whole tree as it was when the watch began; each line after it is one event, `{"event": ..., "data": ...}`.
- **Content comes in on standard input.** `steg pane send` with no `--text` and no `--key` reads stdin to its end and sends it.
- **Times are ISO 8601 in UTC.**
- **The CLI never prompts,** never pages, and never checks for a newer version.

| Status | Meaning |
|---|---|
| 0 | Success |
| 1 | The command ran and failed, or a wait timed out |
| 2 | Bad usage: an unknown flag, a missing value, no target and no context |
| 3 | The target matched nothing, or more than one thing |
| 4 | The server could not be reached or started |
| 130 | Interrupted |

`steg pane wait --for exit` exits 0 when the program ended, and prints the program's own exit code in its result. It does not adopt that code as its own status, so a script can tell "the wait failed" from "the program failed".

With `--timeout`, a `pane wait` that outlasts it fails with status 1, and the error names the timeout that passed (the API's `TimedOut` error). `--timeout 0` checks once and answers at once: the result if the program has already ended, the timeout error if it is still running. A negative `--timeout` is bad usage, status 2, refused before the target is looked up. Decided on 21 November 2026 (TASK-1.140).

A pane started with a program stays when the program ends: its screen can still be captured, and `pane show` reports the exit code. A pane started as a plain shell closes when the shell exits. Rex closes both unless `--keep-open` is given; steg differs because the app's design keeps the output in front of the person (the design artifact, doc-10) and because a pane that disappears makes `pane wait` a race.

Closing something that is already closed is status 3, like any target that matches nothing. This departs on purpose from the team cli-design skill's default of status 0: the server cannot tell a pane that is gone from a name that was never right, and returning 0 would hide a typo in a script.

## 7. Speed

These are proposals until measured. TASK-1.3 measures CLI start-up for both ways of building the command tree, and its numbers replace these.

- `--help` and `steg version`: under 10 ms, with no server running.
- A command against a local server that is already up: under 20 ms at the 95th percentile, from start to exit.
- One request per command where one will do.
- No config is read by a command that does not need it, and the Python plugins are never started by the CLI.

## 8. The first release's commands

Generated from the API, so this table describes the API as much as the CLI. Each takes the flags in section 5 that apply.

| Command | Target | Notes |
|---|---|---|
| `session list` | none | Every session on the host |
| `session show` | session | |
| `session new` | none | `--label`, `--cwd`, `--focus`, and a program after `--` |
| `session close` | session | `--force` if programs are running |
| `session move` | session | `--position` |
| `session set` | session | `--label`, and `--colour`: violet, pink, orange, blue or green. If either is refused, neither is applied |
| `session unset` | session | `--label` |
| `session focus` | session | A request to a client to show it; `--client` when more than one window is connected |
| `tab list` | session | The tabs of that session |
| `tab show` | tab | |
| `tab new` | session | `--label`, `--cwd`, `--position`, `--focus`, and a program after `--` |
| `tab close` | tab | `--force` if programs are running |
| `tab move` | tab | `--position`, `--to` another session. `--to` is not yet built: it is refused with status 1 |
| `tab set`, `tab unset` | tab | `--label` |
| `tab focus` | tab | Makes it the current tab of its session |
| `session declare-keyboard` | session | Needs an attached client (below the table). `--keyboard` says the calling client's window has the keyboard; without it, that it does not. The current pane of the session's current tab then has it, and a program there with focus reporting on is told (`intent/trust-full-screen-programs` R11) |
| `session declare-theme-colours` | session | Needs an attached client (below the table). `--text`, `--background`, both required and written `#rrggbb`. A program in the session that asks for the text or background colour is told those of the latest window to have said (`intent/trust-full-screen-programs` R14) |
| `tab declare-size` | tab | Needs an attached client (below the table). `--columns`, `--rows`, both required and above zero. The size is the calling client's for that tab; the terminal's size follows the rule of doc-15 R91, and each attached client is told the size in force (decided by Bruk on 2026-11-16 with TASK-1.114's plan) |
| `pane declare-size` | pane | Needs an attached client (below the table). `--columns`, `--rows`, both required and above zero. The size is the calling client's for that pane, independent of its siblings and of any size declared for its tab; a pane's effective size is its own declared size once declared, and its tab's own ratio share otherwise (decided by the orchestrator on 2026-12-22, task `a-window-to-work-in/28-pane-declare-size`: the client that draws several panes itself is the authority on each one's own real size, which the server's ratio arithmetic cannot know) |
| `pane list` | tab | The panes of that tab |
| `pane show` | pane | Kind, size, working directory, title, running program, and its exit code once it has ended |
| `pane split` | pane | `--direction`, right by default, `--cwd`, `--label`, `--focus`, and a program after `--` |
| `pane close` | pane | `--force` if a program is running |
| `pane start` | pane | Runs the command of a pane whose program has ended again, in the directory it was started in. `--run`. Status 1 while its program is running, when `--run` is not its latest run, and when its command or directory has gone |
| `pane move` | pane | `--to` another tab |
| `pane set`, `pane unset` | pane | `--label`, `--zoomed`; `unset` also has `--status` |
| `pane focus` | pane | Or `--direction` from the target, with `--wrap` |
| `pane resize` | pane | `--direction`, `--by <cells>` |
| `pane swap` | pane | `--with <target>` |
| `pane send` | pane | stdin or `--text`, with `--paste`, `--submit` and `--no-paste`; or `--key`, one or more. Section 9 |
| `pane capture` | pane | `--scrollback`, `--unwrap` |
| `pane page` | pane | `--epoch`, `--offset`, `--rows`, all required: the row to start from, by its own identity, and how many |
| `pane find` | pane | `--text`, required. To go on from an earlier answer, `--epoch`, `--offset` and `--column` together. Case is ignored |
| `pane wait` | pane | `--for exit`, `--timeout` |
| `pane attach` | pane | Opens a stream to the pane's screen: the reply carries the stream's identifier and a snapshot, and screen updates follow on that stream. The exception to R32 |
| `pane detach` | pane | Ends this connection's attachment to the pane. Needs an attached client (below the table) |
| `server show` | none | Version, uptime, sessions, clients, and the build the server is: `build_commit`, `build_changed` (uncommitted changes) and `build_time` (milliseconds since 1970) |
| `server start` | none | Stays up with no clients. With `--on-demand` it is the kind a client starts when it finds no server: it stops itself after 30 seconds with no sessions and no clients (doc-8 R99). `steg server start --on-demand` is what the sdk's local-socket provider runs |
| `server stop` | none | `--force` if sessions exist. It never starts a server: with none running (no socket, or one nothing listens on) it says so on stderr and exits 0, or 4 with `--no-autostart`. A socket it cannot connect to for any other reason is an error, status 4 |
| `event watch` | session | `--for <event>` to filter on the server; all sessions with `--all`. The only stream in M1 |
| `client list` | none | Every client connected to the server. Command line clients only with `--all` |
| `client show` | client | What it is, and the sessions it views |
| `setting list` | none | Every setting, its current value and its default |
| `setting show` | setting | One setting: its name, current value and default |
| `setting set` | setting | `--value <text>`. The setting is named by the positional and its new value is the flag, since here the property is the thing addressed |
| `setting unset` | setting | Clears the override, so the setting returns to its default |
| `theme list` | none | Every terminal theme: its name, whether it is built in or from a file, whether it can be used and, if not, why |
| `theme show` | theme | One theme in full, by its name: those, and its background, foreground, selection background and sixteen colours, each `#rrggbb` |
| `api list` | none | Every method, one per line: its dotted name, such as `pane.split`, and its summary. With `-q`, the dotted names |
| `api show` | method, or none | One method in full: its dotted name, summary, details and parameters. With no target, the whole description. The reply carries the dotted name as `method` |
| `api call` | method | Parameters as JSON on standard input |
| `version` | none | Not an API method; no server |
| `completion` | shell | Not an API method; no server |

**Commands that need an attached client.** `session declare-keyboard`, `session declare-theme-colours`, `tab declare-size`, `pane declare-size` and `pane detach` act on what the calling connection is attached to. A command makes a new connection each time, with nothing attached, so from the command line they fail with status 1 and a message that says so. They are here because every API method is (R32); the app and other programs call them on a connection that has attached.

Later releases add `config check`, `config reload`, `plugin list`, `action list`, `action run`, `status list`, promoting a pane's status to its tab (TASK-1.30), and the `host` noun.

Showing a file in a pane (R63 to R68, M2) adds no verb: `pane split --file <path>` runs the viewer the configuration maps to that file's type; `--tab` puts it in a new tab; `--no-focus` is the default when `--file` is given; `--reuse`, the default, prints the identifier of a pane in the same tab that already shows that file and leaves it alone; `pane set --file <path>` replaces a viewer's content; `--file -` reads the content from standard input, with `--type <name>` naming its type. `--file` and a program after `--` together are status 2.

## 9. Decided, and still to decide

Decided by Bruk on 2026-11-13:

- **A program to run is given after `--`.** `steg pane split -- htop -d 5`, and the same on `session new` and `tab new`. It is the one exception to a single positional, and follows `env`, `ssh` and `sudo`.
- **`close` refuses while programs are still running, and `server stop` refuses while any session exists,** with status 1 and a message naming `--force`. With `--force` they go ahead. `server stop` asks about sessions, not programs, because a pane whose program has ended still holds output a person may want (section 6).
- **Refined on 2026-12-20 by the orchestrator standing in for Bruk (`intent/closing-an-idle-pane`):** for a shell pane, "a program is still running" means a foreground job, not the shell itself - see doc-15's new requirement, R127.
- **`pane send` refuses a pane with no running program,** with status 1: the API's `ProgramNotRunning`, the mirror of the refusal above. It sends either text or keys. The rest of this entry was rewritten by the intent `send-a-prompt-or-interrupt-to-a-pane`, whose spec says which of its choices Bruk has yet to confirm.
  - **Keys.** One call sends one or more keys: `--key` may be given more than once, the keys arrive in the order given, and no other sender's input arrives between them. A name is one of a fixed list: enter, tab, backspace, escape, the arrows, home, end, pageup, pagedown, insert, delete, f1 to f12, `ctrl+a` to `ctrl+z`, and `shift+tab`. Names are lower case, joined by `+`. Each `ctrl+` name sends the one control byte a person's Ctrl and that letter sends (`ctrl+a` is 0x01, `ctrl+c` is 0x03, `ctrl+z` is 0x1a), so `ctrl+i`, `ctrl+j` and `ctrl+m` send what tab, line feed and Return send; `ctrl+c` interrupts a program waiting at a terminal in its ordinary mode, as Ctrl-C in the window does. `shift+tab` sends ESC `[` `Z`, as Shift-Tab does in the window. An unknown name, Alt and every other modified key among them, is bad usage, status 2: the message gives the accepted names, and nothing at all is sent, even when the call's other names are good.
  - **Text** is `--text`, or standard input (section 6). With neither `--paste` nor `--submit` it is sent exactly as given.
  - **`--paste`** sends the text between the paste markers, ESC `[200~` before and ESC `[201~` after, when the program has asked for bracketed paste, which the server reads at the moment the text is sent. Empty text sends no markers. Every ESC `[201~` in the text is removed first, repeating until none is left, so the text cannot end its own paste early. CR LF and LF each become one CR, and a line ending at the end is kept: all as the app's paste does. A program that has not asked for bracketed paste is sent no markers.
  - **`--submit`** treats the text as `--paste` does, then sends one CR, after the end marker. With empty text, only the CR is sent. No other sender's input arrives between the text and the Return. `--submit --no-paste` sends the text exactly as given, then the CR.
  - **Several lines are refused** when `--paste`, or `--submit` without `--no-paste`, is given text holding a CR or LF (a final one included) and the program has not asked for bracketed paste. Nothing is sent, neither the text nor the Return; the status is 1, and the message says that the program has not asked for bracketed paste and that each line could run by itself. `--text` and standard input without `--paste` or `--submit`, and `--submit --no-paste`, still send such text as given.
  - **Bad usage.** `--key` together with `--text`, `--paste` or `--submit` is status 2.
  - **Input not taken fails** instead of answering ok, with status 1 and a message that says which happened: too much input sent to the program is still unread (64 MiB), so the input is dropped whole; or the program ended before the input was written (`ProgramNotRunning`).
  - **Not knowing is said.** If the server gives up waiting for a pane that does not answer, the command fails and the message says that the input may still arrive, so that a caller does not send it again blindly.
  - **Ok means the input is queued, not read.** Input waits behind input the program has not yet read, Ctrl-C included. The help for `pane send` says so.
- **A target's parts are separated by `/`,** as in `work/2/logs`. Superseded by decision-12: `work:2.logs` (section 4).

Decided by Bruk on 2026-11-15. The rule: steg keeps its own grammar and words, and wherever this document had not decided, steg does what Rex does. decision-4 has each question in full.

- **Closing something already closed** is status 3 (section 6).
- **Lists** are tab-separated, with full identifiers, no header and no alignment, the same piped or not (section 6). Not as Rex.
- **Reversed on 2026-12-20 (decision-4's A2 and B10):** lists print as a readable, aligned table instead, with a header, full identifiers, the same piped or not (section 6). The orchestrator said "I lean towards the same output everywhere plus `--json` for scripts", and Bruk replied "agreed and we can reverse that earlier decision." Now as Rex, for the table; still not as Rex for keeping full identifiers rather than short ones.
- **Short flags** are `-h`, `-q` and `-v` only (section 5).
- **`-q` prints identifiers only** (section 5). As Rex.
- **`version` and `completion` are subcommands** (section 2). As Rex.
- **`api list`, `api show` and `api call`** exist (section 2). As Rex.
- **A target's parts are tried in a fixed order,** and labels ignore case (section 4). As Rex.
- **A new session, tab or pane takes focus,** with `--focus` and `--no-focus` (section 5).
- **`pane focus --direction` stays put at the edge,** with `--wrap` (section 4). `--wrap` as Rex.
- **A pane started with a program stays when it ends;** a plain shell pane closes (section 6). Not as Rex.
- **`event watch` is the only stream in M1** (section 8).
- **`--autostart` and `--no-autostart`** are on every command (section 5). As Rex.
- **The server puts its own directory first on `PATH`,** and sets `STEG_BIN_DIR` (section 4). As Rex.
- **Showing a file in a pane** is flags on `pane split` and `pane set` (section 8), in M2.
- **Saved hosts** are left for M3.
- **Focus is a path in the server's tree; a window is the app's** (section 4, and doc-1 R85 to R90). `pane focus` and `tab focus` set the path. `session focus` asks a client to show a session, and there is a `client` noun. As Rex, as far as its documentation shows: its focus commands name no client, and what it asks of the app is addressed to one.

Two details were filled in by the orchestrator to make the answers complete, and are Bruk's to change: that `-q` with `--json` prints the identifiers as a JSON array, and that `api call` takes its parameters as JSON on standard input.

## 10. Where this differs from Rex

Checked on 2026-11-14 against Rex's own documentation (the pages are listed in decision-4, part C), which describes a CLI in beta. Rows marked "the same" are where steg follows Rex.

| | Rex | steg | Why |
|---|---|---|---|
| Spellings | A full noun and verb tree, and short forms over it: `rex new` and `rex session new` are one command, as are `rex ls` and `rex session ls` | One spelling for each command | It is what lets the CLI be generated from the API with no table of names |
| Verb set | Two words for one meaning (`ls` and `list`, `kill` and `close`), plus `inspect`, `rename`, `zoom`, `types`, `add`, `remove` | One verb per meaning, from a closed set | The same reason |
| Toggles | `rex block zoom` toggles when neither `--on` nor `--off` is given | `pane set --zoomed` and `pane set --no-zoomed` | A toggle's result depends on state the script cannot see |
| Targets | A flag per level: `-s`, `-w`, `-b`, `-C` for a client, `-S` for a server | One path as the positional, with `--client` and `--host` | One way to write a target |
| Clients | `rex client ls`, `rex client inspect`; `-C` or `REX_CLIENT`; the app's client is used when exactly one is connected | `client list`, `client show`; `--client`; the same rule. No `STEG_CLIENT`: a pane is not tied to one client | |
| Target resolution | Identifier, label, position, then identifier suffix; labels ignore case | Identifier, name, position; names ignore case. No suffix: `@` marks a short identifier (section 4) | Superseded by decision-12; it was the same as Rex |
| Words | `window` and `block` | `tab` and `pane` everywhere | The same words as the app (doc-1, section 4) |
| Scripting | `rex do` runs an action, a script or inline Lua | No scripting in the CLI; Python plugins use the API | Python runs beside the server, never inside the binary (R72) |
| Context | `REX_SESSION`, `REX_BLOCK`, `REX_SERVER`, `REX_CLIENT`, `REX_BIN_DIR` | `STEG_SESSION`, `STEG_TAB`, `STEG_PANE`, `STEG_SERVER`, `STEG_BIN_DIR` | Adds the tab, so a relative target never needs a lookup |
| Finding the binary | Its own directory first on `PATH` | The same | |
| Exit statuses | 0, 1, 2, 3, 4, 130 | The same | |
| Waiting | `rex wait` and `rex run --wait` exit with the program's own status; `--for DURATION` is the time limit | `pane wait` exits 0 and prints the program's code; `--for <event>` names the condition and `--timeout` is the limit | A script can tell "the wait failed" from "the program failed". The different meaning of `--for` is a trap for anyone porting a Rex script |
| Lists | A table meant for reading, short identifiers by default | A readable, aligned table with a header, full identifiers (reversed 2026-12-20, decision-4's A2 and B10 - tab-separated with no header, until then) | The same bytes piped or not |
| `--json` | `rex ls --json` prints an object keyed `sessions` | `list` prints one array | |
| `-q` | Identifiers only | The same | |
| The API over the CLI | `rex api list`, `rex api describe`, `rex api call` | `api list`, `api show`, `api call` | `show` is steg's verb for one thing in full |
| Completion and version | `rex completion zsh`, `rex version` | The same | |
| Starting the server | `--autostart`, on by default | The same | |
| When a program ends | The pane closes unless `--keep-open` | A pane started with a program stays; a shell pane closes | The app's design, and `pane wait` |
| Capture | Screen and scrollback together, `--format` of text, html or vt, `--trim`, `--unwrap` | The screen as text, scrollback with `--scrollback` (R35), wrapped lines as one with `--unwrap` | R35 asks for text; `--unwrap` is in M1 (`copy-a-wrapped-line-as-one-line` R7); the rest is M2 at the earliest |
| Events | `rex events` streams and the caller filters | `event watch --for <event>` filters on the server | Less traffic, and one fewer tool in an agent's loop |
| Pane kinds | `rex block new FLAVOR`, `rex block types` | Every pane is a terminal; a viewer is a program in one (doc-1 section 5.14) | One rendering path, and R12 keeps the door open |
| Port forwarding | `rex forward new, open, share, ls, close` | Out of scope (doc-1 section 10) | SSH is the only remote transport |

## Open questions

- [ ] `-q` together with `--json` printing the identifiers as a JSON array, and `api call` taking its parameters as JSON on standard input, were filled in by the orchestrator and are Bruk's to change.
- [ ] The speed numbers in section 7 are proposals until measured.
- [ ] Saved hosts (doc-13).

## Out of scope

- Scripting inside the CLI. Python plugins use the API (doc-12).
- Aliases for Rex's verbs. They can be added later as a layer if compatibility matters (decision-4).
