//! The lines Increase Contrast draws, in a window that draws for real.

use gpui::{Bounds, Hsla, Pixels};
use steg_ui::foundations;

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

    /// How many thin lines there are in the bar as high as a chip that are not the track's, which
    /// comes first.
    fn lines_round_a_chip(&mut self) -> usize {
        let (quiet, _) = self.line_colours();
        let bar = self.lines().into_iter().filter(|line| {
            (line.1, line.2) == (px(1.0), quiet) && line.0.bottom() <= foundations::NAV_TOP.height
        });
        bar.filter(|line| line.0.size.height == px(34.0))
            .count()
            .saturating_sub(1)
    }

    /// The line round each of the two panes, the first of them first.
    fn round_the_panes(&mut self) -> [Option<(Pixels, Hsla)>; 2] {
        let lines = self.lines();
        let content = self.with(|_, window, _| {
            tabs::pane_area(window.viewport_size(), crate::bar_setting::BarPosition::Top)
        });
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

    // The other pane, the tabs' track and the other session's chip.
    assert_eq!(shown.thin_lines(), 3);
    shown.press("cmd-p", false);
    assert_eq!(shown.thin_lines(), 4);
}

/// `project/App.dc.html`, line 123: a chip is a filled shape on the ground, as a pane is, with
/// corners of 10px.
#[gpui::test]
fn a_session_chip_has_a_thin_line_round_it(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    assert_eq!(shown.lines_round_a_chip(), 0);
    shown.increase_contrast(true);
    assert_eq!(shown.lines_round_a_chip(), 1);
}

/// `project/App.dc.html`, `{{pal.on}}`, whose text is 1.4 high (line 16), with two labels,
/// "Needs you" and "Recent", over their rows.
#[gpui::test]
fn the_palette_is_as_high_as_the_design_has_it(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.increase_contrast(true);
    shown.press("cmd-p", false);
    let server = &mut shown.server;
    shown.window.update(shown.cx, |window, cx| {
        read_palette(&mut window.phase, server);
        cx.notify();
    });
    shown.cx.run_until_parked();
    let rows = shown.with(|window, _, _| window.phase.palette().expect("it is open").row_count());
    assert!(rows > 0);
    let lines = shown.lines().into_iter();
    let palette = lines
        .map(|line| line.0.size)
        .find(|size| size.width == px(640.0))
        .expect("it has a line round it");
    let rows = f32::from(u16::try_from(rows).expect("a few"));
    let input = 16.0 + 15.0 * 1.4 + 10.0;
    let label = 8.0 + 11.0 * 1.4 + 4.0;
    // Each item, and the 2px between one and the next.
    let list = 6.0 + label * 2.0 + rows * 40.0 + (rows + 1.0) * 2.0 + 6.0;
    let footer = 6.0 + 12.0 * 1.4 + 12.0;
    let wanted = input + list + footer;
    // A line of text is a whole number of pixels high.
    let off = palette.height.as_f32() - wanted;
    assert!(off.abs() <= 1.5, "{off} from {wanted}, with {rows} rows");
}
