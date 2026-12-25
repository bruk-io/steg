---
kind: task
step: 4
delivers: [R10]
depends: [03-cli-page-commands-and-exit-statuses]
size: 5
---
# Task: Mark on both pages what the build describes and does not do

## What to build

The first of two parts of step 4 of `intent/read-reference-docs-for-the-cli-and-api/plan.md` (spec R10): the marks, how the pages print them, and the tests for refusals, attachment, rendering and empty fields. The second part, task 05, is the table with an entry for every parameter. This is a 5: it touches the sdk, the renderer and a test against a real server, and may show gaps the spec does not list.

- New `crates/sdk/src/marks.rs`, exported from `crates/sdk/src/lib.rs`: a list outside `Description`, so the API's payload and format do not change. A mark names a method, a parameter of one, or a reply field of one, and one reason: not built, needs an attachment, no command-line rendering, no effect, or always empty. It holds no task id and no release.
- `crates/steg/src/reference.rs` prints the reason at the marked item on `api.md` and `cli.md` (reply fields on the API page). Regenerate both.
- The marks are those R10 lists, less any built by then: `session focus` and `tab move --to` (not built); `tab declare-size`, `pane declare-size`, `pane detach` (need an attachment); `pane attach` (no command-line rendering); `session new --focus` and `--no-focus` (no effect); a client's `last_active` (always empty). Add a tab's `title` in `tab.list` and `tab.show` as always empty (`record_for` in `crates/server/src/dispatch/tab.rs` sets `None`), unless it is filled by then. `bring-work-in-front-of-the-person` builds `session focus` and `session new --focus`; do not mark what it has landed.
- New `crates/steg/tests/reference_marks.rs`, against a real server on a throwaway socket, through the `steg` binary and, where a connection must stay open, `steg_sdk`. Wait on events and replies, never on time:
  - every described method is called once, and answers `NotImplementedYet` exactly when marked not built; `server.stop` has a server of its own;
  - each "needs an attachment" method fails from a command with status 1, and the same call from an attached connection succeeds;
  - the methods marked "no command-line rendering" are exactly those whose `follows` is `Attachment`;
  - each "always empty" field is absent from a reply taken where it would have a value;
  - each parameter marked no effect or not built shows no effect or is refused.

## Done when

- Every item R10 lists and not built by then is marked on the pages with its reason, as is a tab's `title` if still empty.
- `Description` and the API payload are unchanged.
- `reference_marks.rs` holds the five checks above and passes.
- The pull request shows that test failing with one mark removed.
- `just check` passes.
