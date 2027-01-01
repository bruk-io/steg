//! The server's five terminal font settings (`choose-the-terminal-font-and-text-size` R1).
//! They are the server's to keep. `startup.rs` reads them once, and `window.rs` follows them
//! from there. The size and the line height are drawn; `metrics.rs` does not read the family,
//! the ligatures or the fallbacks yet.

use steg_sdk::{SettingRecord, TreeEvent};

const FONT: &str = "font";
const FONT_SIZE: &str = "font-size";
const LINE_HEIGHT: &str = "line-height";
const LIGATURES: &str = "ligatures";
const FONT_FALLBACKS: &str = "font-fallbacks";

/// What `font` and `line-height` say for steg's own choice.
const AUTO: &str = "auto";

/// The server's default size, which is the design's (`foundations::TERMINAL`).
const DEFAULT_SIZE: u16 = 13;
const SIZES: (u16, u16) = (6, 72);
const LINE_HEIGHTS: (u16, u16) = (6, 144);

/// The five settings, each steg's own where the server does not say or says what this app
/// cannot read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalFont {
    family: String,
    size: u16,
    /// `None` follows the size (R6).
    line_height: Option<u16>,
    ligatures: bool,
    fallbacks: Vec<String>,
}

impl Default for TerminalFont {
    fn default() -> Self {
        Self {
            family: AUTO.to_owned(),
            size: DEFAULT_SIZE,
            line_height: None,
            ligatures: false,
            fallbacks: Vec::new(),
        }
    }
}

impl TerminalFont {
    /// The settings a `setting.list` reply gives.
    pub(crate) fn from_records(records: &[SettingRecord]) -> Self {
        let mut font = Self::default();
        for record in records {
            font.set(&record.name, &record.value);
        }
        font
    }

    /// What the settings are after `event`, if it is about one of them.
    pub(crate) fn told_by(&self, event: &TreeEvent) -> Option<Self> {
        let TreeEvent::SettingChanged { name, value } = event else {
            return None;
        };
        let mut font = self.clone();
        font.set(name, value).then_some(font)
    }

    /// Takes `value` for the setting `name`. False for a name that is none of the five.
    fn set(&mut self, name: &str, value: &str) -> bool {
        match name {
            FONT => {
                let family = if value.is_empty() { AUTO } else { value };
                family.clone_into(&mut self.family);
            }
            FONT_SIZE => {
                self.size = held(value, SIZES).unwrap_or(DEFAULT_SIZE);
            }
            LINE_HEIGHT => self.line_height = held(value, LINE_HEIGHTS),
            LIGATURES => self.ligatures = value == "on",
            FONT_FALLBACKS => {
                self.fallbacks = value
                    .split(',')
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            _ => return false,
        }
        true
    }

    /// The family chosen, or `None` for steg's own list.
    pub(crate) fn family(&self) -> Option<&str> {
        Some(self.family.as_str()).filter(|family| *family != AUTO)
    }

    /// Whether ligatures are turned on.
    pub(crate) fn ligatures(&self) -> bool {
        self.ligatures
    }

    /// The fallback families chosen, in order, installed or not.
    pub(crate) fn fallbacks(&self) -> &[String] {
        &self.fallbacks
    }

    /// The text size in pixels.
    pub(crate) fn size(&self) -> u16 {
        self.size
    }

    /// A line's height in pixels: the chosen one, or the size times 20/13 to the nearest pixel,
    /// and never less than the size (R6).
    pub(crate) fn line_height(&self) -> u16 {
        let automatic = (self.size * 20 + 6) / 13;
        self.line_height.unwrap_or(automatic).max(self.size)
    }
}

/// `value` as a whole number held to `range`, or `None` if it is not one.
fn held(value: &str, (least, most): (u16, u16)) -> Option<u16> {
    let number = value.parse::<u64>().ok()?;
    let held = number.clamp(least.into(), most.into());
    u16::try_from(held).ok()
}

#[cfg(test)]
mod tests {
    use steg_ui::foundations;

    use super::*;

    fn records(values: &[(&str, &str)]) -> Vec<SettingRecord> {
        values
            .iter()
            .map(|(name, value)| SettingRecord {
                name: (*name).to_owned(),
                value: (*value).to_owned(),
                default: String::new(),
            })
            .collect()
    }

    fn of(values: &[(&str, &str)]) -> TerminalFont {
        TerminalFont::from_records(&records(values))
    }

    #[test]
    fn the_registrys_defaults_are_the_designs_13px_in_lines_of_20px() {
        let registry: Vec<SettingRecord> = steg_sdk::settings()
            .into_iter()
            .map(|setting| SettingRecord {
                name: setting.name.to_owned(),
                value: setting.default.to_owned(),
                default: setting.default.to_owned(),
            })
            .collect();
        let font = TerminalFont::from_records(&registry);
        assert_eq!(font, TerminalFont::default());
        assert_eq!(gpui::px(f32::from(font.size())), foundations::TERMINAL.size);
        assert_eq!(
            gpui::px(f32::from(font.line_height())),
            foundations::TERMINAL.line_height
        );
        assert_eq!(font.family, AUTO);
        assert!(!font.ligatures);
        assert!(font.fallbacks.is_empty());
    }

    #[test]
    fn an_automatic_line_height_is_twenty_thirteenths_of_the_size() {
        for (size, line) in [("6", 9), ("13", 20), ("18", 28), ("72", 111)] {
            let font = of(&[("font-size", size), ("line-height", "auto")]);
            assert_eq!(font.line_height(), line, "{size}");
        }
    }

    #[test]
    fn a_chosen_line_height_is_used_and_is_never_less_than_the_size() {
        assert_eq!(of(&[("line-height", "40")]).line_height(), 40);
        assert_eq!(
            of(&[("font-size", "30"), ("line-height", "12")]).line_height(),
            30
        );
    }

    #[test]
    fn what_cannot_be_read_is_stegs_own_and_a_number_is_held_to_its_range() {
        assert_eq!(of(&[("font-size", "big")]).size(), 13);
        assert_eq!(of(&[("font-size", "-4")]).size(), 13);
        assert_eq!(of(&[("font-size", "0")]).size(), 6);
        assert_eq!(of(&[("font-size", "100000")]).size(), 72);
        assert_eq!(of(&[("line-height", "tall")]).line_height(), 20);
        assert_eq!(of(&[("line-height", "100000")]).line_height(), 144);
        assert_eq!(of(&[("font", "")]).family, AUTO);
        assert!(!of(&[("ligatures", "yes")]).ligatures);
    }

    #[test]
    fn an_event_changes_the_one_setting_it_names() {
        let changed = |name: &str, value: &str| TreeEvent::SettingChanged {
            name: name.to_owned(),
            value: value.to_owned(),
        };
        let font = of(&[("font-size", "18"), ("font-fallbacks", "A, B,")]);
        assert_eq!(font.fallbacks, ["A", "B"]);
        let told = font.told_by(&changed("font", "Menlo"));
        let told = told.expect("one of the five");
        assert_eq!((told.family.as_str(), told.size()), ("Menlo", 18));
        assert_eq!(told.fallbacks, ["A", "B"]);
        let on = font.told_by(&changed("ligatures", "on"));
        assert!(on.expect("one of the five").ligatures);
        assert_eq!(font.told_by(&changed("appearance", "dark")), None);
    }
}
