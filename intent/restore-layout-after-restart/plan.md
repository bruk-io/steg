---
kind: plan
---
# Plan: A person gets their layout back after the server restarts or the Mac reboots

## Files that change

- crates/sdk/src/paths.rs
- crates/sdk/src/record.rs
- crates/sdk/src/ending.rs
- crates/sdk/src/description/shapes.rs
- crates/sdk/src/description/methods/errors.rs
- crates/sdk/src/description/methods/pane.rs
- crates/sdk/src/description/methods/server.rs
- crates/sdk/src/description/methods/session.rs
- crates/sdk/src/description/methods/tests.rs
- crates/kernel/src/lib.rs
- crates/kernel/src/ids.rs
- crates/kernel/src/tree.rs
- crates/kernel/src/session.rs
- crates/kernel/src/tab.rs
- crates/kernel/src/pane.rs
- crates/kernel/src/restore.rs (new)
- crates/kernel/src/held.rs (new)
- crates/server/src/lib.rs
- crates/server/src/config.rs
- crates/server/src/listen.rs
- crates/server/src/state_dir.rs (new)
- crates/server/src/id_mark.rs (new)
- crates/server/src/saved.rs (new)
- crates/server/src/saver.rs (new)
- crates/server/src/signals.rs (new)
- crates/server/src/login_env.rs
- crates/server/src/front.rs
- crates/server/src/pane.rs
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/events.rs
- crates/server/src/runtime/lifecycle.rs
- crates/server/src/runtime/start.rs
- crates/server/src/runtime/input.rs
- crates/server/src/runtime/restore.rs (new)
- crates/server/src/dispatch/pane.rs
- crates/server/src/dispatch/session.rs
- crates/server/src/dispatch/server.rs
- crates/server/src/dispatch/outcome.rs
- crates/server/tests/saved_layout.rs (new)
- crates/server/tests/restore.rs (new)
- crates/server/tests/pane_send.rs
- crates/steg/src/main.rs
- crates/steg/src/cli/connect.rs
- crates/steg/tests/support/mod.rs
- crates/steg/tests/cli_restore.rs (new)
- crates/steg/tests/cli_output_formats.rs
- crates/steg/tests/cli_exit_statuses.rs
- crates/steg/tests/cli_api_call.rs
- crates/steg/tests/cli_connection_arbitration.rs
- crates/steg/tests/cli_error_candidates.rs
- crates/steg/tests/cli_no_server.rs
- crates/steg/tests/cli_send_and_watch.rs
- crates/steg/tests/cli_target_error_messages.rs
- crates/steg/tests/cli_target_grammar.rs
- crates/steg/tests/cli_terminal_context.rs
- crates/steg/tests/idle_stop.rs
- crates/steg/tests/login_environment.rs
- crates/steg/tests/server_show_stop.rs
- crates/steg/tests/server_start.rs
- crates/app/src/lib.rs
- crates/app/src/last_session.rs (new)
- crates/app/src/startup.rs
- crates/app/src/window.rs
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/closing.rs
- crates/app/src/window/attachment_tests/palette/stopped.rs (new)
- crates/app/src/empty.rs
- crates/app/src/sessions.rs
- crates/app/src/palette.rs
- crates/app/src/closing.rs
- crates/app/src/caption.rs
- crates/app/src/tabs.rs
- crates/app/src/status_motion.rs
- crates/app/examples/capture_scenario/main.rs
- crates/app/examples/capture_scenario/scenario.rs
- crates/app/examples/capture_scenario/sampler.rs
- crates/ui/src/atoms/button.rs
- crates/ui/src/molecules/pane_caption.rs
- justfile
- docs/spec/doc-1 - Spec-steg-the-overview.md
- docs/spec/doc-2 - Spec-CLI.md
- docs/spec/doc-8 - Spec-server-and-sessions.md

## Order of work

Steps 1 to 8 need only what is on `main`. Step 9 is a pull request of documents alone. Steps 10 and 11 wait on C5. Each of steps 1 to 8 ends with `just check`.

Shared with neighbours, one owner each:

- The state folder (`paths.rs` functions, `state_dir.rs`) is also in step 4 of `know-when-the-server-is-old-or-failing`'s plan. Whichever is built first writes it, under those names; the other uses it.
- The session shown last (R17) and "Start again" (R18) are owned here. They replace `a-window-to-work-in` plan steps 45 and 47, and step 46 is taken into step 10. None of the three has a task or is on `main`; no task is to be cut for them there. If one is built anyway, the step here changes it.
- `open-more-than-one-window` R12 and `rename-tabs-and-sessions-in-the-window` R14 use step 8 and write no second record.

### Step 1: No identifier is used twice
- delivers: R12

- `crates/sdk/src/paths.rs`: two pure functions, the state folder from `XDG_STATE_HOME` and `HOME` (unset or relative gives `~/.local/state/steg/`), and a file name for a socket: a fixed stem when the socket is what `socket_path` gives with no explicit value, else `<stem>-<FNV-1a of the path>`. The hash is written out, since std's may change between releases.
- `crates/server/src/state_dir.rs` (new): makes the folder with mode 0700 and each file with mode 0600 and `O_NOFOLLOW`, from creation; refuses a link, a non-regular file, another owner and write access for others, on the folder and on each file, for reading and writing; writes atomically (temporary file, `fsync`, rename, `fsync` of the folder).
- `crates/kernel/src/ids.rs`: `Ids::starting_at(u64)` and a read of the next value; `Tree` takes the starting value. The kernel reads no clock or file.
- `crates/server/src/id_mark.rs` (new): the start is the larger of the mark on disk and the seconds since 1970 times 256, the part of a second counted, so that two servers started within one second with no mark still differ; the mark written is the start plus 2^20, before the accept loop. When half the block is used, checked after each request and each new client, the next block is written from a thread of its own. An unreadable or refused mark leaves the time.
- `ServerConfig` gains `state_dir: Option<PathBuf>`, `None` by default, so in-process tests and `examples/zsh_server.rs` write nothing. `run_server_start` (`crates/steg/src/main.rs`) sets it from the server's environment.
- So no test or capture writes into the person's folder: every test in `crates/steg/tests` that starts the binary sets `XDG_STATE_HOME` through `support/mod.rs`, and `just capture-scenario` sets it under `$sock_dir`.

A person can try: restart the server twice and see that no identifier repeats.

### Step 2: The server saves the layout after each change
- delivers: R15, R16, R22, R24, R25

- `crates/kernel/src/restore.rs` (new): plain types for sessions (key, label, colour, current tab), tabs (label, tree of splits with ratios, current and filled pane) and panes (label, generated name, folder), and `Tree::arrangement()` that reads them. No ids, commands, titles, statuses or output are in the types. `Session` gains a lasting key drawn from the tree's `RandomIndex`. The folder is left empty until step 4.
- `crates/server/src/saved.rs` (new): one format number, and load and save through `state_dir.rs`. The file is built and read as `serde_json::Value` by hand: `steg-server` may use `serde_json` and not `serde` (`boundaries.toml`), so no dependency is added.
- `crates/server/src/saver.rs` (new): a thread that writes the newest arrangement it has been sent. `Runtime::handle` and `apply_event_locked` build the arrangement under the state lock after a change and send it if it differs; nothing is written under the lock. A failed write keeps the old file, is retried at the next change, and is recorded so that `server show` says saving is failing (`ServerRecord`, `server_fields()`, `dispatch/server.rs`, `outcome.rs`).
- A stop: `Runtime::stop` (`lifecycle.rs`) writes the arrangement and stops the saver for good, before `force_end`. The join of the saver is bounded.
- The socket file name keys the layout file (R25).
- `float-a-pane-above-the-splits` and `give-a-session-any-colour`: if built by now, their floating places and `custom_colour` are in these types.

Saved but not yet read. A person can try: change splits and names, run `steg server stop --force`, then read the file.

### Step 3: A pane whose program ended is held for 5 seconds
- delivers: R4, R5

- `crates/kernel/src/held.rs` (new), pure: a pane closed by its program ending is held for 5 seconds with the arrangement of its tab as it was. A merge puts held panes back into the live arrangement: beside the surviving sibling with the same side and ratio, else by splitting the tab's first pane; a tab or session that went with it is put back at its position. A tab or session closed by a request drops its holds.
- The runtime's drain thread (`runtime/mod.rs`), which already wakes when a status ends, also wakes when a hold ends and hands `saver.rs` the arrangement; `saver.rs` only writes what it is given. A stop writes the arrangement with its holds.

A person can try: type `exit` in a pane and read the file before and after 5 seconds.

### Step 4: Signals stop the server cleanly, and each pane's folder is saved
- delivers: R6

- The pane's folder: `Front::look` (`front.rs`) also reads `process::folder` of the pane's own process at every look, whatever the program reported, and sends it as a new `PaneEvent`; `Pane` keeps it apart from `cwd`. `restore.rs` takes the saved folder from that alone, and `Runtime::stop` reads each live pane's once more before it writes.
- `crates/server/src/signals.rs` (new): blocks `SIGTERM`, `SIGINT` and `SIGHUP` before any thread is started and waits for them with `sigwait` on a thread that calls `Stopper::stop()`. `run_server_start` calls it; `listen::run` does not, so tests keep their own signals. `portable-pty` 0.9 clears the signal mask in the child (`unix.rs`), so panes are not affected. `std` does not, so the login shell that is asked for the environment (`login_env.rs`) is started with the three unblocked, or what a profile leaves running would inherit the block. An explicit `server start` leaves an inherited ignore of any of them alone, so `nohup` and a shell's background job keep their meaning; a server started on demand puts it back to the default.

A person can try: `cd` in a pane, send the server `SIGTERM`, then read the file.

### Step 5: `pane send` to a restored pane needs `--force`
- delivers: R11, R13

It comes before restoring, so that no server restores a pane without the refusal. Nothing marks a pane restored until step 6; the tests here mark one themselves, in `dispatch/pane.rs` and `runtime/input.rs`, and step 6 adds the cases through a real restart in `cli_restore.rs`.

- `crates/kernel/src/pane.rs`: a pane can be marked restored. `PaneRecord` gains `restored`, optional and defaulted.
- `note_input_locked` and a successful `pane send` clear it.
- `pane.send` gains the switch `force`; `dispatch/pane.rs::send` refuses a restored pane without it, with a new `ErrorCode::PaneRestored`, exit status 1, saying the pane was restored and `--force` sends anyway. `api call` gets the same refusal.

### Step 6: A new server restores the layout
- delivers: R1, R2, R3, R7, R8, R9, R10, R20, R21, R23

One step, because restore must not ship without the handling of a bad file.

- `restore.rs`: `Tree::restore` builds sessions, tabs and panes from the plain types. A label that `label::validate` or the pane name collision rule refuses is dropped. Every pane is `Program::Shell` in its saved folder, or in the home folder when that is gone or cannot be entered, and is marked restored (step 5).
- `crates/server/src/runtime/restore.rs` (new), called from `listen::run` after `bind_server_address` and before the idle wiring and the accept loop: loads, restores and starts each shell through `launch_spec` and `pane::start`, at `DEFAULT_PANE_SIZE` until a client declares one.
- A shell that cannot be started (R10): the pane gets a stand-in `SpawnedProgram` in `pane.rs` whose output is the reason, and `Pane` is told not to close when it ends. It stays, ended, with its saved folder, and `pane start` runs it again.
- Before the first save, the bytes read are written as the restored copy, when they held a session. If that write fails, nothing is saved over the layout and `server show` says saving is failing.
- A file that is damaged, cut short or of an unknown format is renamed to the unreadable copy; one refused by `state_dir.rs` is left and not written over for that server's life. The server starts with none, and `server show` gives what happened, why and the path. A newer copy of one kind replaces the older; nothing else is deleted (C4).
- `ServerRecord` gains what was restored.
- R21: the format 1 fixture committed in `saved.rs`'s tests is never edited; a later format adds a reader.
- If `crates/sdk/src/ending.rs` is on `main`, this step adds its "the layout returns" value, chosen when the running server reports restoring, and changes the words that plan and spec give for a server that restores nothing.

A person can try: split, name, `steg server stop --force`, then `steg session list`.

### Step 7: A person can start clean
- delivers: R14

`server start` gains the switch `restore` (`methods/server.rs`), on when not given, with a summary for `--no-restore`. The CLI makes both `--restore` and `--no-restore` from the one name (doc-2 section 5). `run_server_start` reads `restore` with a default of true and passes it to `ServerConfig`. The layout file is renamed to the discarded copy before anything is loaded; the identifier mark stays. With a server already on the socket the command says so and exits 1, changing nothing, where today it exits 0.

A person can try: `steg server start --no-restore`.

### Step 8: The app opens the session it showed last
- delivers: R17

`SessionRecord` and the description's session fields gain `key`, optional and defaulted. `crates/app/src/last_session.rs` (new) reads and writes `~/Library/Application Support/steg/last-session.json`, holding the key, and picks from a record and a session list. `window.rs` writes it, through a second file and a rename, when it first shows a session and each time it shows another; `AppWindow::new` is given the path or none, and the capture tool and tests give none or a folder of their own. In `startup.rs`, `attach_over` takes the remembered session when listed and otherwise calls `find_or_make_session`; if it ends before `tab.list`, `steg-app` is opened. A record in another form and a server with no key give `steg-app`. No window drawing changes. Every place that builds a `SessionRecord` or `PaneRecord` literal gains the new fields.

A person can try: show another session, quit and reopen, and again after a server restart.

### Step 9: The specs say what comes back

A pull request of documents alone, merged with or right after step 6: doc-1 section 10's line on sessions surviving a restart and section 7's answer to intent question 6, the first line of doc-8's "Out of scope", and doc-2's `server start --no-restore` and `pane send --force`. No decision record changes.

### Step 10: The window says the server stopped, and starts it again
- delivers: R18

Waits on C5: the design artifact (decision-10) draws the new second sentence first. At version 1798168242-fe7a, the one the spec read and still current, it has only "Every session, and every program running in one, ended with it."

- Groundwork, as step 46 of `a-window-to-work-in`: the capture scenario step `stop_server` (`scenario.rs`, `sampler.rs`), so the screen can be captured.
- `window.rs`: a phase for a server that was there and stopped, to which `ClientEvent::Disconnected` leads from an attached window. It drops the attachment with its panes, palette, find field, question and hold, holds the last failure's reason, and while a start is under way holds what is typed. A click or a Cmd-N that is not a repeat starts a startup thread as opening does and attaches by step 8's rule; `startup.rs` retries once a connection closed with no hello.
- `empty.rs` draws it, words and look from the artifact; `button.rs` takes no icon; `tabs.rs` shows the muted "+" alone.
- `know-when-the-server-is-old-or-failing` step 7 builds on this screen.

A person can try: stop the server with the window open and press "Start again".

### Step 11: The window marks a restored pane
- delivers: R19

Waits on C5: the mark, its words and when it goes are drawn first, and its task takes them from there. Expected in `caption.rs` and `pane_caption.rs`, read from `PaneRecord::restored`; the window learns it has gone by reading the pane again after its first input. Nothing is designed here.

## Risks

- Step 2 is the riskiest. It hooks every change to the tree, and a missed path loses a change silently. The server test drives each tree method through `Runtime::handle` and reads the file.
- The merge of held panes (`held.rs`) is the hardest logic: wrong, it loses or resurrects panes. It is pure, so it is tested with every order of exits, splits, moves and closes.
- Step 6 changes the start of every server. Many shells start before the first request is answered; a client waits `connect_timeout` for its hello. The task records the time to the first answer with 30 panes; if it nears the timeout, stop and tell the owner.
- The state folder comes from the server's environment. With `XDG_STATE_HOME` set only in a shell profile, a server started by the app and one started by a command use different folders, against R1. It is what the spec says; unchanged without that variable.
- An older CLI does not know `PaneRestored`; rebuild both together.
- C1: labels are saved, owner-only, and nothing else typed. C2: only the process's own folder is saved. C3: identifiers grow to ten digits, and `pane send` is refused until typed in or forced. C4: steg deletes only a copy replaced by one of its kind. C5: steps 10 and 11 cannot be cut into tasks. C6: 2 and 5 seconds are used as the spec has them.
- C7: nothing here shows how macOS ends programs at a reboot; only the real reboot below does. C8: shells that all end at once empty the layout after 5 seconds; the restored copy is relied on. C9: nothing from an environment is saved, and no command runs.

## Proof

- R1: `cli_restore.rs`: two named sessions, then each of `server stop --force`, `SIGTERM`, `SIGINT`, `SIGHUP` and `SIGKILL` (after the save); the first command to the next server, on demand or explicit, lists both in order. The owner reboots and logs out once and finds the layout (C7), recorded on the pull request.
- R2: `restore.rs` tests in the kernel and server: nested splits with unequal ratios and three tabs; `tab list --json` before and after matches but for ids.
- R3: the same test: labels, generated names, colour, current tab and pane, filled pane; no title or status. A file with a now-invalid label restores the rest.
- R4: `saved_layout.rs`: after `pane close`, `tab close` and `session close` the file is without them within 2 s; after a shell's `exit` it has the pane until 5 s, then not. `held.rs` unit tests with given times.
- R5: `saved_layout.rs`: kill the shells, stop at once; then `SIGKILL` the server within 5 s; both files have the panes. Control: with holds off the test fails.
- R6: `saved_layout.rs`: each kind of change is in the file within 2 s; a change followed at once by `server stop`, and by each signal, is in it.
- R7: `cli_restore.rs`: with no client attached the shells run; `pane send --force` runs a command.
- R8: `cli_restore.rs`: a command pane that appends to a file when run; after restart the file is unchanged, the pane is a shell and the saved file has no part of the command.
- R9: `cli_restore.rs`: after `cd` the shell starts there; a folder sent by escape sequence is not used; a removed folder and one with no permission give home.
- R10: `restore.rs` (server) with a launcher failing for one folder: the pane is there with the reason, the others run, and it is still saved after 5 s.
- R11, R13: `cli_restore.rs` and `pane_send.rs`: `restored` is shown; `pane send` and `api call pane.send` fail with status 1 and nothing arrives; `--force` sends and clears it; typing on an attachment clears it; an ordinary idle shell still takes `pane send`.
- R12: `cli_restore.rs`: an id held from before a restart gives status 3, with the layout restored, discarded and damaged, and with the mark removed. `ids.rs` and `id_mark.rs` unit tests of the start.
- R14: `cli_restore.rs`: no sessions, the discarded copy equals the old file; with a server running, status 1 and nothing changed.
- R15: `saved_layout.rs`: a marker in typed text, output, environment, title, status and command is nowhere in the folder; the labels and folders are.
- R16: modes are 0700 and 0600; a linked file or folder and a writable one are not read or written, their targets unchanged; another owner by a unit test of the pure check.
- R17: `last_session.rs` unit tests; `startup.rs` against a real server: another session shown, reopen, and after two restarts, opens it; unknown key, none, and ended give `steg-app`.
- R18: `stopped.rs` and `startup.rs`: what each prior state becomes, "+" does nothing, click and Cmd-N, a failed start, typing before and during; stills from a stop-server scenario against the drawing.
- R19: stills against the drawing, before and after typing; `caption.rs` unit tests.
- R20: `restore.rs` with truncated, garbled, future-format and refused files: the server starts empty, the file is kept, `server show` says why and where.
- R21: the committed format 1 fixture restores.
- R22: a unit test of the write with a failure injected at each stage leaves the old file; `saved_layout.rs` with a read-only folder: the server goes on and `server show` says saving is failing.
- R23: restore with sessions, change everything: the copy is byte for byte the file read. Restore of an empty layout leaves the copy.
- R24: `saver.rs` test with a writer that never returns: `pane send`, output and `session list` answer within their usual bounds, and `server stop` ends.
- R25: `cli_restore.rs`: two sockets, two files; neither restores the other's.
