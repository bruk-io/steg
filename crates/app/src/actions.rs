//! The keys that act on the app rather than being typed: the one place a key binding lives.
//! Every one holds Cmd, so none is taken from a program (`a-window-to-work-in` Q2).

use gpui::{Keystroke, Modifiers};
use steg_sdk::Direction;

/// What a key asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Copy,
    Paste,
    Pane(PaneAction),
    Tab(TabAction),
    Session(SessionAction),
    /// Open a tab. Like a split, once for a press however long it is held.
    NewTab,
    /// Make a session and show it. Also once for a press.
    NewSession,
}

/// Which of the session's tabs a key asks for. None repeats while its key is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TabAction {
    /// The tab at this place in the bar, counting from zero. Past the last one, none.
    At(usize),
    /// The tab before the shown one, or the last from the first.
    Previous,
    /// The tab after the shown one, or the first from the last.
    Next,
}

/// Which of the server's sessions a key asks for, in the server's order and round at the ends.
/// Neither repeats while its key is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SessionAction {
    Previous,
    Next,
}

/// What a key asks of the current pane, or a button in a caption of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PaneAction {
    /// Open a pane on this side of it.
    Split(Direction),
    Close,
    /// Move to the pane on this side of it, or round to the far edge when there is none.
    Focus(Direction),
}

impl PaneAction {
    /// Whether holding the key down does it again. Only a move does: a key held a moment too
    /// long must not close several panes, or fill the tab with new ones.
    pub(crate) fn repeats(self) -> bool {
        match self {
            Self::Focus(_) => true,
            Self::Split(_) | Self::Close => false,
        }
    }
}

const COMMAND: Modifiers = Modifiers {
    control: false,
    alt: false,
    shift: false,
    platform: true,
    function: false,
};

const COMMAND_SHIFT: Modifiers = Modifiers {
    shift: true,
    ..COMMAND
};

const COMMAND_OPTION: Modifiers = Modifiers {
    alt: true,
    ..COMMAND
};

const COMMAND_CONTROL: Modifiers = Modifiers {
    control: true,
    ..COMMAND
};

/// The action `keystroke` is bound to, or `None` for a key that goes on to the program. The
/// modifiers must match exactly: Cmd-Shift-V is not Cmd-V.
pub(crate) fn action_for(keystroke: &Keystroke) -> Option<Action> {
    match (keystroke.modifiers, keystroke.key.as_str()) {
        (COMMAND, "c") => Some(Action::Copy),
        (COMMAND, "1") => Some(Action::Tab(TabAction::At(0))),
        (COMMAND, "2") => Some(Action::Tab(TabAction::At(1))),
        (COMMAND, "3") => Some(Action::Tab(TabAction::At(2))),
        (COMMAND, "4") => Some(Action::Tab(TabAction::At(3))),
        (COMMAND, "5") => Some(Action::Tab(TabAction::At(4))),
        (COMMAND, "6") => Some(Action::Tab(TabAction::At(5))),
        (COMMAND, "7") => Some(Action::Tab(TabAction::At(6))),
        (COMMAND, "8") => Some(Action::Tab(TabAction::At(7))),
        (COMMAND, "9") => Some(Action::Tab(TabAction::At(8))),
        // Cmd-Shift-[ and Cmd-Shift-]: macOS gives the shifted character, with shift already
        // taken up in it.
        (COMMAND, "{") => Some(Action::Tab(TabAction::Previous)),
        (COMMAND, "}") => Some(Action::Tab(TabAction::Next)),
        (COMMAND, "t") => Some(Action::NewTab),
        (COMMAND, "n") => Some(Action::NewSession),
        (COMMAND, "v") => Some(Action::Paste),
        (COMMAND, "d") => Some(Action::Pane(PaneAction::Split(Direction::Right))),
        (COMMAND_SHIFT, "d") => Some(Action::Pane(PaneAction::Split(Direction::Down))),
        (COMMAND, "w") => Some(Action::Pane(PaneAction::Close)),
        (COMMAND_OPTION, "left") => Some(Action::Pane(PaneAction::Focus(Direction::Left))),
        (COMMAND_OPTION, "right") => Some(Action::Pane(PaneAction::Focus(Direction::Right))),
        (COMMAND_OPTION, "up") => Some(Action::Pane(PaneAction::Focus(Direction::Up))),
        (COMMAND_OPTION, "down") => Some(Action::Pane(PaneAction::Focus(Direction::Down))),
        (COMMAND_CONTROL, "up") => Some(Action::Session(SessionAction::Previous)),
        (COMMAND_CONTROL, "down") => Some(Action::Session(SessionAction::Next)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Keystroke, Modifiers};
    use steg_sdk::Direction;

    use super::{
        Action, COMMAND, COMMAND_CONTROL, COMMAND_OPTION, COMMAND_SHIFT, PaneAction, SessionAction,
        TabAction, action_for,
    };

    const BINDINGS: [(&str, Modifiers, Action); 17] = [
        (
            "up",
            COMMAND_CONTROL,
            Action::Session(SessionAction::Previous),
        ),
        (
            "down",
            COMMAND_CONTROL,
            Action::Session(SessionAction::Next),
        ),
        ("1", COMMAND, Action::Tab(TabAction::At(0))),
        ("9", COMMAND, Action::Tab(TabAction::At(8))),
        ("{", COMMAND, Action::Tab(TabAction::Previous)),
        ("}", COMMAND, Action::Tab(TabAction::Next)),
        ("t", COMMAND, Action::NewTab),
        ("n", COMMAND, Action::NewSession),
        ("c", COMMAND, Action::Copy),
        ("v", COMMAND, Action::Paste),
        (
            "d",
            COMMAND,
            Action::Pane(PaneAction::Split(Direction::Right)),
        ),
        (
            "d",
            COMMAND_SHIFT,
            Action::Pane(PaneAction::Split(Direction::Down)),
        ),
        ("w", COMMAND, Action::Pane(PaneAction::Close)),
        (
            "left",
            COMMAND_OPTION,
            Action::Pane(PaneAction::Focus(Direction::Left)),
        ),
        (
            "right",
            COMMAND_OPTION,
            Action::Pane(PaneAction::Focus(Direction::Right)),
        ),
        (
            "up",
            COMMAND_OPTION,
            Action::Pane(PaneAction::Focus(Direction::Up)),
        ),
        (
            "down",
            COMMAND_OPTION,
            Action::Pane(PaneAction::Focus(Direction::Down)),
        ),
    ];

    fn pressed(key: &str, modifiers: Modifiers) -> Option<Action> {
        action_for(&Keystroke {
            modifiers,
            key: key.to_owned(),
            key_char: None,
        })
    }

    #[test]
    fn each_digit_asks_for_the_tab_at_its_place() {
        for place in 0..9 {
            let digit = (place + 1).to_string();
            let asked = Some(Action::Tab(TabAction::At(place)));
            assert_eq!(pressed(&digit, COMMAND), asked, "Cmd-{digit}");
        }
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

    /// The one exception is Cmd-Shift-D, a binding of its own.
    #[test]
    fn a_binding_with_one_more_modifier_held_is_another_key() {
        let split_down = Action::Pane(PaneAction::Split(Direction::Down));
        for (key, modifiers, _) in BINDINGS {
            let held = |modifiers| pressed(key, modifiers);
            if !modifiers.control {
                let with_control = Modifiers {
                    control: true,
                    ..modifiers
                };
                assert_eq!(held(with_control), None, "{key} {with_control:?}");
            }
            let with_function = Modifiers {
                function: true,
                ..modifiers
            };
            assert_eq!(held(with_function), None, "{key} {with_function:?}");
            if !modifiers.alt {
                let with_option = Modifiers {
                    alt: true,
                    ..modifiers
                };
                assert_eq!(held(with_option), None, "{key} {with_option:?}");
            }
            if !modifiers.shift {
                let with_shift = Modifiers {
                    shift: true,
                    ..modifiers
                };
                let expected = (key == "d").then_some(split_down);
                assert_eq!(held(with_shift), expected, "{key} {with_shift:?}");
            }
        }
    }

    /// The bracket itself never arrives with shift held, so a binding on it would never fire.
    #[test]
    fn the_unshifted_bracket_is_not_bound() {
        assert_eq!(pressed("[", COMMAND_SHIFT), None);
        assert_eq!(pressed("]", COMMAND_SHIFT), None);
    }

    #[test]
    fn an_unlisted_cmd_key_does_nothing() {
        for key in ["k", "q", "left"] {
            assert_eq!(pressed(key, COMMAND), None, "Cmd-{key}");
        }
    }
}
