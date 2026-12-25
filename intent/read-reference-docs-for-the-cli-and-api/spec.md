---
kind: spec
---
# Spec: A person or agent can read reference docs for the CLI and API that match the build

This delivers R62 (`docs/spec/doc-13 - Spec-remote-hosts-and-distribution.md`: "Reference docs for the CLI and the API are generated from the API description") and leaves its wording as it is. It ends one requirement of an earlier spec, `full-check-every-change.R4` (R14 below). No decision record needs to change. An agent wrote it. Where the intent's questions had a recommendation, the spec takes it, and the owner has not confirmed any of them. The intent changes nothing drawn, so nothing here comes from the Design artifact.

## Requirements

### R1: The repository holds one reference page for the CLI and one for the API, readable with no server

They are Markdown, committed as `docs/reference/cli.md` and `docs/reference/api.md`. Each says at its top that it is generated, names the command that regenerates it, and gives the API version of the build. Neither carries a commit hash or a date.

### R2: One `just` recipe writes both pages, and needs no server

It writes those two files and no others, and deletes nothing. It starts no server and contacts none.

### R3: The API page gives every method in the API description

For each: its dotted name, summary and details; each parameter's name, kind, whether it is required, its choices and its summary; what it returns, with each field where the description lists fields; what follows the reply; the error codes it lists; and the version it appeared in. A reply the description only names (`nested`, such as the tree) is shown by that name and its summary.

### R4: The API page gives every event, with each of its fields

### R5: The API page gives every error code, with its summary and its exit status

### R6: The CLI page gives every command the build's `steg` accepts, with every argument of each

That includes `version`, `completion`, every positional, every flag, both forms of each switch, the flags every command has, and `--help`. It includes the commands the API description does not hold.

### R7: The CLI page gives every exit status `steg` ends with and what each means

The statuses are those of doc-2 section 6: 0, 1, 2, 3, 4 and 130. The CLI takes a status of its
own (not a server's error) from the same table the page is made from, except 130. For that one
the page says that an interrupt ends `steg` by SIGINT, which a shell reports as 130; `steg` does
not exit with it, and the test that proves this today
(`crates/steg/tests/cli_exit_statuses.rs`, `sigint_during_a_hung_call_ends_the_process_by_signal`)
is what holds it true.

### R8: The CLI page gives the forms a target can take, and every environment variable `steg` reads or sets in a pane

The variables are every one in the `steg-sdk` table of them, which holds every one that `steg`,
its server or its app reads by name and every one the server sets in a pane itself. What a pane
merely inherits from the login shell is not in it. A test fails when the code reads or sets one
that is not in the table. Today these include `STEG_SERVER`, `STEG_SESSION`, `STEG_TAB`,
`STEG_PANE`, `STEG_BIN_DIR`, `STEG_ZDOTDIR` and `NO_COLOR`; `XDG_RUNTIME_DIR`, `TMPDIR` and
`USER`, read to find the server's socket when `STEG_SERVER` is unset; and `PATH` (with `steg`'s
own directory first), `TERM`, `COLORTERM` and `ZDOTDIR`, set in a pane. Each target form is
shown with an example, and a test fails if the server's own target reading does not take that
example as the page says.

### R9: The pages give every setting's name, the values it takes, its default and its summary

### R10: What the build describes but does not do from the command line is marked so on the pages

That is every method or flag the server refuses as not built, every method that fails from a
command for want of an attachment (doc-2 section 8) or whose stream has no command-line
rendering (doc-2, R32), every parameter that is accepted and has no effect, and every reply field
that is always empty. Today these are:

- refused as not built: `session focus` and `tab move --to`;
- failing for want of an attachment: `tab declare-size`, `pane declare-size` and `pane detach`;
- with no command-line rendering: `pane attach`;
- accepted and without effect: `session new --focus` and `--no-focus`;
- always empty: a client's `last_active`, marked on the API page.

A test fails if a marked item no longer behaves as marked, or if the server refuses one as not
built that is not marked. Every parameter in the description is checked for being ignored: the
tests hold, for each, either a case that shows its effect or its mark, and fail when a described
parameter has neither. A mark names no task id and no promised release. The spec that builds a
marked item removes its mark.

### R11: The pages hold nothing read from the machine that made them

The same source gives byte-identical pages whatever the user, home folder, working folder, host and environment variables. No page holds a home path or a personal detail.

### R12: A change to the API or the CLI that the pages do not reflect fails `just check`

A method, parameter, event, field, error, command, flag or help text added, changed or removed without regenerating fails it. The failure names the recipe of R2.

### R13: A page edited by hand, or missing, fails `just check`

### R14: The scoped check is still proven sound, and a change to a reference page selects the `steg` crate

- replaces: full-check-every-change.R4

Everything R4 required stays: the root `Cargo.toml`, any crate's `Cargo.toml`, `Cargo.lock`, the toolchain pin, `deny.toml`, `boundaries.toml`, `mise.toml`, the `justfile`, `.cargo/`, `tools/` and `third_party/` select everything; a change under one crate selects it and its dependents; each kind has a test case. A change only under `intent/` or `docs/` selects nothing, with one exception: a change under `docs/reference/` selects the `steg` crate and its dependents.

### R15: A pull request or a push to `main` that changes only a reference page runs CI

A change only to other files under `docs/` or `intent/` still skips it.

## Design

**Where the generator lives.** A renderer in the `steg` crate (new, `crates/steg/src/reference.rs`), because the CLI page needs the command tree and `boundaries.toml` lets no other crate see both it and the description. It returns the two pages as strings and reads nothing but compiled-in data (R11). The API page comes from `steg_sdk::description()` and `steg_sdk::settings()`. The CLI page comes from walking the tree `steg::cli::build` returns (`crates/steg/src/cli/tree.rs`), which is itself generated from the description and adds the flags and the two commands that are not methods.

**Writing and checking.** `just generate-reference` (new recipe; `generate` is an allowed verb in `tools/src/steg_tools/recipes.py`) runs a small example target (new, `crates/steg/examples/generate_reference.rs`). A test (new, `crates/steg/tests/reference.rs`) renders again and compares with the committed files (R12, R13). `just check` already runs it through `check-packages`, so it needs no new step. The same test walks the description and the command tree on its own account and looks for each name in the pages, so a renderer that skips something fails (R3 to R6). The `steg` binary gains no command: doc-2 section 2 closes the list of commands that are not methods.

**Text that is not in the description.** Held as data in the build, and used by the build:

- Exit statuses: a table in `crates/steg/src/cli/exit.rs`, which the functions there read, all
  but 130, which no function there can produce (R7).
- Target forms: a table in `steg-sdk` (new, beside `noun_summary`), with a test in `steg-kernel` (`crates/kernel/src/target.rs`) that reads each example (R8).
- Environment variables: a table of names and meanings in `steg-sdk`, used wherever the code
  names one now, among them `crates/server/src/env.rs`, `runtime/start.rs`, `zsh.rs`,
  `listen.rs`, `crates/steg/src/cli/connect.rs`, `crates/sdk/src/local_socket.rs` and
  `crates/app/src/startup.rs` (R8).
- Marks for R10: a list in `steg-sdk`, outside the `Description` value, so the payload and its
  format do not change. Server tests hold it to what `crates/server/src/dispatch/` refuses and
  reads.
- The pages' headings and short introductions: written in the renderer. They name no method, flag or error of their own.

`api.call`'s details in `crates/sdk/src/description/methods/api.rs` speak of plugins, which the build does not have. That sentence is reworded, since the pages may describe nothing planned. Any other such text found while building is treated the same way.

**The selector and CI.** `tools/src/steg_tools/affected.py` counts a path under `docs/reference/` as the `steg` crate's, with its test cases (R14). `.github/workflows/ci.yml` skips `docs/**` and `intent/**` with `paths-ignore`, which cannot make an exception. Both triggers become `paths` with `**`, `!docs/**`, `!intent/**` and `docs/reference/**`, in that order, and the comment saying nothing reads `docs/` is corrected (R15).

**Other files.** `docs/README.md` gains a line for `reference/`. The specs under `docs/spec/` stay hand-written and stay the spec; the pages say what the build does.

**Records.** decision-1 already says the reference docs are "rendered from it by a build step" and that nothing downstream names a method or an exit status of its own. This design follows it.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| The API description stays the one place a method, parameter, event or error is defined (decision-1). | R3 to R6 and R12: the pages are rendered from it and define nothing. The added tables hold no method, parameter, event or error definition. |
| The pages describe the build they come from, never a planned or an earlier one. | R10, R12 and R13 |
| The repository is public: the pages carry no personal details or home paths. | R11 |

## Open questions from intent

### Q1: Where are the pages kept or published?
- answer: answered

Markdown committed under `docs/`, in `docs/reference/`. No website. This is the intent's recommendation, which the owner has not confirmed. The folder name is this spec's.

### Q2: Is a separate form made for agents, beside the Claude Code skill of R53?
- answer: answered

No. The same Markdown serves a person and an agent. This is the intent's recommendation, which the owner has not confirmed.

### Q3: What do the pages say about things the description may not hold?
- answer: answered

The pages cover all of the CLI, from data the build itself uses, with as little hand-written text as possible (R6 to R10). This is the intent's recommendation, which the owner has not confirmed.

### Q4: Are Python's interfaces part of this?
- answer: answered

No. They belong to the work that builds Python; `extend-steg-with-a-python-program` recommends that its library's pages be made and checked the same way. This is the intent's recommendation, which the owner has not confirmed.

## Areas of concern

### C1: A method's list of errors may be incomplete, and nothing checks it
- owner: Bruk Habtu

Each method's error codes are written by hand in the description. `api.call`, for one, lists only `bad_request`, yet answers with whatever the called method answers. The pages repeat the lists as they are, so a reader may meet a code the method's entry does not name (every code is still in the table of R5). Proposed: accept this here, and fix a list where one is found wrong.

### C2: The "not built" marks are a second thing to keep beside the description
- owner: Bruk Habtu

The description has no way to say that a method or flag it holds is refused. Proposed, and required meanwhile by R10: a list outside the description, held true by tests. The other way is a field in the description, which changes the method format decision-1 records and would need that record amended first.

### C3: Every later change to the API or CLI must regenerate the pages
- owner: Bruk Habtu

Many specs open or coming add methods and flags. Once this is built, each such change commits new pages, and two branches can conflict in them. A conflict is settled by running the recipe again. A merge that leaves them stale without a conflict fails CI on `main` (R15). Proposed: accept it, since that is what keeps the pages matching.
