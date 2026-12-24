//! The window's ground: the open session's colour, faintly, fading out from the top left corner
//! (`project/App.dc.html`, `ground`), and the two see-through fills that lie on it (`c.bg` and
//! `c.raised` there).

use gpui::{Background, Hsla, Pixels, Size};

use super::{Theme, WASH_LAYOUT, mix};

/// Where a gradient over a box runs, as GPUI is to be told it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Run {
    /// In degrees.
    angle: f32,
    from: f32,
    to: f32,
}

/// How far GPUI's angle is turned from the one that would make both parts of its direction equal.
/// It measures along the box's longer side only while that part is the larger, and a tie would be
/// settled by rounding. Over a whole window this moves the wash by less than a pixel.
const OFF_THE_TIE: f32 = 0.02;

/// CSS's `linear-gradient(135deg, a 0%, b 75%)` over a `size` box, for GPUI.
///
/// The two agree only in a square. CSS keeps the angle and stretches the line until the corners are
/// its ends. GPUI squashes the direction by the box's shape, then measures along its longer side.
/// So the angle that is squashed to 45 degrees is asked for, and the stops are moved to where CSS
/// has them.
fn run(size: Size<Pixels>) -> Run {
    let (width, height) = (
        f32::from(size.width).max(1.0),
        f32::from(size.height).max(1.0),
    );
    let longer = width.max(height);
    let turn = if width > height {
        -OFF_THE_TIE
    } else {
        OFF_THE_TIE
    };
    let share = |part: f32| 0.5 + (part - 0.5) * (width + height) / (longer * 2.0_f32.sqrt());
    Run {
        angle: WASH_LAYOUT.angle - 45.0 + width.atan2(height).to_degrees() + turn,
        from: share(0.0),
        to: share(WASH_LAYOUT.plain_from / 100.0),
    }
}

impl Theme {
    /// The ground at the window's top left corner, where the wash is strongest.
    pub fn ground_corner(&self) -> Hsla {
        mix(self.surface_ground(), self.wash, self.wash())
    }

    /// The ground of a window of this `size`.
    pub fn ground(&self, size: Size<Pixels>) -> Background {
        let run = run(size);
        gpui::linear_gradient(
            run.angle,
            gpui::linear_color_stop(self.ground_corner(), run.from),
            gpui::linear_color_stop(self.surface_ground(), run.to),
        )
    }

    /// What lies on the ground and is not active: a pane, a session chip. See-through, so it is
    /// painted once.
    pub fn fill_pane(&self) -> Hsla {
        gpui::white().opacity(self.wash_pane())
    }

    /// The active pane, the selected tab and buttons. See-through in dark, so it is painted once.
    pub fn fill_raised(&self) -> Hsla {
        gpui::white().opacity(self.wash_raised())
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Rgba, px, size};

    use super::*;
    use crate::foundations::{Appearance, hex_of, steg_dark, steg_light};

    /// Each session colour's name, and its dark and light forms (`project/App.dc.html`,
    /// `colours`).
    const COLOURS: [(&str, u32, u32); 5] = [
        ("violet", 0xa98cff, 0x7b5cf0),
        ("pink", 0xf277b5, 0xd6408c),
        ("orange", 0xff9950, 0xe0701a),
        ("blue", 0x6fb1ff, 0x2463c9),
        ("green", 0x6fd3a0, 0x14734a),
    ];

    fn themes() -> impl Iterator<Item = (&'static str, Theme)> {
        COLOURS.into_iter().flat_map(|(name, dark, light)| {
            [(Appearance::Dark, dark), (Appearance::Light, light)].map(|(appearance, session)| {
                let theme = Theme::new(
                    appearance,
                    gpui::rgb(session).into(),
                    gpui::rgb(dark).into(),
                );
                (name, theme)
            })
        })
    }

    /// `over` drawn on an opaque `under`.
    fn on(under: Hsla, over: Hsla) -> Hsla {
        mix(under, over.opacity(1.0 / over.a), over.a)
    }

    /// WCAG 2's contrast of two opaque colours.
    fn contrast(one: Hsla, other: Hsla) -> f32 {
        let luminance = |colour: Hsla| {
            let colour = Rgba::from(colour);
            let linear = |channel: f32| {
                if channel <= 0.040_45 {
                    channel / 12.92
                } else {
                    ((channel + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(colour.r) + 0.7152 * linear(colour.g) + 0.0722 * linear(colour.b)
        };
        let (one, other) = (luminance(one), luminance(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    /// The corners are what the design's own `mix` gives.
    #[test]
    fn the_corner_is_the_dark_form_mixed_into_the_ground() {
        let expected = [
            ("violet", "#2d2640", "#dbd1f2"),
            ("pink", "#3c2231", "#f1cbdc"),
            ("orange", "#3e291d", "#f5d5bd"),
            ("blue", "#212e40", "#cadcf2"),
            ("green", "#21352d", "#cae7d5"),
        ];
        for ((name, theme), corner) in
            themes().zip(expected.iter().flat_map(|(_, dark, light)| [*dark, *light]))
        {
            assert_eq!(hex_of(theme.ground_corner()), corner, "{name}");
        }
    }

    #[test]
    fn the_fills_are_white_and_let_the_ground_through_but_for_the_active_one_in_light() {
        for (name, theme) in themes() {
            let expected = match theme.appearance() {
                Appearance::Dark => (0.04, 0.1),
                Appearance::Light => (0.5, 1.0),
            };
            let (pane, raised) = (theme.fill_pane(), theme.fill_raised());
            assert_eq!((pane.a, raised.a), expected, "{name}");
            assert_eq!((pane.l, raised.l), (1.0, 1.0), "{name}");
        }
    }

    #[test]
    fn text_can_be_read_where_the_wash_is_strongest() {
        for (name, theme) in themes() {
            let corner = theme.ground_corner();
            let terminal = match theme.appearance() {
                Appearance::Dark => steg_dark(theme.session()),
                Appearance::Light => steg_light(theme.session()),
            };
            let grounds = [
                corner,
                on(corner, theme.fill_pane()),
                on(corner, theme.fill_raised()),
            ];
            for ground in grounds {
                for (text, least) in [
                    (terminal.fg, 7.0),
                    (theme.text_secondary(), 4.3),
                    (theme.text_muted(), 2.9),
                ] {
                    let contrast = contrast(text, ground);
                    let appearance = theme.appearance();
                    assert!(
                        contrast >= least,
                        "{name} {appearance:?}: {} on {} is {contrast}",
                        hex_of(text),
                        hex_of(ground)
                    );
                }
            }
        }
    }

    /// How far along the gradient a point is, worked out as GPUI's shader does (`fill_color`).
    fn drawn(run: Run, (width, height): (f32, f32), (x, y): (f32, f32)) -> f32 {
        let radians = (run.angle - 90.0).to_radians();
        let mut direction = (radians.cos(), radians.sin());
        if width > height {
            direction.1 *= height / width;
        } else {
            direction.0 *= width / height;
        }
        let along = (x - width / 2.0) * direction.0 + (y - height / 2.0) * direction.1;
        let along = along / direction.0.hypot(direction.1);
        let part = if direction.0.abs() > direction.1.abs() {
            (along + width / 2.0) / width
        } else {
            (along + height / 2.0) / height
        };
        ((part - run.from) / (run.to - run.from)).clamp(0.0, 1.0)
    }

    /// The same, as CSS defines it for `135deg` and stops at 0% and 75%.
    fn designed((width, height): (f32, f32), (x, y): (f32, f32)) -> f32 {
        ((x + y) / (width + height) / 0.75).clamp(0.0, 1.0)
    }

    #[test]
    fn the_wash_runs_as_css_draws_it_whatever_the_windows_shape() {
        for (width, height) in [
            (1440.0, 900.0),
            (900.0, 600.0),
            (500.0, 1200.0),
            (800.0, 800.0),
        ] {
            let run = run(size(px(width), px(height)));
            for across in [0.0, 0.2, 0.5, 0.8, 1.0] {
                for down in [0.0, 0.3, 0.6, 1.0] {
                    let point = (width * across, height * down);
                    let drawn = drawn(run, (width, height), point);
                    let designed = designed((width, height), point);
                    assert!(
                        (drawn - designed).abs() < 0.002,
                        "{width}x{height} at {point:?}: {drawn}, not {designed}"
                    );
                }
            }
        }
    }
}
