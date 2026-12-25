---
kind: plan
---
# Plan: A person or agent can give a session any colour or a gradient

## Files that change

- crates/sdk/src/colour.rs
- crates/sdk/src/lib.rs
- crates/sdk/src/record.rs
- crates/sdk/src/tree_event.rs
- crates/sdk/src/description/methods/session.rs
- crates/sdk/src/description/methods/event.rs
- crates/sdk/src/description/methods/tests.rs
- crates/kernel/src/session.rs
- crates/kernel/src/tree.rs
- crates/server/src/dispatch/session.rs
- crates/server/src/dispatch/outcome.rs
- crates/server/src/runtime/events.rs
- crates/server/tests/dispatch/session.rs
- crates/server/tests/events.rs
- crates/steg/tests/cli_exit_statuses.rs
- crates/steg/tests/cli_output_formats.rs
- docs/spec/doc-2 - Spec-CLI.md
- docs/spec/doc-14 - Spec-wire-protocol.md
- crates/ui/src/foundations/mod.rs
- crates/ui/src/foundations/wash.rs
- crates/ui/src/foundations/session.rs (new)
- crates/ui/src/organisms/bar.rs
- crates/ui/src/molecules/palette_row.rs
- crates/app/src/sessions.rs
- crates/app/src/window.rs
- crates/app/src/terminal_element.rs
- crates/app/src/palette.rs
- crates/app/src/startup.rs
- crates/app/src/window/attachment_tests/palette/colour.rs
- crates/app/src/window/attachment_tests/palette/contrast.rs
- crates/app/scenarios/session-custom-colour.toml (new)
- crates/app/scenarios/session-custom-colour-dark.toml (new)
- crates/app/scenarios/session-gradient.toml (new)
- crates/app/scenarios/session-gradient-dark.toml (new)

## Order of work

Four steps, each a change a person can try. No decision record changes. Step 1 needs nothing to land first. Steps 2 and 3 wait on C1 and step 4 on C2, both edits to the design artifact (decision-10).

### Step 1: The CLI and API set, keep and report a custom colour
- delivers: R1, R2, R3, R4, R5, R12

After this a person can run `steg session set --colour "#a98cff"` or `--colour "violet,#102030,green"` and read it back with `session show`, `session list` and `event watch`. The window still draws the word in `colour`, as an older window does (R12).

- `crates/sdk/src/colour.rs`: add `CustomColour`, a list of one to six parts (each a `Colour` or three bytes), with `FromStr` and `Display` for the forms of R1 and serde through that string, hex digits printed in lower case. A single word is not a `CustomColour`. A single hex colour is. Export it from `lib.rs`. Add one function that reads a `--colour` value into "a word" or "a custom colour", used by the server.
- `record.rs`, `tree_event.rs`: `custom_colour: Option<CustomColour>` with `#[serde(default)]` on `SessionRecord` and `SessionChanged`, always serialised (null when unset).
- `description/methods/session.rs`: the `--colour` parameter becomes `ValueKind::Text`. Its help names the three forms and says to quote a `#` value, since a shell may read it as a comment. `session_fields()` gains `custom_colour`. `event.rs` gains the field and says "label or colour" of both colour fields. In `tests.rs`, `a_sessions_colour_is_set_with_the_words_of_the_five` becomes a test that the parameter is text and its help names the five.
- `crates/kernel/src/session.rs`: hold `custom_colour`. `set_colour` empties it; a new `set_custom_colour` leaves `colour`. `tree.rs`: `new_session` passes `next_colour` only the words of sessions with no custom colour. `kernel/src/colour.rs` does not change.
- `crates/server/src/dispatch/session.rs`: in `set`, parse the colour before the label is set, so either refusal changes nothing. A refusal is `bad_request` naming a word, a hex colour and a gradient of two to six. `session_record` fills the field.
- `runtime/events.rs`: add the field to `Shown` and to the event.
- Compile fixes for the new field: `dispatch/outcome.rs` and `tests/events.rs` in the server, and the records built in the tests of `crates/app/src/{sessions,window,palette,startup}.rs`.
- `crates/steg/tests`: add the field to `field_names` and `SESSION_FIELD_NAMES`, and extend `session_set_colour_takes_one_of_the_five_words`.
- `docs/spec/doc-2` (the `session set` row) and `doc-14` (the session row and `session.changed`).
- Layout restore: `crates/server/src/saved.rs` does not exist today and belongs to `restore-layout-after-restart`. If it exists when this step is built, this step also saves and restores `custom_colour` there, with a test. If not, that intent's plan saves it, as this spec's Design says.

### Step 2: The window draws a hex colour, readably, in light and dark
- delivers: R4, R6, R7, R9, R11, R13

Waits on C1: the design's Colour rules are amended to give the wash and tint limit (R9) before the app changes. After this a hex colour shows everywhere the session's colour shows. A gradient still shows the word until step 4. Until step 3, a near-black colour in dark leaves the block cursor and the current find match hard to see; the pull request says so.

- `crates/ui/src/foundations/session.rs` (new), pure functions with their tests: WCAG contrast; darken a colour, keeping its hue, only until it has 3:1 on light `surface.ground` (R7); the form of a wash or tint colour, darker in dark and lighter in light, at which every text colour is no worse than the lowest of the five on the same surface (R9). The text colours are `text`, `text_secondary`, `text_muted` and the foreground and sixteen of `steg_dark` or `steg_light`. The surfaces are the washed corner, that corner under `fill_pane` and `fill_raised`, and the tint over the ground and over the palette's surface. The contrast helpers now in the tests of `wash.rs` move here.
- `foundations/mod.rs`: a `Theme` constructor taking appearance and the hex colour. It applies R7 to `session()` (so ring, outline, caret, split handle, find match and cursor follow), and R9 to the wash and tint. The wash is mixed from the colour as given, never R7's darkened one. It works these out once, not on each call. Add `Theme::session_tint()` for the tint. `Theme::new` keeps its meaning for the five. `generated.rs` is not edited, and no public function outside `Theme` returns a colour (`just check-foundations-public-surface`).
- `organisms/bar.rs`, `molecules/palette_row.rs`: fill with `session_tint()` at `tint()`'s opacity.
- `crates/app/src/sessions.rs`: `theme()` takes the word and the custom colour. `window.rs` passes both from the record.
- `palette.rs`: the colour step's `current` becomes optional, `None` for a custom colour, so no row says "current". `ask_colour` and `session_changed` take it from `window.rs`. Choosing a word sends it as today, and the kernel clears the custom colour.
- Scenarios `session-custom-colour.toml` and `-dark`: two panes with a block cursor on a character, `session.set` to a pale yellow, white and `#000000`, then a find for that character, and last the palette. The dark one sets `increase_contrast`, for the outline.
- `put-the-bar-on-the-side` draws the same tint on its open row: whichever is built second uses `session_tint()`.

### Step 3: The block cursor and the current find match stay visible in dark
- delivers: R8

Waits on C1: the design gives the dark floor before the app changes. It follows step 2.

- `crates/ui/src/foundations/session.rs`: lighten a colour until it gives 3:1 to a given text colour, with its tests.
- `foundations/mod.rs`: `Theme::session_under(text)`, which returns `session()` unchanged in light and for words.
- `crates/app/src/window.rs`: give `Highlights::current_fill` from `session_under(surface_ground())`, and give `terminal_element` the cursor's fill from `session_under` of the terminal theme's `bg`.
- `terminal_element.rs`: `paint_cursor`'s filled block, and `paint_cursor_fade`'s whole and shade pieces, use that fill. The underline and bar cursors keep `theme.cursor`, and the hollow one keeps `text_secondary`.
- Run step 2's two scenarios again and put the stills of the cursor and the find match on the pull request.

### Step 4: A gradient is drawn across the large fills
- delivers: R10, R13

Waits on C2: the gradient is drawn in the design artifact before this step's task is cut. It follows step 3, and matches R10 unless the drawing changes the spec first.

- `foundations/mod.rs`: the constructor takes one to six colours. `session()` is the first. R7 applies to each, R9 to each stop of the wash and tint. Words in a gradient give their own forms: dark in the wash, the appearance's elsewhere.
- `wash.rs`: `gpui::linear_gradient` takes two stops, so `ground` returns layers over the same box, evenly spaced from the corner and ending at `surface.ground` at 75%. The first layer runs from the first colour to the second. Each later one runs from the next colour at no alpha to the same colour whole, which gives an exact blend over the layer beneath. `window.rs` paints the layers under the window's content.
- The tint is see-through, so layers would add up. `session.rs` gives it as adjoining pieces, left to right, each a two-stop gradient, with the end pieces rounded as the track or row is. `bar.rs` and `palette_row.rs` draw them behind their contents.
- `sessions.rs`: build the theme from every part of the `CustomColour`.
- Scenarios `session-gradient.toml` and `-dark`: a gradient of three, two panes, then the palette with a row selected.

## Risks

- Step 2 is the riskiest. R9's limit is computed against many text colours, and may darken a saturated colour's wash more than a person expects. The captures show it, and the stored value is unchanged (C1).
- Step 4's layered wash and pieced tint may show seams or banding in GPUI, or look muddy (C2). The capture is the check; a seam is fixed before the pull request is ready.
- A near-black colour in dark leaves the ring, outline and tint hard to see. That is accepted as written (C3).
- Between step 1 and the later steps, and in an older app, the window shows the word rather than the colour set (C4). A later session may take the same word.
- This reaches R81 for the CLI and API only, and is M2 work ahead of the rest of M1 (C5). The merge of this plan's tasks decides when.
- `choose-terminal-colour-themes` R11 has replaced this spec's R13. It keeps the custom-colour wash and adds a filled terminal area under other themes. The wash is owned here and built in steps 2 and 4. The filled area is that intent's. Both change `window.rs` and `terminal_element.rs`, so whichever is second rebases on the first. R9 is checked against steg's two terminal themes only, not theme files.

## Proof

Every step passes `just check`. Steps 2 to 4 put their stills on the pull request.

- R1: `crates/server/tests/dispatch/session.rs`: each word, hex in both cases, gradients of two and six, and `red`, `#abc`, `#a98cff80`, `violet, pink` and seven parts refused. `crates/steg/tests/cli_exit_statuses.rs`: exit status 2 and the three forms in the message.
- R2: `dispatch/session.rs`: a good label with a bad colour, and a bad label with a good hex colour, change neither. `tests/events.rs`: no event is sent.
- R3: `cli_output_formats.rs` and `cli_exit_statuses.rs`: a word, hex, gradient and a word over a gradient, with `--json` and as a table. Once `saved.rs` exists, a restart test there.
- R4: `tests/events.rs`: two clients get one `session.changed` with both fields, and none when nothing changed. Step 2: a window test in `attachment_tests/palette/colour.rs` that the event and re-read redraw the open session in the new colour.
- R5: a test in `crates/kernel/src/tree.rs`: the only violet session is given a hex colour and the next new one is violet.
- R6: `a_session_is_drawn_in_its_own_colour_in_light_and_in_dark` (`sessions.rs`), the wash-corner tests (`wash.rs`) and `contrast.rs` pass with their expected values unchanged; only the call to `theme()` changes. The five-colour scenarios `session-colour`, `session-colour-dark` and `increase-contrast` draw as before.
- R7: tests in `foundations/session.rs`: white, black, pale yellow and mid blue in both appearances; a light window washed with `#a98cff` has the same corner as one washed with `violet`.
- R8: tests there with `#000000` and `#101010` of at least 3:1 at the cursor and the find match; stills of each from `session-custom-colour-dark`.
- R9: a test there over every text colour and surface named in step 2, with white, black, `#ffff00` and `#0000ff` in both appearances; step 4 adds the gradient of white and black.
- R10: tests of the layers' and pieces' stops and that `session()` is the first colour; stills from `session-gradient` and `-dark`.
- R11: a palette test in `palette.rs` with a session holding a gradient: five rows, none current, and choosing a word sends it.
- R12: tests in `record.rs` and `tree_event.rs`: a record and event with `custom_colour` decode into a copy of today's shapes, and today's JSON decodes into the new ones. The protocol version is unchanged.
- R13: a test in `wash.rs` of the values for each word and its contrast (7:1 terminal text, 4.3:1 secondary), with R9's test for custom colours; `session-wash` and `session-wash-dark` stills, two panes, unchanged.
