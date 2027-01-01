//! The bytes a key sends: [`encode_key`], for a key with the Ctrl, Alt and
//! Shift held with it, and the named-key table doc-2's `pane send --key` and
//! the app's own keyboard handling both need (TASK-1.90, open question 2(a)): one
//! table, in the one package both are allowed to depend on (doc-16's own
//! dependency table - `app` may depend on `sdk` and `ui` only, never the
//! kernel; `server` depends on the kernel and `sdk` - so `sdk` is the
//! only package that removes the duplication rather than moving it).
//!
//! This is a straight lift of `crates/app/src/keys.rs`'s own
//! `named_key_bytes` match arms, with the same byte sequences and the
//! same key names - a move, not a rewrite. What only the app knows (Cmd and
//! fn, a keystroke's text, which of Option's characters count) stays in
//! `crates/app/src/keys.rs`'s own `key_to_bytes`.
//!
//! The level 1 half of [`encode_key`], for a program that has asked for the
//! kitty keyboard protocol's flag 1, "disambiguate escape codes", is written
//! from the protocol's publication
//! (<https://sw.kovidgoyal.net/kitty/keyboard-protocol/>) and
//! `press-shift-return-and-other-exact-keys` R3 to R7.
//!
//! The xterm modifier numbers are from xterm's `ctlseqs`, "PC-Style Function
//! Keys" (<https://invisible-island.net/xterm/ctlseqs/ctlseqs.html>), and the
//! control bytes are the classic ASCII C0 derivation. Nothing was read from a
//! GPL terminal (doc-13 R59).
//!
//! `pane send --key` names two kinds of modified key, lower case and joined
//! by `+`: `ctrl+a` to `ctrl+z` and `shift+tab`
//! (`send-a-prompt-or-interrupt-to-a-pane` R1, R3). Alt and every other
//! modified key are unknown names. The window never asks for them by name:
//! GPUI gives a key and its modifiers apart.
//!
//! No I/O, no `gpui` type, in keeping with the sdk's own rules (doc-16
//! R102, R106).

/// The modifiers held with a key, as plain values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyModifiers {
    /// Control is held.
    pub control: bool,
    /// Alt is held. Whether Option counts as Alt is the caller's to say.
    pub alt: bool,
    /// Shift is held.
    pub shift: bool,
}

/// The bytes `key` sends with `modifiers` held, or `None` if the key and its
/// modifiers have none of their own: typed text is the caller's to send.
///
/// `key` is a named key (`"enter"`, `"left"`, `"f1"`) or a character, with
/// `"space"` for the space bar, and without Shift for a letter.
///
/// `disambiguate_keys` says whether the keyboard protocol is in force: the
/// program in front has asked for level 1. With it off, the bytes are, in
/// order, each one reached only when those before it gave nothing:
///
/// 1. Control with a letter, `space` or one of `[` `\` `]` `^` `_` `?`: the
///    control byte.
/// 2. Alt alone with Left, Right or Backspace: `ESC b`, `ESC f`, `ESC DEL`.
/// 3. Any modifier with an arrow, Home, End, Page Up, Page Down or Delete: the
///    xterm form.
/// 4. An unmodified arrow, Home or End with `application_cursor_keys` on: the
///    `SS3` form ([`bare_cursor_key_bytes`]).
/// 5. A named key: [`named_key_bytes`], which drops every modifier but Shift
///    on Tab.
/// 6. Alt without Control with one character or `space`: `ESC` and the key, a letter upper
///    case with Shift.
///
/// With it on, these come first, where `n` is 1, plus 1 for Shift, 2 for Alt
/// and 4 for Control, and every other key sends what it sends with it off:
///
/// - Escape: `CSI 27 u`, or `CSI 27 ; n u` with a modifier.
/// - Enter, Tab and Backspace with a modifier: `CSI 13 ; n u`,
///   `CSI 9 ; n u` and `CSI 127 ; n u`.
/// - Any modifier with an arrow, Home, End, Page Up, Page Down, Insert, Delete
///   or F1 to F12: the publication's form with `n`.
/// - A character or `space` with Control or Alt: `CSI code ; n u`, where
///   `code` is the character, lower case for a letter.
///
/// A character with no modifier or with Shift alone is text either way. A
/// shifted punctuation character that arrives with Shift already cleared is
/// reported as the character given (the spec's C5).
#[must_use]
pub fn encode_key(
    key: &str,
    modifiers: KeyModifiers,
    application_cursor_keys: bool,
    disambiguate_keys: bool,
) -> Option<Vec<u8>> {
    if disambiguate_keys && let Some(bytes) = disambiguated_key_bytes(key, modifiers) {
        return Some(bytes);
    }

    let KeyModifiers {
        control,
        alt,
        shift,
    } = modifiers;

    if control && let Some(byte) = control_byte(key) {
        return Some(vec![byte]);
    }
    if let Some(bytes) = alt_word_motion_bytes(key, modifiers) {
        return Some(bytes);
    }
    if let Some(bytes) = modified_named_key_bytes(key, modifiers) {
        return Some(bytes);
    }
    if !(control || alt || shift)
        && let Some(bytes) = bare_cursor_key_bytes(key, application_cursor_keys)
    {
        return Some(bytes);
    }
    if let Some(bytes) = named_key_bytes(key, shift) {
        return Some(bytes);
    }
    // A longer name is a named key with no bytes of its own, not text to send.
    if control || !alt || !(key == "space" || key.chars().count() == 1) {
        return None;
    }

    let mut bytes = vec![0x1b];
    match key.as_bytes() {
        // A letter's own key stays lower case with Shift held, so it is upper
        // cased here. Other shifted keys already arrive as the shifted
        // character.
        [letter @ b'a'..=b'z'] if shift => bytes.push(letter.to_ascii_uppercase()),
        _ if key == "space" => bytes.push(b' '),
        _ => bytes.extend_from_slice(key.as_bytes()),
    }
    Some(bytes)
}

/// The number the protocol and xterm give the modifiers held: 1, plus 1 for
/// Shift, 2 for Alt and 4 for Control.
fn modifier_number(modifiers: KeyModifiers) -> u32 {
    1 + u32::from(modifiers.shift) + 2 * u32::from(modifiers.alt) + 4 * u32::from(modifiers.control)
}

/// The bytes of `key` where the keyboard protocol's level 1 says something
/// other than the legacy encoding, or `None` where the legacy bytes stand.
fn disambiguated_key_bytes(key: &str, modifiers: KeyModifiers) -> Option<Vec<u8>> {
    let n = modifier_number(modifiers);
    let modified = n > 1;
    let csi_u = |code: u32| {
        if modified {
            format!("\x1b[{code};{n}u").into_bytes()
        } else {
            format!("\x1b[{code}u").into_bytes()
        }
    };

    match key {
        "escape" => return Some(csi_u(27)),
        "enter" => return modified.then(|| csi_u(13)),
        "tab" => return modified.then(|| csi_u(9)),
        "backspace" => return modified.then(|| csi_u(127)),
        _ => {}
    }
    if let Some(bytes) = modified_named_key_bytes(key, modifiers) {
        return Some(bytes);
    }
    if let Some(bytes) = modified_insert_or_function_key_bytes(key, n) {
        return modified.then_some(bytes);
    }
    if !(modifiers.control || modifiers.alt) {
        return None;
    }
    text_key_code(key).map(csi_u)
}

/// The publication's modified form of Insert or F1 to F12, with the modifier
/// number `n`. F3 is `CSI 13 ~`, not `CSI R`, which a cursor position report
/// also is.
fn modified_insert_or_function_key_bytes(key: &str, n: u32) -> Option<Vec<u8>> {
    if let Some(letter) = match key {
        "f1" => Some('P'),
        "f2" => Some('Q'),
        "f4" => Some('S'),
        _ => None,
    } {
        return Some(format!("\x1b[1;{n}{letter}").into_bytes());
    }

    let code = match key {
        "insert" => 2,
        "f3" => 13,
        "f5" => 15,
        "f6" => 17,
        "f7" => 18,
        "f8" => 19,
        "f9" => 20,
        "f10" => 21,
        "f11" => 23,
        "f12" => 24,
        _ => return None,
    };
    Some(format!("\x1b[{code};{n}~").into_bytes())
}

/// The code the protocol reports a text key by: its character without Shift,
/// lower case for a letter. `None` for a named key.
fn text_key_code(key: &str) -> Option<u32> {
    if key == "space" {
        return Some(u32::from(' '));
    }
    let mut characters = key.chars();
    match (characters.next(), characters.next()) {
        (Some(character), None) => character.to_lowercase().next().map(u32::from),
        _ => None,
    }
}

/// The C0 control byte for `key` held with Control, or `None` if `key` isn't
/// on that table: a letter's code point `& 0x1f`, and the punctuation every
/// terminal gives its own control byte. `[` is the byte Escape sends and `?`
/// the byte Backspace sends, both ambiguities of the convention itself.
fn control_byte(key: &str) -> Option<u8> {
    match key {
        "space" => Some(0x00),
        "[" => Some(0x1b),
        "\\" => Some(0x1c),
        "]" => Some(0x1d),
        "^" => Some(0x1e),
        "_" => Some(0x1f),
        "?" => Some(0x7f),
        _ => match key.as_bytes() {
            [letter] if letter.is_ascii_alphabetic() => Some(letter.to_ascii_uppercase() & 0x1f),
            _ => None,
        },
    }
}

/// Alt alone (no Control, no Shift) with Left, Right or Backspace: word back,
/// word forward and delete word back, as macOS Terminal.app sends them and
/// zsh's default `bindkey` table binds them. With another modifier as well
/// these keys use the xterm form.
fn alt_word_motion_bytes(key: &str, modifiers: KeyModifiers) -> Option<Vec<u8>> {
    if !modifiers.alt || modifiers.control || modifiers.shift {
        return None;
    }
    match key {
        "left" => Some(b"\x1bb".to_vec()),
        "right" => Some(b"\x1bf".to_vec()),
        "backspace" => Some(b"\x1b\x7f".to_vec()),
        _ => None,
    }
}

/// The xterm modifier form for an arrow, Home, End, Page Up, Page Down or
/// Delete: `CSI 1 ; n <letter>` or `CSI <code> ; n ~`, where `n` is 1, plus 1
/// for Shift, 2 for Alt and 4 for Control. `None` with no modifier held, and
/// for every other key.
fn modified_named_key_bytes(key: &str, modifiers: KeyModifiers) -> Option<Vec<u8>> {
    if !(modifiers.shift || modifiers.control || modifiers.alt) {
        return None;
    }
    let n = modifier_number(modifiers);

    if let Some(letter) = match key {
        "up" => Some('A'),
        "down" => Some('B'),
        "right" => Some('C'),
        "left" => Some('D'),
        "home" => Some('H'),
        "end" => Some('F'),
        _ => None,
    } {
        return Some(format!("\x1b[1;{n}{letter}").into_bytes());
    }

    let code = match key {
        "pageup" => 5,
        "pagedown" => 6,
        "delete" => 3,
        _ => return None,
    };
    Some(format!("\x1b[{code};{n}~").into_bytes())
}

/// The fixed byte sequence for a named, non-printable key, or `None` if
/// `name` isn't one of them. `shift` only ever changes one entry
/// (`"tab"`, whose shifted form is "back tab", CSI `Z`) - every other
/// named key's own modifiers are dropped, not encoded, the same choice
/// `crates/app/src/keys.rs`'s own copy of this function already made and
/// still documents for its own callers.
///
/// `shift` is always `false` from `pane send --key`, which spells it in the
/// name (`"shift+tab"`) - the parameter serves the app's own real Shift+Tab
/// keystroke.
#[must_use]
pub fn named_key_bytes(name: &str, shift: bool) -> Option<Vec<u8>> {
    if let Some(byte) = control_letter_byte(name) {
        return Some(vec![byte]);
    }
    let bytes: &[u8] = match name {
        "enter" => b"\r",
        "tab" if shift => b"\x1b[Z",
        "shift+tab" => b"\x1b[Z",
        "tab" => b"\t",
        "backspace" => b"\x7f",
        "escape" => b"\x1b",
        "left" => b"\x1b[D",
        "right" => b"\x1b[C",
        "up" => b"\x1b[A",
        "down" => b"\x1b[B",
        "home" => b"\x1b[H",
        "end" => b"\x1b[F",
        "pageup" => b"\x1b[5~",
        "pagedown" => b"\x1b[6~",
        "insert" => b"\x1b[2~",
        "delete" => b"\x1b[3~",
        "f1" => b"\x1bOP",
        "f2" => b"\x1bOQ",
        "f3" => b"\x1bOR",
        "f4" => b"\x1bOS",
        "f5" => b"\x1b[15~",
        "f6" => b"\x1b[17~",
        "f7" => b"\x1b[18~",
        "f8" => b"\x1b[19~",
        "f9" => b"\x1b[20~",
        "f10" => b"\x1b[21~",
        "f11" => b"\x1b[23~",
        "f12" => b"\x1b[24~",
        _ => return None,
    };
    Some(bytes.to_vec())
}

/// The C0 control byte `ctrl+a` to `ctrl+z` names (0x01 to 0x1a), or `None`.
fn control_letter_byte(name: &str) -> Option<u8> {
    match name.strip_prefix("ctrl+")?.as_bytes() {
        [letter @ b'a'..=b'z'] => Some(letter - b'a' + 1),
        _ => None,
    }
}

/// The bytes of an unmodified arrow, Home or End while the program has asked
/// for application cursor keys (DECCKM): the `SS3` form. `None` with the mode
/// off and for every other key, where [`named_key_bytes`] answers. The window
/// and `pane send --key` both ask this first (`a-terminal-to-use-every-day`
/// R10).
///
/// Home and End are included, beyond R10's "arrows": `infocmp xterm-256color`
/// gives `khome=\EOH` and `kend=\EOF` under the same `smkx` as the arrows, so
/// `vim` and `less` do not know the `CSI` forms while the mode is on.
#[must_use]
pub fn bare_cursor_key_bytes(name: &str, application_cursor_keys: bool) -> Option<Vec<u8>> {
    if !application_cursor_keys {
        return None;
    }
    let bytes: &[u8] = match name {
        "up" => b"\x1bOA",
        "down" => b"\x1bOB",
        "right" => b"\x1bOC",
        "left" => b"\x1bOD",
        "home" => b"\x1bOH",
        "end" => b"\x1bOF",
        _ => return None,
    };
    Some(bytes.to_vec())
}

/// Every name [`named_key_bytes`] maps (with `shift: false`, the only
/// form `pane send --key` can ever ask for) - the closed set doc-2's
/// `--key <name>` names, and the source `pane.send`'s own
/// `ValueKind::Choice` is built from (crates/sdk/src/description/methods/
/// pane.rs), so the description and this table can never drift apart.
/// Order matches doc-2's own listing.
#[must_use]
pub fn key_names() -> Vec<String> {
    [
        "enter",
        "tab",
        "backspace",
        "escape",
        "left",
        "right",
        "up",
        "down",
        "home",
        "end",
        "pageup",
        "pagedown",
        "insert",
        "delete",
        "f1",
        "f2",
        "f3",
        "f4",
        "f5",
        "f6",
        "f7",
        "f8",
        "f9",
        "f10",
        "f11",
        "f12",
    ]
    .into_iter()
    .map(str::to_string)
    .chain(('a'..='z').map(|letter| format!("ctrl+{letter}")))
    .chain(["shift+tab".to_string()])
    .collect()
}

#[cfg(test)]
mod tests {
    use super::{KeyModifiers, encode_key, key_names, named_key_bytes};

    /// One row for each step of [`encode_key`], and the cases with no bytes.
    /// The app's own table tests cover the keys one by one.
    #[test]
    fn encode_key_gives_each_kind_of_key_its_bytes() {
        let none = KeyModifiers::default();
        let control = KeyModifiers {
            control: true,
            ..none
        };
        let alt = KeyModifiers { alt: true, ..none };
        let shift = KeyModifiers {
            shift: true,
            ..none
        };
        let alt_shift = KeyModifiers { shift: true, ..alt };
        let cases: &[(&str, KeyModifiers, bool, Option<&[u8]>)] = &[
            ("c", control, false, Some(b"\x03")),
            ("left", alt, false, Some(b"\x1bb")),
            ("left", control, false, Some(b"\x1b[1;5D")),
            ("left", none, false, Some(b"\x1b[D")),
            ("left", none, true, Some(b"\x1bOD")),
            ("tab", shift, false, Some(b"\x1b[Z")),
            ("b", alt, false, Some(b"\x1bb")),
            ("b", alt_shift, false, Some(b"\x1bB")),
            ("space", alt, false, Some(b"\x1b ")),
            ("f13", alt, false, None),
            ("capslock", alt_shift, false, None),
            ("a", none, false, None),
            ("a", shift, false, None),
            ("1", control, false, None),
        ];
        for (key, modifiers, application, expected) in cases {
            assert_eq!(
                encode_key(key, *modifiers, *application, false).as_deref(),
                *expected,
                "{key:?} {modifiers:?} {application}"
            );
        }
    }

    /// The seven sets of Shift, Alt and Control, each with the number the
    /// publication's modifier table gives it.
    fn modifier_sets() -> [(KeyModifiers, u32); 7] {
        [
            (held(false, false, true), 2),
            (held(false, true, false), 3),
            (held(false, true, true), 4),
            (held(true, false, false), 5),
            (held(true, false, true), 6),
            (held(true, true, false), 7),
            (held(true, true, true), 8),
        ]
    }

    fn held(control: bool, alt: bool, shift: bool) -> KeyModifiers {
        KeyModifiers {
            control,
            alt,
            shift,
        }
    }

    /// What `key` sends with the protocol in force, as text. Application
    /// cursor keys are off.
    fn level_1(key: &str, modifiers: KeyModifiers) -> Option<String> {
        encode_key(key, modifiers, false, true)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    /// R3: `CSI code ; n u` with each modifier set, and today's byte bare.
    #[test]
    fn level_1_tells_modified_enter_tab_and_backspace_from_the_bare_key() {
        for (key, code, bare) in [
            ("enter", 13, "\r"),
            ("tab", 9, "\t"),
            ("backspace", 127, "\x7f"),
        ] {
            assert_eq!(
                level_1(key, KeyModifiers::default()).as_deref(),
                Some(bare),
                "{key}"
            );
            for (modifiers, n) in modifier_sets() {
                assert_eq!(
                    level_1(key, modifiers),
                    Some(format!("\x1b[{code};{n}u")),
                    "{key} {modifiers:?}"
                );
            }
        }
    }

    /// R4 and R7: a text key with Control or Alt is reported as its code, and
    /// with nothing or Shift alone it is left to be sent as text.
    #[test]
    fn level_1_reports_a_text_key_held_with_control_or_alt() {
        // The key as given, and its code: letters, digits, punctuation, the
        // shifted punctuation GPUI gives with Shift cleared (C5), Space, and
        // characters beyond ASCII, upper case included.
        let keys: &[(&str, u32)] = &[
            ("a", 97),
            ("c", 99),
            ("i", 105),
            ("m", 109),
            ("z", 122),
            ("0", 48),
            ("1", 49),
            ("2", 50),
            ("9", 57),
            ("`", 96),
            ("-", 45),
            ("=", 61),
            ("[", 91),
            ("]", 93),
            ("\\", 92),
            (";", 59),
            ("'", 39),
            (",", 44),
            (".", 46),
            ("/", 47),
            (">", 62),
            ("?", 63),
            ("!", 33),
            ("space", 32),
            ("é", 233),
            ("É", 233),
        ];
        for (key, code) in keys {
            for (modifiers, n) in modifier_sets() {
                let expected =
                    (modifiers.control || modifiers.alt).then(|| format!("\x1b[{code};{n}u"));
                assert_eq!(level_1(key, modifiers), expected, "{key:?} {modifiers:?}");
            }
            assert_eq!(level_1(key, KeyModifiers::default()), None, "{key:?}");
        }
    }

    #[test]
    fn level_1_tells_ctrl_i_from_tab_and_ctrl_shift_c_from_ctrl_c() {
        let control = held(true, false, false);
        assert_eq!(level_1("i", control).as_deref(), Some("\x1b[105;5u"));
        assert_eq!(
            level_1("tab", KeyModifiers::default()).as_deref(),
            Some("\t")
        );
        assert_eq!(level_1("c", control).as_deref(), Some("\x1b[99;5u"));
        assert_eq!(
            level_1("c", held(true, false, true)).as_deref(),
            Some("\x1b[99;6u")
        );
    }

    /// R5.
    #[test]
    fn level_1_sends_escape_as_a_sequence_of_its_own() {
        assert_eq!(
            level_1("escape", KeyModifiers::default()).as_deref(),
            Some("\x1b[27u")
        );
        for (modifiers, n) in modifier_sets() {
            assert_eq!(
                level_1("escape", modifiers),
                Some(format!("\x1b[27;{n}u")),
                "{modifiers:?}"
            );
        }
    }

    /// R6: the other named keys keep every modifier, and bare they send what
    /// they send with the protocol off, application cursor keys included.
    #[test]
    fn level_1_keeps_every_modifier_on_the_other_named_keys() {
        // The key, and what comes before and after the modifier number.
        let keys: &[(&str, &str, &str)] = &[
            ("up", "\x1b[1;", "A"),
            ("down", "\x1b[1;", "B"),
            ("right", "\x1b[1;", "C"),
            ("left", "\x1b[1;", "D"),
            ("home", "\x1b[1;", "H"),
            ("end", "\x1b[1;", "F"),
            ("pageup", "\x1b[5;", "~"),
            ("pagedown", "\x1b[6;", "~"),
            ("insert", "\x1b[2;", "~"),
            ("delete", "\x1b[3;", "~"),
            ("f1", "\x1b[1;", "P"),
            ("f2", "\x1b[1;", "Q"),
            ("f3", "\x1b[13;", "~"),
            ("f4", "\x1b[1;", "S"),
            ("f5", "\x1b[15;", "~"),
            ("f6", "\x1b[17;", "~"),
            ("f7", "\x1b[18;", "~"),
            ("f8", "\x1b[19;", "~"),
            ("f9", "\x1b[20;", "~"),
            ("f10", "\x1b[21;", "~"),
            ("f11", "\x1b[23;", "~"),
            ("f12", "\x1b[24;", "~"),
        ];
        for (key, before, after) in keys {
            for (modifiers, n) in modifier_sets() {
                assert_eq!(
                    level_1(key, modifiers),
                    Some(format!("{before}{n}{after}")),
                    "{key} {modifiers:?}"
                );
            }
            for application in [false, true] {
                let bare = KeyModifiers::default();
                assert_eq!(
                    encode_key(key, bare, application, true),
                    encode_key(key, bare, application, false),
                    "{key} {application}"
                );
                assert!(
                    encode_key(key, bare, application, true).is_some(),
                    "{key} {application}"
                );
            }
        }
        assert_eq!(
            encode_key("up", KeyModifiers::default(), true, true).as_deref(),
            Some(&b"\x1bOA"[..])
        );
    }

    /// Every name [`key_names`] lists really maps to something
    /// (`named_key_bytes(name, false)` is never `None` for one of them) -
    /// the same "no drift" guard `crates/app/src/keys.rs`'s own
    /// `every_key_named_key_bytes_maps_has_a_row_proving_it_and_no_other_
    /// key_does` keeps for its own copy, checked here from the other
    /// direction since this module's own public surface is the name list
    /// itself, not a hand-maintained candidate list to compare against.
    #[test]
    fn every_name_key_names_lists_really_maps_to_bytes() {
        for name in key_names() {
            assert!(
                named_key_bytes(&name, false).is_some(),
                "{name:?} is in key_names() but named_key_bytes maps nothing for it"
            );
        }
    }

    /// A name outside the list maps to nothing - the closed-set property
    /// `pane.send`'s own `ValueKind::Choice` relies on `key_names()` for;
    /// this function's own refusal is the second half of that same
    /// guarantee.
    #[test]
    fn an_unlisted_name_maps_to_nothing() {
        assert_eq!(named_key_bytes("not-a-real-key", false), None);
        assert_eq!(named_key_bytes("f13", false), None);
        assert_eq!(named_key_bytes("ctrl-c", false), None);
        for name in ["alt+x", "ctrl+", "ctrl+C", "ctrl+1", "ctrl+ab", "shift+a"] {
            assert_eq!(named_key_bytes(name, false), None, "{name:?}");
        }
    }

    #[test]
    fn each_ctrl_letter_maps_to_its_control_byte() {
        let names = key_names();
        for (byte, letter) in (0x01_u8..).zip('a'..='z') {
            let name = format!("ctrl+{letter}");
            assert_eq!(named_key_bytes(&name, false), Some(vec![byte]), "{name:?}");
            assert!(names.contains(&name), "{name:?}");
        }
        assert_eq!(named_key_bytes("ctrl+c", false), Some(vec![0x03]));
        assert_eq!(named_key_bytes("ctrl+z", false), Some(vec![0x1a]));
    }

    #[test]
    fn shift_tab_by_name_maps_to_back_tab() {
        assert_eq!(
            named_key_bytes("shift+tab", false).as_deref(),
            Some(&b"\x1b[Z"[..])
        );
        assert!(key_names().contains(&"shift+tab".to_string()));
    }

    /// Every byte sequence, checked literally - not only "is Some", since
    /// a wrong escape sequence would still be "Some" and pass the test
    /// above. One assertion per key doc-2 lists, in the same order.
    #[test]
    fn every_named_key_maps_to_its_documented_bytes() {
        let cases: &[(&str, &[u8])] = &[
            ("enter", b"\r"),
            ("tab", b"\t"),
            ("backspace", b"\x7f"),
            ("escape", b"\x1b"),
            ("left", b"\x1b[D"),
            ("right", b"\x1b[C"),
            ("up", b"\x1b[A"),
            ("down", b"\x1b[B"),
            ("home", b"\x1b[H"),
            ("end", b"\x1b[F"),
            ("pageup", b"\x1b[5~"),
            ("pagedown", b"\x1b[6~"),
            ("insert", b"\x1b[2~"),
            ("delete", b"\x1b[3~"),
            ("f1", b"\x1bOP"),
            ("f2", b"\x1bOQ"),
            ("f3", b"\x1bOR"),
            ("f4", b"\x1bOS"),
            ("f5", b"\x1b[15~"),
            ("f6", b"\x1b[17~"),
            ("f7", b"\x1b[18~"),
            ("f8", b"\x1b[19~"),
            ("f9", b"\x1b[20~"),
            ("f10", b"\x1b[21~"),
            ("f11", b"\x1b[23~"),
            ("f12", b"\x1b[24~"),
        ];
        for (name, expected) in cases {
            assert_eq!(
                named_key_bytes(name, false).as_deref(),
                Some(*expected),
                "{name:?}"
            );
        }
    }

    /// `shift` only changes `"tab"` - every other named key's modifiers
    /// stay dropped, matching `crates/app/src/keys.rs`'s own documented
    /// choice for the identical table.
    #[test]
    fn shift_only_changes_tab() {
        assert_eq!(
            named_key_bytes("tab", true).as_deref(),
            Some(&b"\x1b[Z"[..])
        );
        assert_eq!(named_key_bytes("tab", false).as_deref(), Some(&b"\t"[..]));
        assert_eq!(
            named_key_bytes("left", true).as_deref(),
            named_key_bytes("left", false).as_deref(),
            "shift must not change a key other than tab"
        );
    }
}
