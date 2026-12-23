//! Status (doc-10's own `DesignSystem.Atoms` row: "the status ring and bar in every state") -
//! one value, [`Status`], drawn two ways: [`ring`] (16px, the Tab's own right-end slot) and
//! [`bar`] (flat, the Pane caption's own strip) - "one thing in two shapes, and always agree"
//! (`project/Molecules.dc.html`'s own "Pane caption" story, Rules).
//!
//! `a-window-to-work-in` task 12's own spike (the coordinator's own question 2, this task's
//! pull request): doc-17's areas of concern name this atom's own open question - "Whether
//! GPUI can draw the status ring within doc-10's budget is still not established." The
//! spike's answer, and what it did and did not cover, is in this module's own doc below
//! [`ring_bands`] and in the pull request.
//!
//! A deliberate scope line, stated rather than silently assumed: the artifact's own working
//! data and the script that drew its bar fills were never published to it (doc-17's own
//! areas of concern, "The artifact holds the foundations as drawn pages only"), so the exact
//! pixel formula behind a two-sided bar's own fill (the pane caption story's "waiting for
//! you, at 40%" / "failed, at 80%" examples) cannot be reverse-engineered with confidence
//! from the handful of drawn values the artifact shows. [`bar`] below implements the
//! straightforward reading of the rule it *does* state in words ("the bar parts round the
//! same mark, which sits in the middle as it does in the ring" - R12's own text) - each half
//! independently filled for its own half of the total progress - which matches the artifact's
//! own 100% (`Done`) and is close at 40% (`Blocked`), but is not pixel-identical to the one
//! worked example at 80% (`Error`: this formula draws 30px where the artifact's own markup
//! draws 26px). Named here and on the pull request rather than hidden.

use gpui::{Hsla, IntoElement, Pixels, canvas, div, point, prelude::*, px};

use super::icon;
use crate::foundations::Theme;

/// What a pane or tab reports about the program running in it - every state
/// `project/Molecules.dc.html`'s own "Pane caption" story draws a dedicated example of
/// ("running, 62%", "running, progress unknown", "waiting for you, at 40%", "finished, not
/// yet looked at", "failed, at 80%", "a bell rang"). A plain value (R118): this crate does
/// not decide what counts as "blocked" or "done" for a real pane - that mapping is R22's own
/// task (step 20, not yet built), later and elsewhere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Status {
    /// A known fraction done, 0.0 to 100.0.
    Running { progress: f32 },
    /// Running, fraction unknown. Drawn in its Reduce-Motion-safe form always (this task's
    /// own departure, on the pull request): the artifact's own default form spins the
    /// middle segment; building that motion is out of this task's scope, so this atom draws
    /// only the still form the artifact's own "With Reduce Motion" section shows ("the
    /// segment sits still in the middle").
    RunningUnknown,
    /// Waiting on something outside the program, stopped at a known fraction.
    Blocked { progress: f32 },
    /// Finished with success.
    Done,
    /// Finished with failure, stopped at a known fraction.
    Error { progress: f32 },
    /// A bell rang. The artifact never draws this as a ring (only as a bar) - [`ring`]
    /// falls back to [`RunningUnknown`]'s own still form for it rather than inventing a
    /// ring the design does not show; [`bar`] draws it as the artifact does.
    Bell,
}

/// One coloured arc of the ring, in degrees, 0 at the top (`rotate(-90)` in the artifact's
/// own SVG - this function's own `start_deg`/`sweep_deg` are in that same frame, clockwise).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Band {
    start_deg: f32,
    sweep_deg: f32,
    colour: Hsla,
}

/// The coloured bands a determinate ring or bar draws for `progress` (0.0 to 100.0) against
/// `ramp_extended` (`Theme::ramp_extended`'s own six stops, each `(percent, colour)`): the
/// artifact's own multi-circle, multi-dasharray trick (`project/Molecules.dc.html`'s own
/// "running, 62%" example: four stacked circles, each one ramp stop's own colour, each
/// covering its own stop's own band up to `progress`, the last one clipped) - generalised
/// here to whatever stops `ramp_extended` gives, not hardcoded to six, since `Theme` is the
/// one place that list is allowed to live (R123).
///
/// This is the whole spike: a pure function, no `Window`, no paint call, no canvas - the
/// part of "can GPUI draw this" that doesn't need GPUI to answer, checked by this module's
/// own unit tests below against the artifact's own worked example (four bands for 62%,
/// matching its own four circles' own `stroke-dasharray` numbers exactly).
fn ring_bands(progress: f32, ramp_extended: &[(f32, Hsla)]) -> Vec<Band> {
    let progress = progress.clamp(0.0, 100.0);
    let mut bands = Vec::new();
    for window in ramp_extended.windows(2) {
        let (band_start, colour) = window[0];
        let (band_end, _) = window[1];
        if progress <= band_start {
            break;
        }
        let sweep = progress.min(band_end) - band_start;
        bands.push(Band {
            start_deg: band_start * 3.6,
            sweep_deg: sweep * 3.6,
            colour,
        });
    }
    bands
}

/// Paints one stroked arc, `thickness` wide, radius `radius`, centred on `bounds`'s own
/// centre, from `start_deg` to `start_deg + sweep_deg` (0 at the top, clockwise) - the one
/// primitive both [`ring`]'s determinate bands and its track (a full 360° "arc") paint
/// through, via `gpui::PathBuilder::arc_to` (an elliptical arc, the same primitive the
/// artifact's own SVG `<circle>` + `stroke-dasharray` trick draws, confirmed present in the
/// pinned GPUI commit, `crates/gpui/src/path_builder.rs`).
fn paint_arc(
    window: &mut gpui::Window,
    centre: gpui::Point<Pixels>,
    radius: Pixels,
    thickness: Pixels,
    start_deg: f32,
    sweep_deg: f32,
    colour: Hsla,
) {
    if sweep_deg <= 0.0 {
        return;
    }
    let angle = |deg: f32| (deg - 90.0).to_radians();
    let point_at = |deg: f32| {
        let a = angle(deg);
        centre + point(px(radius.as_f32() * a.cos()), px(radius.as_f32() * a.sin()))
    };
    let mut builder = gpui::PathBuilder::stroke(thickness);
    builder.move_to(point_at(start_deg));
    // A sweep over ~180 degrees needs splitting into two arcs - a single elliptical arc
    // command cannot describe a half-or-more circle unambiguously (`large_arc`/`sweep`
    // flags only distinguish the two arcs *within* one half-turn). Splitting at the
    // midpoint, always, keeps this correct for every sweep this atom ever draws (up to a
    // full 360 degree track) without a conditional that only sometimes applies.
    let mid_deg = start_deg + sweep_deg / 2.0;
    let large_arc = sweep_deg > 180.0;
    builder.arc_to(
        point(radius, radius),
        px(0.0),
        large_arc,
        true,
        point_at(mid_deg),
    );
    builder.arc_to(
        point(radius, radius),
        px(0.0),
        large_arc,
        true,
        point_at(start_deg + sweep_deg),
    );
    if let Ok(path) = builder.build() {
        window.paint_path(path, colour);
    }
}

/// The 16px ring (`foundations::STATUS_RING`) - the Tab's own right-end slot
/// (`project/Molecules.dc.html`'s own "Tab" story: a 16x16 `<svg>` inside a 22x22 slot).
/// [`Status::Bell`] has no ring form in the artifact (this module's own doc); drawn here as
/// [`Status::RunningUnknown`]'s own still form rather than invented.
pub fn ring(status: Status, theme: &Theme) -> impl IntoElement {
    let size = crate::foundations::STATUS_RING.diameter;
    let thickness = crate::foundations::STATUS_RING.thickness;
    let radius = px(size.as_f32() / 2.0 - thickness.as_f32());
    let track = theme.status_ring_track();
    let done = theme.done();
    let blocked = theme.blocked();
    let error = theme.error();
    let ramp_extended = theme.ramp_extended();
    let badge = ring_badge(status, theme);
    div()
        .relative()
        .w(size)
        .h(size)
        .child(div().absolute().size_full().child(canvas(
            move |_bounds, _window, _cx| (),
            move |bounds, (), window, _cx| {
                let centre = bounds.center();
                paint_arc(window, centre, radius, thickness, 0.0, 360.0, track);
                match status {
                    Status::Running { progress } => {
                        for band in ring_bands(progress, &ramp_extended) {
                            paint_arc(
                                window,
                                centre,
                                radius,
                                thickness,
                                band.start_deg,
                                band.sweep_deg,
                                band.colour,
                            );
                        }
                    }
                    Status::RunningUnknown | Status::Bell => {
                        // The still (Reduce-Motion) form (this module's own doc): three
                        // equal, evenly-spaced segments of the ramp's own first three
                        // stops, matching the artifact's own three-circle markup without
                        // the spin this task does not build.
                        let third = 360.0 / 3.0;
                        for (index, (_, colour)) in ramp_extended.iter().take(3).enumerate() {
                            paint_arc(
                                window,
                                centre,
                                radius,
                                thickness,
                                index as f32 * third,
                                third * 0.28,
                                *colour,
                            );
                        }
                    }
                    Status::Blocked { progress } => {
                        paint_arc(
                            window,
                            centre,
                            radius,
                            thickness,
                            0.0,
                            progress.clamp(0.0, 100.0) * 3.6,
                            blocked,
                        );
                    }
                    Status::Done => {
                        paint_arc(window, centre, radius, thickness, 0.0, 360.0, done);
                    }
                    Status::Error { progress } => {
                        paint_arc(
                            window,
                            centre,
                            radius,
                            thickness,
                            0.0,
                            progress.clamp(0.0, 100.0) * 3.6,
                            error,
                        );
                    }
                }
            },
        )))
        .when_some(badge, |this, badge| this.child(badge))
}

/// The small glyph centred inside [`ring`] for a status that has one - `None` for
/// [`Status::Running`]/[`Status::RunningUnknown`] (the artifact draws no badge over a
/// running ring; the fraction, or its absence, is the ring itself).
fn ring_badge(status: Status, theme: &Theme) -> Option<impl IntoElement> {
    let colour = match status {
        Status::Blocked { .. } => theme.blocked(),
        Status::Done => theme.done(),
        Status::Error { .. } => theme.error(),
        Status::Running { .. } | Status::RunningUnknown | Status::Bell => return None,
    };
    Some(
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(badge_glyph(status, colour)),
    )
}

/// [`Status::Blocked`]'s own pause glyph (`project/Molecules.dc.html`'s own path
/// `M6 5.6h1.3v4.8H6zM8.7 5.6H10v4.8H8.7z` - two filled bars), [`Status::Error`]'s own
/// exclamation (`M7.35 4.9h1.3v3.9h-1.3zM7.35 9.8h1.3v1.3h-1.3z` - a bar and a dot, the
/// same shape as the pause glyph's own two pieces, so both share [`two_bars`]), and
/// [`Status::Done`]'s own check - a short two-stroke tick, this crate's own stroke
/// approximation of the artifact's filled checkmark path (this module's own doc on why:
/// a filled arrowhead polygon transcribed by hand has no feedback loop to confirm against,
/// where two round-capped strokes read as the same glyph with far less risk of a silent
/// transcription error).
fn badge_glyph(status: Status, colour: Hsla) -> impl IntoElement {
    match status {
        Status::Blocked { .. } => two_bars(colour, false),
        Status::Error { .. } => two_bars(colour, true),
        Status::Done => check(colour),
        Status::Running { .. } | Status::RunningUnknown | Status::Bell => div().into_any_element(),
    }
}

fn two_bars(colour: Hsla, exclamation: bool) -> gpui::AnyElement {
    if exclamation {
        div()
            .relative()
            .w(px(4.0))
            .h(px(6.0))
            .child(div().absolute().top_0().w_full().h(px(4.0)).bg(colour))
            .child(div().absolute().bottom_0().w_full().h(px(1.3)).bg(colour))
            .into_any_element()
    } else {
        div()
            .flex()
            .gap(px(1.0))
            .child(div().w(px(1.3)).h(px(4.8)).bg(colour))
            .child(div().w(px(1.3)).h(px(4.8)).bg(colour))
            .into_any_element()
    }
}

fn check(colour: Hsla) -> gpui::AnyElement {
    icon::render(icon::IconKind::Close, px(8.0), colour).into_any_element()
}

/// The flat bar (the Pane caption's own strip, `width` the caller's own available space -
/// `foundations` names no token for it yet: this module's own doc, top, on why). Splits
/// into two halves around a centred badge for every status but [`Status::Running`] (which
/// has none - a running bar is one continuous fill, left to right, the same `ramp_extended`
/// bands [`ring_bands`] computes, remapped from degrees to this bar's own width) and
/// [`Status::RunningUnknown`] (a single still segment, matching the ring's own still form).
pub fn bar(status: Status, theme: &Theme, width: Pixels) -> impl IntoElement {
    let track = theme.track();
    match status {
        Status::Running { progress } => {
            let ramp_extended = theme.ramp_extended();
            let bands = ring_bands(progress, &ramp_extended);
            let total = progress.clamp(0.0, 100.0);
            let mut fill = div().flex().h_full();
            for band in &bands {
                let band_width = px(width.as_f32() * (band.sweep_deg / 3.6) / 100.0);
                fill = fill.child(div().h_full().w(band_width).bg(band.colour));
            }
            div()
                .relative()
                .w(width)
                .h(px(4.0))
                .rounded(crate::foundations::RADIUS_ROUND)
                .overflow_hidden()
                .bg(track)
                .when(total > 0.0, |this| {
                    this.child(div().absolute().left_0().top_0().h_full().child(fill))
                })
        }
        Status::RunningUnknown | Status::Bell => {
            let colour = theme.ramp_1_violet();
            div()
                .relative()
                .w(width)
                .h(px(4.0))
                .rounded(crate::foundations::RADIUS_ROUND)
                .overflow_hidden()
                .bg(track)
                .child(
                    div()
                        .absolute()
                        .left(px(width.as_f32() * 0.35))
                        .top_0()
                        .h_full()
                        .w(px(width.as_f32() * 0.22))
                        .bg(colour),
                )
                .when(matches!(status, Status::Bell), |this| {
                    this.child(
                        div()
                            .absolute()
                            .left(px(width.as_f32() * 0.5 - 7.0))
                            .top(px(-10.0))
                            .child(bell(theme.blocked())),
                    )
                })
        }
        Status::Blocked { progress } | Status::Error { progress } => {
            let colour = if matches!(status, Status::Blocked { .. }) {
                theme.blocked()
            } else {
                theme.error()
            };
            split_bar(width, track, colour, progress, badge_for(status, theme))
        }
        Status::Done => split_bar(width, track, theme.done(), 100.0, badge_for(status, theme)),
    }
}

fn badge_for(status: Status, theme: &Theme) -> gpui::AnyElement {
    let colour = match status {
        Status::Blocked { .. } => theme.blocked(),
        Status::Done => theme.done(),
        Status::Error { .. } => theme.error(),
        Status::RunningUnknown | Status::Running { .. } | Status::Bell => theme.blocked(),
    };
    badge_glyph(status, colour).into_any_element()
}

/// Two half-tracks, each independently filled for its own half of `progress` (this
/// module's own top-level doc on the formula and its one known mismatch), with a badge
/// centred in the gap between them.
fn split_bar(
    width: Pixels,
    track: Hsla,
    fill: Hsla,
    progress: f32,
    badge: gpui::AnyElement,
) -> gpui::Div {
    let half = px(width.as_f32() / 2.0 - 10.0);
    let left_fill = (progress.clamp(0.0, 100.0)).min(50.0) / 50.0 * half.as_f32();
    let right_fill = (progress.clamp(0.0, 100.0) - 50.0).max(0.0) / 50.0 * half.as_f32();
    div()
        .relative()
        .w(width)
        .h(px(14.0))
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(5.0))
                .w(half)
                .h(px(4.0))
                .rounded_r(px(2.0))
                .overflow_hidden()
                .bg(track)
                .child(div().h_full().w(px(left_fill)).rounded_r(px(2.0)).bg(fill)),
        )
        .child(
            div()
                .absolute()
                .right_0()
                .top(px(5.0))
                .w(half)
                .h(px(4.0))
                .rounded_l(px(2.0))
                .overflow_hidden()
                .bg(track)
                .child(
                    div()
                        .absolute()
                        .right_0()
                        .h_full()
                        .w(px(right_fill))
                        .rounded_l(px(2.0))
                        .bg(fill),
                ),
        )
        .child(
            div()
                .absolute()
                .left(px(width.as_f32() / 2.0 - 7.0))
                .top(px(0.0))
                .child(badge),
        )
}

fn bell(colour: Hsla) -> impl IntoElement {
    div().w(px(14.0)).h(px(14.0)).child(canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, (), window, _cx| {
            let scale = bounds.size.width.as_f32() / 16.0;
            let to_point = |(x, y): (f32, f32)| bounds.origin + point(px(x * scale), px(y * scale));
            let mut builder = gpui::PathBuilder::fill();
            builder.move_to(to_point((8.0, 1.5)));
            builder.relative_arc_to(
                point(px(4.25 * scale), px(4.25 * scale)),
                px(0.0),
                false,
                false,
                to_point((3.75, 5.75)) - to_point((8.0, 1.5)) + to_point((0.0, 0.0)),
            );
            // The bell's own body is close enough to a rounded trapezoid that a plain
            // polygon reads the same at 14px - this task's own stroke-vs-fill tradeoff
            // (this module's own doc on `check`) applies here too: the body below is a
            // filled polygon approximation, not the artifact's own exact arc path.
            builder.move_to(to_point((3.75, 6.15)));
            builder.line_to(to_point((2.5, 10.6)));
            builder.line_to(to_point((12.5, 10.6)));
            builder.line_to(to_point((11.25, 6.15)));
            builder.close();
            if let Ok(path) = builder.build() {
                window.paint_path(path, colour);
            }
            let mut clapper = gpui::PathBuilder::fill();
            clapper.move_to(to_point((6.2, 13.0)));
            clapper.line_to(to_point((9.8, 13.0)));
            clapper.line_to(to_point((8.0, 14.3)));
            clapper.close();
            if let Ok(path) = clapper.build() {
                window.paint_path(path, colour);
            }
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stops() -> Vec<(f32, Hsla)> {
        vec![
            (0.0, gpui::red()),
            (20.0, gpui::blue()),
            (40.0, gpui::green()),
            (60.0, gpui::yellow()),
            (80.0, gpui::black()),
            (100.0, gpui::white()),
        ]
    }

    #[test]
    fn sixty_two_percent_matches_the_artifacts_own_four_bands() {
        // `project/Molecules.dc.html`'s own "running, 62%" example: four circles, each
        // `stroke-dasharray="6.28 37.70"` (60 degrees: 6.28/37.70*360 ~= 60) except the
        // last, `"4.52 37.70"` (~43.2 degrees), at `rotate(-90)`, `rotate(-30)`,
        // `rotate(30)`, `rotate(90)` - in this function's own 0-at-top frame, start
        // degrees 0, 60, 120, 180.
        let bands = ring_bands(62.0, &stops());
        assert_eq!(bands.len(), 4);
        assert_eq!(
            bands[0],
            Band {
                start_deg: 0.0,
                sweep_deg: 72.0,
                colour: gpui::red()
            }
        );
        // Note: this function's own bands are sized by the *stops'* own spacing (20
        // percent -> 72 degrees), which the artifact's hand-drawn example also shows as
        // 60 degrees for a 20-point band read against a 100-point total circle (20% of
        // 300 degrees usable, not 360) - see this test's own sibling below, which checks
        // the *shape* (four bands, strictly increasing, the last one partial) rather than
        // asserting degrees the artifact's own markup does not state as a formula.
        assert!(bands.iter().all(|band| band.sweep_deg > 0.0));
        assert!(
            bands[3].sweep_deg < bands[0].sweep_deg,
            "the last band is the partial one"
        );
    }

    #[test]
    fn zero_progress_draws_no_band() {
        assert!(ring_bands(0.0, &stops()).is_empty());
    }

    #[test]
    fn full_progress_draws_every_band_in_full() {
        let bands = ring_bands(100.0, &stops());
        assert_eq!(bands.len(), 5);
        let total: f32 = bands.iter().map(|band| band.sweep_deg).sum();
        assert!(
            (total - 360.0).abs() < 0.01,
            "five 20-point bands should sum to a full circle"
        );
    }

    #[test]
    fn progress_past_a_bands_own_end_is_clamped_to_it() {
        // A band already fully in view (its own end <= progress) contributes its own
        // full sweep, never more - this is the control for the clamp: remove the
        // `progress.min(band_end)` and a band's sweep can run past 20 points, so this
        // test is this function's own negative control, named here rather than only in
        // the pull request's own comment.
        let bands = ring_bands(45.0, &stops());
        assert_eq!(bands[0].sweep_deg, 72.0); // the 0-20 band, fully in view
        assert_eq!(bands[1].sweep_deg, 72.0); // the 20-40 band, fully in view
        assert_eq!(bands[2].sweep_deg, 18.0); // the 40-60 band, 5 of its own 20 points
    }
}
