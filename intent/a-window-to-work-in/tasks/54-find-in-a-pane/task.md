---
kind: task
step: 35
delivers: [R41, R42, R43]
depends: [53-find-on-the-server]
size: 5
---
# Task: Find text in the current pane

## What to build

One thing a person can do: press Cmd-F, find text in the pane they are in, however far back, step between the matches, and leave.

Plan Step 35, all of it: read it first, with R41 to R43 in the spec and the design artifact's "Search in a pane" (`project/States.dc.html`) for the look and the words. In short:

- `crates/app/src/find.rs` (new) decides everything that needs no window. `window.rs` asks about the field wherever it asks about the palette, and before it asks about a hold.
- `Scrollback` gains a jump. `pane_caption.rs` gains the searching state, `icon.rs` the down chevron, `actions.rs` "Pane: Find…".

It is a 5 because the pane under the field can change while a person types, and a missed way in types into a shell. It is not split: a field without its guards is not safe to merge, and one without stepping or the jump finds nothing far back.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- Every test in the step's proof passes. For each kind of input, with the server silent, no pane is sent anything typed for the field, including when a session switch fails.
- Each way to close the field is tested in each state of the count.
- Tests of the starting place pushed out by output, during a search and after one, and of more than 1,000 matches below the view.
- `find.toml` and `find-dark.toml`, with stills of both and a recording of the stepping on the pull request.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try: Cmd-F, some text, Return and Shift-Return, Escape. They are told too that a server already running says "needs a newer server" until it is restarted, which ends what runs in it.
