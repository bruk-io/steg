//! The sdk's level 1 key bytes against the vendored engine's own key encoder
//! (`ghostty_vt::key::Encoder`, MIT) under the kitty keyboard protocol's flag
//! 1 (`press-shift-return-and-other-exact-keys` R3 to R7). Where the two
//! differ, the publication
//! (<https://sw.kovidgoyal.net/kitty/keyboard-protocol/>) decides, and each
//! difference that remains is a row of [`legacy_form_kept`].

use ghostty_vt::key::{Action, Encoder, Event, Key, KittyKeyFlags, Mods, OptionAsAlt};
use steg_sdk::{KeyModifiers, encode_key};

/// The named keys, as the sdk spells them and as the engine does.
const NAMED_KEYS: [(&str, Key); 26] = [
    ("enter", Key::Enter),
    ("tab", Key::Tab),
    ("backspace", Key::Backspace),
    ("escape", Key::Escape),
    ("left", Key::ArrowLeft),
    ("right", Key::ArrowRight),
    ("up", Key::ArrowUp),
    ("down", Key::ArrowDown),
    ("home", Key::Home),
    ("end", Key::End),
    ("pageup", Key::PageUp),
    ("pagedown", Key::PageDown),
    ("insert", Key::Insert),
    ("delete", Key::Delete),
    ("f1", Key::F1),
    ("f2", Key::F2),
    ("f3", Key::F3),
    ("f4", Key::F4),
    ("f5", Key::F5),
    ("f6", Key::F6),
    ("f7", Key::F7),
    ("f8", Key::F8),
    ("f9", Key::F9),
    ("f10", Key::F10),
    ("f11", Key::F11),
    ("f12", Key::F12),
];

/// Text keys: the sdk's spelling, the engine's key, the character and the
/// character Shift gives on a US keyboard.
const TEXT_KEYS: [(&str, Key, char, char); 14] = [
    ("a", Key::A, 'a', 'A'),
    ("c", Key::C, 'c', 'C'),
    ("i", Key::I, 'i', 'I'),
    ("m", Key::M, 'm', 'M'),
    ("z", Key::Z, 'z', 'Z'),
    ("0", Key::Digit0, '0', ')'),
    ("1", Key::Digit1, '1', '!'),
    ("9", Key::Digit9, '9', '('),
    ("-", Key::Minus, '-', '_'),
    ("[", Key::BracketLeft, '[', '{'),
    (";", Key::Semicolon, ';', ':'),
    (".", Key::Period, '.', '>'),
    ("/", Key::Slash, '/', '?'),
    ("space", Key::Space, ' ', ' '),
];

/// The eight sets of Shift, Alt and Control, none included.
fn modifier_sets() -> impl Iterator<Item = KeyModifiers> {
    (0..8_u8).map(|bits| KeyModifiers {
        shift: bits & 1 != 0,
        alt: bits & 2 != 0,
        control: bits & 4 != 0,
    })
}

/// What the engine's encoder sends for a press under flag 1. `text` is what
/// the keyboard layout gives the key, with Shift used up in making it.
fn engine_bytes(
    key: Key,
    modifiers: KeyModifiers,
    application_cursor_keys: bool,
    unshifted: Option<char>,
    text: Option<char>,
) -> Vec<u8> {
    let mut encoder = Encoder::new().expect("a key encoder");
    encoder
        .set_kitty_flags(KittyKeyFlags::DISAMBIGUATE)
        .set_cursor_key_application(application_cursor_keys)
        .set_macos_option_as_alt(OptionAsAlt::True);

    let mut mods = Mods::empty();
    mods.set(Mods::SHIFT, modifiers.shift);
    mods.set(Mods::ALT, modifiers.alt);
    mods.set(Mods::CTRL, modifiers.control);

    let mut event = Event::new().expect("a key event");
    event.set_action(Action::Press).set_key(key).set_mods(mods);
    if let Some(character) = unshifted {
        event.set_unshifted_codepoint(character);
    }
    if let Some(character) = text {
        event.set_utf8(Some(character.to_string()));
        if modifiers.shift {
            event.set_consumed_mods(Mods::SHIFT);
        }
    }

    let mut bytes = Vec::new();
    encoder
        .encode_to_vec(&event, &mut bytes)
        .expect("the key encodes");
    bytes
}

/// The bare keys where the sdk keeps a legacy form and the engine does not,
/// as (the sdk's bytes, the engine's bytes).
///
/// The publication's "Legacy functional keys" table gives F1 to F4 as `SS3 P`
/// to `SS3 S`, matching terminfo's `kf1` to `kf4`, and gives the arrows, Home
/// and End an `SS3` form in cursor key mode when no modifier is held.
/// "Disambiguate escape codes" changes Escape and modified keys, none of these.
/// The engine sends the `CSI` forms of the functional key table instead, which
/// for F3 is `CSI 13 ~`. R6 has these keys send what they send today.
fn legacy_form_kept(
    key: &str,
    application_cursor_keys: bool,
) -> Option<(&'static str, &'static str)> {
    let (ours, engines) = match (key, application_cursor_keys) {
        ("f1", _) => ("\x1bOP", "\x1b[P"),
        ("f2", _) => ("\x1bOQ", "\x1b[Q"),
        ("f3", _) => ("\x1bOR", "\x1b[13~"),
        ("f4", _) => ("\x1bOS", "\x1b[S"),
        ("up", true) => ("\x1bOA", "\x1b[A"),
        ("down", true) => ("\x1bOB", "\x1b[B"),
        ("right", true) => ("\x1bOC", "\x1b[C"),
        ("left", true) => ("\x1bOD", "\x1b[D"),
        ("home", true) => ("\x1bOH", "\x1b[H"),
        ("end", true) => ("\x1bOF", "\x1b[F"),
        _ => return None,
    };
    Some((ours, engines))
}

#[test]
fn the_named_keys_match_the_engines_encoder() {
    for (name, key) in NAMED_KEYS {
        for modifiers in modifier_sets() {
            for application in [false, true] {
                let ours = encode_key(name, modifiers, application, true)
                    .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                    .unwrap_or_default();
                let engines = engine_bytes(key, modifiers, application, None, None);
                let engines = String::from_utf8_lossy(&engines).into_owned();
                let context = format!("{name} {modifiers:?} {application}");
                match legacy_form_kept(name, application) {
                    Some(kept) if modifiers == KeyModifiers::default() => {
                        assert_eq!((ours.as_str(), engines.as_str()), kept, "{context}");
                    }
                    _ => assert_eq!(ours, engines, "{context}"),
                }
            }
        }
    }
}

#[test]
fn the_text_keys_match_the_engines_encoder() {
    for (name, key, unshifted, shifted) in TEXT_KEYS {
        for modifiers in modifier_sets() {
            let ours = encode_key(name, modifiers, false, true);
            let context = format!("{name} {modifiers:?}");
            if modifiers.control || modifiers.alt {
                let engines = engine_bytes(key, modifiers, false, Some(unshifted), None);
                assert_eq!(
                    ours.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()),
                    Some(String::from_utf8_lossy(&engines).into_owned()),
                    "{context}"
                );
            } else {
                // Text: the sdk leaves it to the caller, and the engine sends
                // the character itself.
                let text = if modifiers.shift { shifted } else { unshifted };
                assert_eq!(ours, None, "{context}");
                assert_eq!(
                    engine_bytes(key, modifiers, false, Some(unshifted), Some(text)),
                    text.to_string().into_bytes(),
                    "{context}"
                );
            }
        }
    }
}
