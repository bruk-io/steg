---
kind: intent
author: Bruk Habtu
---
# Intent: A person or script can start a pane with environment variables of its own

## Problem

An agent drafted this intent. Nobody has asked for it in their own words. It rests on a requirement already accepted, doc-9 R13 (M1): "A pane runs the user's login shell, or a given command, with a given working directory and environment."

The working directory can be given. The environment cannot: `session new`, `tab new` and `pane split` take `--cwd` and a command, and no environment variables (`crates/sdk/src/description/methods/`). A variable set where the command is typed does not reach the new pane either, because the server takes its environment from a login shell and not from the client (doc-8 R99).

The way round is to give `env NAME=value program` as the command. That suits a command, but a person who wants their login shell with a variable set gets an ordinary command instead of the pane's shell. The values also become part of the command, which is what a pane's record shows as its program.

A plan from a conformance audit, kept outside this repository, lists a pane's own environment (SRV-M10) among what M1 requires and steg has never built, and recommends amending R13 to say `env NAME=value program` instead. That choice is Q1.

## Proposed outcome

- A person or script can give environment variables when making a session, and the program in its first pane, login shell or command, starts with them.
- The same when making a tab, and when splitting a pane.
- A login shell started with variables of its own still behaves as a login shell, for example when it exits.
- Everything else in the pane's environment is as it would have been without them.
- Running an ended command again gives it the same variables. (The drafter's proposal; R13 does not say.)
- The values given do not appear in lists, events or logs. (The drafter's proposal; see Q4.)

Not in this intent: changing the environment of a program that is already running, and setting variables for every pane from a configuration file.

## Affected users and systems

- A person using steg from its command line, and the scripts and coding agents that make panes.
- The sdk, which describes the API; the kernel, which holds what a pane was started with; the server, which starts the program; and the `steg` command line.
- The release is M1, as R13 is.

## Constraints

- A pane started with no variables given gets the environment it gets today (doc-8 R99).
- What one client can do here, every client can do through the same API (doc-1: the server is the product).
- It works with no configuration.

## Open questions

The recommendations are the drafter's.

### Q1: Should this be built, or should R13 be amended instead?

The audit's plan recommends amending R13 to say `env NAME=value program`. Recommendation: build it, because that way round does not give a login shell. If R13 is to be amended, close this pull request and change R13.

### Q2: Do variables given to a session pass to its later tabs and panes?

Recommendation: no. Each pane gets only what was given when it was made. Passing them on can be added later.

### Q3: Can a value be read from a file or standard input?

A value typed on a command line can be seen by other programs on the machine and may stay in the shell's history. Recommendation: not at first. Say in the command's help that it is not for secrets.

### Q4: May the values be read back from steg at all?

Recommendation: no, neither names nor values are shown in a pane's record, lists, events or logs. The program itself has them, which is what they are for.

### Q5: What happens when a given variable is one steg sets itself?

The server sets `STEG_SERVER`, `STEG_SESSION`, `STEG_TAB`, `STEG_PANE` and `STEG_BIN_DIR`, and puts its own directory first on `PATH` (doc-2 section 4). It also sets `TERM` and `COLORTERM`, and `ZDOTDIR` for a zsh login shell (`crates/server/src/runtime/start.rs`, `crates/server/src/zsh.rs`). Recommendation: refuse the five `STEG_` names, and accept `PATH` with steg's directory still put first. A given `TERM` or `COLORTERM` replaces steg's. A given `ZDOTDIR` is where the person's own zsh files are read from, with steg's set-up still loaded.

### Q6: What if the login shell's own startup files set the same variable?

Recommendation: the startup files win, as in any terminal. The given value is what the shell starts with, and the command's help says so.

### Q7: Do the variables come back after the server restarts?

`restore-layout-after-restart` brings panes back as new shells and writes nothing from a pane's environment to disk. Recommendation: no. A restored pane starts without them, because they may be secret.
