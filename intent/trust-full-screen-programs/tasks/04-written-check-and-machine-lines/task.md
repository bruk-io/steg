---
kind: task
step: 4
delivers: [R1, R2, R3, R4]
depends: [01-marked-frames, 02-focus-reports, 03-theme-colour-replies]
size: 5
---
# Task: The written check exists and its machine lines run with one command

## What to build

Step 4 of `intent/trust-full-screen-programs/plan.md`: a written check of vim, htop, tmux and Claude Code, and one command that runs its machine lines against the real programs. It is a 5 because it depends on programs outside the repository whose behaviour in a test pty is not yet known. It is not split: the document, the test and the record it appends share one list of line ids.

- New `docs/acceptance/full-screen-programs.md`: for vim, htop, tmux and Claude Code, one line with an id for each of these that the program uses, marked "machine" or "by hand": it starts and draws its whole screen; it redraws at the new size after a resize; no redraw is seen half drawn; quitting puts back what was there before; truecolour, mouse and pasted text work; it is told of focus and learns the colours. It ends with a results section.
- New `crates/server/tests/full_screen_programs.rs`: one `#[ignore]` test, so `just test` and `just check` never run it. It starts a real server on a socket of its own, with a `LoginShell` whose home is a temporary directory and whose environment holds only `PATH`; tmux gets a socket and `TMUX_TMPDIR` there and no config file. It attaches, declares size, keyboard and colours, and runs vim, htop and tmux in real panes. Claude Code has no machine line.
- Machine lines: starts and draws; redraws at a new declared size; quitting puts back a marker printed before; and for those that use them, truecolour, mouse, pasted text, focus and colours. vim is the witness for focus and colours, writing what it was told to a file in the temporary home. htop is sent only its quit key. A missing program, or a line that cannot be run, is a failed line, never a skip.
- The test closes its own panes, kills its own tmux server, stops its server and signals nothing else. It reads none of the person's program settings or files, reaches none of their sessions and uses no account or credential.
- The test builds the record from typed values only (date, commit, version numbers cut to digits and dots, line id, pass, fail or not run), appends it to the results section, then fails if any line failed. No screen text, screenshot, path under a home directory or host name goes in. It refuses to record on a tree with uncommitted changes, leaving `docs/acceptance/full-screen-programs.md` out of that check. Lines by hand are written "not run".
- `justfile`: a new recipe `check-full-screen` runs it with `--ignored`; it is not a dependency of `check`.

A failing machine line is recorded, not fixed here: a fix within the spec's requirements is its own task.

A person can try: `just check-full-screen`, then read the new record.

## Done when

- The document has a line for each thing listed above, for each program that uses it.
- `just check-full-screen` runs every machine line, and its appended record is pasted on the pull request.
- Run with a `PATH` lacking htop, it fails and records htop's lines as failed.
- After a run no tmux server, pane program or steg server of the run is left, and the person's own `tmux ls` and `steg session list` read as before.
- A unit test in the test file shows a version string holding a path is cut to its number.
- A record from the command has every by-hand line "not run".
- `just check` passes and does not run the new test.
