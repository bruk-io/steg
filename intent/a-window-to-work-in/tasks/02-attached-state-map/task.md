---
kind: task
step: 2
delivers: []
size: 5
---
# Task: AttachedState becomes a keyed collection, still one pane

## What to build

**Before writing any code, run `asdlc task list drawing-defects-seen-on-first-use` and confirm `03-app-fixed-padding-through-one-shared-function` shows `done`.** This dependency cannot be recorded in this task's own frontmatter - `asdlc document check` refuses a `depends` entry naming another intent's task ("not another task of this intent"), confirmed directly by trying it - so it is recorded here instead, as the first thing this task's own builder checks. If it is not yet `done`, stop and report that on this task's own pull request rather than building ahead of it: that task changes the same `window.rs` functions this one restructures (`apply_startup_result`'s `declared_size`, `on_resize`'s `computed`) and the canvas paint closure in `terminal_element.rs` later tasks in this batch touch.

**Sized 5, not 3 - by risk, not by line count.** This task changes the one slot every path through the window reads today: keys (`on_key_down`), mouse (`on_mouse_down`/`up`/`move`), the wheel (`on_scroll`), the scroll view, the IME anchor (`AppWindow.ime: ImeState`, `window.rs:107`, reading `AttachedState.last_bounds` through whichever state the collection holds), window resize (`on_resize`), painting (`Render::render`), startup (`apply_startup_result`), and the headless capture example's own driver. Missing one of these when rewriting the pattern match is exactly the kind of mistake a line count would not reveal, and the proof below has to show every one of them is unaffected, not just that the crate compiles.

In `crates/app/src/window.rs`: `Phase::Attached(Box<AttachedState>)` becomes `Phase::Attached(HashMap<steg_sdk::PaneId, AttachedState>)` (a `Vec` of `(PaneId, AttachedState)` pairs is also acceptable at this size and avoids picking a hashing dependency this task does not need to decide). Every site named above that today pattern-matches `Phase::Attached(state)` to reach the one state is rewritten to fetch the one entry the collection holds today (there is still exactly one `PaneId` key, the one `startup.rs` already resolves). `apply_startup_result` inserts that one entry instead of boxing it.

No change to `startup.rs`'s own attach sequence (still resolves and attaches exactly one pane) and no change to what is drawn. This task's whole point is that nothing observable changes.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The `drawing-defects-seen-on-first-use` task-list check above was made before any window-touching code was written, and the outcome is reported on this task's own pull request.
- Every existing app-crate test that exercises `Phase::Attached` (the paste-keystroke and key-bytes tests in `window.rs`) passes unchanged, with no test edited to accommodate this change.
- **Every one of the eight existing capture scenarios - `cursor-dissolve.toml`, `echoed-keys.toml`, `focus-change-dissolve.toml`, `mouse-alt-screen-arrow-keys.toml`, `mouse-alt-screen-arrow-keys-decckm.toml`, `mouse-release-outside-grid.toml`, `mouse-report.toml`, `scrollback.toml`** - is re-captured and diffed byte-identical against its own still on `main` before this change, and every one of those eight comparisons is posted on the pull request, not a sample of them. This is the proof that keys, mouse, the wheel, scrolling and painting are all unaffected, not only the one scenario a smaller claim might have checked.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`), posted on the pull request.
