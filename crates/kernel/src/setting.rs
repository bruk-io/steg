//! Remembering a setting changed from the palette (R80, decision-9).
//!
//! [`Settings`] is the rule and the override map, both pure data: no I/O,
//! same as every other type in this crate. It depends on
//! `steg_sdk::settings()` for the closed list of names, their kinds and
//! their defaults (doc-16 R105) — nothing here invents a second list.
//! Actually keeping one of these alive for the life of a running server,
//! and (if a later task adds it) writing it to disk, is the server
//! crate's job (TASK-1.48's plan, "where I/O meets the kernel").

use std::collections::HashMap;

use steg_sdk::{MAX_SCROLLBACK_LINES, Setting, ValueKind, settings};

use crate::error::Error;

/// The settings the server remembers, as overrides on top of
/// `steg_sdk::settings()`'s own defaults.
///
/// A setting with no override reads back its default; `set` changes an
/// override at once (R80: "applies at once"); `unset` clears one, which
/// is not an error even when nothing was overridden (the same reading
/// `pane.unset`'s "a property left out is unchanged" already gives an
/// absent property).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    overrides: HashMap<String, String>,
}

impl Settings {
    /// An empty store: every setting reads back its own default.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `name`'s current value: its override if one is set, else its
    /// default.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownSetting`] if `name` is not in `steg_sdk::settings()`.
    pub fn value_of(&self, name: &str) -> Result<String, Error> {
        let schema = find(name)?;
        Ok(self
            .overrides
            .get(name)
            .cloned()
            .unwrap_or_else(|| schema.default.to_string()))
    }

    /// Changes `name`'s override to `value`, applying at once. A number that has one
    /// plain form is kept in it.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownSetting`] if `name` is not in `steg_sdk::settings()`;
    /// [`Error::InvalidSettingValue`] if `value` does not match `name`'s
    /// own declared kind, or is outside the limits on that one setting.
    /// Nothing changes then.
    pub fn set(&mut self, name: &str, value: &str) -> Result<(), Error> {
        let value = check(name, value)?;
        self.overrides.insert(name.to_string(), value);
        Ok(())
    }

    /// Clears `name`'s override, reverting it to its default.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownSetting`] if `name` is not in `steg_sdk::settings()`
    /// — checked even though there may be nothing to clear, the same way
    /// `session.unset`'s target must still resolve.
    pub fn unset(&mut self, name: &str) -> Result<(), Error> {
        find(name)?;
        self.overrides.remove(name);
        Ok(())
    }
}

/// The registry entry named `name`, or [`Error::UnknownSetting`].
fn find(name: &str) -> Result<Setting, Error> {
    settings()
        .into_iter()
        .find(|setting| setting.name == name)
        .ok_or_else(|| Error::UnknownSetting(name.to_string()))
}

/// The most bytes a `font` or `font-fallbacks` value may hold.
const MOST_FONT_BYTES: usize = 256;

/// Whether `value` may be `name`'s, wherever it came from: its kind ([`accepts`]), then the
/// limits on that one setting (`choose-the-terminal-font-and-text-size` R2,
/// `keep-more-scrollback` R2). Whether a family is installed is not checked: the server draws
/// nothing. Gives the text to keep: `value`, or a count of lines in plain digits.
///
/// # Errors
///
/// [`Error::UnknownSetting`] if `name` is not in `steg_sdk::settings()`;
/// [`Error::InvalidSettingValue`] if `value` is refused.
fn check(name: &str, value: &str) -> Result<String, Error> {
    let schema = find(name)?;
    let mut kept = value.to_string();
    let mut reason = None;
    let within = match name {
        "font-size" => is_whole_within(value, 6, 72),
        "line-height" => value == "auto" || is_whole_within(value, 6, 144),
        "font" => !value.is_empty() && is_font_text(value),
        "font-fallbacks" => is_font_text(value),
        "scrollback-lines" => {
            reason = Some(format!(
                "it takes a whole number from 0 to {MAX_SCROLLBACK_LINES}"
            ));
            let lines = value
                .parse::<usize>()
                .ok()
                .filter(|lines| *lines <= MAX_SCROLLBACK_LINES);
            if let Some(lines) = lines {
                kept = lines.to_string();
            }
            lines.is_some()
        }
        _ => true,
    };
    if accepts(&schema.value, value) && within {
        Ok(kept)
    } else {
        Err(Error::InvalidSettingValue {
            name: name.to_string(),
            value: value.to_string(),
            reason,
        })
    }
}

/// Whether `value` is a whole number from `least` to `most`.
fn is_whole_within(value: &str, least: i64, most: i64) -> bool {
    value
        .parse::<i64>()
        .is_ok_and(|number| (least..=most).contains(&number))
}

/// Whether `value` is short enough to name fonts, with no control character.
fn is_font_text(value: &str) -> bool {
    value.len() <= MOST_FONT_BYTES && !value.chars().any(char::is_control)
}

/// Whether `value`'s wire text is one `kind` accepts.
///
/// `Target`, `Path`, `Argv` and `Structured` are never a setting's own declared kind
/// (`steg_sdk::setting`'s module doc, and `no_setting_declares_a_target_path_or_argv_value`
/// in that crate) — reaching one of those arms means a registry entry
/// itself is wrong, not that a client gave a bad value, so this panics
/// rather than inventing an answer for a case the registry promises never
/// to produce.
fn accepts(kind: &ValueKind, value: &str) -> bool {
    match kind {
        ValueKind::Text => true,
        ValueKind::Choice(words) => words.iter().any(|word| word == value),
        ValueKind::Integer => value.parse::<i64>().is_ok(),
        ValueKind::Boolean => value == "true" || value == "false",
        ValueKind::Target | ValueKind::Path | ValueKind::Argv | ValueKind::Structured => {
            unreachable!("a setting's declared kind is never target, path, argv or structured")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;
    use crate::error::Error;

    #[test]
    fn a_fresh_store_reports_every_settings_own_default() {
        let settings = Settings::new();
        assert_eq!(settings.value_of("appearance").unwrap(), "system");
    }

    #[test]
    fn set_changes_the_value_the_next_read_sees() {
        let mut settings = Settings::new();
        settings.set("appearance", "light").unwrap();
        assert_eq!(settings.value_of("appearance").unwrap(), "light");
    }

    #[test]
    fn set_rejects_an_unknown_setting_name() {
        let mut settings = Settings::new();
        assert_eq!(
            settings.set("nonsense", "anything"),
            Err(Error::UnknownSetting("nonsense".to_string()))
        );
    }

    #[test]
    fn set_rejects_a_value_outside_the_closed_set() {
        let mut settings = Settings::new();
        assert_eq!(
            settings.set("appearance", "neon"),
            Err(Error::InvalidSettingValue {
                name: "appearance".to_string(),
                value: "neon".to_string(),
                reason: None,
            })
        );
    }

    #[test]
    fn a_rejected_set_changes_nothing() {
        let mut settings = Settings::new();
        assert!(settings.set("appearance", "neon").is_err());
        assert_eq!(settings.value_of("appearance").unwrap(), "system");
    }

    #[test]
    fn unset_after_set_reverts_to_the_default() {
        let mut settings = Settings::new();
        settings.set("appearance", "dark").unwrap();
        settings.unset("appearance").unwrap();
        assert_eq!(settings.value_of("appearance").unwrap(), "system");
    }

    #[test]
    fn unsetting_a_setting_with_no_override_is_not_an_error_and_changes_nothing() {
        let mut settings = Settings::new();
        assert_eq!(settings.unset("appearance"), Ok(()));
        assert_eq!(settings.value_of("appearance").unwrap(), "system");
    }

    #[test]
    fn unset_still_rejects_an_unknown_setting_name() {
        let mut settings = Settings::new();
        assert_eq!(
            settings.unset("nonsense"),
            Err(Error::UnknownSetting("nonsense".to_string()))
        );
    }

    /// Sets `name` to `value`, expecting it to be taken.
    fn takes(name: &str, value: &str) {
        let mut settings = Settings::new();
        assert_eq!(settings.set(name, value), Ok(()), "{name} {value:?}");
        assert_eq!(settings.value_of(name).unwrap(), value);
    }

    /// Sets `name` to `value` over an earlier `before`, expecting a refusal that leaves
    /// `before` in force.
    fn refuses(name: &str, before: &str, value: &str) {
        let mut settings = Settings::new();
        settings.set(name, before).unwrap();
        assert_eq!(
            settings.set(name, value),
            Err(Error::InvalidSettingValue {
                name: name.to_string(),
                value: value.to_string(),
                reason: None,
            })
        );
        assert_eq!(settings.value_of(name).unwrap(), before, "{name} {value:?}");
    }

    #[test]
    fn font_size_is_a_whole_number_from_6_to_72() {
        takes("font-size", "6");
        takes("font-size", "72");
        for value in ["5", "73", "-13", "13.5", "auto", ""] {
            refuses("font-size", "18", value);
        }
    }

    #[test]
    fn line_height_is_auto_or_a_whole_number_from_6_to_144() {
        takes("line-height", "auto");
        takes("line-height", "6");
        takes("line-height", "144");
        for value in ["5", "145", "-20", "20.5", "Auto", ""] {
            refuses("line-height", "30", value);
        }
    }

    #[test]
    fn ligatures_is_on_or_off() {
        takes("ligatures", "on");
        takes("ligatures", "off");
        refuses("ligatures", "on", "yes");
    }

    #[test]
    fn font_is_not_empty_while_font_fallbacks_may_be() {
        refuses("font", "Menlo", "");
        takes("font-fallbacks", "");
    }

    #[test]
    fn a_font_value_is_at_most_256_bytes() {
        for name in ["font", "font-fallbacks"] {
            takes(name, &"a".repeat(256));
            refuses(name, "Menlo", &"a".repeat(257));
            // Bytes, not characters: 129 of two bytes each is 258.
            takes(name, &"é".repeat(128));
            refuses(name, "Menlo", &"é".repeat(129));
        }
    }

    #[test]
    fn a_font_value_holds_no_control_character() {
        for name in ["font", "font-fallbacks"] {
            for value in ["a\0b", "a\nb", "a\tb", "a\u{7f}", "a\u{85}b"] {
                refuses(name, "Menlo", value);
            }
        }
    }

    #[test]
    fn a_family_is_not_checked_against_what_is_installed() {
        takes("font", "No Such Family");
        takes("font-fallbacks", "None Such, Nor This");
    }

    #[test]
    fn bar_position_is_set_to_side_or_top_and_unset_returns_it_to_top() {
        let mut settings = Settings::new();
        assert_eq!(settings.value_of("bar-position").unwrap(), "top");
        settings.set("bar-position", "side").unwrap();
        assert_eq!(settings.value_of("bar-position").unwrap(), "side");
        settings.set("bar-position", "top").unwrap();
        assert_eq!(settings.value_of("bar-position").unwrap(), "top");
        settings.set("bar-position", "side").unwrap();
        settings.unset("bar-position").unwrap();
        assert_eq!(settings.value_of("bar-position").unwrap(), "top");
    }

    #[test]
    fn a_refused_bar_position_changes_nothing() {
        for value in ["bottom", "left", "Side", ""] {
            refuses("bar-position", "side", value);
        }
    }

    /// `choose-terminal-colour-themes` R1. Which names are themes is the
    /// server's to check, before it calls `set`.
    #[test]
    fn a_terminal_theme_is_any_text_and_unset_returns_it_to_stegs_own() {
        let mut settings = Settings::new();
        for (name, own) in [
            ("terminal-theme-light", "steg light"),
            ("terminal-theme-dark", "steg dark"),
        ] {
            assert_eq!(settings.value_of(name).unwrap(), own);
            // A dark theme may be chosen for light windows, and the reverse.
            for theme in ["steg dark", "steg light", "Dusk"] {
                assert_eq!(settings.set(name, theme), Ok(()), "{name} {theme}");
                assert_eq!(settings.value_of(name).unwrap(), theme);
            }
            settings.unset(name).unwrap();
            assert_eq!(settings.value_of(name).unwrap(), own);
        }
    }

    /// `keep-more-scrollback` R2.
    #[test]
    fn scrollback_lines_takes_0_to_50000() {
        takes("scrollback-lines", "0");
        takes("scrollback-lines", "50000");
    }

    #[test]
    fn a_refused_scrollback_lines_names_the_range_and_changes_nothing() {
        for value in ["50001", "-1", "1.5", "many", ""] {
            let mut settings = Settings::new();
            settings.set("scrollback-lines", "500").unwrap();

            let error = settings.set("scrollback-lines", value).unwrap_err();

            assert_eq!(
                error.to_string(),
                format!(
                    "{value:?} is not a valid value for \"scrollback-lines\": \
                     it takes a whole number from 0 to 50000"
                )
            );
            assert_eq!(settings.value_of("scrollback-lines").unwrap(), "500");
        }
    }

    #[test]
    fn scrollback_lines_reads_back_in_plain_digits() {
        let mut settings = Settings::new();
        for (given, kept) in [("+500", "500"), ("007", "7")] {
            settings.set("scrollback-lines", given).unwrap();
            assert_eq!(settings.value_of("scrollback-lines").unwrap(), kept);
        }
    }

    #[test]
    fn value_of_rejects_an_unknown_setting_name() {
        let settings = Settings::new();
        assert_eq!(
            settings.value_of("nonsense"),
            Err(Error::UnknownSetting("nonsense".to_string()))
        );
    }
}
