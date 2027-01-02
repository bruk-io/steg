//! The terminal themes chosen for light and dark windows, their colours, and what a pane is
//! drawn with under them (`choose-the-terminal-colour-themes` R8 to R11). The names are the
//! server's settings; the colours of a theme from a file are read with `theme.show`, by
//! `startup.rs` at the opening and by `window.rs` after a change. Steg's own two are the
//! design's, from `steg-ui`, and are never asked for.

use gpui::Hsla;
use serde_json::Value;
use steg_sdk::{ApiError, PaletteColours, STEG_DARK, STEG_LIGHT, ThemeRecord, TreeEvent};
use steg_ui::foundations::{self, AnsiColours, Appearance, TerminalTheme};

use crate::client::CallTag;

/// The server's setting for the theme of light windows.
pub(crate) const LIGHT_NAME: &str = "terminal-theme-light";
/// The server's setting for the theme of dark windows.
pub(crate) const DARK_NAME: &str = "terminal-theme-dark";

/// The nineteen colours of a theme from a file.
#[derive(Debug, Clone, Copy)]
struct FileColours {
    bg: Hsla,
    fg: Hsla,
    selection: Hsla,
    ansi: AnsiColours,
}

impl FileColours {
    /// `None` if any of them is not `#rrggbb`.
    fn read(colours: &PaletteColours) -> Option<Self> {
        let mut palette = [Hsla::default(); 16];
        for (to, from) in palette.iter_mut().zip(&colours.palette) {
            *to = hex(from)?;
        }
        let [
            c0,
            c1,
            c2,
            c3,
            c4,
            c5,
            c6,
            c7,
            c8,
            c9,
            c10,
            c11,
            c12,
            c13,
            c14,
            c15,
        ] = palette;
        Some(Self {
            bg: hex(&colours.background)?,
            fg: hex(&colours.foreground)?,
            selection: hex(&colours.selection_background)?,
            ansi: AnsiColours {
                black: c0,
                red: c1,
                green: c2,
                yellow: c3,
                blue: c4,
                magenta: c5,
                cyan: c6,
                white: c7,
                bright_black: c8,
                bright_red: c9,
                bright_green: c10,
                bright_yellow: c11,
                bright_blue: c12,
                bright_magenta: c13,
                bright_cyan: c14,
                bright_white: c15,
            },
        })
    }
}

fn hex(colour: &str) -> Option<Hsla> {
    let digits = colour
        .strip_prefix('#')
        .filter(|digits| digits.len() == 6)?;
    let value = u32::from_str_radix(digits, 16).ok()?;
    Some(gpui::rgb(value).into())
}

/// The theme one setting names.
#[derive(Debug, Clone)]
struct Choice {
    /// The one drawn, and its colours where it is a file's and they could be read.
    name: String,
    colours: Option<FileColours>,
    /// A later name, whose colours are asked for and not answered yet.
    asked: Option<(CallTag, String)>,
}

impl Choice {
    fn new(name: &str, colours: Option<FileColours>) -> Self {
        Self {
            name: name.to_owned(),
            colours,
            asked: None,
        }
    }

    /// The name the setting holds, answered or not.
    fn held(&self) -> &str {
        self.asked.as_ref().map_or(&self.name, |(_, name)| name)
    }
}

/// What a pane is drawn with.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Drawn {
    pub(crate) theme: TerminalTheme,
    /// The opaque colour under the terminal area. `None` under steg's own theme, where the
    /// pane's see-through fill shows (R11).
    pub(crate) ground: Option<Hsla>,
}

/// The two chosen themes. A window starts with steg's own.
#[derive(Debug, Clone)]
pub(crate) struct TerminalThemes {
    light: Choice,
    dark: Choice,
}

impl Default for TerminalThemes {
    fn default() -> Self {
        Self {
            light: Choice::new(STEG_LIGHT.name, None),
            dark: Choice::new(STEG_DARK.name, None),
        }
    }
}

fn is_built_in(name: &str) -> bool {
    name == STEG_LIGHT.name || name == STEG_DARK.name
}

/// The colours a `theme.show` reply gives. `None` for a refusal, an older server's among
/// them, and for a theme that cannot be used: steg's own is drawn then.
fn shown(result: &Result<Value, ApiError>) -> Option<FileColours> {
    let record: ThemeRecord = serde_json::from_value(result.as_ref().ok()?.clone()).ok()?;
    FileColours::read(record.colours.as_ref()?)
}

impl TerminalThemes {
    /// What the two settings say at the opening, `None` for one the server does not have.
    /// `show` calls `theme.show`, and is called only for a name that is not built in.
    ///
    /// # Errors
    /// What `show` fails with, which is a lost connection and not a refusal.
    pub(crate) fn at_start<E>(
        light: Option<&str>,
        dark: Option<&str>,
        mut show: impl FnMut(&str) -> Result<Result<Value, ApiError>, E>,
    ) -> Result<Self, E> {
        let mut choose = |name: &str| {
            let colours = if is_built_in(name) {
                None
            } else {
                shown(&show(name)?)
            };
            Ok::<_, E>(Choice::new(name, colours))
        };
        Ok(Self {
            light: choose(light.unwrap_or(STEG_LIGHT.name))?,
            dark: choose(dark.unwrap_or(STEG_DARK.name))?,
        })
    }

    /// The name the setting for windows in `appearance` holds.
    pub(crate) fn name(&self, appearance: Appearance) -> &str {
        match appearance {
            Appearance::Light => self.light.held(),
            Appearance::Dark => self.dark.held(),
        }
    }

    /// Takes `event` if it is about either setting. A file's theme is drawn once `send` has
    /// been answered, and what was drawn before stays until then. The other setting is asked
    /// for again when it holds the same name, since its kept colours have changed too and no
    /// event says so. True if what is drawn changed at once.
    pub(crate) fn told_by(
        &mut self,
        event: &TreeEvent,
        mut send: impl FnMut(&str) -> CallTag,
    ) -> bool {
        let TreeEvent::SettingChanged { name, value } = event else {
            return false;
        };
        let (changed, other) = match name.as_str() {
            LIGHT_NAME => (&mut self.light, &mut self.dark),
            DARK_NAME => (&mut self.dark, &mut self.light),
            _ => return false,
        };
        if is_built_in(value) {
            *changed = Choice::new(value, None);
            return true;
        }
        changed.asked = Some((send(value), value.clone()));
        if other.held() == value {
            other.asked = Some((send(value), value.clone()));
        }
        false
    }

    /// Takes the reply to `tag`. False if it is not the latest asked for either setting.
    pub(crate) fn answered(&mut self, tag: CallTag, result: &Result<Value, ApiError>) -> bool {
        for choice in [&mut self.light, &mut self.dark] {
            if let Some((_, name)) = choice.asked.take_if(|(asked, _)| *asked == tag) {
                choice.name = name;
                choice.colours = shown(result);
                return true;
            }
        }
        false
    }

    /// What a window in `appearance` draws its panes with, the cursor in `session`'s colour.
    pub(crate) fn drawn(&self, appearance: Appearance, session: Hsla) -> Drawn {
        let (choice, own) = match appearance {
            Appearance::Light => (&self.light, STEG_LIGHT.name),
            Appearance::Dark => (&self.dark, STEG_DARK.name),
        };
        let stegs_own = |appearance| match appearance {
            Appearance::Light => foundations::steg_light(session),
            Appearance::Dark => foundations::steg_dark(session),
        };
        let theme = if choice.name == own {
            None
        } else if choice.name == STEG_LIGHT.name {
            Some(stegs_own(Appearance::Light))
        } else if choice.name == STEG_DARK.name {
            Some(stegs_own(Appearance::Dark))
        } else {
            choice.colours.map(|colours| TerminalTheme {
                bg: colours.bg,
                bg_inactive: colours.bg,
                fg: colours.fg,
                cursor: session,
                selection: colours.selection,
                ansi: colours.ansi,
            })
        };
        match theme {
            Some(theme) => Drawn {
                theme,
                ground: Some(theme.bg),
            },
            None => Drawn {
                theme: stegs_own(appearance),
                ground: None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use serde_json::json;
    use steg_sdk::ErrorCode;

    use super::*;

    const DARK: Appearance = Appearance::Dark;
    const LIGHT: Appearance = Appearance::Light;

    fn record(name: &str, background: &str) -> Result<Value, ApiError> {
        Ok(json!({
            "name": name, "source": "file", "usable": true, "reason": null,
            "background": background, "foreground": "#010203",
            "selection_background": "#040506", "palette": vec!["#0a0b0c"; 16],
        }))
    }

    fn refused() -> Result<Value, ApiError> {
        Err(ApiError::new(ErrorCode::NoSuchTarget, "no"))
    }

    fn colour(value: u32) -> Hsla {
        gpui::rgb(value).into()
    }

    fn changed(name: &str, value: &str) -> TreeEvent {
        TreeEvent::SettingChanged {
            name: name.to_owned(),
            value: value.to_owned(),
        }
    }

    fn at_start(
        light: Option<&str>,
        dark: Option<&str>,
        show: impl Fn(&str) -> Result<Value, ApiError>,
    ) -> (TerminalThemes, Vec<String>) {
        let mut asked = Vec::new();
        let themes = TerminalThemes::at_start(light, dark, |name| {
            asked.push(name.to_owned());
            Ok::<_, Infallible>(show(name))
        });
        (themes.expect("it cannot fail"), asked)
    }

    /// What each window fills its terminal areas with.
    fn grounds(themes: &TerminalThemes) -> [Option<Hsla>; 2] {
        [LIGHT, DARK].map(|appearance| themes.drawn(appearance, gpui::red()).ground)
    }

    #[test]
    fn stegs_own_theme_for_the_appearance_fills_nothing_and_every_other_fills() {
        let (themes, asked) = at_start(None, None, |_| refused());
        assert!(asked.is_empty());
        assert_eq!(grounds(&themes), [None, None]);
        let light = themes.drawn(LIGHT, gpui::red()).theme;
        assert_eq!(light.fg, foundations::steg_light(gpui::red()).fg);

        // Each of steg's own for the other appearance is another theme there.
        let (themes, asked) = at_start(Some("steg dark"), Some("steg light"), |_| refused());
        assert!(asked.is_empty());
        let dark = foundations::steg_dark(gpui::red()).bg;
        let light = foundations::steg_light(gpui::red()).bg;
        assert_eq!(grounds(&themes), [Some(dark), Some(light)]);

        let (themes, asked) = at_start(Some("night"), None, |name| record(name, "#112233"));
        assert_eq!(asked, ["night"]);
        assert_eq!(grounds(&themes), [Some(colour(0x11_2233)), None]);
    }

    #[test]
    fn a_files_theme_has_its_own_colours_and_the_sessions_cursor() {
        let (themes, _) = at_start(None, Some("night"), |name| record(name, "#112233"));
        let theme = themes.drawn(DARK, gpui::green()).theme;
        assert_eq!(theme.bg, colour(0x11_2233));
        assert_eq!(theme.bg_inactive, theme.bg);
        assert_eq!(theme.fg, colour(0x01_0203));
        assert_eq!(theme.selection, colour(0x04_0506));
        assert_eq!(theme.ansi.bright_white, colour(0x0a_0b0c));
        assert_eq!(theme.cursor, gpui::green());
    }

    #[test]
    fn a_refused_or_unreadable_theme_is_stegs_own() {
        for answer in [
            refused(),
            Ok(json!("night")),
            record("night", "#12"),
            record("night", "#12345g"),
        ] {
            let (themes, _) = at_start(Some("night"), Some("night"), |_| answer.clone());
            assert_eq!(grounds(&themes), [None, None], "{answer:?}");
        }
    }

    #[test]
    fn only_the_latest_reply_for_a_setting_counts() {
        let mut themes = TerminalThemes::default();
        let mut tags = 0;
        let mut send = |_: &str| {
            tags += 1;
            tags
        };
        assert!(!themes.told_by(&changed(DARK_NAME, "one"), &mut send));
        assert!(!themes.told_by(&changed(DARK_NAME, "two"), &mut send));
        // Nothing is drawn differently until it is answered.
        assert_eq!(grounds(&themes), [None, None]);
        assert!(themes.answered(2, &record("two", "#222222")));
        assert!(!themes.answered(1, &record("one", "#111111")));
        assert_eq!(grounds(&themes), [None, Some(colour(0x22_2222))]);
        // Nor after steg's own has been chosen since.
        assert!(!themes.told_by(&changed(DARK_NAME, "one"), &mut send));
        assert!(themes.told_by(&changed(DARK_NAME, "steg dark"), &mut send));
        assert!(!themes.answered(3, &record("one", "#111111")));
        assert_eq!(grounds(&themes), [None, None]);
    }

    #[test]
    fn the_other_setting_is_asked_again_when_it_holds_the_same_name() {
        let mut themes = TerminalThemes::default();
        let mut sent = Vec::new();
        let mut send = |name: &str| {
            sent.push(name.to_owned());
            sent.len() as CallTag
        };
        themes.told_by(&changed(LIGHT_NAME, "night"), &mut send);
        // The same name while the first is still unanswered.
        themes.told_by(&changed(DARK_NAME, "night"), &mut send);
        themes.told_by(&changed("appearance", "dark"), &mut send);
        assert_eq!(sent, ["night"; 3]);
        assert!(!themes.answered(1, &record("night", "#111111")));
        assert!(themes.answered(3, &record("night", "#333333")));
        assert!(themes.answered(2, &record("night", "#333333")));
        assert_eq!(grounds(&themes), [Some(colour(0x33_3333)); 2]);
    }
}
