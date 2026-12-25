---
kind: plan
---
# Plan: A person can drop a file or screenshot onto a pane and get its path

## Files that change

- crates/app/src/drop_text.rs (new)
- crates/app/src/lib.rs
- crates/app/src/window.rs
- crates/app/src/terminal_element.rs
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/file_drop.rs (new)
- crates/app/examples/capture_scenario/scenario.rs
- crates/app/examples/capture_scenario/sampler.rs
- crates/app/scenarios/drop-a-file.toml (new)

## Order of work

### Step 1: Find out on a real Mac what a drop hands over, and whether a program can read it

Groundwork for step 3, and the spec's "first step of the build". It commits nothing. It waits on nothing.

In a throwaway worktree, add to the window's container in `AppWindow::render` (`crates/app/src/window.rs`, the `div` that has `.on_key_down`) an `on_drop` for `gpui::ExternalPaths` that only prints the paths. Run the app with the server started the way the app starts it, not from a terminal that holds its own file permissions, since what the server may read depends on who started it. Then:

1. Drag a screenshot's thumbnail onto the window before it has been saved. Record the path, or that none arrived.
2. In a pane, run `ls -l` and `shasum` on that path, and ask Claude Code in a pane to read it. Do both again after five minutes.
3. Do the same with a file from `~/Desktop`, `~/Downloads` and `~/Documents`, and record any prompt from macOS.

Post the paths and the results as a comment on this plan's pull request, and discard the worktree. A thumbnail that gives no path, or a file that goes away, is C3. A file a program may not read is C4. Either one stops step 3 and changes the spec first. It does not stop step 2, which serves files from Finder whatever the answer.

### Step 2: A person drops files on a pane, sees which pane takes them, and gets their paths
- delivers: R1, R2, R3, R4, R5, R6, R7, R8, R9, R10, R11

**Waits on C2.** The design draws no drop mark, and R7 lets no drop ship until it does. **It also waits on `pane send --paste`** (`send-a-prompt-or-interrupt-to-a-pane`, its R7 and R10, spec merged, no plan yet), which the intent's API constraint needs. Do not start until both are on `main`, and the design export under `design/` shows the mark.

This is one slice: without the mark no drop may ship, and without the drop there is nothing to try.

**The text** (`crates/app/src/drop_text.rs`, declared in `lib.rs`, pure, `std` only). `drop_text(paths: &[PathBuf]) -> Result<String, Refused>`:

- Refused if any path holds a `char::is_control` character, which is U+0000 to U+001F and U+007F to U+009F (R5).
- A path made only of `A-Z a-z 0-9 / . _ -` is bare. Any other is between single quotes, with `'` written `'\''` and each backslash `'\\'` (R2).
- Joined by one space in the order given, with one space after the last and no line ending (R3, R4).

**Which pane** (`window.rs`). `AppWindow` gets a field for the file drag: the pane under the pointer, if any. One method on `Phase` says whether a pane takes a drop, and both the drawing and the release ask it: the phase is `Attached`; `palette`, `find`, `hold` and `ended_name` are all `None`; the pane is in `drawn_layout` and in `panes`; and its `ended` is `None` (R9).

- `on_drag_move::<ExternalPaths>` on the container sets the field with `mouse::pane_at_point` over `layout::pane_rectangles(&drawn_layout(..))`, the rectangles a press uses, which take in the header. Outside every pane, or if `drop_text` refuses the paths, it is `None` (R5, R7). Repaint only when it changes.
- `on_file_drop_exit` clears it (R7). `on_drop::<ExternalPaths>` takes it.
- The pinned GPUI turns a file drag into mouse moves with the left button down and the release into a mouse-up (`gpui/src/window.rs`, `PlatformInput::FileDrop`). `on_mouse_move` and `on_mouse_up` act only on a press the app took. Write the test with a pointer capture whose release never arrived first; if the drag then reports to a program, have both return early while `cx.has_active_drag()` (R8).

**The release** (`window.rs`). Send only if the marked pane still takes a drop, `drop_text` accepts the paths, and `Path::exists` is true for every one of them (R6, R8). `exists` reads metadata only (R11). Then, inside `minding_composition`:

- `focus_pane` if the pane is not current, `window.focus(&self.focus_handle, cx)` and `window.activate_window()` (R10).
- Reset that pane's `scrollback`, send through `send_pasted_text_for_model` on that pane's own `stream`, and `note_typed(ended::Typed::Text)` (R1). If `send-a-prompt-or-interrupt-to-a-pane` has moved `pasted_bytes` to the sdk by then, call it where it is. Write no second paste function.
- Do not go through `Phase::paste`, which fills an open palette or find field, or holds the text for a pane not yet shown (R9).

**The mark** (`window.rs`'s pane loop and `terminal_element.rs`). Draw exactly what the design settles, with values read by token name. If it needs a new named value, that goes into `crates/ui/src/foundations`, and the task document says so before the build. The spec's proposal, to draw it as the active pane, is not decided here.

**Evidence.** A step in the capture harness that sends `FileDropEvent::Entered` at a point and leaves the drag there (`scenario.rs`, `sampler.rs`), and `crates/app/scenarios/drop-a-file.toml` showing the mark over a pane that is not current, for the pull request's picture.

**Shared with neighbouring specs.** Each rule below has one owner: whichever intent is built second. If one of these is on `main` when this step is cut, the task says so and takes its rule.

- `work-in-sessions-on-another-mac` R25 (a drop on a remote pane inserts nothing and says why) and R21 (drops made while disconnected are discarded). No remote pane exists, so this step builds neither (C5).
- `float-a-pane-above-the-splits` R22: the pane under the pointer is the topmost one drawn, and a wholly covered pane takes nothing.
- `open-more-than-one-window`: the drag's state is each window's own, and a drop counts as typing into the window it lands in.
- `show-a-file-beside-your-work`: whether a viewer pane takes a drop follows where Cmd-V goes to its program.

### Step 3: A screenshot's thumbnail gives a path the program can read
- delivers: R12

**Waits on C3 and C4**, which step 1 answers, and on step 2. If step 1 found that the path arrives, stays and is readable, this is a check on the built app and changes no file: drop a thumbnail onto a shell and onto Claude Code, read the file in each, and read it again after five minutes. If not, nothing here is built until the spec has been changed: whether to copy the file, where to and for how long, or to ask for a permission, is the owner's to decide.

## Risks

- **Step 2 is the riskiest.** A drop's events share the mouse listeners that reporting, selecting and dragging a border use. The existing tests of those stay unchanged.
- A release over something drawn above the container (a header button, a tooltip) may not reach `on_drop` while the pane is marked. The test releases over a header and over one of its buttons.
- A layout changed by another client under a still pointer leaves the mark on the pane it was on until the next drag update. It is still the drawn, marked pane that receives (R8). That macOS sends updates for a still drag was not checked.
- GPUI tests send GPUI's own drop events. They do not show that a drag from Finder arrives: step 3, or the person accepting step 2, does.
- C1: a name carrying keys is refused whole, the safer behaviour R5 requires. A name that is not UTF-8 is altered by GPUI and then fails R6.
- C2: nothing that takes a drop is built until the design has the mark. Over the current pane the spec's proposal would show no change.
- C3 and C4: not checked until step 1. Meanwhile nothing is copied and no permission is asked for.
- C5: a path from this Mac is wrong on another. Nothing here reaches a remote pane, because none exists.

## Proof

Unit tests are in `crates/app/src/drop_text.rs`. Window tests are in `crates/app/src/window/attachment_tests/palette/file_drop.rs`, send `FileDropEvent` through `Shown`, and read the bytes the fake server receives. `just check` runs both.

- R1: window test: one file and one folder, with bracketed paste on and off, on a pane scrolled back; the exact bytes and the view at the live screen.
- R2: unit tests of bare and quoted names, with a space, a quote, `$`, one backslash, two in a row, one at the end, and two files whose first name ends in one. A person runs `printf '%s\n'` with a dropped path in sh, bash, zsh and fish and compares it with the name.
- R3: unit and window test: three files, one paste, the given order, single spaces.
- R4: unit test: one trailing space and no CR or LF, with one file and with several.
- R5: unit test over every control character; window test: no pane marked and nothing sent when one of two names has a newline.
- R6: window test: two paths, one naming nothing; nothing sent.
- R7: window test: the mark over a pane and its header, none over the bar or a gap, gone after the drag exits; the capture from `drop-a-file.toml` beside the design.
- R8: window test: a drag across a pane with mouse reporting on, released on another, sends bytes to the second only; a marked pane closed before release gets and gives nothing; the stale capture case.
- R9: window test for each of an ended pane, the palette, the find field and a hold: no mark, nothing sent, nothing in the field, and nothing sent once the hold ends.
- R10: window test: a drop on the other pane sends `pane.focus` for it. A person drags from Finder with steg behind and sees the window come forward.
- R11: window test: the files' names, contents and modification times in a temporary directory are unchanged, and a file with no read permission still drops. Review of the diff for any open or write.
- R12: a person on a real Mac, as step 3 says, with the output posted on the pull request.
