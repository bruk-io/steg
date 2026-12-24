//! The lines Increase Contrast draws, in a window that draws for real.

use gpui::{Bounds, Hsla, Pixels};

use super::*;
use crate::layout::pane_rectangles;
use crate::sessions;
use crate::window::pane_is_current;

/// A line round something: where, how wide and in what colour.
type Line = (Bounds<Pixels>, Pixels, Hsla);

impl Shown<'_> {
    fn increase_contrast(&mut self, on: bool) {
        self.with(|window, _, cx| {
            window.accessibility.increase_contrast = if on { || true } else { || false };
            cx.notify();
        });
    }

    fn lines(&mut self) -> Vec<Line> {
        self.with(|_, window, _| {
            let scale = window.scale_factor();
            let quads = window.painted_quads();
            let drawn = quads
                .iter()
                .filter(|quad| quad.border_widths.top.as_f32() > 0.0 && quad.border_color.a > 0.0);
            let line = |quad: &gpui::Quad| {
                let whole = |pixels: gpui::ScaledPixels| px(pixels.as_f32() / scale);
                let bounds = quad.bounds.map(whole);
                (bounds, whole(quad.border_widths.top), quad.border_color)
            };
            // GPUI may draw one line in parts, each with the bounds of the whole.
            let mut lines: Vec<Line> = Vec::new();
            for line in drawn.map(line) {
                if !lines.contains(&line) {
                    lines.push(line);
                }
            }
            lines
        })
    }

    /// How many surfaces have the thin line: no icon has one of its width and colour.
    fn thin_lines(&mut self) -> usize {
        let (quiet, _) = self.line_colours();
        let lines = self.lines().into_iter();
        lines
            .filter(|line| (line.1, line.2) == (px(1.0), quiet))
            .count()
    }

    /// The line round each of the two panes, the first of them first.
    fn round_the_panes(&mut self) -> [Option<(Pixels, Hsla)>; 2] {
        let lines = self.lines();
        let content = self.with(|_, window, _| tabs::pane_area(window.viewport_size()));
        let rectangles = pane_rectangles(&side_by_side(), content);
        [0, 1].map(|place| {
            let mut round = lines.iter().filter(|line| line.0 == rectangles[place].1);
            let found = round.next().map(|line| (line.1, line.2));
            assert_eq!(round.next(), None, "one line round a pane");
            found
        })
    }

    /// The theme's own two colours for a line: a surface's, and the current pane's.
    fn line_colours(&mut self) -> (Hsla, Hsla) {
        self.with(|window, _, _| {
            let attachment = attachment_of(&mut window.phase);
            let open = attachment.session_id;
            let session = attachment
                .sessions
                .iter()
                .find(|session| session.id == open);
            let theme = sessions::theme(window.macos, session.map(|session| session.colour));
            (theme.outline(), theme.session())
        })
    }
}

#[gpui::test]
fn without_it_nothing_has_a_line_round_it(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    assert_eq!(shown.round_the_panes(), [None, None]);
    shown.press("cmd-p", false);
    assert_eq!(shown.thin_lines(), 0);
}

#[gpui::test]
fn the_current_pane_has_the_thicker_line_in_the_sessions_colour(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.increase_contrast(true);
    let (quiet, session) = shown.line_colours();
    let (thin, thick) = (Some((px(1.0), quiet)), Some((px(2.0), session)));
    let current =
        shown.with(|window, _, _| current_pane_for_display(attachment_of(&mut window.phase)));
    let expected = if pane_is_current(pane(1), current) {
        [thick, thin]
    } else {
        [thin, thick]
    };
    assert_eq!(shown.round_the_panes(), expected);

    // Turned off, the next frame has none.
    shown.increase_contrast(false);
    assert_eq!(shown.round_the_panes(), [None, None]);
}

#[gpui::test]
fn the_palette_and_the_tabs_have_a_thin_line_and_no_pane_changes_size(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    let grid = |shown: &mut Shown<'_>| {
        shown.with(|window, _, _| {
            let attachment = attachment_of(&mut window.phase);
            let state = &attachment.panes[&pane(1)];
            (state.last_bounds.get(), state.declared_size.get())
        })
    };
    let before = grid(&mut shown);
    shown.increase_contrast(true);
    assert_eq!(grid(&mut shown), before);

    // The other pane, and the tabs' track.
    assert_eq!(shown.thin_lines(), 2);
    shown.press("cmd-p", false);
    assert_eq!(shown.thin_lines(), 3);
}
