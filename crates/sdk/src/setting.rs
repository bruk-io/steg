//! The settings the server remembers (R80, decision-9): the closed
//! registry of names, so the CLI, a future app and the docs all read the
//! same list rather than keeping their own copy (doc-16 R105).
//!
//! This is the shape alone: a name, the kind of value it takes, and its
//! default. Remembering an override and validating a value against its
//! kind is kernel behaviour (`steg_kernel`'s `setting` module), not here —
//! the same split `colour.rs` draws between the five colours (the shape)
//! and which one a new session takes (the kernel's rule).
//!
//! A setting's own `value` is restricted, by convention, to `Text`,
//! `Choice`, `Integer` or `Boolean`: the kind of thing a value given
//! inline can be. `Target`, `Path` and `Argv` describe something resolved
//! or run, never a setting's own value, and the kernel's `accepts` match
//! over `ValueKind` treats choosing one of those three for a registry
//! entry as a bug in the registry, not a client's mistake.

use crate::description::ValueKind;
use crate::theme_builtin::{STEG_DARK, STEG_LIGHT};

/// The lines of history a pane keeps when `scrollback-lines` has no override
/// (`keep-more-scrollback` R1). The registry's default says the same.
pub const DEFAULT_SCROLLBACK_LINES: usize = 10_000;

/// The most `scrollback-lines` takes (R2).
pub const MAX_SCROLLBACK_LINES: usize = 50_000;

/// One entry in the registry: a name, the kind of value it takes, its
/// default, and one line describing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    /// The setting's name, as it crosses the API (`setting.show`'s
    /// target, `setting.set`'s target, doc-2 section 8).
    pub name: &'static str,
    /// What kind of value it takes.
    pub value: ValueKind,
    /// Its value with no override, as its own wire text (every setting's
    /// value is `Text` on the wire — see the module doc).
    pub default: &'static str,
    /// One line describing it.
    pub summary: &'static str,
}

/// Every setting steg remembers, in the first release.
///
/// `cursor-animation` is `the-cursor-animates-by-default`'s own (R2).
/// `appearance` (R24) was seeded here as the first concrete
/// instance of R80's generic "a setting is changed from the palette" — no
/// accepted document fixes this exact wire name, so it is this module's
/// own choice, cheap to change in one place if it isn't the right one.
/// `option-key` (`type-as-in-any-mac-terminal` R1) is whether Option with a printable key
/// types the keyboard layout's character or acts as Alt.
/// `font`, `font-size`, `line-height`, `ligatures` and `font-fallbacks` are R23's font
/// settings (`choose-the-terminal-font-and-text-size` R1). `line-height` takes `auto` or a
/// number and `font-fallbacks` a list, so both are `Text`; the limits on a value beyond its
/// kind are the kernel's.
/// `bar-position` (`put-the-bar-on-the-side` R1) is whether the window's bar is along the top or
/// down the side. It is `top` by default, not the design's `side` (that spec's C2).
/// `terminal-theme-light` and `terminal-theme-dark` (`choose-terminal-colour-themes` R1) name the
/// theme the terminal is drawn with in a light and in a dark window. They are `Text`: which names
/// are themes is the server's to say, since most are files on its machine.
/// `program-clipboard` (`turn-off-programs-copying-to-the-clipboard` R1) is whether what a
/// program in a pane copies is sent to the clients viewing it. The server alone enforces it.
/// `scrollback-lines` (`keep-more-scrollback` R1) is how many lines of history a pane made from
/// now on keeps.
#[must_use]
pub fn settings() -> Vec<Setting> {
    vec![
        Setting {
            name: "appearance",
            value: ValueKind::Choice(vec!["system".into(), "light".into(), "dark".into()]),
            default: "system",
            summary: "Whether the app follows the system's light or dark setting, or is \
                      pinned to one (R24)",
        },
        Setting {
            name: "cursor-animation",
            value: ValueKind::Choice(vec!["on".into(), "off".into()]),
            default: "on",
            summary: "Whether a focused, visible block cursor dissolves when idle, unless the \
                      program has asked for a steady one (R1, R5)",
        },
        Setting {
            name: "option-key",
            value: ValueKind::Choice(vec!["characters".into(), "alt".into()]),
            default: "characters",
            summary: "Whether Option with a printable key types the keyboard layout's character \
                      or acts as Alt (R1)",
        },
        Setting {
            name: "font",
            value: ValueKind::Text,
            default: "auto",
            summary: "The terminal's font family, or auto for steg's own list (R23)",
        },
        Setting {
            name: "font-size",
            value: ValueKind::Integer,
            default: "13",
            summary: "The terminal's text size in pixels, 6 to 72 (R23)",
        },
        Setting {
            name: "line-height",
            value: ValueKind::Text,
            default: "auto",
            summary: "The terminal's line height in pixels, 6 to 144, or auto to follow the \
                      text size (R23)",
        },
        Setting {
            name: "ligatures",
            value: ValueKind::Choice(vec!["on".into(), "off".into()]),
            default: "off",
            summary: "Whether the font's ligatures are drawn (R23)",
        },
        Setting {
            name: "font-fallbacks",
            value: ValueKind::Text,
            default: "",
            summary: "Families, separated by commas and in order, for characters the \
                      terminal's font lacks (R23)",
        },
        Setting {
            name: "bar-position",
            value: ValueKind::Choice(vec!["top".into(), "side".into()]),
            default: "top",
            summary: "Whether the window's bar of sessions and tabs is along the top or down the \
                      side (R1)",
        },
        Setting {
            name: "terminal-theme-light",
            value: ValueKind::Text,
            default: STEG_LIGHT.name,
            summary: "The terminal's colour theme in a light window, by name (R1)",
        },
        Setting {
            name: "terminal-theme-dark",
            value: ValueKind::Text,
            default: STEG_DARK.name,
            summary: "The terminal's colour theme in a dark window, by name (R1)",
        },
        Setting {
            name: "program-clipboard",
            value: ValueKind::Choice(vec!["on".into(), "off".into()]),
            default: "on",
            summary: "Whether programs in panes may copy to the clipboard (R1)",
        },
        Setting {
            name: "scrollback-lines",
            value: ValueKind::Integer,
            default: "10000",
            summary: "The lines of history a new pane keeps, 0 to 50000 (R1, R2)",
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::settings;
    use crate::description::ValueKind;

    #[test]
    fn appearance_is_a_closed_choice_of_system_light_and_dark_defaulting_to_system() {
        let appearance = settings()
            .into_iter()
            .find(|setting| setting.name == "appearance")
            .expect("appearance is a registered setting");

        assert_eq!(
            appearance.value,
            ValueKind::Choice(vec!["system".into(), "light".into(), "dark".into()])
        );
        assert_eq!(appearance.default, "system");
        assert!(!appearance.summary.is_empty());
    }

    #[test]
    fn cursor_animation_is_a_closed_choice_of_on_and_off_defaulting_to_on() {
        let cursor_animation = settings()
            .into_iter()
            .find(|setting| setting.name == "cursor-animation")
            .expect("cursor-animation is a registered setting");

        assert_eq!(
            cursor_animation.value,
            ValueKind::Choice(vec!["on".into(), "off".into()])
        );
        assert_eq!(cursor_animation.default, "on");
        assert!(!cursor_animation.summary.is_empty());
    }

    #[test]
    fn option_key_is_a_closed_choice_of_characters_and_alt_defaulting_to_characters() {
        let option_key = settings()
            .into_iter()
            .find(|setting| setting.name == "option-key")
            .expect("option-key is a registered setting");

        assert_eq!(
            option_key.value,
            ValueKind::Choice(vec!["characters".into(), "alt".into()])
        );
        assert_eq!(option_key.default, "characters");
        assert!(!option_key.summary.is_empty());
    }

    #[test]
    fn the_five_font_settings_have_their_kinds_and_defaults() {
        let expected = [
            ("font", ValueKind::Text, "auto"),
            ("font-size", ValueKind::Integer, "13"),
            ("line-height", ValueKind::Text, "auto"),
            (
                "ligatures",
                ValueKind::Choice(vec!["on".into(), "off".into()]),
                "off",
            ),
            ("font-fallbacks", ValueKind::Text, ""),
        ];
        let registry = settings();

        for (name, value, default) in expected {
            let setting = registry
                .iter()
                .find(|setting| setting.name == name)
                .unwrap_or_else(|| panic!("{name} is a registered setting"));
            assert_eq!(setting.value, value, "{name}");
            assert_eq!(setting.default, default, "{name}");
            assert!(!setting.summary.is_empty(), "{name}");
        }
    }

    #[test]
    fn bar_position_is_a_closed_choice_of_top_and_side_defaulting_to_top() {
        let bar_position = settings()
            .into_iter()
            .find(|setting| setting.name == "bar-position")
            .expect("bar-position is a registered setting");

        assert_eq!(
            bar_position.value,
            ValueKind::Choice(vec!["top".into(), "side".into()])
        );
        assert_eq!(bar_position.default, "top");
        assert!(!bar_position.summary.is_empty());
    }

    #[test]
    fn the_terminal_theme_settings_are_text_defaulting_to_stegs_own() {
        let registry = settings();

        for (name, default) in [
            ("terminal-theme-light", "steg light"),
            ("terminal-theme-dark", "steg dark"),
        ] {
            let setting = registry
                .iter()
                .find(|setting| setting.name == name)
                .unwrap_or_else(|| panic!("{name} is a registered setting"));
            assert_eq!(setting.value, ValueKind::Text, "{name}");
            assert_eq!(setting.default, default, "{name}");
            assert!(!setting.summary.is_empty(), "{name}");
        }
    }

    #[test]
    fn program_clipboard_is_a_closed_choice_of_on_and_off_defaulting_to_on() {
        let program_clipboard = settings()
            .into_iter()
            .find(|setting| setting.name == "program-clipboard")
            .expect("program-clipboard is a registered setting");

        assert_eq!(
            program_clipboard.value,
            ValueKind::Choice(vec!["on".into(), "off".into()])
        );
        assert_eq!(program_clipboard.default, "on");
        assert!(!program_clipboard.summary.is_empty());
    }

    #[test]
    fn scrollback_lines_is_a_whole_number_defaulting_to_the_constant() {
        let scrollback = settings()
            .into_iter()
            .find(|setting| setting.name == "scrollback-lines")
            .expect("scrollback-lines is a registered setting");

        assert_eq!(scrollback.value, ValueKind::Integer);
        assert_eq!(
            scrollback.default,
            super::DEFAULT_SCROLLBACK_LINES.to_string()
        );
        assert!(!scrollback.summary.is_empty());
    }

    #[test]
    fn every_name_is_unique() {
        use std::collections::HashSet;

        let names: Vec<&str> = settings().iter().map(|setting| setting.name).collect();
        let unique: HashSet<&str> = names.iter().copied().collect();
        assert_eq!(names.len(), unique.len(), "a duplicate setting name");
    }

    /// The convention the module doc states: no registry entry declares a
    /// value kind that only makes sense for a target, a path or a
    /// program's arguments.
    #[test]
    fn no_setting_declares_a_target_path_or_argv_value() {
        for setting in settings() {
            assert!(
                !matches!(
                    setting.value,
                    ValueKind::Target | ValueKind::Path | ValueKind::Argv | ValueKind::Structured
                ),
                "{} declares {:?}, which is not a value a setting can hold inline",
                setting.name,
                setting.value
            );
        }
    }
}
