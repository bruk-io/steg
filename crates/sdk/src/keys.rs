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
/// In order, each one reached only when those before it gave nothing:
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
/// 6. Alt without Control: `ESC` and the key, a letter upper case with Shift.
#[must_use]
pub fn encode_key(
    key: &str,
    modifiers: KeyModifiers,
    application_cursor_keys: bool,
) -> Option<Vec<u8>> {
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
    if control || !alt {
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
    let n = 1
        + u32::from(modifiers.shift)
        + 2 * u32::from(modifiers.alt)
        + 4 * u32::from(modifiers.control);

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
            ("a", none, false, None),
            ("a", shift, false, None),
            ("1", control, false, None),
        ];
        for (key, modifiers, application, expected) in cases {
            assert_eq!(
                encode_key(key, *modifiers, *application).as_deref(),
                *expected,
                "{key:?} {modifiers:?} {application}"
            );
        }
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
