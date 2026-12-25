---
kind: task
step: 3
delivers: [R14, R15, R16]
depends: [02-focus-reports]
size: 3
---
# Task: A program that asks for the text or ground colour is told the window's

## What to build

Step 3 of `intent/trust-full-screen-programs/plan.md`: a program that asks with OSC 10 or OSC 11 is told the text or background colour of the latest window's terminal theme. It builds on the declaration plumbing, `runtime/window_facts.rs` and `Error::ClientNotViewingSession` from task `02-focus-reports`.

- `crates/sdk/src/screen.rs`: add `ThemeColours { text: Rgb, background: Rgb }` and export it from `lib.rs`.
- Add `session.declare-theme-colours` with `--text` and `--background`, each exactly `#rrggbb` and refused otherwise, parsed at the boundary into `Rgb`. Add it to the same pinned lists, doc-2 and doc-14 places as `session.declare-keyboard`, and intercept and classify it the same way (`connection.rs`, `dispatch/mod.rs`, `dispatch/lookup.rs`).
- Kernel: `Client` keeps the colours it declared for a session and the order of declaring; declaring is not activity. `Tree::session_theme_colours` answers with those of the declaring viewer that is latest by `latest_client`'s order (activity tick, then most recent declaration). The session remembers the last answer, updated before a declaring viewer leaves, so it outlives the window.
- `window_facts.rs` sends it to every pane of the session, new ones included, and is called after `declare_theme_colours`.
- `crates/kernel/src/terminal.rs`: `Terminal::set_theme_colours` calls `set_default_fg_color` and `set_default_bg_color`, so the engine answers, and keeps the two values. `drain_events` never passes on the engine's OSC bytes. The engine joins answers to one sequence into a single write (`colorOperation`, `third_party/ghostty/src/terminal/stream_terminal.zig`), so split a colour reply at each terminator, and for each part beginning `OSC 10 ;` or `OSC 11 ;` write one answer from the kept numbers, in the engine's `rgb:` form, ending in ST or BEL as the engine's did. Drop every other part. A colour the program set itself changes nothing. With nothing declared write nothing. OSC 4, OSC 12 and `CSI ? 996 n` stay unanswered.
- App: `render` in `crates/app/src/window.rs` declares `terminal_theme.fg` and `terminal_theme.bg` when they or the session differ from what was last declared, with a writer method in `crates/app/src/client.rs`.

The answer is the theme's named background, not the drawn pixels (spec C1).

A person can try, in a light and a dark window: `printf '\e]11;?\a'; cat -v` shows the theme's background.

## Done when

- `terminal_replies.rs` and `window_facts.rs` show OSC 10 and 11 give the latest window's colours, unchanged by the program's own OSC 10 and 11.
- Kernel tests cover `OSC 10;?;?`, and one sequence that also asks for OSC 12 after the program set a cursor colour.
- `window_facts.rs` shows no answer before any declaration, and the colours kept after the window disconnects.
- A kernel test shows every reply byte is one of the fixed sequence's own or a digit of the declared numbers, with no CR or LF.
- A server test shows a malformed colour is refused.
- A test shows setting the default colours changes no row sent to a client.
- A window test shows that a change of theme declares again.
- `just check` passes.
