//! The keys that act on the app rather than being typed: the one place a key binding lives.
//! Every one holds Cmd, so none is taken from a program (`a-window-to-work-in` Q2).

use gpui::{Keystroke, Modifiers};

/// What a key asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Copy,
    Paste,
}

const COMMAND: Modifiers = Modifiers {
    control: false,
    alt: false,
    shift: false,
    platform: true,
    function: false,
};

/// The action `keystroke` is bound to, or `None` for a key that goes on to the program. The
/// modifiers must match exactly: Cmd-Shift-V is not Cmd-V.
pub(crate) fn action_for(keystroke: &Keystroke) -> Option<Action> {
    match (keystroke.modifiers, keystroke.key.as_str()) {
        (COMMAND, "c") => Some(Action::Copy),
        (COMMAND, "v") => Some(Action::Paste),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Keystroke, Modifiers};

    use super::{Action, COMMAND, action_for};

    const BINDINGS: [(&str, Modifiers, Action); 2] =
        [("c", COMMAND, Action::Copy), ("v", COMMAND, Action::Paste)];

    fn pressed(key: &str, modifiers: Modifiers) -> Option<Action> {
        action_for(&Keystroke {
            modifiers,
            key: key.to_owned(),
            key_char: None,
        })
    }

    #[test]
    fn every_binding_asks_for_its_own_action() {
        for (key, modifiers, action) in BINDINGS {
            assert_eq!(pressed(key, modifiers), Some(action), "{key} {modifiers:?}");
        }
    }

    /// Ctrl-C without Cmd is among these: that is the program's interrupt.
    #[test]
    fn no_binding_acts_without_cmd() {
        for (key, modifiers, _) in BINDINGS {
            let without = Modifiers {
                platform: false,
                ..modifiers
            };
            for control in [false, true] {
                let modifiers = Modifiers { control, ..without };
                assert_eq!(pressed(key, modifiers), None, "{key} {modifiers:?}");
            }
        }
    }

    #[test]
    fn a_binding_with_one_more_modifier_held_is_another_key() {
        for (key, modifiers, _) in BINDINGS {
            for extra in [
                Modifiers {
                    control: true,
                    ..modifiers
                },
                Modifiers {
                    alt: true,
                    ..modifiers
                },
                Modifiers {
                    shift: true,
                    ..modifiers
                },
                Modifiers {
                    function: true,
                    ..modifiers
                },
            ] {
                assert_eq!(pressed(key, extra), None, "{key} {extra:?}");
            }
        }
    }

    #[test]
    fn an_unlisted_cmd_key_does_nothing() {
        for key in ["t", "q", "left"] {
            assert_eq!(pressed(key, COMMAND), None, "Cmd-{key}");
        }
    }
}
