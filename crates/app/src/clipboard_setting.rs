//! The server's `program-clipboard` setting: whether what a program in a pane prints may change the
//! clipboard (`turn-off-programs-copying-to-the-clipboard` R6). The server keeps and enforces it.
//! `startup.rs` reads it once, and `window.rs` follows it from there. Unlike the other settings it
//! has no default here: the window says "off" only when the server has (R7).

use steg_sdk::TreeEvent;

use crate::palette::Choices;

/// What the server calls it.
pub(crate) const NAME: &str = "program-clipboard";

/// Its step in the palette.
pub(crate) const CHOICES: Choices = Choices {
    name: NAME,
    title: "Settings: Copy from programs",
    rows: &[("On", "on"), ("Off", "off")],
    hint: "There are two: on and off.",
};

/// A value of the setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardSetting {
    On,
    Off,
}

impl ClipboardSetting {
    const ALL: [Self; 2] = [Self::On, Self::Off];

    /// `None` for a value this app does not know.
    pub(crate) fn from_wire(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.to_wire() == value)
    }

    /// What the server calls it, which is also what the palette says.
    pub(crate) fn to_wire(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
        }
    }

    /// What `event` says the setting is now, if it is about that.
    pub(crate) fn told_by(event: &TreeEvent) -> Option<Option<Self>> {
        if let TreeEvent::SettingChanged { name, value } = event
            && name == NAME
        {
            Some(Self::from_wire(value))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use steg_sdk::ValueKind;

    use super::*;

    #[test]
    fn the_values_are_the_ones_the_server_takes_and_the_palette_offers() {
        let settings = steg_sdk::settings();
        let setting = settings.iter().find(|setting| setting.name == NAME);
        let setting = setting.expect("the server has it");
        let ValueKind::Choice(taken) = &setting.value else {
            panic!("it is no choice");
        };
        let values = ClipboardSetting::ALL.map(ClipboardSetting::to_wire);
        assert_eq!(
            taken.iter().collect::<Vec<_>>(),
            values.iter().collect::<Vec<_>>()
        );
        let offered: Vec<_> = CHOICES.rows.iter().map(|(_, value)| *value).collect();
        assert_eq!(offered, values);
        for value in ClipboardSetting::ALL {
            assert_eq!(ClipboardSetting::from_wire(value.to_wire()), Some(value));
        }
    }

    #[test]
    fn only_an_event_about_it_tells_of_it_and_an_unknown_value_is_none() {
        let changed = |name: &str, value: &str| TreeEvent::SettingChanged {
            name: name.to_owned(),
            value: value.to_owned(),
        };
        let told = ClipboardSetting::told_by(&changed(NAME, "off"));
        assert_eq!(told, Some(Some(ClipboardSetting::Off)));
        let told = ClipboardSetting::told_by(&changed(NAME, "ask"));
        assert_eq!(told, Some(None));
        assert_eq!(ClipboardSetting::told_by(&changed("font", "off")), None);
    }
}
