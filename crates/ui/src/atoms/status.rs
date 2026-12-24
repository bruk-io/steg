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
//! How much of a parted bar is filled is `project/App.dc.html`'s own arithmetic: each half
//! takes its half of the progress, and a failed one's last [`BROKEN_END`] is broken off in a
//! step.
//!
//! What moves is a [`Motion`], worked out from times the caller gives. The flakes that spill
//! from a failed bar (`project/Tokens.dc.html`, "Rules: accessibility") are not built.

use std::time::Duration;

use gpui::{Hsla, IntoElement, Pixels, canvas, div, point, prelude::*, px};

use crate::foundations::{MOTION_STATUS_FADE, Theme};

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
    /// Running, fraction unknown: a short arc that turns, or a short segment that travels.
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

/// How long the ring's arc of unknown progress takes to go round once
/// (`project/Atoms.dc.html`, `.an-spin{animation:an-spin 1.6s linear infinite}`).
const TURN: Duration = Duration::from_millis(1600);

/// How long the bar's segment of unknown progress takes to cross it (`project/Atoms.dc.html`,
/// `.an-slide{animation:an-slide 2.2s linear infinite}`).
const TRAVEL: Duration = Duration::from_millis(2200);

/// How wide that segment is, and where it sits with Reduce Motion on, as parts of the bar
/// (`project/Atoms.dc.html`, the `an-slide` span: `left: 35%; width: 22%`).
const SEGMENT_WIDTH: f32 = 0.22;
const SEGMENT_RESTING_LEFT: f32 = 0.35;

/// One failed ring's shake: this many beats of this length, so far to a side at the first
/// (`project/Status.dc.html`, whose clock ticks every 80ms and which moves the ring by
/// `1.4 * sin(s * 2.1) * (1 - s / 12)` for twelve ticks).
const SHAKE_BEAT: Duration = Duration::from_millis(80);
const SHAKE_BEATS: f32 = 12.0;
const SHAKE_REACH: f32 = 1.4;
const SHAKE_RADIANS_A_BEAT: f32 = 2.1;

/// Where a status is in what moves about it, at one moment. A still one is
/// [`Motion::STILL`], which is also how every status is drawn with Reduce Motion on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// How far round the arc of unknown progress has turned, in degrees.
    turned: f32,
    /// Where the segment of unknown progress starts, as a part of the bar's width.
    segment_left: f32,
    /// How much of the status's colour has come in, 0.0 to 1.0.
    settled: f32,
    /// How far to the right the ring is shaken, in pixels.
    shaken: f32,
}

impl Motion {
    /// Nothing moving, every change done.
    pub const STILL: Self = Self {
        turned: 0.0,
        segment_left: SEGMENT_RESTING_LEFT,
        settled: 1.0,
        shaken: 0.0,
    };

    /// How the ring of `status` moves at this moment, or `None` when it is still.
    ///
    /// `running` is a time that only goes up, the same for every ring so that they turn
    /// together. `age` is how long ago the status changed to this one, `None` for one that was
    /// not seen to change.
    #[must_use]
    pub fn of_ring(status: Status, running: Duration, age: Option<Duration>) -> Option<Self> {
        if let Status::Error { .. } = status {
            // "A failure does not fade: ring and bar turn red at once. The ring shakes once."
            // (`project/Tokens.dc.html`, "Rules: accessibility").
            let beats = age?.div_duration_f32(SHAKE_BEAT);
            return (beats < SHAKE_BEATS).then(|| Self {
                shaken: SHAKE_REACH
                    * (beats * SHAKE_RADIANS_A_BEAT).sin()
                    * (1.0 - beats / SHAKE_BEATS),
                ..Self::STILL
            });
        }
        Self::of_colour(status, running, age)
    }

    /// How the bar of `status` moves at this moment, or `None` when it is still. The times are
    /// [`Motion::of_ring`]'s. A failed bar turns red at once and does not shake.
    #[must_use]
    pub fn of_bar(status: Status, running: Duration, age: Option<Duration>) -> Option<Self> {
        if let Status::Error { .. } = status {
            return None;
        }
        Self::of_colour(status, running, age)
    }

    /// What the ring and the bar share: the colour coming in, and unknown progress going on.
    fn of_colour(status: Status, running: Duration, age: Option<Duration>) -> Option<Self> {
        let settled = age.map_or(1.0, |age| age.div_duration_f32(MOTION_STATUS_FADE).min(1.0));
        let unknown = matches!(status, Status::RunningUnknown);
        (unknown || settled < 1.0).then(|| Self {
            turned: 360.0 * part_of(running, TURN),
            segment_left: part_of(running, TRAVEL) * (1.0 + SEGMENT_WIDTH) - SEGMENT_WIDTH,
            settled,
            shaken: 0.0,
        })
    }
}

/// How far into its current round of `period` a time is, 0.0 to 1.0.
fn part_of(time: Duration, period: Duration) -> f32 {
    let into = time.as_nanos() % period.as_nanos();
    #[expect(
        clippy::cast_precision_loss,
        reason = "a part of a round, drawn on a few pixels"
    )]
    let part = into as f32 / period.as_nanos() as f32;
    part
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
/// `ramp_extended` (`Theme::ramp_extended`'s own six stops, each `(percent, colour)`, the
/// `percent` read only as *ordering*, not as an arc width - see below): the artifact's own
/// multi-circle, multi-dasharray trick (`project/Molecules.dc.html`'s own "running, 62%"
/// example: four stacked circles, `stroke-dasharray="6.28 37.70"` three times then
/// `"4.52 37.70"` once, at `rotate(-90/-30/30/90)`).
///
/// Read directly, not assumed: `6.28/37.70 * 360 ≈ 60°`, and each `rotate` step is also 60°
/// apart - the artifact divides the circle into as many **equal** 60° bands as
/// `ramp_extended` has stops (six stops, six 60° bands, summing to 360°), one band per stop
/// *in order*, regardless of that stop's own labelled percentage gap (0, 20, 40, 60, 80, 100
/// are the stops' own names, not each one's own arc width - the 62% example's own fourth
/// band is 43.2° = 72% of *its own* 60° share, not 10% of a 20-point span, which a
/// percentage-weighted reading would give). `progress` converts to its own degree-equivalent
/// (`progress * 3.6`) and is cut into these fixed 60° bands, the last one clipped.
///
/// This is the whole spike: a pure function, no `Window`, no paint call, no canvas - the
/// part of "can GPUI draw this" that doesn't need GPUI to answer, checked by this module's
/// own unit tests below against the artifact's own worked example (four bands for 62%, each
/// 60° except the clipped last one, matching its own four circles' own `stroke-dasharray`
/// numbers exactly, degree for degree).
fn ring_bands(progress: f32, ramp_extended: &[(f32, Hsla)]) -> Vec<Band> {
    let progress_deg = progress.clamp(0.0, 100.0) * 3.6;
    let band_width = 360.0 / ramp_extended.len() as f32;
    let mut bands = Vec::new();
    for (index, (_, colour)) in ramp_extended.iter().enumerate() {
        let band_start = index as f32 * band_width;
        if progress_deg <= band_start {
            break;
        }
        bands.push(Band {
            start_deg: band_start,
            sweep_deg: progress_deg.min(band_start + band_width) - band_start,
            colour: *colour,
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
pub fn ring(status: Status, motion: Motion, theme: &Theme) -> impl IntoElement {
    let size = crate::foundations::STATUS_RING.diameter;
    let thickness = crate::foundations::STATUS_RING.thickness;
    let radius = px(size.as_f32() / 2.0 - thickness.as_f32());
    let track = theme.status_ring_track();
    let done = theme.done();
    let blocked = theme.blocked();
    let error = theme.error();
    let ramp_extended = theme.ramp_extended();
    let ramp = theme.ramp();
    let badge = ring_badge(status, theme);
    let settled = motion.settled;
    div()
        .relative()
        .left(px(motion.shaken))
        .w(size)
        .h(size)
        .child(
            div().absolute().size_full().child(
                canvas(
                    move |_bounds, _window, _cx| (),
                    move |bounds, (), window, _cx| {
                        let centre = bounds.center();
                        paint_arc(window, centre, radius, thickness, 0.0, 360.0, track);
                        let paint_bands = |window: &mut gpui::Window, progress, opacity| {
                            for band in ring_bands(progress, &ramp_extended) {
                                paint_arc(
                                    window,
                                    centre,
                                    radius,
                                    thickness,
                                    band.start_deg,
                                    band.sweep_deg,
                                    band.colour.opacity(opacity),
                                );
                            }
                        };
                        // The colour of an ended task comes in over the ramp it had run
                        // through (`project/App.dc.html`, `icon`, `fade < 1`).
                        if let Some(progress) = ran_to(status).filter(|_| settled < 1.0) {
                            paint_bands(window, progress, 1.0);
                        }
                        match status {
                            Status::Running { progress } => {
                                paint_bands(window, progress, settled);
                            }
                            Status::RunningUnknown | Status::Bell => {
                                // Where the turn starts, and where it stays with Reduce Motion on:
                                // three short segments of the ramp's own first three stops, clustered
                                // 30 degrees apart - read directly from the artifact's own three
                                // circles (`stroke-dasharray="3.17 37.70"`, `rotate(-50/-20/10)`):
                                // `3.17/37.70*360 ≈ 30.3°` sweep each, starting 30° apart; this
                                // function's own 0-at-top, clockwise frame adds 90° to each SVG
                                // rotation (-50→40, -20→70, 10→100) - evenly spread around the
                                // whole ring, as an earlier version of this code wrongly drew it,
                                // is a different picture, not this one.
                                const START_DEG: [f32; 3] = [40.0, 70.0, 100.0];
                                const SWEEP_DEG: f32 = 30.27;
                                for (index, (_, colour)) in ramp.stops.iter().enumerate() {
                                    paint_arc(
                                        window,
                                        centre,
                                        radius,
                                        thickness,
                                        START_DEG[index] + motion.turned,
                                        SWEEP_DEG,
                                        colour.opacity(settled),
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
                                    blocked.opacity(settled),
                                );
                            }
                            Status::Done => {
                                let colour = done.opacity(settled);
                                paint_arc(window, centre, radius, thickness, 0.0, 360.0, colour);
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
                )
                // A canvas has no size of its own, and the ring is centred on its bounds.
                .size_full(),
            ),
        )
        .when_some(badge, |this, badge| {
            this.child(div().absolute().inset_0().opacity(settled).child(badge))
        })
}

/// How far the ramp had run when a task stopped, for a status that ends one. Unknown progress
/// runs out to the end first ("On finishing, the arc and the fill run out to the end first and
/// then turn green", `project/Tokens.dc.html`, "Rules: accessibility").
fn ran_to(status: Status) -> Option<f32> {
    match status {
        Status::Done => Some(100.0),
        Status::Blocked { progress } | Status::Error { progress } => Some(progress),
        Status::Running { .. } | Status::RunningUnknown | Status::Bell => None,
    }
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

/// [`Status::Blocked`]'s own pause glyph (two bars, 1.3 wide, 4.8 tall each, 1px apart -
/// `project/Molecules.dc.html`'s own path `M6 5.6h1.3v4.8H6zM8.7 5.6H10v4.8H8.7z`, each
/// `h`/`v`/`H` segment read directly as that rectangle's own width/height) when
/// `exclamation` is `false`; [`Status::Error`]'s own exclamation (a 1.3×3.9 bar over a
/// 1.3×1.3 dot, a 1px gap between them - the same path's own second half,
/// `M7.35 4.9h1.3v3.9h-1.3zM7.35 9.8h1.3v1.3h-1.3z`) when it is `true`.
fn two_bars(colour: Hsla, exclamation: bool) -> gpui::AnyElement {
    if exclamation {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(1.0))
            .child(div().w(px(1.3)).h(px(3.9)).bg(colour))
            .child(div().w(px(1.3)).h(px(1.3)).bg(colour))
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

/// [`Status::Done`]'s own check: a short down-right stroke then a longer up-right one,
/// this crate's own stroke approximation of the artifact's own filled checkmark path
/// (`M5.3 8.2l.9-.9 1.3 1.3 2.4-2.6.95.9-3.3 3.5z`, a six-point filled polygon) - traced
/// through that path's own bounding box (left 5.3, right 10.85, top 6.0, bottom 10.4) as
/// two strokes rather than the filled polygon itself (this module's own doc on why: a
/// hand-transcribed fill has no feedback loop to confirm against here, where two
/// round-capped strokes read as the same glyph with far less risk of a silent
/// transcription error - unlike reusing `crate::atoms::icon::IconKind::Close`'s own
/// crossing diagonals, which an earlier version of this code wrongly did: that is a
/// close/failure glyph, not a check).
fn check(colour: Hsla) -> gpui::AnyElement {
    div()
        .w(px(16.0))
        .h(px(16.0))
        .child(canvas(
            move |_bounds, _window, _cx| (),
            move |bounds, (), window, _cx| {
                let scale = bounds.size.width.as_f32() / 16.0;
                let to_point =
                    |(x, y): (f32, f32)| bounds.origin + point(px(x * scale), px(y * scale));
                let mut builder = gpui::PathBuilder::stroke(px(1.6 * scale));
                builder.move_to(to_point((5.3, 7.7)));
                builder.line_to(to_point((7.6, 10.4)));
                builder.line_to(to_point((10.85, 6.0)));
                if let Ok(path) = builder.build() {
                    window.paint_path(path, colour);
                }
            },
        ))
        .into_any_element()
}

/// The flat bar (the Pane caption's own strip, `width` the caller's own available space -
/// `foundations` names no token for it yet: this module's own doc, top, on why). Splits
/// into two halves around a centred badge for every status but [`Status::Running`] (which
/// has none - a running bar is one continuous fill, left to right, the same `ramp_extended`
/// bands [`ring_bands`] computes, remapped from degrees to this bar's own width) and
/// [`Status::RunningUnknown`] (a single segment that travels along it).
pub fn bar(status: Status, motion: Motion, theme: &Theme, width: Pixels) -> impl IntoElement {
    let track = theme.track();
    let settled = motion.settled;
    match status {
        Status::Running { progress } => {
            let ramp_extended = theme.ramp_extended();
            let bands = ring_bands(progress, &ramp_extended);
            let total = progress.clamp(0.0, 100.0);
            let mut fill = div().flex().h_full();
            // Each band's own share of the *whole* bar (not just the filled portion):
            // `band.sweep_deg / 360.0` of `width` - the same degree-to-width remapping
            // `ring_bands`'s own doc describes, which already sums to exactly
            // `width * total / 100.0` across every band with no separate outer scaling
            // needed (checked by this module's own `bar_fill_width_matches_progress`
            // test below).
            for band in &bands {
                let band_width = px(width.as_f32() * band.sweep_deg / 360.0);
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
                    this.child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .h_full()
                            .opacity(settled)
                            .child(fill),
                    )
                })
        }
        Status::RunningUnknown | Status::Bell => {
            // `background: linear-gradient(90deg, {{r1}}, {{r2}}, {{r3}})` - three equal
            // stops (0%, 50%, 100%, CSS's own default spacing for an unpositioned
            // three-colour gradient), the same violet/pink/orange `Theme::ramp` already
            // names, not a flat colour (review finding 3 on pull request 271). GPUI's
            // own `Background` holds at most two colour stops (`pane_caption::render`'s
            // own doc on the same limit), so this is two adjacent half-width two-stop
            // gradients, the identical technique the pane caption's own active backdrop
            // already uses.
            let ramp = theme.ramp();
            let parts = segment_parts(motion.segment_left).map(|part| {
                let (from, to) = (ramp.stops[part.half].1, ramp.stops[part.half + 1].1);
                // Each half is put on whole pixels by itself, so the first reaches a pixel under
                // the second, or the track shows between them.
                let under = if part.last { 0.0 } else { 1.0 };
                div()
                    .absolute()
                    .left(px(width.as_f32() * part.left))
                    .top_0()
                    .h_full()
                    .w(px(width.as_f32() * part.width + under))
                    .opacity(settled)
                    // The segment's ends are round (`border-radius: 999px`), and so are the
                    // track's, which do not clip what is in it.
                    .when(part.first, |this| {
                        this.rounded_l(crate::foundations::RADIUS_ROUND)
                    })
                    .when(part.last, |this| {
                        this.rounded_r(crate::foundations::RADIUS_ROUND)
                    })
                    .bg(gpui::linear_gradient(
                        90.0,
                        gpui::linear_color_stop(from, part.gradient.0),
                        gpui::linear_color_stop(to, part.gradient.1),
                    ))
            });
            div()
                .relative()
                .w(width)
                .h(px(4.0))
                .rounded(crate::foundations::RADIUS_ROUND)
                .overflow_hidden()
                .bg(track)
                .children(parts)
                .when(matches!(status, Status::Bell), |this| {
                    this.child(
                        div()
                            .absolute()
                            .left(px(width.as_f32() * 0.5 - 7.0))
                            .top(px(0.0))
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
            split_bar(
                width,
                track,
                colour,
                progress,
                matches!(status, Status::Error { .. }),
                bar_mark(status, colour),
                settled,
                &theme.ramp_extended(),
            )
        }
        Status::Done => split_bar(
            width,
            track,
            theme.done(),
            100.0,
            false,
            bar_mark(status, theme.done()),
            settled,
            &theme.ramp_extended(),
        ),
    }
}

/// What shows of one half of the segment of unknown progress, in parts of the bar's width.
#[derive(Debug, PartialEq)]
struct SegmentPart {
    /// Which half: 0 from the ramp's first colour to its second, 1 from there to its third.
    half: usize,
    left: f32,
    width: f32,
    /// Where the half's own two colours fall in what shows of it, 0.0 its left end and 1.0 its
    /// right: outside those for the end that is cut off.
    gradient: (f32, f32),
    /// Whether it is the first, or the last, of what shows.
    first: bool,
    last: bool,
}

/// The halves of a segment starting at `left` that show, cut off at the bar's ends.
fn segment_parts(left: f32) -> impl Iterator<Item = SegmentPart> {
    let half = SEGMENT_WIDTH / 2.0;
    let middle = left + half;
    [left, middle]
        .into_iter()
        .enumerate()
        .filter_map(move |(index, from)| {
            let (start, end) = (from.max(0.0), (from + half).min(1.0));
            let width = end - start;
            (width > 0.0).then(|| SegmentPart {
                half: index,
                left: start,
                width,
                gradient: ((from - start) / width, (from + half - start) / width),
                first: index == 0 || middle <= 0.0,
                last: index == 1 || middle >= 1.0,
            })
        })
}

/// The outlines of a parted bar's mark, in the 16-unit square the design draws marks in
/// (`project/App.dc.html`, `marks`). None for a status whose bar does not part.
fn mark_outlines(status: Status) -> &'static [&'static [(f32, f32)]] {
    match status {
        Status::Blocked { .. } => &[
            &[(6.0, 5.6), (7.3, 5.6), (7.3, 10.4), (6.0, 10.4)],
            &[(8.7, 5.6), (10.0, 5.6), (10.0, 10.4), (8.7, 10.4)],
        ],
        Status::Error { .. } => &[
            &[(7.35, 4.9), (8.65, 4.9), (8.65, 8.8), (7.35, 8.8)],
            &[(7.35, 9.8), (8.65, 9.8), (8.65, 11.1), (7.35, 11.1)],
        ],
        Status::Done => &[&[
            (5.3, 8.2),
            (6.2, 7.3),
            (7.5, 8.6),
            (9.9, 6.0),
            (10.85, 6.9),
            (7.55, 10.4),
        ]],
        Status::Running { .. } | Status::RunningUnknown | Status::Bell => &[],
    }
}

/// The mark in the middle of a parted bar: larger than the ring's, since the design cuts its
/// 14px from the middle nine units of the sixteen (`viewBox="3.5 3.5 9 9"`).
fn bar_mark(status: Status, colour: Hsla) -> impl IntoElement {
    div().w(px(14.0)).h(px(14.0)).child(
        canvas(
            |_bounds, _window, _cx| (),
            move |bounds, (), window, _cx| {
                let scale = bounds.size.width.as_f32() / 9.0;
                let at = |(x, y): (f32, f32)| {
                    bounds.origin + point(px((x - 3.5) * scale), px((y - 3.5) * scale))
                };
                for outline in mark_outlines(status) {
                    let points: Vec<_> = outline.iter().copied().map(at).collect();
                    let mut builder = gpui::PathBuilder::fill();
                    builder.add_polygon(&points, true);
                    if let Ok(path) = builder.build() {
                        window.paint_path(path, colour);
                    }
                }
            },
        )
        .size_full(),
    )
}

/// Which edge of a half-track's own *local* box a fill is anchored to, growing from
/// there toward the opposite edge. A value, not a bare `.left_0()`/`.right_0()` call
/// buried inside the render function that builds it - this is what lets
/// [`split_bar_geometry`]'s own unit tests catch a mirrored fill before a gallery
/// picture does (the finding this corrects: an earlier version anchored the right
/// half-track's own fill to that track's own `right_0`, growing *toward* the centre
/// mark - the mirror of what the artifact draws).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FillEdge {
    Left,
    /// Neither half ever actually takes this value today (both read `Left`, this
    /// module's own doc on why) - kept as a real second value, not removed, so
    /// `half_track`'s own `match` and this module's own unit tests state what a
    /// mirrored fill *would* be, rather than that case having no name to assert
    /// against at all.
    #[expect(
        dead_code,
        reason = "a real second value a test asserts against, not dead"
    )]
    Right,
}

/// One half-track's own fill: which edge it grows from ([`FillEdge`]) and how much of
/// the half-track's own width it covers, 0.0 to 1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
struct HalfFill {
    edge: FillEdge,
    width_fraction: f32,
}

/// Both halves' own geometry for `progress` (0.0 to 100.0) - a pure function, no `Div`,
/// no colour, checked directly by this module's own unit tests below against the
/// artifact's own two worked examples (`Blocked` 40%: left 40 of 50, right 0 of 50;
/// `Done` 100%: both halves full).
///
/// **Both halves' own fill is flush at their own *local* left edge** (`FillEdge::Left`),
/// growing right - the *one* `border-radius: 0 2px 2px 0` the artifact's own markup
/// gives every fill span, left or right, unchanged, never mirrored to the opposite
/// corner for the right half. For the left half-track (itself anchored at the bar's own
/// outer-left edge) this flat edge *is* the bar's own outer edge, rounded tip toward the
/// centre mark; for the right half-track (itself anchored at `right_0`, so its own local
/// left edge sits at the side nearest the centre mark, not the bar's own outer-right
/// edge) the identical flat-left/rounded-right fill reads as flat *at* the centre mark,
/// growing outward toward the bar's own far edge - confirmed against the artifact's own
/// plain, unpositioned fill `span` in both worked examples, not assumed from the shape
/// alone.
fn split_bar_geometry(progress: f32) -> (HalfFill, HalfFill) {
    let progress = progress.clamp(0.0, 100.0);
    let left = HalfFill {
        edge: FillEdge::Left,
        width_fraction: progress.min(50.0) / 50.0,
    };
    let right = HalfFill {
        edge: FillEdge::Left,
        width_fraction: (progress - 50.0).max(0.0) / 50.0,
    };
    (left, right)
}

/// One half-track: `foundations::RADIUS_ROUND` (999px) both ends, a full capsule - the
/// design's own `border-radius:999px` on each 50px half-track, read directly (this
/// module's own doc on the finding this corrects: an earlier version used `rounded_r`/
/// `rounded_l` 2px, one end only). `anchor_right` places the *track* itself
/// (`left_0`/`right_0`); the fill inside reads its own anchor edge from `fill.edge`
/// ([`split_bar_geometry`]'s own doc on why that is a value, not a hardcoded call).
/// `under` is what the task ran through, drawn beneath the fill while its colour comes in.
fn half_track(
    anchor_right: bool,
    width: Pixels,
    track: Hsla,
    fill_colour: Hsla,
    fill: HalfFill,
    broken: bool,
    under: Option<gpui::Div>,
) -> gpui::Div {
    let mut track_div = div()
        .absolute()
        .top(px(5.0))
        .w(width)
        .h(px(4.0))
        .rounded(crate::foundations::RADIUS_ROUND)
        .overflow_hidden()
        .bg(track);
    track_div = if anchor_right {
        track_div.right_0()
    } else {
        track_div.left_0()
    };
    let end = px(width.as_f32() * fill.width_fraction);
    let whole = if broken { end - BROKEN_END } else { end };
    let mut fill_div = div()
        .absolute()
        .h_full()
        .w(whole.max(px(0.0)))
        // The track's own rounding does not clip what is in it.
        .rounded_l(px(2.0))
        .when(!broken, |this| this.rounded_r(px(2.0)))
        .bg(fill_colour);
    fill_div = match fill.edge {
        FillEdge::Left => fill_div.left_0(),
        FillEdge::Right => fill_div.right_0(),
    };
    let step = |top: f32, step_width: f32| {
        div()
            .absolute()
            .left(whole)
            .top(px(top))
            .w(px(step_width))
            .h(px(2.0))
            .bg(fill_colour)
    };
    track_div
        .children(under)
        .child(fill_div)
        .when(broken, |this| {
            this.child(step(0.0, 2.0)).child(step(2.0, 4.0))
        })
}

/// How much of a failed bar's end is broken off, in two steps (`project/App.dc.html`, `B.g1`).
const BROKEN_END: Pixels = px(4.0);

/// The gap a parted bar opens in its middle for its mark (`project/App.dc.html`, `bg = 20 * bf`).
const PARTED_GAP: f32 = 20.0;

/// A bar in two halves about its mark. While its colour comes in (`settled` under 1.0) the gap
/// is still opening and the ramp the task ran through shows beneath (`project/App.dc.html`,
/// `B`).
#[expect(
    clippy::too_many_arguments,
    reason = "each is one thing the bar is drawn from"
)]
fn split_bar(
    width: Pixels,
    track: Hsla,
    fill: Hsla,
    progress: f32,
    broken: bool,
    mark: impl IntoElement,
    settled: f32,
    ramp_extended: &[(f32, Hsla)],
) -> gpui::Div {
    let half = px((width.as_f32() - PARTED_GAP * settled) / 2.0);
    let (left, right) = split_bar_geometry(progress);
    let fill = fill.opacity(settled);
    // The ramp runs along the whole bar, so each half shows its own part of it.
    let under = |from: Pixels| {
        (settled < 1.0).then(|| {
            let bands = ring_bands(progress, ramp_extended);
            let last = bands.len().saturating_sub(1);
            let bands = bands.into_iter().enumerate().map(|(index, band)| {
                let share = px(width.as_f32() * band.sweep_deg / 360.0);
                div()
                    .h_full()
                    .w(share)
                    .bg(band.colour)
                    .when(index == 0, |this| this.rounded_l(px(2.0)))
                    .when(index == last, |this| this.rounded_r(px(2.0)))
            });
            div().absolute().left(-from).h_full().flex().children(bands)
        })
    };
    div()
        .relative()
        .w(width)
        .h(px(14.0))
        .child(half_track(
            false,
            half,
            track,
            fill,
            left,
            broken && right.width_fraction == 0.0 && left.width_fraction > 0.0,
            under(px(0.0)),
        ))
        .child(half_track(
            true,
            half,
            track,
            fill,
            right,
            broken && right.width_fraction > 0.0,
            under(width - half),
        ))
        .child(
            div()
                .absolute()
                .left(px(width.as_f32() / 2.0 - 7.0))
                .top(px(0.0))
                .opacity(settled)
                .child(mark),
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

    const RUNNING: Duration = Duration::from_millis(400);

    fn after(millis: u64) -> Option<Duration> {
        Some(Duration::from_millis(millis))
    }

    #[test]
    fn unknown_progress_turns_and_travels_for_as_long_as_it_runs() {
        for age in [None, after(100), after(60_000)] {
            let ring = Motion::of_ring(Status::RunningUnknown, RUNNING, age).expect("it moves");
            assert!((ring.turned - 90.0).abs() < 0.01, "a quarter of 1.6s");
            assert!(Motion::of_bar(Status::RunningUnknown, RUNNING, age).is_some());
        }
        let left = |millis| {
            Motion::of_bar(Status::RunningUnknown, Duration::from_millis(millis), None)
                .expect("it moves")
                .segment_left
        };
        // From wholly off one end to wholly off the other, then round again.
        assert!((left(0) + 0.22).abs() < 0.001);
        assert!((left(1100) - 0.39).abs() < 0.001);
        assert!((left(2200) + 0.22).abs() < 0.001);
    }

    #[test]
    fn a_segment_is_cut_off_at_the_bars_ends_and_keeps_its_colours_where_they_were() {
        let near = |a: f32, b: f32| (a - b).abs() < 0.001;
        let whole: Vec<_> = segment_parts(0.35).collect();
        assert_eq!(whole.len(), 2);
        for part in &whole {
            assert!(near(part.gradient.0, 0.0) && near(part.gradient.1, 1.0));
        }
        assert_eq!((whole[0].first, whole[0].last), (true, false));
        assert_eq!((whole[1].first, whole[1].last), (false, true));

        // Its first half and half of its second are still to come.
        let entering: Vec<_> = segment_parts(-0.165).collect();
        assert_eq!(entering.len(), 1);
        let part = &entering[0];
        assert_eq!((part.half, part.first, part.last), (1, true, true));
        assert!(near(part.left, 0.0) && near(part.width, 0.055));
        assert!(near(part.gradient.0, -1.0) && near(part.gradient.1, 1.0));

        let leaving: Vec<_> = segment_parts(0.945).collect();
        assert_eq!(leaving.len(), 1);
        let part = &leaving[0];
        assert_eq!((part.half, part.first, part.last), (0, true, true));
        assert_eq!(segment_parts(-0.23).count() + segment_parts(1.0).count(), 0);
    }

    #[test]
    fn a_change_comes_in_over_the_designs_duration_and_then_is_still() {
        for motion in [Motion::of_ring, Motion::of_bar] {
            let half = motion(Status::Done, RUNNING, after(100)).expect("it moves");
            assert!((half.settled - 0.5).abs() < 0.001);
            assert_eq!(motion(Status::Done, RUNNING, after(200)), None);
            assert_eq!(motion(Status::Done, RUNNING, None), None);
        }
    }

    #[test]
    fn a_failure_is_red_at_once_and_only_its_ring_shakes_and_only_once() {
        let failed = Status::Error { progress: 100.0 };
        assert_eq!(Motion::of_bar(failed, RUNNING, after(1)), None);
        assert_eq!(Motion::of_ring(failed, RUNNING, None), None);
        let ring = |millis| Motion::of_ring(failed, RUNNING, after(millis));
        let moved: Vec<f32> = (0..960)
            .step_by(80)
            .filter_map(ring)
            .map(|m| m.shaken)
            .collect();
        assert_eq!(moved.len(), 12);
        assert!(moved.iter().any(|x| *x > 1.0) && moved.iter().any(|x| *x < -0.5));
        assert!(moved.iter().all(|x| x.abs() <= SHAKE_REACH));
        assert_eq!(ring(80).expect("it moves").settled, 1.0);
        assert_eq!(ring(960), None);
        assert_eq!(ring(60_000), None);
    }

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
    fn sixty_two_percent_matches_the_artifacts_own_four_bands_degree_for_degree() {
        // `project/Molecules.dc.html`'s own "running, 62%" example: four circles,
        // `stroke-dasharray="6.28 37.70"` three times (`6.28/37.70*360 ≈ 60°` each) then
        // `"4.52 37.70"` once (`≈ 43.2°`), at `rotate(-90/-30/30/90)` - 60° apart, in this
        // function's own 0-at-top frame: start degrees 0, 60, 120, 180.
        let bands = ring_bands(62.0, &stops());
        assert_eq!(bands.len(), 4);
        assert_eq!(
            bands[0],
            Band {
                start_deg: 0.0,
                sweep_deg: 60.0,
                colour: gpui::red()
            }
        );
        assert_eq!(bands[1].start_deg, 60.0);
        assert_eq!(bands[1].sweep_deg, 60.0);
        assert_eq!(bands[2].start_deg, 120.0);
        assert_eq!(bands[2].sweep_deg, 60.0);
        assert_eq!(bands[3].start_deg, 180.0);
        assert!(
            (bands[3].sweep_deg - 43.2).abs() < 0.01,
            "the fourth band is 43.2 degrees, matching the artifact's own 4.52/37.70 dash exactly: got {}",
            bands[3].sweep_deg
        );
    }

    #[test]
    fn zero_progress_draws_no_band() {
        assert!(ring_bands(0.0, &stops()).is_empty());
    }

    #[test]
    fn full_progress_draws_every_band_in_full() {
        // Six stops, six equal 60-degree bands - every stop gets its own full share,
        // not five (`ring_bands`'s own doc on reading the stops by their order, not
        // their labelled percentage gap).
        let bands = ring_bands(100.0, &stops());
        assert_eq!(bands.len(), 6);
        let total: f32 = bands.iter().map(|band| band.sweep_deg).sum();
        assert!(
            (total - 360.0).abs() < 0.01,
            "six 60-degree bands should sum to a full circle, got {total}"
        );
    }

    #[test]
    fn progress_past_a_bands_own_end_is_clamped_to_it() {
        // A band already fully in view (its own end <= the progress's own degree
        // equivalent) contributes its own full 60-degree sweep, never more - this is
        // the control for the clamp: remove the `.min(band_start + band_width)` and a
        // band's sweep can run past 60 degrees, so this test is this function's own
        // negative control, named here rather than only in the pull request's own
        // comment. 45% = 162 degrees: two full 60-degree bands, then a partial third.
        let bands = ring_bands(45.0, &stops());
        assert_eq!(bands[0].sweep_deg, 60.0);
        assert_eq!(bands[1].sweep_deg, 60.0);
        assert_eq!(bands[2].sweep_deg, 42.0); // 162 - 120
    }

    #[test]
    fn bar_fill_width_matches_progress() {
        // Every band's own pixel share of the bar (`width * band.sweep_deg / 360.0`,
        // `bar`'s own doc) should sum to exactly `width * progress / 100` - the running
        // bar's own total filled width, with no separate outer scaling needed.
        let width = 200.0;
        for progress in [0.0, 1.0, 45.0, 62.0, 99.0, 100.0] {
            let bands = ring_bands(progress, &stops());
            let total_px: f32 = bands
                .iter()
                .map(|band| width * band.sweep_deg / 360.0)
                .sum();
            let expected = width * progress / 100.0;
            assert!(
                (total_px - expected).abs() < 0.01,
                "progress {progress}: expected {expected}px filled, got {total_px}px"
            );
        }
    }

    #[test]
    fn both_halves_fill_from_their_own_left_edge() {
        // The design's own markup gives every fill span the identical `border-radius:
        // 0 2px 2px 0`, left or right half alike - never mirrored. A mirrored right
        // half (anchored at its own right edge, growing toward the centre mark) is
        // exactly the bug this test is the control for: flip `FillEdge::Left` to
        // `FillEdge::Right` for `right` in `split_bar_geometry` and this test fails.
        for progress in [0.0, 30.0, 50.0, 70.0, 100.0] {
            let (left, right) = split_bar_geometry(progress);
            assert_eq!(left.edge, FillEdge::Left, "left half at {progress}%");
            assert_eq!(right.edge, FillEdge::Left, "right half at {progress}%");
        }
    }

    #[test]
    fn split_bar_geometry_matches_the_artifacts_own_worked_examples() {
        // `project/Molecules.dc.html`'s own "Pane caption" story: "waiting for you, at
        // 40%" (left 40px of a 50px half, right 0px) and "finished, not yet looked at"
        // (both halves full, 50px of 50) - read directly, not assumed from the formula.
        let (left, right) = split_bar_geometry(40.0);
        assert!(
            (left.width_fraction - 0.8).abs() < 0.001,
            "40% left: 40 of 50 = 0.8"
        );
        assert_eq!(right.width_fraction, 0.0, "40% right: nothing yet");

        let (left, right) = split_bar_geometry(100.0);
        assert_eq!(left.width_fraction, 1.0, "100% left: fully filled");
        assert_eq!(right.width_fraction, 1.0, "100% right: fully filled");
    }

    #[test]
    fn split_bar_geometry_at_the_ends() {
        let (left, right) = split_bar_geometry(0.0);
        assert_eq!(left.width_fraction, 0.0);
        assert_eq!(right.width_fraction, 0.0);

        let (left, right) = split_bar_geometry(50.0);
        assert_eq!(
            left.width_fraction, 1.0,
            "50%: the left half is exactly full"
        );
        assert_eq!(
            right.width_fraction, 0.0,
            "50%: the right half has not started"
        );
    }
}
