---
kind: task
step: 9
delivers: []
depends: [11-tab-reconciliation-and-focus-belief, 30-follow-the-sessions-current-tab, 09-capture-mid-scenario-mutation]
size: 2
---
# Task: Capture-scenario stills proving tab reconciliation and the session's current tab, with no restart

Cut from a pre-check (2026-12-22): neither task 11 (narrowed) nor the task following it can
capture the still their own design artifact section calls for, since the headless capture tool
cannot yet make a server-side call mid-scenario (task 09, not yet built, independent of every
task above it - it touches only `crates/app/examples/capture_scenario/`). Rather than leave a
dangling "Done when" line on either, both are proved at the level of the window's state with a
fake server, and the visual proof moves here, where it waits for task 09 alone.

## What to build

Before writing any code, check this task's own text against `main` as it stands, and report any
prescription the code has made wrong, or any proof that cannot fail, rather than building around
it.

Plan step 9's own visual proof. Two capture-scenario fixtures, each using task 09's own new step
kind:

- One pane, then a split made through that step, with the window showing two panes afterward and
  no app restart between the two stills (task 11's own mechanism, proven visually).
- Two tabs, then a `tab.focus` made through that step naming the one not shown, with the window
  showing the other tab's own panes afterward and no app restart between the two stills (the
  session's-current-tab task's own mechanism, proven visually).

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- Both capture-scenario fixtures exist, and each produces its own before/after pair of stills.
- Both pairs are posted on the pull request.
- Each fixture is run twice and its captures diffed byte-identical - the same proof
  `record-the-app-without-a-window`'s own requirements were built against - posted on the pull
  request.
- `just test` passes (it selects the affected crates itself; this change must select
  `steg-app`; the example target compiles under `cargo test`/`cargo build`, per
  `crates/app/CLAUDE.md`'s own note that neither command executes it).
