//! What Option with a printable key sends to a pane, as the `option-key` setting says
//! (`type-as-in-any-mac-terminal` R2, R4, R6). In a window that draws and dispatches for real. The
//! text is handed to the input handler by GPUI's test window: that macOS composes it is not shown.
//! Also the palette's step for a setting, for this one and for `cursor-animation` (R7).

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

/// A setting's row and step: what is typed to find the row, the step's title, its setting, and
/// the value the second row sets.
type Step = (&'static str, &'static str, &'static str, &'static str);

const STEPS: [Step; 2] = [
    (
        "Settings: Option key",
        "Settings: Option key",
        "option-key",
        "alt",
    ),
    (
        "Settings: Cursor animation",
        "Settings: Cursor animation",
        "cursor-animation",
        "off",
    ),
];

impl Shown<'_> {
    fn open_step(&mut self, row: &str) {
        self.press("cmd-shift-p", false);
        self.commit(row);
        self.press("enter", false);
        self.let_go("enter");
    }

    fn step_shown(&mut self) -> Option<(String, usize)> {
        self.with(|window, _, _| window.phase.palette()?.shown())
    }

    fn set_calls(&mut self) -> Vec<Map<String, Value>> {
        self.with(|window, _, _| mark(&mut window.phase));
        let mut sent = Vec::new();
        loop {
            match self.server.next() {
                Sent::Call(method, params) if method == "setting.set" => sent.push(params),
                Sent::Call(..) => {}
                Sent::Typed { .. } => return sent,
            }
        }
    }

    fn answer_set(&mut self, response: Response) {
        let event = self.server.answered("setting.set", response);
        self.with(|window, _, cx| {
            window.handle_client_event(event, cx);
        });
    }
}

#[gpui::test]
fn each_choice_at_a_settings_step_is_sent_and_the_answer_closes_it(cx: &mut TestAppContext) {
    for (row, title, name, second) in STEPS {
        let first = if name == "option-key" {
            "characters"
        } else {
            "on"
        };
        for (downs, value) in [(0, first), (1, second)] {
            let mut shown = Shown::new(cx);
            shown.set_calls();
            shown.open_step(row);
            assert_eq!(shown.step_shown(), Some((title.to_owned(), 2)));
            for _ in 0..downs {
                shown.press("down", false);
            }
            shown.press("enter", false);
            let expected = Map::from_iter([
                ("target".to_owned(), json!(name)),
                ("value".to_owned(), json!(value)),
            ]);
            assert_eq!(shown.set_calls(), [expected], "{name}");
            assert_eq!(shown.step_shown(), None, "it waits");
            shown.answer_set(done());
            assert!(shown.with(|window, _, _| !is_open(&window.phase)), "{name}");
        }
    }
}

#[gpui::test]
fn a_refused_value_is_said_and_leaves_the_step_open(cx: &mut TestAppContext) {
    for (row, title, ..) in STEPS {
        for refusal in [refused, gone] {
            let mut shown = Shown::new(cx);
            shown.set_calls();
            shown.open_step(row);
            shown.press("enter", false);
            assert_eq!(shown.set_calls().len(), 1);
            shown.answer_set(refusal());
            assert_eq!(shown.step_shown(), Some((title.to_owned(), 2)));
        }
    }
}
