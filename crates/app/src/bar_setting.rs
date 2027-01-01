//! The server's `bar-position` setting: whether the window's bar is along the top or down the
//! side (`put-the-bar-on-the-side` R2). It is the server's to keep. `startup.rs` reads it once, and
//! `window.rs` follows it from there. A server that does not have it gives no position, which is
//! drawn as the top bar (R6).

use gpui::{App, Global};
use steg_sdk::TreeEvent;

use crate::palette;

/// What the server calls it.
pub(crate) const NAME: &str = "bar-position";

/// Its step in the palette (`put-the-bar-on-the-side` R5).
pub(crate) const CHOICES: palette::Choices = palette::Choices {
    name: NAME,
    title: "Settings: Bar position",
    rows: &[("Top", "top"), ("Side", "side")],
    hint: "There are two: top and side.",
};

/// A value of the setting. What this app does not know counts as the first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BarPosition {
    #[default]
    Top,
    Side,
}

impl BarPosition {
    const ALL: [Self; 2] = [Self::Top, Self::Side];

    pub(crate) fn from_wire(value: &str) -> Self {
        let known = Self::ALL.into_iter().find(|known| known.to_wire() == value);
        known.unwrap_or_default()
    }

    pub(crate) fn to_wire(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Side => "side",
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

/// The last position the app was told, by any window's server: where a window opened later has
/// the bar while it connects.
#[derive(Default)]
pub(crate) struct Remembered(Option<BarPosition>);

impl Global for Remembered {}

pub(crate) fn remember(cx: &mut App, position: BarPosition) {
    cx.set_global(Remembered(Some(position)));
}

pub(crate) fn remembered(cx: &App) -> Option<BarPosition> {
    cx.try_global::<Remembered>().and_then(|told| told.0)
}

#[cfg(test)]
mod tests {
    use steg_sdk::ValueKind;

    use super::*;

    #[test]
    fn the_values_are_the_ones_the_server_takes() {
        let settings = steg_sdk::settings();
        let setting = settings.iter().find(|setting| setting.name == NAME);
        let setting = setting.expect("the server has it");
        assert_eq!(setting.default, BarPosition::default().to_wire());
        let ValueKind::Choice(taken) = &setting.value else {
            panic!("it is no choice");
        };
        assert_eq!(taken.len(), BarPosition::ALL.len());
        for value in BarPosition::ALL {
            assert!(taken.iter().any(|taken| taken == value.to_wire()));
            assert_eq!(BarPosition::from_wire(value.to_wire()), value);
        }
    }

    #[test]
    fn only_an_event_about_this_setting_tells_of_it() {
        let changed = |name: &str| TreeEvent::SettingChanged {
            name: name.to_owned(),
            value: "side".to_owned(),
        };
        let told = BarPosition::told_by(&changed(NAME));
        assert_eq!(told, Some(BarPosition::Side));
        assert_eq!(BarPosition::told_by(&changed("font")), None);
    }
}
