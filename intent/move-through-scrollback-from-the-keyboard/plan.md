---
kind: plan
---
# Plan: A person can move through a pane's history from the keyboard, prompt by prompt

## Files that change

- third_party/ghostty/src/terminal/Terminal.zig
- third_party/ghostty-prompt-marks.patch (new)
- third_party/README.md
- .cargo/config.toml
- tools/tests/functional/test_engine_patch.py
- crates/kernel/src/terminal.rs
- crates/kernel/src/prompts.rs (new)
- crates/kernel/src/lib.rs
- crates/server/src/zsh/zshenv
- crates/server/tests/zsh.rs
- crates/server/tests/zsh_prompt_marks.rs (new)
- crates/sdk/src/prompts.rs (new)
- crates/sdk/src/lib.rs
- crates/sdk/src/description/methods/pane.rs
- crates/sdk/src/description/methods/tests.rs
- crates/server/src/pane.rs
- crates/server/src/dispatch/pane.rs
- crates/server/src/dispatch/lookup.rs
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/input.rs
- crates/server/tests/pane_prompts.rs (new)
- crates/server/tests/kernel_find_time.rs
- docs/spec/doc-2 - Spec-CLI.md
- crates/app/src/actions.rs
- crates/app/src/scrollback.rs
- crates/app/src/jump.rs (new)
- crates/app/src/lib.rs
- crates/app/src/window.rs
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/scroll_keys.rs (new)
- crates/app/scenarios/palette-actions.toml
- crates/app/scenarios/palette-actions-listed.toml
- crates/app/scenarios/palette-help.toml
- crates/app/scenarios/session-colour.toml
- crates/app/scenarios/session-colour-dark.toml
- crates/app/scenarios/session-end.toml
- crates/app/scenarios/session-wash.toml
- crates/app/scenarios/session-wash-dark.toml
- crates/app/scenarios/scroll-keys.toml (new)
- crates/app/scenarios/jump-by-prompt.toml (new)

## Order of work

**What must land first.** Nothing. No decision record changes.

**What this plan owns for its neighbours.** The prompt mark in `zshenv` (one function writes it)
and the engine's rule that a mark erases and keeps nothing.
`see-what-a-program-is-doing` reads the same mark in `command_mark_from`, and
`let-an-agent-drive-steg-unaided` adds its token to it as one more option. Neither sends a second
prompt mark. If one of them is built first, the builder finds its mark and keeps one.

### Step 1: The engine never erases or keeps rows because of a prompt mark
- delivers: R7, R17

In `third_party/ghostty/src/terminal/Terminal.zig`, two changes. `resize` passes
`.prompt_redraw = .false` to the primary screen instead of `self.flags.shell_redraws_prompt`.
`eraseDisplay`'s `.complete` arm loses the `at_prompt` block that calls `scrollClear`.
`.scroll_complete` (ED 22, which a program asks for by name) stays.

A change in the kernel alone cannot do this. The C API already starts `shell_redraws_prompt` as
`.false` (`c/terminal.zig`), but `OSC 133;A;redraw=1` turns it on, and `fullReset` (RIS) puts back
the Zig default, `.true`. Nothing in the API turns the clear heuristic off.

Record the change as `third_party/ghostty-prompt-marks.patch` with its own part of
`third_party/README.md`, and correct that file's "one patch" and its refreshing steps.
`ghostty-vt-sys`'s build script does not watch the engine's sources, so an existing `target/`, and
CI's cache, would go on linking the old engine. `.cargo/config.toml` already names the wrap-mark
patch by its hash in `GHOSTTY_SOURCE_URL`, which the script watches (added after this plan was
accepted), so that stamp names this patch too and `GHOSTTY_SOURCE_DIR` stays as it is.
`tools/tests/functional/test_engine_patch.py` checks the stamp and each patch.

Tests in `crates/kernel/src/terminal.rs`: after `133;P`, and after `133;A` with no `C` or `D`, a
resize in columns and in rows keeps every row's text; the same with `133;A;redraw=1`, with
`redraw=last`, and after RIS. `ESC[H ESC[2J` with the cursor after a mark leaves the same
`Terminal::text` as the same bytes without the mark.

### Step 2: The four paging keys work
- delivers: R8, R9, R10

A person can try this as soon as it is built, on a laptop with Fn (spec C3). It asks the server
for nothing new.

In `crates/app/src/actions.rs`, add `Action::Scroll(ScrollAction)` with `PageUp`, `PageDown`,
`Top` and `Bottom`, four `TABLE` entries under `COMMAND` on `pageup`, `pagedown`, `home` and
`end` with the spec's titles, and `Entry::shortcut` symbols `⇞`, `⇟`, `↖`, `↘`. GPUI reports
Fn with an arrow as `pageup`, `pagedown`, `home` or `end` with `function` false
(`gpui_macos/src/events.rs`, `parse_keystroke`, at the pinned `d01b134`), so `COMMAND` matches it
and R10 needs no second binding. Update `BINDINGS` and the listed table in that file's tests.

In `window.rs`, `run` calls a new `Phase` method for `Action::Scroll`. It acts on
`current_pane()` only, and does nothing with the palette open, on a question's hold, or while the
model says the alternate screen is up. It closes an open find field, as other shortcuts do. Page
keys call `Scrollback::scroll_by` with `viewport_rows`; Bottom calls `Scrollback::reset`; then
`drive_fetch` and `follow_view`, as `scroll_drag` does. A held page key does nothing while a page
is outstanding, so that rows are not skipped.

Top needs a row at the top of the view. Split `Scrollback::show` so that its fetch logic takes the
wanted first row, keep `show` putting a find match in the middle, and add `put_at_top(row, ..)`.
Top calls it with `oldest_row`.

These keys are not typing: none calls `note_typed` or `send_to_current_pane`. Add the four titles
to the palette and correct every row count they change, for `>` and for what is typed after it,
in `palette-actions.toml`, `palette-actions-listed.toml`, `palette-help.toml`,
`session-colour.toml`, `session-colour-dark.toml`, `session-end.toml`, `session-wash.toml` and
`session-wash-dark.toml`.
`just check` runs no scenario, so run these eight. Add
`scroll-keys.toml`, which presses `cmd-pageup`, `cmd-home` and `cmd-end`, for the pull request's
images.

### Step 3: doc-2 lists `pane prompts`
- delivers: R16

In `docs/spec/doc-2 - Spec-CLI.md`, add `prompts` to the verb table, `pane prompts` to the table of
commands, and its row in section 8: `--epoch` and `--offset` together, to go on from an earlier
answer.

### Step 4: `steg pane prompts <target>` answers where the prompts are
- delivers: R4, R14, R15

A person can try this from a terminal. It follows `pane.find` from end to end.

- `crates/sdk/src/prompts.rs`: `Prompts::Found { rows: Vec<RowId>, next: Option<RowId> }`, `Gone`
  and `AlternateScreen`, with `MAX_PROMPTS` (1000). `next` is exclusive: what starts before it has
  not been read. Export it from `lib.rs`.
- `crates/kernel/src/prompts.rs`: from just before a row, or from the newest, read towards older
  rows. A row is a prompt when `semantic_prompt()` is `Prompt`, not `PromptContinuation`, read
  through `RowRef` as `find.rs` does. One part reads at most `PART_ROWS` (4096) rows.
  `Terminal::prompts` in `terminal.rs` answers the alternate screen and an old epoch first. The
  engine marks rows for every sender, which gives R4.
- `methods/pane.rs` gets `pane.prompts`; `methods/tests.rs` gets the pair and the method count,
  49 to 50 on `main` now. The CLI is generated from the description.
- Server: `PaneCommand::Prompts` and a sender beside `FindSender` in `pane.rs`; the arm, the list
  and the parameter check in `dispatch/pane.rs`; `("pane.prompts", true)` in
  `dispatch/lookup.rs`; `prompts_and_dispatch` in `runtime/input.rs`, which releases the lock
  before it waits; the route in `runtime/mod.rs`.
- Add the time of one part, on a full history with no prompt, to
  `crates/server/tests/kernel_find_time.rs`, at the largest history `main` allows then.

### Step 5: steg's zsh marks where each prompt starts
- delivers: R3

In `crates/server/src/zsh/zshenv`, one function, `_steg_prompt`, puts `%{` `ESC]133;P BEL` `%}` at
the start of `PS1` unless it is there already. Never `133;A`, which starts a new line.

- It must run after every hook of the person's that sets `PS1`. At the first prompt,
  `_steg_precmd` appends it to `precmd_functions`. zsh walks a copy of that array, so the appended
  hook first runs at the second prompt. For the first one, `_steg_precmd` also does
  `zmodload zsh/sched && sched +0 _steg_prompt`, which runs after all `precmd` hooks. Both facts
  were tried on zsh 5.9 with a theme that sets `PS1` in `precmd`, on 2026-12-25. If the module
  does not load, print the mark from `_steg_precmd` instead.
- A hook added later runs after it. When `_steg_prompt` finds it is no longer last, it moves
  itself to the end and schedules itself once more for this prompt.
- With `prompt_percent` off (tested before `emulate`, which would reset it), take the mark out of
  `PS1` and print it to `/dev/tty` instead.
- Keep `$?` as `_steg_precmd`'s first line, and keep it working under `ksharrays` and `nounset`.

`crates/server/tests/zsh_prompt_marks.rs`, on the harness `zsh.rs` uses, compares
`pane capture --scrollback` with steg's part and with it blocked (`blocked`), for: a two-line
prompt, a theme that sets `PS1` in `precmd`, a hook added after the first prompt, `prompt_percent`
off, an empty line, Ctrl-L, `clear`, and `reset-prompt`, then a width change. It also asserts that
the person's files are unchanged. This is R17's check in a stock zsh.

Those comparisons would pass if no mark were ever written, so each case also asks `pane.prompts`
(step 4) and reads the named rows with `pane.page`: they are the first row of every prompt drawn,
the first one included, after the theme's prompt, the later hook, an empty line, Ctrl-L,
`reset-prompt` and the width change. With `prompt_percent` off, a prompt drawn again is not
expected (R1). After Ctrl-L and `clear`, the answer names the redrawn prompt and no old copy of
it (R17).

**`zsh.rs` changes, in the three `..._loads_the_same` tests.** `AT_THE_PROMPT` prints `$PS1`, so
with steg's part its line starts with the mark, and both the equality with `blocked` and
`starts_with("mine>  echo hello kept ")` would fail. `loads_the_same` asserts that the `shown`
line from steg's part starts with the exact bytes `_steg_prompt` adds (`%{`, `ESC]133;P BEL`,
`%}`), removes that one occurrence, asserts there is no other, and then makes its two assertions
as they are now. So the mark is there once and is the only difference. `ran` is compared as it
is. The status tests keep passing unchanged.

This still meets `a-window-to-work-in.R25`, on one reading: the person's configuration loads the
same (same files, order, `ZDOTDIR` and history file, nothing written), and "the prompt" its check
compares is the prompt the person sees, which the zero-width mark does not change. The value of
`$PS1` is no longer byte for byte the person's, and a script of theirs that reads it sees the
mark.

### Step 6: Cmd-Up and Cmd-Down jump between prompts
- delivers: R1, R2, R5, R6, R11, R12, R13

In `actions.rs`, add `ScrollAction::PreviousPrompt` and `NextPrompt` on `up` and `down` under
`COMMAND`, titled "Pane: Previous prompt" and "Pane: Next prompt". This completes the six in the
palette, so correct the row counts in the eight scenarios step 2 names again.

`crates/app/src/jump.rs` decides the jump without a window. A jump remembers its direction, the
view's top row when it was asked, how many presses it stands for, the pane, the call's tag and a
count of the view's moves, which `Scrollback` raises on every `reset`, `scroll_by`, `show` and
`put_at_top`. `window.rs` keeps one per pane, sends `pane.prompts` with `params_for_pane` and
`send_call`, and hands the answer back.

- Previous asks with `before` set to the view's top row, so from the live screen it skips the
  prompts in sight. It takes the newest one, or the nth for n presses, asking for `next` while it
  has too few. With none at all, nothing moves.
- Next reads from the newest back to the view's top row and takes the last one below it, or the
  nth from that end. One on the live screen returns the view to live (`put_at_top` does that). From
  the live screen it asks nothing.
- The answer is dropped if the view has moved since (typing, paste, wheel, another of the six),
  the epoch has changed, it is `Gone` or `AlternateScreen`, or the server refuses the method (an
  older server).
- A fresh press while one is outstanding adds to its count. A held repeat does nothing then.

`jump-by-prompt.toml` prints its own `133;P` marks with `printf`, and jumps both ways.

## Risks

- **Step 1 is the riskiest.** It changes the vendored Zig engine, which steg has not changed
  before. A stale build would look fixed and not be: run step 1's tests in a `target/` built
  before the change. A newer engine must have the patch carried over.
- **Step 5 changes what `a-window-to-work-in.R25`'s check compares.** `$PS1` holds steg's mark,
  so `loads_the_same` removes it before comparing (step 5). Merging this plan accepts that as
  meeting R25. If the owner does not accept it, R25's wording goes to the owner before step 5 is
  built.
- **Step 5 runs inside the person's shell.** A `.zshrc` that assigns `precmd_functions` outright
  drops steg's hooks, as it does today. A plugin that rewrites the first row of the prompt later
  (`reset-prompt` from a `zle -F` handler) could clear the row's mark; step 5's test covers
  `reset-prompt`. A person who exports `PS1` would hand the mark to a child shell. `zsh/sched` is
  loaded into their shell.
- **A blank row with a mark is kept by reflow** where an unmarked one is trimmed
  (`PageList.zig`). Step 5's width change is there to show whether R3 sees it.
- **`bind-your-own-keys`** (plan in pull request 467, not merged) puts every action in
  `crates/sdk/src/action.rs`. If that file is on `main` when steps 2 and 6 are built, they add the
  six there. That plan also says `home`, `end`, `pageup` and `pagedown` show as words; R13 is
  accepted and asks for macOS's symbols, so the symbols of step 2 stay.
- **`keep-more-scrollback`** raises the history to as much as 50,000 lines. A jump reads it in
  parts, so it takes more calls, never a longer one.
- Spec **C1**: planned as R7 requires. An old copy of part of a prompt can stay on screen after a
  width change. **C2**: no command moves a window. **C3**: step 2 is where the keys are tried.
  **C4**: nothing is drawn for a scrolled view.

## Proof

- R1: `zsh_prompt_marks.rs`: in a stock zsh, `pane.prompts` names, and `pane.page` shows, the
  first row of every prompt, with a theme that sets `PS1`, after an empty line and after Ctrl-L,
  the first prompt included. `scroll_keys.rs`: `cmd-up` puts the answered row at the view's top,
  and twice goes two back.
- R2: unit tests in `jump.rs` and `scroll_keys.rs`: `cmd-down` to the next one below, and to live.
- R3: the comparisons in `zsh_prompt_marks.rs`, `zsh.rs`'s status tests unchanged, and its
  `loads_the_same` as step 5 changes it.
- R4: `pane_prompts.rs`: marks printed by `printf`, in a `sh` pane; continuation and `k=c` rows
  are not answered.
- R5: `scroll_keys.rs`: no marks, none further, a pruned row and the alternate screen leave the
  view where it was and send the program nothing.
- R6: `pane_prompts.rs`: after a width change, `pane.prompts` names the same prompts' first rows.
- R7: step 1's kernel resize tests.
- R8: `scroll_keys.rs`: page up by `viewport_rows`, stopping at the oldest; page down to live.
- R9: `scroll_keys.rs`: `cmd-home` shows the oldest row on top; `cmd-end` follows new output.
- R10: a person presses Cmd with Fn and each arrow on a laptop. A test keystroke cannot show
  what macOS sends.
- R11: `scroll_keys.rs`: a split (only the focused pane moves), an ended pane, the palette open,
  no bytes sent, and held repeats.
- R12: `scroll_keys.rs`: typing and paste return to live, the wheel goes on, a selection still
  copies the same text; `actions.rs`'s `no_binding_acts_without_cmd` with the six added.
- R13: `actions.rs`'s table test; `scroll_keys.rs`: Return on each row does what the key does.
- R14: `pane_prompts.rs`: order, `next`, `Gone`, `AlternateScreen` against none, and the CLI
  command's output.
- R15: the timing in `kernel_find_time.rs`, and in `scroll_keys.rs` a key typed while a jump's
  answer is awaited reaches the program.
- R16: the diff of `doc-2`, in a commit before the one that adds the method.
- R17: step 1's clear test, and Ctrl-L and `clear` in `zsh_prompt_marks.rs`, where
  `pane.prompts` then names the redrawn prompt and no old copy. `scroll_keys.rs` shows that a
  jump goes to the row it names.
