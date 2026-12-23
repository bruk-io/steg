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

// This task (10-app-mouse-events) is the real caller `mouse_report_bytes`'s own module
// doc, above, named as still missing: `decide`, below, calls it from `window.rs`'s mouse
// event handlers now, so the `#[expect(dead_code)]` that used to live here (Task 06's own
// placeholder, removed by this task per its own doc: "once Task 10 adds a real caller...
// this attribute itself starts failing") is gone - every item in this module is reachable
// in the plain, non-test build too.

use gpui::{Bounds, Modifiers, Pixels, Point};
use steg_sdk::{MouseFormat, MouseMode, MouseTracking, PaneId};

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

/// Which of `window.rs`'s own mouse-event handlers is asking [`decide`] what to do (R5/R6's
/// own event half, task 10) - the third axis beside the model's own mouse mode and whether
/// the alternate screen is active, since a wheel tick and a drag answer differently under
/// the same mode and the same held Shift ([`reports`]'s own doc).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gesture {
    /// A button went down or came up (`on_mouse_down`/`on_mouse_up`) - reportable under
    /// any [`MouseTracking`] level (xterm ctlseqs, "Mouse Tracking": mode 1000 alone
    /// already "reports button press and release events").
    Button,
    /// The pointer moved while a button was held (`on_mouse_move`'s own
    /// `MouseMoveEvent::dragging`) - reportable only under [`MouseTracking::Button`] or
    /// [`MouseTracking::Any`] ([`reports`]'s own doc).
    Motion,
    /// A wheel or trackpad tick (`on_scroll`) - reportable under any tracking level, the
    /// same as a button (xterm ctlseqs treats the wheel as buttons 4/5, with no separate
    /// tracking requirement of its own).
    Wheel,
}

/// What one mouse gesture should do, decided once by [`decide`] for every one of
/// `window.rs`'s own mouse-event handlers (R5/R6, task 10's own job, task.md's own four
/// names).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decision {
    /// The pane's program asked for mouse reports and gets one (R5): encode with
    /// [`mouse_report_bytes`] and send it, in place of any local behaviour.
    Report,
    /// Moves steg's own scrollback view instead (R3/R6): the primary screen, with no
    /// mouse reporting on for this gesture, or Shift held regardless of mode.
    Scroll,
    /// Sends the pane's own program a plain arrow key in the wheel's own direction
    /// instead (R6): the alternate screen's own case, which has no scrollback of its own
    /// to move into.
    ArrowKeys,
    /// Selects text in the app itself (R6/R7): a button or a drag with no mouse reporting on
    /// for this gesture, or Shift held regardless of mode. Only a left press's answer starts
    /// a selection (`window.rs`'s `press_in_pane`); the moves after it follow the press.
    Select,
}

/// Decides what one mouse `gesture` should do, given the pane's own mouse mode (`None` if
/// its program never turned one on), whether the alternate screen is active, and whether
/// Shift is held (R5/R6; task.md's own four names) - pure, no `gpui::Window` or socket
/// (`app.md`), so every one of `window.rs`'s own mouse-event handlers is a thin call into
/// this.
///
/// Shift always wins, over every mode and every tracking level (R6: "Holding Shift while
/// dragging always selects locally, even over a pane whose program has mouse reporting
/// on") - the one case task.md's own acceptance criteria name directly ("Shift overriding
/// an active mouse mode"): with Shift held, [`reports`] is never even consulted, so a
/// program that asked for mouse reports never gets one for this gesture, and the gesture
/// falls straight to the same local answer it would have gotten with no mouse mode at all.
#[must_use]
pub(crate) fn decide(
    gesture: Gesture,
    mode: Option<MouseMode>,
    alternate_screen: bool,
    shift: bool,
) -> Decision {
    if !shift && reports(gesture, mode) {
        return Decision::Report;
    }
    match gesture {
        Gesture::Wheel => {
            if alternate_screen {
                Decision::ArrowKeys
            } else {
                Decision::Scroll
            }
        }
        Gesture::Button | Gesture::Motion => Decision::Select,
    }
}

/// Whether `mode` reports `gesture` at all - `false` for every gesture when `mode` is
/// `None` (the pane's program never turned one on), and for [`Gesture::Motion`] alone,
/// `false` again under [`MouseTracking::Normal`] (that variant's own doc, `steg_sdk::
/// screen`: "mode 1000: a button press or release only" - no drag). Read by [`decide`]
/// only: `mouse_report_bytes` itself never consults `mode.tracking` at all (this module's
/// own `tracking_field_is_never_consulted` test, above) - deciding *whether* a gesture
/// reports is this function's job, never *how* one already decided to report is encoded.
fn reports(gesture: Gesture, mode: Option<MouseMode>) -> bool {
    let Some(mode) = mode else {
        return false;
    };
    match gesture {
        Gesture::Button | Gesture::Wheel => true,
        Gesture::Motion => matches!(mode.tracking, MouseTracking::Button | MouseTracking::Any),
    }
}

/// One button currently held by this window's own pointer (`PointerCapture`'s own doc) -
/// the button itself, the last cell a move or a press reported it at, and whether the
/// press was reported: `Some(mode)` carries the exact mode it was reported under (R5/R6's
/// Important finding, task 10's second pull request: a later *forced* release, with no
/// real release event to encode from, must still match the format the press itself went
/// out in, never whatever the live mode happens to be by the time it fires - which may by
/// then be `None`, or a different format, entirely); `None` if `mouse::decide` answered
/// "select" for the press, which this struct still tracks (a left one is a selection being
/// dragged, [`PointerCapture::selecting_cell`]), but never manufactures a report for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Held {
    button: Button,
    cell: (u16, u16),
    reported: Option<MouseMode>,
}

/// This window's own stuck-button state, kept beside [`decide`] (no `gpui::Window`, no
/// socket) so every path is testable without one - R5/R6's event half, the Important
/// finding on task 10's first pull request: "a drag that leaves the window while its
/// button is held never delivers the release report." Round 2's own fix captured the
/// wrong `gpui::HitboxId` (a second Important finding) and was dropped outright, not
/// repaired: `window.rs`'s own `on_mouse_move`/`on_mouse_up` are window-level listeners
/// now (`terminal_element::terminal`'s own doc), reached for every such event the window
/// receives regardless of any hitbox - gpui keeps delivering them to the window that
/// received the matching press even once the pointer has left it (confirmed macOS
/// behaviour), so nothing here needs to touch a capture at all any more. This struct only
/// ever decides *whether* a release is owed and in what format.
///
/// One button tracked at a time, xterm's own convention this app already follows
/// elsewhere (`mouse.rs`'s own module doc on the published convention, never adapted from
/// a GPL source): [`press`](Self::press) while another button is already held replaces it
/// outright, with no release of its own for the one it replaces - a deliberate choice,
/// not a derivation from any named acceptance criterion, named as such on this task's own
/// pull request. A second button genuinely held at once (chording) is left for whoever
/// needs it next; nothing here claims to report it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct PointerCapture {
    held: Option<Held>,
}

impl PointerCapture {
    /// A button went down at `cell` (0-based, already decided by [`decide`]) -
    /// `reported` is the mode it was reported under (`Decision::Report`), or `None` for
    /// `Decision::Select`. Replaces whatever was already held outright (struct doc).
    pub(crate) fn press(&mut self, button: Button, cell: (u16, u16), reported: Option<MouseMode>) {
        self.held = Some(Held {
            button,
            cell,
            reported,
        });
    }

    /// The pointer moved to `cell` while a button is held - updates the last known cell
    /// [`force_release`](Self::force_release) reports from if nothing else ever does. Returns
    /// whether the cell changed: every pane registers a window-level move listener, so one
    /// real move arrives once per pane, and only the first may act. `false` if nothing is held.
    pub(crate) fn moved(&mut self, cell: (u16, u16)) -> bool {
        self.held
            .as_mut()
            .is_some_and(|held| std::mem::replace(&mut held.cell, cell) != cell)
    }

    /// A button came up at `cell` - `Some((button, cell, reported))` if `button` matches
    /// what was held (clearing it), carrying the same `reported` [`press`](Self::press)
    /// was given; `None` either if nothing is held, or the released button does not match
    /// the held one (xterm's own single-tracked-button convention, struct doc: an
    /// unrelated button's own release while a different one is held is not this struct's
    /// to clear - this and "release with nothing held" answer the same way, on purpose).
    ///
    /// One mismatch is a real release: gpui turns a left button let go with Ctrl held into a
    /// right one, so a right release ends a held left press. A right button really pressed in
    /// this pane would have replaced the left one already.
    pub(crate) fn release(
        &mut self,
        button: Button,
        cell: (u16, u16),
    ) -> Option<(Button, (u16, u16), Option<MouseMode>)> {
        let held = self.held?;
        let left_with_ctrl = held.button == Button::Left && button == Button::Right;
        if held.button != button && !left_with_ctrl {
            return None;
        }
        self.held = None;
        Some((held.button, cell, held.reported))
    }

    /// The window lost active status while possibly reported - `Some((button, cell,
    /// mode))`, the mode the press was reported under, if a *reported* press is still
    /// held (`window.rs`'s own `Render::render` sends this task's own release report at
    /// the last known cell, so the program is never left believing the button is still
    /// down); `None` either if nothing is held, or what is held was never reported in the
    /// first place (`Held`'s own doc: a press `decide` answered "select" for never had
    /// anything to report, so losing it later must never manufacture a release the
    /// program never asked for). Clears the held state either way, so calling this again
    /// with nothing new pressed in between answers `None` - `window.rs`'s own
    /// at-most-once property, since `render` calls this on every render while the window
    /// stays inactive. The *only* trigger this answers a release for: the pane's own
    /// mouse mode turning off or the pane ending use [`clear_reported`](Self::clear_reported)
    /// and [`clear`](Self::clear) instead, which never send anything (orchestrator's own decision, task 10's review round
    /// 3: xterm does not synthesise a release on a mode change, and there is nothing to
    /// send to once the pane has ended).
    pub(crate) fn force_release(&mut self) -> Option<(Button, (u16, u16), MouseMode)> {
        let held = self.held.take()?;
        held.reported.map(|mode| (held.button, held.cell, mode))
    }

    /// Clears whatever is held, sending nothing regardless of whether it was reported -
    /// used when the pane ends while a button is held (orchestrator's own decision, task
    /// 10's review round 3): unlike [`force_release`](Self::force_release), which still
    /// answers a release for the window merely losing active status (the program is still
    /// there, still potentially mid-drag), there is nothing left to send to once the pane
    /// has ended.
    pub(crate) fn clear(&mut self) {
        self.held = None;
    }

    /// The pane's own mouse mode turned off: forgets a reported press, sending nothing -
    /// xterm's own convention does not synthesise a release on a mode change. A press the app
    /// kept for itself stays held, because the mode is off for the whole of an ordinary
    /// selection and output must not end the drag.
    pub(crate) fn clear_reported(&mut self) {
        if self.is_reported() {
            self.held = None;
        }
    }

    /// Whether a button is held whose press was reported to the pane's program.
    pub(crate) fn is_reported(&self) -> bool {
        self.held.is_some_and(|held| held.reported.is_some())
    }

    /// The pointer's last cell while it is dragging out a selection: the left button, held
    /// since a press the app kept for itself.
    pub(crate) fn selecting_cell(&self) -> Option<(u16, u16)> {
        self.held
            .filter(|held| held.button == Button::Left && held.reported.is_none())
            .map(|held| held.cell)
    }

    /// Whether a button is currently held at all - how `window.rs` finds the pane a drag or
    /// a release belongs to.
    pub(crate) fn is_held(&self) -> bool {
        self.held.is_some()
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

/// Which pane's own rectangle `point` falls inside, if any (`a-window-to-work-in` task 06,
/// R7's own hit-test) - a pure function over `rects` (`crate::layout::pane_rectangles`'s
/// own output, the caller's job to compute fresh against the current layout, never a
/// stale or cached rectangle - this function itself has no opinion on where `rects` came
/// from). `None` for a point in the gap between two panes or the window's own padding
/// (`PANE_GAP.resting`, already consumed once per split boundary and once at the window's
/// own edge by `pane_rectangles` itself, confirmed directly: "the two children's facing
/// edges sit exactly one gap apart" - so a point exactly in that gap is outside every
/// rectangle `pane_rectangles` returns, with nothing further this function needs to
/// exclude on its own) - R7's own "a click outside every pane's rectangle changes
/// nothing." The first match wins, but `rects` is never expected to have two entries
/// whose own rectangles overlap (`pane_rectangles`'s own tree-walk never produces that).
#[must_use]
pub(crate) fn pane_at_point(
    point: Point<Pixels>,
    rects: &[(PaneId, Bounds<Pixels>)],
) -> Option<PaneId> {
    rects
        .iter()
        .find(|(_, rect)| rect.contains(&point))
        .map(|(pane_id, _)| *pane_id)
}

/// What a mouse-down's own hit (R7's own `pane_at_point`) should do, decided once and
/// never both for the same press (`a-window-to-work-in` task 06, task.md's own words: "The
/// hit-test's own `Focus` outcome and an ordinary `MouseEvent` outcome must be two
/// distinct results of one call, never both for one mouse-down"). A hit on the pane
/// already believed current (`window.rs`'s own `current_pane_for_display`) is ordinary -
/// the server already agrees, nothing to ask it; any other hit is a focus change, and is
/// the one case this crate swallows (R7's own spec text, "delivered to neither a
/// mouse-reporting program nor a selection").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MouseDownOutcome {
    /// `hit` is not the pane already believed current - send `pane.focus`, swallow the
    /// gesture, never a mouse report or a selection for it.
    Focus(PaneId),
    /// `hit` is already the pane believed current - handled exactly as before this task,
    /// mouse-report or scroll-start, R5/R6's own already-built machinery.
    Ordinary(PaneId),
}

/// Decides [`MouseDownOutcome`] for `hit` against `current` (`current_pane_for_display`'s
/// own answer at the moment of the click - the belief, never `Attachment::current_pane`
/// directly, so a second click on a pane whose own `pane.focus` is still outstanding is
/// itself ordinary, not a second redundant request). Pure, so the "never both" property
/// (task.md's own words) and its own negative control need no window or socket.
#[must_use]
pub(crate) fn mouse_down_outcome(hit: PaneId, current: PaneId) -> MouseDownOutcome {
    if hit == current {
        MouseDownOutcome::Ordinary(hit)
    } else {
        MouseDownOutcome::Focus(hit)
    }
}

#[cfg(test)]
mod tests {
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

    // --- decide (task 10, R5/R6): the full table named on task.md - gesture (button/
    // motion/wheel) x mode (none, or tracking x format) x alternate screen x Shift -------

    fn mode_with(tracking: MouseTracking, format: MouseFormat) -> MouseMode {
        MouseMode { tracking, format }
    }

    struct DecisionRow {
        name: &'static str,
        gesture: Gesture,
        mode: Option<MouseMode>,
        alternate_screen: bool,
        shift: bool,
        expected: Decision,
    }

    fn decision_table() -> Vec<DecisionRow> {
        vec![
            // --- report: mouse mode on, no Shift (R5) - format and alternate_screen
            // both irrelevant once a gesture reports at all ---
            DecisionRow {
                name: "a button press reports when mode is on (sgr, primary screen)",
                gesture: Gesture::Button,
                mode: Some(mode_with(MouseTracking::Normal, MouseFormat::Sgr)),
                alternate_screen: false,
                shift: false,
                expected: Decision::Report,
            },
            DecisionRow {
                name: "a button press reports when mode is on, legacy format, alternate screen too",
                gesture: Gesture::Button,
                mode: Some(mode_with(MouseTracking::Normal, MouseFormat::Normal)),
                alternate_screen: true,
                shift: false,
                expected: Decision::Report,
            },
            DecisionRow {
                name: "a wheel tick reports when mode is on, even under Normal tracking \
                       (xterm treats the wheel as ordinary buttons, no drag involved)",
                gesture: Gesture::Wheel,
                mode: Some(mode_with(MouseTracking::Normal, MouseFormat::Sgr)),
                alternate_screen: false,
                shift: false,
                expected: Decision::Report,
            },
            DecisionRow {
                name: "a wheel tick reports on the alternate screen too, once mode is on",
                gesture: Gesture::Wheel,
                mode: Some(mode_with(MouseTracking::Button, MouseFormat::Sgr)),
                alternate_screen: true,
                shift: false,
                expected: Decision::Report,
            },
            DecisionRow {
                name: "a drag reports under Button tracking",
                gesture: Gesture::Motion,
                mode: Some(mode_with(MouseTracking::Button, MouseFormat::Sgr)),
                alternate_screen: false,
                shift: false,
                expected: Decision::Report,
            },
            DecisionRow {
                name: "a drag reports under Any tracking too, legacy format",
                gesture: Gesture::Motion,
                mode: Some(mode_with(MouseTracking::Any, MouseFormat::Normal)),
                alternate_screen: false,
                shift: false,
                expected: Decision::Report,
            },
            DecisionRow {
                // mouse.rs's own module doc on `reports`: "mode 1000: a button press or
                // release only" - Normal tracking never reports a drag, so this falls to
                // the same local answer a drag with no mouse mode at all would get.
                name: "a drag under Normal tracking does not report - falls to select",
                gesture: Gesture::Motion,
                mode: Some(mode_with(MouseTracking::Normal, MouseFormat::Sgr)),
                alternate_screen: false,
                shift: false,
                expected: Decision::Select,
            },
            // --- no mouse mode at all (R6) ---
            DecisionRow {
                name: "a button press with no mouse mode selects",
                gesture: Gesture::Button,
                mode: None,
                alternate_screen: false,
                shift: false,
                expected: Decision::Select,
            },
            DecisionRow {
                name: "a drag with no mouse mode selects",
                gesture: Gesture::Motion,
                mode: None,
                alternate_screen: false,
                shift: false,
                expected: Decision::Select,
            },
            DecisionRow {
                name: "a wheel tick with no mouse mode scrolls, on the primary screen",
                gesture: Gesture::Wheel,
                mode: None,
                alternate_screen: false,
                shift: false,
                expected: Decision::Scroll,
            },
            DecisionRow {
                name: "a wheel tick with no mouse mode sends arrow keys, on the alternate \
                       screen (no scrollback of its own to scroll into)",
                gesture: Gesture::Wheel,
                mode: None,
                alternate_screen: true,
                shift: false,
                expected: Decision::ArrowKeys,
            },
            // --- Shift overrides an active mouse mode (task.md's own acceptance
            // criterion, R6: "holding Shift while dragging always selects locally, even
            // over a pane whose program has mouse reporting on") ---
            DecisionRow {
                name: "shift with mode on, button press: never reports, selects instead",
                gesture: Gesture::Button,
                mode: Some(mode_with(MouseTracking::Normal, MouseFormat::Sgr)),
                alternate_screen: false,
                shift: true,
                expected: Decision::Select,
            },
            DecisionRow {
                name: "shift overrides even Any tracking's own drag report",
                gesture: Gesture::Motion,
                mode: Some(mode_with(MouseTracking::Any, MouseFormat::Sgr)),
                alternate_screen: false,
                shift: true,
                expected: Decision::Select,
            },
            DecisionRow {
                name: "shift with mode on, wheel tick, primary screen: scrolls, never reports",
                gesture: Gesture::Wheel,
                mode: Some(mode_with(MouseTracking::Normal, MouseFormat::Sgr)),
                alternate_screen: false,
                shift: true,
                expected: Decision::Scroll,
            },
            DecisionRow {
                name: "shift with mode on, wheel tick, alternate screen: arrow keys, never reports",
                gesture: Gesture::Wheel,
                mode: Some(mode_with(MouseTracking::Normal, MouseFormat::Sgr)),
                alternate_screen: true,
                shift: true,
                expected: Decision::ArrowKeys,
            },
            DecisionRow {
                name: "shift with no mouse mode at all still selects a button press",
                gesture: Gesture::Button,
                mode: None,
                alternate_screen: false,
                shift: true,
                expected: Decision::Select,
            },
            DecisionRow {
                name: "shift with no mouse mode at all still sends arrow keys on the \
                       alternate screen",
                gesture: Gesture::Wheel,
                mode: None,
                alternate_screen: true,
                shift: true,
                expected: Decision::ArrowKeys,
            },
        ]
    }

    #[test]
    fn every_row_in_the_decision_table_answers_as_task_10_says() {
        for row in decision_table() {
            let actual = decide(row.gesture, row.mode, row.alternate_screen, row.shift);
            assert_eq!(
                actual, row.expected,
                "row {:?}: gesture={:?} mode={:?} alternate_screen={} shift={}",
                row.name, row.gesture, row.mode, row.alternate_screen, row.shift,
            );
        }
    }

    // --- PointerCapture (the Important finding's own fix): press-drag-release inside;
    // release outside (`metrics::cell_at_point_clamped`'s own tests cover the clamp
    // itself - what this struct is handed either way is just a cell); the window losing
    // active status while down, sent at most once; the mode turning off or the pane
    // ending while down, both via `clear`, sending nothing either way (review round 3's
    // own decision, replacing round 2's "force_release for every trigger" design);
    // second button pressed while one is down; release with nothing down - every row the
    // review named, across both rounds. -------------------------------------------------

    fn sgr_mode() -> MouseMode {
        MouseMode {
            tracking: MouseTracking::Button,
            format: MouseFormat::Sgr,
        }
    }

    /// Press, drag, release, all inside the grid - the ordinary case, named first because
    /// it is what every other row below is a variation on.
    #[test]
    fn press_then_drag_then_release_delivers_the_release_at_the_dragged_to_cell() {
        let mut capture = PointerCapture::default();
        capture.press(Button::Left, (10, 5), Some(sgr_mode()));
        assert!(capture.is_held());
        capture.moved((14, 5));
        let released = capture.release(Button::Left, (15, 5));
        assert_eq!(
            released,
            Some((Button::Left, (15, 5), Some(sgr_mode()))),
            "the release reports at the cell it actually came up at, not where it was pressed"
        );
        assert!(!capture.is_held(), "released clears the held state");
    }

    /// The same drag, but the release lands at a cell `window.rs`'s own clamp already
    /// pushed back onto the grid from somewhere outside it (`metrics::cell_at_point_
    /// clamped`'s own job) - this struct itself does not know or care that the cell was
    /// clamped; it reports whatever cell it is handed, which is the point of pulling the
    /// clamp out as its own, separately tested function.
    #[test]
    fn release_outside_the_grid_still_reports_at_whatever_cell_its_caller_already_clamped_to() {
        let mut capture = PointerCapture::default();
        capture.press(Button::Left, (10, 5), Some(sgr_mode()));
        capture.moved((79, 5)); // the clamped far edge, not the real, off-grid position
        let released = capture.release(Button::Left, (79, 5));
        assert_eq!(released, Some((Button::Left, (79, 5), Some(sgr_mode()))));
    }

    /// The window loses active status while a *reported* button is still held - R5/R6's
    /// own Important finding: `force_release` answers with the button, its last known
    /// cell, and the exact mode the press itself was reported under, so `window.rs`'s own
    /// `Render::render` can send the program the release it is owed.
    #[test]
    fn force_release_sends_the_release_for_a_reported_button_still_held_when_the_window_loses_active_status()
     {
        let mut capture = PointerCapture::default();
        capture.press(Button::Left, (10, 5), Some(sgr_mode()));
        capture.moved((20, 8));
        let forced = capture.force_release();
        assert_eq!(forced, Some((Button::Left, (20, 8), sgr_mode())));
        assert!(!capture.is_held());
    }

    /// `window.rs`'s own `Render::render` calls `force_release` on every render while the
    /// window stays inactive (review round 3's own "sent at most once" requirement) -
    /// proved directly here, at the pure level: a second call with nothing re-pressed in
    /// between finds nothing held.
    #[test]
    fn force_release_sends_the_release_at_most_once() {
        let mut capture = PointerCapture::default();
        capture.press(Button::Left, (10, 5), Some(sgr_mode()));
        assert_eq!(
            capture.force_release(),
            Some((Button::Left, (10, 5), sgr_mode()))
        );
        assert_eq!(
            capture.force_release(),
            None,
            "nothing is held any more - the first call already cleared it"
        );
    }

    /// The pane's own mouse mode turns off while a button is still held - orchestrator's
    /// own decision, review round 3: xterm does not synthesise a release on a mode
    /// change, so `window.rs` calls `clear`, not `force_release`, here - nothing is sent,
    /// even though the press itself was reported.
    #[test]
    fn clear_sends_nothing_for_a_reported_press_when_the_mode_turns_off() {
        let mut capture = PointerCapture::default();
        capture.press(Button::Right, (3, 3), Some(sgr_mode()));
        capture.clear();
        assert!(!capture.is_held());
        assert_eq!(
            capture.force_release(),
            None,
            "cleared - nothing left to force-release either"
        );
    }

    #[test]
    fn a_mode_turning_off_forgets_a_reported_press_and_keeps_one_the_app_kept() {
        let mut capture = PointerCapture::default();
        capture.press(Button::Left, (3, 3), Some(sgr_mode()));
        capture.clear_reported();
        assert!(!capture.is_held());

        capture.press(Button::Left, (3, 3), None);
        capture.clear_reported();
        assert_eq!(capture.selecting_cell(), Some((3, 3)));
    }

    #[test]
    fn only_a_left_press_the_app_kept_is_selecting() {
        let mut capture = PointerCapture::default();
        assert_eq!(capture.selecting_cell(), None);
        capture.press(Button::Left, (3, 3), Some(sgr_mode()));
        assert_eq!(capture.selecting_cell(), None);
        capture.press(Button::Right, (3, 3), None);
        assert_eq!(capture.selecting_cell(), None);
        capture.press(Button::Left, (3, 3), None);
        assert_eq!(capture.selecting_cell(), Some((3, 3)));
    }

    #[test]
    fn a_move_counts_only_when_it_reaches_another_cell_with_a_button_held() {
        let mut capture = PointerCapture::default();
        assert!(!capture.moved((1, 1)), "nothing is held");
        capture.press(Button::Left, (3, 3), None);
        assert!(!capture.moved((3, 3)));
        assert!(capture.moved((4, 3)));
        assert!(!capture.moved((4, 3)));
        assert_eq!(capture.selecting_cell(), Some((4, 3)));
    }

    /// The same `clear` call `window.rs` makes when the pane ends - there is nothing left
    /// to send to either way, reported or not.
    #[test]
    fn clear_sends_nothing_for_an_unreported_press_when_the_pane_ends() {
        let mut capture = PointerCapture::default();
        capture.press(Button::Left, (10, 5), None);
        capture.clear();
        assert!(!capture.is_held());
    }

    /// A press `decide` answered "select" for (`reported: None`) is never force-released
    /// as a report - `Held`'s own doc: nothing was ever sent for it, so losing it later
    /// must never manufacture a release the program never asked for. Still clears the
    /// held state, though - `is_held` is `false` afterwards either way.
    #[test]
    fn an_unreported_press_force_released_sends_nothing() {
        let mut capture = PointerCapture::default();
        capture.press(Button::Left, (10, 5), None);
        assert_eq!(capture.force_release(), None);
        assert!(!capture.is_held(), "still clears the held state");
    }

    /// A second button pressed while one is already held replaces it outright - this
    /// struct's own documented, deliberate choice (struct doc), not a derivation: no
    /// release is manufactured for the first button, and the second is now the one
    /// `release`/`force_release` answer about.
    #[test]
    fn a_second_press_while_one_is_held_replaces_it_without_releasing_the_first() {
        let mut capture = PointerCapture::default();
        capture.press(Button::Left, (10, 5), Some(sgr_mode()));
        capture.press(Button::Right, (12, 6), Some(sgr_mode()));
        // The first button's own release is never answered - it is no longer what is held.
        assert_eq!(capture.release(Button::Left, (12, 6)), None);
        assert!(
            capture.is_held(),
            "the second press's own hold survived the first button's own ignored release"
        );
        assert_eq!(
            capture.release(Button::Right, (12, 6)),
            Some((Button::Right, (12, 6), Some(sgr_mode())))
        );
    }

    /// A release with nothing held at all answers the same way a mismatched button does
    /// (`release`'s own doc) - `None`, not a panic and not a guess.
    #[test]
    fn release_with_nothing_held_reports_nothing() {
        let mut capture = PointerCapture::default();
        assert_eq!(capture.release(Button::Left, (10, 5)), None);
    }

    /// `force_release` with nothing held is also a quiet `None`, the same shape every
    /// other "nothing to do" case above answers.
    #[test]
    fn force_release_with_nothing_held_sends_nothing() {
        let mut capture = PointerCapture::default();
        assert_eq!(capture.force_release(), None);
    }

    fn pane(raw: u64) -> PaneId {
        PaneId::from_raw(raw)
    }

    fn rect(left: f32, top: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(
            gpui::point(gpui::px(left), gpui::px(top)),
            gpui::size(gpui::px(width), gpui::px(height)),
        )
    }

    fn point(x: f32, y: f32) -> Point<Pixels> {
        gpui::point(gpui::px(x), gpui::px(y))
    }

    /// `a-window-to-work-in` task 06's own "Done when": a small set of rectangles,
    /// including the gap between them and the window's own padding, both answering
    /// `None`.
    #[test]
    fn pane_at_point_finds_the_rectangle_a_point_falls_inside_or_none_for_the_gap_and_padding() {
        let rects = vec![
            (pane(1), rect(10.0, 10.0, 100.0, 100.0)),
            (pane(2), rect(120.0, 10.0, 100.0, 100.0)),
        ];

        assert_eq!(pane_at_point(point(50.0, 50.0), &rects), Some(pane(1)));
        assert_eq!(pane_at_point(point(150.0, 50.0), &rects), Some(pane(2)));
        // The gap between the two rectangles (110.0 to 120.0 on this axis).
        assert_eq!(pane_at_point(point(115.0, 50.0), &rects), None);
        // The window's own padding, outside every rectangle (left of pane 1's own edge).
        assert_eq!(pane_at_point(point(2.0, 50.0), &rects), None);
    }

    #[test]
    fn pane_at_point_with_no_rects_at_all_is_none() {
        assert_eq!(pane_at_point(point(0.0, 0.0), &[]), None);
    }

    /// A hit on the pane already believed current is ordinary; any other hit is a focus
    /// change - task.md's own "two distinct results of one call."
    #[test]
    fn mouse_down_outcome_is_ordinary_for_the_current_pane_and_focus_for_any_other() {
        assert_eq!(
            mouse_down_outcome(pane(1), pane(1)),
            MouseDownOutcome::Ordinary(pane(1))
        );
        assert_eq!(
            mouse_down_outcome(pane(2), pane(1)),
            MouseDownOutcome::Focus(pane(2))
        );
    }
}
