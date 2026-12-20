---
kind: task
step: 1
delivers: []
size: 1
---
# Task: Split the two genuinely mixed plain/--json/-q test functions

## What to build

Groundwork for the plan's step 1. No requirement is delivered by this task; it only
prepares two existing tests for Step 3 and Step 4 to rewrite later, with no behaviour
change of its own. Read `intent/a-command-line-a-person-can-read/plan.md`'s own Step 1
and its Decisions section (C3) before starting.

In `crates/steg/tests/cli_output_formats.rs`, split two functions that each mix a
plain-text assertion with `--json`/`-q` assertions in one function, so a later rewrite
of the plain form cannot also quietly touch the `--json`/`-q` half:

- `records_render_plain_json_and_quiet_through_a_real_server` (around `:245-298`)
  becomes two functions: one keeping only the plain-text assertion (`stdout_of(&plain)`
  against the `expected_plain_row`-built rows, around `:281-283`) - this is the function
  Step 3 later rewrites for the new table form - and one keeping the `-q` and
  `-q --json` assertions (around `:285-297`) moved verbatim, with no re-derivation,
  renamed, and with the `plain`/`expected_plain` setup it no longer needs removed.
- `record_renders_plain_json_and_quiet_through_a_real_server` (around `:302-331`) splits
  the same way: the plain-text assertion (around `:322-324`) into its own function (which
  Step 4 later rewrites for `show`'s labelled-line form), and the `-q` assertion (around
  `:328-330`) into another, moved verbatim.

Pick names for the four resulting functions yourself, each naming what it actually
proves (plain rendering, or `-q`/`--json`).

Do **not** touch `quiet_with_no_id_field_prints_the_first_declared_field` (around
`:588-620`): it has no plain-text assertion to split out - only a `--json` call used to
compute its own `expected` value, and a `-q` assertion - so it is already "the existing
test, untouched" and needs no change here. This is a known departure from the spec's own
text (which describes all three functions as mixed); the plan's own Decisions section
already names it, so do not raise it again as a finding.

Behaviour is unchanged by this task: no assertion's own expected value changes, only
where it lives and what its function is called.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or
  comment.
- Follow in full every skill you load for this task (including `testing`), use `asdlc`
  for this task's own branch and documents, never typing frontmatter by hand.

## Done when

- `records_render_plain_json_and_quiet_through_a_real_server` and
  `record_renders_plain_json_and_quiet_through_a_real_server` each no longer exist as a
  single function; each is replaced by two functions, one asserting only the plain form,
  one asserting only `-q`/`--json`, with every assertion's own expected value identical
  to before the split.
- `quiet_with_no_id_field_prints_the_first_declared_field` is untouched.
- `just test -p steg` (or whatever `just show-affected` selects for this diff) passes,
  with a diff limited to moving, renaming and deleting now-unused setup - no assertion's
  expected value changed. No negative control is needed or posted: nothing behavioural
  changes in this task.
- No image is owed by this task: nothing drawn in the app changes.
- This task reads `a-command-line-a-person-can-read`'s plan Step 1 before building, and
  its own `task.md` records nothing it does not do.
- `just check` passes on this task's own branch, posted as evidence on the pull request
  at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, both
  posted on the pull request.
- The pull request's push is verified on GitHub (`gh pr view <n> -R bruk-io/steg --json
  headRefOid,changedFiles`) before reporting this task done.
