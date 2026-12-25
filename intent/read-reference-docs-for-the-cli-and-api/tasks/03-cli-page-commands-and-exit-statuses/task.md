---
kind: task
step: 3
delivers: [R1, R2, R6, R7, R12]
depends: [01-api-page-recipe-and-check]
size: 3
---
# Task: The CLI reference page, with every command and exit status

## What to build

Step 3 of `intent/read-reference-docs-for-the-cli-and-api/plan.md` (spec R1, R2, R6, R7, R12). Task 01 made `crates/steg/src/reference.rs` (`render()` returns (file name, text) pairs), `just generate-reference` and `crates/steg/tests/reference.rs`.

- `crates/steg/src/cli/exit.rs`: a public table of the statuses 0, 1, 2, 3, 4 and 130 as named entries, each with its meaning as `docs/spec/` doc-2 section 6 gives it. Every function there returns an entry's number, and so do `Printed::status` (`cli/console.rs`), `main.rs` and any literal status in `cli/connect.rs`. Nothing returns the 130 entry. A test holds every `ErrorRecord.exit_status` to a number in the table.
- `reference.rs` renders `cli.md` from `cli::build(&description())` (`cli/tree.rs`) after calling `Command::build()`, so `--help` and `-h` are in the tree: the root's flags, then every noun, verb, `version` and `completion`, with each positional, flag, both forms of each switch, value names, choices and help. Then the exit statuses. For 130 the page says an interrupt ends `steg` by SIGINT, which a shell reports as 130, and that `steg` does not exit with it.
- The header is the same as `api.md`'s. Headings and introductions written in the renderer name no method, flag or error of their own.
- `crates/steg/tests/reference.rs` walks the built tree itself and looks for every command and argument under its command's heading.
- Commit `docs/reference/cli.md`.

The `steg` binary gains no command.

## Done when

- `docs/reference/cli.md` is committed and gives every command `steg` accepts, with every argument, including `version`, `completion`, both forms of each switch and `--help`.
- It lists the six statuses with their meanings, and says of 130 what is written above.
- No status number is written outside the table in the CLI's own code paths named above, and the test that every error's status is in the table passes.
- `cli_exit_statuses.rs` passes unchanged, `sigint_during_a_hung_call_ends_the_process_by_signal` among it.
- The pull request shows `just check` failing, naming `just generate-reference`, after a flag's help is changed.
- `just check` passes.
