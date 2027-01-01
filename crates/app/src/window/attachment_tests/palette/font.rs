//! The window following the server's font settings
//! (`choose-the-terminal-font-and-text-size` R4). In a window that draws for real, over a server
//! that answers only when it is told to.

use gpui::{Pixels, px};

use super::*;

impl Shown<'_> {
    fn setting_is(&mut self, name: &str, value: &str) {
        self.event(TreeEvent::SettingChanged {
            name: name.to_owned(),
            value: value.to_owned(),
        });
    }

    /// The text size and line height the window and each of its panes draw with.
    fn drawn_with(&mut self) -> (Pixels, Pixels) {
        self.with(|window, _, _| {
            let attachment = attachment_of(&mut window.phase);
            let whole = &attachment.metrics;
            for state in attachment.panes.values() {
                assert_eq!(state.metrics.font_size, whole.font_size);
                assert_eq!(state.metrics.line_height, whole.line_height);
                assert_eq!(state.metrics.cell_width, whole.cell_width);
            }
            (whole.font_size, whole.line_height)
        })
    }
}

#[gpui::test]
fn setting_changed_changes_what_an_open_window_draws_with(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.setting_is("font-size", "18");
    assert_eq!(shown.drawn_with(), (px(18.0), px(28.0)));
    shown.setting_is("line-height", "40");
    assert_eq!(shown.drawn_with(), (px(18.0), px(40.0)));
    shown.setting_is("line-height", "auto");
    // `unset` sends the default.
    shown.setting_is("font-size", "13");
    assert_eq!(shown.drawn_with(), (px(13.0), px(20.0)));
}
