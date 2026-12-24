//! Tooltip (`project/Atoms.dc.html`, card 08): "The word for an icon, shown when the pointer
//! rests on it." Only the words and how far they have faded: when it is shown and where are the
//! caller's. It listens to nothing, so what is under it gets the pointer.

use std::time::Duration;

use gpui::{IntoElement, Pixels, SharedString, div, prelude::*, px, relative};

use crate::atoms::fill;
use crate::atoms::outline::{self, Around};
use crate::foundations::{self, Theme};

/// Between it and its icon (the card: `.lv-tipwrap{... gap:10px}`).
pub const GAP: Pixels = px(10.0);

/// How long the pointer rests before it is shown (`transition-delay:500ms`; "Appears after half a
/// second").
pub const DELAY: Duration = Duration::from_millis(500);

/// How long it takes to fade in, and out (`transition:opacity 120ms`).
pub const FADE: Duration = Duration::from_millis(120);

/// How far a fade has come once `passed` of it has gone by, from 0 to 1. The card names no curve,
/// so it is the one a fill fades by.
#[must_use]
pub fn faded(passed: Duration) -> f32 {
    if passed >= FADE {
        1.0
    } else {
        fill::ease(passed.div_duration_f32(FADE))
    }
}

/// Draws `text`, the name and then two spaces and the shortcut if there is one (the card:
/// `padding:4px 8px;border-radius:8px;background:var(--over);font-size:12px`, on a page whose
/// lines are 1.4 high).
pub fn render(text: impl Into<SharedString>, opacity: f32, theme: &Theme) -> impl IntoElement {
    div()
        .flex_none()
        .px(px(8.0))
        .py(px(4.0))
        .rounded(foundations::RADIUS_INNER)
        .bg(theme.surface_overlay())
        .text_size(foundations::UI_SMALL)
        .line_height(relative(1.4))
        .text_color(theme.text())
        .whitespace_nowrap()
        .opacity(opacity)
        .child(text.into())
        .children(outline::render(
            Around::Surface,
            foundations::RADIUS_INNER,
            theme,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fade_is_over_after_120ms_and_not_before() {
        assert!(faded(Duration::ZERO) < 0.001);
        let nearly = faded(Duration::from_millis(119));
        assert!(nearly > 0.9 && nearly < 1.0, "{nearly}");
        assert!((faded(Duration::from_millis(120)) - 1.0).abs() < f32::EPSILON);
    }
}
