//! The server's `option-key` setting: whether Option with a printable key types the character the
//! keyboard layout gives, or acts as Alt (`type-as-in-any-mac-terminal` R1). It is the server's to
//! keep. `startup.rs` reads it once, and `window.rs` follows it from there.

use steg_sdk::TreeEvent;

use crate::palette::Choices;

/// What the server calls it.
pub(crate) const NAME: &str = "option-key";

/// Its step in the palette.
pub(crate) const CHOICES: Choices = Choices {
    name: NAME,
    title: "Settings: Option key",
    rows: &[("Characters", "characters"), ("Alt", "alt")],
    hint: "There are two: characters and alt.",
};

/// A value of the setting. What this app does not know counts as the first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OptionKey {
    #[default]
    Characters,
    Alt,
}

impl OptionKey {
    pub(crate) fn from_wire(value: &str) -> Self {
        let known = [Self::Characters, Self::Alt]
            .into_iter()
            .find(|known| known.to_wire() == value);
        known.unwrap_or_default()
    }

    pub(crate) fn to_wire(self) -> &'static str {
        match self {
            Self::Characters => "characters",
            Self::Alt => "alt",
        }
    }

    /// What `event` says the setting is now, if it is about that.
    pub(crate) fn told_by(event: &TreeEvent) -> Option<Self> {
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
    use super::*;

    #[test]
    fn each_value_reads_back_and_an_unknown_one_counts_as_characters() {
        for value in [OptionKey::Characters, OptionKey::Alt] {
            assert_eq!(OptionKey::from_wire(value.to_wire()), value);
        }
        assert_eq!(OptionKey::from_wire("meta"), OptionKey::Characters);
    }

    #[test]
    fn the_palette_offers_every_value_in_order() {
        let offered: Vec<_> = CHOICES.rows.iter().map(|(_, value)| *value).collect();
        let values = [OptionKey::Characters, OptionKey::Alt].map(OptionKey::to_wire);
        assert_eq!(offered, values);
    }

    #[test]
    fn only_a_change_of_option_key_tells_it() {
        let changed = |name: &str| TreeEvent::SettingChanged {
            name: name.to_owned(),
            value: "alt".to_owned(),
        };
        assert_eq!(OptionKey::told_by(&changed(NAME)), Some(OptionKey::Alt));
        assert_eq!(OptionKey::told_by(&changed("appearance")), None);
    }
}
