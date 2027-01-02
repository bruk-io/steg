//! The server's `scrollback-lines` setting: the lines of history a new pane keeps
//! (`keep-more-scrollback` R7, R8). It is the server's to keep. `startup.rs` reads it once, and
//! `window.rs` follows it from there.

use steg_sdk::{MAX_SCROLLBACK_LINES, TreeEvent};

/// What the server calls it.
pub(crate) const NAME: &str = "scrollback-lines";

/// What its step in the palette is called in the input.
pub(crate) const TITLE: &str = "Settings: Scrollback";

/// What the step says when what is typed is no number it takes.
pub(crate) const HINT: &str = "Type a number from 0 to 50,000.";

/// The values its step lists, whatever is in force.
const LISTED: [usize; 4] = [1_000, 10_000, 25_000, 50_000];

/// The value the server writes as `value`, or none for what is no number of lines.
pub(crate) fn from_wire(value: &str) -> Option<usize> {
    value.parse().ok()
}

/// What `event` says the setting is now, if it is about that.
pub(crate) fn told_by(event: &TreeEvent) -> Option<usize> {
    if let TreeEvent::SettingChanged { name, value } = event
        && name == NAME
    {
        from_wire(value)
    } else {
        None
    }
}

/// The number `typed` asks for, if it is a whole one the setting takes.
fn typed_number(typed: &str) -> Option<usize> {
    let is_digits = !typed.is_empty() && typed.bytes().all(|byte| byte.is_ascii_digit());
    let number = is_digits.then(|| typed.parse().ok()).flatten()?;
    (number <= MAX_SCROLLBACK_LINES).then_some(number)
}

/// The values the step lists while `typed` is in it and `in_force` is the setting's: a typed
/// number alone, and with nothing typed the four and the one in force, the lowest first.
pub(crate) fn rows(typed: &str, in_force: Option<usize>) -> Vec<usize> {
    if !typed.is_empty() {
        return typed_number(typed).into_iter().collect();
    }
    let mut rows = LISTED.to_vec();
    rows.extend(in_force.filter(|value| !LISTED.contains(value)));
    rows.sort_unstable();
    rows
}

/// What the row that sets `value` says at its far end. A lower value drops no history (R9).
pub(crate) fn note(value: usize, in_force: Option<usize>) -> &'static str {
    match in_force {
        Some(in_force) if value == in_force => "current",
        Some(in_force) if value < in_force => "new panes only",
        Some(_) | None => "",
    }
}

/// `lines` in words, as "10,000 lines".
pub(crate) fn words(lines: usize) -> String {
    let digits = lines.to_string();
    let mut grouped = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    let noun = if lines == 1 { "line" } else { "lines" };
    format!("{grouped} {noun}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_said_with_their_thousands_marked() {
        for (lines, said) in [
            (0, "0 lines"),
            (1, "1 line"),
            (999, "999 lines"),
            (1_000, "1,000 lines"),
            (10_000, "10,000 lines"),
            (50_000, "50,000 lines"),
        ] {
            assert_eq!(words(lines), said);
        }
    }

    #[test]
    fn the_setting_the_server_has_is_this_one_with_its_default_among_the_rows() {
        let settings = steg_sdk::settings();
        let setting = settings.iter().find(|setting| setting.name == NAME);
        let default = from_wire(setting.expect("the server has it").default);
        assert!(LISTED.contains(&default.expect("a number")));
        assert!(LISTED.iter().all(|value| *value <= MAX_SCROLLBACK_LINES));
        assert!(HINT.contains(words(MAX_SCROLLBACK_LINES).trim_end_matches(" lines")));
    }

    #[test]
    fn only_an_event_about_this_setting_tells_of_it() {
        let changed = |name: &str| TreeEvent::SettingChanged {
            name: name.to_owned(),
            value: "500".to_owned(),
        };
        assert_eq!(told_by(&changed(NAME)), Some(500));
        assert_eq!(told_by(&changed("font")), None);
    }
}
