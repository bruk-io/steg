//! macOS's own close, minimise and zoom buttons, at the left of the strip.

use gpui::{Pixels, Point, point, px};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSWindowButton};
use steg_ui::foundations;

/// How far in the first light is (`App.dc.html`'s top bar, `padding: 0 14px`).
const LEFT: Pixels = px(14.0);

/// How high a button is taken to be until the window has one to ask.
const USUAL_HEIGHT: Pixels = px(16.0);

/// Where the lights go when the window opens.
pub(crate) fn first_position() -> Point<Pixels> {
    centred(USUAL_HEIGHT)
}

/// Where they go once a window is open, from the height macOS gave its close button. `None` when
/// there is no such button.
pub(crate) fn measured_position() -> Option<Point<Pixels>> {
    let windows = NSApplication::sharedApplication(MainThreadMarker::new()?).windows();
    let button = windows
        .iter()
        .find_map(|window| window.standardWindowButton(NSWindowButton::CloseButton))?;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a button's height in points, a small number"
    )]
    let height = button.frame().size.height as f32;
    Some(centred(px(height)))
}

fn centred(height: Pixels) -> Point<Pixels> {
    point(LEFT, (foundations::NAV_TOP.height - height) / 2.0)
}

#[cfg(test)]
mod tests {
    use gpui::{point, px};

    use super::{centred, first_position};

    #[test]
    fn the_lights_are_centred_on_the_strip_whatever_their_height() {
        assert_eq!(first_position(), point(px(14.0), px(12.0)));
        assert_eq!(centred(px(14.0)), point(px(14.0), px(13.0)));
    }
}
