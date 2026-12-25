---
kind: task
step: 2
delivers: [R10, R11, R12, R13]
size: 5
---
# Task: A program that asks is told when its pane gains and loses the keyboard

## What to build

Step 2 of `intent/trust-full-screen-programs/plan.md`: a pane with focus reporting (mode 1004) on is sent `CSI I` when it gains the keyboard and `CSI O` when it loses it. A pane has the keyboard when it is the current pane of the current tab of a session shown by a window that macOS has given the keyboard. It is a 5 because it crosses sdk, kernel, server and app, and every path that changes who has the keyboard must be caught. It is not split: the new method is refused from a one-off CLI call, so nothing can be tried until the app declares.

SDK and server:

- `crates/sdk/src/description/methods/session.rs`: add `session.declare-keyboard`, a session target and a `keyboard` switch (`ValueKind::Boolean`), shaped as `tab.declare-size` in `tab.rs`. Add it to the pinned lists in `methods/tests.rs`.
- It needs a client id, so answer it in `crates/server/src/connection.rs` as `tab.declare-size` is: add it to `INTERCEPTED_BEFORE_DISPATCH` and the refusing arm in `crates/server/src/dispatch/mod.rs`, and classify it `false` in `DEFAULTABLE_METHODS` (`dispatch/lookup.rs`).
- Add it to `docs/spec/doc-2 - Spec-CLI.md` (the verbs one noun owns in section 3, section 8's table, and the paragraph on commands that need an attached client) and `docs/spec/doc-14 - Spec-wire-protocol.md` (beside `tab.declare-size`).
- New `crates/server/src/runtime/window_facts.rs`: one function works out each pane's answer from the tree and sends a pane worker a command only when its answer changed. Call it at the end of each branch of `Runtime::handle` (`runtime/mod.rs`), in `detach_pane` (`attach.rs`), after `note_input_locked` (`input.rs`), in `disconnect_client` (`lifecycle.rs`), at the end of `apply_event_locked` (`events.rs`), after `declare_keyboard`, after the two size declarations (`runtime/input.rs`), and when a new pane's worker is made.

Kernel:

- `Client` keeps what it declared for each session; `Tree` gains `declare_keyboard` and `pane_has_keyboard(pane)`. `declare_keyboard` refuses a client that views no pane of the session with a new `Error::ClientNotViewingSession`, mapped in `dispatch/kernel_error.rs` as `ClientNotViewingTab` is. It records no activity, so no client becomes latest and no pane status is cleared. A declaration goes when its client disconnects or stops viewing the session.
- `pane_has_keyboard` is none until some window has declared for the pane's session (the session remembers this); after that it is true when the pane is the current pane of the current tab and a viewer has declared true.
- `Terminal::set_keyboard` keeps the fact and, when mode 1004 is on and the fact changed, adds `CSI I` or `CSI O` to `replies`. After each piece written, a change of the mode from off to on adds one report of the present fact, or nothing when there is none.
- `pane.rs` sends these with `send_replies`, so they go through `ProgramInput::reply`, never `pane.send` or `note_input`.
- `is_reply_to_pass_on` also passes `CSI ? 1004 ; n $ y`.

App:

- `crates/app/src/client.rs`: add `Writer::declare_keyboard` beside `declare_size`.
- `crates/app/src/window.rs`: `render` declares `window.is_window_active()` for the session shown when it differs from what was last declared, and declares again after a session is shown. The palette and find field do not change it. A refusal from an older server is left unread, as a size reply is.

Tests: kernel tests for the tree and the terminal, a new `crates/server/tests/window_facts.rs` over a real socket, `terminal_replies.rs`, and window tests of what the app sends. Do not launch the app in a window.

A person can try: `printf '\e[?1004h'; cat -v`, then switch panes and apps and see `^[[I` and `^[[O`.

## Done when

- `window_facts.rs` shows one report for each change by pane focus, split, close, a shell's own exit, tab, session, detach, disconnect and window declaration, from the window and from the CLI.
- Kernel tests of the mode going from off to on with the fact true, false and absent give one report, one report and none.
- `window_facts.rs` shows that after a report the latest client, pane sizes and a pane's status are unchanged, and that a pane without the mode is sent nothing.
- A window test shows that opening the palette or the find field declares nothing.
- A real program asking about mode 1004 is told.
- `session.declare-keyboard` is in the pinned method lists, doc-2 and doc-14, and is refused from a client that does not view the session.
- `just check` passes.
