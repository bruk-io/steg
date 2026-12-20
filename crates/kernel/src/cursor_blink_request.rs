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

/// The engine's own cap on how many parameters one CSI sequence carries
/// (`Parser.zig:209`, `pub const MAX_PARAMS = 24`) - reached, a sequence
/// still dispatches with all 24; exceeded, nothing dispatches at all
/// (`stream.zig:1504-1538`'s own `csiDispatchFinal`, "Ignore sequences
/// with too many parameters, matching the parser's behavior of dropping
/// the dispatch entirely" - the check at `:1510-1512` runs *before* the
/// pending parameter is finalised, so it is the count of parameters
/// already finalised by an earlier separator that this compares against,
/// not the total once the last one is counted too).
const MAX_PARAMS: u8 = 24;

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

/// Where a CSI sequence's own scan has got to - enough of
/// `Parser.zig`'s own `csi_entry`/`csi_param`/`csi_intermediate`/
/// `csi_ignore` states to resolve the same four sequences, with no
/// buffer: a marker and intermediates are collected into
/// [`CsiState`]'s own fixed fields rather than an array, and
/// parameters are never stored at all, only the two running facts the
/// four sequences' own dispatch conditions need (`CsiState`'s own
/// doc).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum CsiPhase {
    /// Right after `CSI` - nothing collected yet (`csi_entry`).
    #[default]
    Entry,
    /// Collecting parameters (`csi_param`).
    Param,
    /// Collecting intermediates, after at least one
    /// (`csi_intermediate`).
    Intermediate,
    /// A byte appeared somewhere this grammar never allows one (a
    /// second marker, a parameter after an intermediate, a bare `:`
    /// right at entry) - frozen until the final byte, which then
    /// dispatches nothing at all, the same outcome `Parser.zig`'s own
    /// `csi_ignore` state reaches (`parse_table.zig`'s own `=>
    /// csi_ignore` arms in the `csi_param`/`csi_intermediate`/
    /// `csi_entry` blocks). [`CsiState::resolve`] also treats "more
    /// than [`MAX_PARAMS`]" this same way, since the real engine's own
    /// freeze-and-refuse for that case is observationally identical
    /// (no dispatch, ever, regardless of what the final byte is) even
    /// though the engine does not transition to `csi_ignore` to reach
    /// it.
    Doomed,
}

/// A running scan of one CSI sequence (`ESC [` already consumed), fixed
/// in size - no allocation, on any path. Mirrors enough of
/// `Parser.zig`'s own fields to resolve the same four sequences the
/// engine would dispatch, without storing every byte or every
/// parameter:
///
/// - a marker and intermediates, each at most one byte for every
///   sequence this watcher recognises, held directly rather than in
///   the engine's own shared, four-byte `intermediates` array
///   (`Parser.zig:214-215`);
/// - parameters, tracked as the two facts mode 12 and DECSCUSR's own
///   dispatch conditions actually need - whether any parameter so far
///   has equalled 12, and the most recently finalised parameter's own
///   value together with how many have been finalised - rather than
///   the engine's own `[u16; 24]` array (`Parser.zig:219`);
/// - the parameter accumulator itself, the engine's own width and the
///   engine's own saturating arithmetic (`Parser.zig:222`, `param_acc:
///   u16`; `Parser.zig`'s own `.param` action, `self.param_acc *|=
///   10; self.param_acc +|= c - '0';` - saturating multiply then
///   saturating add, never a wrapping or panicking one), so a
///   parameter long enough to overflow saturates the same way the
///   engine's own accumulator does, rather than wrapping around to a
///   small value that could falsely match one of the four sequences,
///   or panicking in a debug build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct CsiState {
    phase: CsiPhase,
    /// The private marker (`<`, `=`, `>`, `?`), if the very first byte
    /// after `CSI` was one.
    marker: Option<u8>,
    /// How many intermediate bytes (`0x20..=0x2F`) have been
    /// collected, capped at `2` (meaning "two or more") - none of the
    /// four sequences this watcher recognises ever needs more than
    /// one, so a second already resolves `Unrecognised` regardless of
    /// its value.
    intermediate_count: u8,
    /// The first intermediate byte, meaningful only when
    /// `intermediate_count == 1`.
    first_intermediate: u8,
    /// How many parameters have been finalised by a separator so far,
    /// capped at [`MAX_PARAMS`] - matches the engine's own freeze
    /// (`stream.zig`'s own fast path, `':', ';' => if (self.parser.
    /// params_idx < Parser.MAX_PARAMS) {...}`, no `else`: once at the
    /// cap, a separator does nothing at all, not even resetting the
    /// parameter being accumulated).
    params_idx: u8,
    /// The most recently finalised parameter's own value, meaningful
    /// only once `params_idx >= 1`.
    last_finalized_param: u16,
    /// The parameter currently being accumulated (not yet finalised
    /// by a separator).
    param_acc: u16,
    /// Whether the parameter currently being accumulated has seen at
    /// least one digit (`Parser.zig`'s own `param_acc_idx > 0`,
    /// tracked here as a plain flag since the exact digit count is
    /// never needed, only "zero or more than zero").
    param_has_digit: bool,
    /// Whether any parameter so far - finalised by a separator, or
    /// still being accumulated - has equalled `12`.
    saw_param_12: bool,
}

impl CsiState {
    /// A digit (`0x30..=0x39`) for the parameter currently being
    /// accumulated.
    fn accumulate_digit(&mut self, byte: u8) {
        if self.params_idx >= MAX_PARAMS {
            // Frozen: matches the fast path's own digit gate above.
            return;
        }
        self.param_acc = self
            .param_acc
            .saturating_mul(10)
            .saturating_add(u16::from(byte - b'0'));
        self.param_has_digit = true;
    }

    /// A separator (`;` or `:`): finalises the parameter currently
    /// being accumulated (an empty one, if there were no digits at
    /// all, finalises as `0` - the engine's own reset-to-zero
    /// accumulator does the same).
    fn finalize_param(&mut self) {
        if self.params_idx >= MAX_PARAMS {
            // Frozen: matches the fast path's own separator gate
            // (`stream.zig`'s own `':', ';' => if (... < MAX_PARAMS)
            // {...}`, no `else`).
            return;
        }
        if self.param_acc == 12 {
            self.saw_param_12 = true;
        }
        self.last_finalized_param = self.param_acc;
        self.params_idx += 1;
        self.param_acc = 0;
        self.param_has_digit = false;
    }

    /// Resolves this sequence against its final byte, to one of the
    /// four recognised forms or [`CsiOutcome::Unrecognised`]. Does not
    /// mutate `self` - the watcher's own fact is set from the result,
    /// by [`CursorBlinkRequest::transition_csi`], not from here.
    fn resolve(mut self, final_byte: u8) -> CsiOutcome {
        if self.phase == CsiPhase::Doomed || self.params_idx >= MAX_PARAMS {
            // Over the engine's own limit, or doomed by an
            // out-of-grammar byte already seen: no dispatch at all,
            // regardless of marker, intermediates or final byte -
            // `MAX_PARAMS`'s own doc has the reasoning for the first
            // half of this condition.
            return CsiOutcome::Unrecognised;
        }

        if self.param_has_digit && self.param_acc == 12 {
            self.saw_param_12 = true;
        }
        let total_params = self.params_idx + u8::from(self.param_has_digit);
        let single_param_value = if self.params_idx == 0 {
            self.param_acc
        } else {
            self.last_finalized_param
        };

        match (self.marker, self.intermediate_count, final_byte) {
            (None, 1, b'q') if self.first_intermediate == b' ' => {
                decscusr_outcome(total_params, single_param_value)
            }
            (Some(b'?'), 0, b'h') if self.saw_param_12 => CsiOutcome::Mode12Set,
            (Some(b'?'), 0, b'l') if self.saw_param_12 => CsiOutcome::Mode12Reset,
            (None, 1, b'p') if self.first_intermediate == b'!' && total_params == 0 => {
                CsiOutcome::Decstr
            }
            _ => CsiOutcome::Unrecognised,
        }
    }
}

/// What a complete CSI sequence resolved to: confidently one of the
/// three CSI-based forms this watcher recognises, or not confidently
/// any of them, in which case the fact is left exactly as it was (the
/// conservative fallback, spec.md's Design section).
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

/// DECSCUSR's own `Ps`: absent (`total_params == 0`) or `0` is the
/// engine's own default; `1`, `3` or `5` is blinking; `2`, `4` or `6`
/// is steady; anything else - more than one parameter, or a single
/// parameter outside this range - is invalid, and the engine does
/// nothing at all (`stream.zig:2417-2425`: `handler.vt` is never even
/// called).
fn decscusr_outcome(total_params: u8, single_param_value: u16) -> CsiOutcome {
    match total_params {
        0 => CsiOutcome::DecscusrDefault,
        1 => match single_param_value {
            0 => CsiOutcome::DecscusrDefault,
            1 | 3 | 5 => CsiOutcome::DecscusrBlinking,
            2 | 4 | 6 => CsiOutcome::DecscusrSteady,
            _ => CsiOutcome::Unrecognised,
        },
        _ => CsiOutcome::Unrecognised,
    }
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
    /// Inside a CSI sequence (`ESC [` already consumed).
    Csi(CsiState),
    /// Inside one of the five string types.
    String(StringKind),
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
    /// allocation at all, on any path; logic only, over bytes and this
    /// watcher's own, fixed-size state (`.claude/rules/kernel.md`).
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
            ScanState::Csi(csi) => self.transition_csi(csi, byte),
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
            b'[' => ScanState::Csi(CsiState::default()),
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

    /// `parse_table.zig`'s own `csi_entry`/`csi_param`/
    /// `csi_intermediate` blocks, translated byte-by-byte: a marker
    /// only right at entry; `:` alone right at entry dooms it (`single
    /// (0x3A, csi_entry, ..., .csi_ignore)` - a specific quirk, not a
    /// mirror of the ordinary separator handling); a second marker, or
    /// a parameter/marker byte once intermediates have started, dooms
    /// it the same way (`csi_param`'s and `csi_intermediate`'s own `=>
    /// csi_ignore` arms). The "anywhere" rules - `ESC`, `CAN`/`SUB`,
    /// and a raw byte `0x80..=0xFF` - are checked first, before any of
    /// that, exactly as `parse_table.zig`'s own "anywhere" transitions
    /// apply regardless of state.
    fn transition_csi(&mut self, mut csi: CsiState, byte: u8) -> ScanState {
        match byte {
            0x1B => return ScanState::Escape,
            0x18 | 0x1A => return ScanState::Ground, // CAN/SUB: abort, discard
            // A raw byte `0x80..=0xFF` mid-CSI aborts with no dispatch,
            // the same "anywhere => ground" transition the engine's
            // own table gives it (`parse_table.zig`'s "anywhere"
            // block: `0x80..=0x8F`/`0x91..=0x97`/`0x99`/`0x9A` go to
            // ground with an `execute` action; `0x9C` with none) -
            // never silently dropped while carrying on, which would
            // let a sequence the engine never dispatched still
            // resolve here. This watcher does not distinguish those
            // from the handful of high bytes the real engine instead
            // redirects into a *new* 8-bit-introduced structure
            // (`0x90`/`0x98`/`0x9B`/`0x9D`/`0x9E`/`0x9F`): it already
            // does not honour any 8-bit C1 introducer at all (spec.md's
            // Design), so "abort to Ground" is the correct,
            // conservative outcome either way.
            0x80..=0xFF => return ScanState::Ground,
            _ if is_final_byte(byte) => {
                if let Some(fact) = csi.resolve(byte).into_fact() {
                    self.fact = fact;
                }
                return ScanState::Ground;
            }
            _ => {}
        }

        if csi.phase != CsiPhase::Doomed {
            match (csi.phase, byte) {
                (CsiPhase::Entry, b':') => csi.phase = CsiPhase::Doomed,
                (CsiPhase::Entry, 0x3C..=0x3F) => {
                    csi.marker = Some(byte);
                    csi.phase = CsiPhase::Param;
                }
                (CsiPhase::Param, 0x3C..=0x3F) => csi.phase = CsiPhase::Doomed,
                (CsiPhase::Entry | CsiPhase::Param, b';' | b':') => {
                    csi.finalize_param();
                    csi.phase = CsiPhase::Param;
                }
                (CsiPhase::Entry | CsiPhase::Param, b'0'..=b'9') => {
                    csi.accumulate_digit(byte);
                    csi.phase = CsiPhase::Param;
                }
                (CsiPhase::Intermediate, 0x30..=0x3F) => csi.phase = CsiPhase::Doomed,
                (CsiPhase::Entry | CsiPhase::Param | CsiPhase::Intermediate, 0x20..=0x2F) => {
                    if csi.intermediate_count == 0 {
                        csi.first_intermediate = byte;
                    }
                    csi.intermediate_count = csi.intermediate_count.saturating_add(1);
                    csi.phase = CsiPhase::Intermediate;
                }
                // An ordinary C0 control, or 0x7F: no effect, the
                // sequence continues exactly as it was - the same
                // "execute without leaving the state" the real engine
                // gives a C0 control received mid-parameter-list.
                _ => {}
            }
        }

        ScanState::Csi(csi)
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

/// A CSI final byte - the one that ends the sequence and dispatches it.
fn is_final_byte(byte: u8) -> bool {
    (0x40..=0x7E).contains(&byte)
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

    /// A mode-12 sequence with 23 total parameters - one under the
    /// engine's own `MAX_PARAMS` (24, `Parser.zig:209`) - dispatches in
    /// the real engine; the PR's own, now-removed 64-byte buffer cap
    /// abandoned this at 64 bytes and left the fact unchanged, which
    /// disagreed with the engine on input the engine fully dispatches
    /// (review finding, PR #182). 22 unrelated filler parameters
    /// (`999`, never `12`) plus mode 12 itself as the 23rd.
    #[test]
    fn a_23_parameter_mode_set_sequence_dispatches_as_blinking() {
        let mut watcher = CursorBlinkRequest::new();
        let mut bytes = b"\x1b[?".to_vec();
        for _ in 0..22 {
            bytes.extend_from_slice(b"999;");
        }
        bytes.extend_from_slice(b"12h");
        watcher.observe(&bytes);
        assert_eq!(
            watcher.current(),
            BlinkRequest::Blinking,
            "a 23-parameter mode-12-set sequence must dispatch, bytes: {bytes:?}"
        );
    }

    /// A single parameter padded with a hundred leading zeros still
    /// accumulates to exactly `12` under the engine's own saturating,
    /// digit-by-digit accumulation (`Parser.zig`'s own `.param` action:
    /// each leading `0` leaves `param_acc` at `0`) - no fixed byte cap
    /// can be engine-faithful against this shape of input, since a
    /// single parameter's own digit run is unbounded in the real
    /// grammar (review finding, PR #182).
    #[test]
    fn a_single_parameter_padded_with_a_hundred_leading_zeros_still_dispatches_as_blinking() {
        let mut watcher = CursorBlinkRequest::new();
        let mut bytes = b"\x1b[?".to_vec();
        bytes.extend(std::iter::repeat_n(b'0', 100));
        bytes.extend_from_slice(b"12h");
        watcher.observe(&bytes);
        assert_eq!(
            watcher.current(),
            BlinkRequest::Blinking,
            "a single, 102-digit, zero-padded parameter equal to 12 must dispatch, bytes.len() \
             = {}",
            bytes.len()
        );
    }

    /// Exactly `MAX_PARAMS` (24) parameters still dispatches, with all
    /// 24 present: the engine's own "too many parameters" check runs
    /// *before* the pending (24th) one is finalised
    /// (`stream.zig:1504-1538`'s own `csiDispatchFinal`,
    /// `:1510-1512`: `if (p.params_idx >= Parser.MAX_PARAMS) { return;
    /// }`, then `:1515-1518` finalises the pending parameter only
    /// after that check passes) - so reaching the cap exactly, with
    /// the last parameter supplied by the final byte's own arrival,
    /// still dispatches. Mode 12 is the 24th (last, still-pending)
    /// parameter.
    #[test]
    fn exactly_24_parameters_with_mode_12_last_still_dispatches_as_blinking() {
        let mut watcher = CursorBlinkRequest::new();
        let mut bytes = b"\x1b[?".to_vec();
        for _ in 0..23 {
            bytes.extend_from_slice(b"999;");
        }
        bytes.extend_from_slice(b"12h");
        watcher.observe(&bytes);
        assert_eq!(
            watcher.current(),
            BlinkRequest::Blinking,
            "exactly 24 parameters, mode 12 last, must dispatch, bytes: {bytes:?}"
        );
    }

    /// One more than `MAX_PARAMS` - 25 total, reached by a 24th
    /// *separator* arriving before the final byte, so `params_idx`
    /// itself reaches 24 ahead of time - dispatches nothing at all:
    /// `stream.zig:1510-1512`'s own check sees `params_idx >= 24`
    /// *before* it would finalise the 25th, still-pending parameter,
    /// and refuses the whole dispatch, discarding that 25th parameter
    /// (here, mode 12 itself) along with everything else. The baseline
    /// is established as `Steady`, not `Blinking` - a wrong dispatch
    /// here would set `Blinking`, so only a genuine "no dispatch"
    /// leaves `Steady` in place; a baseline of `Blinking` could not
    /// tell the two apart, since mode 12 set and "left unchanged after
    /// already being `Blinking`" would look identical.
    #[test]
    fn exactly_25_parameters_with_mode_12_last_dispatches_nothing_and_leaves_the_fact_unchanged() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2 q"); // establish Steady first, from an unrelated sequence
        let mut bytes = b"\x1b[?".to_vec();
        for _ in 0..24 {
            bytes.extend_from_slice(b"999;");
        }
        bytes.extend_from_slice(b"12h");
        watcher.observe(&bytes);
        assert_eq!(
            watcher.current(),
            BlinkRequest::Steady,
            "25 parameters, mode 12 last, must dispatch nothing - the fact must stay exactly \
             as the unrelated sequence before it left it, bytes: {bytes:?}"
        );
    }

    /// A raw byte in `0x80..=0x8F` mid-CSI aborts with no dispatch in
    /// the real engine (`parse_table.zig`'s own "anywhere" transitions,
    /// review finding, PR #182). `DECSCUSR 2` with such a byte between
    /// its parameter and its own intermediate space must not resolve
    /// to `Steady`, since the engine never dispatches it at all.
    #[test]
    fn a_raw_high_byte_mid_csi_aborts_with_no_dispatch() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2\x85 q");
        assert_eq!(
            watcher.current(),
            BlinkRequest::NoRequest,
            "a stray 0x85 mid-CSI must abort the sequence, not resolve it as DECSCUSR steady"
        );
    }

    /// A parameter long enough to overflow `u16` must saturate, the
    /// same way the engine's own `param_acc: u16` does (`Parser.zig:
    /// 222`, `*|=`/`+|=`), rather than wrap around to a small value
    /// that could falsely match DECSCUSR's own `0..=6`, or panic on
    /// overflow in a debug build. 20 nines is far past `u16::MAX`
    /// (65535) under ordinary multiply-and-add.
    #[test]
    fn a_parameter_value_that_saturates_does_not_panic_or_falsely_match() {
        let mut watcher = CursorBlinkRequest::new();
        let mut bytes = b"\x1b[".to_vec();
        bytes.extend(std::iter::repeat_n(b'9', 20));
        bytes.extend_from_slice(b" q");
        watcher.observe(&bytes);
        assert_eq!(
            watcher.current(),
            BlinkRequest::NoRequest,
            "a saturated parameter value must not match any of DECSCUSR's own 0..=6, bytes: \
             {bytes:?}"
        );
    }
}
