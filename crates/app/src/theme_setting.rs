//! The server's `appearance` setting: whether the window is dark, light or the same as macOS (R60).
//! It is the server's to keep. `startup.rs` reads it once, and `window.rs` follows it from there.

use steg_sdk::TreeEvent;
use steg_ui::foundations::Appearance;

/// What the server calls it.
pub(crate) const NAME: &str = "appearance";

/// A value of the setting. What this app does not know counts as the first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ThemeSetting {
    #[default]
    FollowsMacos,
    Dark,
    Light,
}

impl ThemeSetting {
    /// Every value, in the order the palette lists them.
    pub(crate) const ALL: [Self; 3] = [Self::FollowsMacos, Self::Dark, Self::Light];

    pub(crate) fn from_wire(value: &str) -> Self {
        let known = Self::ALL.into_iter().find(|known| known.to_wire() == value);
        known.unwrap_or_default()
    }

    pub(crate) fn to_wire(self) -> &'static str {
        match self {
            Self::FollowsMacos => "system",
            Self::Dark => "dark",
            Self::Light => "light",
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

    /// Whether the window is light or dark, when macOS is as `macos` says.
    pub(crate) fn appearance(self, macos: Appearance) -> Appearance {
        match self {
            Self::FollowsMacos => macos,
            Self::Dark => Appearance::Dark,
            Self::Light => Appearance::Light,
        }
    }

    /// Its row in the palette.
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::FollowsMacos => "Follows macOS",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }

    /// What the action that changes it says it is.
    pub(crate) fn words(self) -> &'static str {
        match self {
            Self::FollowsMacos => "follows macOS",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

#[cfg(test)]
mod tests {
    use steg_sdk::ValueKind;

    use super::*;

    #[test]
    fn the_window_is_as_the_setting_says_and_as_macos_when_it_says_nothing_known() {
        let (dark, light) = (Appearance::Dark, Appearance::Light);
        for (value, under_dark, under_light) in [
            ("system", dark, light),
            ("dark", dark, dark),
            ("light", light, light),
            ("sepia", dark, light),
            ("", dark, light),
        ] {
            let setting = ThemeSetting::from_wire(value);
            assert_eq!(setting.appearance(dark), under_dark, "{value}");
            assert_eq!(setting.appearance(light), under_light, "{value}");
        }
    }

    #[test]
    fn the_values_are_the_ones_the_server_takes() {
        let settings = steg_sdk::settings();
        let setting = settings.iter().find(|setting| setting.name == NAME);
        let setting = setting.expect("the server has it");
        assert_eq!(setting.default, ThemeSetting::default().to_wire());
        let ValueKind::Choice(taken) = &setting.value else {
            panic!("it is no choice");
        };
        assert_eq!(taken.len(), ThemeSetting::ALL.len());
        for value in ThemeSetting::ALL {
            assert!(taken.iter().any(|taken| taken == value.to_wire()));
            assert_eq!(ThemeSetting::from_wire(value.to_wire()), value);
        }
    }

    #[test]
    fn only_an_event_about_this_setting_tells_of_it() {
        let changed = |name: &str| TreeEvent::SettingChanged {
            name: name.to_owned(),
            value: "dark".to_owned(),
        };
        let told = ThemeSetting::told_by(&changed(NAME));
        assert_eq!(told, Some(ThemeSetting::Dark));
        assert_eq!(ThemeSetting::told_by(&changed("font")), None);
    }
}
