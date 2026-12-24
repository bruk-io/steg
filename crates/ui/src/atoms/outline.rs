//! The line round a surface while macOS's Increase Contrast is on (`project/Tokens.dc.html`,
//! "Rules: accessibility"): "each surface gains a 1px outline and the active pane a 2px outline in
//! the session colour." With it off there is none: "Nothing is separated by a line."

use gpui::{IntoElement, Pixels, div, prelude::*, px};

use crate::foundations::Theme;

/// What an outline goes round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Around {
    Surface,
    /// The one surface that has the keyboard.
    Active,
}

/// Draws the outline of a surface whose corners are `radius`, as the last child of the surface,
/// so that it is over what the surface holds. It is inside the surface's edge and takes no room,
/// so nothing moves when it comes, goes or changes width. It listens to nothing.
pub fn render(around: Around, radius: Pixels, theme: &Theme) -> Option<impl IntoElement> {
    let (width, colour) = match around {
        Around::Surface => (px(1.0), theme.outline()),
        Around::Active => (px(2.0), theme.session()),
    };
    theme.has_outlines().then(|| {
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .rounded(radius)
            .border(width)
            .border_color(colour)
    })
}
