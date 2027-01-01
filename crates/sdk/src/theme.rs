//! A terminal theme as `theme.list` and `theme.show` answer it.

use serde::{Deserialize, Serialize};

/// Where a theme comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeSource {
    /// Steg ships with it.
    Builtin,
    /// It is read from a file.
    File,
}

/// A theme's nineteen colours, each written `#rrggbb`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteColours {
    /// The terminal's background.
    pub background: String,
    /// The default text colour.
    pub foreground: String,
    /// The background of selected text.
    pub selection_background: String,
    /// The sixteen colours, 0 to 15, in order.
    pub palette: [String; 16],
}

/// One theme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeRecord {
    /// The name it is chosen by.
    pub name: String,
    /// Where it comes from.
    pub source: ThemeSource,
    /// Whether it can be chosen.
    pub usable: bool,
    /// Why it cannot be chosen, when it cannot.
    pub reason: Option<String>,
    /// Its colours: absent in a list, and for a theme that is not usable.
    #[serde(flatten)]
    pub colours: Option<PaletteColours>,
}

/// A theme steg ships with, as generated from the design's data file.
#[derive(Debug, Clone, Copy)]
pub struct BuiltinTheme {
    /// The name it is chosen by.
    pub name: &'static str,
    /// The terminal's background.
    pub background: &'static str,
    /// The default text colour.
    pub foreground: &'static str,
    /// The background of selected text.
    pub selection_background: &'static str,
    /// The sixteen colours, 0 to 15, in order.
    pub palette: [&'static str; 16],
}

impl BuiltinTheme {
    /// This theme as a list gives it, with no colours.
    #[must_use]
    pub fn listed(&self) -> ThemeRecord {
        ThemeRecord {
            name: self.name.to_owned(),
            source: ThemeSource::Builtin,
            usable: true,
            reason: None,
            colours: None,
        }
    }

    /// This theme in full, colours included.
    #[must_use]
    pub fn shown(&self) -> ThemeRecord {
        ThemeRecord {
            colours: Some(PaletteColours {
                background: self.background.to_owned(),
                foreground: self.foreground.to_owned(),
                selection_background: self.selection_background.to_owned(),
                palette: self.palette.map(str::to_owned),
            }),
            ..self.listed()
        }
    }
}
