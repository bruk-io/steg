//! What Option with a printable key sends to a pane, as the `option-key` setting says
//! (`type-as-in-any-mac-terminal` R2, R4, R6). In a window that draws and dispatches for real. The
//! text is handed to the input handler by GPUI's test window: that macOS composes it is not shown.

use super::*;

fn option_key_is(shown: &mut Shown<'_>, value: &str) {
    shown.event(TreeEvent::SettingChanged {
        name: "option-key".to_owned(),
        value: value.to_owned(),
    });
}

#[gpui::test]
fn under_characters_the_text_of_an_option_key_is_sent_once_with_no_escape(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    assert!(
        shown.is_passed_on("alt-3->#", false),
        "left to the input method"
    );
    shown.assert_nothing_reached_a_pane();
    for is_held in [false, true] {
        shown.press("alt-3->#", is_held);
        assert_eq!(shown.reached(), [(7, "#".to_owned())], "held {is_held}");
    }
}

#[gpui::test]
fn a_change_while_attached_changes_what_the_next_key_sends(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    for (value, expected) in [("alt", "\x1bb"), ("characters", "\u{222b}")] {
        option_key_is(&mut shown, value);
        shown.press("alt-b->\u{222b}", false);
        assert_eq!(shown.reached(), [(7, expected.to_owned())], "{value}");
    }
}
