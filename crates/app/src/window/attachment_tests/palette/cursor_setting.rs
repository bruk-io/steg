//! The window following the server's `cursor-animation` setting, as far as the pane's own wake for
//! the next frame of the dissolve.

use super::*;

impl Shown<'_> {
    fn cursor_animation_is(&mut self, value: &str) {
        self.event(TreeEvent::SettingChanged {
            name: "cursor-animation".to_owned(),
            value: value.to_owned(),
        });
    }

    /// Whether the current pane's cursor is dissolving, once a frame has been drawn.
    fn is_dissolving(&mut self) -> bool {
        self.with(|_, window, _| window.activate_window());
        self.with(|_, window, _| window.refresh());
        self.with(|window, _, _| {
            let current = current_pane_for_display(attachment_of(&mut window.phase));
            let pane = &attachment_of(&mut window.phase).panes[&current];
            pane.cursor_fade.borrow().is_waking()
        })
    }
}

#[gpui::test]
fn turning_the_setting_off_stops_the_dissolve_and_on_starts_it_again(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    // The harness turns Reduce Motion on, which would still the cursor by itself.
    shown.with(|window, _, _| window.accessibility.reduce_motion = || false);
    assert!(shown.is_dissolving());
    for _ in 0..2 {
        shown.cursor_animation_is("off");
        assert!(!shown.is_dissolving());
    }
    shown.cursor_animation_is("sepia");
    assert!(!shown.is_dissolving(), "a value not known changes nothing");
    shown.cursor_animation_is("on");
    assert!(shown.is_dissolving());
}
