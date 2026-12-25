---
kind: spec
---
# Spec: A person or script can start a pane with environment variables of its own

An agent drafted this spec from an intent an agent drafted. Where it takes a recommendation or makes a choice of its own, the owner has not confirmed it.

A "given variable" below is one named in the request that makes the pane. A "shell pane" is one made with no command (doc-15 R97).

## Requirements

### R1: A new session's first pane starts with the variables given

`steg session new --env NAME=value`, with `--env` given once for each variable, starts the first pane's program, shell or command, with them.

Checked by: a command-line test of a command and of a shell pane, each reading two variables back from the program.

### R2: A new tab's first pane starts with the variables given

The same for `steg tab new`.

Checked by: a command-line test of a command and of a shell pane.

### R3: A pane made by a split starts with the variables given

The same for `steg pane split`.

Checked by: a command-line test of a command and of a shell pane.

### R4: A variable is written `NAME=value`, and a badly written one makes nothing

The name ends at the first `=`, so a value may hold `=`. An empty value sets the variable to nothing. Of two with one name, the later wins. One with no `=`, an empty name or a zero byte is refused with status 2, and no session, tab or pane is made. A name alone never copies the client's own value.

Checked by: a server test of each case, and of the tree unchanged after each refusal.

### R5: A variable steg uses to set up a pane is refused

`STEG_SERVER`, `STEG_SESSION`, `STEG_TAB`, `STEG_PANE`, `STEG_BIN_DIR` and `STEG_ZDOTDIR` are refused as in R4. The sixth is not in the intent's Q5: steg's zsh set-up reads it (`crates/server/src/zsh/zshenv`).

Checked by: a server test of each of the six.

### R6: A given `PATH` is used, with steg's own folder still first

The pane's `PATH` is steg's folder and then the given value. With an empty value it is steg's folder alone, with no empty entry after it, which a shell reads as the current folder. A command named without a folder is looked for in this `PATH`.

Checked by: a server test of a given and an empty `PATH`, and of a command found only in a folder the given `PATH` names.

### R7: A given `TERM` or `COLORTERM` replaces steg's

Checked by: a server test of each.

### R8: A given `ZDOTDIR` is where a zsh shell pane reads the person's files

The files in it load, and a typed command shows its status where it would with the person's own `ZDOTDIR` unchanged.

Checked by: a test shaped like the ones for `a-window-to-work-in` R24 and R25, with `ZDOTDIR` given.

### R9: A variable not given is as it would have been without the others

With none given, the pane's environment is exactly what it is today. With some given, only those names differ, apart from what R6 and R8 say.

Checked by: a server test that compares the whole environment built with and without a given variable.

### R10: A shell pane given variables is still a shell pane

It closes when its shell exits, closes without `--force` when idle, and shows a typed command's status wherever one without them does.

Checked by: a test of each.

### R11: A value the shell's startup files set wins over the given one

steg hands the value to the shell and does not set it again after the files have run.

Checked by: a test with a `.zshrc` that sets the given name.

### R12: The help for `--env` says what it is not for

`--help` on each of the three commands says that `--env` is not for secrets, and that the shell's startup files may change a value.

Checked by: a command-line test of the three help texts.

### R13: Given variables do not pass to tabs and panes made later

A split or a new tab gets only what its own request gives, whichever pane or session it is made from.

Checked by: a server test of a split and a new tab from a pane given a variable.

### R14: Running an ended command again gives it the same variables

By `pane start` and by Return in the window, however many times.

Checked by: a server test that runs a command twice and reads the variable both times.

### R15: steg never gives the variables back

No reply, list, record, event, tree snapshot or log holds a given variable's name or value. What the pane's own program prints is its output and is not covered.

Checked by: a test that makes panes with a marked name and value, then searches every `list` and `show`, with and without `--json`, and the whole of an `event watch`.

### R16: No message from steg repeats what was given with `--env`

This covers refusals and failures to start or to run again. A refusal says which variable by its place in the request, and by its name only for R5. A failure to start a pane that has given variables names the program and not the cause, because the cause can hold the whole `PATH`.

Checked by: tests of each refusal in R4 and R5, and of a command that cannot be started with a marked `PATH`, searching the message and stderr.

### R17: steg writes no given variable to disk

They are held in the server's memory, and dropped when their pane is gone.

Checked by: review of the change, and a test that searches the files steg writes beside its socket for a marked value.

## Design

**The API.** `session.new`, `tab.new` and `pane.split` gain one optional parameter, `env`: one `NAME=value` text or a list of them. It is a `text` flag with `repeats` set, the field `send-a-prompt-or-interrupt-to-a-pane` (pull request 421, not accepted) adds to a parameter for `--key`. There is one mechanism for a flag given more than once, that spec owns it, and this one depends on it. A JSON object of names to values was the other choice; a list reads as the command line does. Declared in `crates/sdk/src/description/methods/{session,tab,pane,shared}.rs`. A server from before this refuses the unknown parameter (`validate`), so a pane is never started without variables a client thought it had given. The API's minor version is settled by the plan.

**The command line.** `--env` repeats as pull request 421 makes `crates/steg/src/cli/tree.rs` and `params.rs` let a `repeats` flag repeat; this spec adds no second rule. Its value is shown as `NAME=value`. The `NAME=value` check is the server's (below), and no refusal made while reading the parameter repeats a value (R16).

**Where they are kept.** The kernel's `Pane` (`crates/kernel/src/pane.rs`) holds them in a field of their own, not in `Program`, which is part of a pane's record. Their `Debug` form shows nothing, and they have no serialised form.

**Checking.** `crates/server/src/program_param.rs` reads and checks `env` before anything is minted, beside the `cwd` check in `runtime/start.rs`.

**Building the environment.** `launch_spec` (`crates/server/src/runtime/start.rs`) puts the given variables over the login environment before anything else reads it: `pane_environment` (`env.rs`) then takes the last `PATH`, not the first, and adds no trailing `:` to an empty one; `zsh::variables` then sees a given `ZDOTDIR` as the person's own; and `TERM` and `COLORTERM` are added only where not given. steg's five variables still come after. `run_again` already goes through `launch_spec`, so it takes the pane's variables from the pane.

**Failures to start.** `portable-pty` 0.9.0 puts the `PATH` it searched into its error (`cmdbuilder.rs`, `search_path`), and `start.rs` passes the error on as the reply. For a pane with given variables, both start paths replace it (R16).

**Login shell.** The intent says a shell given variables "still behaves as a login shell". This spec reads that as the shell pane behaving as it does without them (R10). How the shell is started does not change. See C4.

**Documents.** doc-2 section 5's table of recurring flags gains `--env NAME=value`, and section 8 gains it on the three commands.

**What this ends or changes.** No requirement is ended or replaced. It builds the "and environment" of doc-9 R13. doc-8 R99 stands: a pane still takes its environment from a login shell and not from the client; only what a request names is added. `a-window-to-work-in` R50 and R52 are extended by R14, and keep what they say. This spec asks for no decision record change of its own. It depends on the change to decision-1 that pull request 421 names, for a parameter that repeats, made by a pull request of its own before either is built.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| A pane started with no variables given gets the environment it gets today (doc-8 R99). | R9 |
| What one client can do here, every client can do through the same API (doc-1: the server is the product). | R1 to R3 and R14, built on the three methods' own `env` parameter, which `api call` and any client can send |
| It works with no configuration. | R1 to R3; there is no setting |

## Open questions from intent

### Q1: Should this be built, or should R13 be amended instead?
- answer: answered

Built. The drafter's recommendation, taken on the owner's standing word that recommendations are taken; the owner has not confirmed this one.

### Q2: Do variables given to a session pass to its later tabs and panes?
- answer: answered

No (R13). The drafter's recommendation; the owner has not confirmed it.

### Q3: Can a value be read from a file or standard input?
- answer: carried

About secrets, so it is the owner's: C1.

### Q4: May the values be read back from steg at all?
- answer: carried

About secrets, so it is the owner's: C2.

### Q5: What happens when a given variable is one steg sets itself?
- answer: answered

As the drafter recommends (R5 to R8), and `STEG_ZDOTDIR` is refused too, which the recommendation does not name. The owner has not confirmed either.

### Q6: What if the login shell's own startup files set the same variable?
- answer: answered

The files win, and the help says so (R11, R12). The drafter's recommendation; the owner has not confirmed it.

### Q7: Do the variables come back after the server restarts?
- answer: carried

About secrets on disk and about a pane coming back different, so it is the owner's: C3.

## Areas of concern

### C1: A value typed with `--env` can be seen by others
- owner: Bruk

Other programs on the Mac can see it in the `steg` command's arguments while it runs, and in the started program's environment, and a shell may keep it in its history. The drafter recommends no reading from a file or standard input at first. Until the owner decides: no such option is built, and the help says `--env` is not for secrets (R12). `steg api call pane.split` already takes its parameters on standard input, which keeps a value off the command line but not out of the program's environment.

### C2: May steg ever show what a pane was given?
- owner: Bruk

Never showing it means a person cannot ask steg why a pane behaves as it does; they ask the program. Showing names would help, and a name can itself say something. Proposed, and required meanwhile: neither names nor values (R15, R16).

### C3: After a server restart the variables are gone
- owner: Bruk

`restore-layout-after-restart`, an intent not yet built, forbids writing anything from a pane's environment to disk. So a restored pane starts without its variables. A variable that pointed a tool at test data is then absent, and the same command typed there may act on real data. Proposed, and required meanwhile: nothing is written (R17), and no command is run again unasked, which that intent already requires. Its spec should decide whether a restored pane says it came back without variables.

### C4: A shell pane is not started as a login shell
- owner: Bruk

doc-9 R13 says "the user's login shell". The shell pane runs that shell's program with no `-l` and no leading `-` (`launch_spec`, `pty.rs`), so zsh there reads `.zshenv` and `.zshrc` but not `.zprofile`; the server reads `.zprofile` once, at its start (`login_env.rs`). So a value given with `--env` can be changed by `.zshenv` or `.zshrc`, not by `.zprofile`. This spec changes nothing here (R10). If the intent meant that such a pane must be a Unix login shell, that is a change to every shell pane and wants its own intent.
