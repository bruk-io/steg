---
kind: task
step: 6
delivers: [R1, R2, R3, R7, R8, R9, R10, R20, R21, R23]
depends: [04-an-ended-pane-is-held, 05-signals-and-folders, 06-restored-panes-need-force, 07-an-unusable-file-is-kept]
size: 5
---
# Task: A new server restores the layout

## What to build

**Do not merge or release this before the stopped-server words are right.** The spec's Design says "A build that restores does not ship with the old sentence" (C5): the window says "Every session, and every program running in one, ended with it.", which is false once this task restores the layout. This task waits for the new sentence to be drawn in the design artifact (`project/States.dc.html`), after which plan step 10's task is cut and made ready. The only other way is the owner accepting the old wording for the interim in an amendment to `spec.md`. Without one of the two, this task may be built and reviewed, but its pull request is not merged.

The second of two tasks for step 6 of `intent/restore-layout-after-restart/plan.md` (R1, R2, R3, R7, R8, R9, R10, R21): build the layout from the file that `07` loads and keeps.

- `crates/kernel/src/restore.rs`: `Tree::restore` builds sessions, tabs and panes from the plain types, keeping each session's lasting key, with no I/O. A label that `label::validate` or the pane name collision rule refuses is dropped. Every pane is `Program::Shell` in its saved folder, or in the home folder when that is gone or cannot be entered, and is marked restored (`06`).
- `crates/server/src/runtime/restore.rs`: restores and starts each shell through `launch_spec` and `pane::start`, at `DEFAULT_PANE_SIZE` until a client declares one, with no client needed. The first request a client makes is answered with the sessions there.
- A shell that cannot be started (R10): the pane gets a stand-in `SpawnedProgram` in `crates/server/src/pane.rs` whose output is the reason, and `Pane` is told not to close when it ends. It stays, ended, with its saved folder, and `pane start` runs it again.
- `ServerRecord` gains what was restored.
- If `crates/sdk/src/ending.rs` is on `main`, add its "the layout returns" value, chosen when the running server reports restoring, and change the words that the plan and spec of `know-when-the-server-is-old-or-failing` give for a server that restores nothing.

It is five because it changes the start of every server: many shells start before the first request is answered, and a client waits `connect_timeout` for its hello. Record the time to the first answer with 30 panes on the pull request; if it nears the timeout, stop and tell the owner.

`04-an-ended-pane-is-held` must be on `main`: without its hold, a shutdown that ends the shells before the server saves an empty layout, and the next server restores nothing.

R1 and R5 also need one real reboot and one real logout by the owner (spec C7), recorded on the pull request.

A person can try: split, name, `steg server stop --force`, then `steg session list`.

## Done when

- In `crates/steg/tests/cli_restore.rs` (new), two named sessions are listed in order by the first command to the next server, on demand or explicit, after each of `server stop --force`, `SIGTERM`, `SIGINT`, `SIGHUP` and `SIGKILL` after the save.
- `tab list --json` before and after matches but for identifiers, for nested splits with unequal ratios and three tabs; labels, generated names, colour, current tab and pane and filled pane come back; titles and statuses do not; a file with a now-invalid label restores the rest.
- With no client attached the shells run; `pane send --force` runs a command, and without `--force` is refused.
- A command pane that appends to a file when run does not run again: the file is unchanged, the pane is a shell and the saved file holds no part of the command.
- After `cd` the restored shell starts there; a removed folder and one with no permission give home.
- With a launcher failing for one folder, that pane is there with the reason, the others run, and it is still saved after 5 s.
- An identifier from before the restart gives status 3; the committed format 1 fixture restores; two sockets restore only their own.
- The time to the first answer with 30 panes, and the owner's reboot and logout, are on the pull request.
- Step 10's sentence is drawn and its task is cut and ready, or `spec.md` has the owner's amendment accepting the interim wording; the pull request names which.
- `just check` passes.
