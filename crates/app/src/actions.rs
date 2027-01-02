//! What a person can ask of the app rather than type: the one table of actions, which the keyboard
//! and the palette both read. Every key in it holds Cmd, so none is taken from a
//! program (`a-window-to-work-in` Q2). Quitting is not here: it must work with no window open,
//! so it is the app's own (`application.rs`).

use gpui::{Keystroke, Modifiers};
use steg_sdk::Direction;
use steg_ui::foundations::Appearance;

use crate::bar_setting::BarPosition;

/// What a key, or a row of the palette, asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Copy,
    Paste,
    /// Open the field that finds text in the current pane, or empty an open one.
    Find,
    /// Move the current pane's view through its history.
    Scroll(ScrollAction),
    Pane(PaneAction),
    Tab(TabAction),
    Session(SessionAction),
    /// Change the size of the terminal's text, which is the server's `font-size`.
    TextSize(SizeAction),
    /// Open a tab. Like a split, once for a press however long it is held.
    NewTab,
    /// Close the shown tab, as its own close button does.
    CloseTab,
    /// Open the field that renames the shown tab.
    RenameTab,
    /// Make a session and show it. Also once for a press.
    NewSession,
    /// Ask which colour the open session is to have.
    SetSessionColour,
    /// Open the field that renames the open session.
    RenameSession,
    /// Ask whether to end the open session.
    EndSession,
    /// Ask whether the window is to be dark, light or the same as macOS.
    SetTheme,
    /// Ask how many lines of history a new pane is to keep.
    SetScrollback,
    /// Asks whether programs may copy to the clipboard.
    SetProgramClipboard,
    /// Ask which terminal theme light windows, or dark ones, are to have.
    SetTerminalTheme(Appearance),
    /// Ask whether Option types characters or acts as Alt.
    SetOptionKey,
    /// Ask whether an idle cursor dissolves.
    SetCursorAnimation,
    /// Move the bar of every window to this position.
    MoveBar(BarPosition),
    /// Ask whether the bar is along the top or down the side.
    SetBarPosition,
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

/// What a key asks of the text size. Each repeats while its key is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SizeAction {
    /// One pixel larger.
    Larger,
    /// One pixel smaller.
    Smaller,
    /// The config file's size, or steg's own.
    Default,
}

/// Which of the server's sessions a key asks for, in the server's order and round at the ends.
/// Neither repeats while its key is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SessionAction {
    Previous,
    Next,
}

/// Where a key moves the current pane's view. A page key repeats while it is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScrollAction {
    /// Back by as many rows as the pane shows.
    PageUp,
    /// Forward by as many, following the live screen on reaching it.
    PageDown,
    /// The oldest row the pane keeps, at the top of the view.
    Top,
    /// The live screen.
    Bottom,
}

/// What a key asks of the current pane, or a button in a caption of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PaneAction {
    /// Open a pane on this side of it.
    Split(Direction),
    Close,
    /// Fill the tab with it, or, while a pane fills the tab, restore the split.
    Fill,
    /// Move to the pane on this side of it, or round to the far edge when there is none.
    Focus(Direction),
    /// Move a border of it one cell this way.
    MoveBorder(Direction),
    /// Exchange places with the pane on this side of it. With none there, nothing.
    Swap(Direction),
}

impl PaneAction {
    /// Whether holding the key down does it again. Only a move does, of the keyboard or of a
    /// border: a key held a moment too
    /// long must not close several panes, or fill the tab with new ones.
    pub(crate) fn repeats(self) -> bool {
        match self {
            Self::Focus(_) | Self::MoveBorder(_) => true,
            Self::Split(_) | Self::Close | Self::Fill | Self::Swap(_) => false,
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

/// An action, the key it is bound to, and its title in the palette.
#[derive(Debug)]
pub(crate) struct Entry {
    /// `None` for one that only the palette, or it and a button, do.
    key: Option<(Modifiers, &'static str)>,
    pub(crate) action: Action,
    /// What it acts on, then what it does. `None` keeps it out of the palette.
    pub(crate) title: Option<&'static str>,
}

const fn listed(
    modifiers: Modifiers,
    key: &'static str,
    action: Action,
    title: &'static str,
) -> Entry {
    Entry {
        key: Some((modifiers, key)),
        action,
        title: Some(title),
    }
}

/// Cmd-+, a second key of "Text: Larger" and not an action of its own.
const fn plus(modifiers: Modifiers, key: &'static str) -> Entry {
    Entry {
        key: Some((modifiers, key)),
        action: Action::TextSize(SizeAction::Larger),
        title: None,
    }
}

/// Cmd and a digit, for the tab at `place`. The palette lists panes for that (R36).
const fn digit(key: &'static str, place: usize) -> Entry {
    Entry {
        key: Some((COMMAND, key)),
        action: Action::Tab(TabAction::At(place)),
        title: None,
    }
}

/// Every action, in the palette's order.
#[rustfmt::skip]
pub(crate) static TABLE: [Entry; 60] = [
    listed(COMMAND, "d", Action::Pane(PaneAction::Split(Direction::Right)), "Pane: Split right"),
    listed(COMMAND_SHIFT, "d", Action::Pane(PaneAction::Split(Direction::Down)), "Pane: Split down"),
    Entry { key: None, action: Action::Pane(PaneAction::Split(Direction::Left)), title: Some("Pane: Split left") },
    Entry { key: None, action: Action::Pane(PaneAction::Split(Direction::Up)), title: Some("Pane: Split up") },
    Entry { key: None, action: Action::Pane(PaneAction::Fill), title: Some("Pane: Fill the tab") },
    listed(COMMAND, "w", Action::Pane(PaneAction::Close), "Pane: Close"),
    listed(COMMAND_OPTION, "left", Action::Pane(PaneAction::Focus(Direction::Left)), "Pane: Go left"),
    listed(COMMAND_OPTION, "right", Action::Pane(PaneAction::Focus(Direction::Right)), "Pane: Go right"),
    listed(COMMAND_OPTION, "up", Action::Pane(PaneAction::Focus(Direction::Up)), "Pane: Go up"),
    listed(COMMAND_OPTION, "down", Action::Pane(PaneAction::Focus(Direction::Down)), "Pane: Go down"),
    Entry { key: None, action: Action::Pane(PaneAction::MoveBorder(Direction::Left)), title: Some("Pane: Move border left") },
    Entry { key: None, action: Action::Pane(PaneAction::MoveBorder(Direction::Right)), title: Some("Pane: Move border right") },
    Entry { key: None, action: Action::Pane(PaneAction::MoveBorder(Direction::Up)), title: Some("Pane: Move border up") },
    Entry { key: None, action: Action::Pane(PaneAction::MoveBorder(Direction::Down)), title: Some("Pane: Move border down") },
    Entry { key: None, action: Action::Pane(PaneAction::Swap(Direction::Left)), title: Some("Pane: Swap left") },
    Entry { key: None, action: Action::Pane(PaneAction::Swap(Direction::Right)), title: Some("Pane: Swap right") },
    Entry { key: None, action: Action::Pane(PaneAction::Swap(Direction::Up)), title: Some("Pane: Swap up") },
    Entry { key: None, action: Action::Pane(PaneAction::Swap(Direction::Down)), title: Some("Pane: Swap down") },
    listed(COMMAND, "c", Action::Copy, "Pane: Copy"),
    listed(COMMAND, "v", Action::Paste, "Pane: Paste"),
    listed(COMMAND, "f", Action::Find, "Pane: Find\u{2026}"),
    listed(COMMAND, "pageup", Action::Scroll(ScrollAction::PageUp), "Pane: Page up"),
    listed(COMMAND, "pagedown", Action::Scroll(ScrollAction::PageDown), "Pane: Page down"),
    listed(COMMAND, "home", Action::Scroll(ScrollAction::Top), "Pane: Scroll to top"),
    listed(COMMAND, "end", Action::Scroll(ScrollAction::Bottom), "Pane: Scroll to bottom"),
    listed(COMMAND, "t", Action::NewTab, "Tab: New"),
    Entry { key: None, action: Action::CloseTab, title: Some("Tab: Close") },
    Entry { key: None, action: Action::RenameTab, title: Some("Tab: Rename") },
    // Cmd-Shift-[ and Cmd-Shift-]: macOS gives the shifted character, with shift already
    // taken up in it.
    listed(COMMAND, "{", Action::Tab(TabAction::Previous), "Tab: Previous"),
    listed(COMMAND, "}", Action::Tab(TabAction::Next), "Tab: Next"),
    listed(COMMAND, "n", Action::NewSession, "Session: New"),
    listed(COMMAND_CONTROL, "up", Action::Session(SessionAction::Previous), "Session: Previous"),
    listed(COMMAND_CONTROL, "down", Action::Session(SessionAction::Next), "Session: Next"),
    Entry { key: None, action: Action::SetSessionColour, title: Some("Session: Set colour\u{2026}") },
    Entry { key: None, action: Action::RenameSession, title: Some("Session: Rename") },
    Entry { key: None, action: Action::EndSession, title: Some("Session: End") },
    listed(COMMAND, "=", Action::TextSize(SizeAction::Larger), "Text: Larger"),
    // macOS gives the shifted character, as for the braces, or the key with shift held.
    plus(COMMAND, "+"),
    plus(COMMAND_SHIFT, "="),
    listed(COMMAND, "-", Action::TextSize(SizeAction::Smaller), "Text: Smaller"),
    listed(COMMAND, "0", Action::TextSize(SizeAction::Default), "Text: Default size"),
    Entry { key: None, action: Action::SetTheme, title: Some("Settings: Theme\u{2026}") },
    Entry { key: None, action: Action::SetScrollback, title: Some("Settings: Scrollback\u{2026}") },
    Entry { key: None, action: Action::SetTerminalTheme(Appearance::Light), title: Some("Settings: Light terminal theme\u{2026}") },
    Entry { key: None, action: Action::SetTerminalTheme(Appearance::Dark), title: Some("Settings: Dark terminal theme\u{2026}") },
    Entry { key: None, action: Action::SetOptionKey, title: Some("Settings: Option key\u{2026}") },
    Entry { key: None, action: Action::SetCursorAnimation, title: Some("Settings: Cursor animation\u{2026}") },
    // The palette lists only the one of these two that would move it.
    Entry { key: None, action: Action::MoveBar(BarPosition::Side), title: Some("Bar: Move to the side") },
    Entry { key: None, action: Action::MoveBar(BarPosition::Top), title: Some("Bar: Move to the top") },
    Entry { key: None, action: Action::SetBarPosition, title: Some("Settings: Bar position\u{2026}") },
    Entry { key: None, action: Action::SetProgramClipboard, title: Some("Settings: Copy from programs\u{2026}") },
    digit("1", 0),
    digit("2", 1),
    digit("3", 2),
    digit("4", 3),
    digit("5", 4),
    digit("6", 5),
    digit("7", 6),
    digit("8", 7),
    digit("9", 8),
];

impl Entry {
    /// Its title in the palette, which for [`PaneAction::Fill`] says what it would do now
    /// (`App.dc.html`, `zoomLabel`).
    pub(crate) fn title_while(&self, is_filled: bool) -> Option<&'static str> {
        if is_filled && self.action == Action::Pane(PaneAction::Fill) {
            return Some("Pane: Restore the split");
        }
        self.title
    }

    /// Its key as the palette shows it: "the macOS symbols in the macOS order: control, option,
    /// shift, command" (`Atoms.dc.html`, card 04).
    pub(crate) fn shortcut(&self) -> Option<String> {
        let (modifiers, key) = self.key?;
        let (is_shifted, key) = match key {
            "{" => (true, "["),
            "}" => (true, "]"),
            "left" => (modifiers.shift, "\u{2190}"),
            "up" => (modifiers.shift, "\u{2191}"),
            "right" => (modifiers.shift, "\u{2192}"),
            "down" => (modifiers.shift, "\u{2193}"),
            "pageup" => (modifiers.shift, "\u{21de}"),
            "pagedown" => (modifiers.shift, "\u{21df}"),
            "home" => (modifiers.shift, "\u{2196}"),
            "end" => (modifiers.shift, "\u{2198}"),
            other => (modifiers.shift, other),
        };
        let held = [
            (modifiers.control, '\u{2303}'),
            (modifiers.alt, '\u{2325}'),
            (is_shifted, '\u{21e7}'),
            (modifiers.platform, '\u{2318}'),
        ];
        let held = held.iter().filter(|(is_held, _)| *is_held);
        let symbols: String = held.map(|(_, symbol)| symbol).collect();
        Some(symbols + &key.to_uppercase())
    }
}

/// The key bound to `action`, as the palette and the tooltips show it.
pub(crate) fn shortcut_of(action: Action) -> Option<String> {
    let entry = TABLE.iter().find(|entry| entry.action == action)?;
    entry.shortcut()
}

/// The action `keystroke` is bound to, or `None` for a key that goes on to the program. The
/// modifiers must match exactly: Cmd-Shift-V is not Cmd-V.
pub(crate) fn action_for(keystroke: &Keystroke) -> Option<Action> {
    let pressed = Some((keystroke.modifiers, keystroke.key.as_str()));
    let entry = TABLE.iter().find(|entry| entry.key == pressed)?;
    Some(entry.action)
}

#[cfg(test)]
mod tests {
    use gpui::{Keystroke, Modifiers};
    use steg_sdk::Direction;

    use super::{
        Action, COMMAND, COMMAND_CONTROL, COMMAND_OPTION, COMMAND_SHIFT, PaneAction, ScrollAction,
        SessionAction, SizeAction, TABLE, TabAction, action_for,
    };

    const BINDINGS: [(&str, Modifiers, Action); 25] = [
        ("=", COMMAND, Action::TextSize(SizeAction::Larger)),
        ("-", COMMAND, Action::TextSize(SizeAction::Smaller)),
        ("0", COMMAND, Action::TextSize(SizeAction::Default)),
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
        ("f", COMMAND, Action::Find),
        ("pageup", COMMAND, Action::Scroll(ScrollAction::PageUp)),
        ("pagedown", COMMAND, Action::Scroll(ScrollAction::PageDown)),
        ("home", COMMAND, Action::Scroll(ScrollAction::Top)),
        ("end", COMMAND, Action::Scroll(ScrollAction::Bottom)),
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

    /// As the shifted character, or as `=` with shift held.
    #[test]
    fn cmd_plus_makes_the_text_larger_too() {
        let larger = Some(Action::TextSize(SizeAction::Larger));
        assert_eq!(pressed("+", COMMAND), larger);
        assert_eq!(pressed("=", COMMAND_SHIFT), larger);
        assert_eq!(pressed("+", Modifiers::default()), None);
        assert_eq!(pressed("=", Modifiers::shift()), None);
    }

    /// Every entry of the table is here with its key or is a digit, so a new one is not forgotten.
    #[test]
    fn every_action_but_the_digits_is_listed_with_its_key() {
        let listed: Vec<_> = TABLE
            .iter()
            .filter(|entry| !matches!(entry.action, Action::Tab(TabAction::At(_))))
            // Nor Cmd-+, which is "Text: Larger" again.
            .filter(|entry| !matches!(entry.key, Some((_, "+") | (COMMAND_SHIFT, "="))))
            .map(|entry| (entry.title.expect("a title"), entry.shortcut()))
            .collect();
        let expected = [
            ("Pane: Split right", "⌘D"),
            ("Pane: Split down", "⇧⌘D"),
            ("Pane: Split left", ""),
            ("Pane: Split up", ""),
            ("Pane: Fill the tab", ""),
            ("Pane: Close", "⌘W"),
            ("Pane: Go left", "⌥⌘←"),
            ("Pane: Go right", "⌥⌘→"),
            ("Pane: Go up", "⌥⌘↑"),
            ("Pane: Go down", "⌥⌘↓"),
            ("Pane: Move border left", ""),
            ("Pane: Move border right", ""),
            ("Pane: Move border up", ""),
            ("Pane: Move border down", ""),
            ("Pane: Swap left", ""),
            ("Pane: Swap right", ""),
            ("Pane: Swap up", ""),
            ("Pane: Swap down", ""),
            ("Pane: Copy", "⌘C"),
            ("Pane: Paste", "⌘V"),
            ("Pane: Find…", "⌘F"),
            ("Pane: Page up", "⌘⇞"),
            ("Pane: Page down", "⌘⇟"),
            ("Pane: Scroll to top", "⌘↖"),
            ("Pane: Scroll to bottom", "⌘↘"),
            ("Tab: New", "⌘T"),
            ("Tab: Close", ""),
            ("Tab: Rename", ""),
            ("Tab: Previous", "⇧⌘["),
            ("Tab: Next", "⇧⌘]"),
            ("Session: New", "⌘N"),
            ("Session: Previous", "⌃⌘↑"),
            ("Session: Next", "⌃⌘↓"),
            ("Session: Set colour…", ""),
            ("Session: Rename", ""),
            ("Session: End", ""),
            ("Text: Larger", "⌘="),
            ("Text: Smaller", "⌘-"),
            ("Text: Default size", "⌘0"),
            ("Settings: Theme…", ""),
            ("Settings: Scrollback…", ""),
            ("Settings: Light terminal theme…", ""),
            ("Settings: Dark terminal theme…", ""),
            ("Settings: Option key…", ""),
            ("Settings: Cursor animation…", ""),
            ("Bar: Move to the side", ""),
            ("Bar: Move to the top", ""),
            ("Settings: Bar position…", ""),
            ("Settings: Copy from programs…", ""),
        ];
        let expected = expected.map(|(title, keys)| {
            let keys = (!keys.is_empty()).then(|| keys.to_owned());
            (title, keys)
        });
        assert_eq!(listed, expected);
        let digits = TABLE.iter().filter(|entry| entry.title.is_none());
        assert_eq!(digits.count(), 9 + 2);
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

    /// The exceptions are Cmd-Shift-D, a binding of its own, and Cmd-Shift-=, which is Cmd-+.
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
                let expected = match key {
                    "d" => Some(split_down),
                    "=" => Some(Action::TextSize(SizeAction::Larger)),
                    _ => None,
                };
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
