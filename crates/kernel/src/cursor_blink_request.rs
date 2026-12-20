//! Watching the same bytes `Terminal::write` feeds the engine for the one
//! fact R5 (`the-cursor-animates-by-default`) needs: whether the
//! program's most recent request was for a blinking cursor, a steady
//! one, or no request at all - a distinction nothing the engine's own
//! public surface exposes today (`cursor.is_default`, kept internally by
//! `third_party/ghostty/src/terminal/Terminal.zig`, is never surfaced).
//!
//! [`CursorBlinkRequest`] is a second, hand-written parser against the
//! vendored engine's own grammar, not derived from it mechanically - a
//! real, residual risk named in full in
//! `intent/the-cursor-animates-by-default/spec.md`'s Design section,
//! "The program's own choice, decided", not closed by this module. It
//! recognises exactly four sequences (DECSCUSR, mode 12, RIS, DECSTR),
//! skips the five VT100.net string types without scanning their
//! payload, and otherwise leaves the fact exactly as it was rather than
//! guessing - the conservative fallback that same section states in
//! full.
//!
//! No caller exists yet: `Terminal::write_piece` and its one other
//! caller of `self.engine.vt_write` gain the call to [`CursorBlinkRequest::observe`]
//! in `the-cursor-animates-by-default/02-the-watcher-wired-into-the-write-path`,
//! alongside - never instead of - the engine's own write.
//!
//! `cargo clippy --all-targets` compiles this module twice - once
//! plain, once with `cfg(test)` on for the unit-test binary - and this
//! module's own tests call every `pub(crate)` item below, so nothing is
//! dead in the second compilation: the `#[expect(dead_code)]` this
//! module needs for the first compilation (below) is scoped to
//! `not(test)` so it is never asked to fire where nothing is dead,
//! which `unfulfilled_lint_expectations` (itself `-D warnings`) would
//! refuse the same way a stray `#[allow]` never firing would not.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "wired into Terminal::write_piece by the-cursor-animates-by-default/02-the-watcher-wired-into-the-write-path"
    )
)]

use steg_sdk::BlinkRequest;

/// A bound on how many bytes [`CursorBlinkRequest::transition_csi`]
/// accumulates between `CSI` and a final byte before giving up on the
/// sequence - comfortably larger than any of the four recognised
/// sequences' own longest realistic form (mode 12 combined with one
/// unrelated mode, a handful of bytes), and far short of the real
/// engine's own `Parser.MAX_PARAMS` (24) times the width an `i64`
/// needs to overflow, so this never rejects anything the engine itself
/// would still dispatch.
const MAX_CSI_BUFFER_LEN: usize = 64;

/// A VT100.net string type the engine skips over without inspecting
/// (spec.md's Design, "What it deliberately does not watch"): OSC, DCS,
/// SOS, PM and APC. Every byte inside one is payload - skipped, not
/// scanned for `CSI`/`ESC` content - until the terminator, an abort, or
/// a literal `ESC` exits it and starts a fresh escape sequence from
/// scratch, the same way the real engine does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StringKind {
    /// `ESC ]` - the one string type that also ends on a bare `BEL`
    /// (`0x07`), not only the two-byte `ST` every string accepts.
    Osc,
    /// `ESC P`.
    Dcs,
    /// `ESC X`.
    Sos,
    /// `ESC ^`.
    Pm,
    /// `ESC _`.
    Apc,
}

/// Whatever partial-sequence state a scan leaves mid-piece, carried
/// across calls to [`CursorBlinkRequest::observe`] so a sequence split
/// at any byte boundary still resolves once the rest arrives (illegal
/// states are not representable: this is a closed enum, not a loose set
/// of booleans, `.claude/rules/rust.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
enum ScanState {
    /// Not inside anything this watcher tracks.
    Ground,
    /// A lone `ESC` (`0x1B`) was the last byte seen; the next byte
    /// decides whether this starts a CSI sequence, one of the five
    /// string types, RIS, or nothing recognised at all.
    Escape,
    /// Inside a CSI sequence (`ESC [` already consumed), accumulating
    /// its private marker, parameters and intermediates - every byte in
    /// the `0x20..=0x3F` range seen so far - up to the final byte
    /// (`0x40..=0x7E`) that ends it.
    Csi(Vec<u8>),
    /// Inside one of the five string types.
    String(StringKind),
}

/// What a complete CSI sequence - its private marker, parameters and
/// intermediates, plus its final byte - resolved to: confidently one of
/// the three CSI-based forms this watcher recognises, or not
/// confidently any of them, in which case the fact is left exactly as
/// it was (the conservative fallback, spec.md's Design section).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CsiOutcome {
    /// DECSCUSR, no params or an explicit `0` - the engine's own
    /// default.
    DecscusrDefault,
    /// DECSCUSR `1`/`3`/`5` (blinking block/underline/bar).
    DecscusrBlinking,
    /// DECSCUSR `2`/`4`/`6` (steady block/underline/bar).
    DecscusrSteady,
    /// Mode 12 set (`CSI ? Pm h`, `12` found anywhere in `Pm`).
    Mode12Set,
    /// Mode 12 reset (`CSI ? Pm l`, `12` found anywhere in `Pm`) - the
    /// deliberate departure from the engine's own bookkeeping: resolves
    /// to [`BlinkRequest::NoRequest`], not `Steady` (spec.md's Design,
    /// mode 12's own entry - `cnorm`'s `?12l`).
    Mode12Reset,
    /// DECSTR (`CSI ! p`).
    Decstr,
    /// Not confidently any of the four sequences, in this exact form -
    /// left exactly as it was.
    Unrecognised,
}

impl CsiOutcome {
    /// The fact this outcome resolves to, or `None` for
    /// [`CsiOutcome::Unrecognised`] - the conservative fallback, which
    /// leaves the watcher's own fact exactly as it was rather than
    /// returning one.
    fn into_fact(self) -> Option<BlinkRequest> {
        match self {
            Self::DecscusrDefault | Self::Mode12Reset | Self::Decstr => {
                Some(BlinkRequest::NoRequest)
            }
            Self::DecscusrBlinking | Self::Mode12Set => Some(BlinkRequest::Blinking),
            Self::DecscusrSteady => Some(BlinkRequest::Steady),
            Self::Unrecognised => None,
        }
    }
}

/// A parameter byte: a digit, or either separator the engine's own
/// `csi_param` state accepts (`parse_table.zig`'s own module doc: both
/// `;` and `:`, general to the state, not SGR-specific) - the watcher
/// splits on either, uniformly, for both DECSCUSR and mode 12
/// (spec.md's Design, "Parameter splitting, decided once").
fn is_param_byte(byte: u8) -> bool {
    byte.is_ascii_digit() || byte == b';' || byte == b':'
}

/// An intermediate byte, in the VT100.net grammar's own sense.
fn is_intermediate_byte(byte: u8) -> bool {
    (0x20..=0x2F).contains(&byte)
}

/// A CSI private-marker byte (`<`, `=`, `>`, `?`) - only ever the very
/// first byte after `CSI`.
fn is_marker_byte(byte: u8) -> bool {
    (0x3C..=0x3F).contains(&byte)
}

/// A CSI final byte - the one that ends the sequence and dispatches it.
fn is_final_byte(byte: u8) -> bool {
    (0x40..=0x7E).contains(&byte)
}

/// Whether `Pm` (parameters separated by `;` or `:`) names mode `12`
/// anywhere in the list - scanning every parameter, wherever it falls,
/// the same way the engine applies each one independently
/// (`stream.zig`'s own `for (input.params) |mode_int|`).
fn names_mode_12(params: &[u8]) -> bool {
    params.split(|&b| b == b';' || b == b':').any(|token| {
        !token.is_empty()
            && std::str::from_utf8(token)
                .ok()
                .and_then(|text| text.parse::<u32>().ok())
                == Some(12)
    })
}

/// DECSCUSR's own `Ps`: absent or `0` is the engine's own default; `1`,
/// `3` or `5` is blinking; `2`, `4` or `6` is steady; anything else -
/// more than one parameter, or a single parameter outside this range -
/// is invalid, and the engine does nothing at all (`stream.zig:2417-
/// 2425`: `handler.vt` is never even called).
fn decscusr_outcome(params: &[u8]) -> CsiOutcome {
    if params.is_empty() {
        return CsiOutcome::DecscusrDefault;
    }
    let Ok(text) = std::str::from_utf8(params) else {
        return CsiOutcome::Unrecognised;
    };
    match text.parse::<u32>() {
        Ok(0) => CsiOutcome::DecscusrDefault,
        Ok(1 | 3 | 5) => CsiOutcome::DecscusrBlinking,
        Ok(2 | 4 | 6) => CsiOutcome::DecscusrSteady,
        _ => CsiOutcome::Unrecognised,
    }
}

/// Resolves a complete CSI sequence - everything collected since `CSI`
/// up to, but not including, `final_byte` - to one of the four
/// recognised forms, or [`CsiOutcome::Unrecognised`].
fn classify_csi(buffer: &[u8], final_byte: u8) -> CsiOutcome {
    let (marker, rest) = match buffer.first() {
        Some(&byte) if is_marker_byte(byte) => (Some(byte), &buffer[1..]),
        _ => (None, buffer),
    };

    let param_end = rest
        .iter()
        .position(|&byte| !is_param_byte(byte))
        .unwrap_or(rest.len());
    let (params, intermediates) = rest.split_at(param_end);

    if !intermediates.iter().copied().all(is_intermediate_byte) {
        // An out-of-grammar byte between the parameters and the final
        // byte - not confidently any of the four sequences in this
        // exact form (the residual named in spec.md's Design section:
        // the real engine's own `csi_ignore` would discard this too,
        // for reasons this simplified check does not reproduce exactly).
        return CsiOutcome::Unrecognised;
    }

    match (marker, intermediates, final_byte) {
        (None, [b' '], b'q') => decscusr_outcome(params),
        (Some(b'?'), [], b'h') if names_mode_12(params) => CsiOutcome::Mode12Set,
        (Some(b'?'), [], b'l') if names_mode_12(params) => CsiOutcome::Mode12Reset,
        (None, [b'!'], b'p') if params.is_empty() => CsiOutcome::Decstr,
        _ => CsiOutcome::Unrecognised,
    }
}

/// The watcher's own running state: the current fact, and whatever
/// partial-sequence state a scan left mid-piece.
#[derive(Debug, Clone)]
pub(crate) struct CursorBlinkRequest {
    fact: BlinkRequest,
    state: ScanState,
}

impl CursorBlinkRequest {
    /// A fresh watcher: no request seen, matching the baseline
    /// `changes_since_reports_a_cursor_only_delta_when_only_the_shape_changed`
    /// already establishes for the engine's own `blinking`.
    pub(crate) fn new() -> Self {
        Self {
            fact: BlinkRequest::NoRequest,
            state: ScanState::Ground,
        }
    }

    /// The watcher's current fact.
    pub(crate) fn current(&self) -> BlinkRequest {
        self.fact
    }

    /// Scans `bytes` - the exact same piece `Terminal::write_piece` (or
    /// its one other caller) feeds the engine - updating the fact on
    /// every recognised sequence, and carrying any partial sequence
    /// left at the end of `bytes` to the next call. No I/O, no
    /// allocation beyond the small, bounded buffer a partial CSI
    /// sequence needs; logic only, over bytes and this watcher's own
    /// state (`.claude/rules/kernel.md`).
    pub(crate) fn observe(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.observe_byte(byte);
        }
    }

    fn observe_byte(&mut self, byte: u8) {
        let state = std::mem::replace(&mut self.state, ScanState::Ground);
        self.state = match state {
            ScanState::Ground => Self::transition_ground(byte),
            ScanState::Escape => self.transition_escape(byte),
            ScanState::Csi(buffer) => self.transition_csi(buffer, byte),
            ScanState::String(kind) => Self::transition_string(kind, byte),
        };
    }

    fn transition_ground(byte: u8) -> ScanState {
        if byte == 0x1B {
            ScanState::Escape
        } else {
            ScanState::Ground
        }
    }

    fn transition_escape(&mut self, byte: u8) -> ScanState {
        match byte {
            b'[' => ScanState::Csi(Vec::new()),
            b'c' => {
                // RIS - full equivalent to DECSCUSR 0/absent
                // (`Terminal.fullReset`'s own `setCursorStyle(.default)`
                // call).
                self.fact = BlinkRequest::NoRequest;
                ScanState::Ground
            }
            b']' => ScanState::String(StringKind::Osc),
            b'P' => ScanState::String(StringKind::Dcs),
            b'X' => ScanState::String(StringKind::Sos),
            b'^' => ScanState::String(StringKind::Pm),
            b'_' => ScanState::String(StringKind::Apc),
            // A second `ESC` right after the first restarts the wait,
            // the same "anywhere to escape" rule the string states
            // below use to exit early.
            0x1B => ScanState::Escape,
            // Not one of the forms this watcher recognises (DECSC/
            // DECRC, `ESC =`/`ESC >`, and so on) - the fact is left
            // exactly as it was.
            _ => ScanState::Ground,
        }
    }

    fn transition_csi(&mut self, mut buffer: Vec<u8>, byte: u8) -> ScanState {
        match byte {
            0x1B => ScanState::Escape,
            0x18 | 0x1A => ScanState::Ground, // CAN/SUB: abort, discard
            _ if is_final_byte(byte) => {
                if let Some(fact) = classify_csi(&buffer, byte).into_fact() {
                    self.fact = fact;
                }
                ScanState::Ground
            }
            _ if buffer.len() >= MAX_CSI_BUFFER_LEN => {
                // None of the four sequences this watcher recognises
                // ever needs more than a handful of bytes between `CSI`
                // and its final byte - the longest, mode 12 combined
                // with one unrelated mode, is a few bytes. A real,
                // unbounded run of parameter bytes with no final byte
                // in sight is never one of the four, so this gives up
                // confidently here rather than growing the buffer
                // without bound on what is a hot write path (task 02):
                // the conservative fallback, applied early instead of
                // at the final byte that may never come.
                ScanState::Ground
            }
            _ if is_marker_byte(byte) || is_param_byte(byte) || is_intermediate_byte(byte) => {
                buffer.push(byte);
                ScanState::Csi(buffer)
            }
            // Any other byte (an ordinary C0 control, or a stray byte
            // outside the CSI grammar) does not belong to the sequence
            // this watcher is accumulating; it is neither part of it
            // nor ends it, so the accumulation continues unchanged -
            // the same "execute without leaving the state" the real
            // engine gives a C0 control received mid-parameter-list.
            _ => ScanState::Csi(buffer),
        }
    }

    fn transition_string(kind: StringKind, byte: u8) -> ScanState {
        match byte {
            0x1B => ScanState::Escape,
            0x18 | 0x1A => ScanState::Ground, // CAN/SUB: abort
            0x07 if kind == StringKind::Osc => ScanState::Ground, // bare BEL
            _ => ScanState::String(kind),     // payload - not scanned
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CursorBlinkRequest;
    use steg_sdk::BlinkRequest;

    /// The same baseline the existing kernel test
    /// `changes_since_reports_a_cursor_only_delta_when_only_the_shape_changed`
    /// already establishes for the engine's own `blinking`: nothing sent,
    /// nothing requested.
    #[test]
    fn no_bytes_sent_is_no_request() {
        let watcher = CursorBlinkRequest::new();
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    #[test]
    fn decscusr_with_no_params_at_all_is_no_request() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[ q");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    #[test]
    fn decscusr_explicit_0_is_no_request() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[0 q");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    #[test]
    fn decscusr_1_is_blinking() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[1 q");
        assert_eq!(watcher.current(), BlinkRequest::Blinking);
    }

    #[test]
    fn decscusr_2_is_steady() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2 q");
        assert_eq!(watcher.current(), BlinkRequest::Steady);
    }

    #[test]
    fn decscusr_3_is_blinking() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[3 q");
        assert_eq!(watcher.current(), BlinkRequest::Blinking);
    }

    #[test]
    fn decscusr_4_is_steady() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[4 q");
        assert_eq!(watcher.current(), BlinkRequest::Steady);
    }

    #[test]
    fn decscusr_5_is_blinking() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[5 q");
        assert_eq!(watcher.current(), BlinkRequest::Blinking);
    }

    #[test]
    fn decscusr_6_is_steady() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[6 q");
        assert_eq!(watcher.current(), BlinkRequest::Steady);
    }

    /// A single parameter outside DECSCUSR's own `0..=6` range, or more
    /// than one parameter, is invalid - the engine does nothing at all
    /// (`stream.zig:2417-2425`), so the watcher's own fallback leaves
    /// the fact exactly as it was, never guessing.
    #[test]
    fn decscusr_an_invalid_single_param_leaves_the_fact_unchanged() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2 q"); // establish Steady first
        watcher.observe(b"\x1b[7 q"); // 7 is out of range - invalid
        assert_eq!(watcher.current(), BlinkRequest::Steady);
    }

    #[test]
    fn decscusr_more_than_one_param_leaves_the_fact_unchanged() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[1 q"); // establish Blinking first
        watcher.observe(b"\x1b[2;3 q"); // more than one param - invalid
        assert_eq!(watcher.current(), BlinkRequest::Blinking);
    }

    #[test]
    fn mode_12_set_alone_is_blinking() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[?12h");
        assert_eq!(watcher.current(), BlinkRequest::Blinking);
    }

    /// `?12l`'s own, deliberate departure (spec.md's Design, mode 12's
    /// own entry) is `cnorm`'s own test, below - this is mode 12's
    /// `l` alone, on its own, with no preceding `cnorm`-specific
    /// framing.
    #[test]
    fn mode_12_reset_alone_is_no_request() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[?12l");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    #[test]
    fn mode_12_combined_with_an_unrelated_mode_set_25_then_12_is_blinking() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[?25;12h");
        assert_eq!(watcher.current(), BlinkRequest::Blinking);
    }

    #[test]
    fn mode_12_combined_with_an_unrelated_mode_set_12_then_25_is_blinking() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[?12;25h");
        assert_eq!(watcher.current(), BlinkRequest::Blinking);
    }

    #[test]
    fn mode_12_combined_with_an_unrelated_mode_reset_25_then_12_is_no_request() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[?12h"); // establish Blinking first
        watcher.observe(b"\x1b[?25;12l");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    #[test]
    fn mode_12_combined_with_an_unrelated_mode_reset_12_then_25_is_no_request() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[?12h"); // establish Blinking first
        watcher.observe(b"\x1b[?12;25l");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    /// An unrelated mode, with no `12` anywhere in its own parameter
    /// list, must never be mistaken for one that names it.
    #[test]
    fn an_unrelated_mode_alone_does_not_change_the_fact() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[?25h");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    /// RIS - full equivalent to DECSCUSR 0/absent.
    #[test]
    fn ris_is_no_request() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2 q"); // establish Steady first
        watcher.observe(b"\x1bc");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    /// DECSTR - the same effect as RIS for this one fact.
    #[test]
    fn decstr_is_no_request() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2 q"); // establish Steady first
        watcher.observe(b"\x1b[!p");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    #[test]
    fn reset_to_default_after_an_explicit_steady_choice_via_decscusr_0() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2 q");
        assert_eq!(watcher.current(), BlinkRequest::Steady);
        watcher.observe(b"\x1b[0 q");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    #[test]
    fn reset_to_default_after_an_explicit_steady_choice_via_ris() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[4 q");
        assert_eq!(watcher.current(), BlinkRequest::Steady);
        watcher.observe(b"\x1bc");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    #[test]
    fn reset_to_default_after_an_explicit_steady_choice_via_decstr() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[6 q");
        assert_eq!(watcher.current(), BlinkRequest::Steady);
        watcher.observe(b"\x1b[!p");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    /// `cnorm`'s own bytes (`infocmp -1 xterm-256color`, read directly:
    /// `cnorm=\E[?12l\E[?25h`) - a curses-style program's ordinary exit,
    /// not a considered wish for a steady cursor (spec.md's Design,
    /// mode 12's own entry). An idle, focused cursor must animate again
    /// after this, not freeze - the requirement-level case this
    /// watcher's own `?12l` correction exists for.
    #[test]
    fn cnorms_own_bytes_resolve_to_no_request() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[?12l\x1b[?25h");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    /// A sequence split at every byte boundary - the `for (0..case.
    /// input.len + 1) |split|` idiom `third_party/ghostty/src/
    /// stream.zig`'s own tests use - must resolve to the same final
    /// fact as feeding it whole in one call: split the input, feed each
    /// half to a fresh watcher's `observe` as two separate calls,
    /// assert the same final fact as feeding it whole.
    fn assert_resolves_the_same_at_every_split(bytes: &[u8], expected: BlinkRequest) {
        let mut whole = CursorBlinkRequest::new();
        whole.observe(bytes);
        assert_eq!(
            whole.current(),
            expected,
            "fed whole, in one call: {bytes:?}"
        );

        for split in 0..=bytes.len() {
            let mut watcher = CursorBlinkRequest::new();
            watcher.observe(&bytes[..split]);
            watcher.observe(&bytes[split..]);
            assert_eq!(
                watcher.current(),
                expected,
                "split at byte {split} of {bytes:?}"
            );
        }
    }

    #[test]
    fn every_recognised_sequence_resolves_the_same_at_every_byte_boundary_split() {
        assert_resolves_the_same_at_every_split(b"\x1b[2 q", BlinkRequest::Steady);
        assert_resolves_the_same_at_every_split(b"\x1b[1 q", BlinkRequest::Blinking);
        assert_resolves_the_same_at_every_split(b"\x1b[?12h", BlinkRequest::Blinking);
        assert_resolves_the_same_at_every_split(b"\x1b[?25;12h", BlinkRequest::Blinking);
        assert_resolves_the_same_at_every_split(b"\x1bc", BlinkRequest::NoRequest);
        assert_resolves_the_same_at_every_split(b"\x1b[!p", BlinkRequest::NoRequest);
        assert_resolves_the_same_at_every_split(b"\x1b[?12l\x1b[?25h", BlinkRequest::NoRequest);
    }

    /// Each recognised sequence's own bytes **after** its introducing
    /// `ESC` - with no `ESC` of its own anywhere - as ordinary printed
    /// text, and as payload inside each of the five string types
    /// (entered and properly terminated with its own `ESC`): never
    /// recognised, because recognising any of the four sequences always
    /// starts from a literal `ESC` the watcher actually saw, and inside
    /// a string every byte is payload, not scanned for `CSI`/`ESC`
    /// content at all, until the string's own terminator, abort, or a
    /// literal `ESC`.
    #[test]
    fn recognised_sequence_bodies_without_their_own_escape_are_never_recognised() {
        let bodies: [(&[u8], &str); 4] = [
            (b"[2 q", "DECSCUSR steady"),
            (b"[?12h", "mode 12 set"),
            (b"c", "RIS"),
            (b"[!p", "DECSTR"),
        ];

        for (body, name) in bodies {
            let mut as_text = CursorBlinkRequest::new();
            as_text.observe(body);
            assert_eq!(
                as_text.current(),
                BlinkRequest::NoRequest,
                "{name}'s own body, as plain printed text with no ESC, must not be recognised"
            );

            for introducer in *b"]PX^_" {
                let mut inside_string = CursorBlinkRequest::new();
                let mut bytes = vec![0x1B, introducer];
                bytes.extend_from_slice(body);
                bytes.extend_from_slice(b"\x1b\\"); // ST: properly terminated
                inside_string.observe(&bytes);
                assert_eq!(
                    inside_string.current(),
                    BlinkRequest::NoRequest,
                    "{name}'s own body, inside a string introduced by ESC {}, must not be \
                     recognised",
                    introducer as char
                );
            }
        }
    }

    /// A pathological run of parameter bytes with no final byte in
    /// sight must not grow the watcher's own buffer without bound -
    /// [`super::MAX_CSI_BUFFER_LEN`]'s own doc has the reasoning. Once
    /// past the cap, the sequence is abandoned (the conservative
    /// fallback, applied early): a later, otherwise well-formed
    /// sequence must still resolve normally once it starts a fresh
    /// `CSI` of its own.
    #[test]
    fn a_csi_sequence_longer_than_the_buffer_cap_is_abandoned_not_unbounded() {
        let mut watcher = CursorBlinkRequest::new();
        let mut bytes = b"\x1b[".to_vec();
        bytes.extend(std::iter::repeat_n(b'1', super::MAX_CSI_BUFFER_LEN + 8));
        bytes.extend_from_slice(b" q"); // would have been DECSCUSR, if read
        watcher.observe(&bytes);
        assert_eq!(
            watcher.current(),
            BlinkRequest::NoRequest,
            "an over-long run of parameter bytes must not resolve to anything"
        );

        // The watcher must have returned to Ground, not stay stuck
        // waiting on the abandoned sequence's own final byte: a fresh,
        // well-formed sequence right after still resolves normally.
        watcher.observe(b"\x1b[2 q");
        assert_eq!(watcher.current(), BlinkRequest::Steady);
    }

    /// The flip side of the test above: a literal `ESC` genuinely does
    /// exit a string and start a fresh escape sequence from scratch
    /// (spec.md's Design: "the same way the real engine would") - a
    /// sequence embedded **with** its own `ESC` is not swallowed as
    /// payload, it is recognised exactly as if it had been sent at
    /// ground level.
    #[test]
    fn a_full_sequence_embedded_with_its_own_escape_still_ends_the_string_and_is_recognised() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[1 q"); // establish Blinking first
        assert_eq!(watcher.current(), BlinkRequest::Blinking);

        // Enter an OSC string, then a complete DECSCUSR steady sequence
        // (with its own ESC) as if it were payload - it is not: the
        // ESC exits the string immediately, and what follows is
        // reprocessed fresh.
        watcher.observe(b"\x1b]0;title\x1b[2 q");
        assert_eq!(watcher.current(), BlinkRequest::Steady);
    }
}
