---
kind: plan
---
# Plan: Claude Code, vim, htop and tmux draw whole, know the theme, and are shown to work

## Files that change

- third_party/ghostty-vt-patched/src/render.rs
- third_party/ghostty-vt-patched/README.md
- third_party/ghostty-vt-patched/render-held.patch (new)
- third_party/README.md
- crates/kernel/src/terminal.rs
- crates/kernel/src/client.rs
- crates/kernel/src/session.rs
- crates/kernel/src/tree.rs
- crates/kernel/src/error.rs
- crates/kernel/src/lib.rs
- crates/sdk/src/screen.rs
- crates/sdk/src/lib.rs
- crates/sdk/src/description/methods/session.rs
- crates/sdk/src/description/methods/shared.rs
- crates/sdk/src/description/methods/tests.rs
- crates/server/src/pane.rs
- crates/server/src/connection.rs
- crates/server/src/dispatch/mod.rs
- crates/server/src/dispatch/lookup.rs
- crates/server/src/dispatch/kernel_error.rs
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/attach.rs
- crates/server/src/runtime/input.rs
- crates/server/src/runtime/lifecycle.rs
- crates/server/src/runtime/events.rs
- crates/server/src/runtime/window_facts.rs (new)
- crates/server/tests/marked_frames.rs (new)
- crates/server/tests/window_facts.rs (new)
- crates/server/tests/terminal_replies.rs
- crates/server/tests/full_screen_programs.rs (new)
- crates/app/src/client.rs
- crates/app/src/window.rs
- justfile
- docs/spec/doc-2 - Spec-CLI.md
- docs/spec/doc-14 - Spec-wire-protocol.md
- docs/acceptance/full-screen-programs.md (new)

## Order of work

**What must land first.** Nothing. No other intent has to be built, and no decision record changes on the spec's reading of C4. If Bruk reads C4 the other way, a pull request that changes only `docs/decisions/decision-5 - Focus-is-a-path-in-the-servers-tree-and-a-window-belongs-to-the-app.md` lands before Step 2.

**What this shares with other intents.** This plan owns the held frame, `session.declare-keyboard`, `session.declare-theme-colours`, the replies for modes 2026 and 1004 and for OSC 10 and 11, and the acceptance document. `choose-terminal-colour-themes` owns the themes: the app here declares whatever it draws with, so a chosen theme is declared with no further work, whichever is built first. `press-shift-return-and-other-exact-keys` owns `CSI ? u`, `a-program-copies-to-clipboard` owns OSC 52, and `open-links-from-a-pane` owns OSC 8; each adds its own lines to the acceptance document and test. `hear-that-a-program-rang` and `a-program-copies-to-clipboard` also edit `drain_events`; the edits are apart, in any order. `read-reference-docs-for-the-cli-and-api`, when built, marks both new methods as not usable from the command line.

### Step 1: A redraw marked as one frame is shown as one frame
- delivers: R7, R8, R9

In `third_party/ghostty-vt-patched/src/render.rs`, add a way to read a `RenderState` again without updating it (`RenderState::held`, returning the `Snapshot`), and list it in that crate's `README.md`. Record it as the other changes to that crate are: `render-held.patch`, a changed-file notice at the top of `render.rs`, and in `third_party/README.md` the new patch, the files now changed and the check commands that apply each patch to the pristine crate.

In `crates/kernel/src/terminal.rs`, `render` becomes `Rc<RefCell<RenderState>>`, because the engine's callback must own a handle to it. `Terminal::new` registers `Engine::set_render_hold`. When a hold begins the callback updates that same render state from the engine, and keeps beside it what else a `Screen` needs from that moment: the palettes, mouse mode, bracketed paste, application cursor keys, the alternate screen, the size, a tracked reference to the top row of the viewport (`track_grid_ref`), and a hold number one higher than the last. If `copy-a-wrapped-line-as-one-line` (pull request 463) is on `main`, its wrap list is taken with the held rows, since live entries over held rows would make copy join the wrong rows; if that lands second, it adds the list to the held frame. The `disambiguate_keys` flag of `press-shift-return-and-other-exact-keys` (pull request 471) stays live, because it says how to send keys and not what is drawn. It does not call `clean`, so the dirty rows carry over and the first delta after the hold covers all that changed. The cursor's blink fact is the one read before the piece being written.

While `mode(Mode::SYNC_OUTPUT)` is on, `screen` and `changes_since` build from the held render state and never update it. `changes_since` gives a `Full` of the held frame when the hold number differs from the one it last reported or the caller is not current, and `Unchanged` otherwise; it does not call `clean`. `top_row` of a held frame comes from the tracked reference after the piece's `reconcile_prune`, or is `oldest_row` if that row was pruned or the alternate screen is up. `text`, `page` and `find` are not changed (the exception R7 states). `joined_screen_text`, which `pane capture --unwrap` of the screen reads and which was added after this plan was written, joins the held render state's rows by their wrap marks during a hold, since R7 covers that capture too. Add `Terminal::held_frame` (the hold number while holding, else none) and `Terminal::end_hold`, which turns the mode off with `set_mode`. `start_again` already turns 2026 off.

`is_reply_to_pass_on` passes `CSI ? 2026 ; n $ y` and no other mode reply.

In `crates/server/src/pane.rs`, `worker_loop` keeps the held number and a deadline one second after it was first seen; a new number restarts it, and no hold clears it. The deadline joins `next_tick` and `front.look_at()` in the wait, and is looked at before every command, as `front`'s is, so a program that never stops printing cannot put it off. When it passes, call `end_hold` and arm a tick. The `Exited` arm calls `end_hold` before `flush_ended`. `PaneCommand::Resize` needs nothing, since the engine ends a hold on resize.

Tests: kernel tests in `terminal.rs`, and `crates/server/tests/marked_frames.rs` with a real program.

A person can try: `printf '\e[?2026h'; echo held; sleep 5` shows `held` after one second, not at once and not after five.

### Step 2: A program that asks is told when its pane gains and loses the keyboard
- delivers: R10, R11, R12, R13

In `crates/sdk/src/description/methods/session.rs`, add `session.declare-keyboard`, a session target and a `keyboard` switch (`ValueKind::Boolean`), shaped as `tab.declare-size` in `tab.rs`. Add it to the pinned lists in `methods/tests.rs`. It needs a client id, which `dispatch` does not have, so answer it in `crates/server/src/connection.rs` as `tab.declare-size` is: add it to `INTERCEPTED_BEFORE_DISPATCH` and the refusing arm in `crates/server/src/dispatch/mod.rs`, and classify it `false` in `DEFAULTABLE_METHODS` (`dispatch/lookup.rs`). Add it to `docs/spec/doc-2 - Spec-CLI.md` (the verbs one noun owns in section 3, section 8's table, and the paragraph on commands that need an attached client) and `docs/spec/doc-14 - Spec-wire-protocol.md` (beside `tab.declare-size`).

In the kernel, `Client` keeps what it declared for each session, and `Tree` gains `declare_keyboard` and `pane_has_keyboard(pane)`. `declare_keyboard` refuses a client that views no pane of the session with a new `Error::ClientNotViewingSession`, mapped in `dispatch/kernel_error.rs` as `ClientNotViewingTab` is. It records no activity, so no client becomes latest. A declaration goes when its client disconnects or stops viewing the session. `pane_has_keyboard` is none until some window has declared for the pane's session, which the session remembers; after that it is true when the pane is the current pane of the current tab and a viewer has declared true.

`crates/server/src/runtime/window_facts.rs` holds one function that works out each pane's answer from the tree and sends a pane worker a command only when its answer changed. Call it wherever the tree can change or who is latest can: at the end of each branch of `Runtime::handle` (`runtime/mod.rs`), in `detach_pane` (`attach.rs`), after `note_input_locked` (`input.rs`), in `disconnect_client` (`lifecycle.rs`, which `connection.rs` calls), at the end of `apply_event_locked` (`events.rs`, where a shell's own exit closes its pane and makes another current), after `declare_keyboard` and `declare_theme_colours` (neither reaches `Runtime::handle`), after the two size declarations (`runtime/input.rs`), which change who is latest, and when a new pane's worker is made.

In the kernel, `Terminal::set_keyboard` keeps the fact and, when mode 1004 is on and the fact changed, adds `CSI I` or `CSI O` to `replies`. After each piece written, a change of the mode from off to on adds one report of the present fact, or nothing when there is none. `pane.rs` sends these with `send_replies`, so they go through `ProgramInput::reply` and never through `pane.send` or `note_input`. `is_reply_to_pass_on` now also passes `CSI ? 1004 ; n $ y`.

In `crates/app/src/client.rs`, add `Writer::declare_keyboard` beside `declare_size`. In `crates/app/src/window.rs`, `render` declares `window.is_window_active()` for the session shown when it differs from what was last declared, and declares again after a session is shown. The palette and find field do not change it. A refusal from an older server is left unread, as a size reply is. Two things differ from a plain declaration in `render`. An observer of the window's activation declares too, because a window another app covers draws no frame and so `render` alone could leave a pane believing it still has the keyboard. And what was declared is forgotten at each pane attached, because the server drops a declaration once the window is attached to no pane of the session, as when the one pane of the current tab closes or is run again.

Tests: kernel tests for the tree and the terminal, `crates/server/tests/window_facts.rs` over a real socket, and window tests of what the app sends.

A person can try: `printf '\e[?1004h'; cat -v`, then switch panes and apps and see `^[[I` and `^[[O`.

### Step 3: A program that asks for the text or ground colour is told the window's
- delivers: R14, R15, R16

Add `ThemeColours { text: Rgb, background: Rgb }` to `crates/sdk/src/screen.rs` and export it. Add `session.declare-theme-colours` with `--text` and `--background`, each exactly `#rrggbb` and refused otherwise, parsed at the boundary into `Rgb`; add it to the same lists and documents as Step 2's method, and intercept and classify it the same way.

`Client` keeps the colours it declared for a session and the order of declaring; declaring is not activity. `Tree::session_theme_colours` answers with those of the declaring viewer that is latest by `latest_client`'s order (activity tick, then most recent declaration). The session remembers the last answer, noted after each declaration, each activity and each departure that leaves a declaring viewer, so that it is already there when the last one leaves and outlives the window. `window_facts.rs` sends it to every pane of the session, new ones included.

In `crates/kernel/src/terminal.rs`, `Terminal::set_theme_colours` sets `set_default_fg_color` and `set_default_bg_color`, so that the engine answers, and keeps the two values. `drain_events` never passes on the engine's OSC bytes. The engine joins the answers to one sequence into a single write (`colorOperation`, `third_party/ghostty/src/terminal/stream_terminal.zig`), so `OSC 10;?;?` gives one reply holding both: split a colour reply at each terminator, and for each part beginning `OSC 10 ;` or `OSC 11 ;` write one answer from the kept numbers, in the engine's `rgb:` form, ending in ST or BEL as the engine's did. Drop every other part. So a colour the program set itself changes nothing. With nothing declared it writes nothing. OSC 4, OSC 12 and `CSI ? 996 n` stay unanswered. Check by test that setting the defaults changes no row sent to a client.

In the app, `render` declares `terminal_theme.fg` and `terminal_theme.bg` when they or the session differ from what was last declared, which covers a change of light or dark and of the chosen theme.

Tests: kernel tests of each reply and of no reply, of `OSC 10;?;?`, and of one sequence that also asks for OSC 12 after the program has set a cursor colour, `terminal_replies.rs` and `window_facts.rs`.

A person can try, in a light and a dark window: `printf '\e]11;?\a'; cat -v` shows the theme's background.

### Step 4: The written check exists and its machine lines run with one command
- delivers: R1, R2, R3, R4

`docs/acceptance/full-screen-programs.md` lists, for vim, htop, tmux and Claude Code, each thing R1 names that the program uses, one line each with an id, marked "machine" or "by hand", and a results section.

`crates/server/tests/full_screen_programs.rs` is one `#[ignore]` test, so `just test` and `just check` never run it. It starts a real server on a socket of its own, with a `LoginShell` whose home is a temporary directory and whose environment holds only `PATH`; tmux gets a socket and `TMUX_TMPDIR` there and no config file. It attaches, declares size, keyboard and colours, and runs vim, htop and tmux in real panes. Machine lines: it starts and draws; it redraws at a new declared size; quitting puts back a marker printed before; and for those that use them, truecolour, mouse, pasted text, focus and colours. vim is the witness for the last two, writing what it was told to a file in the temporary home. htop is sent only its quit key. A missing program or a line that cannot be run is a failed line. It closes its own panes, kills its own tmux server and stops its server, and signals nothing else.

The test builds the record from typed values only (date, commit, version numbers cut to digits and dots, line id, pass, fail or not run), appends it to the results section, then fails if any line failed. It refuses to record on a tree with uncommitted changes, leaving `docs/acceptance/full-screen-programs.md` out of that check, since it cannot change what was tested and each run appends to it. Lines by hand are written "not run". A new recipe `just check-full-screen` runs it with `--ignored`; it is not a dependency of `check`.

A person can try: `just check-full-screen`, then read the new record.

### Step 5: Bruk goes through the short list, and every line passes
- delivers: R5, R6

The acceptance document gets the short list, written so Bruk can follow it in the built app: every Claude Code line, and, for all four, that no redraw is seen half drawn and the lines that need a real window (focus on switching apps, colours in light and dark, mouse). Nobody but Bruk records these; until he does they read "not run", and R6 is not met. A machine line that fails is fixed within this spec's requirements on its own task, with a test, and the check is run again. If a failure needs another terminal name (Q3, concern 5), or a feature no requirement here asks for, it goes back to Bruk as a change of the spec and is not built from this plan.

## Risks

- **Step 1 is the riskiest.** The callback runs inside `vt_write` and calls back into the engine to read and to track a row; the binding only says it must not write or drain. A kernel test with a hold that begins and ends many times in one write, at the scrollback cap, must show no crash, no lost row and a right `top_row`. If tracking there proves unsound, stop and report rather than send an unchecked row identity.
- A `Full` is sent for each new frame held at a tick, where a delta was sent before. It is at most one a tick.
- A pane made in a session with declared colours is told them just after its program is started. A program that asks in that instant gets no answer, as the spec accepts for a new session.
- `window_facts.rs` must be called from every path that changes who has the keyboard or who is latest. A path missed leaves a stale report; the server tests cover each change R11 names.
- htop must be installed for Step 4; a machine without it records a failure.
- C1: the answer is the theme's named background, as R14 says, not the pixels. If Bruk wants only exact answers, OSC 11 is dropped from Step 3.
- C2: nothing is sent unasked, replies are built from numbers (R16), and a focus report is not input (R13). A program that dies with reporting on leaves reports at the prompt.
- C3: Step 4 keeps no screen text and uses no account; Claude Code is by hand.
- C4: the server holds the declared fact and nothing about what is visible. See "What must land first".
- C5: not known until Step 5; see there.
- C6: one second and the report on turning focus on are built as the spec says.
- C7: left as the exception in R7: `pane capture --scrollback`, find and history pages may show a held screen half drawn.

## Proof

- **R1**: a person reads `docs/acceptance/full-screen-programs.md` and finds a line for each thing R1 names, for each program that uses it.
- **R2**: `just check-full-screen` runs every machine line; run with a `PATH` lacking htop, it fails and records those lines as failed.
- **R3**: the test's environment and teardown in `full_screen_programs.rs`, read in review; after a run, no tmux server, pane program or steg server of the run is left, and a person's own `tmux ls` and `steg session list` read as before.
- **R4**: the record appended by a run, pasted on the pull request; a unit test in the test file that a version string holding a path is cut to its number.
- **R5**: the list in the acceptance document; a record from the command has every by-hand line "not run".
- **R6**: a record with every machine line passing, and Bruk's own record of the list with every line passing.
- **R7**: kernel tests that `screen` and `changes_since` give the old frame during a hold, a new caller included, and the whole change after it; `marked_frames.rs`, the same through attach and `pane capture`.
- **R8**: a kernel test and a `marked_frames.rs` test of end and begin in one write, over and over, each seen.
- **R9**: `marked_frames.rs`: a mark never ended shows what was written after about one second and not before; a second `?2026h` does not restart it; resize, reset and program exit each end it with nothing lost.
- **R10**: `terminal_replies.rs`: a real program asking about 2026 and 1004 is told; asking about another mode is answered as before.
- **R11**: `window_facts.rs`: one report for each change by pane focus, split, close, a shell's own exit, tab, session, detach, disconnect and window declaration, from the window and from the CLI; a window test that opening the palette or find declares nothing.
- **R12**: kernel tests of off to on with the fact true, false and absent.
- **R13**: `window_facts.rs`: after a report the latest client, pane sizes and a pane's status are unchanged, and a pane without the mode is sent nothing.
- **R14**: `terminal_replies.rs` and `window_facts.rs`: OSC 10 and 11 give the latest window's colours, unchanged by the program's own OSC 10 and 11; a window test that a change of theme declares again.
- **R15**: `window_facts.rs`: no answer before any declaration; the colours kept after the window disconnects.
- **R16**: kernel test that every reply byte is one of the fixed sequence's own or a digit of the declared numbers, with no CR or LF; a server test that a malformed colour is refused.

Each step also passes `just check`.
