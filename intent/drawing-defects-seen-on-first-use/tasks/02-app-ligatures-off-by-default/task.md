---
kind: task
step: 2
delivers: [R4]
size: 2
---
# Task: app: operator ligatures are off by default

## What to build

Deliver spec requirement R4 (`intent/drawing-defects-seen-on-first-use/spec.md`), plan step 2
(`intent/drawing-defects-seen-on-first-use/plan.md`). No dependency on task 1 (cursor) or
task 3 (padding), and no ordering dependency on anything in the sibling intent; can start now.

Today both `terminal_font` functions build their own `gpui::Font` with
`features: gpui::FontFeatures::default()` - `crates/app/src/metrics.rs`, line 108 (the
function taking `family: &str`, used for `CellMetrics::measure`), and `crates/app/src/
terminal_element.rs`, line 811 (the function taking `style: &CellStyle, family: &str`, used
for every run painted). An empty feature list leaves whichever `JetBrains Mono`'s own default
is, which is what draws `=>` as one joined arrow glyph and `evidence/pr-128`'s own still
`2.png` shows.

1. `crates/app/src/metrics.rs`: add `use std::sync::Arc;` and
   ```rust
   pub(crate) fn terminal_font_features() -> gpui::FontFeatures {
       gpui::FontFeatures(Arc::new(vec![("calt".to_owned(), 0), ("liga".to_owned(), 0)]))
   }
   ```
   beside `terminal_font` (line 100) - both `calt` (contextual alternates) and `liga`
   (standard ligatures) are disabled, because this capture cannot say from here which one
   JetBrains Mono keys its own `=>` substitution on, and `gpui::FontFeatures::
   disable_ligatures()` sets only `calt`. Change `terminal_font`'s own `features: gpui::
   FontFeatures::default()` (line 108) to `features: terminal_font_features()`.
2. `crates/app/src/terminal_element.rs`: add `terminal_font_features` to this file's `use
   crate::metrics::{CellMetrics, ...}` import, and change its own, second `terminal_font`
   (line 811, taking `style: &CellStyle, family: &str`) from `features: gpui::FontFeatures::
   default()` (line 819) to `features: terminal_font_features()` - one function both now
   call, so the font `CellMetrics::measure` measures with and the font every run paints with
   can never disagree on features, the same reasoning `metrics.rs`'s own module doc already
   gives for resolving `family` once.
3. Unit test in `metrics.rs`'s existing `mod tests`: `terminal_font_features_disables_calt_
   and_liga` asserts `terminal_font_features().tag_value_list()` contains
   `("calt".to_string(), 0)` and `("liga".to_string(), 0)`. Pure, no window.
4. Negative control, then the real capture, both published on this task's own pull request's
   `evidence/pr-<n>` branch, embedded in the pull request body by raw URLs pinned to that
   commit, named explicitly as a control, not a silent rerun. The app is never launched in a
   window for either: both come from `just capture-scenario echoed-keys` (headless), and
   every still is looked at before it is published to confirm it shows only the scenario's
   own text.
   - Control: temporarily revert `terminal_font_features()` to return
     `gpui::FontFeatures::default()` (an uncommitted scratch edit - never committed), capture,
     and confirm `=>` at columns 21-22 of the typed line still renders as the one joined `⇒`,
     exactly as `evidence/pr-128` shows it - proving the still actually exercises this code
     path, not a scenario that would look the same either way.
   - Restore the real fix, capture again, and confirm `=>` at columns 21-22 is now two
     distinct glyphs. `fi` at columns 24-25, and every other still in this scenario, must stay
     byte-identical to `main`'s own capture - this fix changes no glyph `fi` already uses and
     touches no other scenario file.
   - Task 1 (cursor) is independent of this task and also re-captures `echoed-keys`, in a
     different, non-overlapping region of the same typed line (the cursor over `i`/`f`/`i`,
     versus this task's `=>` at columns 21-22). If the two merge out of order, whichever
     merges second re-captures `echoed-keys` against `main` as it then stands, not against
     whatever baseline existed before the other merged, so its own pull request does not
     misattribute a still's change to the wrong fix.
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

- Both `terminal_font` functions (`metrics.rs` and `terminal_element.rs`) build their font's
  features from the one new `terminal_font_features()`, never `gpui::FontFeatures::
  default()`.
- `terminal_font_features_disables_calt_and_liga` passes, pure, with no window.
- The negative control is posted on the pull request first, showing `=>` still joined with
  `terminal_font_features()` reverted, before the real re-capture.
- `just capture-scenario echoed-keys` re-captured with the real fix: `=>` at columns 21-22 is
  two distinct glyphs; `fi` at columns 24-25 and every other still in that scenario are
  byte-identical to `main`'s own capture.
- Every re-captured still was looked at before publishing and shows only the scenario's own
  text; both the control and the real capture are on this task's own `evidence/pr-<n>`
  branch, embedded in the pull request by raw URLs pinned to that commit. `recording.gif`'s
  own known nondeterminism in the capture tool's `wait` step is not treated as a failure -
  only the stills are compared.
- `just check` passes. `asdlc document check` and `asdlc branch check` pass on this task's own
  branch.
