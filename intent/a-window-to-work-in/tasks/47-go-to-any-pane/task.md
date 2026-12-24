---
kind: task
step: 28
delivers: [R34, R35]
depends: [46-when-a-session-ends]
size: 5
---
# Task: Go to any pane from the palette

## What to build

One thing a person can do: press Cmd-P, or the button at the bar's right end, type part of a name, and be in that pane, whatever tab or session it is in.

Plan Step 28, all of it: read it first, with R34 and R35 in the spec and the design artifact's "Command palette" (`project/Organisms.dc.html`), "Palette row", "Palette input" and "Empty result" (`project/Molecules.dc.html`), "Rules: palette" (`project/Tokens.dc.html`) and `project/App.dc.html`, `{{pal.on}}`. In short:

- `crates/app/src/palette.rs` (new) decides the rows, their order, the match and the selection. `Attachment` holds the palette, and every path in `Phase` that reaches a pane asks it first.
- Choosing sends `pane.focus` and holds typing for that pane, ending by Step 25's paths.
- `steg-ui` gains the parts it is drawn from. The empty window gains its "Cmd-P" line.
- The capture tool gains `expect_palette`.

**The one thing not to get wrong: a key the palette ignores is still consumed.** `on_key_down` must stop its propagation, for a key that means nothing to the palette and for a spent one after it has closed. Otherwise macOS hands the same key to the input method, which gives it back as text through `replace_text_in_range`, and with the palette closed by then it goes to the shell. Only a key an input method needs, for a dead key or a composition, passes on, and its text is the palette's.

It is a 5 because it touches every way input reaches a pane and draws something new. It is not split: a palette that lists and cannot go, or one that lets a key through, is not worth having alone.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- The tests in the plan's Step 28 are there and pass, one for each path of input it lists.
- A test with `on_key_down` and the input handler both in the path, in a test window: a key the palette ignores, a repeat of the Return and of the Escape that closed it, and a held letter, none of which reaches a pane as a key or as text. It fails with the propagation left alone.
- A test that text composed by an input method while the palette is open goes to the palette.
- Stills on the pull request from `palette-go-to.toml` and `palette-go-to-dark.toml`.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try: Cmd-P, part of another session's name, Return, then typing at once.
