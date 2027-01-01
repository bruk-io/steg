//! The key-to-bytes mapping (TASK-1.121 plan, section 1): a pure function from a keystroke's
//! own public fields (`gpui::Keystroke`'s `key`, `key_char` and `modifiers`, read from
//! `crates/gpui/src/platform/keystroke.rs:18-33` at the commit `gpui` is now pinned to,
//! `d01b134` - review finding: this doc used to cite that same path and line range as "the
//! pinned 0.2.2", a stale label from before the move off 0.2.2; the path and lines
//! themselves are unchanged, confirmed directly against that commit's own checkout, only
//! the label was wrong) to the bytes a terminal program expects, or `None` if nothing is
//! sent. No `gpui::Window`, no socket: this module takes no dependency on anything but
//! `gpui::Modifiers`, which is itself plain data.
//!
//! Byte sequences below are the published xterm/ECMA-48 convention (xterm's own `ctlseqs`
//! documentation and the `xterm-256color` terminfo entry's normal, non-application cursor-
//! key mode) and the classic ASCII C0 control-code derivation every terminal emulator uses
//! for Control+letter/punctuation. Nothing here was read from or adapted from Zed's or any
//! other GPL terminal's source (doc-13 R59) - the convention is public, the code is fresh.
//!
//! Named keys are matched against exactly the strings GPUI's own macOS backend produces
//! (`crates/gpui_macos/src/events.rs:348-503`, `parse_keystroke`, confirmed directly against
//! the pinned commit `d01b134` itself - review finding: this doc used to cite the stale
//! `platform/mac/events.rs:296-375` path from the 0.2.2 source the app no longer pins; the
//! backend moved into its own crate, `gpui_macos`, since): `"enter"`, `"tab"`, `"backspace"`,
//! `"escape"`, `"left"`/`"right"`/`"up"`/`"down"`, `"home"`/`"end"`, `"pageup"`/`"pagedown"`,
//! `"insert"`/`"delete"`, `"f1"`..`"f35"`.
//! `gpui::Modifiers` itself is unchanged in shape at the commit `gpui` is now pinned to
//! (`Cargo.toml`'s `rev`, confirmed directly against that commit's own checkout under
//! `~/.cargo/git/checkouts`, `platform/keystroke.rs`): the same five `bool` fields
//! (`control`, `alt`, `shift`, `platform`, `function`), so nothing below needed to change for
//! the move off 0.2.2.
//!
//! R9's xterm modifier convention and R10's application cursor keys (DECCKM) are also built
//! here. Every byte below comes from a publication, not from this module's own code - never
//! the reverse:
//! - the modifier-number table ("Code 2=Shift, 3=Alt, 4=Shift+Alt, 5=Control,
//!   6=Shift+Control, 7=Alt+Control, 8=Shift+Alt+Control, 9=Meta") is xterm's own `ctlseqs`
//!   document, section "PC-Style Function Keys"
//!   (<https://invisible-island.net/xterm/ctlseqs/ctlseqs.html>) - exactly `1 + shift +
//!   alt*2 + ctrl*4` for the three modifiers this app ever holds (`modified_named_key_bytes`,
//!   below).
//! - every Shift row (modifier number 2) is checked a second, independent way against this
//!   machine's own `infocmp xterm-256color`: `kLFT`/`kRIT` (Shift-Left/Right), `kri`/`kind`
//!   (Shift-Up/Down - the "scroll back"/"scroll forward" capabilities, whose own sequences
//!   are exactly Shift-Up/Down's), `kHOM`/`kEND`, `kPRV`/`kNXT` (Shift-Page Up/Down), `kDC`
//!   (Shift-Delete) - every one of them literally `...;2...`, confirming this terminfo entry
//!   agrees with xterm's own documented code 2.
//! - the bare-arrow `SS3` form (R10, `bare_cursor_key_bytes`) is the same `infocmp`'s own
//!   `kcuu1=\EOA`, `kcud1=\EOB`, `kcuf1=\EOC`, `kcub1=\EOD` - the sequences this terminfo
//!   entry's own `smkx` (`\E[?1h\E=`, DECCKM plus keypad application mode) switches a
//!   program into expecting, confirmed against the same `infocmp` run. Review finding: the
//!   same `infocmp` run's own `khome=\EOH`/`kend=\EOF` show Home and End gaining the
//!   identical application form under the same `smkx`, so `bare_cursor_key_bytes` covers
//!   them too, not only the four arrows R10's own text names - a disclosed departure from
//!   R10's literal "arrows" wording, read against R12 (vim and less usable in a pane)
//!   instead, and recorded as such on the pull request.
//! - Option with a printable key follows the `option-key` setting
//!   (`type-as-in-any-mac-terminal` R2 to R4): under `characters`, the default, nothing is sent
//!   here and the key goes on to macOS's input method; under `alt` it is `ESC` and the key.
//! - Alt-Left/Alt-Right/Alt-Backspace (the one exception to the xterm convention above) and,
//!   under `alt`, a plain Alt-letter's own `ESC`-prefixed byte are this intent's own spec, R9 - macOS
//!   Terminal.app's default ("word back"/"word forward"/"delete word back"), and the
//!   emacs/zsh Meta convention, each confirmed there against this machine's own zsh
//!   `bindkey` table. Not xterm's own convention, so not part of the modifier-number table.
//! - Alt-Shift with a printable key (review finding, not R9's own original text): `key`
//!   itself already carries the shifted byte for every printable key except a single ASCII
//!   letter, confirmed directly in the pinned source's `parse_keystroke` - a letter's own
//!   `key` stays lowercase with `modifiers.shift` still `true` and otherwise unused, so the
//!   Alt fallback (`key_to_bytes`, step 8 below, under `alt` only) uppercases a single ASCII letter itself
//!   when Shift is also held, rather than trusting `key`'s own case.
//!
//! Cmd is sent to the program in one case only (`type-as-in-any-mac-terminal` R8, R13): Cmd
//! alone with Left or Right, as the start-of-line or end-of-line key. Every other Cmd
//! combination sends nothing.
//!
//! Out of scope, left dropping their modifier exactly as before this task (R9 names only the
//! arrow keys, Home, End, Page Up, Page Down and Delete - no table is built for anything
//! else): Insert (this machine's own `infocmp` has a `kIC` just like the keys above, R9 does
//! not ask for it), Tab (already has its own Shift-only case, `named_key_bytes`'s own
//! `shift` parameter, unchanged), and every named function key (F1 through F35).

use gpui::Modifiers;
use steg_sdk::bare_cursor_key_bytes;

use crate::option_key::OptionKey;

/// Maps one keystroke to the bytes a terminal program expects on its stdin, or `None` if
/// nothing is sent (an fn combination, a Cmd combination other than Cmd-Left and Cmd-Right, a
/// key left to the input method, or a key that isn't mapped). `alternate_screen` is whether the
/// pane shows the alternate screen, which only Cmd-Left and Cmd-Right depend on.
///
/// Priority, in order - each one is why a later one is never reached for that keystroke:
///
/// 1. Cmd alone (no Shift, Control, Alt or fn) with `"left"`/`"right"` -> on the main screen
///    Ctrl-A/Ctrl-E, and on the alternate screen what bare Home/End send, because Ctrl-A
///    changes the file in some editors (R8). Any other `modifiers.platform` (Cmd) or
///    `modifiers.function` -> `None`. A Cmd key the app binds, Cmd-V among them, is handled one
///    level out and never reaches this function.
/// 2. `modifiers.control` with `key` a single ASCII letter or one of `[`/`\`/`]`/`^`/`_`/`?`/
///    `space` -> the C0 control-code byte. A control combination that doesn't match this
///    shape falls through to the next steps rather than being swallowed here.
/// 3. Alt alone (no Control, no Shift) with `key` `"left"`/`"right"`/`"backspace"` -> `ESC
///    b`/`ESC f`/`ESC` `DEL` (R9) - macOS Terminal.app's own convention, matched before
///    anything else ever maps these three keys. Alt joined by Control or Shift on the same
///    key falls through to step 4 instead (spec R9: "every other modifier combination...
///    including Alt with the others, uses the xterm convention").
/// 4. A held Shift, Control or Alt (any one, or any pair) together with an arrow, Home, End,
///    Page Up, Page Down or Delete (R9) -> the xterm modifier convention: `CSI 1 ; n <letter>`
///    for the four arrows plus Home/End, `CSI <code> ; n ~` for Page Up/Down/Delete, `n = 1 +
///    shift + alt*2 + ctrl*4`.
/// 5. A bare, unmodified arrow, Home or End (R10, extended past its own literal "arrows"
///    wording - see `bare_cursor_key_bytes`'s own doc) -> the `SS3` form when
///    `application_cursor_keys` is `true`, the `CSI` form (today's behaviour) when `false`.
///    Reached only once step 4 has already said no modifier is held - a *modified* arrow,
///    Home or End always sends `CSI` regardless of this parameter, since the `SS3` form has
///    no parameter slot for a modifier.
/// 6. A named, non-printable key -> its own fixed byte sequence, regardless of any modifier
///    steps 3-5 don't specially encode (Shift beyond Tab's own case) - "no xterm
///    modifier-CSI table is built for this key" is a dropped modifier, not a dropped
///    keystroke.
/// 7. Otherwise, if `modifiers.control` is still held here -> `None`: a control combination
///    with no recognised control byte and no named key (for example `Ctrl-1`) has no
///    established convention to send, so none is guessed at.
/// 8. Otherwise, if `modifiers.alt` is held and `option_key` is `Characters`, a printable key
///    (one character, or `space`) -> `None`: the key is left to macOS's input method, which gives
///    back the layout's character, or composes a dead key, as committed text
///    (`type-as-in-any-mac-terminal` R2, R3). `key_char` is not sent instead: a dead key's is
///    already the accent on its own.
/// 9. Otherwise, if `modifiers.alt` is held -> `ESC` followed by `key`'s own bytes (R4), and a
///    space for `space` - not `key_char`'s, which macOS's Option layer composes into an entirely
///    different character (confirmed directly in the pinned `gpui` source's `parse_keystroke`:
///    alt-only sets `key_char` from the Option layer's own composed character while leaving
///    `key` itself as the plain, unmodified one). When `modifiers.shift` is also held and `key`
///    is a single ASCII lowercase letter, that letter is uppercased first (review finding: the
///    same source leaves a letter's own `key` lowercase even with Shift held, so Alt-Shift-B
///    would otherwise send `ESC b`, not the `ESC B` xterm's and Terminal.app's own Meta
///    convention expects - see [`single_ascii_lowercase_letter`]). Every other printable key
///    needs no such correction: the same source resets `modifiers.shift` to `false` and sets
///    `key` itself to the already-shifted character before this function ever runs, so `key`'s
///    own bytes are already right.
/// 10. Otherwise, if `key_char` is `Some(text)` (a plain printable key, or already composed by
///     the input method before this function ever saw it) -> `text`'s own UTF-8 bytes.
/// 11. Otherwise: `None`.
pub(crate) fn key_to_bytes(
    key: &str,
    key_char: Option<&str>,
    modifiers: Modifiers,
    application_cursor_keys: bool,
    alternate_screen: bool,
    option_key: OptionKey,
) -> Option<Vec<u8>> {
    if let Some(bytes) =
        command_arrow_bytes(key, modifiers, application_cursor_keys, alternate_screen)
    {
        return Some(bytes);
    }

    if modifiers.platform || modifiers.function {
        return None;
    }

    if modifiers.control
        && let Some(byte) = control_byte(key)
    {
        return Some(vec![byte]);
    }

    if let Some(bytes) = alt_word_motion_bytes(key, modifiers) {
        return Some(bytes);
    }

    if let Some(bytes) = modified_named_key_bytes(key, modifiers) {
        return Some(bytes);
    }

    if !modifiers.shift
        && !modifiers.control
        && !modifiers.alt
        && let Some(bytes) = bare_cursor_key_bytes(key, application_cursor_keys)
    {
        return Some(bytes);
    }

    if let Some(bytes) = named_key_bytes(key, modifiers.shift) {
        return Some(bytes);
    }

    if modifiers.control {
        return None;
    }

    if modifiers.alt {
        let is_space = key == "space";
        if option_key == OptionKey::Characters && (is_space || key.chars().count() == 1) {
            return None;
        }
        let mut bytes = vec![0x1b];
        if modifiers.shift
            && let Some(letter) = single_ascii_lowercase_letter(key)
        {
            // Review finding 3: GPUI's own `key` stays lowercase for a letter even with
            // Shift held (the pinned source's own `parse_keystroke`), so `key`'s bytes
            // alone would send the wrong case - uppercase it ourselves, matching what
            // Shift alone would have produced (xterm's and Terminal.app's own Meta
            // convention, the one R9 cites).
            bytes.push(letter.to_ascii_uppercase() as u8);
        } else if is_space {
            bytes.push(b' ');
        } else {
            // Every other printable key (including a non-letter held with Shift, such as
            // Shift-period giving `>`) already arrives with `key` itself holding the
            // shifted byte - the same pinned source resets `modifiers.shift` to `false`
            // and substitutes the shifted character into `key` before this function ever
            // runs, so there is nothing left to correct here.
            bytes.extend_from_slice(key.as_bytes());
        }
        return Some(bytes);
    }

    key_char.map(|text| text.as_bytes().to_vec())
}

/// Cmd alone with Left or Right: the start-of-line or end-of-line key (R8). The main screen gets
/// the control characters a shell's emacs bindings read, and the alternate screen gets what bare
/// Home and End send. `None` for any other key, and with any further modifier (R13).
fn command_arrow_bytes(
    key: &str,
    modifiers: Modifiers,
    application_cursor_keys: bool,
    alternate_screen: bool,
) -> Option<Vec<u8>> {
    let Modifiers {
        platform,
        control,
        alt,
        shift,
        function,
    } = modifiers;
    if !platform || control || alt || shift || function {
        return None;
    }
    let (control_byte, named) = match key {
        "left" => (0x01, "home"),
        "right" => (0x05, "end"),
        _ => return None,
    };
    if alternate_screen {
        bare_cursor_key_bytes(named, application_cursor_keys)
            .or_else(|| named_key_bytes(named, false))
    } else {
        Some(vec![control_byte])
    }
}

/// `key` if it is exactly one ASCII lowercase letter, `None` otherwise - the one shape
/// GPUI's own `key` field takes for a plain letter even when Shift is held (`key_to_bytes`'s
/// own Alt fallback, step 9, is the only caller).
fn single_ascii_lowercase_letter(key: &str) -> Option<char> {
    let mut chars = key.chars();
    let only = chars.next()?;
    if chars.next().is_some() || !only.is_ascii_lowercase() {
        return None;
    }
    Some(only)
}

/// The C0 control-code byte for `key` held with Control, or `None` if `key` isn't on that
/// table - the classic derivation (a letter's own code point `& 0x1f`) plus the fixed set of
/// punctuation every terminal gives its own control byte: space (NUL), `[` (ESC, the same
/// byte the bare Escape key sends - a genuine, stated ambiguity inherited from the
/// convention itself), `\` (FS), `]` (GS), `^` (RS), `_` (US), `?` (DEL, the same byte plain
/// Backspace sends, the same kind of ambiguity).
fn control_byte(key: &str) -> Option<u8> {
    match key {
        "space" => Some(0x00),
        "[" => Some(0x1b),
        "\\" => Some(0x1c),
        "]" => Some(0x1d),
        "^" => Some(0x1e),
        "_" => Some(0x1f),
        "?" => Some(0x7f),
        _ => {
            let mut chars = key.chars();
            let only = chars.next()?;
            if chars.next().is_some() || !only.is_ascii_alphabetic() {
                return None;
            }
            Some((only.to_ascii_uppercase() as u8) & 0x1f)
        }
    }
}

/// Alt alone (no Control, no Shift) with Left, Right or Backspace - the one named-key
/// exception to the xterm modifier convention below (R9): macOS Terminal.app's own default
/// ("word back"/"word forward"/"delete word back"), confirmed on this machine against zsh's
/// own default `bindkey` table, which binds `^[b`/`^[f` - not the xterm `^[[1;3C`/`^[[1;3D`
/// form at all - to exactly these. `None` once any other modifier joins Alt on the same key:
/// Ctrl-Alt-Left and Shift-Alt-Left fall through to [`modified_named_key_bytes`] instead, the
/// xterm form (spec R9: "every other modifier combination on these keys, including Alt with
/// the others, uses the xterm convention above").
fn alt_word_motion_bytes(key: &str, modifiers: Modifiers) -> Option<Vec<u8>> {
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

/// The xterm modifier convention (R9): a held Shift, Control or Alt, alone or in any pair,
/// together with an arrow, Home, End, Page Up, Page Down or Delete - the fixed set R9 names,
/// not every key [`named_key_bytes`] maps (Insert and the F-keys keep dropping their
/// modifier, as before this task; no table is built for them). `None` with no modifier held
/// at all, so a bare key falls through to [`bare_arrow_bytes`] (DECCKM, R10) and then the
/// named-key table, and `None` for any key outside the six this function covers.
///
/// Source for every modifier number: xterm's own `ctlseqs` document ("PC-Style Function
/// Keys" - <https://invisible-island.net/xterm/ctlseqs/ctlseqs.html>), "Code 2=Shift,
/// 3=Alt, 4=Shift+Alt, 5=Control, 6=Shift+Control, 7=Alt+Control" - exactly `1 + shift +
/// alt*2 + ctrl*4` for the three modifiers this app ever holds (8=Shift+Alt+Control and
/// 9=Meta are never reached: nothing here sends all three, and this app has no separate Meta
/// key). The test table below checks the Shift rows (code 2) a second, independent way
/// against this machine's own `infocmp xterm-256color`.
fn modified_named_key_bytes(key: &str, modifiers: Modifiers) -> Option<Vec<u8>> {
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

/// The fixed byte sequence for a named, non-printable key, or `None` if `key` isn't one of
/// them (a plain printable key falls through to `key_char` instead, in `key_to_bytes`).
/// `shift` only ever changes one entry here (`"tab"`, whose shifted form is "back tab", CSI
/// `Z`) - every other named key this function itself is asked about still drops whatever
/// modifier reaches it, unchanged: the modifiers R9 does give their own encoding (Shift,
/// Control, Alt on an arrow/Home/End/PageUp/PageDown/Delete) are intercepted earlier, in
/// `key_to_bytes`, by [`modified_named_key_bytes`] and [`alt_word_motion_bytes`], before this
/// function is ever called for them - so a modifier that does reach this function (Insert,
/// the F-keys, Shift on anything but Tab) is one R9 deliberately leaves unmapped, not one
/// this function failed to encode.
///
/// A thin delegation to `steg_sdk::named_key_bytes` (TASK-1.90, open question 2(a)): the
/// table itself now lives in the sdk, the one package both this app and the server are
/// allowed to depend on (doc-16), so `pane send --key` and this app's own keyboard handling
/// read one definition rather than two. This function's own name, signature and behaviour
/// are unchanged, so every test below still exercises it exactly as before.
fn named_key_bytes(key: &str, shift: bool) -> Option<Vec<u8>> {
    steg_sdk::named_key_bytes(key, shift)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modifiers(
        control: bool,
        alt: bool,
        shift: bool,
        platform: bool,
        function: bool,
    ) -> Modifiers {
        Modifiers {
            control,
            alt,
            shift,
            platform,
            function,
        }
    }

    fn none() -> Modifiers {
        Modifiers::none()
    }

    /// `key_to_bytes`'s own 4-argument form, with `application_cursor_keys` pinned to
    /// `false` (today's behaviour) for every row in the plan's own table below: R10's own
    /// `true` case is proved by its own dedicated tests further down, not table-driven, since
    /// it is one axis the table's existing rows never varied.
    fn key_to_bytes_default(
        key: &str,
        key_char: Option<&str>,
        modifiers: Modifiers,
    ) -> Option<Vec<u8>> {
        key_to_bytes(key, key_char, modifiers, false, false, OptionKey::Alt)
    }

    /// Every row named in the plan's own table (section 1), as one assertion each, plus a
    /// coverage check (below) that this list has no gaps against what it claims to prove.
    struct Row {
        name: &'static str,
        key: &'static str,
        key_char: Option<&'static str>,
        modifiers: Modifiers,
        expected: Option<&'static [u8]>,
    }

    fn table() -> Vec<Row> {
        vec![
            Row {
                name: "plain letter",
                key: "a",
                key_char: Some("a"),
                modifiers: none(),
                expected: Some(b"a"),
            },
            Row {
                name: "shifted letter",
                key: "a",
                key_char: Some("A"),
                modifiers: modifiers(false, false, true, false, false),
                expected: Some(b"A"),
            },
            Row {
                name: "enter",
                key: "enter",
                key_char: Some("\n"),
                modifiers: none(),
                expected: Some(b"\r"),
            },
            Row {
                name: "tab",
                key: "tab",
                key_char: Some("\t"),
                modifiers: none(),
                expected: Some(b"\t"),
            },
            Row {
                name: "shift-tab",
                key: "tab",
                key_char: None,
                modifiers: modifiers(false, false, true, false, false),
                expected: Some(b"\x1b[Z"),
            },
            Row {
                name: "backspace",
                key: "backspace",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x7f"),
            },
            Row {
                name: "escape",
                key: "escape",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b"),
            },
            Row {
                name: "left",
                key: "left",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[D"),
            },
            Row {
                name: "right",
                key: "right",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[C"),
            },
            Row {
                name: "up",
                key: "up",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[A"),
            },
            Row {
                name: "down",
                key: "down",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[B"),
            },
            Row {
                name: "home",
                key: "home",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[H"),
            },
            Row {
                name: "end",
                key: "end",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[F"),
            },
            Row {
                name: "pageup",
                key: "pageup",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[5~"),
            },
            Row {
                name: "pagedown",
                key: "pagedown",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[6~"),
            },
            Row {
                name: "insert",
                key: "insert",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[2~"),
            },
            Row {
                name: "delete",
                key: "delete",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[3~"),
            },
            Row {
                name: "f1",
                key: "f1",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1bOP"),
            },
            Row {
                name: "f2",
                key: "f2",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1bOQ"),
            },
            Row {
                name: "f3",
                key: "f3",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1bOR"),
            },
            Row {
                name: "f4",
                key: "f4",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1bOS"),
            },
            Row {
                name: "f5",
                key: "f5",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[15~"),
            },
            Row {
                name: "f6",
                key: "f6",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[17~"),
            },
            Row {
                name: "f7",
                key: "f7",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[18~"),
            },
            Row {
                name: "f8",
                key: "f8",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[19~"),
            },
            Row {
                name: "f9",
                key: "f9",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[20~"),
            },
            Row {
                name: "f10",
                key: "f10",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[21~"),
            },
            Row {
                name: "f11",
                key: "f11",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[23~"),
            },
            Row {
                name: "f12",
                key: "f12",
                key_char: None,
                modifiers: none(),
                expected: Some(b"\x1b[24~"),
            },
            Row {
                name: "f13 (dropped)",
                key: "f13",
                key_char: None,
                modifiers: none(),
                expected: None,
            },
            Row {
                name: "ctrl-a",
                key: "a",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x01"),
            },
            Row {
                name: "ctrl-z",
                key: "z",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x1a"),
            },
            Row {
                name: "ctrl-space",
                key: "space",
                key_char: Some(" "),
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x00"),
            },
            Row {
                name: "ctrl-[",
                key: "[",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x1b"),
            },
            Row {
                name: "ctrl-\\",
                key: "\\",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x1c"),
            },
            Row {
                name: "ctrl-]",
                key: "]",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x1d"),
            },
            Row {
                name: "ctrl-^",
                key: "^",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x1e"),
            },
            Row {
                name: "ctrl-_",
                key: "_",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x1f"),
            },
            Row {
                name: "ctrl-?",
                key: "?",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x7f"),
            },
            Row {
                name: "ctrl-1 (dropped, no convention)",
                key: "1",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: None,
            },
            // --- R9: the xterm modifier convention on the arrow/Home/End/Page Up/Page
            // Down/Delete keys, `n = 1 + shift + alt*2 + ctrl*4` (xterm's own ctlseqs
            // document's modifier-number table; the "shift" (n=2) row of each key below is
            // also checked against this machine's own `infocmp xterm-256color`, named per
            // row) ---
            Row {
                // infocmp xterm-256color: kLFT=\E[1;2D
                name: "shift-left",
                key: "left",
                key_char: None,
                modifiers: modifiers(false, false, true, false, false),
                expected: Some(b"\x1b[1;2D"),
            },
            Row {
                // ctlseqs modifier-number table, code 5 = Control; was "modifier dropped,
                // arrow still sent" before this task (R9 supersedes that, per the spec: the
                // row's own expected bytes are updated, not deleted or skipped)
                name: "ctrl-left (xterm modifier form, R9)",
                key: "left",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x1b[1;5D"),
            },
            Row {
                // spec R9: macOS Terminal.app's own default ("word back"), not the xterm
                // form at all - the one named-key exception
                name: "alt-left (word back, macOS Terminal.app convention)",
                key: "left",
                key_char: None,
                modifiers: modifiers(false, true, false, false, false),
                expected: Some(b"\x1bb"),
            },
            Row {
                // ctlseqs modifier-number table, code 6 = Shift+Control
                name: "shift-ctrl-left",
                key: "left",
                key_char: None,
                modifiers: modifiers(true, false, true, false, false),
                expected: Some(b"\x1b[1;6D"),
            },
            Row {
                // ctlseqs modifier-number table, code 4 = Shift+Alt
                name: "shift-alt-left",
                key: "left",
                key_char: None,
                modifiers: modifiers(false, true, true, false, false),
                expected: Some(b"\x1b[1;4D"),
            },
            Row {
                // ctlseqs modifier-number table, code 7 = Alt+Control
                name: "ctrl-alt-left",
                key: "left",
                key_char: None,
                modifiers: modifiers(true, true, false, false, false),
                expected: Some(b"\x1b[1;7D"),
            },
            Row {
                // infocmp xterm-256color: kRIT=\E[1;2C
                name: "shift-right",
                key: "right",
                key_char: None,
                modifiers: modifiers(false, false, true, false, false),
                expected: Some(b"\x1b[1;2C"),
            },
            Row {
                // ctlseqs modifier-number table, code 5 = Control
                name: "ctrl-right",
                key: "right",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x1b[1;5C"),
            },
            Row {
                // spec R9: macOS Terminal.app's own default ("word forward")
                name: "alt-right (word forward, macOS Terminal.app convention)",
                key: "right",
                key_char: None,
                modifiers: modifiers(false, true, false, false, false),
                expected: Some(b"\x1bf"),
            },
            Row {
                // ctlseqs modifier-number table, code 6 = Shift+Control
                name: "shift-ctrl-right",
                key: "right",
                key_char: None,
                modifiers: modifiers(true, false, true, false, false),
                expected: Some(b"\x1b[1;6C"),
            },
            Row {
                // ctlseqs modifier-number table, code 4 = Shift+Alt
                name: "shift-alt-right",
                key: "right",
                key_char: None,
                modifiers: modifiers(false, true, true, false, false),
                expected: Some(b"\x1b[1;4C"),
            },
            Row {
                // ctlseqs modifier-number table, code 7 = Alt+Control
                name: "ctrl-alt-right",
                key: "right",
                key_char: None,
                modifiers: modifiers(true, true, false, false, false),
                expected: Some(b"\x1b[1;7C"),
            },
            Row {
                // infocmp xterm-256color: kri=\E[1;2A (Shift-Up's own sequence)
                name: "shift-up",
                key: "up",
                key_char: None,
                modifiers: modifiers(false, false, true, false, false),
                expected: Some(b"\x1b[1;2A"),
            },
            Row {
                // ctlseqs modifier-number table, code 5 = Control
                name: "ctrl-up",
                key: "up",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x1b[1;5A"),
            },
            Row {
                // ctlseqs modifier-number table, code 3 = Alt (Up has no word-motion
                // exception - only Left/Right/Backspace do, per spec R9)
                name: "alt-up",
                key: "up",
                key_char: None,
                modifiers: modifiers(false, true, false, false, false),
                expected: Some(b"\x1b[1;3A"),
            },
            Row {
                // ctlseqs modifier-number table, code 6 = Shift+Control
                name: "shift-ctrl-up",
                key: "up",
                key_char: None,
                modifiers: modifiers(true, false, true, false, false),
                expected: Some(b"\x1b[1;6A"),
            },
            Row {
                // ctlseqs modifier-number table, code 4 = Shift+Alt
                name: "shift-alt-up",
                key: "up",
                key_char: None,
                modifiers: modifiers(false, true, true, false, false),
                expected: Some(b"\x1b[1;4A"),
            },
            Row {
                // ctlseqs modifier-number table, code 7 = Alt+Control
                name: "ctrl-alt-up",
                key: "up",
                key_char: None,
                modifiers: modifiers(true, true, false, false, false),
                expected: Some(b"\x1b[1;7A"),
            },
            Row {
                // infocmp xterm-256color: kind=\E[1;2B (Shift-Down's own sequence)
                name: "shift-down",
                key: "down",
                key_char: None,
                modifiers: modifiers(false, false, true, false, false),
                expected: Some(b"\x1b[1;2B"),
            },
            Row {
                // ctlseqs modifier-number table, code 5 = Control
                name: "ctrl-down",
                key: "down",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x1b[1;5B"),
            },
            Row {
                // ctlseqs modifier-number table, code 3 = Alt
                name: "alt-down",
                key: "down",
                key_char: None,
                modifiers: modifiers(false, true, false, false, false),
                expected: Some(b"\x1b[1;3B"),
            },
            Row {
                // ctlseqs modifier-number table, code 6 = Shift+Control
                name: "shift-ctrl-down",
                key: "down",
                key_char: None,
                modifiers: modifiers(true, false, true, false, false),
                expected: Some(b"\x1b[1;6B"),
            },
            Row {
                // ctlseqs modifier-number table, code 4 = Shift+Alt
                name: "shift-alt-down",
                key: "down",
                key_char: None,
                modifiers: modifiers(false, true, true, false, false),
                expected: Some(b"\x1b[1;4B"),
            },
            Row {
                // ctlseqs modifier-number table, code 7 = Alt+Control
                name: "ctrl-alt-down",
                key: "down",
                key_char: None,
                modifiers: modifiers(true, true, false, false, false),
                expected: Some(b"\x1b[1;7B"),
            },
            Row {
                // infocmp xterm-256color: kHOM=\E[1;2H
                name: "shift-home",
                key: "home",
                key_char: None,
                modifiers: modifiers(false, false, true, false, false),
                expected: Some(b"\x1b[1;2H"),
            },
            Row {
                // ctlseqs modifier-number table, code 5 = Control
                name: "ctrl-home",
                key: "home",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x1b[1;5H"),
            },
            Row {
                // ctlseqs modifier-number table, code 3 = Alt (no word-motion exception for
                // Home - only Left/Right/Backspace have one)
                name: "alt-home",
                key: "home",
                key_char: None,
                modifiers: modifiers(false, true, false, false, false),
                expected: Some(b"\x1b[1;3H"),
            },
            Row {
                // ctlseqs modifier-number table, code 6 = Shift+Control
                name: "shift-ctrl-home",
                key: "home",
                key_char: None,
                modifiers: modifiers(true, false, true, false, false),
                expected: Some(b"\x1b[1;6H"),
            },
            Row {
                // ctlseqs modifier-number table, code 4 = Shift+Alt
                name: "shift-alt-home",
                key: "home",
                key_char: None,
                modifiers: modifiers(false, true, true, false, false),
                expected: Some(b"\x1b[1;4H"),
            },
            Row {
                // ctlseqs modifier-number table, code 7 = Alt+Control
                name: "ctrl-alt-home",
                key: "home",
                key_char: None,
                modifiers: modifiers(true, true, false, false, false),
                expected: Some(b"\x1b[1;7H"),
            },
            Row {
                // infocmp xterm-256color: kEND=\E[1;2F
                name: "shift-end",
                key: "end",
                key_char: None,
                modifiers: modifiers(false, false, true, false, false),
                expected: Some(b"\x1b[1;2F"),
            },
            Row {
                // ctlseqs modifier-number table, code 5 = Control
                name: "ctrl-end",
                key: "end",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x1b[1;5F"),
            },
            Row {
                // ctlseqs modifier-number table, code 3 = Alt
                name: "alt-end",
                key: "end",
                key_char: None,
                modifiers: modifiers(false, true, false, false, false),
                expected: Some(b"\x1b[1;3F"),
            },
            Row {
                // ctlseqs modifier-number table, code 6 = Shift+Control
                name: "shift-ctrl-end",
                key: "end",
                key_char: None,
                modifiers: modifiers(true, false, true, false, false),
                expected: Some(b"\x1b[1;6F"),
            },
            Row {
                // ctlseqs modifier-number table, code 4 = Shift+Alt
                name: "shift-alt-end",
                key: "end",
                key_char: None,
                modifiers: modifiers(false, true, true, false, false),
                expected: Some(b"\x1b[1;4F"),
            },
            Row {
                // ctlseqs modifier-number table, code 7 = Alt+Control
                name: "ctrl-alt-end",
                key: "end",
                key_char: None,
                modifiers: modifiers(true, true, false, false, false),
                expected: Some(b"\x1b[1;7F"),
            },
            Row {
                // infocmp xterm-256color: kPRV=\E[5;2~
                name: "shift-pageup",
                key: "pageup",
                key_char: None,
                modifiers: modifiers(false, false, true, false, false),
                expected: Some(b"\x1b[5;2~"),
            },
            Row {
                // ctlseqs modifier-number table, code 5 = Control
                name: "ctrl-pageup",
                key: "pageup",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x1b[5;5~"),
            },
            Row {
                // ctlseqs modifier-number table, code 3 = Alt
                name: "alt-pageup",
                key: "pageup",
                key_char: None,
                modifiers: modifiers(false, true, false, false, false),
                expected: Some(b"\x1b[5;3~"),
            },
            Row {
                // ctlseqs modifier-number table, code 6 = Shift+Control
                name: "shift-ctrl-pageup",
                key: "pageup",
                key_char: None,
                modifiers: modifiers(true, false, true, false, false),
                expected: Some(b"\x1b[5;6~"),
            },
            Row {
                // ctlseqs modifier-number table, code 4 = Shift+Alt
                name: "shift-alt-pageup",
                key: "pageup",
                key_char: None,
                modifiers: modifiers(false, true, true, false, false),
                expected: Some(b"\x1b[5;4~"),
            },
            Row {
                // ctlseqs modifier-number table, code 7 = Alt+Control
                name: "ctrl-alt-pageup",
                key: "pageup",
                key_char: None,
                modifiers: modifiers(true, true, false, false, false),
                expected: Some(b"\x1b[5;7~"),
            },
            Row {
                // infocmp xterm-256color: kNXT=\E[6;2~
                name: "shift-pagedown",
                key: "pagedown",
                key_char: None,
                modifiers: modifiers(false, false, true, false, false),
                expected: Some(b"\x1b[6;2~"),
            },
            Row {
                // ctlseqs modifier-number table, code 5 = Control
                name: "ctrl-pagedown",
                key: "pagedown",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x1b[6;5~"),
            },
            Row {
                // ctlseqs modifier-number table, code 3 = Alt
                name: "alt-pagedown",
                key: "pagedown",
                key_char: None,
                modifiers: modifiers(false, true, false, false, false),
                expected: Some(b"\x1b[6;3~"),
            },
            Row {
                // ctlseqs modifier-number table, code 6 = Shift+Control
                name: "shift-ctrl-pagedown",
                key: "pagedown",
                key_char: None,
                modifiers: modifiers(true, false, true, false, false),
                expected: Some(b"\x1b[6;6~"),
            },
            Row {
                // ctlseqs modifier-number table, code 4 = Shift+Alt
                name: "shift-alt-pagedown",
                key: "pagedown",
                key_char: None,
                modifiers: modifiers(false, true, true, false, false),
                expected: Some(b"\x1b[6;4~"),
            },
            Row {
                // ctlseqs modifier-number table, code 7 = Alt+Control
                name: "ctrl-alt-pagedown",
                key: "pagedown",
                key_char: None,
                modifiers: modifiers(true, true, false, false, false),
                expected: Some(b"\x1b[6;7~"),
            },
            Row {
                // infocmp xterm-256color: kDC=\E[3;2~
                name: "shift-delete",
                key: "delete",
                key_char: None,
                modifiers: modifiers(false, false, true, false, false),
                expected: Some(b"\x1b[3;2~"),
            },
            Row {
                // ctlseqs modifier-number table, code 5 = Control
                name: "ctrl-delete",
                key: "delete",
                key_char: None,
                modifiers: modifiers(true, false, false, false, false),
                expected: Some(b"\x1b[3;5~"),
            },
            Row {
                // ctlseqs modifier-number table, code 3 = Alt
                name: "alt-delete",
                key: "delete",
                key_char: None,
                modifiers: modifiers(false, true, false, false, false),
                expected: Some(b"\x1b[3;3~"),
            },
            Row {
                // ctlseqs modifier-number table, code 6 = Shift+Control
                name: "shift-ctrl-delete",
                key: "delete",
                key_char: None,
                modifiers: modifiers(true, false, true, false, false),
                expected: Some(b"\x1b[3;6~"),
            },
            Row {
                // ctlseqs modifier-number table, code 4 = Shift+Alt
                name: "shift-alt-delete",
                key: "delete",
                key_char: None,
                modifiers: modifiers(false, true, true, false, false),
                expected: Some(b"\x1b[3;4~"),
            },
            Row {
                // ctlseqs modifier-number table, code 7 = Alt+Control
                name: "ctrl-alt-delete",
                key: "delete",
                key_char: None,
                modifiers: modifiers(true, true, false, false, false),
                expected: Some(b"\x1b[3;7~"),
            },
            Row {
                // spec R9: macOS Terminal.app's own default ("delete word back"), the third
                // of the one named-key exception's three keys
                name: "alt-backspace (delete word back, macOS Terminal.app convention)",
                key: "backspace",
                key_char: None,
                modifiers: modifiers(false, true, false, false, false),
                expected: Some(b"\x1b\x7f"),
            },
            Row {
                // spec R9's own named example: Alt-b's `key_char` is the Option layer's own
                // composed character ("∫"), not "b" - deliberately different from `key` here
                // so this row can only pass if the code really reads `key`, not `key_char`
                name: "alt-b (plain Alt-letter, ESC + key's own unmodified byte)",
                key: "b",
                key_char: Some("∫"),
                modifiers: modifiers(false, true, false, false, false),
                expected: Some(b"\x1bb"),
            },
            Row {
                // review finding 3: traced against the pinned `gpui_macos` source's own
                // `parse_keystroke` - a letter's own `key` stays lowercase ("b") even with
                // Shift held, and `modifiers.shift` stays `true`, unused by the pre-fix
                // code. `key_char` is left deliberately irrelevant again (the Option
                // layer's own composed character), so this row only passes if the fix
                // reads `key` and uppercases it itself, not `key_char`.
                name: "alt-shift-b (uppercase letter: ESC + the shifted letter, not key's own lowercase byte)",
                key: "b",
                key_char: Some("∫"),
                modifiers: modifiers(false, true, true, false, false),
                expected: Some(b"\x1bB"),
            },
            Row {
                // review finding 3's other half: for a non-letter, the same pinned source
                // resets `shift` to `false` and sets `key` itself to the already-shifted
                // character (`chars_with_shift`, e.g. `.` held with Shift becomes `key:
                // ">"`) before this function ever runs - so this row's `modifiers.shift` is
                // `false`, matching GPUI's own real output, and proves the existing "ESC +
                // key" path already sends the right byte with no extra handling needed.
                name: "alt-shift-period (non-letter: GPUI's own key is already the shifted character)",
                key: ">",
                key_char: None,
                modifiers: modifiers(false, true, false, false, false),
                expected: Some(b"\x1b>"),
            },
            Row {
                name: "cmd-anything (never sent)",
                key: "c",
                key_char: Some("c"),
                modifiers: modifiers(false, false, false, true, false),
                expected: None,
            },
            Row {
                name: "cmd-left (ctrl-a on the main screen, R8)",
                key: "left",
                key_char: None,
                modifiers: modifiers(false, false, false, true, false),
                expected: Some(b"\x01"),
            },
            Row {
                name: "fn-anything (dropped)",
                key: "f",
                key_char: Some("f"),
                modifiers: modifiers(false, false, false, false, true),
                expected: None,
            },
        ]
    }

    fn option(shift: bool) -> Modifiers {
        modifiers(false, true, shift, false, false)
    }

    /// `type-as-in-any-mac-terminal` R2: nothing is sent, so the input method gets the key.
    #[test]
    fn under_characters_option_with_a_printable_key_sends_no_bytes() {
        for (key, key_char) in [
            ("3", Some("#")),
            ("b", Some("\u{222b}")),
            (".", Some("\u{2265}")),
            ("e", None),
            ("space", Some("\u{a0}")),
        ] {
            for shift in [false, true] {
                assert_eq!(
                    key_to_bytes(
                        key,
                        key_char,
                        option(shift),
                        false,
                        false,
                        OptionKey::Characters
                    ),
                    None,
                    "key {key:?}, shift {shift}"
                );
            }
        }
    }

    /// `type-as-in-any-mac-terminal` R4.
    #[test]
    fn under_alt_option_with_a_printable_key_sends_escape_and_the_key() {
        for (key, shift, expected) in [
            ("b", false, b"\x1bb".as_slice()),
            ("b", true, b"\x1bB"),
            ("3", false, b"\x1b3"),
            (".", false, b"\x1b."),
            ("space", false, b"\x1b "),
            ("e", false, b"\x1be"),
        ] {
            assert_eq!(
                key_to_bytes(key, None, option(shift), false, false, OptionKey::Alt).as_deref(),
                Some(expected),
                "key {key:?}, shift {shift}"
            );
        }
    }

    /// `type-as-in-any-mac-terminal` R5: what Option does with a printable key is all the
    /// setting changes, so every named key in the table maps the same under the other value.
    #[test]
    fn every_named_key_in_the_table_maps_the_same_under_characters() {
        let named: Vec<Row> = table()
            .into_iter()
            .filter(|row| row.key != "space" && row.key.chars().count() > 1)
            .collect();
        for expected in [b"\x1bb".as_slice(), b"\x1bf", b"\x1b\x7f", b"\x1b[Z"] {
            assert!(named.iter().any(|row| row.expected == Some(expected)));
        }
        for row in named {
            let actual = key_to_bytes(
                row.key,
                row.key_char,
                row.modifiers,
                false,
                false,
                OptionKey::Characters,
            );
            assert_eq!(actual.as_deref(), row.expected, "row {:?}", row.name);
        }
    }

    #[test]
    fn every_row_in_the_plans_own_table_maps_as_the_plan_says() {
        for row in table() {
            let actual = key_to_bytes_default(row.key, row.key_char, row.modifiers);
            assert_eq!(
                actual.as_deref(),
                row.expected,
                "row {:?}: key={:?} key_char={:?} modifiers={:?}",
                row.name,
                row.key,
                row.key_char,
                row.modifiers,
            );
        }
    }

    /// R10, extended past its own literal "arrows" wording (review finding 2): a bare,
    /// unmodified arrow, Home or End sends the `SS3` form once `application_cursor_keys` is
    /// `true` - source: this machine's own `infocmp xterm-256color` (`kcuu1=\EOA`,
    /// `kcud1=\EOB`, `kcuf1=\EOC`, `kcub1=\EOD` for the arrows; `khome=\EOH`, `kend=\EOF` for
    /// Home/End - the same application form under the same `smkx`, run myself, not quoted
    /// from memory).
    #[test]
    fn bare_arrow_home_end_sends_ss3_when_application_cursor_keys_is_on() {
        let cases: &[(&str, &[u8])] = &[
            ("up", b"\x1bOA"),
            ("down", b"\x1bOB"),
            ("right", b"\x1bOC"),
            ("left", b"\x1bOD"),
            ("home", b"\x1bOH"),
            ("end", b"\x1bOF"),
        ];
        for (key, expected) in cases {
            let actual = key_to_bytes(key, None, none(), true, false, OptionKey::Alt);
            assert_eq!(
                actual.as_deref(),
                Some(*expected),
                "bare {key} with application_cursor_keys=true",
            );
        }
    }

    /// R10's other state: the same bare arrow, Home or End sends the plain `CSI` form
    /// (today's behaviour, the same bytes the plan's own table above already checks) once
    /// `application_cursor_keys` is `false`.
    #[test]
    fn bare_arrow_home_end_sends_csi_when_application_cursor_keys_is_off() {
        let cases: &[(&str, &[u8])] = &[
            ("up", b"\x1b[A"),
            ("down", b"\x1b[B"),
            ("right", b"\x1b[C"),
            ("left", b"\x1b[D"),
            ("home", b"\x1b[H"),
            ("end", b"\x1b[F"),
        ];
        for (key, expected) in cases {
            let actual = key_to_bytes(key, None, none(), false, false, OptionKey::Alt);
            assert_eq!(
                actual.as_deref(),
                Some(*expected),
                "bare {key} with application_cursor_keys=false",
            );
        }
    }

    /// R10's own stated scope, now including Home and End (review finding 2's own closing
    /// clause - "Modified Home and End keep the `CSI 1 ; n H` / `F` form in both modes"): a
    /// *modified* arrow, Home or End always sends `CSI`, with its own modifier parameter,
    /// whichever `application_cursor_keys` is - the `SS3` form has no parameter slot for a
    /// modifier, so `application_cursor_keys` is never consulted once a modifier is held
    /// (R9's own design text). Without Home/End in this loop, `application_cursor_keys =
    /// true` was only ever exercised against `ctrl-left`, leaving the exact branch review
    /// flagged - a modified Home/End falling into [`bare_cursor_key_bytes`]'s new `SS3` arm
    /// instead of staying on `CSI` - unproven; the table above only ever runs with the flag
    /// pinned `false` ([`key_to_bytes_default`]).
    #[test]
    fn modified_arrow_home_end_ignores_application_cursor_keys_either_way() {
        let cases: &[(&str, Modifiers, &[u8])] = &[
            (
                "left",
                modifiers(true, false, false, false, false),
                b"\x1b[1;5D",
            ),
            (
                "home",
                modifiers(true, false, false, false, false),
                b"\x1b[1;5H",
            ),
            (
                "end",
                modifiers(true, false, false, false, false),
                b"\x1b[1;5F",
            ),
        ];
        for (key, held, expected) in cases {
            for application_cursor_keys in [true, false] {
                let actual = key_to_bytes(
                    key,
                    None,
                    *held,
                    application_cursor_keys,
                    false,
                    OptionKey::Alt,
                );
                assert_eq!(
                    actual.as_deref(),
                    Some(*expected),
                    "ctrl-{key} with application_cursor_keys={application_cursor_keys}",
                );
            }
        }
    }

    /// Every key string this test asks `named_key_bytes` itself about - a superset of what
    /// it currently maps (`f13` is deliberately included as a dropped boundary case, module
    /// doc's own "f13 and above -> None"), never a parallel claim about what the mapping
    /// *should* contain. The real question this test asks, per key, is only ever "does
    /// `named_key_bytes` say `Some` here, and does the table have a row proving it" - driven
    /// by the function's own real output, not a second, independently maintained list
    /// (review finding: the previous version compared this fixture's own hardcoded list
    /// against itself, so it could not fail when `named_key_bytes` lost or gained a key).
    const CANDIDATE_NAMED_KEYS: &[&str] = &[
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
        "f13",
    ];

    /// For every candidate key, `named_key_bytes`'s own real answer ("is this mapped at
    /// all") must agree with whether the table has a row proving it - a row whose own
    /// `expected` is `Some`, not merely a row that mentions the key (the existing "f13
    /// (dropped)" row names `key: "f13"` precisely to prove it is *not* mapped, and must not
    /// itself count as proof that it is). If `named_key_bytes` ever loses a mapping this
    /// table still claims, or gains one this table never proves, the two sides disagree and
    /// this fails - not a hand-maintained list repeating what the match arms already say.
    ///
    /// Bare, unmodified keys only (every row this check walks uses `shift: false` and no
    /// other modifier): the new modifier-bearing rows above go through `key_to_bytes` and
    /// its own new steps, not through `named_key_bytes` directly, so they are out of this
    /// particular check's own scope.
    #[test]
    fn every_key_named_key_bytes_maps_has_a_row_proving_it_and_no_other_key_does() {
        let rows = table();
        for key in CANDIDATE_NAMED_KEYS {
            let really_mapped = named_key_bytes(key, false).is_some();
            let table_claims_it_is_mapped = rows
                .iter()
                .any(|row| row.key == *key && row.modifiers == none() && row.expected.is_some());
            assert_eq!(
                really_mapped, table_claims_it_is_mapped,
                "named_key_bytes({key:?}, false).is_some() = {really_mapped}, but the table's \
                 own claim that it is mapped (bare, unmodified) = {table_claims_it_is_mapped} - \
                 these must agree",
            );
        }
    }

    fn command(control: bool, alt: bool, shift: bool) -> Modifiers {
        modifiers(control, alt, shift, true, false)
    }

    #[test]
    fn cmd_left_and_right_send_the_line_ends_on_the_main_screen_and_home_and_end_on_the_other() {
        // (alternate screen, application cursor keys, Cmd-Left, Cmd-Right)
        let rows: [(bool, bool, &[u8], &[u8]); 4] = [
            (false, false, b"\x01", b"\x05"),
            (false, true, b"\x01", b"\x05"),
            (true, false, b"\x1b[H", b"\x1b[F"),
            (true, true, b"\x1bOH", b"\x1bOF"),
        ];
        for (alternate, application, left, right) in rows {
            for (key, expected) in [("left", left), ("right", right)] {
                for option_key in [OptionKey::Characters, OptionKey::Alt] {
                    let held = command(false, false, false);
                    let actual = key_to_bytes(key, None, held, application, alternate, option_key);
                    assert_eq!(
                        actual.as_deref(),
                        Some(expected),
                        "cmd-{key}, alternate {alternate}, application {application}"
                    );
                }
            }
        }
    }

    #[test]
    fn cmd_left_and_right_with_a_further_modifier_send_nothing() {
        let held = [
            command(false, false, true),
            command(true, false, false),
            command(false, true, false),
            command(true, true, true),
            modifiers(false, false, false, true, true),
        ];
        for key in ["left", "right"] {
            for modifiers in held {
                for alternate in [false, true] {
                    let actual =
                        key_to_bytes(key, None, modifiers, false, alternate, OptionKey::Alt);
                    assert_eq!(actual, None, "{key} with {modifiers:?}");
                }
            }
        }
    }
}
