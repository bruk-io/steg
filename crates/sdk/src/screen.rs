//! The shapes a client draws a terminal's screen from.
//!
//! doc-16 R105's named exception: the terminal engine and the behaviour
//! that reads it stay in the kernel, but what it holds and what a client
//! draws from are different shapes, and this module is the second one
//! (decision-2 section 3, doc-9 R14).
//!
//! TASK-1.47 puts these on the wire (this module's own doc used to say
//! "whichever task" - this is it, R106): every shape an attachment's own
//! stream carries (the snapshot, and the updates that follow it) derives
//! `serde`, already allowed in this crate for exactly this (`boundaries.
//! toml`'s `[steg-sdk]`). `RowId`/`Page` now derive it too (TASK-1.115,
//! `pane.page`'s own wire shape).

use serde::{Deserialize, Serialize};

use crate::layout::Size;

/// A resolved 24-bit colour.
///
/// Always resolved: the server resolves a cell's palette index, or its
/// default colour, before it reaches here, so a client never holds a
/// palette (decision-2 section 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgb {
    /// Red component.
    pub r: u8,
    /// Green component.
    pub g: u8,
    /// Blue component.
    pub b: u8,
}

/// The underline styles a cell can carry (decision-2 section 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Underline {
    /// No underline.
    None,
    /// A single line.
    Single,
    /// Two lines.
    Double,
    /// A wavy line.
    Curly,
    /// A dotted line.
    Dotted,
    /// A dashed line.
    Dashed,
}

/// Whether a cell is a wide character, the spacer after one, or neither
/// (decision-2 section 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Wide {
    /// Not a wide character; this cell is one column wide.
    Narrow,
    /// A wide character; this cell and the next are its two columns.
    Wide,
    /// The second column of the wide character before this one. Carries
    /// no text of its own and is never drawn.
    SpacerTail,
    /// A filler cell at the end of a soft-wrapped line, left by a wide
    /// character that did not fit.
    SpacerHead,
}

/// The visual attributes shared by every cell in one [`Run`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellStyle {
    /// The resolved foreground colour, or `None` for the default.
    pub fg: Option<Rgb>,
    /// The resolved background colour, or `None` for the default.
    pub bg: Option<Rgb>,
    /// Bold.
    pub bold: bool,
    /// Italic.
    pub italic: bool,
    /// Faint (reduced intensity).
    pub faint: bool,
    /// Blinking.
    pub blink: bool,
    /// Foreground and background swapped.
    pub inverse: bool,
    /// Invisible (text hidden, cell still occupies its column).
    pub invisible: bool,
    /// Struck through.
    pub strikethrough: bool,
    /// A line above the text.
    pub overline: bool,
    /// The underline style, if any.
    pub underline: Underline,
    /// The underline's own colour, or `None` to use the foreground.
    pub underline_colour: Option<Rgb>,
    /// Whether this cell is a wide character or one of its spacers.
    pub wide: Wide,
    /// Whether this cell is part of a hyperlink (doc-9 R116).
    ///
    /// Presence only: a link's address is asked for by cell, not carried
    /// here, and two adjacent links are not told apart by this flag alone.
    pub link: bool,
}

/// One run of cells sharing the same [`CellStyle`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    /// The run's text, one grapheme cluster per cell it covers (fewer
    /// characters than cells when it covers a wide character, since the
    /// wide character's spacer carries no text of its own).
    pub text: String,
    /// The style shared by every cell this run covers.
    pub style: CellStyle,
}

/// One screen row, as the attribute runs that make it up (decision-2
/// section 3: "a row is attribute runs ..., not a cell array").
pub type Row = Vec<Run>;

/// The cursor's visual shape (decision-2 section 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CursorShape {
    /// A thin vertical bar.
    Bar,
    /// A filled block.
    Block,
    /// A line under the cell.
    Underline,
    /// An outlined, unfilled block.
    BlockHollow,
}

/// Where the cursor is, and how it should be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    /// Column, zero-indexed.
    pub x: u16,
    /// Row, zero-indexed.
    pub y: u16,
    /// Whether the cursor is visible at all.
    pub visible: bool,
    /// Whether the cursor should blink.
    pub blinking: bool,
    /// The cursor's shape.
    pub shape: CursorShape,
}

/// Which mouse events a pane's program has asked to be told about (R4, R5;
/// DEC private modes 1000/1002/1003).
///
/// Mode 9 (X10, the oldest and least capable) is deliberately left out of
/// this cut's own enum: no program R12 names (vim, tmux, htop, less) ever
/// asks for only X10 on its own terminfo-driven `smkx`-class entry into
/// mouse mode (confirmed against `infocmp`'s own capabilities for each, the
/// same way R10's module doc confirms `smkx`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseTracking {
    /// Mode 1000: a button press or release only.
    Normal,
    /// Mode 1002: [`Normal`](MouseTracking::Normal), plus movement while a
    /// button is held.
    Button,
    /// Mode 1003: every movement, button held or not.
    Any,
}

/// How a mouse report a pane's program asked for is encoded on the wire
/// back to it (R4, R5; DEC private modes 1005/1006/1015).
///
/// Mode 1016 (SGR-pixels) is deliberately left out, for the same reason
/// [`MouseTracking`] leaves out X10: no named program asks for only it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseFormat {
    /// The original byte-encoded format, limited to coordinates below 223.
    Normal,
    /// Mode 1005: coordinates encoded as UTF-8.
    Utf8,
    /// Mode 1006: coordinates encoded as decimal text (SGR), with no
    /// coordinate limit.
    Sgr,
    /// Mode 1015: urxvt's own decimal-text encoding.
    Urxvt,
}

/// A pane's program's mouse-reporting mode: which events it asked to be
/// told about, and in which format (R4, R5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseMode {
    /// Which events are reported.
    pub tracking: MouseTracking,
    /// How each report is encoded.
    pub format: MouseFormat,
}

/// A terminal's screen: every row, the cursor, and the terminal's size (AC
/// #1; decision-2 section 3: "Snapshot, as plain data... sequence number,
/// size, the screen as rows... the cursor" - `size` closes a field
/// decision-2 already specified that TASK-1.47 left out; TASK-1.114 is the
/// one that reads and reports it, since no caller declared one before it).
///
/// A changed size reaches a client only through a `Screen`, never a bare
/// field on [`ScreenUpdate::Delta`] (TASK-1.114; doc-14's own Size section
/// now specifies this - a size change on an attachment whose own
/// last-told size is stale is delivered as a fresh `Full`, which already
/// carries the current size by construction, never as a bare field on
/// `Delta`: see `crates/server/src/pane.rs`'s own `Attachment::
/// last_told_size` for the mechanism, and the review finding recorded on
/// TASK-1.114's own notes for why - whether a *given attachment* has
/// already been told the current size is attachment-local state the
/// kernel has no way to see, so the kernel cannot decide, call by call,
/// whether a `size` field on `Delta` would be `Some` or `None` for any one
/// caller sharing this terminal's single `changes_since`). Attaching
/// always reads a fresh `Screen` already, so no caller is ever left
/// without a size at all.
///
/// Also carries the four input-mode facts R4 names (doc-16 R105): a
/// pane's program can turn any of these on or off at any time, with no
/// cell changing under it, so each is its own field rather than something
/// read back out of the cells or the cursor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screen {
    /// The screen's rows, top to bottom.
    pub rows: Vec<Row>,
    /// The cursor.
    pub cursor: Cursor,
    /// The terminal's size in whole cells, read fresh at the moment this
    /// `Screen` was built (doc-14: "the snapshot already carries a size").
    pub size: Size,
    /// The pane's program's mouse-reporting mode, or `None` when it has
    /// not turned one on (R4, R5).
    pub mouse: Option<MouseMode>,
    /// Whether the pane's program has bracketed paste on (R4, R11).
    pub bracketed_paste: bool,
    /// Whether the pane's program has application cursor keys on (R4, R10;
    /// DECCKM).
    pub application_cursor_keys: bool,
    /// Whether the alternate screen is the one currently active (R4).
    pub alternate_screen: bool,
}

/// `pane.attach`'s own reply (decision-2 section 3; TASK-1.46's
/// `Returns::Nested`/`Method.follows`): the new stream's id, and the
/// pane's screen at the moment of attaching. `stream` is the field
/// `Follows::Attachment::stream_id_field` names - a generated client
/// reads it to know which stream the updates that follow arrive on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneAttached {
    /// The attachment's own stream id, handed out by this reply (decision-2
    /// section 3: "every other stream id belongs to one attachment, and
    /// the server hands it out in the attach result").
    pub stream: u32,
    /// The pane's screen at the exact moment this attachment was
    /// registered - the point the updates that follow resume from.
    pub snapshot: Screen,
}

/// The absolute identity of a row: assigned once, by the server, and never
/// reused for different content within its [`epoch`](RowId::epoch)
/// (doc-9 R15; decision-2 section 3, "scrollback rows need absolute
/// identity, not a window position").
///
/// Scoped to an epoch because a primary-screen resize that changes the
/// column count reflows every row: this can inflate the row count with
/// nothing lost, or prune rows outright, and there is no way to tell the
/// two apart from outside the engine (a row-count-only resize does
/// neither - it only moves rows between scrollback and the active area).
/// So a column-count change ends the current epoch rather than trying to
/// map an old id onto its new position: every id from an earlier epoch is
/// answered as gone (`Page::rows` empty), never silently resolved to
/// different content.
///
/// Ordered by `epoch` first, then `offset`, so a later epoch always
/// compares greater regardless of its own offsets, and within one epoch a
/// caller can tell whether one id is ahead of or behind another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RowId {
    /// Which identity epoch this id belongs to.
    pub epoch: u64,
    /// This row's position within its epoch: strictly greater than every
    /// id already retired from the same epoch, and never reused for
    /// different content.
    pub offset: u64,
}

/// Why a pane ended, carried by [`ScreenUpdate::Ended`] (doc-14, "The end
/// of a pane, on its stream").
///
/// A forced close's own real exit code (`SIGHUP`/`SIGKILL`) is not carried
/// under [`Closed`](EndReason::Closed): once the pane is gone from the
/// tree, the signal that ended its program is the server's own
/// implementation detail, not the fact worth telling a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EndReason {
    /// The program ended on its own, with nothing closing the pane around
    /// it.
    ProgramExited {
        /// The program's own exit code.
        exit_code: i32,
    },
    /// The pane itself was closed.
    Closed,
}

/// The rows that changed since a point a caller held, or a whole screen
/// when that point can no longer be served from (AC #4).
///
/// "The given point" is the `seq` a previous [`ScreenUpdate::Delta`] or
/// [`ScreenUpdate::Full`] carried: a caller holds it and hands it back on
/// its next call. There is exactly one current point per terminal, not
/// one per caller (decision-2 section 6's back-pressure rule, "a client
/// that falls behind gets one fresh screen-sized snapshot," holds for
/// every caller but the single most recent one to be served).
///
/// Named `ScreenUpdate`, not `Update` (TASK-1.47's own rename, before this
/// type ever crossed the wire): `of` (`Returns::Nested`) is a bare type
/// name with no module path in front of it in `api show`'s own output, and
/// doc-14 already uses the plain word "update" for layout/session/tab
/// changes elsewhere in the API - a name that reads unambiguously there
/// costs nothing here, since nothing outside this crate names the old one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenUpdate {
    /// The point given was already current, and nothing has changed since.
    Unchanged,
    /// The rows that changed, each by its position from the top of the
    /// screen (not a [`RowId`]: only scrollback and screen paging are
    /// addressed that way - a live update is always the current screen,
    /// so a plain position is enough and matches what a client already
    /// holds from its last snapshot or delta).
    Delta {
        /// Each changed row, by its position from the top of the screen.
        rows: Vec<(u16, Row)>,
        /// The cursor, read on every call.
        cursor: Cursor,
        /// The pane's program's mouse-reporting mode, read on every call
        /// the same way `cursor` is (R4, R5): a mode can flip with no cell
        /// changing under it, so a `Delta` with no field of its own would
        /// leave a client's copy stale the moment that happens.
        mouse: Option<MouseMode>,
        /// Whether the pane's program has bracketed paste on, read on
        /// every call the same way `cursor` is (R4, R11).
        bracketed_paste: bool,
        /// Whether the pane's program has application cursor keys on, read
        /// on every call the same way `cursor` is (R4, R10; DECCKM).
        application_cursor_keys: bool,
        /// Whether the alternate screen is the one currently active, read
        /// on every call the same way `cursor` is (R4).
        alternate_screen: bool,
        /// The point to hold and give back on the next call.
        seq: u64,
    },
    /// The point given was `None`, stale, or belonged to a caller other
    /// than the one most recently served: the whole screen, and the point
    /// to hold from here.
    Full {
        /// The whole screen.
        screen: Screen,
        /// The point to hold and give back on the next call.
        seq: u64,
    },
    /// The pane has ended: nothing more will ever follow on this stream
    /// (TASK-1.128; doc-14, "The end of a pane, on its stream"). Sent
    /// once, after any update still owed, and the stream is then closed
    /// on both sides - a client decoding this is expected to stop reading
    /// it as a terminal, not merely apply it as a no-op update.
    Ended {
        /// Why the pane ended.
        reason: EndReason,
    },
}

/// The most rows a `pane.page` *request* may ask for (this task's own
/// review finding: an earlier cut left `rows` unbounded on the wire).
/// This is a request-size limit, not what keeps a reply under the wire's
/// frame cap - a [`Page`]'s rows are the same `Vec<Run>` shape [`Screen`]
/// carries, a full [`CellStyle`] per run, not `pane.capture`'s plain
/// text, and nothing bounds a pane's own width (a client can declare a
/// tab up to `u16::MAX` columns wide, `tab.declare-size`), so even a
/// request within this bound can still build a reply over the cap. The
/// byte budget a reply is actually trimmed to before it is sent
/// (`PAGE_REPLY_BUDGET`, `crates/server/src/runtime/input.rs`) is what
/// guarantees that; this constant only keeps one request from asking for
/// an unreasonable row count in the first place, the same way a bound
/// elsewhere in this API keeps a request sane without being the thing
/// that proves a reply fits.
///
/// Arithmetic, for why 128 specifically: one run, with every `CellStyle`
/// field populated (`fg` and `bg` both `Some`, every boolean `true`,
/// `underline_colour` `Some`, and a multi-codepoint grapheme cluster
/// such as a four-person family emoji in `text`) serialises, as plain
/// JSON, to 322 bytes (measured, and confirmed independently on this
/// pull request's own re-review). At `MAX_PAGE_ROWS` (128) rows, that
/// worst case crosses [`crate::MAX_PAYLOAD`] at about 203 columns
/// (`8_388_603 / 128 / 322 ≈ 203.7`) - which is exactly the scenario
/// `PAGE_REPLY_BUDGET`'s own trim exists to catch, not a case this
/// constant closes on its own. 128 is the smallest round number at or
/// above the largest `rows` this crate's own functional tests already
/// ask for (100), which is the actual reason for the number: a client
/// asking for noticeably more than a screenful of scrollback at once is
/// better served by asking again than by one request trying to carry an
/// unbounded amount, however that request's own reply then gets kept
/// under the cap.
pub const MAX_PAGE_ROWS: u16 = 128;

/// A page of rows fetched by absolute identity (AC #2, #3; decision-2
/// section 3's "a page request says which rows it wants and the answer
/// says which rows it got").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    /// The rows this page actually holds, each with its own id.
    ///
    /// Empty means every row asked for is gone - already pruned, or from
    /// an epoch that has since ended - never a short page padded with
    /// substitutes, and never an error: asking for rows that are gone
    /// answers that they are gone.
    ///
    /// A page that is *not* empty can still hold fewer rows than were
    /// asked for, while more exist right after the last one returned
    /// (this task's own re-review finding): the server trims a reply
    /// that would otherwise be too large to send over the wire,
    /// dropping rows from the end furthest from the row asked to start
    /// at, so what is kept is always a contiguous run beginning there,
    /// never a hole in the middle and never the wrong end. Only an
    /// empty page means nothing is there; a short, non-empty one means
    /// "ask again". To continue, take the last row actually returned -
    /// its own [`RowId`] is right there, carried alongside it - and ask
    /// again from the same `epoch` at `offset + 1`; keep doing that
    /// until a reply comes back empty, which is the only signal that
    /// there is truly nothing more.
    pub rows: Vec<(RowId, Row)>,
}

#[cfg(test)]
mod tests {
    use super::{
        CellStyle, Cursor, CursorShape, EndReason, MouseFormat, MouseMode, MouseTracking, Page,
        PaneAttached, Rgb, RowId, Run, Screen, ScreenUpdate, Underline, Wide,
    };
    use crate::layout::Size;

    fn round_trips<T>(value: &T)
    where
        T: serde::Serialize + for<'de> serde::Deserialize<'de> + PartialEq + std::fmt::Debug,
    {
        let json = serde_json::to_vec(value).expect("this task's own shapes always serialise");
        let back: T = serde_json::from_slice(&json)
            .expect("what this task's own shapes serialise always deserialises back");
        assert_eq!(&back, value, "round trip through JSON changed the value");
    }

    /// Exercises every field and every `CellStyle`-adjacent variant at
    /// once, so a forgotten `#[derive(Serialize, Deserialize)]` on a
    /// nested type fails this test rather than silently serialising as
    /// `null` or being skipped by a narrower test that never reaches it.
    fn every_underline_and_wide_style() -> Vec<CellStyle> {
        let mut styles = Vec::new();
        for underline in [
            Underline::None,
            Underline::Single,
            Underline::Double,
            Underline::Curly,
            Underline::Dotted,
            Underline::Dashed,
        ] {
            for wide in [Wide::Narrow, Wide::Wide, Wide::SpacerTail, Wide::SpacerHead] {
                for (fg, bg, underline_colour) in [
                    (None, None, None),
                    (
                        Some(Rgb { r: 1, g: 2, b: 3 }),
                        Some(Rgb { r: 4, g: 5, b: 6 }),
                        Some(Rgb { r: 7, g: 8, b: 9 }),
                    ),
                ] {
                    styles.push(CellStyle {
                        fg,
                        bg,
                        bold: true,
                        italic: false,
                        faint: true,
                        blink: false,
                        inverse: true,
                        invisible: false,
                        strikethrough: true,
                        overline: false,
                        underline,
                        underline_colour,
                        wide,
                        link: true,
                    });
                }
            }
        }
        styles
    }

    #[test]
    fn every_cell_style_combination_round_trips() {
        for style in every_underline_and_wide_style() {
            round_trips(&style);
        }
    }

    fn sample_screen() -> Screen {
        Screen {
            rows: every_underline_and_wide_style()
                .into_iter()
                .map(|style| {
                    vec![Run {
                        text: "x".to_string(),
                        style,
                    }]
                })
                .collect(),
            cursor: Cursor {
                x: 3,
                y: 5,
                visible: true,
                blinking: false,
                shape: CursorShape::BlockHollow,
            },
            size: Size::new(80, 24),
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys: false,
            alternate_screen: false,
        }
    }

    #[test]
    fn a_screen_with_every_cell_style_round_trips() {
        round_trips(&sample_screen());
    }

    #[test]
    fn every_cursor_shape_round_trips() {
        for shape in [
            CursorShape::Bar,
            CursorShape::Block,
            CursorShape::Underline,
            CursorShape::BlockHollow,
        ] {
            round_trips(&Cursor {
                x: 0,
                y: 0,
                visible: true,
                blinking: true,
                shape,
            });
        }
    }

    #[test]
    fn screen_update_unchanged_round_trips() {
        round_trips(&ScreenUpdate::Unchanged);
    }

    #[test]
    fn screen_update_delta_round_trips() {
        round_trips(&ScreenUpdate::Delta {
            rows: vec![(0, sample_screen().rows[0].clone()), (2, vec![])],
            cursor: sample_screen().cursor,
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys: false,
            alternate_screen: false,
            seq: 42,
        });
    }

    /// `RowId` and `Page` both just gained `Serialize`/`Deserialize` (this
    /// task's own job) - exercises both derives at once, since `Page::
    /// rows` is `Vec<(RowId, Row)>`: a non-empty page, several rows,
    /// several distinct `RowId`s (different `offset`s, and one from a
    /// different `epoch`, so neither field round-tripping by coincidence
    /// of both sides defaulting to the same value would pass unnoticed).
    #[test]
    fn a_page_with_several_rows_from_different_epochs_round_trips() {
        round_trips(&Page {
            rows: vec![
                (
                    RowId {
                        epoch: 0,
                        offset: 1,
                    },
                    vec![Run {
                        text: "a".to_string(),
                        style: every_underline_and_wide_style()[0].clone(),
                    }],
                ),
                (
                    RowId {
                        epoch: 0,
                        offset: 2,
                    },
                    vec![],
                ),
                (
                    RowId {
                        epoch: 1,
                        offset: 0,
                    },
                    vec![Run {
                        text: "b".to_string(),
                        style: every_underline_and_wide_style()[1].clone(),
                    }],
                ),
            ],
        });
    }

    /// `Page::rows` empty is a real, meaningful value (every row asked for
    /// is gone - the module's own doc), not a placeholder, so it gets its
    /// own round trip rather than being left to `serde`'s default handling
    /// of an empty `Vec`.
    #[test]
    fn a_page_with_every_row_gone_round_trips() {
        round_trips(&Page { rows: Vec::new() });
    }

    /// Exercises every `MouseTracking` variant, so a forgotten
    /// `#[derive(Serialize, Deserialize)]` fails here rather than only
    /// being skipped by a narrower test that never reaches it (the same
    /// reason `every_underline_and_wide_style`, above, exists).
    #[test]
    fn every_mouse_tracking_variant_round_trips() {
        for tracking in [
            MouseTracking::Normal,
            MouseTracking::Button,
            MouseTracking::Any,
        ] {
            round_trips(&tracking);
        }
    }

    /// Exercises every `MouseFormat` variant, for the same reason
    /// `every_mouse_tracking_variant_round_trips` does.
    #[test]
    fn every_mouse_format_variant_round_trips() {
        for format in [
            MouseFormat::Normal,
            MouseFormat::Utf8,
            MouseFormat::Sgr,
            MouseFormat::Urxvt,
        ] {
            round_trips(&format);
        }
    }

    /// Every `MouseTracking` crossed with every `MouseFormat`, so a
    /// `MouseMode` that only round-trips for one particular pairing (the
    /// kind of bug a derive on the outer struct alone would not catch)
    /// fails here.
    #[test]
    fn every_mouse_mode_combination_round_trips() {
        for tracking in [
            MouseTracking::Normal,
            MouseTracking::Button,
            MouseTracking::Any,
        ] {
            for format in [
                MouseFormat::Normal,
                MouseFormat::Utf8,
                MouseFormat::Sgr,
                MouseFormat::Urxvt,
            ] {
                round_trips(&MouseMode { tracking, format });
            }
        }
    }

    /// `a_screen_with_every_cell_style_round_trips` only ever sees the four
    /// input-mode facts at their off value (`sample_screen`'s own
    /// default) - this is the same `Screen`, but with every one of them
    /// turned on, so a field that happens to round-trip correctly only
    /// when `false`/`None` (the common bug for a newly added `bool` whose
    /// `Deserialize` impl is otherwise untested at `true`) fails here.
    #[test]
    fn a_screen_with_every_input_mode_fact_on_round_trips() {
        round_trips(&Screen {
            mouse: Some(MouseMode {
                tracking: MouseTracking::Any,
                format: MouseFormat::Sgr,
            }),
            bracketed_paste: true,
            application_cursor_keys: true,
            alternate_screen: true,
            ..sample_screen()
        });
    }

    /// The `Delta` sibling of `a_screen_with_every_input_mode_fact_on_round_trips`:
    /// `Delta` carries its own copies of the four fields (module doc,
    /// "not only to `Full`"), so this is its own test, not implied by the
    /// `Screen`-level one above.
    #[test]
    fn screen_update_delta_with_every_input_mode_fact_on_round_trips() {
        round_trips(&ScreenUpdate::Delta {
            rows: vec![(0, sample_screen().rows[0].clone())],
            cursor: sample_screen().cursor,
            mouse: Some(MouseMode {
                tracking: MouseTracking::Button,
                format: MouseFormat::Utf8,
            }),
            bracketed_paste: true,
            application_cursor_keys: true,
            alternate_screen: true,
            seq: 43,
        });
    }

    #[test]
    fn screen_update_full_round_trips() {
        round_trips(&ScreenUpdate::Full {
            screen: sample_screen(),
            seq: 7,
        });
    }

    #[test]
    fn screen_update_ended_round_trips_for_each_reason() {
        round_trips(&ScreenUpdate::Ended {
            reason: EndReason::ProgramExited { exit_code: 3 },
        });
        round_trips(&ScreenUpdate::Ended {
            reason: EndReason::Closed,
        });
    }

    /// doc-14's own "On the wire" sentence ("The end of a pane, on its
    /// stream") gives these two shapes literally - checked against the
    /// real serialisation, not only round-tripped, so a change to how
    /// `EndReason` derives `Serialize` (an added `#[serde(rename...)]`, a
    /// switch away from the external-tagging default) is caught here
    /// rather than only in the spec's own prose going stale.
    #[test]
    fn screen_update_ended_matches_doc_14s_own_literal_wire_shapes() {
        let program_exited = serde_json::to_value(ScreenUpdate::Ended {
            reason: EndReason::ProgramExited { exit_code: 3 },
        })
        .unwrap();
        assert_eq!(
            program_exited,
            serde_json::json!({"Ended": {"reason": {"ProgramExited": {"exit_code": 3}}}})
        );

        let closed = serde_json::to_value(ScreenUpdate::Ended {
            reason: EndReason::Closed,
        })
        .unwrap();
        assert_eq!(closed, serde_json::json!({"Ended": {"reason": "Closed"}}));
    }

    /// AC #3: "a client built before this change that meets the final
    /// form does not crash." The guarantee is a property of `ScreenUpdate`'s
    /// own derived `Deserialize` (serde returns `Err` on an unknown
    /// variant tag, never panics) - true for any caller of `serde_json::
    /// from_slice::<ScreenUpdate>`, not specific to how any one client
    /// happens to handle a decode error today. A made-up variant name is
    /// used here, not `"Ended"` itself, so this proves the general
    /// forward-compatibility property a future addition would also need,
    /// not merely that today's one new variant round-trips.
    #[test]
    fn decoding_an_unknown_screen_update_variant_is_an_error_not_a_panic() {
        let raw = br#"{"SomeFutureVariantNoClientKnowsYet":{}}"#;
        let result = serde_json::from_slice::<ScreenUpdate>(raw);
        assert!(
            result.is_err(),
            "an unknown ScreenUpdate variant must decode as an error, not succeed with a \
             wrong value: {result:?}"
        );
    }

    /// `pane.attach`'s own reply shape (TASK-1.46's `Returns::Nested`
    /// names this type by `"PaneAttached"`): the stream id and the
    /// snapshot travel as one JSON object, not two separate values.
    #[test]
    fn pane_attached_round_trips_and_carries_both_fields_in_one_object() {
        let attached = PaneAttached {
            stream: 9,
            snapshot: sample_screen(),
        };
        round_trips(&attached);

        let value = serde_json::to_value(&attached).unwrap();
        let object = value
            .as_object()
            .expect("PaneAttached serialises as an object");
        assert!(
            object.contains_key("stream"),
            "the field `Follows::Attachment::stream_id_field` names must really exist: {object:?}"
        );
        assert_eq!(object.get("stream").unwrap(), 9);
        assert!(object.contains_key("snapshot"));
    }
}
