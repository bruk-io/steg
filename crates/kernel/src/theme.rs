//! A theme file's text turned into its nineteen colours, or the reason it
//! gives none (`intent/choose-terminal-colour-themes` R3). Ghostty's
//! `key = value` form; every line that is not one of the four keys is ignored.

use std::fmt;

use steg_sdk::PaletteColours;

/// The sixteen palette entries and the three other colours.
const SLOTS: usize = 19;
const BACKGROUND: usize = 0;
const FOREGROUND: usize = 1;
const SELECTION: usize = 2;
const PALETTE: usize = 3;

/// Why a file is not a usable theme. It names a line and a key, never any of
/// the file's own text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeFault {
    /// The value at this line is not `#RRGGBB` or `RRGGBB`.
    NotAColour {
        /// The line, counted from 1.
        line: usize,
        /// Which colour: 0 background, 1 foreground, 2 selection background,
        /// then 3 to 18 for palette 0 to 15.
        slot: usize,
    },
    /// No line gives this colour.
    Missing {
        /// Which colour, as above.
        slot: usize,
    },
}

fn key(slot: usize) -> String {
    match slot {
        BACKGROUND => "background".to_owned(),
        FOREGROUND => "foreground".to_owned(),
        SELECTION => "selection-background".to_owned(),
        _ => format!("palette {}", slot - PALETTE),
    }
}

impl fmt::Display for ThemeFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::NotAColour { line, slot } => {
                write!(
                    f,
                    "line {line}: {} is not a colour written #RRGGBB",
                    key(slot)
                )
            }
            Self::Missing { slot } => write!(f, "{} is missing", key(slot)),
        }
    }
}

/// `value` as `#rrggbb`, if it is six hex digits with or without a `#`.
fn colour(value: &[u8]) -> Option<String> {
    let digits = value.strip_prefix(b"#").unwrap_or(value);
    (digits.len() == 6 && digits.iter().all(u8::is_ascii_hexdigit)).then(|| {
        let digits: String = digits
            .iter()
            .map(|&b| char::from(b.to_ascii_lowercase()))
            .collect();
        format!("#{digits}")
    })
}

/// The slot and value a line gives, if it gives one of the nineteen colours.
fn colour_line(line: &[u8]) -> Option<(usize, &[u8])> {
    let line = line.trim_ascii();
    if line.starts_with(b"#") {
        return None;
    }
    let (name, value) = split_at_equals(line)?;
    let slot = match name {
        b"background" => BACKGROUND,
        b"foreground" => FOREGROUND,
        b"selection-background" => SELECTION,
        b"palette" => {
            let (index, value) = split_at_equals(value)?;
            let index: usize = std::str::from_utf8(index).ok()?.parse().ok()?;
            return (index < SLOTS - PALETTE).then_some((PALETTE + index, value));
        }
        _ => return None,
    };
    Some((slot, value))
}

fn split_at_equals(text: &[u8]) -> Option<(&[u8], &[u8])> {
    let at = text.iter().position(|&b| b == b'=')?;
    Some((text[..at].trim_ascii(), text[at + 1..].trim_ascii()))
}

/// Reads a theme from a file's bytes. The last line of a key wins.
///
/// # Errors
///
/// The first line, in the file's order, whose value is not a colour, or else
/// the first colour no line gives.
pub fn parse_theme(bytes: &[u8]) -> Result<PaletteColours, ThemeFault> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let mut found: [Option<Result<String, usize>>; SLOTS] = Default::default();
    for (number, line) in bytes.split(|&b| b == b'\n').enumerate() {
        if let Some((slot, value)) = colour_line(line) {
            found[slot] = Some(colour(value).ok_or(number + 1));
        }
    }
    let bad = found
        .iter()
        .enumerate()
        .filter_map(|(slot, found)| match found {
            Some(Err(line)) => Some((*line, slot)),
            _ => None,
        })
        .min();
    if let Some((line, slot)) = bad {
        return Err(ThemeFault::NotAColour { line, slot });
    }
    let mut colours: [String; SLOTS] = Default::default();
    for (slot, found) in found.into_iter().enumerate() {
        match found {
            Some(Ok(colour)) => colours[slot] = colour,
            _ => return Err(ThemeFault::Missing { slot }),
        }
    }
    let mut colours = colours.into_iter();
    let mut next = || colours.next().unwrap_or_default();
    Ok(PaletteColours {
        background: next(),
        foreground: next(),
        selection_background: next(),
        palette: std::array::from_fn(|_| next()),
    })
}

#[cfg(test)]
mod tests {
    use super::parse_theme;

    /// A usable theme: background `#000000`, foreground `#111111`, selection
    /// `#222222`, and palette N `#0000NN`.
    fn whole() -> String {
        let mut text = "background = #000000\nforeground = 111111\n\
                        selection-background = #222222\n"
            .to_owned();
        for n in 0..16 {
            text.push_str(&format!("palette = {n}=#0000{n:02}\n"));
        }
        text
    }

    fn reason(text: &str) -> String {
        parse_theme(text.as_bytes()).unwrap_err().to_string()
    }

    #[test]
    fn the_nineteen_colours_are_read_with_or_without_the_hash() {
        let colours = parse_theme(whole().as_bytes()).unwrap();
        assert_eq!(colours.background, "#000000");
        assert_eq!(colours.foreground, "#111111");
        assert_eq!(colours.selection_background, "#222222");
        assert_eq!(colours.palette[0], "#000000");
        assert_eq!(colours.palette[15], "#000015");
    }

    #[test]
    fn hex_is_answered_in_lower_case_and_crlf_lines_are_read() {
        let text = format!("{}background=ABCDEF\n", whole()).replace('\n', "\r\n");
        assert_eq!(parse_theme(text.as_bytes()).unwrap().background, "#abcdef");
    }

    #[test]
    fn a_line_starting_with_a_hash_is_a_comment() {
        let text = format!("{}# background = #ffffff\n  # foreground = red\n", whole());
        assert_eq!(parse_theme(text.as_bytes()).unwrap().background, "#000000");
    }

    #[test]
    fn the_last_of_a_repeated_key_wins_even_over_a_bad_one() {
        let text = format!("background = red\n{}palette = 3=#ffffff\n", whole());
        let colours = parse_theme(text.as_bytes()).unwrap();
        assert_eq!(colours.background, "#000000");
        assert_eq!(colours.palette[3], "#ffffff");
    }

    #[test]
    fn each_missing_colour_is_named() {
        for (line, key) in [
            ("background = #000000\n", "background"),
            ("foreground = 111111\n", "foreground"),
            ("selection-background = #222222\n", "selection-background"),
            ("palette = 7=#000007\n", "palette 7"),
        ] {
            let text = whole().replacen(line, "", 1);
            assert_eq!(reason(&text), format!("{key} is missing"));
        }
        assert_eq!(reason(""), "background is missing");
    }

    #[test]
    fn a_colour_in_another_form_names_its_line_and_key_and_quotes_nothing() {
        for value in [
            "red",
            "cell-foreground",
            "#fff",
            "#1234567",
            "\"#000000\"",
            "#000000 # x",
            "",
        ] {
            let text = format!("{}palette = 2={value}\n", whole());
            assert_eq!(
                reason(&text),
                "line 20: palette 2 is not a colour written #RRGGBB",
                "{value:?}"
            );
        }
    }

    #[test]
    fn the_first_bad_line_of_the_file_is_the_one_named() {
        let text = format!("{}foreground = red\nbackground = red\n", whole());
        assert_eq!(
            reason(&text),
            "line 20: foreground is not a colour written #RRGGBB"
        );
    }

    #[test]
    fn every_other_line_is_ignored() {
        let text = format!(
            "{}cursor-color = red\ncursor-text = red\nselection-foreground = red\n\
             palette = 16=red\npalette = 255=#ffffff\ncommand = rm -rf /\n\
             config-file = /etc/passwd\nnot a line\nbackground\npalette = red\n",
            whole()
        );
        assert_eq!(
            parse_theme(text.as_bytes()),
            parse_theme(whole().as_bytes())
        );
    }

    #[test]
    fn bytes_that_are_not_text_are_ignored_lines() {
        let mut bytes = vec![0xff, 0xfe, 0x00, b'\n'];
        assert!(parse_theme(&bytes).is_err());
        bytes.extend_from_slice(whole().as_bytes());
        assert!(parse_theme(&bytes).is_ok());
    }
}
