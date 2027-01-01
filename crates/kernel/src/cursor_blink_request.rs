//! Watching the same bytes `Terminal::write` feeds the engine for what the
//! engine does not say: the keyboard protocol's requests
//! (`press-shift-return-and-other-exact-keys` R2, [`Request`]), and the one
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
//! recognises four sequences for that fact (DECSCUSR, mode 12, RIS, DECSTR)
//! and the protocol's push, pop and set,
//! skips the five VT100.net string types without scanning their
//! payload for those four sequences' own bytes, and otherwise leaves
//! the fact exactly as it was rather than guessing - the conservative
//! fallback that same section states in full.
//!
//! **A raw byte `0x80..=0xFF`, inside a string type, is not uniformly
//! payload** (`the-cursor-animates-by-default/07-differential-run-and-
//! string-state-high-bytes`, fixing pull request 182's own third
//! review): `transition_string`'s own doc has the real engine's table,
//! read directly, state by state. OSC overrides the full range as
//! payload; so does a DCS once its own header has closed (`dcs_
//! passthrough`/`dcs_ignore`, indistinguishable from here); SOS, PM and
//! APC never override any of it, for their entire life, and neither
//! does a DCS still in its own header (`dcs_entry`/`dcs_param`/`dcs_
//! intermediate`) - so a raw byte there is checked against the same
//! three-way partition `transition_csi` already has for a CSI.
//!
//! `Terminal::write_piece` and its one other caller of
//! `self.engine.vt_write` (`feed_settling_an_owed_anchor_if_the_
//! alternate_screen_is_left`) both call [`CursorBlinkRequest::observe`]
//! now, alongside - never instead of - the engine's own write
//! (`the-cursor-animates-by-default/02-the-watcher-wired-into-the-write-path`).
//! [`CursorBlinkRequest::current`] now has a real caller:
//! `Terminal::screen` and `Terminal::changes_since` each read it to fill
//! `Cursor::blink_request` on every call
//! (`the-cursor-animates-by-default/03-the-fact-on-the-wire`) - the
//! method's own `#[cfg_attr(not(test), expect(dead_code, ...))]` from
//! task 02 is gone, since nothing is dead in either compilation now.
//!
//! **A byte in `0xA0..=0xFF` right after a lone `ESC` used to end the
//! wait early** (`the-cursor-animates-by-default/10-a-differential-run-
//! that-can-fail`, found by that task's own rebuilt randomised run, not
//! read): `transition_escape` did not apply the same `anywhere_high_
//! byte` partition `transition_csi` and `transition_string` already
//! share, so it fell back to `Ground` for a byte with no row anywhere
//! in the real table, instead of leaving the scan waiting in `Escape`
//! undisturbed - losing a RIS, or any other recognised escape, arriving
//! right after one. Fixed; `transition_escape`'s own doc has the
//! reasoning.
//!
//! **A ceiling of the differential run itself, named here so nobody
//! mistakes it for more than it is** (found by review on
//! `the-cursor-animates-by-default/10-a-differential-run-that-can-
//! fail`'s own pull request): a watcher that regressed `Mode12Reset`'s
//! own mapping (`CsiOutcome::into_fact`) from `Some(BlinkRequest::
//! NoRequest)` to `Some(BlinkRequest::Steady)` - wrongly treating a
//! mode-12 reset (`?12l`, the terminfo `cnorm` hazard this module's own
//! `?12l` correction exists for) as an explicit steady request rather
//! than no request at all - cannot be caught by that run's own
//! comparison, at any scale, no matter how it is strengthened: mode 12
//! only ever touches the engine's own `cursor_blinking` bit, never
//! `cursor.style`, so a mode-12 reset always leaves the engine's own
//! `blinking` reading `false` - and `(Steady, blinking == false)` is an
//! *agreement* row in the comparison table (`terminal.rs`'s own item 5),
//! identical to what a correctly-resolved `NoRequest` produces against
//! the same `blinking` value (itself unconstrained). The two outcomes
//! are indistinguishable to this comparison by construction: nothing
//! about *how* the engine's own `blinking` reads `false` is visible to
//! it, only that it does. This is exactly "what the comparison cannot
//! see" (task 02's own words, carried throughout this intent) applied to
//! a specific, nameable regression, not a new gap - the differential run
//! was never going to close it, strengthened or not.
//!
//! Two hand-written, direct tests guard this case instead, pinning the
//! correct mapping the way the differential comparison structurally
//! cannot: `mode_12_reset_alone_is_no_request` (`?12l` alone) and
//! `cnorms_own_bytes_resolve_to_no_request` (`cnorm`'s own bytes,
//! `\x1b[?12l\x1b[?25h`), both below in this module's own `tests`.
//! Asking the vendored engine directly for
//! what a program last requested, instead of watching for it, would
//! close this ceiling along with the rest of this module's own residual
//! risk - exactly the parked intent task 02's own "Amended 2026-12-21
//! (second part)" already names ("the question of asking the vendored
//! engine directly... is carried to a new intent - not yet opened"), not
//! reopened or waited on here.

use crate::byte_scan::find_byte;
use crate::keyboard::{Request, SetMode};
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
/// for any of this watcher's own four recognised sequences (spec.md's
/// Design, "What it deliberately does not watch"): OSC, DCS, SOS, PM
/// and APC. Every byte inside one is payload for that purpose -
/// skipped, not scanned for `CSI`/`ESC` content - until the
/// terminator, an abort, or a literal `ESC` exits it and starts a
/// fresh escape sequence from scratch, the same way the real engine
/// does. A raw byte `0x80..=0xFF` is a different matter - `transition_
/// string`'s own doc has it in full.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StringKind {
    /// `ESC ]` - the one string type that also ends on a bare `BEL`
    /// (`0x07`), not only the two-byte `ST` every string accepts.
    Osc,
    /// `ESC P` - a DCS, which (unlike the other four) has its own
    /// header before its payload starts; [`DcsPhase`] tracks which.
    Dcs(DcsPhase),
    /// `ESC X`.
    Sos,
    /// `ESC ^`.
    Pm,
    /// `ESC _`.
    Apc,
}

/// A DCS's own header (`dcs_entry`/`dcs_param`/`dcs_intermediate`,
/// `parse_table.zig:158-199`), before its own final byte closes it, or
/// its body (`dcs_passthrough`/`dcs_ignore`) once closed. The header's
/// three phases mirror [`CsiPhase`]'s own `Entry`/`Param`/
/// `Intermediate` shape - the real engine's own grammar for a DCS's
/// header is close enough to a CSI's own that the same three-state
/// shape fits, even though nothing this watcher recognises ever
/// dispatches from inside a DCS header, so there is no `Doomed` here:
/// every way the header can end - a final byte, or a malformed header
/// byte - moves straight to [`DcsPhase::Body`], which is a single,
/// terminal state for the rest of the DCS's life regardless of which
/// of the two ways it was reached (`transition_dcs_header`'s own doc
/// has why the two are indistinguishable from here).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DcsPhase {
    /// Right after `ESC P` or the raw `0x90` - nothing collected yet
    /// (`dcs_entry`).
    Entry,
    /// Collecting parameters (`dcs_param`).
    Param,
    /// Collecting intermediates, after at least one (`dcs_
    /// intermediate`).
    Intermediate,
    /// The header has closed - `dcs_passthrough` (a final byte) or
    /// `dcs_ignore` (a malformed header byte), indistinguishable from
    /// here: both swallow `0x80..=0xFF` as payload and dispatch
    /// nothing, ever.
    Body,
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
    /// The first two parameters finalised by a separator, which the
    /// keyboard protocol's set needs both of.
    leading_params: [u16; 2],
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
    /// Whether a colon (`:`) has separated any two parameters of this
    /// sequence so far - amended 2026-12-20 (PR #182's second review):
    /// spec.md's own "Parameter splitting, decided once" passage
    /// (`spec.md:372`) is wrong for mode 12, which this field corrects.
    /// `stream.zig`'s own `csiDispatchFinal` (`:1528-1536`) and
    /// `Parser.zig`'s own `csi_dispatch` action (`:392-397`) both
    /// refuse the *entire* dispatch - calling the final-byte handler
    /// not at all - whenever any colon was used anywhere in the
    /// sequence and the final byte is not `m` (confirmed by `Parser.
    /// zig`'s own test, `"csi: colon for non-m final"`, `:795-806`:
    /// `ESC [38:2h` produces no action of any kind). None of this
    /// watcher's three CSI-based finals (`q`, `h`, `l`, `p`) is ever
    /// `m`, so [`CsiState::resolve`] refuses all three uniformly once
    /// this is set, regardless of marker, intermediates or parameter
    /// values.
    saw_colon_separator: bool,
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
        if let Some(leading) = self.leading_params.get_mut(usize::from(self.params_idx)) {
            *leading = self.param_acc;
        }
        self.params_idx += 1;
        self.param_acc = 0;
        self.param_has_digit = false;
    }

    /// The parameter at `index`, for the first two, or `None` if the
    /// sequence has none there.
    fn param(&self, index: u8) -> Option<u16> {
        if index < self.params_idx {
            self.leading_params.get(usize::from(index)).copied()
        } else {
            (index == self.params_idx && self.param_has_digit).then_some(self.param_acc)
        }
    }

    /// Resolves this sequence against its final byte, to one of the
    /// recognised forms or [`CsiOutcome::Unrecognised`]. Does not
    /// mutate `self` - the watcher's own fact is set from the result,
    /// by [`CursorBlinkRequest::transition_csi`], not from here.
    fn resolve(mut self, final_byte: u8) -> CsiOutcome {
        if self.phase == CsiPhase::Doomed
            || self.params_idx >= MAX_PARAMS
            || self.saw_colon_separator
        {
            // Over the engine's own limit, doomed by an out-of-grammar
            // byte already seen, or a colon separated two parameters
            // anywhere in this sequence: no dispatch at all, regardless
            // of marker, intermediates or final byte - `MAX_PARAMS`'s
            // own doc has the reasoning for the second condition;
            // `saw_colon_separator`'s own doc has it for the third.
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
            (Some(marker @ (b'>' | b'<' | b'=')), 0, b'u') => self
                .keyboard_request(marker, total_params)
                .map_or(CsiOutcome::Unrecognised, CsiOutcome::Keyboard),
            (Some(b'?'), 0, b'u') => CsiOutcome::Keyboard(Request::Query),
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

impl CsiState {
    /// The keyboard protocol's request, read as the engine reads it
    /// (`stream.zig`'s own `'u'` arm): `None` where it does nothing,
    /// which is flags above 31 or a set mode other than 1, 2 or 3.
    fn keyboard_request(&self, marker: u8, total_params: u8) -> Option<Request> {
        let flags = |value: u16| u8::try_from(value).ok().filter(|&flags| flags < 32);
        match marker {
            b'>' if total_params == 1 => flags(self.param(0)?).map(Request::Push),
            b'>' => Some(Request::Push(0)),
            b'<' if total_params == 1 => self.param(0).map(Request::Pop),
            b'<' => Some(Request::Pop(1)),
            _ => {
                let mode = match self.param(1).unwrap_or(1) {
                    1 => SetMode::Replace,
                    2 => SetMode::Add,
                    3 => SetMode::Remove,
                    _ => return None,
                };
                Some(Request::Set {
                    flags: flags(self.param(0).unwrap_or(0))?,
                    mode,
                })
            }
        }
    }
}

/// Whether `final_byte` is one of the five final bytes
/// [`CsiState::resolve`]'s own match (`:249-258`) can dispatch on - the
/// only bytes any input could possibly make it return anything other
/// than [`CsiOutcome::Unrecognised`] for: `b'q'` (`:250`, DECSCUSR),
/// `b'h'` (`:253`, mode set), `b'l'` (`:254`, mode reset), `b'p'`
/// (`:255-257`, DECSTR) and `b'u'` (the keyboard protocol). Every other final byte falls to `resolve`'s own
/// catch-all (`:258`) regardless of marker, intermediate count,
/// parameter values or anything else about the sequence.
///
/// A deliberate over-approximation: it does not also check the marker
/// or intermediate each of those four arms still guards on, which is
/// exactly what keeps it free of those guards - `the-cursor-animates-
/// by-default/09-skipping-sequences-that-cannot-matter`'s own lazy skip
/// (`CursorBlinkRequest::observe`) only ever needs to ask "could this
/// final possibly matter", never "does this exact sequence match one of
/// the four arms". If `resolve` ever gains a fifth dispatching arm on a
/// different final byte, this must gain it too - the equivalence test
/// (`the_fast_path_agrees_with_a_byte_at_a_time_reference_over_a_seeded_corpus`)
/// is the mechanical guard that catches a mismatch between the two.
fn final_byte_may_dispatch(byte: u8) -> bool {
    matches!(byte, b'q' | b'h' | b'l' | b'p' | b'u')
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
    /// A push, pop or set of the keyboard protocol, which is not about
    /// the cursor.
    Keyboard(Request),
    /// Not confidently any of the sequences above, in this exact form -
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
            Self::Keyboard(_) | Self::Unrecognised => None,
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
    /// A keyboard request or RIS that the byte just stepped completed.
    request: Option<Request>,
    /// Test-only: how many bytes this watcher's own `observe_byte`
    /// actually stepped through its per-byte state machine, as opposed
    /// to how many `observe`'s own fast path (below) skipped in one
    /// `find_byte` call while in `ScanState::Ground`. Exists only in a
    /// test build - gone entirely from a release build of this crate,
    /// confirmed by `just build (steg-kernel)`'s own non-test
    /// compilation - and proves the fast path is taken without the
    /// kernel reading a clock itself (`.claude/rules/kernel.md`):
    /// `the-cursor-animates-by-default/08-the-watchers-own-fast-path`'s
    /// own measurement, part 6.
    #[cfg(test)]
    bytes_stepped: usize,
}

impl CursorBlinkRequest {
    /// A fresh watcher: no request seen, matching the baseline
    /// `changes_since_reports_a_cursor_only_delta_when_only_the_shape_changed`
    /// already establishes for the engine's own `blinking`.
    pub(crate) fn new() -> Self {
        Self {
            fact: BlinkRequest::NoRequest,
            state: ScanState::Ground,
            request: None,
            #[cfg(test)]
            bytes_stepped: 0,
        }
    }

    /// The watcher's current fact, read fresh on every call
    /// (`Terminal::screen`/`Terminal::changes_since`,
    /// `the-cursor-animates-by-default/03-the-fact-on-the-wire`), the
    /// same way the engine's own `blinking` already is.
    pub(crate) fn current(&self) -> BlinkRequest {
        self.fact
    }

    /// Scans `bytes` - the exact same piece `Terminal::write_piece` (or
    /// its one other caller) feeds the engine - updating the fact on
    /// every recognised sequence, and carrying any partial sequence
    /// left at the end of `bytes` to the next call. No I/O, no
    /// allocation at all, on any path; logic only, over bytes and this
    /// watcher's own, fixed-size state (`.claude/rules/kernel.md`).
    ///
    /// The fast path: while the scan is in `ScanState::Ground`, nothing
    /// but a literal `ESC` (`0x1B`) can ever leave it
    /// (`Self::transition_ground`'s own doc, and
    /// `the-cursor-animates-by-default/08-the-watchers-own-fast-path`'s
    /// own part 2, which checks that against the real engine's own
    /// ground-state fast path in `stream.zig`, not merely assumes it),
    /// so the whole remainder of `bytes` up to the next `ESC` is
    /// provably a no-op and is skipped in one [`find_byte`] call rather
    /// than stepped one byte at a time. The search re-runs every time
    /// the state returns to `ScanState::Ground` mid-buffer - not just
    /// once at the top - since a recognised sequence can finish, and the
    /// scan fall back to `Ground`, before `bytes` itself ends. From
    /// `ESC` onward, until the state machine is back in `ScanState::
    /// Ground`, every byte still goes through `observe_byte` one at a
    /// time, exactly as it already did before this fast path existed -
    /// only `Ground` itself has a one-byte search target, the five
    /// string states do not (the task's own part 3: a string-state fast
    /// path is not built here, unmeasured).
    ///
    /// The CSI lazy skip (`the-cursor-animates-by-default/09-skipping-
    /// sequences-that-cannot-matter`): whenever this loop reaches
    /// `ScanState::Csi(csi)` with `csi` at its `Default` value - true
    /// right after a `[` has just been consumed, whichever call or byte
    /// produced that, part 3's own predicate, not a list of causes - and
    /// bytes remain, it looks ahead in a tight, compare-only loop over
    /// the plain parameter and intermediate range (`0x20..=0x3F`,
    /// `transition_csi`'s own doc) to the first byte outside it. If that
    /// byte is a final [`is_final_byte`] recognises and
    /// [`final_byte_may_dispatch`] returns `false` for, the whole
    /// sequence - every byte scanned, plus that final - is consumed in
    /// this one step, straight back to `ScanState::Ground`: `self.fact`
    /// cannot have changed ([`final_byte_may_dispatch`]'s own doc), and
    /// every other field of the `CsiState` built so far is discarded
    /// with it, since none of it was ever consulted. In every other
    /// case (a final [`final_byte_may_dispatch`] returns `true` for,
    /// any other byte at all, or the buffer ending before any byte left
    /// the range) this step consumes nothing at all, and falls back to
    /// stepping just the one byte the lookahead started comparing from
    /// through `observe_byte`, the unmodified per-byte machine, exactly
    /// as it already runs today; a `CsiState` carried in from an earlier
    /// call with any non-default field never reaches this branch, so it
    /// is excluded by construction, not by a separate check.
    ///
    /// The scan stops after the first byte that completes a keyboard
    /// request or question, or RIS. It returns how many bytes it took, up to and
    /// including that one, with the request, or all of `bytes` and
    /// `None`.
    pub(crate) fn observe_until_request(&mut self, bytes: &[u8]) -> (usize, Option<Request>) {
        let mut i = 0;
        while i < bytes.len() {
            if matches!(self.state, ScanState::Ground) {
                match find_byte(&bytes[i..], 0x1B) {
                    Some(relative) => {
                        // Skip straight to the `ESC` - everything before
                        // it in `ScanState::Ground` is a no-op by
                        // construction - then step it one byte, the
                        // ordinary way, since it is the byte that
                        // actually changes state.
                        i += relative;
                        self.observe_byte(bytes[i]);
                        i += 1;
                    }
                    None => {
                        // No `ESC` anywhere in the remainder: all of it
                        // is a no-op in `ScanState::Ground`, so nothing
                        // further to step.
                        break;
                    }
                }
            } else if matches!(&self.state, ScanState::Csi(csi) if *csi == CsiState::default()) {
                // Just recognised `ESC [` (by whichever path led here):
                // look ahead over the parameter/intermediate range only,
                // never stepping `observe_byte` for any of it unless the
                // skip itself turns out not to apply.
                let mut j = i;
                while j < bytes.len() && (0x20..=0x3F).contains(&bytes[j]) {
                    j += 1;
                }
                if j < bytes.len() && is_final_byte(bytes[j]) && !final_byte_may_dispatch(bytes[j])
                {
                    // The whole sequence cannot have changed the fact -
                    // consume it in one step, nothing else touched.
                    self.state = ScanState::Ground;
                    i = j + 1;
                } else {
                    // Could matter, or the buffer ended first: consume
                    // nothing here, fall back to the unmodified per-byte
                    // machine, starting from the byte the lookahead's
                    // own loop started comparing from.
                    self.observe_byte(bytes[i]);
                    i += 1;
                }
            } else {
                self.observe_byte(bytes[i]);
                i += 1;
            }
            if let Some(request) = self.request.take() {
                return (i, Some(request));
            }
        }
        (bytes.len(), None)
    }

    /// Scans all of `bytes`, whatever requests are among them.
    #[cfg(test)]
    pub(crate) fn observe(&mut self, mut bytes: &[u8]) {
        while !bytes.is_empty() {
            let (taken, _) = self.observe_until_request(bytes);
            bytes = &bytes[taken..];
        }
    }

    /// The `#[cfg(test)]`-only reference this fast path is checked
    /// against: `observe`'s own body before this task, with no fast
    /// path at all - every byte of `bytes` steps `observe_byte` one at a
    /// time, regardless of state.
    #[cfg(test)]
    fn observe_byte_by_byte_reference(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.observe_byte(byte);
        }
    }

    fn observe_byte(&mut self, byte: u8) {
        #[cfg(test)]
        {
            self.bytes_stepped += 1;
        }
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

    /// `the-cursor-animates-by-default/10-a-differential-run-that-can-
    /// fail`: the same three-way `0x80..=0xFF` partition `transition_
    /// csi` and `transition_string` already share (`anywhere_high_
    /// byte`'s own doc) applies here too - the real engine's own
    /// "anywhere" rows (`parse_table.zig:56-86`) are generated once per
    /// state, `escape` among them, so a byte with no row anywhere
    /// (group 3, `0xA0..=0xFF`) must leave the scan exactly as it was -
    /// still waiting in `Escape` for its real final byte - not fall
    /// back to `Ground` the way every other byte this function does not
    /// otherwise recognise does. Found by the randomised run itself, not
    /// read: a group-3 byte right after a lone `ESC` used to end the
    /// wait early, so a RIS (or any other recognised escape) arriving
    /// right after one was never seen at all.
    fn transition_escape(&mut self, byte: u8) -> ScanState {
        match anywhere_high_byte(byte) {
            Some(AnywhereHighByte::AbortToGround) => return ScanState::Ground,
            Some(AnywhereHighByte::Redirect(target)) => return target,
            Some(AnywhereHighByte::Undisturbed) => return ScanState::Escape,
            None => {}
        }
        match byte {
            b'[' => ScanState::Csi(CsiState::default()),
            b'c' => {
                // RIS - full equivalent to DECSCUSR 0/absent
                // (`Terminal.fullReset`'s own `setCursorStyle(.default)`
                // call).
                self.fact = BlinkRequest::NoRequest;
                self.request = Some(Request::Reset);
                ScanState::Ground
            }
            b']' => ScanState::String(StringKind::Osc),
            b'P' => ScanState::String(StringKind::Dcs(DcsPhase::Entry)),
            b'X' => ScanState::String(StringKind::Sos),
            b'^' => ScanState::String(StringKind::Pm),
            b'_' => ScanState::String(StringKind::Apc),
            // A second `ESC` right after the first restarts the wait,
            // the same "anywhere to escape" rule the string states
            // below use to exit early.
            0x1B => ScanState::Escape,
            // The other C0 controls, which the engine runs, and DEL, which it ignores: both
            // leave it waiting, so `ESC`, a line feed and `[>1u` is still a push. CAN and SUB
            // are not among them.
            0x00..=0x17 | 0x19 | 0x1C..=0x1F | 0x7F => ScanState::Escape,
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
    /// csi_ignore` arms). The "anywhere" rules - `ESC`, `CAN`/`SUB`, and
    /// a raw byte `0x80..=0xFF` - are checked first, before any of
    /// that, exactly as `parse_table.zig`'s own "anywhere" transitions
    /// apply regardless of state and uniformly across all four CSI
    /// states (`csi_entry`/`csi_param`/`csi_intermediate`/`csi_ignore` -
    /// none of those four blocks, `parse_table.zig:268-347`, overrides
    /// any part of `0x80..=0xFF`, unlike `dcs_ignore`/`dcs_passthrough`/
    /// `osc_string`, which explicitly do).
    ///
    /// Amended 2026-12-20 (PR #182's second review): a raw byte
    /// `0x80..=0xFF` mid-CSI is not one uniform outcome. The real
    /// table (`parse_table.zig`'s own "anywhere" block, `:56-86`)
    /// partitions it three ways:
    ///
    /// 1. `0x80..=0x8F`, `0x91..=0x97`, `0x99`, `0x9A`, `0x9C` (26
    ///    values) end the in-progress CSI with no dispatch, landing in
    ///    `ground` - no partial sequence survives.
    /// 2. `0x90`, `0x98`, `0x9B`, `0x9D`, `0x9E`, `0x9F` (6 values) also
    ///    end the in-progress CSI with no dispatch, but land in a
    ///    *different live state* instead of `ground`: `0x9B` restarts a
    ///    fresh CSI (`csi_entry`); `0x90` starts a DCS; `0x9D` starts an
    ///    OSC string; `0x98`/`0x9E`/`0x9F` start an SOS/PM/APC string
    ///    (the C1 control code each one actually is - ECMA-48's own
    ///    assignment, matching the 7-bit forms this watcher already
    ///    distinguishes even though their behaviour here is identical).
    /// 3. `0xA0..=0xFF` (96 of 128 values) has no row anywhere in the
    ///    real table at all, so the engine's own generated default
    ///    applies - "stay in the same state, no action"
    ///    (`parse_table.zig`'s own `genTable`, the final `result[i][j]
    ///    orelse transition(@fromBackingInt(j), .none)` fallback) -
    ///    scanning continues straight through the byte. This watcher
    ///    does not special-case it at all: it is simply not matched by
    ///    any arm below, falling to the ordinary per-phase match's own
    ///    catch-all, which is already a no-op for an out-of-grammar
    ///    byte.
    fn transition_csi(&mut self, mut csi: CsiState, byte: u8) -> ScanState {
        match byte {
            0x1B => return ScanState::Escape,
            0x18 | 0x1A => return ScanState::Ground, // CAN/SUB: abort, discard
            _ => {}
        }

        // The three-way `0x80..=0xFF` partition - this `transition_
        // csi`'s own doc, groups 1-3; `anywhere_high_byte`'s own doc
        // has the shared classification, now also used by `transition_
        // string` for SOS/PM/APC and a DCS still in its own header.
        // `0x9B`'s own redirect restarts a fresh CSI with `CsiState::
        // default()`, the same constructor `ESC [` uses - its own
        // `saw_colon_separator` and every other field start over,
        // exactly as a program sending a brand new `CSI` after an
        // abandoned one would expect.
        match anywhere_high_byte(byte) {
            Some(AnywhereHighByte::AbortToGround) => return ScanState::Ground,
            Some(AnywhereHighByte::Redirect(target)) => return target,
            // Group 3 (`0xA0..=0xFF`), or not a high byte at all: falls
            // through to the ordinary per-phase match below, where a
            // group-3 byte matches no marker/parameter/intermediate/
            // final range and is correctly a no-op, the same as any
            // other out-of-grammar byte already is.
            Some(AnywhereHighByte::Undisturbed) | None => {}
        }

        if is_final_byte(byte) {
            let outcome = csi.resolve(byte);
            if let CsiOutcome::Keyboard(request) = outcome {
                self.request = Some(request);
            }
            if let Some(fact) = outcome.into_fact() {
                self.fact = fact;
            }
            return ScanState::Ground;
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
                    if byte == b':' {
                        // Amended 2026-12-20: remembered regardless of
                        // which parameter it falls between -
                        // `CsiState::saw_colon_separator`'s own doc.
                        csi.saw_colon_separator = true;
                    }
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

    /// `the-cursor-animates-by-default/07-differential-run-and-string-
    /// state-high-bytes`, fixing pull request 182's own third review: a
    /// raw byte `0x80..=0xFF` is not uniformly payload inside every
    /// string type, read directly against `parse_table.zig`, state by
    /// state.
    ///
    /// `osc_string` (`:349-364`) overrides the full range
    /// (`range(0x20, 0xFF, ..., .osc_put)`) - unaffected, unchanged
    /// from before this task: every byte of `StringKind::Osc`'s own
    /// life is payload.
    ///
    /// `dcs_passthrough` (`:241-266`) and `dcs_ignore` (`:201-216`)
    /// each override the full range too, as payload or as ignored
    /// payload - both reached only once a DCS's own header has
    /// *closed* ([`DcsPhase::Body`]): unaffected, unchanged, the same
    /// "swallow everything" this watcher already gave `StringKind::
    /// Dcs` before it distinguished header from body.
    ///
    /// `dcs_entry`/`dcs_param`/`dcs_intermediate` (`:158-199`, the
    /// header's own three phases, before its own final byte) and
    /// `sos_pm_apc_string` (`:111-120`, the *only* state the engine
    /// ever holds for SOS, PM or APC, for their entire life) override
    /// nothing for `0x80..=0xFF` - confirmed by reading all four
    /// blocks in full: none calls `range`/`single` for any part of
    /// that range. The "anywhere" rows (`:56-86`) therefore apply to
    /// each of them exactly as they apply to a CSI
    /// (`anywhere_high_byte`'s own doc): [`DcsPhase::Entry`]/[`Param`
    /// (`DcsPhase::Param`)]/[`Intermediate` (`DcsPhase::Intermediate`)]
    /// and [`StringKind::Sos`]/[`Pm` (`StringKind::Pm`)]/[`Apc`
    /// (`StringKind::Apc`)] each check the same three-way partition
    /// `transition_csi` already has, before falling back to their own
    /// ordinary grammar (the DCS header's own, via `transition_dcs_
    /// header`) or to plain payload (SOS/PM/APC, which - unlike a CSI
    /// or the DCS header - have no further grammar of their own at
    /// all: nothing inside one can ever change `self.fact` directly,
    /// only a group-2 redirect's own *landing state* can, later).
    fn transition_string(kind: StringKind, byte: u8) -> ScanState {
        match byte {
            0x1B => return ScanState::Escape,
            0x18 | 0x1A => return ScanState::Ground, // CAN/SUB: abort
            0x07 if kind == StringKind::Osc => return ScanState::Ground, // bare BEL
            _ => {}
        }

        match kind {
            StringKind::Osc => ScanState::String(StringKind::Osc),
            StringKind::Dcs(DcsPhase::Body) => ScanState::String(StringKind::Dcs(DcsPhase::Body)),
            StringKind::Dcs(phase) => match anywhere_high_byte(byte) {
                Some(AnywhereHighByte::AbortToGround) => ScanState::Ground,
                Some(AnywhereHighByte::Redirect(target)) => target,
                Some(AnywhereHighByte::Undisturbed) => ScanState::String(StringKind::Dcs(phase)),
                None => transition_dcs_header(phase, byte),
            },
            StringKind::Sos | StringKind::Pm | StringKind::Apc => match anywhere_high_byte(byte) {
                Some(AnywhereHighByte::AbortToGround) => ScanState::Ground,
                Some(AnywhereHighByte::Redirect(target)) => target,
                Some(AnywhereHighByte::Undisturbed) | None => ScanState::String(kind),
            },
        }
    }
}

/// A CSI final byte - the one that ends the sequence and dispatches it.
fn is_final_byte(byte: u8) -> bool {
    (0x40..=0x7E).contains(&byte)
}

/// The real engine's own "anywhere" C1 transitions for a raw byte
/// `0x80..=0xFF` (`parse_table.zig:56-86`), generated once per state
/// (`inline for (stateInfo.@"enum".field_values)`) and so applying
/// uniformly to every state that does not explicitly override them -
/// `transition_csi`'s own four CSI states do not; neither do
/// `sos_pm_apc_string` or a DCS header's own three phases
/// (`dcs_entry`/`dcs_param`/`dcs_intermediate`) - confirmed by reading
/// each block in full (`transition_csi`'s own doc, and `transition_
/// string`'s). `osc_string`, `dcs_passthrough` and `dcs_ignore` do
/// override it, so neither calls this at all.
#[derive(Debug, Clone, PartialEq, Eq)]
enum AnywhereHighByte {
    /// Group 1 (`0x80..=0x8F`, `0x91..=0x97`, `0x99`, `0x9A`, `0x9C` -
    /// 26 values): ends with no dispatch, landing in `Ground` - no
    /// partial state survives.
    AbortToGround,
    /// Group 2 (`0x90`, `0x98`, `0x9B`, `0x9D`, `0x9E`, `0x9F` - 6
    /// values): ends with no dispatch, but starts a different live
    /// structure instead of `Ground` - the C1 control code each byte
    /// actually is.
    Redirect(ScanState),
    /// Group 3 (`0xA0..=0xFF`, 96 values): no row anywhere in the real
    /// table at all, so the engine's own generated default applies -
    /// "stay in the same state, no action" - scanning continues
    /// completely undisturbed, in whatever state the caller was
    /// already in.
    Undisturbed,
}

/// Classifies `byte`, or returns `None` for a byte outside
/// `0x80..=0xFF` - not a high byte, nothing for this classification to
/// say.
fn anywhere_high_byte(byte: u8) -> Option<AnywhereHighByte> {
    match byte {
        0x80..=0x8F | 0x91..=0x97 | 0x99 | 0x9A | 0x9C => Some(AnywhereHighByte::AbortToGround),
        0x90 => Some(AnywhereHighByte::Redirect(ScanState::String(
            StringKind::Dcs(DcsPhase::Entry),
        ))),
        0x98 => Some(AnywhereHighByte::Redirect(ScanState::String(
            StringKind::Sos,
        ))),
        0x9B => Some(AnywhereHighByte::Redirect(ScanState::Csi(
            CsiState::default(),
        ))),
        0x9D => Some(AnywhereHighByte::Redirect(ScanState::String(
            StringKind::Osc,
        ))),
        0x9E => Some(AnywhereHighByte::Redirect(ScanState::String(
            StringKind::Pm,
        ))),
        0x9F => Some(AnywhereHighByte::Redirect(ScanState::String(
            StringKind::Apc,
        ))),
        0xA0..=0xFF => Some(AnywhereHighByte::Undisturbed),
        0x00..=0x7F => None,
    }
}

/// `DcsPhase::Entry`/`Param`/`Intermediate`, translated byte-by-byte
/// from `parse_table.zig`'s own `dcs_entry`/`dcs_param`/`dcs_
/// intermediate` blocks (`:158-199`) - the DCS header, before its own
/// final byte closes it. Only called once the "anywhere" rules
/// (`ESC`/`CAN`/`SUB`, and the three-way high-byte partition,
/// `transition_string`'s own doc) have already been checked and found
/// not to apply, so `byte` here is always `0x00..=0x7F`.
///
/// A final byte (`0x40..=0x7E`) closes the header to [`DcsPhase::
/// Body`] from any phase - `dcs_passthrough`, which this watcher does
/// not distinguish from `dcs_ignore` ([`DcsPhase::Body`]'s own doc).
/// Every C0 control and `DEL` leave the phase exactly as it was, in
/// every phase (the catch-all below) - matching each block's own
/// `.ignore` row for them. Otherwise:
///
/// - **`Entry`** (`dcs_entry`, `:158-181`): `0x20..=0x2F` moves to
///   `Intermediate` (collecting); a digit, `;` or a marker byte
///   (`0x30..=0x39`, `;`, `0x3C..=0x3F`) moves to `Param`; a lone `:`
///   closes to `Body` (`dcs_entry`'s own `0x3A => dcs_ignore` row - a
///   specific quirk, not a mirror of the ordinary separator handling,
///   the same quirk `transition_csi`'s own doc already states for
///   `csi_entry`).
/// - **`Param`** (`dcs_param`, `:218-239`): a digit or `;` stays; a
///   `:` or a second marker byte (`0x3C..=0x3F`) closes to `Body`
///   (malformed); `0x20..=0x2F` moves to `Intermediate`.
/// - **`Intermediate`** (`dcs_intermediate`, `:183-199`): `0x20..=
///   0x2F` stays; the whole `0x30..=0x3F` range (digit, `;`, `:` or a
///   marker byte, once an intermediate has already started) closes to
///   `Body` (malformed).
fn transition_dcs_header(phase: DcsPhase, byte: u8) -> ScanState {
    let next = match (phase, byte) {
        (_, 0x40..=0x7E) => DcsPhase::Body,
        (DcsPhase::Intermediate, 0x20..=0x2F) => DcsPhase::Intermediate,
        (DcsPhase::Intermediate, 0x30..=0x3F) => DcsPhase::Body,
        (DcsPhase::Entry | DcsPhase::Param, 0x20..=0x2F) => DcsPhase::Intermediate,
        (DcsPhase::Entry, b'0'..=b'9' | b';' | 0x3C..=0x3F) => DcsPhase::Param,
        (DcsPhase::Entry, b':') => DcsPhase::Body,
        (DcsPhase::Param, b'0'..=b'9' | b';') => DcsPhase::Param,
        (DcsPhase::Param, b':' | 0x3C..=0x3F) => DcsPhase::Body,
        // An ordinary C0 control, or 0x7F: no effect, the header stays
        // open exactly as it was.
        _ => phase,
    };
    ScanState::String(StringKind::Dcs(next))
}

#[cfg(test)]
mod tests {
    use super::{CursorBlinkRequest, final_byte_may_dispatch};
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

    /// `the-cursor-animates-by-default/10-a-differential-run-that-can-
    /// fail`: found by the rebuilt randomised run itself (stream 48368
    /// of the large, 100,000-stream run, minimised by hand from 131
    /// bytes to the three below), not read or anticipated. `transition_
    /// escape` never applied the same `anywhere_high_byte` partition
    /// `transition_csi` and `transition_string` already share: a byte in
    /// `0xA0..=0xFF` right after a lone `ESC` fell through to its own
    /// catch-all (`_ => ScanState::Ground`) instead of leaving the scan
    /// in `Escape` undisturbed, the way the real engine's own "anywhere"
    /// rows do for every state alike (`parse_table.zig`'s own generated
    /// default for a byte with no row anywhere: "stay in the same
    /// state, no action"). The real engine therefore still sees `ESC`
    /// immediately followed by `c` - RIS - once the undisturbed byte is
    /// skipped; this watcher, having already fallen back to `Ground`,
    /// never recognises the RIS at all and keeps the stale `Blinking`
    /// fact the engine has since reset to its own default
    /// (`blinking == false`) - a `(Blinking, blinking == false)` pair,
    /// the intolerable direction (item 5's own table: "one it has since
    /// undone with nothing the watcher saw"). Fixed in this task (item 7
    /// of its own text): small, inside the watcher's own state machine,
    /// reusing the same shared classification the other two states
    /// already use.
    #[test]
    fn a_byte_in_the_group_3_high_range_right_after_a_lone_escape_leaves_a_pending_ris_recognised()
    {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[1 q"); // establish Blinking first
        assert_eq!(watcher.current(), BlinkRequest::Blinking);
        // ESC, an undisturbed group-3 byte (no row anywhere - the scan
        // must stay in Escape, not fall back to Ground), then RIS's own
        // final byte: the real engine sees this as plain `ESC c`.
        watcher.observe(b"\x1b\xA0c");
        assert_eq!(
            watcher.current(),
            BlinkRequest::NoRequest,
            "a group-3 high byte right after a lone ESC must not end the pending escape - the \
             RIS that follows it must still be recognised"
        );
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

    // Amended 2026-12-20 (PR #182's second review): the colon-separator
    // refusal, and the `0x80..=0xFF` three-way partition mid-CSI.

    #[test]
    fn mode_12_colon_separated_set_leaves_an_explicit_steady_request_unchanged() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2 q"); // establish Steady first
        watcher.observe(b"\x1b[?12:25h");
        assert_eq!(
            watcher.current(),
            BlinkRequest::Steady,
            "a colon anywhere in mode 12's own parameter list refuses the entire dispatch \
             (stream.zig's own csiDispatchFinal) - the prior Steady fact must survive"
        );
    }

    #[test]
    fn mode_12_colon_separated_reset_leaves_an_explicit_steady_request_unchanged() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2 q"); // establish Steady first
        watcher.observe(b"\x1b[?12:25l");
        assert_eq!(
            watcher.current(),
            BlinkRequest::Steady,
            "a colon refuses mode 12's reset form too - the prior Steady fact must survive"
        );
    }

    /// The amendment's own literal example. True as stated, but it does
    /// not, on its own, discriminate the colon mechanism from
    /// DECSCUSR's pre-existing "more than one parameter is invalid"
    /// rule, which already refuses this input regardless of separator -
    /// see the next test and the pair after it.
    #[test]
    fn a_colon_between_two_decscusr_params_dispatches_nothing() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[1 q"); // establish Blinking first
        watcher.observe(b"\x1b[2:3 q");
        assert_eq!(watcher.current(), BlinkRequest::Blinking);
    }

    /// The amendment names this "a semicolon control... showing it
    /// still dispatch[es]" over the same bytes with `;` in place of
    /// `:`. Checked directly against the engine and found not to hold
    /// for this specific pair: `stream.zig`'s own `'q'` arm refuses any
    /// input with more than one parameter (`switch (input.params.len)
    /// {0=>.., 1=>.., else => { log.warn(...); return; }}`) regardless
    /// of which separator produced the two params, so `2;3 SP q`
    /// dispatches nothing either - the same observable outcome as the
    /// colon version, for an unrelated reason. Reported as a factual
    /// correction, not built around silently: the pair below (a
    /// trailing separator after a single parameter) is the one that
    /// actually discriminates the colon mechanism for DECSCUSR.
    #[test]
    fn the_amendments_own_semicolon_control_does_not_actually_discriminate_for_decscusr() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[1 q"); // establish Blinking first
        watcher.observe(b"\x1b[2;3 q");
        assert_eq!(
            watcher.current(),
            BlinkRequest::Blinking,
            "2;3 SP q must also dispatch nothing - DECSCUSR already refuses more than one \
             parameter regardless of separator, so this does not prove the colon mechanism \
             on its own"
        );
    }

    /// The pair that does discriminate: a single parameter (`2`) with a
    /// *trailing* colon and nothing after it still sets `params_sep`'s
    /// own bit (one separator was used, even though it closes an empty
    /// second slot that is never finalised at the final byte) - the
    /// refusal fires regardless, even though exactly one parameter
    /// would otherwise be perfectly valid as DECSCUSR steady.
    #[test]
    fn a_trailing_colon_after_a_single_decscusr_param_dispatches_nothing() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[1 q"); // establish Blinking first
        watcher.observe(b"\x1b[2: q");
        assert_eq!(
            watcher.current(),
            BlinkRequest::Blinking,
            "a single parameter with a trailing colon must still be refused, not resolve as \
             DECSCUSR steady"
        );
    }

    /// The semicolon equivalent of the pair above: with no colon
    /// anywhere, the same shape (one parameter, one trailing
    /// separator, nothing after it) dispatches normally.
    #[test]
    fn the_semicolon_equivalent_of_the_trailing_separator_case_does_dispatch() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[1 q"); // establish Blinking first
        watcher.observe(b"\x1b[2; q");
        assert_eq!(
            watcher.current(),
            BlinkRequest::Steady,
            "with no colon anywhere, a single parameter with a trailing semicolon must still \
             dispatch as DECSCUSR steady"
        );
    }

    /// `0x7F` mid-CSI is `.ignore` - stay in state, no action
    /// (`parse_table.zig`'s own `csi_param` row) - observably the same
    /// "scanning continues undisturbed" outcome `0xA0..=0xFF` (group 3)
    /// gets, but by a different table row, not a mirror of it: `0x7F`
    /// has its own explicit row, `0xA0..=0xFF` has none at all and
    /// falls to the table's generated default. `0x80` is the first byte
    /// of group 1 - ends the CSI with no dispatch.
    #[test]
    fn byte_0x7f_mid_csi_is_ignored_while_0x80_aborts_with_no_dispatch() {
        let mut ignored = CursorBlinkRequest::new();
        ignored.observe(b"\x1b[2\x7f q");
        assert_eq!(
            ignored.current(),
            BlinkRequest::Steady,
            "0x7F must not disturb the scan - DECSCUSR steady must still dispatch"
        );

        let mut aborted = CursorBlinkRequest::new();
        aborted.observe(b"\x1b[2\x80 q");
        assert_eq!(
            aborted.current(),
            BlinkRequest::NoRequest,
            "0x80 must abort the CSI - no dispatch, fact left at its starting baseline"
        );
    }

    #[test]
    fn byte_0x8f_and_0x90_both_abort_the_csi_without_dispatching() {
        let mut a = CursorBlinkRequest::new();
        a.observe(b"\x1b[2\x8f q");
        assert_eq!(a.current(), BlinkRequest::NoRequest);

        let mut b = CursorBlinkRequest::new();
        b.observe(b"\x1b[2\x90 q");
        assert_eq!(
            b.current(),
            BlinkRequest::NoRequest,
            "0x90 lands in a DCS-skip state; the 'q' afterwards is swallowed as its payload, \
             never dispatched"
        );
    }

    #[test]
    fn byte_0x90_and_0x91_both_abort_the_csi_without_dispatching() {
        let mut a = CursorBlinkRequest::new();
        a.observe(b"\x1b[2\x90 q");
        assert_eq!(a.current(), BlinkRequest::NoRequest);

        let mut b = CursorBlinkRequest::new();
        b.observe(b"\x1b[2\x91 q");
        assert_eq!(b.current(), BlinkRequest::NoRequest);
    }

    #[test]
    fn byte_0x97_and_0x98_both_abort_the_csi_without_dispatching() {
        let mut a = CursorBlinkRequest::new();
        a.observe(b"\x1b[2\x97 q");
        assert_eq!(a.current(), BlinkRequest::NoRequest);

        let mut b = CursorBlinkRequest::new();
        b.observe(b"\x1b[2\x98 q");
        assert_eq!(
            b.current(),
            BlinkRequest::NoRequest,
            "0x98 lands in an SOS-skip state; the 'q' afterwards is swallowed as its payload"
        );
    }

    #[test]
    fn byte_0x98_and_0x99_both_abort_the_csi_without_dispatching() {
        let mut a = CursorBlinkRequest::new();
        a.observe(b"\x1b[2\x98 q");
        assert_eq!(a.current(), BlinkRequest::NoRequest);

        let mut b = CursorBlinkRequest::new();
        b.observe(b"\x1b[2\x99 q");
        assert_eq!(b.current(), BlinkRequest::NoRequest);
    }

    /// The one pair in this boundary list that is genuinely
    /// discriminating between the two sides: `0x9A` aborts to plain
    /// `Ground`, where a bare `?12h` with no `ESC` of its own is inert
    /// text; `0x9B` restarts a *fresh* CSI, which recognises `?12h`
    /// immediately, with no `ESC` needed, because `0x9B` itself was the
    /// introducer.
    #[test]
    fn byte_0x9a_aborts_to_ground_while_0x9b_restarts_a_fresh_csi() {
        let mut a = CursorBlinkRequest::new();
        a.observe(b"\x1b[2\x9a?12h");
        assert_eq!(
            a.current(),
            BlinkRequest::NoRequest,
            "0x9A aborts to ground; a bare ?12h with no ESC is inert text there"
        );

        let mut b = CursorBlinkRequest::new();
        b.observe(b"\x1b[2\x9b?12h");
        assert_eq!(
            b.current(),
            BlinkRequest::Blinking,
            "0x9B restarts a fresh CSI; ?12h is recognised as mode 12 set with no ESC needed"
        );
    }

    /// The mirror of the pair above, the other boundary the amendment
    /// names.
    #[test]
    fn byte_0x9b_restarts_a_fresh_csi_while_0x9c_aborts_to_ground() {
        let mut a = CursorBlinkRequest::new();
        a.observe(b"\x1b[2\x9b?12h");
        assert_eq!(a.current(), BlinkRequest::Blinking);

        let mut b = CursorBlinkRequest::new();
        b.observe(b"\x1b[2\x9c?12h");
        assert_eq!(
            b.current(),
            BlinkRequest::NoRequest,
            "0x9C aborts to plain ground; a bare ?12h with no ESC is inert text there"
        );
    }

    #[test]
    fn byte_0x9c_and_0x9d_both_abort_the_csi_without_dispatching() {
        let mut a = CursorBlinkRequest::new();
        a.observe(b"\x1b[2\x9c q");
        assert_eq!(a.current(), BlinkRequest::NoRequest);

        let mut b = CursorBlinkRequest::new();
        b.observe(b"\x1b[2\x9d q");
        assert_eq!(
            b.current(),
            BlinkRequest::NoRequest,
            "0x9D lands in an OSC-skip state; the 'q' afterwards is swallowed as its payload"
        );
    }

    /// The other genuinely discriminating boundary: `0x9F` aborts into
    /// an APC-skip state, swallowing the rest; `0xA0` has no row at all
    /// and leaves scanning completely undisturbed, so a complete,
    /// well-formed sequence straddling it still dispatches exactly as
    /// if the byte had never been there (confirmed against the real
    /// engine during review: `\x1b[2\xa0 q` dispatches DECSCUSR steady).
    #[test]
    fn byte_0x9f_aborts_while_0xa0_leaves_scanning_undisturbed() {
        let mut a = CursorBlinkRequest::new();
        a.observe(b"\x1b[2\x9f q");
        assert_eq!(
            a.current(),
            BlinkRequest::NoRequest,
            "0x9F aborts into an APC-skip state; the 'q' afterwards is swallowed as its payload"
        );

        let mut b = CursorBlinkRequest::new();
        b.observe(b"\x1b[2\xa0 q");
        assert_eq!(
            b.current(),
            BlinkRequest::Steady,
            "0xA0 has no row in the real table at all; DECSCUSR steady must still dispatch \
             exactly as if the byte had not been there"
        );
    }

    // One input landing in each of the six redirected bytes' own
    // successor state, named individually (the amendment's own
    // wording), beyond the boundary pairs above. For five of the six -
    // every one that lands in a string-skip state rather than
    // restarting a CSI - this watcher's own public API (`observe`/
    // `current`) cannot observably distinguish "correctly entered the
    // matching string-skip state" from "incorrectly fell through to
    // Ground or any other string variant": every one of Ground,
    // String(Osc), String(Dcs), String(Sos), String(Pm) and String(Apc)
    // treats an ordinary byte identically (payload, no effect on the
    // fact), and all of them treat ESC/CAN/SUB identically too. Only
    // `0x9B` (restarting a fresh CSI, which recognises bytes with no
    // ESC needed) is genuinely distinguishable this way - its own test
    // is the only one of the six that would actually fail if routed to
    // Ground instead; the other five below were verified against the
    // routing in `transition_csi` by reading, not by a test that can
    // tell the difference, and the negative control for this group,
    // below, confirms that in practice.

    #[test]
    fn byte_0x90_lands_in_a_dcs_skip_state_dispatch_is_refused() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2\x90 q");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    #[test]
    fn byte_0x98_lands_in_an_sos_skip_state_dispatch_is_refused() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2\x98 q");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    #[test]
    fn byte_0x9b_restarts_a_fresh_csi_and_the_old_sequence_never_dispatches() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2\x9b?12h");
        assert_eq!(watcher.current(), BlinkRequest::Blinking);
    }

    #[test]
    fn byte_0x9d_lands_in_an_osc_skip_state_dispatch_is_refused() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2\x9d q");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    #[test]
    fn byte_0x9e_lands_in_a_pm_skip_state_dispatch_is_refused() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2\x9e q");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    #[test]
    fn byte_0x9f_lands_in_an_apc_skip_state_dispatch_is_refused() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2\x9f q");
        assert_eq!(watcher.current(), BlinkRequest::NoRequest);
    }

    /// `0x9B` restarts with `CsiState::default()`, the same
    /// constructor `ESC [` uses - the abandoned sequence's own
    /// `saw_colon_separator` (and everything else) must not survive
    /// into the fresh one. `?12:` (an unfinished, colon-tainted mode-12
    /// sequence) is abandoned by `0x9B`; the fresh `?12h` that follows
    /// has no colon of its own at all and must dispatch normally.
    #[test]
    fn a_fresh_csi_restarted_by_0x9b_does_not_inherit_the_abandoned_ones_colon_flag() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[?12:\x9b?12h");
        assert_eq!(
            watcher.current(),
            BlinkRequest::Blinking,
            "the fresh CSI started by 0x9B must not inherit the abandoned sequence's own \
             colon flag"
        );
    }

    // `the-cursor-animates-by-default/07-differential-run-and-string-state-
    // high-bytes`: the DCS header/body distinction, and the three-way
    // `0x80..=0xFF` partition extended to SOS, PM, APC and the DCS header -
    // fixing pull request 182's own third review. The named differential
    // cases against the real engine (item 2) are in `terminal.rs`'s own
    // tests, extending task 02's harness; these are the direct, kernel-only
    // tests of the state machine itself.

    /// Item 1's own required negative case: a DCS already past its own
    /// header (fed a final byte first) still swallows a raw `0x9B` as
    /// payload, unchanged from today's behaviour - confirming the
    /// header/body split actually matters and is not a no-op. Without the
    /// split, every byte of a DCS's life (header included) already
    /// swallowed `0x9B` this way; with it, only the body does - this test
    /// pins that the body's own half of the split is still correct.
    #[test]
    fn a_dcs_already_past_its_own_header_still_swallows_a_raw_high_byte_as_payload() {
        let mut watcher = CursorBlinkRequest::new();
        // `ESC P q` - `q` (0x71) is a final byte (0x40..=0x7E), closing the
        // header to Body with no params/intermediates at all. Then a raw
        // 0x9B, which must stay payload (not restart a CSI), followed by a
        // bare `?12h` with no ESC - inert as DCS payload either way, so the
        // fact can only be NoRequest if 0x9B was correctly swallowed.
        watcher.observe(b"\x1bPq\x9b?12h\x1b\\");
        assert_eq!(
            watcher.current(),
            BlinkRequest::NoRequest,
            "0x9B after a DCS's own header has closed must still be swallowed as payload"
        );
    }

    /// The fix's own direct confirmation, independent of `terminal.rs`'s
    /// differential version: a raw `0x9B` while a DCS header is still open
    /// (no final byte seen yet since `ESC P`) restarts a CSI, which then
    /// recognises `?12h` with no `ESC` of its own needed.
    #[test]
    fn a_raw_0x9b_inside_an_open_dcs_header_restarts_a_csi() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1bP\x9b?12h");
        assert_eq!(watcher.current(), BlinkRequest::Blinking);
    }

    /// The SOS/PM/APC half of the same fix, directly: a raw `0x9B` inside
    /// an SOS string restarts a CSI the same way.
    #[test]
    fn a_raw_0x9b_inside_an_sos_string_restarts_a_csi() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1bX\x9b?12h");
        assert_eq!(watcher.current(), BlinkRequest::Blinking);
    }

    /// PM and APC share `sos_pm_apc_string` with SOS in the real engine (the
    /// third review's own finding, and `transition_string`'s own code path -
    /// `StringKind::Sos | StringKind::Pm | StringKind::Apc` is one arm) - a
    /// light pin that both follow the identical rule, not a full repeat of
    /// SOS's own coverage.
    #[test]
    fn pm_and_apc_apply_the_same_high_byte_partition_as_sos() {
        let mut pm = CursorBlinkRequest::new();
        pm.observe(b"\x1b^\x9b?12h");
        assert_eq!(
            pm.current(),
            BlinkRequest::Blinking,
            "PM must restart a CSI on 0x9B too"
        );

        let mut apc = CursorBlinkRequest::new();
        apc.observe(b"\x1b_\x9b?12h");
        assert_eq!(
            apc.current(),
            BlinkRequest::Blinking,
            "APC must restart a CSI on 0x9B too"
        );
    }

    /// Group 1 (`0x85`, within `0x80..=0x8F`) inside an SOS string: ends the
    /// string with no dispatch, landing in plain `Ground` - a bare `?12h`
    /// with no `ESC` of its own is then inert text, the same as group 1's
    /// own CSI treatment (`byte_0x9a_aborts_to_ground_while_0x9b_restarts_a_
    /// fresh_csi`, above).
    #[test]
    fn group_1_high_byte_inside_sos_aborts_to_ground_not_a_fresh_sos() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1bX\x85?12h");
        assert_eq!(
            watcher.current(),
            BlinkRequest::NoRequest,
            "0x85 must abort the SOS string to plain Ground; a bare ?12h with no ESC is inert \
             text there"
        );
    }

    /// Group 3 (`0xA0`, no row in the real table at all) inside an SOS
    /// string: scanning continues completely undisturbed - the string
    /// stays open, its own later terminator still ends it properly, and
    /// nothing the string swallows along the way can change the fact
    /// either way.
    #[test]
    fn group_3_high_byte_inside_sos_leaves_the_string_undisturbed() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1bX\xa0?12h\x1b\\"); // ?12h here is still SOS payload
        assert_eq!(
            watcher.current(),
            BlinkRequest::NoRequest,
            "0xA0 must not end the SOS string; ?12h right after it is still ordinary payload, \
             properly terminated by the trailing ST"
        );
    }

    /// Group 1 and group 3 inside a still-open DCS header, mirroring the
    /// pair above for SOS: `0x85` aborts the header to plain `Ground`;
    /// `0xA0` leaves the header scan completely undisturbed - a DCS header
    /// never dispatches anything of its own, so this confirms the header
    /// stays open through a group-3 byte and still closes normally at its
    /// own later final byte.
    #[test]
    fn group_1_and_group_3_high_bytes_inside_a_dcs_header() {
        let mut aborts = CursorBlinkRequest::new();
        aborts.observe(b"\x1bP\x85?12h");
        assert_eq!(
            aborts.current(),
            BlinkRequest::NoRequest,
            "0x85 must abort the DCS header to plain Ground; a bare ?12h with no ESC is inert \
             text there"
        );

        let mut undisturbed = CursorBlinkRequest::new();
        // `0xA0` inside the header, then a real final byte (`q`, with no
        // marker and no intermediate - invalid for DECSCUSR, since this is
        // a DCS not a CSI, so nothing dispatches regardless) closes the
        // header to Body normally; `0x9b` afterwards, now in the body, is
        // ordinary swallowed payload.
        undisturbed.observe(b"\x1bP\xa0q\x9b?12h\x1b\\");
        assert_eq!(
            undisturbed.current(),
            BlinkRequest::NoRequest,
            "0xA0 must not disturb the DCS header scan; the header still closes normally at its \
             own final byte"
        );
    }

    /// A lone `:` right at DCS entry closes the header to `Body`
    /// immediately (`dcs_entry`'s own `0x3A => dcs_ignore` row,
    /// `transition_dcs_header`'s own doc) - the same specific quirk
    /// `transition_csi` already has for `csi_entry`. Once closed this way,
    /// a raw `0x9B` right after is ordinary swallowed payload, not a CSI
    /// restart - confirming the header's own phase tracking, not only its
    /// open/closed boundary, is load-bearing.
    #[test]
    fn a_colon_right_at_dcs_entry_closes_the_header_and_0x9b_is_then_swallowed() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1bP:\x9b?12h\x1b\\");
        assert_eq!(
            watcher.current(),
            BlinkRequest::NoRequest,
            "a lone colon right at DCS entry must close the header; 0x9B afterwards must be \
             swallowed as body payload, not restart a CSI"
        );
    }

    /// `StringKind::Osc` is unaffected by this task - the full range stays
    /// payload throughout, including `0x9B`, which must not restart a CSI
    /// inside an OSC string either.
    #[test]
    fn osc_still_swallows_a_raw_high_byte_as_payload_unaffected_by_this_task() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b]0;\x9b?12h\x1b\\");
        assert_eq!(
            watcher.current(),
            BlinkRequest::NoRequest,
            "OSC must still swallow 0x9B as ordinary payload, unaffected by this task"
        );
    }

    /// This task's own new risk, beyond whether the fix is correct fed
    /// whole: whether `DcsPhase`'s own carried state (and, for SOS/PM/APC,
    /// the plain `StringKind` carried across calls either way) resolves
    /// identically however the stream is split - reusing `assert_resolves_
    /// the_same_at_every_split` (above `every_recognised_sequence_
    /// resolves_the_same_at_every_byte_boundary_split`), exhaustively, for
    /// every byte boundary of each new sequence.
    #[test]
    fn every_new_high_byte_case_resolves_the_same_at_every_byte_boundary_split() {
        assert_resolves_the_same_at_every_split(b"\x1bX\x9b?12h", BlinkRequest::Blinking);
        assert_resolves_the_same_at_every_split(b"\x1bP\x9b?12h", BlinkRequest::Blinking);
        assert_resolves_the_same_at_every_split(b"\x1b^\x9b?12h", BlinkRequest::Blinking);
        assert_resolves_the_same_at_every_split(b"\x1b_\x9b?12h", BlinkRequest::Blinking);
        assert_resolves_the_same_at_every_split(b"\x1bPq\x9b?12h\x1b\\", BlinkRequest::NoRequest);
        assert_resolves_the_same_at_every_split(b"\x1bP:\x9b?12h\x1b\\", BlinkRequest::NoRequest);
        assert_resolves_the_same_at_every_split(b"\x1bX\x85?12h", BlinkRequest::NoRequest);
        assert_resolves_the_same_at_every_split(b"\x1bX\xa0?12h\x1b\\", BlinkRequest::NoRequest);
        assert_resolves_the_same_at_every_split(b"\x1bP\x85?12h", BlinkRequest::NoRequest);
        assert_resolves_the_same_at_every_split(
            b"\x1bP\xa0q\x9b?12h\x1b\\",
            BlinkRequest::NoRequest,
        );
        assert_resolves_the_same_at_every_split(b"\x1b]0;\x9b?12h\x1b\\", BlinkRequest::NoRequest);
    }

    // Amended by `the-cursor-animates-by-default/08-the-watchers-own-fast-
    // path`: the fast path over `ScanState::Ground`, proved equivalent to a
    // byte-at-a-time reference (part 5), and the `#[cfg(test)]`-only
    // step-count counter proving it is actually taken (part 6).

    /// A small, seeded generator (splitmix64) for this module's own
    /// equivalence corpus - no `rand` dependency, this task's own
    /// standing limit - chosen for being cheap and well mixed, not for
    /// cryptographic strength, which a reproducible test fixture never
    /// needs.
    struct Lcg(u64);

    impl Lcg {
        fn new(seed: u64) -> Self {
            Self(seed)
        }

        fn next_u64(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        /// A value in `[low, high)`.
        fn range(&mut self, low: usize, high: usize) -> usize {
            low + (self.next_u64() % (high - low) as u64) as usize
        }
    }

    /// `len` bytes of filler that can never itself contain `ESC`
    /// (`0x1B`) - a mix of plain ASCII text, UTF-8-encoded multi-byte
    /// text, and raw high bytes (`0x80..=0xFF`), the per-byte kind
    /// chosen by the generator so one run can land on any of the three -
    /// exactly the three kinds part 5's own text names ("long runs of
    /// plain text, UTF-8 text, and high bytes"). Plain ASCII
    /// (`0x20..=0x7E`) and every byte of a UTF-8 encoding outside ASCII
    /// (always `>= 0x80`) can never equal `0x1B`; nor can a raw high
    /// byte, by construction.
    fn filler_bytes(rng: &mut Lcg, len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        while out.len() < len {
            match rng.range(0, 3) {
                0 => out.push(rng.range(0x20, 0x7F) as u8), // plain ASCII
                1 => {
                    // A codepoint outside ASCII, encoded as UTF-8: every
                    // byte of it is >= 0x80.
                    let codepoint = rng.range(0x00A0, 0x2000) as u32;
                    if let Some(ch) = char::from_u32(codepoint) {
                        let mut buf = [0u8; 4];
                        out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                    }
                }
                _ => out.push(rng.range(0x80, 0x100) as u8), // raw high byte
            }
        }
        out.truncate(len);
        out
    }

    /// Escape-bearing snippets the equivalence corpus plants inside
    /// filler: every one of the four recognised sequences (including an
    /// invalid/combined form of each), an unrecognised-but-complete CSI,
    /// each of the five string types (ST-terminated, and OSC's own bare
    /// `BEL`), a colon-refused mode-12 sequence, a raw high byte mid-CSI
    /// in each of the table's three groups
    /// (`Self::transition_csi`'s own doc), and several forms left
    /// incomplete at the snippet's own end (the "ends mid-sequence" and
    /// "ESC as the last byte" cases also get their own dedicated tests,
    /// below, with no filler after them at all).
    ///
    /// The last four snippets each carry **two** sequences, with plain
    /// text (or nothing at all) between them: every single-sequence
    /// snippet above only ever exercises `observe`'s own *first*
    /// `find_byte` search, which always starts at `i == 0` - where
    /// `i += relative` and a wrong `i = relative` are indistinguishable.
    /// Only a second, mid-buffer search (after the scan has returned to
    /// `ScanState::Ground` partway through the buffer) can tell those
    /// apart, and these four snippets, run through the same offset/split
    /// machinery below, are what actually exercises it.
    const EQUIVALENCE_SNIPPETS: &[&[u8]] = &[
        b"\x1b[2 q",                    // DECSCUSR steady
        b"\x1b[1 q",                    // DECSCUSR blinking
        b"\x1b[0 q",                    // DECSCUSR default (explicit 0)
        b"\x1b[ q",                     // DECSCUSR default (no params)
        b"\x1b[7 q",                    // DECSCUSR invalid single param
        b"\x1b[2;3 q",                  // DECSCUSR invalid, more than one param
        b"\x1b[?12h",                   // mode 12 set, alone
        b"\x1b[?12l",                   // mode 12 reset, alone
        b"\x1b[?25;12h",                // mode 12 set, combined
        b"\x1b[?12:25h",                // mode 12 set, colon-refused
        b"\x1bc",                       // RIS
        b"\x1b[!p",                     // DECSTR
        b"\x1b[5;10H",                  // unrecognised but complete CSI (cursor move)
        b"\x1b[2K",                     // unrecognised but complete CSI (erase line)
        b"\x1b]0;title\x1b\\",          // OSC, ST-terminated
        b"\x1b]0;bell\x07",             // OSC, bare-BEL-terminated
        b"\x1bP+q544e\x1b\\",           // DCS, ST-terminated
        b"\x1bX hi \x1b\\",             // SOS, ST-terminated
        b"\x1b^ pm \x1b\\",             // PM, ST-terminated
        b"\x1b_ apc \x1b\\",            // APC, ST-terminated
        b"\x1b[2\x9b?12h",              // raw high byte mid-CSI, group 2 (restarts a CSI)
        b"\x1b[2\x85 q",                // raw high byte mid-CSI, group 1 (aborts to ground)
        b"\x1b[2\xa0 q",                // raw high byte mid-CSI, group 3 (undisturbed)
        b"\x1b[1 qplain text\x1b[?12h", // two sequences, with a ground gap between them
        b"\x1b[1 q\x1b[?12l",           // two sequences, with no gap at all between them
        b"\x1b]0;x\x1b\\\x1b[2 q",      // a string, then a CSI, with no gap between them
        b"\x1b[?12hxyz\x1b[?12l",       // mode 12 set, then reset, with a ground gap
    ];

    /// Feeds the same `bytes`, split at `split`, to a fast-path watcher
    /// and to the `#[cfg(test)]`-only byte-at-a-time reference, each as
    /// two separate calls on the same watcher (so a sequence split
    /// across calls, including inside its own escape introducer, is
    /// exercised) - and asserts they land on the same recorded fact
    /// **and** the same internal `ScanState`. The state comparison is
    /// not redundant with the fact: two watchers could agree on the
    /// fact by coincidence (for example, both mid-way through an
    /// unresolved sequence that has not changed the fact yet) while
    /// disagreeing on where the fast path's own resume position left
    /// the scan - the state catches that, the fact alone would not.
    fn assert_fast_path_agrees_with_the_reference(bytes: &[u8], split: usize, context: &str) {
        let mut fast = CursorBlinkRequest::new();
        fast.observe(&bytes[..split]);
        fast.observe(&bytes[split..]);

        let mut reference = CursorBlinkRequest::new();
        reference.observe_byte_by_byte_reference(&bytes[..split]);
        reference.observe_byte_by_byte_reference(&bytes[split..]);

        assert_eq!(
            fast.fact, reference.fact,
            "{context}: fact disagrees at split {split} of {bytes:?}"
        );
        assert_eq!(
            fast.state, reference.state,
            "{context}: internal scan state disagrees at split {split} of {bytes:?}"
        );
    }

    /// The equivalence proof (part 5, required): every snippet above,
    /// planted at every offset `0..=16` relative to the eight-byte word
    /// `find_byte` scans in (covering the start, middle and end of a
    /// word, and a search spanning two words), inside a deterministic,
    /// seeded run of filler drawn from plain text, UTF-8 text and high
    /// bytes, fed whole and split at every byte boundary across two
    /// separate `observe` calls - the fast path and the byte-at-a-time
    /// reference must agree on every one.
    #[test]
    fn the_fast_path_agrees_with_a_byte_at_a_time_reference_over_a_seeded_corpus() {
        let mut rng = Lcg::new(0x5EED_BEEF_CAFE_1234);
        let mut cases = 0u64;
        for snippet in EQUIVALENCE_SNIPPETS {
            for prefix_len in 0..=16 {
                let mut bytes = filler_bytes(&mut rng, prefix_len);
                bytes.extend_from_slice(snippet);
                bytes.extend_from_slice(&filler_bytes(&mut rng, 5));

                let context = format!("snippet {snippet:?}, prefix_len {prefix_len}");
                for split in 0..=bytes.len() {
                    assert_fast_path_agrees_with_the_reference(&bytes, split, &context);
                    cases += 1;
                }
            }
        }
        assert!(
            cases > 1000,
            "the corpus must actually exercise a large number of cases, got {cases}"
        );
    }

    /// Long runs with no `ESC` anywhere - plain text, UTF-8 text, and
    /// high bytes alone - must agree too (and, combined with the step
    /// count tests below, are what proves the whole run is skipped in
    /// one step rather than merely "happens to agree").
    #[test]
    fn the_fast_path_agrees_with_the_reference_over_long_runs_with_no_escape_at_all() {
        let mut rng = Lcg::new(0xC0FF_EE15_F00D_BAAD);
        for len in [0, 1, 7, 8, 9, 15, 16, 17, 100] {
            let bytes = filler_bytes(&mut rng, len);
            for split in 0..=bytes.len() {
                assert_fast_path_agrees_with_the_reference(&bytes, split, "no-escape run");
            }
        }
    }

    /// The careful points named explicitly: an empty buffer, a buffer
    /// shorter than eight bytes, `ESC` as the last byte of a buffer, and
    /// a buffer that ends in the middle of a sequence - each fed with no
    /// filler after it at all, so the condition actually lands at the
    /// buffer's own end rather than being masked by a trailing byte.
    #[test]
    fn equivalence_holds_for_an_empty_buffer() {
        assert_fast_path_agrees_with_the_reference(b"", 0, "empty buffer");
    }

    #[test]
    fn equivalence_holds_for_a_buffer_shorter_than_eight_bytes() {
        let cases: &[&[u8]] = &[b"", b"\x1b", b"ab", b"\x1b[", b"\x1bc", b"1234567"];
        for bytes in cases {
            for split in 0..=bytes.len() {
                assert_fast_path_agrees_with_the_reference(
                    bytes,
                    split,
                    "buffer shorter than eight bytes",
                );
            }
        }
    }

    #[test]
    fn equivalence_holds_when_escape_is_the_last_byte_of_the_buffer() {
        let cases: &[&[u8]] = &[
            b"\x1b",
            b"hello\x1b",
            b"12345678\x1b",
            b"\x1b[2 q\x1b",
            b"\xa0\xa0\xa0\xa0\xa0\xa0\xa0\xa0\x1b",
        ];
        for bytes in cases {
            for split in 0..=bytes.len() {
                assert_fast_path_agrees_with_the_reference(
                    bytes,
                    split,
                    "ESC as the last byte of the buffer",
                );
            }
        }
    }

    #[test]
    fn equivalence_holds_when_the_buffer_ends_in_the_middle_of_a_sequence() {
        let cases: &[&[u8]] = &[
            b"\x1b[",
            b"\x1b[?12",
            b"\x1b]0;title",
            b"\x1b[2:",
            b"\x1b[2\x9b?12",
            b"plain text then \x1b[2;",
        ];
        for bytes in cases {
            for split in 0..=bytes.len() {
                assert_fast_path_agrees_with_the_reference(
                    bytes,
                    split,
                    "buffer ending mid-sequence",
                );
            }
        }
    }

    // Part 6: the `#[cfg(test)]`-only step-count counter, proving the
    // fast path is actually taken, with no clock anywhere.

    /// Zero, for a buffer of plain text with no `ESC` anywhere in it -
    /// the whole buffer is skipped by the search in one step, never
    /// stepped byte by byte at all.
    #[test]
    fn step_count_is_zero_for_a_plain_text_buffer_with_no_escape() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(
            b"the quick brown fox jumps over the lazy dog, again and again, with no escape \
              anywhere in it at all",
        );
        assert_eq!(
            watcher.bytes_stepped, 0,
            "a buffer with no ESC must never step observe_byte"
        );
    }

    /// Zero, for a buffer of UTF-8 text with no `ESC` anywhere in it.
    #[test]
    fn step_count_is_zero_for_a_utf8_text_buffer_with_no_escape() {
        let mut watcher = CursorBlinkRequest::new();
        let text = "héllo wörld — café — 日本語のテキストも、長めに、エスケープなしで";
        watcher.observe(text.as_bytes());
        assert_eq!(
            watcher.bytes_stepped, 0,
            "a UTF-8 buffer with no ESC must never step observe_byte"
        );
    }

    /// Zero, for a long run of raw high bytes (`0x80..=0xFF`) with no
    /// `ESC` anywhere in it either.
    #[test]
    fn step_count_is_zero_for_a_high_byte_buffer_with_no_escape() {
        let mut watcher = CursorBlinkRequest::new();
        let bytes: Vec<u8> = (0..200).map(|i| 0x80 + (i % 0x80) as u8).collect();
        watcher.observe(&bytes);
        assert_eq!(
            watcher.bytes_stepped, 0,
            "a high-byte buffer with no ESC must never step observe_byte"
        );
    }

    /// The bytes of each named sequence (`ESC` through the state
    /// machine's own return to `ScanState::Ground`), for escape-heavy
    /// input - exactly, with the plain text around each sequence
    /// contributing nothing to the count.
    fn escape_heavy_corpus() -> (Vec<u8>, usize) {
        let filler_a = b"plain text before ";
        let seq1 = b"\x1b[2 q";
        let filler_b = b" more plain text in between ";
        let seq2 = b"\x1b[?12h";
        let filler_c = b" trailing plain text";

        let mut bytes = Vec::new();
        bytes.extend_from_slice(filler_a);
        bytes.extend_from_slice(seq1);
        bytes.extend_from_slice(filler_b);
        bytes.extend_from_slice(seq2);
        bytes.extend_from_slice(filler_c);

        (bytes, seq1.len() + seq2.len())
    }

    #[test]
    fn step_count_is_exactly_the_escape_sequences_own_bytes_for_escape_heavy_input() {
        let (bytes, expected) = escape_heavy_corpus();
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(&bytes);
        assert_eq!(
            watcher.bytes_stepped, expected,
            "only the escape sequences' own bytes are stepped; the plain text around them \
             must contribute nothing to the count"
        );
    }

    /// The same totals, unchanged, when the identical buffer is fed
    /// split at arbitrary boundaries across separate `observe` calls.
    #[test]
    fn step_count_is_unchanged_when_the_same_buffer_is_split_at_arbitrary_boundaries() {
        let (bytes, expected) = escape_heavy_corpus();

        for split in 0..=bytes.len() {
            let mut watcher = CursorBlinkRequest::new();
            watcher.observe(&bytes[..split]);
            watcher.observe(&bytes[split..]);
            assert_eq!(
                watcher.bytes_stepped, expected,
                "step count must not depend on how the buffer was split, split at {split}"
            );
        }
    }

    // `the-cursor-animates-by-default/09-skipping-sequences-that-cannot-
    // matter`: the CSI lazy skip (`final_byte_may_dispatch`, the
    // lookahead in `observe`), its equivalence proof extended over
    // every final byte and shape (part 4), and the step-count's own
    // exact counts and bound under a split (part 5, amended
    // 2026-12-21).

    /// Every CSI final byte crossed with parameter/marker/intermediate
    /// shape (part 4, required): `0x40..=0x7E` (63 values) x {no
    /// params, one param, several params} x {no marker, the `?`
    /// marker} x {no intermediates, one, two} - 1134 complete CSI
    /// sequences, each `ESC [` through its own final byte. `;` is
    /// always the separator between parameters (`:` is a different,
    /// already-tested shape - `CsiState::saw_colon_separator`'s own
    /// doc), and `' '` (`0x20`) is always the intermediate byte - the
    /// per-byte machine only cares whether a byte falls in `0x20..=
    /// 0x2F`, never which one, so one representative value covers the
    /// range (`transition_csi`'s own `0x20..=0x2F` arm).
    fn all_final_byte_combinations() -> Vec<Vec<u8>> {
        let mut out = Vec::with_capacity(63 * 3 * 2 * 3);
        for final_byte in 0x40u8..=0x7E {
            for params in [&b""[..], &b"5"[..], &b"5;9"[..]] {
                for marker in [&b""[..], &b"?"[..]] {
                    for intermediates in [&b""[..], &b" "[..], &b"  "[..]] {
                        let mut seq = vec![0x1B, b'['];
                        seq.extend_from_slice(marker);
                        seq.extend_from_slice(params);
                        seq.extend_from_slice(intermediates);
                        seq.push(final_byte);
                        out.push(seq);
                    }
                }
            }
        }
        out
    }

    /// Part 4's own all-finals sweep: each of the 1134 combinations
    /// above, planted at every offset `0..=16` relative to the
    /// eight-byte word `find_byte` scans in, inside a deterministic,
    /// seeded run of filler, fed whole and split at every byte
    /// boundary. The fast path and the byte-at-a-time reference must
    /// agree on every one, on both the recorded fact and the internal
    /// scan state (`assert_fast_path_agrees_with_the_reference`'s own
    /// doc). This is the mechanical guard `final_byte_may_dispatch`'s
    /// own doc names: if `CsiState::resolve` ever gains a fifth
    /// dispatching arm this sweep does not also know about, some final
    /// byte in this range disagrees.
    #[test]
    fn the_fast_path_agrees_with_the_reference_over_every_csi_final_byte_and_shape() {
        let mut rng = Lcg::new(0xFEED_C0DE_1234_5678);
        let mut cases = 0u64;
        for seq in all_final_byte_combinations() {
            for prefix_len in 0..=16 {
                let mut bytes = filler_bytes(&mut rng, prefix_len);
                bytes.extend_from_slice(&seq);
                bytes.extend_from_slice(&filler_bytes(&mut rng, 3));

                let context = format!("final-byte sweep seq {seq:?}, prefix_len {prefix_len}");
                for split in 0..=bytes.len() {
                    assert_fast_path_agrees_with_the_reference(&bytes, split, &context);
                    cases += 1;
                }
            }
        }
        assert!(
            cases > 100_000,
            "the final-byte sweep must actually exercise a large number of cases, got {cases}"
        );
    }

    /// Each kind of byte the per-byte machine treats differently inside
    /// a CSI body (part 4's own list): `ESC`, `CAN`, `SUB`, an ordinary
    /// C0 control, `DEL`, one byte from each of the `0x80..=0x9F`
    /// partition's own two groups (`transition_csi`'s own doc: group 1
    /// lands in `Ground`, group 2 in a different live state), `0x9B` on
    /// its own (the one byte of group 2 genuinely distinguishable from
    /// the rest - `byte_0x9a_aborts_to_ground_while_0x9b_restarts_a_
    /// fresh_csi`, above), and one byte from `0xA0..=0xFF` (no row in
    /// the real table at all, scanning continues undisturbed).
    const INTERRUPTING_BYTES: [u8; 9] = [
        0x1B, // ESC
        0x18, // CAN
        0x1A, // SUB
        0x05, // an ordinary C0 control
        0x7F, // DEL
        0x85, // 0x80..=0x9F group 1: ends the CSI, lands in Ground
        0x90, // 0x80..=0x9F group 2 (not 0x9B): lands in a string-skip state
        0x9B, // 0x80..=0x9F group 2's own 0x9B: restarts a fresh CSI
        0xA0, // 0xA0..=0xFF: no row in the table, undisturbed
    ];

    /// Each interrupting byte above, planted at four positions around a
    /// base skippable CSI sequence (`?12;34 ` through the final `M`,
    /// `0x4D` - outside `{q, h, l, p}`), covering both before and after
    /// the point the lookahead would otherwise have reached a final
    /// byte (part 4's own requirement): right after `[` (interrupting
    /// the scan at its very first byte - "before"), in the middle of
    /// the parameter run ("before"), in the final's own place, so the
    /// byte the lookahead's scan stops at is the interrupting byte
    /// itself rather than `M` (exactly "the point... a final byte" -
    /// "at/after" in the sense that nothing of the original final
    /// survives), and right after the complete, already-dispatched
    /// sequence ("after" the point a real final was in fact reached).
    fn interrupting_byte_snippets() -> Vec<Vec<u8>> {
        let mut out = Vec::with_capacity(INTERRUPTING_BYTES.len() * 4);
        for &byte in &INTERRUPTING_BYTES {
            out.push(vec![
                0x1B, b'[', byte, b'?', b'1', b'2', b';', b'3', b'4', b' ', b'M',
            ]); // right after `[`
            out.push(vec![
                0x1B, b'[', b'?', b'1', b'2', byte, b';', b'3', b'4', b' ', b'M',
            ]); // mid-parameter-run
            out.push(vec![
                0x1B, b'[', b'?', b'1', b'2', b';', b'3', b'4', b' ', byte,
            ]); // replaces the final itself
            out.push(vec![
                0x1B, b'[', b'?', b'1', b'2', b';', b'3', b'4', b' ', b'M', byte,
            ]); // right after the complete sequence
        }
        out
    }

    /// Part 4's own interrupting-byte coverage: each snippet above, at
    /// every word-boundary offset and every split position - a
    /// sequence that would have been skippable except for an
    /// interrupting byte must fall back correctly, not merely happen
    /// to agree by luck (part 4's own wording).
    #[test]
    fn the_fast_path_agrees_with_the_reference_for_every_kind_of_interrupting_byte() {
        let mut rng = Lcg::new(0x1057_B17E_5EED_0002);
        let mut cases = 0u64;
        for seq in interrupting_byte_snippets() {
            for prefix_len in 0..=16 {
                let mut bytes = filler_bytes(&mut rng, prefix_len);
                bytes.extend_from_slice(&seq);
                bytes.extend_from_slice(&filler_bytes(&mut rng, 3));

                let context = format!("interrupting-byte seq {seq:?}, prefix_len {prefix_len}");
                for split in 0..=bytes.len() {
                    assert_fast_path_agrees_with_the_reference(&bytes, split, &context);
                    cases += 1;
                }
            }
        }
        assert!(
            cases > 1000,
            "the interrupting-byte corpus must actually exercise a large number of cases, got \
             {cases}"
        );
    }

    // Part 5 (amended 2026-12-21): exact step counts fed whole, the
    // general shape, and the bound under a split for a skippable
    // stream.

    /// The task's own first hand-worked example: three colour-change
    /// sequences, each ending `m`, interleaved with one printable byte
    /// each. Each sequence costs exactly 2 (`ESC`, then `[`, both
    /// already stepped by the time the lookahead runs); the lookahead
    /// consumes `31m`/`32m`/`0m` in one step apiece, for `0` further
    /// steps per sequence, and the printable bytes cost `0` as they
    /// already do today.
    #[test]
    fn step_count_is_6_for_three_colour_change_sequences_fed_whole() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[31mX\x1b[32mY\x1b[0mZ");
        assert_eq!(watcher.bytes_stepped, 6);
    }

    /// The task's own second hand-worked example: two cursor-addressing
    /// sequences, each ending `H` (`0x48`, not `b'h'` `0x68` - outside
    /// `{q, h, l, p}`), interleaved with three printable bytes each.
    /// Each sequence costs exactly 2, the same as the colour example
    /// above, and `abc`/`def` cost `0`.
    #[test]
    fn step_count_is_4_for_two_cursor_addressing_sequences_fed_whole() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[1;1Habc\x1b[2;1Hdef");
        assert_eq!(watcher.bytes_stepped, 4);
    }

    /// The task's own third hand-worked example: a DECSCUSR steady
    /// sequence, an acted-on sequence. The lookahead's loop scans `2`,
    /// ` ` (both in `0x20`-`0x3F`) and stops at `q` (outside the
    /// range); `q` is a final `final_byte_may_dispatch` returns `true`
    /// for, so nothing is consumed by the skip and the per-byte machine
    /// steps `2`, ` `, `q` in the ordinary way, on top of the `ESC` and
    /// `[` already stepped - the sequence's own full length.
    #[test]
    fn step_count_is_5_for_a_decscusr_steady_sequence_fed_whole() {
        let mut watcher = CursorBlinkRequest::new();
        watcher.observe(b"\x1b[2 q");
        assert_eq!(watcher.bytes_stepped, 5);
    }

    /// The general shape behind the first two hand-worked examples: any
    /// final `final_byte_may_dispatch` returns `false` for costs
    /// exactly 2 when the whole sequence is fed in one call, regardless
    /// of how many parameters or intermediates its body carries.
    #[test]
    fn every_skippable_final_steps_exactly_2_per_sequence_fed_whole() {
        for final_byte in 0x40u8..=0x7E {
            if final_byte_may_dispatch(final_byte) {
                continue;
            }
            let mut bytes = vec![0x1B, b'[', b'?', b'1', b'2', b';', b'3', b'4', b' ', b' '];
            bytes.push(final_byte);
            let mut watcher = CursorBlinkRequest::new();
            watcher.observe(&bytes);
            assert_eq!(
                watcher.bytes_stepped, 2,
                "final byte {final_byte:#04x} must cost exactly 2 (ESC, then `[`) regardless of \
                 parameters or intermediates, bytes: {bytes:?}"
            );
        }
    }

    /// The general shape behind the third hand-worked example, and
    /// claim 4 of the "Amended 2026-12-21" section: a stream of only
    /// the four sequences the watcher acts on steps its own full
    /// length, and that total does not change under any split - every
    /// byte is stepped either way.
    #[test]
    fn the_acted_on_stream_steps_its_own_full_length_unchanged_by_any_split() {
        let bytes: &[u8] = b"\x1b[2 q\x1b[?12h\x1b[!p\x1b[?12l";
        let whole_len = bytes.len();
        for split in 0..=bytes.len() {
            let mut watcher = CursorBlinkRequest::new();
            watcher.observe(&bytes[..split]);
            watcher.observe(&bytes[split..]);
            assert_eq!(
                watcher.bytes_stepped, whole_len,
                "a stream of only sequences the watcher acts on must step its own full length \
                 regardless of split, split at {split}"
            );
        }
    }

    /// The "Amended 2026-12-21" section's own required exact assertion:
    /// `b"\x1b[31m"` split right after the `3`. The first call steps
    /// `ESC` and `[` (2), then the lookahead scans `3` and finds the
    /// buffer ends inside the range - "the buffer ended before any byte
    /// left the range" (part 3) - so it falls back and steps `3` (3);
    /// the second call's carried state (`param_acc == 3`, `phase ==
    /// CsiPhase::Param`) is not `CsiState::default()`, so the lookahead
    /// does not run at all, and the per-byte machine steps `1` and `m`
    /// (5 total) - the whole-buffer count of `2` plus `31m`'s own 3
    /// body bytes.
    #[test]
    fn a_skippable_sequence_split_right_after_its_first_digit_costs_the_whole_buffer_count_plus_its_own_body()
     {
        let bytes: &[u8] = b"\x1b[31m";

        let mut whole = CursorBlinkRequest::new();
        whole.observe(bytes);
        assert_eq!(whole.bytes_stepped, 2, "the whole buffer costs exactly 2");

        let mut split = CursorBlinkRequest::new();
        split.observe(&bytes[..3]); // "\x1b[3"
        split.observe(&bytes[3..]); // "1m"
        assert_eq!(
            split.bytes_stepped, 5,
            "split after the `3`: the whole-buffer count of 2, plus `31m`'s own 3 body bytes"
        );
    }

    /// Claim 3 of the "Amended 2026-12-21" section, over every split
    /// position of the three-colour-sequence example: the step count
    /// is never less than the whole-buffer count, never more than the
    /// whole-buffer count plus the body bytes (the byte after `ESC [`
    /// through the final, inclusive) of whichever single sequence the
    /// split falls inside, and equal to the whole-buffer count exactly
    /// on every split that falls on a sequence boundary. A split lands
    /// strictly inside a sequence's own body only once at least one
    /// parameter byte has already been stepped in the call that ends
    /// there - `start + 2` is the index right after `ESC [` itself, so
    /// a split at or before it always lands with a still-default
    /// `CsiState` carried forward, costing nothing extra.
    #[test]
    fn the_step_count_for_a_skippable_only_stream_is_bounded_under_every_split() {
        let bytes: &[u8] = b"\x1b[31mX\x1b[32mY\x1b[0mZ";
        let whole_count = {
            let mut w = CursorBlinkRequest::new();
            w.observe(bytes);
            w.bytes_stepped
        };
        assert_eq!(whole_count, 6);

        // Each sequence's own `[start, end)` span in `bytes` and its
        // own body byte count (the byte after `ESC [` through the
        // final, inclusive).
        let sequences: [(usize, usize, usize); 3] = [
            (0, 5, 3),   // "\x1b[31m": body "31m"
            (6, 11, 3),  // "\x1b[32m": body "32m"
            (12, 16, 2), // "\x1b[0m": body "0m"
        ];

        for split in 0..=bytes.len() {
            let mut watcher = CursorBlinkRequest::new();
            watcher.observe(&bytes[..split]);
            watcher.observe(&bytes[split..]);
            let count = watcher.bytes_stepped;

            assert!(
                count >= whole_count,
                "split at {split} must never cost less than the whole-buffer count \
                 {whole_count}, got {count}"
            );

            let inside = sequences
                .iter()
                .find(|&&(start, end, _)| split > start + 2 && split < end);

            match inside {
                Some(&(_, _, body_len)) => {
                    let bound = whole_count + body_len;
                    assert!(
                        count <= bound,
                        "split at {split} must cost at most {bound} (whole-buffer \
                         {whole_count} plus that sequence's own {body_len} body bytes), got \
                         {count}"
                    );
                }
                None => {
                    assert_eq!(
                        count, whole_count,
                        "split at {split}, on a sequence boundary, must cost exactly the \
                         whole-buffer count {whole_count}, got {count}"
                    );
                }
            }
        }
    }
}
