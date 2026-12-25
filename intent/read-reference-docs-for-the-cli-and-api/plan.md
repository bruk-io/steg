---
kind: plan
---
# Plan: A person or agent can read reference docs for the CLI and API that match the build

## Files that change

- crates/steg/src/reference.rs (new)
- crates/steg/src/lib.rs
- crates/steg/examples/generate_reference.rs (new)
- crates/steg/tests/reference.rs (new)
- crates/steg/tests/reference_marks.rs (new)
- crates/steg/tests/reference_environment.rs (new)
- crates/steg/src/cli/exit.rs
- crates/steg/src/cli/console.rs
- crates/steg/src/cli/connect.rs
- crates/steg/src/cli/tree.rs
- crates/steg/src/main.rs
- crates/sdk/src/lib.rs
- crates/sdk/src/marks.rs (new)
- crates/sdk/src/target_forms.rs (new)
- crates/sdk/src/environment.rs (new)
- crates/sdk/src/local_socket.rs
- crates/sdk/src/description/methods/api.rs
- crates/sdk/src/description/methods/nouns.rs
- crates/kernel/src/target.rs
- crates/server/src/env.rs
- crates/server/src/zsh.rs
- crates/server/src/listen.rs
- crates/server/src/login_env.rs
- crates/server/src/runtime/start.rs
- crates/app/src/startup.rs
- crates/app/src/window.rs
- justfile
- tools/src/steg_tools/affected.py
- tools/tests/unit/test_affected.py
- tools/tests/unit/test_ci_paths.py (new)
- .github/workflows/ci.yml
- docs/README.md
- docs/reference/api.md (new)
- docs/reference/cli.md (new)

## Order of work

Nothing has to land first, and no decision record changes. Each step is a pull request a person can try on its own.

Who owns what is shared with a neighbouring spec:

- **The renderer, `just generate-reference` and the comparing test** belong to this plan. Step 7 of `extend-steg-with-a-python-program` (the library's pages) adds a page to them, so `render()` returns a list of (file name, text) pairs and the recipe and test loop over it.
- **A folder outside `crates/` that counts as a crate's** in `affected.py`: `docs/reference/` here, `python/` in `extend-steg-with-a-python-program` (and `keep-settings-in-a-python-config` also edits the file). It is one table; whichever is built first adds it.
- **`session focus` and `session new --focus`** are built by `bring-work-in-front-of-the-person` (its steps 3 and 4). It removes their marks if it lands after step 4 here; if it lands first, step 4 does not add them.
- **Methods, settings, nouns and variables added by other specs** (`bind-your-own-keys`, `keep-settings-in-a-python-config`, `choose-terminal-colour-themes`, `know-when-the-server-is-old-or-failing` and others) reach the pages from the build. Whoever lands after a step here runs the recipe and, where a test asks, adds a table entry or an effect case.

### Step 1: The API page, the recipe and the check
- delivers: R3, R4, R5, R9, R11, R12, R13

`crates/steg/src/reference.rs` (public from `lib.rs`): `render()` takes nothing and returns the pages, reading only `steg_sdk::description()` and `steg_sdk::settings()`. No `std::env`, no file, clock or process. `api.md` has, in the description's order:

- the header: generated, `just generate-reference`, the API version; no date or hash;
- every method: dotted name, summary, details, each parameter (name, kind, required, choices, summary, and the off summary of a switch), the reply (each field; a `Nested` reply by name and summary), what follows it, error codes and `since`;
- every event with every field;
- every error code with its summary and exit status;
- every setting: name, values, default, summary.

`crates/steg/examples/generate_reference.rs` writes each pair under `docs/reference/`, found from `env!("CARGO_MANIFEST_DIR")`, and touches nothing else. The `justfile` gains `generate-reference: zig-deps-seeded`, exporting `ZIG` as `lint` does and running `cargo run -p steg --example generate_reference` through `{{quiet}}`. `generate` is already an allowed verb.

`crates/steg/tests/reference.rs`: renders and compares with the committed files, failing on a difference or a missing file with "run `just generate-reference`" and the first differing line. It also walks the description on its own account and looks for each name under its method's or event's heading. `check-packages`, part of `just check`, runs it.

Reword the text that describes what is not built: the plugin sentence in `api.call`'s details (`methods/api.rs`) and "a plugin" in the `client` noun's line (`methods/nouns.rs`). Read the generated page for any other such sentence. `docs/README.md` gains a line for `reference/`. Commit `api.md`.

To try: read `docs/reference/api.md`; change a summary and run `just check`.

### Step 2: A reference page counts as code to the selector and CI
- delivers: R14, R15

In `affected.py`, a table of folders outside a crate that belong to one, `{"docs/reference/": "steg"}`, read by `owner()`, so `selection`, `touched_crates` and `check-affected` agree. Cases in `test_affected.py`: a change under `docs/reference/` selects `-p steg`; one elsewhere under `docs/` or under `intent/` selects `none`. The existing cases stay.

In `ci.yml`, both `paths-ignore` blocks become `paths` with `"**"`, `"!docs/**"`, `"!intent/**"`, `"docs/reference/**"`, in that order, and the comment that nothing reads `docs/` is corrected. `test_ci_paths.py` holds both triggers to that list and order.

To try: edit `api.md` by hand and run `just test`: it selects `steg` and fails.

### Step 3: The CLI page, with commands and exit statuses
- delivers: R1, R2, R6, R7, R12

In `exit.rs`, a public table of the statuses 0, 1, 2, 3, 4 and 130, each with its meaning as doc-2 section 6 gives it, as named entries. Every function there returns an entry's number, and so do `Printed::status` (`console.rs`), `main.rs` and any literal status found in `connect.rs`. Nothing returns the 130 entry; the page says an interrupt ends `steg` by SIGINT, which a shell reports as 130. A test holds every `ErrorRecord.exit_status` to a number in the table.

`reference.rs` renders `cli.md` from `cli::build(&description())` after calling `Command::build()`, so `--help` and `-h` are in the tree: the root's flags, then every noun, verb, `version` and `completion`, with each positional, flag, both forms of each switch, value names, choices and help. Then the statuses.

`tests/reference.rs` walks the built tree separately and looks for every command and argument under its command's heading. Commit `cli.md`.

To try: read `docs/reference/cli.md` beside `steg pane split --help`.

### Step 4: Mark what the build describes and does not do
- delivers: R10

`crates/sdk/src/marks.rs`: a list outside `Description`, so the API's payload and format do not change. A mark names a method, a parameter of one, or a reply field of one, and one reason: not built, needs an attachment, no command-line rendering, no effect, always empty. It holds no task id and no release. Both pages print the reason at the marked item (fields on the API page).

The marks are those R10 lists, less any built by then. One more is always empty on `main` and R10's wording covers it: a tab's `title` (`record_for` in `crates/server/src/dispatch/tab.rs` sets `None`), in `tab.list` and `tab.show`.

`crates/steg/tests/reference_marks.rs`, against a real server with a throwaway socket, through the `steg` binary and, where a connection must stay open, `steg_sdk`:

- every described method is called once; it answers `NotImplementedYet` exactly when marked not built, and `server.stop` has a server of its own;
- the "needs an attachment" methods fail from a command with status 1, and the same call from an attached connection succeeds;
- the methods marked "no command-line rendering" are exactly those whose `follows` is `Attachment`;
- a table with one entry for every (method, parameter) in the description, each either a case showing the parameter's effect or a pointer to its mark. The test fails when a described parameter has no entry, when a marked one shows an effect, and when a call answers not built without a mark;
- each "always empty" field is absent from a reply taken where the field would have a value.

A parameter found to have no effect that R10 does not list is marked and named in the pull request. This is the largest step (about a hundred parameters); it may be cut into a task for the marks and refusals and one for the parameter table, the second finishing R10.

To try: find `session focus` on either page, run it, and see the refusal the page describes.

### Step 5: Target forms and environment variables
- delivers: R8

`crates/sdk/src/target_forms.rs`: each form (full identifier, `@` and a shortened one, a name, a position, `steg://local/...`) with its words and an example. `help_text` in `tree.rs` builds its sentence from it with the same text as now. A test in `crates/kernel/src/target.rs` builds a tree and resolves each example as the page says.

`crates/sdk/src/environment.rs`: each variable's name as a constant, and a table of meaning and whether `steg` reads it or sets it in a pane. It holds those R8 names and what else the code reads or sets by name: `HOME` (`app/src/window.rs`, `login_env.rs`), `STEG_BINARY` (`app/src/startup.rs`), `LOGNAME` where `login_env.rs` sets it, and any added by then. Replace the literals with the constants in the files listed above.

`crates/steg/tests/reference_environment.rs` reads the source under every `crates/*/src`, leaving out `#[cfg(test)]` modules, and fails on a capitals-and-underscores string literal that is not in the table (with a short, named list of those that are not variables), and on a `STEG_` name in `server/src/zsh/` that is not. The app is not a dependency of `steg`, so for an app-only change it is `check-packages` in the full `just check` that runs it, not the selected tests.

`cli.md` gains both sections.

To try: read the two sections, then `env | grep STEG_` in a pane.

## Risks

- **Step 4 is the riskiest.** A test per parameter is many cases against a real server: it can be slow or flaky, and may show ignored parameters nobody listed. Wait on events and replies, never on time, and share a server between cases that do not disturb each other.
- **C1:** the error lists are repeated as written and may miss a code (`api.call`). Every code is still in the error table. Nothing here claims a list is complete.
- **C2:** the marks are a second thing beside the description. They stay outside it, and step 4's tests hold them to the server. Putting them in the description would need decision-1 amended first by its own pull request; this plan does not do that.
- **C3:** every later API or CLI change must regenerate, and branches can conflict in the pages. Settle by running the recipe. A stale merge with no conflict fails on `main`, which is why step 2 comes before there are many changes to catch.
- The environment scan reads source text, so a name built at run time or an unusual spelling escapes it.
- From step 3 until step 4 the pages list unbuilt items unmarked. Build the two close together.
- A wrong `paths` order in `ci.yml` skips CI without a failure; step 2's test holds the order, and the first pull request that changes only a page should show a run.

## Proof

- **R1:** both files are committed with the header; `tests/reference.rs` compares them; a person reads them with no server running.
- **R2:** `just generate-reference` on a clean checkout with no server leaves `git status` clean; after deleting both pages it restores them and changes nothing else.
- **R3, R4, R5, R9:** the walk over the description and settings in `tests/reference.rs`.
- **R6:** the walk over the built command tree in `tests/reference.rs`, including `version`, `completion`, both switch forms and `--help`.
- **R7:** the test that every error's status is in the table; `cli_exit_statuses.rs` still passes, `sigint_during_a_hung_call_ends_the_process_by_signal` among it.
- **R8:** the example test in `target.rs`, and `tests/reference_environment.rs`; on the pull request, the latter failing with an unlisted name added.
- **R10:** `tests/reference_marks.rs`; on the pull request, it failing with one mark removed and with one table entry removed.
- **R11:** CI regenerating on another machine compares byte for byte; `tests/reference.rs` also asserts neither page holds the runner's `HOME` value, `/Users/` or `/home/`.
- **R12:** on the pull request, `just check` failing after a summary is changed and again after a flag's help is, each naming `just generate-reference`.
- **R13:** on the pull request, the same after a hand edit and after deleting a page.
- **R14:** the cases in `test_affected.py`.
- **R15:** `test_ci_paths.py`, and the CI run on the first change to only a page.
