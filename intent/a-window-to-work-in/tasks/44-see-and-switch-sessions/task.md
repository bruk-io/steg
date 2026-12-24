---
kind: task
step: 25
delivers: [R29, R30, R31]
depends: [43-type-while-a-tab-switches]
size: 5
---
# Task: See every session and switch between them

## What to build

One thing a person can do: see every session in the bar, each in its own colour when open, and move between them with a click or Cmd-Ctrl-Up and Cmd-Ctrl-Down. Until task 45, sessions come from `steg session new`.

Plan Step 25, all of it: read it first, with R29 to R31 in the spec and the design artifact's "Session chip" (`project/Molecules.dc.html`), "Bar, on top" (`project/Organisms.dc.html`) and the bar in `project/App.dc.html`. In short:

- **Following:** `event.watch` asks for `all`, and a cycle reads `session.list` where it read `session.show` (`crates/app/src/startup.rs`, `window.rs`). Events of other sessions cost no re-read and no repaint, beyond what the plan allows.
- **Switching:** `switch_tab` takes the session too, with task 43's hold. A session switch holds whatever `watching` says. No focus request is sent.
- **Drawing:** `crates/app/src/sessions.rs` (new) decides names, order and which chips fit; `crates/ui/src/molecules/session_chip.rs` (new) draws one; the frame's `Theme` takes the open session's colour.
- **Capture tool:** `"$last_session"` and `expect_shown_session`.

**The one thing not to get wrong:** every way a switch fails takes one path, and panes are marked closed only when the open session itself is gone.

It is a 5 because it changes what the window follows, in the code every other change to the tree goes through, and draws something new. It is not split: chips that do nothing when clicked, or a switch nobody can see, are not worth having alone.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- The unit tests in the plan's Step 25 are there and pass: names, order, widths and the five colours in light and dark; a click and a key followed at once by typing, the click with `watching` false as well; two switches in a row; a cycle in flight for the old session; no focus request sent; another session's events starting nothing.
- A test for each way a switch fails: not in the list; `NoSuchTarget` to `tab.list`; another error until the retries stop. In each the old panes are not marked closed, what was held goes nowhere and the next key reaches the old pane. One more has the open session gone.
- Stills on the pull request from `sessions-at-rest.toml`, `sessions-short-of-room.toml` and `session-switch.toml`, the last with a key straight after the click and no `wait_ms`, then back by key.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try: `steg session new --label work`, then clicking its chip and typing at once.
