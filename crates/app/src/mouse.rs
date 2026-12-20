//! The mouse-event-to-bytes encoder (R5's encoding half): a pure function from a mouse
//! gesture's own shape (`Action`, an optional `Button`, `gpui::Modifiers`, a 1-based
//! column/row and the pane's own `steg_sdk::MouseMode`) to the bytes a terminal program
//! expects, or `None` if nothing is sent. The same plain-function shape `keys.rs` already
//! has: no `gpui::Window`, no socket, no dependency on anything but `gpui::Modifiers` (plain
//! data) and `steg_sdk::MouseMode`/`MouseFormat` (also plain data, already crossing the
//! API). `Action` and `Button` are small enums this module owns, not `gpui`'s own
//! `MouseButton` - wheel events are not a "button" in `gpui` at all (a separate
//! `ScrollWheelEvent`), so a shared type would not fit either side.
//!
//! Byte sequences below are the published xterm/ECMA-48 convention (xterm's own `ctlseqs`
//! document, sections "Mouse Tracking" and "SGR Extended Mouse Mode"), quoted inline beside
//! each formula. Nothing here was read from or adapted from Zed's or any other GPL
//! terminal's source (doc-13 R59) - the convention is public, the code is fresh.
//!
//! This task covers exactly two of `steg_sdk::MouseFormat`'s four variants:
//! - [`steg_sdk::MouseFormat::Sgr`] (mode 1006): [`sgr_bytes`], below.
//! - [`steg_sdk::MouseFormat::Normal`] (the legacy/X10 byte encoding): [`legacy_bytes`],
//!   below.
//!
//! `MouseFormat::Utf8` (mode 1005) and `MouseFormat::Urxvt` (mode 1015) report nothing at
//! all here - [`mouse_report_bytes`] returns `None` for either, never reusing the legacy or
//! SGR encoding a program that asked for one of these two did not ask for and would
//! misparse. SGR-pixels (mode 1016) needs no case here at all: `steg_sdk::MouseFormat`
//! deliberately has no variant for it (Task 02's own sdk cut), so there is no match arm that
//! could be written for it even if this task wanted one. This function reads `mode.format`
//! only; `mode.tracking` decides *whether* a caller reports a gesture at all (R5/R6, Step
//! 10's own job), never *how* one already decided to report is encoded, so it plays no part
//! here (confirmed by `tracking_field_is_never_consulted`, below).
//!
//! `button: None` is meaningful in exactly one case: a [`legacy_bytes`] release, where the
//! format itself has no way to say which button was released (xterm's own documented
//! ambiguity - see `legacy_bytes`'s own doc). Every other combination with no button -
//! [`Action::Press`] or [`Action::Drag`] with `button: None`, or an [`steg_sdk::MouseFormat::
//! Sgr`] release with `button: None` - returns `None`: no publication this task found
//! defines a byte sequence for a button-less press or drag (that is mode 1003's "any-event"
//! tracking, which none of R12's four named programs asks for), and SGR's own release always
//! needs the real button number, which an unspecified one cannot supply. This is a
//! deliberately left-open case, not an oversight - see the task's own pull request for the
//! note.

// `cargo clippy --workspace --all-targets --all-features -- -D warnings` (the `lint` recipe
// `just check` runs) does flag this module's dead code on the plain, non-test build: every
// item here is reached only from `mouse_report_bytes`, and nothing outside this module's own
// `#[cfg(test)]` block calls that yet (Task 10's job). One module-level `#[expect]`, not one
// per item, since reachability is all-or-nothing here - once Task 10 adds a real caller,
// every item below becomes reachable in the same build and this attribute itself starts
// failing (an `#[expect]` that never fires is an error), forcing its own removal rather than
// going stale. `cfg_attr(not(test), ...)`, not a bare `#[expect]`, because the test build's
// own `#[cfg(test)] mod tests` already calls every item here, so the expectation would go
// unfulfilled (itself a hard error under `-D warnings`) in that build - the same two-build
// split `just check-packages` already exercises for other lints.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "called by Task 10's mouse event handling, not yet wired"
    )
)]

use gpui::Modifiers;
use steg_sdk::{MouseFormat, MouseMode};

/// What happened to a button (or, for [`Action::Drag`], what happened while one was held).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    /// A button went down.
    Press,
    /// A button came up.
    Release,
    /// The pointer moved while a button was held.
    Drag,
}

/// Which button a gesture names (xterm ctlseqs: buttons 1-3 are the ordinary mouse buttons;
/// 4 and 5 are the wheel, reported as a press only - see `button_event_code`'s own doc).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Button {
    /// Button 1.
    Left,
    /// Button 2.
    Middle,
    /// Button 3.
    Right,
    /// Button 4, reported only as a press (xterm ctlseqs: "release events for the wheel
    /// buttons are not reported").
    WheelUp,
    /// Button 5, reported only as a press, the same rule as `WheelUp`.
    WheelDown,
}

/// Encodes one mouse gesture into the bytes `mode.format` says a pane's program expects, or
/// `None` if nothing is sent - either because this format never reports it (a wheel
/// release, a button-less press or drag; see the module doc), or because `mode.format` is
/// `Utf8` or `Urxvt`, neither built by this task.
pub(crate) fn mouse_report_bytes(
    action: Action,
    button: Option<Button>,
    modifiers: Modifiers,
    column: u16,
    row: u16,
    mode: MouseMode,
) -> Option<Vec<u8>> {
    match mode.format {
        MouseFormat::Sgr => sgr_bytes(action, button, modifiers, column, row),
        MouseFormat::Normal => legacy_bytes(action, button, modifiers, column, row),
        MouseFormat::Utf8 | MouseFormat::Urxvt => None,
    }
}

/// A button's own base event code - xterm ctlseqs, "Mouse Tracking": "the low two bits of
/// _Cb_ encode button information: 0=MB1 pressed, 1=MB2 pressed, 2=MB3 pressed" (so `Cb` is
/// `button - 1` for the three ordinary buttons), and "wheel mice may return buttons 4 and
/// 5. Those buttons are represented by the same event codes as buttons 1 and 2
/// respectively, except that 64 is added to the event code."
fn button_event_code(button: Button) -> u32 {
    match button {
        Button::Left => 0,
        Button::Middle => 1,
        Button::Right => 2,
        Button::WheelUp => 64,
        Button::WheelDown => 65,
    }
}

/// The modifier bits xterm adds to the event code, the same in both formats - xterm
/// ctlseqs, "Mouse Tracking": "the next three bits encode the modifiers... 4=Shift, 8=Meta,
/// and 16=Control."
fn modifier_bits(modifiers: Modifiers) -> u32 {
    u32::from(modifiers.shift) * 4
        + u32::from(modifiers.alt) * 8
        + u32::from(modifiers.control) * 16
}

/// Whether `button` is one of the two wheel buttons, which a release never reports in
/// either format - xterm ctlseqs, "Mouse Tracking": "release events for the wheel buttons
/// are not reported."
fn is_wheel(button: Button) -> bool {
    matches!(button, Button::WheelUp | Button::WheelDown)
}

/// The SGR (1006) format: `CSI < Cb ; Px ; Py M` for a press or a drag, `CSI < Cb ; Px ; Py
/// m` for a release - xterm ctlseqs, "SGR Extended Mouse Mode": "the normal mouse response
/// is altered to use CSI < followed by semicolon-separated... encoded button value, Px and
/// Py ordinates and a final character which is M for button press and m for button
/// release," and "the encoded button value in this case does not add 32 since that was
/// useful only in the X10 scheme." `Px`/`Py` are `column`/`row` as plain decimal text,
/// 1-based, with no offset and no upper limit (unlike [`legacy_bytes`]).
///
/// Unlike the legacy format, a release here still carries its own button's real event code,
/// since SGR never loses which button was released, so `button` must be `Some` for a
/// release to be reported at all: `None` for an unspecified release (this format has no
/// fixed "3" to fall back on the way legacy does), and `None` for a wheel button's release
/// (the same rule as legacy, quoted above). A motion event (`Action::Drag`) is neither a
/// press nor a release, so it ends in `M`, the same as a press: the quoted text names only
/// those two cases for the final character, and a drag is reported as a plain button event
/// with the motion bit added (`Action::Drag` below), not as its own kind of event.
fn sgr_bytes(
    action: Action,
    button: Option<Button>,
    modifiers: Modifiers,
    column: u16,
    row: u16,
) -> Option<Vec<u8>> {
    let button = button?;
    if matches!(action, Action::Release) && is_wheel(button) {
        return None;
    }
    let event_code = match action {
        Action::Press | Action::Release => button_event_code(button),
        Action::Drag => 32 + button_event_code(button),
    };
    let cb = event_code + modifier_bits(modifiers);
    let final_character = if matches!(action, Action::Release) {
        'm'
    } else {
        'M'
    };
    Some(format!("\x1b[<{cb};{column};{row}{final_character}").into_bytes())
}

/// The legacy/`Normal` format (DEC private modes 1000/1002/1003, no 1006): `CSI M` followed
/// by three bytes, `Cb`/`Cx`/`Cy`, each the computed value plus 32 - xterm ctlseqs, "Mouse
/// Tracking": "parameters... for all mouse tracking escape sequences generated by xterm
/// encode numeric parameters in a single character as value+32." `column`/`row` above 223
/// return `None` rather than an overflowed or wrapped byte - this format's own documented
/// limit ("the original X10 mouse protocol limits the Cx and Cy ordinates to 223
/// (=255-32)"), not a choice made here.
///
/// A release's own event code is the fixed value 3, regardless of which button - xterm's own
/// documented ambiguity ("3=release", the same two bits as the three buttons' own 0/1/2, but
/// with no way to tell which button this was): `button` may be `None` for a release here,
/// the one case in this whole module where that is meaningful, and `Some` of any non-wheel
/// button produces the exact same bytes, since this format cannot distinguish them. A wheel
/// button's own release is still never reported, the same rule [`sgr_bytes`] applies, quoted
/// on `is_wheel`.
fn legacy_bytes(
    action: Action,
    button: Option<Button>,
    modifiers: Modifiers,
    column: u16,
    row: u16,
) -> Option<Vec<u8>> {
    if column > 223 || row > 223 {
        return None;
    }
    let event_code = match action {
        Action::Press => button_event_code(button?),
        Action::Drag => 32 + button_event_code(button?),
        Action::Release => {
            if button.is_some_and(is_wheel) {
                return None;
            }
            3
        }
    };
    let cb = event_code + modifier_bits(modifiers);
    let plus_32 = |value: u32| -> u8 {
        // SAFETY-free: `value` is at most 223 (checked above) for the coordinates, and at
        // most 125 (65 wheel-down + 32 drag + 4 + 8 + 16 every modifier) for `cb` - every
        // call below stays under 256 once 32 is added, so this never truncates.
        (value + 32) as u8
    };
    Some(vec![
        0x1b,
        b'[',
        b'M',
        plus_32(cb),
        plus_32(u32::from(column)),
        plus_32(u32::from(row)),
    ])
}

#[cfg(test)]
mod tests {
    use steg_sdk::MouseTracking;

    use super::*;

    fn modifiers(shift: bool, alt: bool, control: bool) -> Modifiers {
        Modifiers {
            shift,
            alt,
            control,
            platform: false,
            function: false,
        }
    }

    fn mode(format: MouseFormat) -> MouseMode {
        MouseMode {
            tracking: MouseTracking::Normal,
            format,
        }
    }

    struct Row {
        name: &'static str,
        action: Action,
        button: Option<Button>,
        modifiers: Modifiers,
        column: u16,
        row: u16,
        format: MouseFormat,
        expected: Option<&'static [u8]>,
    }

    fn table() -> Vec<Row> {
        vec![
            // --- SGR (1006): "CSI < Cb ; Px ; Py M/m", Cb with no +32 offset (xterm
            // ctlseqs, "SGR Extended Mouse Mode") ---
            Row {
                name: "sgr press left",
                action: Action::Press,
                button: Some(Button::Left),
                modifiers: modifiers(false, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: Some(b"\x1b[<0;10;20M"),
            },
            Row {
                name: "sgr release left",
                action: Action::Release,
                button: Some(Button::Left),
                modifiers: modifiers(false, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: Some(b"\x1b[<0;10;20m"),
            },
            Row {
                name: "sgr drag left",
                action: Action::Drag,
                button: Some(Button::Left),
                modifiers: modifiers(false, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: Some(b"\x1b[<32;10;20M"),
            },
            Row {
                name: "sgr press middle",
                action: Action::Press,
                button: Some(Button::Middle),
                modifiers: modifiers(false, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: Some(b"\x1b[<1;10;20M"),
            },
            Row {
                name: "sgr release middle",
                action: Action::Release,
                button: Some(Button::Middle),
                modifiers: modifiers(false, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: Some(b"\x1b[<1;10;20m"),
            },
            Row {
                name: "sgr drag middle",
                action: Action::Drag,
                button: Some(Button::Middle),
                modifiers: modifiers(false, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: Some(b"\x1b[<33;10;20M"),
            },
            Row {
                name: "sgr press right",
                action: Action::Press,
                button: Some(Button::Right),
                modifiers: modifiers(false, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: Some(b"\x1b[<2;10;20M"),
            },
            Row {
                name: "sgr release right",
                action: Action::Release,
                button: Some(Button::Right),
                modifiers: modifiers(false, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: Some(b"\x1b[<2;10;20m"),
            },
            Row {
                name: "sgr drag right",
                action: Action::Drag,
                button: Some(Button::Right),
                modifiers: modifiers(false, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: Some(b"\x1b[<34;10;20M"),
            },
            Row {
                name: "sgr press wheel-up",
                action: Action::Press,
                button: Some(Button::WheelUp),
                modifiers: modifiers(false, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: Some(b"\x1b[<64;10;20M"),
            },
            Row {
                name: "sgr press wheel-down",
                action: Action::Press,
                button: Some(Button::WheelDown),
                modifiers: modifiers(false, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: Some(b"\x1b[<65;10;20M"),
            },
            Row {
                name: "sgr release wheel-up sends nothing (wheel release never reported)",
                action: Action::Release,
                button: Some(Button::WheelUp),
                modifiers: modifiers(false, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: None,
            },
            Row {
                name: "sgr release with no button sends nothing (sgr always needs the real button)",
                action: Action::Release,
                button: None,
                modifiers: modifiers(false, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: None,
            },
            Row {
                name: "sgr press with no button sends nothing (no convention for a button-less press)",
                action: Action::Press,
                button: None,
                modifiers: modifiers(false, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: None,
            },
            Row {
                // nit: the same `button?` early return the two rows above exercise, for
                // the third action this module's `button: None` is never defined for
                name: "sgr drag with no button sends nothing (no convention for a button-less drag either)",
                action: Action::Drag,
                button: None,
                modifiers: modifiers(false, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: None,
            },
            Row {
                // nit: a wheel button combined with a modifier - button_event_code(64) +
                // modifier_bits(shift=4) = 68, no +32 offset in sgr
                name: "sgr press wheel-up with shift",
                action: Action::Press,
                button: Some(Button::WheelUp),
                modifiers: modifiers(true, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: Some(b"\x1b[<68;10;20M"),
            },
            Row {
                name: "sgr press left with shift",
                action: Action::Press,
                button: Some(Button::Left),
                modifiers: modifiers(true, false, false),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: Some(b"\x1b[<4;10;20M"),
            },
            Row {
                name: "sgr press left with alt and control",
                action: Action::Press,
                button: Some(Button::Left),
                modifiers: modifiers(false, true, true),
                column: 10,
                row: 20,
                format: MouseFormat::Sgr,
                expected: Some(b"\x1b[<24;10;20M"),
            },
            Row {
                name: "sgr has no coordinate limit, unlike legacy",
                action: Action::Press,
                button: Some(Button::Left),
                modifiers: modifiers(false, false, false),
                column: 1000,
                row: 2000,
                format: MouseFormat::Sgr,
                expected: Some(b"\x1b[<0;1000;2000M"),
            },
            // --- legacy/`Normal`: "CSI M" then Cb/Cx/Cy, each value+32 (xterm ctlseqs,
            // "Mouse Tracking") ---
            Row {
                name: "legacy press left",
                action: Action::Press,
                button: Some(Button::Left),
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x20\x21\x21"),
            },
            Row {
                name: "legacy press middle",
                action: Action::Press,
                button: Some(Button::Middle),
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x21\x21\x21"),
            },
            Row {
                name: "legacy press right",
                action: Action::Press,
                button: Some(Button::Right),
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x22\x21\x21"),
            },
            Row {
                name: "legacy drag left",
                action: Action::Drag,
                button: Some(Button::Left),
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x40\x21\x21"),
            },
            Row {
                name: "legacy drag middle",
                action: Action::Drag,
                button: Some(Button::Middle),
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x41\x21\x21"),
            },
            Row {
                name: "legacy drag right",
                action: Action::Drag,
                button: Some(Button::Right),
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x42\x21\x21"),
            },
            Row {
                name: "legacy release left - event code 3, the same as any other button's \
                       release (xterm's own stated ambiguity)",
                action: Action::Release,
                button: Some(Button::Left),
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x23\x21\x21"),
            },
            Row {
                name: "legacy release with no button - still reports event code 3, the one \
                       case this module's own button: None is meaningful",
                action: Action::Release,
                button: None,
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x23\x21\x21"),
            },
            Row {
                name: "legacy release middle - identical bytes to the left release above, \
                       completing the ambiguity claim across all three buttons",
                action: Action::Release,
                button: Some(Button::Middle),
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x23\x21\x21"),
            },
            Row {
                name: "legacy release right - identical bytes to the left release above, \
                       proving the ambiguity is real and not merely asserted",
                action: Action::Release,
                button: Some(Button::Right),
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x23\x21\x21"),
            },
            Row {
                name: "legacy press with no button sends nothing (no convention for a \
                       button-less press)",
                action: Action::Press,
                button: None,
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: None,
            },
            Row {
                // nit: the same `button?` early return the row above exercises, for the
                // third action this module's `button: None` is never defined for
                name: "legacy drag with no button sends nothing (no convention for a \
                       button-less drag either)",
                action: Action::Drag,
                button: None,
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: None,
            },
            Row {
                name: "legacy press wheel-up",
                action: Action::Press,
                button: Some(Button::WheelUp),
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x60\x21\x21"),
            },
            Row {
                name: "legacy press wheel-down",
                action: Action::Press,
                button: Some(Button::WheelDown),
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x61\x21\x21"),
            },
            Row {
                name: "legacy release wheel-up sends nothing (wheel release never reported)",
                action: Action::Release,
                button: Some(Button::WheelUp),
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: None,
            },
            Row {
                // nit: a wheel button combined with a modifier - button_event_code(64) +
                // modifier_bits(shift=4) = 68, +32 = 100 = 0x64, the same offset every
                // other legacy row above already uses
                name: "legacy press wheel-up with shift",
                action: Action::Press,
                button: Some(Button::WheelUp),
                modifiers: modifiers(true, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x64\x21\x21"),
            },
            Row {
                name: "legacy press left with shift",
                action: Action::Press,
                button: Some(Button::Left),
                modifiers: modifiers(true, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x24\x21\x21"),
            },
            Row {
                name: "legacy press left with alt and control",
                action: Action::Press,
                button: Some(Button::Left),
                modifiers: modifiers(false, true, true),
                column: 1,
                row: 1,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x38\x21\x21"),
            },
            Row {
                name: "legacy at the 223 limit still reports",
                action: Action::Press,
                button: Some(Button::Left),
                modifiers: modifiers(false, false, false),
                column: 223,
                row: 223,
                format: MouseFormat::Normal,
                expected: Some(b"\x1b[M\x20\xff\xff"),
            },
            Row {
                name: "legacy one column past the limit sends nothing",
                action: Action::Press,
                button: Some(Button::Left),
                modifiers: modifiers(false, false, false),
                column: 224,
                row: 1,
                format: MouseFormat::Normal,
                expected: None,
            },
            Row {
                name: "legacy one row past the limit sends nothing",
                action: Action::Press,
                button: Some(Button::Left),
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 224,
                format: MouseFormat::Normal,
                expected: None,
            },
            // --- Utf8 (1005) and Urxvt (1015): this task reports nothing for either ---
            Row {
                name: "utf8 reports nothing, not the legacy bytes",
                action: Action::Press,
                button: Some(Button::Left),
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Utf8,
                expected: None,
            },
            Row {
                name: "urxvt reports nothing, not the sgr bytes",
                action: Action::Press,
                button: Some(Button::Left),
                modifiers: modifiers(false, false, false),
                column: 1,
                row: 1,
                format: MouseFormat::Urxvt,
                expected: None,
            },
        ]
    }

    #[test]
    fn every_row_in_the_table_encodes_as_the_published_convention_says() {
        for row in table() {
            let actual = mouse_report_bytes(
                row.action,
                row.button,
                row.modifiers,
                row.column,
                row.row,
                mode(row.format),
            );
            assert_eq!(
                actual.as_deref(),
                row.expected,
                "row {:?}: action={:?} button={:?} modifiers={:?} column={} row={} format={:?}",
                row.name,
                row.action,
                row.button,
                row.modifiers,
                row.column,
                row.row,
                row.format,
            );
        }
    }

    /// `mouse_report_bytes` reads `mode.format` only - `mode.tracking` decides whether a
    /// caller reports a gesture at all (Step 10's own job), never how one already decided to
    /// report is encoded (module doc). Every `MouseTracking` variant, same format, same
    /// gesture, same bytes.
    #[test]
    fn tracking_field_is_never_consulted() {
        let expected = Some(b"\x1b[<0;10;20M".to_vec());
        for tracking in [
            MouseTracking::Normal,
            MouseTracking::Button,
            MouseTracking::Any,
        ] {
            let actual = mouse_report_bytes(
                Action::Press,
                Some(Button::Left),
                modifiers(false, false, false),
                10,
                20,
                MouseMode {
                    tracking,
                    format: MouseFormat::Sgr,
                },
            );
            assert_eq!(actual, expected, "tracking={tracking:?}");
        }
    }
}
