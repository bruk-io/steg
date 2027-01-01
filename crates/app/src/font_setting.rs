//! The server's five terminal font settings (`choose-the-terminal-font-and-text-size` R1).
//! They are the server's to keep. `startup.rs` reads them once, and `window.rs` follows them
//! from there. The size and the line height are drawn; `metrics.rs` does not read the family,
//! the ligatures or the fallbacks yet.

use serde_json::Value;
use steg_sdk::{ApiError, SettingRecord, TreeEvent};

use crate::actions::SizeAction;
use crate::client::CallTag;

const FONT: &str = "font";
pub(crate) const FONT_SIZE: &str = "font-size";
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

    /// Takes `size` from the reply to a call, where no event says it.
    pub(crate) fn set_size(&mut self, size: u16) {
        self.size = size.clamp(SIZES.0, SIZES.1);
    }

    /// A line's height in pixels: the chosen one, or the size times 20/13 to the nearest pixel,
    /// and never less than the size (R6).
    pub(crate) fn line_height(&self) -> u16 {
        let automatic = (self.size * 20 + 6) / 13;
        self.line_height.unwrap_or(automatic).max(self.size)
    }
}

/// A call that changes the text size, or asks what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SizeCall {
    /// `setting.set` of `font-size`.
    Set(u16),
    /// `setting.unset` of `font-size`.
    Unset,
    /// `setting.show` of `font-size`.
    Show,
}

/// A `setting.set` not answered yet.
#[derive(Debug)]
struct SentSet {
    tag: CallTag,
    size: u16,
    /// An event has told of the size since it was sent.
    is_heard: bool,
}

/// A `setting.unset` whose answer has not yet said what the size now is.
#[derive(Debug)]
struct SentDefault {
    /// Of the `setting.unset`, or of the `setting.show` that follows it.
    tag: CallTag,
    is_asking: bool,
    is_heard: bool,
    /// Pressed since, in order.
    presses: Vec<SizeAction>,
}

/// What has been sent about the text size and not answered (R10, R11). Each method that calls
/// the server does so through `send`, which gives the tag the reply will carry.
#[derive(Debug, Default)]
pub(crate) struct SizeCalls {
    sets: Vec<SentSet>,
    default: Option<SentDefault>,
}

/// The size one press from `size`. Stays at a limit.
fn stepped(size: u16, press: SizeAction) -> u16 {
    let next = match press {
        SizeAction::Larger => size.saturating_add(1),
        SizeAction::Smaller => size.saturating_sub(1),
        SizeAction::Default => size,
    };
    next.clamp(SIZES.0, SIZES.1)
}

impl SizeCalls {
    /// A key pressed while the window draws at `in_force`.
    pub(crate) fn press(
        &mut self,
        press: SizeAction,
        in_force: u16,
        mut send: impl FnMut(SizeCall) -> CallTag,
    ) {
        if let Some(default) = &mut self.default {
            // The size is not known until it is answered.
            match press {
                SizeAction::Default => default.presses.clear(),
                SizeAction::Larger | SizeAction::Smaller => default.presses.push(press),
            }
        } else if press == SizeAction::Default {
            self.default = Some(SentDefault {
                tag: send(SizeCall::Unset),
                is_asking: false,
                is_heard: false,
                presses: Vec::new(),
            });
        } else {
            let from = self.sets.last().map_or(in_force, |sent| sent.size);
            self.set(from, stepped(from, press), send);
        }
    }

    /// An event has told of the text size.
    pub(crate) fn heard(&mut self) {
        for sent in &mut self.sets {
            sent.is_heard = true;
        }
        if let Some(default) = &mut self.default {
            default.is_heard = true;
        }
    }

    /// The reply to `tag`, which may be none of these. `in_force` is the size the window draws
    /// at. Returns the size it is to take from the reply, where no event has told it.
    pub(crate) fn answered(
        &mut self,
        tag: CallTag,
        result: &Result<Value, ApiError>,
        in_force: u16,
        mut send: impl FnMut(SizeCall) -> CallTag,
    ) -> Option<u16> {
        if let Some(index) = self.sets.iter().position(|sent| sent.tag == tag) {
            let sent = self.sets.remove(index);
            return (result.is_ok() && !sent.is_heard).then_some(sent.size);
        }
        let mut default = self.default.take_if(|default| default.tag == tag)?;
        // Refused: it is dropped, with what was pressed since.
        let reply = result.as_ref().ok()?;
        let told = if default.is_asking {
            let record: SettingRecord = serde_json::from_value(reply.clone()).ok()?;
            Some(held(&record.value, SIZES)?)
        } else if default.is_heard {
            None
        } else {
            default.tag = send(SizeCall::Show);
            default.is_asking = true;
            self.default = Some(default);
            return None;
        };
        let now = told.unwrap_or(in_force);
        let wanted = default.presses.into_iter().fold(now, stepped);
        self.set(now, wanted, send);
        told
    }

    /// Asks for `wanted`, unless that is the size `from` already.
    fn set(&mut self, from: u16, wanted: u16, mut send: impl FnMut(SizeCall) -> CallTag) {
        if wanted == from {
            return;
        }
        self.sets.push(SentSet {
            tag: send(SizeCall::Set(wanted)),
            size: wanted,
            is_heard: false,
        });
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

    /// The server's end: every call made, each with its place as its tag.
    #[derive(Default)]
    struct Server {
        calls: Vec<SizeCall>,
        size: SizeCalls,
    }

    impl Server {
        fn press(&mut self, press: SizeAction, in_force: u16) {
            let calls = &mut self.calls;
            self.size.press(press, in_force, |call| {
                calls.push(call);
                calls.len() as CallTag
            });
        }

        fn answer(
            &mut self,
            tag: CallTag,
            result: &Result<Value, ApiError>,
            in_force: u16,
        ) -> Option<u16> {
            let calls = &mut self.calls;
            self.size.answered(tag, result, in_force, |call| {
                calls.push(call);
                calls.len() as CallTag
            })
        }
    }

    fn done() -> Result<Value, ApiError> {
        Ok(Value::Null)
    }

    fn refused() -> Result<Value, ApiError> {
        Err(ApiError {
            code: steg_sdk::ErrorCode::BadRequest,
            message: "no".to_owned(),
            candidates: Vec::new(),
        })
    }

    use SizeAction::{Default as Reset, Larger, Smaller};
    use SizeCall::{Set, Show, Unset};

    #[test]
    fn quick_presses_add_up_from_the_last_size_sent() {
        let mut server = Server::default();
        server.press(Larger, 13);
        server.press(Larger, 13);
        // The first has been heard of and answered; the second is still out.
        server.size.heard();
        assert_eq!(server.answer(1, &done(), 14), None);
        server.press(Larger, 14);
        server.press(Smaller, 14);
        assert_eq!(server.calls, [Set(14), Set(15), Set(16), Set(15)]);
    }

    #[test]
    fn nothing_is_sent_at_either_limit() {
        let mut server = Server::default();
        server.press(Smaller, 6);
        server.press(Larger, 72);
        assert_eq!(server.calls, []);
        server.press(Larger, 71);
        server.press(Larger, 71);
        assert_eq!(server.calls, [Set(72)]);
        let mut server = Server::default();
        server.press(Smaller, 7);
        server.press(Smaller, 7);
        assert_eq!(server.calls, [Set(6)]);
    }

    #[test]
    fn presses_after_an_unanswered_default_are_sent_once_the_size_is_known() {
        let mut server = Server::default();
        server.press(Reset, 20);
        server.press(Larger, 20);
        server.press(Larger, 20);
        server.press(Reset, 20);
        server.press(Larger, 20);
        server.press(Larger, 20);
        server.press(Smaller, 20);
        assert_eq!(server.calls, [Unset]);
        server.size.heard();
        assert_eq!(server.answer(1, &done(), 13), None);
        server.press(Larger, 13);
        assert_eq!(server.calls, [Unset, Set(14), Set(15)]);
    }

    #[test]
    fn with_no_event_the_replies_say_what_the_size_is() {
        let mut server = Server::default();
        server.press(Larger, 13);
        assert_eq!(server.answer(1, &done(), 13), Some(14));
        server.press(Reset, 14);
        server.press(Larger, 14);
        assert_eq!(server.answer(2, &done(), 14), None);
        let record = serde_json::json!({"name": "font-size", "value": "16", "default": "13"});
        assert_eq!(server.answer(3, &Ok(record), 14), Some(16));
        assert_eq!(server.calls, [Set(14), Unset, Show, Set(17)]);
    }

    #[test]
    fn a_refused_call_is_dropped() {
        let mut server = Server::default();
        server.press(Larger, 13);
        assert_eq!(server.answer(1, &refused(), 13), None);
        server.press(Larger, 13);
        server.press(Reset, 13);
        server.press(Larger, 13);
        assert_eq!(server.answer(3, &refused(), 13), None);
        server.press(Smaller, 13);
        assert_eq!(server.calls, [Set(14), Set(14), Unset, Set(13)]);
    }
}
