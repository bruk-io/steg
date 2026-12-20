---
kind: task
step: 1
delivers: [R1, R2, R3]
---
# Task: app - the unfocused cursor's hollow outline uses the design's secondary text colour

## What to build

Pull request 156 (task 01 of this intent) built R2's shape - an unfocused pane's
`CursorShape::Block` cursor paints as `gpui::outline(...)` rather than the solid fill, with
the grid showing through - and is on `main`. A review of that merged work against the app's
design (decision-10, `docs/decisions/`) found the outline's colour wrong, not its shape or
corner style. This task fixes only the colour. It delivers a correction to R2
(`intent/drawing-defects-seen-on-first-use/spec.md`); R2's own text names no colour -
"an outline with whatever the ordinary grid painting already drew showing through, never the
solid fill it draws today" - so R2 stays true, word for word, after this fix; this is not a
spec change. R1 and R3 are untouched.

The design artifact (https://claude.ai/artifact/Ex9HHnDNY8C8fxV6BR4WVZ), `project/
Atoms.dc.html`, card 07 "Cursor". Under "Rules", its first bullet: "Filled in the session
colour when active; a hollow outline otherwise, as terminals have always done." Under
"Stories", the two drawn examples are "in the active pane" (a filled block in the session
colour) and "in any other pane" - drawn as `width: 8px; height: 16px; background:
transparent; border: 1px solid {{c.ink2}}`. `{{c.ink2}}` is this artifact's own mock colour
variable; the design's exported token data, confirmed directly in this repository at
`crates/ui/design/foundations.json`, names the same value `"text.secondary"` - dark
`#b0aeb9`, light `#4f4d57`, "Inactive tabs and captions" - exactly the hex pair `c.ink2`
resolves to in the mock's own dark/light colour tables. `crates/ui/src/foundations/
generated.rs` already exposes this as `Theme::text_secondary(&self) -> Hsla` ("Design name:
`text.secondary`. Inactive tabs and captions"). Today's merged code instead paints the
unfocused outline in `theme.cursor` - the session colour, the same `colour` every other
cursor shape paints with (`crates/app/src/terminal_element.rs`, `paint_cursor`, `let colour =
theme.cursor;`, and the `CursorPaint::Hollow` match arm's `window.paint_quad(gpui::
outline(Bounds::new(origin, size), colour, gpui::BorderStyle::default()))`). The outline's
thickness (the default `gpui::BorderStyle`'s 1px) and square corners already match the design
(`Bounds::new` with no corner radius) - only the colour is wrong.

1. In `crates/app/src/terminal_element.rs`, beside `cursor_paint_plan`, add a small pure
   function with no `gpui::Window` in its signature, matching `CursorPaint` exhaustively
   with no wildcard arm (`.claude/rules/rust.md`, `wildcard_enum_match_arm`), in the same
   style as `paint_cursor`'s own `match plan`:
   ```rust
   #[must_use]
   fn cursor_paint_colour(plan: CursorPaint, session_colour: Hsla, hollow_colour: Hsla) -> Hsla {
       match plan {
           CursorPaint::Hidden | CursorPaint::Dissolve => unreachable!(
               "Hidden is handled by the !cursor.visible return above, and Dissolve by the \
                should_run branch above - cursor_paint_plan never returns either of them \
                past that point"
           ),
           CursorPaint::Hollow => hollow_colour,
           CursorPaint::Steady | CursorPaint::Underline | CursorPaint::Bar => session_colour,
       }
   }
   ```
   This is the one place that decides which colour a given `plan` paints with; it changes no
   decision about *which* `CursorPaint` variant is chosen (`cursor_paint_plan` itself is
   untouched), only what colour `Hollow` paints with once chosen.

2. `paint_cursor` gains one new parameter, `unfocused_outline_colour: Hsla`, added after
   `theme` in its signature. Its existing `let colour = theme.cursor;` line is unchanged and
   still feeds `Steady`, `Underline` and `Bar`. In the `CursorPaint::Hollow` match arm, replace
   the bare `colour` passed to `gpui::outline(...)` with `cursor_paint_colour(plan, colour,
   unfocused_outline_colour)` - computed inline in that one arm, since it is the only arm
   whose colour changes.

3. `terminal` (`crates/app/src/terminal_element.rs`, the public function building the canvas
   element) gains the same new parameter, `unfocused_outline_colour: Hsla`, added after
   `theme` in its own signature, moved into the closure alongside `theme`, and passed straight
   through at its one call to `paint_cursor`.

4. `crates/app/src/window.rs`'s `Render::render` already builds the general `Theme` as
   `theme` before building `terminal_theme` from it (`let theme = Theme::with_default_
   session(self.appearance);`, then `let terminal_theme = match theme.appearance() { ... }`).
   Call `theme.text_secondary()` once, right beside `terminal_theme`, and pass it as the new
   argument at both of `terminal_element::terminal(...)`'s two call sites (the `state.ended`
   branch and the branch beside it) - the same `theme` that already supplies `terminal_
   theme`'s own session colour, so the session colour and the unfocused outline colour both
   come from the one `Theme` built for this frame, in whichever appearance `self.appearance`
   holds; neither is a second, independently-read source that light mode, dark mode or a
   session colour change could leave disagreeing with the other.

5. **Why the program-requested hollow cursor (DECSCUSR) is not given its own colour.**
   `cursor_paint_plan`'s `Hollow` variant is already returned for two different reasons - an
   unfocused pane (R2) and an explicit `CursorShape::BlockHollow` request from the pane's own
   program - and the merged spec already records, as area of concern C2, that the two
   deliberately paint identical pixels: `cursor_paint_colour` reads only `plan`, never why it
   is `Hollow`, so this fix's new colour reaches both causes alike, the same way the shape
   already did before this task. The design artifact's Cursor card gives only two cursor
   states under "Stories" - filled, in the active pane; hollow, in any other pane - and no
   separate story or rule for a focused pane whose program has asked for a hollow cursor; it
   is silent on that case. This task does not add a new area of concern for that silence - it
   is C2 continued, now covering colour as well as shape - but states it here, on the pull
   request, so a reviewer does not read the shared colour as an oversight rather than the same
   choice C2 already made for the shape.

6. Add a unit test beside `cursor_paint_plan`'s own `cursor_paint_plan_matches_the_engineers_
   own_table` (`crates/app/src/terminal_element.rs`'s `#[cfg(test)] mod tests`), pure, with no
   window: `cursor_paint_colour_only_hollow_uses_the_hollow_colour` - two distinct sentinel
   `Hsla` values (built the same way this module's own `blend` tests already build sentinel
   colours, e.g. `gpui::rgb(0x00_ff_00).into()` and `gpui::rgb(0xff_00_ff).into()`), asserting
   `cursor_paint_colour(CursorPaint::Hollow, session, hollow) == hollow` and asserting
   `cursor_paint_colour(plan, session, hollow) == session` for `plan` in `[Steady, Underline,
   Bar]`. This proves only that the match arm picks the colour its caller gave it for
   `Hollow` and ignores it otherwise - it is not a test that `text.secondary` itself is
   `#b0aeb9`/`#4f4d57`; that round trip already belongs to `Theme::text_secondary()`'s own
   generated, tested path (`crates/ui/src/foundations/generated.rs`, produced and tested by
   `tools/src/steg_tools/foundations_generate.py` from `crates/ui/design/foundations.json`)
   and is not re-tested here - this task reads that existing, already-correct function once
   per frame, in `window.rs`, rather than hand-writing either hex value anywhere in
   `crates/app`. This is also why no window is needed to prove the colour is right in both
   light and dark: `Theme::text_secondary()` already answers both, from one already-tested
   source, for whichever appearance `window.appearance()` reports; `paint_cursor` and
   `terminal` themselves cannot be driven from a unit test at all (no `gpui::Window`), exactly
   as this intent's own spec already says of `paint_cursor_fade`/`paint_cursor_glyph_reveal`.

7. Capture evidence, published on this task's own pull request's `evidence/pr-<n>` branch,
   embedded in the pull request body by raw URLs pinned to that commit. The app is never
   launched in a window for this: every image comes from `just capture-scenario <name>`
   (headless), and every still is looked at before it is published, to confirm it shows only
   the scenario's own text, nothing else.
   - `just capture-scenario cursor-dissolve` and `just capture-scenario focus-change-
     dissolve`: re-captured, every still at a `focus = false` step (already drawn hollow since
     task 01) now shows that outline in `text.secondary` rather than the session colour - a
     visible colour change at whichever appearance the headless capture window reports
     (`window.appearance()`), confirmed by eye against the two hex values above before
     publishing, not merely by the code having changed. Every other still in these two
     scenarios - every still where the cursor is filled or mid-dissolve while focused - must
     stay byte-identical to `main`'s current captures, since this task touches no pixel
     outside an unfocused (or program-hollow) cursor's own outline.
   - `just capture-scenario echoed-keys` and `just capture-scenario scrollback`: neither
     scenario's own stills exercise an unfocused or `BlockHollow` cursor; both stay byte-
     identical to `main`'s current captures, confirming this task reaches nothing else.
   - `recording.gif` is known to vary from the capture tool's own `wait` step
     (nondeterministic); compare stills only, byte for byte - fixing the tool is not this
     task's job.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.
- The app is never launched in a window for this task either: every image this task needs
  comes only from `just capture-scenario <name>` (headless), never a real, on-screen run.
- Every still is looked at before it is published, to confirm it shows only the scenario's
  own text - nothing else changed by accident.
- Stills go on this task's own `evidence/pr-<n>` branch, embedded in the pull request by raw
  URLs pinned to that branch's commit, never edited in place afterward.

## Done when

- `cursor_paint_colour` exists beside `cursor_paint_plan`, matches `CursorPaint` exhaustively
  with no wildcard arm, and `cursor_paint_colour_only_hollow_uses_the_hollow_colour` passes,
  pure, with no window.
- `paint_cursor` and `terminal` both take a new `unfocused_outline_colour: Hsla` parameter,
  and the `CursorPaint::Hollow` match arm paints `gpui::outline(...)` with `cursor_paint_
  colour(plan, colour, unfocused_outline_colour)` rather than the bare session `colour`;
  `Steady`, `Underline` and `Bar` are unchanged.
- `window.rs`'s `Render::render` calls `theme.text_secondary()` once and passes it as the new
  argument at both of `terminal_element::terminal`'s call sites.
- `just capture-scenario cursor-dissolve` and `just capture-scenario focus-change-dissolve`
  are re-captured: every still with the cursor drawn hollow shows the outline in `text.
  secondary` (`#b0aeb9` dark, `#4f4d57` light), not the session colour; every other still in
  those two scenarios, and every still in `echoed-keys` and `scrollback`, stays byte-identical
  to `main`'s current captures.
- Every re-captured still was looked at before publishing and shows only the scenario's own
  text; all stills are on this task's own `evidence/pr-<n>` branch, embedded in the pull
  request by raw URLs pinned to that commit, and every already-published `evidence/pr-<n>`
  branch is left untouched.
- The pull request quotes the design's exact words for the unfocused cursor (Atoms.dc.html,
  card 07, "Filled in the session colour when active; a hollow outline otherwise...") and
  names `text.secondary` as the token the colour comes from, and states that `cursor_paint_
  plan`'s `Hollow` variant - already shared between an unfocused pane and an explicit
  `BlockHollow` request per the merged spec's own C2 - now shares this colour too, because the
  design gives no separate rule for the program-requested case.
- The reviewer opens the design artifact (https://claude.ai/artifact/Ex9HHnDNY8C8fxV6BR4WVZ),
  reads `project/Atoms.dc.html`'s Cursor card (07), and confirms the outline's colour against
  `text.secondary` before approving.
- `just check` passes. `asdlc document check` and `asdlc branch check` pass on this task's own
  branch.
