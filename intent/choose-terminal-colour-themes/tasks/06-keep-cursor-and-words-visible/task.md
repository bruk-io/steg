---
kind: task
step: 5
delivers: [R12]
depends: [05-draw-the-chosen-theme]
size: 2
---
# Task: Keep the cursor and steg's own words visible under another theme

## What to build

Plan step 5: spec R12, with concerns C4 and C7. It builds on the drawing of a file theme from task 05.

- In `crates/app/src/window.rs`, under a theme other than steg's own, pass the theme's `fg` as the hollow cursor's outline colour and as `EndWords::colour`, in place of `text_secondary` and `text_muted`.
- The letter under a filled or dissolving cursor is already drawn from `theme.bg`; add a test of each case in `crates/app/src/terminal_element.rs`.
- The find match keeps `fill_quiet`, `session` and `surface_ground`. A custom session colour's fill stays as `give-a-session-any-colour.R8` draws it; C7 is open and nothing here replaces that requirement.
- New scenario `crates/app/scenarios/theme-file-drawn-over.toml`: an unfocused pane, an ended pane and a find match under a dark file theme in a light window.

## Done when

- Tests show the hollow outline and the ended words in the theme's foreground under a file theme, and in today's colours under steg's own.
- Tests show the letter under a filled and a dissolving cursor drawn in the theme's background.
- Find matches are drawn as before.
- The `theme-file-drawn-over` stills are on the pull request.
- `just check` passes.
