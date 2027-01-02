//! The terminal's own drawable state: a grid of rows, a cursor, and the terminal's own size
//! as the server reports it (TASK-1.121 plan, section 4 - TASK-1.117's part 1 read only a
//! row count, derived from the attach snapshot and fixed for its own life, before
//! `Screen.size` existed to read instead). The row count comes straight from `Screen.size`,
//! never from a row's own content: a blank row (nothing printed into it yet, the common
//! case right after `pane.attach`) reports zero runs, which a "count the rows with content"
//! rule would misread as zero rows - `Screen.size` is authoritative regardless of content.
//!
//! **Settled, not a gap: a `Delta` never carries a size at all** (doc-14's own "the size of
//! a terminal" section, reworded once this landed on main): a size change always arrives as
//! a `Full` resync instead, even when nothing else changed - the server tracks each
//! attachment's own last-told size and sends a whole screen, not a bare field on a `Delta`,
//! the moment it goes stale. `apply`'s own `Delta` arm therefore never touches `size`, by
//! design, not by an omission this task owed a follow-up for.
//!
//! Plain data: no `gpui::Window`/`Context` parameter anywhere in this file, which is what
//! lets it be tested without a window (TASK-1.117's plan, §4).

use steg_sdk::{Cursor, EndReason, MouseMode, Row, RowId, Screen, ScreenUpdate, Size, Wide};
use unicode_segmentation::UnicodeSegmentation;

/// How many columns one run's own text spans: one cell per grapheme cluster it covers,
/// two for a `Wide` run (its own spacer is never sent as a separate run - confirmed by
/// reading `crates/kernel/src/terminal.rs`'s own `build_row`, which skips a `SpacerTail`
/// cell entirely rather than emitting a run for it) - `SpacerHead`/`Narrow` are one cell
/// per grapheme, same as a run with no special width at all. Counts grapheme clusters,
/// not `char`s: a `Run`'s own text is "one grapheme cluster per cell it covers"
/// (`crates/sdk/src/screen.rs`'s own doc), and a combining mark is more than one `char`
/// but one grapheme and one cell.
pub(crate) fn run_columns(run: &steg_sdk::Run) -> u16 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a single run's own grapheme count never approaches u16::MAX on any real \
                  terminal width"
    )]
    let graphemes = run.text.graphemes(true).count() as u16;
    match run.style.wide {
        Wide::Wide => graphemes * 2,
        Wide::Narrow | Wide::SpacerHead => graphemes,
        // Never produced by the kernel's own row builder (skipped at the source), but
        // matched explicitly rather than wildcarded (rust.md: "match your own enums
        // without a `_` arm") - one column, the same as a narrow cell, is the closest
        // honest answer if one ever did arrive.
        Wide::SpacerTail => 1,
    }
}

/// How many columns one grapheme of `run` spans - `run_columns`'s own per-run total
/// divided evenly across its graphemes, since a `Run`'s own `style.wide` applies to every
/// grapheme in it alike (`run_columns`'s own doc: one style, one width, for the whole run).
pub(crate) fn columns_per_grapheme(run: &steg_sdk::Run) -> u16 {
    match run.style.wide {
        Wide::Wide => 2,
        Wide::Narrow | Wide::SpacerHead | Wide::SpacerTail => 1,
    }
}

/// The terminal's drawable state: a grid, its own size as the server last reported it, its
/// rows and cursor, R4's own four input-mode facts (doc-16; `Screen`'s own doc on each
/// field), and the pane-wide sequence number of the last update actually applied. `mouse`
/// has no reader yet - Step 10 wires it into the mouse-event decision function
/// (`crates/app/src/mouse.rs`'s own module doc names the same task).
pub struct Model {
    size: Size,
    grid: Vec<Row>,
    /// The rows of the grid that wrap, as [`Screen::wraps`] has them: replaced whole by every
    /// update, since a `Delta` lists them all and not only those of the rows it carries.
    wraps: Vec<(u16, u16)>,
    cursor: Cursor,
    mouse: Option<MouseMode>,
    bracketed_paste: bool,
    application_cursor_keys: bool,
    disambiguate_keys: bool,
    alternate_screen: bool,
    top_row: RowId,
    oldest_row: RowId,
    /// The `seq` of the last [`ScreenUpdate::Delta`] or [`ScreenUpdate::Full`] this model has
    /// applied - `0` until the first one (`crates/kernel/src/terminal.rs`'s own `tracked_seq`
    /// doc: "`0`, a value never handed out to a caller"). `ScreenUpdate::Unchanged` and
    /// `ScreenUpdate::Ended` carry no `seq` of their own and never touch this (`apply`'s own
    /// doc). Read by [`crate::window::AppWindow::last_applied_seq`] - a capture tool's own
    /// second, independent connection to the same pane can prove the *server* sent a given
    /// update, never that *this* model has applied it; this field, and the accessor that
    /// reads it, are what let a caller tell those two things apart instead of guessing from
    /// elapsed time (a disclosed R11 departure, named on this task's own pull request).
    last_seq: u64,
}

impl Model {
    /// Builds the model from `pane.attach`'s own snapshot: its size comes straight from
    /// `screen.size` (module doc - never derived from a row's own content, which may
    /// legitimately be blank). The four R4 facts come straight from the same snapshot, the
    /// same way. `pane.attach`'s own reply carries no `seq` (only a [`ScreenUpdate`] does),
    /// so `last_seq` starts at `0`, same as a model that has not applied anything yet -
    /// correct either way, since the first real update this model ever applies always
    /// carries a `seq` greater than `0`.
    #[must_use]
    pub fn from_snapshot(screen: Screen) -> Self {
        Self {
            size: screen.size,
            grid: screen.rows,
            wraps: screen.wraps,
            cursor: screen.cursor,
            mouse: screen.mouse,
            bracketed_paste: screen.bracketed_paste,
            application_cursor_keys: screen.application_cursor_keys,
            disambiguate_keys: screen.disambiguate_keys,
            alternate_screen: screen.alternate_screen,
            top_row: screen.top_row,
            oldest_row: screen.oldest_row,
            last_seq: 0,
        }
    }

    /// The grid's size, as the server last reported it.
    pub fn size(&self) -> Size {
        self.size
    }

    /// The grid's own row count, as the server's own `Screen.size` last reported it (module
    /// doc: authoritative, not derived from content).
    #[must_use]
    pub fn row_count(&self) -> u16 {
        self.size.rows()
    }

    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.grid
    }

    /// Which rows of [`Model::rows`] wrap, each by its position with the columns its line runs
    /// to. Empty from a server too old to say.
    #[must_use]
    pub(crate) fn wraps(&self) -> &[(u16, u16)] {
        &self.wraps
    }

    #[must_use]
    pub fn cursor(&self) -> Cursor {
        self.cursor
    }

    /// Whether the pane's program has application cursor keys (DECCKM) on, as `Screen`'s own
    /// field last reported it (R10, R4) - what `on_key_down`'s raw key path reads in place
    /// of Step 6's placeholder.
    #[must_use]
    pub fn application_cursor_keys(&self) -> bool {
        self.application_cursor_keys
    }

    /// Whether the keyboard protocol is in force in this pane
    /// (`press-shift-return-and-other-exact-keys` R3 to R7).
    #[must_use]
    pub fn disambiguate_keys(&self) -> bool {
        self.disambiguate_keys
    }

    /// Whether the pane's program has bracketed paste on, as `Screen`'s own field last
    /// reported it (R11, R4) - what `send_pasted_text`'s call site reads in place of Step
    /// 6's placeholder.
    #[must_use]
    pub fn bracketed_paste(&self) -> bool {
        self.bracketed_paste
    }

    /// The pane's program's mouse-reporting mode, or `None` when it has not turned one on
    /// (R4) - read by `window.rs`'s own wheel gating (R6: a program with mouse reporting
    /// on is not this task's wheel case to handle at all, Task 10's own job) and, in
    /// full, by Step 10's mouse-event decision function once that lands.
    #[must_use]
    pub fn mouse(&self) -> Option<MouseMode> {
        self.mouse
    }

    /// Whether the alternate screen is the one currently active (R4) - read by
    /// `window.rs`'s own wheel gating (R6: the alternate screen has no scrollback of its
    /// own to scroll into, so a wheel event over it is not this task's case to scroll
    /// steg's own scrollback with).
    #[must_use]
    pub fn alternate_screen(&self) -> bool {
        self.alternate_screen
    }

    /// The absolute identity of the live screen's own top row - `Screen::top_row`'s own
    /// doc says precisely what this means and how it moves (R4; task 15,
    /// "a-terminal-to-use-every-day/15-top-row-identity"). Read by `window.rs`'s own
    /// `Scrollback::observe_screen` call site and by `terminal_element::terminal`'s own
    /// paint closure (08-app-scroll-view's rework).
    #[must_use]
    pub fn top_row(&self) -> RowId {
        self.top_row
    }

    /// The absolute identity of the oldest row the pane still retains in the current
    /// epoch - `Screen::oldest_row`'s own doc (R4; task 15). Read the same way `top_row`
    /// is (above).
    #[must_use]
    pub fn oldest_row(&self) -> RowId {
        self.oldest_row
    }

    /// The `seq` of the last update this model has applied - `0` if none yet (struct doc).
    #[must_use]
    pub fn last_seq(&self) -> u64 {
        self.last_seq
    }

    /// Applies one update: only the rows a `Delta` names, or the whole grid on a `Full`
    /// resync - O(rows changed), never O(screen), on a delta (TASK-1.117's plan §2). A
    /// `Full` resync's own `size` replaces this model's size, since a fresh `Screen` always
    /// carries one; a `Delta` never does (module doc). `last_seq` follows whichever of the
    /// two actually carried one - never touched by `Unchanged`/`Ended`, which carry none.
    pub fn apply(&mut self, update: ScreenUpdate) {
        match update {
            ScreenUpdate::Unchanged => {}
            ScreenUpdate::Delta {
                rows,
                cursor,
                mouse,
                bracketed_paste,
                application_cursor_keys,
                disambiguate_keys,
                alternate_screen,
                top_row,
                oldest_row,
                seq,
                wraps,
            } => {
                for (index, row) in rows {
                    if let Some(slot) = self.grid.get_mut(usize::from(index)) {
                        *slot = row;
                    }
                }
                self.wraps = wraps;
                self.cursor = cursor;
                self.mouse = mouse;
                self.bracketed_paste = bracketed_paste;
                self.application_cursor_keys = application_cursor_keys;
                self.disambiguate_keys = disambiguate_keys;
                self.alternate_screen = alternate_screen;
                self.top_row = top_row;
                self.oldest_row = oldest_row;
                self.last_seq = seq;
            }
            ScreenUpdate::Full { screen, seq } => {
                self.size = screen.size;
                self.grid = screen.rows;
                self.wraps = screen.wraps;
                self.cursor = screen.cursor;
                self.mouse = screen.mouse;
                self.bracketed_paste = screen.bracketed_paste;
                self.application_cursor_keys = screen.application_cursor_keys;
                self.disambiguate_keys = screen.disambiguate_keys;
                self.alternate_screen = screen.alternate_screen;
                self.top_row = screen.top_row;
                self.oldest_row = screen.oldest_row;
                self.last_seq = seq;
            }
            // A no-op, by design, not a placeholder (TASK-1.129): "ended"
            // is connection-lifecycle state, not terminal-grid state - it
            // belongs on the window's own `AttachedState`
            // (`crates/app/src/main.rs`), not here. This is what keeps
            // the last screen exactly as it was (AC #1's own "keeps the
            // last screen").
            ScreenUpdate::Ended { .. } => {}
        }
    }
}

/// The words shown under a pane's output once it has ended. A program's are the design's
/// (`project/States.dc.html`, card 02: "with its code if not zero"). It draws none for a pane
/// that was closed.
#[must_use]
pub(crate) fn describe_end(reason: EndReason) -> String {
    match reason {
        EndReason::ProgramExited { exit_code: 0 } => "Program ended.".to_owned(),
        EndReason::ProgramExited { exit_code } => {
            format!("Program ended with code {exit_code}.")
        }
        EndReason::Closed => "the pane was closed".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use steg_sdk::{
        BlinkRequest, CellStyle, CursorShape, MouseFormat, MouseTracking, Run, Size, Underline,
    };

    use super::*;

    #[test]
    fn every_update_replaces_the_list_of_rows_that_wrap() {
        let screen = |wraps| Screen {
            wraps,
            rows: vec![Vec::new(), Vec::new()],
            cursor: Cursor {
                x: 0,
                y: 0,
                visible: true,
                blinking: false,
                blink_request: BlinkRequest::NoRequest,
                shape: CursorShape::Block,
            },
            size: Size::new(80, 2),
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys: false,
            disambiguate_keys: false,
            alternate_screen: false,
            top_row: RowId {
                epoch: 0,
                offset: 0,
            },
            oldest_row: RowId {
                epoch: 0,
                offset: 0,
            },
        };
        let mut model = Model::from_snapshot(screen(vec![(0, 80)]));
        assert_eq!(model.wraps(), [(0, 80)]);

        let last = screen(Vec::new());
        model.apply(ScreenUpdate::Delta {
            rows: Vec::new(),
            wraps: vec![(1, 79)],
            cursor: last.cursor,
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys: false,
            disambiguate_keys: false,
            alternate_screen: false,
            top_row: last.top_row,
            oldest_row: last.oldest_row,
            seq: 1,
        });
        assert_eq!(model.wraps(), [(1, 79)]);

        model.apply(ScreenUpdate::Full {
            screen: last,
            seq: 2,
        });
        assert_eq!(model.wraps(), []);
    }

    #[test]
    fn describe_end_gives_no_code_when_it_is_zero() {
        assert_eq!(
            describe_end(EndReason::ProgramExited { exit_code: 0 }),
            "Program ended."
        );
    }

    #[test]
    fn describe_end_names_the_programs_own_exit_status() {
        assert_eq!(
            describe_end(EndReason::ProgramExited { exit_code: 3 }),
            "Program ended with code 3."
        );
    }

    #[test]
    fn describe_end_names_the_pane_as_closed() {
        assert_eq!(describe_end(EndReason::Closed), "the pane was closed");
    }

    fn style() -> CellStyle {
        CellStyle {
            fg: None,
            bg: None,
            bold: false,
            italic: false,
            faint: false,
            blink: false,
            inverse: false,
            invisible: false,
            strikethrough: false,
            overline: false,
            underline: Underline::None,
            underline_colour: None,
            wide: Wide::Narrow,
            link: false,
            fg_ansi: None,
            bg_ansi: None,
            underline_ansi: None,
        }
    }

    fn narrow_run(text: &str) -> Run {
        Run {
            text: text.to_owned(),
            style: style(),
        }
    }

    fn wide_run(text: &str) -> Run {
        Run {
            text: text.to_owned(),
            style: CellStyle {
                wide: Wide::Wide,
                ..style()
            },
        }
    }

    fn cursor() -> Cursor {
        Cursor {
            x: 0,
            y: 0,
            visible: true,
            blinking: false,
            blink_request: BlinkRequest::NoRequest,
            shape: CursorShape::Block,
        }
    }

    fn row(runs: Vec<Run>) -> Row {
        runs
    }

    /// A snapshot whose own `size` is derived from `rows.len()` - fine for every test below
    /// that is about row content or the cursor, not about size tracking itself, where that
    /// derivation would defeat the point (`snapshot_with_size`, below, is for those).
    #[expect(
        clippy::cast_possible_truncation,
        reason = "no test fixture's own row count approaches u16::MAX"
    )]
    fn snapshot(rows: Vec<Row>) -> Screen {
        let size = Size::new(0, rows.len() as u16);
        snapshot_with_size(rows, size)
    }

    /// A snapshot with an explicit `size`, independent of `rows`'s own length or content -
    /// what every test about size tracking itself needs: `Screen.size` is authoritative
    /// regardless of what a row happens to hold (module doc).
    fn snapshot_with_size(rows: Vec<Row>, size: Size) -> Screen {
        Screen {
            wraps: Vec::new(),
            rows,
            cursor: cursor(),
            size,
            // R4's four input-mode facts: off for every test in this module, which is about
            // row/cursor/size tracking, not these - not this crate's own job to compute a real
            // value for them either (task.md: "every pane reports all four modes off ...
            // until Task 03 ... and later app tasks replace the two app-side placeholders").
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys: false,
            disambiguate_keys: false,
            alternate_screen: false,
            // This task's own two row identities ("a-terminal-to-use-every-day/
            // 15-top-row-identity"): a placeholder, the same way the four mode facts
            // above are off by default - `snapshot_with_row_ids`, below, is for the
            // tests that are about these two fields themselves.
            top_row: RowId {
                epoch: 0,
                offset: 0,
            },
            oldest_row: RowId {
                epoch: 0,
                offset: 0,
            },
        }
    }

    /// A mouse mode distinct from `None`, for the R4 mode-fact tests below - the exact
    /// value doesn't matter to this module, only that it round-trips.
    fn mouse_mode() -> MouseMode {
        MouseMode {
            tracking: MouseTracking::Button,
            format: MouseFormat::Sgr,
        }
    }

    /// Two row ids distinct from each other and from `snapshot_with_size`'s own
    /// placeholder - what the top_row/oldest_row tests below build from, the same reason
    /// `mouse_mode`, above, exists for the mode facts.
    fn top_and_oldest_row() -> (RowId, RowId) {
        (
            RowId {
                epoch: 2,
                offset: 9,
            },
            RowId {
                epoch: 2,
                offset: 3,
            },
        )
    }

    /// `snapshot_with_size` with all four R4 mode facts on, instead of the off default every
    /// other test in this module wants, and both row ids set to `top_and_oldest_row`'s own
    /// distinct values instead of the placeholder - what the mode-fact and row-id tests
    /// below build from.
    fn snapshot_with_modes_on(rows: Vec<Row>, size: Size) -> Screen {
        let (top_row, oldest_row) = top_and_oldest_row();
        Screen {
            mouse: Some(mouse_mode()),
            bracketed_paste: true,
            application_cursor_keys: true,
            disambiguate_keys: true,
            alternate_screen: true,
            top_row,
            oldest_row,
            ..snapshot_with_size(rows, size)
        }
    }

    #[test]
    fn from_snapshot_reads_the_four_mode_facts_from_the_snapshot() {
        let model = Model::from_snapshot(snapshot_with_modes_on(
            vec![row(vec![narrow_run("aaaaa")])],
            Size::new(5, 1),
        ));
        assert_eq!(model.mouse(), Some(mouse_mode()));
        assert!(model.bracketed_paste());
        assert!(model.application_cursor_keys());
        assert!(model.disambiguate_keys());
        assert!(model.alternate_screen());
        let (top_row, oldest_row) = top_and_oldest_row();
        assert_eq!(model.top_row(), top_row);
        assert_eq!(model.oldest_row(), oldest_row);
    }

    #[test]
    fn from_snapshot_reads_the_four_mode_facts_off_when_the_snapshot_says_so() {
        let model = Model::from_snapshot(snapshot(vec![row(vec![narrow_run("aaaaa")])]));
        assert_eq!(model.mouse(), None);
        assert!(!model.bracketed_paste());
        assert!(!model.application_cursor_keys());
        assert!(!model.disambiguate_keys());
        assert!(!model.alternate_screen());
        assert_eq!(
            model.top_row(),
            RowId {
                epoch: 0,
                offset: 0
            }
        );
        assert_eq!(
            model.oldest_row(),
            RowId {
                epoch: 0,
                offset: 0
            }
        );
    }

    /// A `Delta` with no rows at all - a mode flipping with no cell content changed under
    /// it (`ScreenUpdate::Delta`'s own doc: "a mode can flip with no cell changing under
    /// it") - still updates every mode fact, the same unconditional way it already updates
    /// the cursor (`a_delta_with_no_rows_still_moves_the_cursor`, above).
    #[test]
    fn a_delta_with_no_rows_still_changes_the_mode_facts() {
        let mut model = Model::from_snapshot(snapshot(vec![row(vec![narrow_run("aaaaa")])]));
        let (top_row, oldest_row) = top_and_oldest_row();
        model.apply(ScreenUpdate::Delta {
            wraps: Vec::new(),
            rows: Vec::new(),
            cursor: cursor(),
            mouse: Some(mouse_mode()),
            bracketed_paste: true,
            application_cursor_keys: true,
            disambiguate_keys: false,
            alternate_screen: true,
            top_row,
            oldest_row,
            seq: 1,
        });
        assert_eq!(model.mouse(), Some(mouse_mode()));
        assert!(model.bracketed_paste());
        assert!(model.application_cursor_keys());
        assert!(model.alternate_screen());
        assert_eq!(model.top_row(), top_row);
        assert_eq!(model.oldest_row(), oldest_row);
    }

    /// A `Delta` that reports the same mode facts the model already holds leaves them
    /// exactly as they were - guards against a future change that resets a field instead
    /// of assigning the value a `Delta` actually carries.
    #[test]
    fn a_delta_that_repeats_the_same_mode_facts_leaves_them_unchanged() {
        let mut model = Model::from_snapshot(snapshot_with_modes_on(
            vec![row(vec![narrow_run("aaaaa")])],
            Size::new(5, 1),
        ));
        let (top_row, oldest_row) = top_and_oldest_row();
        model.apply(ScreenUpdate::Delta {
            wraps: Vec::new(),
            rows: Vec::new(),
            cursor: cursor(),
            mouse: Some(mouse_mode()),
            bracketed_paste: true,
            application_cursor_keys: true,
            disambiguate_keys: false,
            alternate_screen: true,
            top_row,
            oldest_row,
            seq: 1,
        });
        assert_eq!(model.mouse(), Some(mouse_mode()));
        assert!(model.bracketed_paste());
        assert!(model.application_cursor_keys());
        assert!(model.alternate_screen());
        assert_eq!(model.top_row(), top_row);
        assert_eq!(model.oldest_row(), oldest_row);
    }

    /// A `Full` resync replaces every mode fact with its own screen's values, the same way
    /// it replaces the grid and the size (`a_full_update_replaces_the_whole_grid_and_its_
    /// own_reported_size`, below) - proved from a model that starts with every mode off, so
    /// a resync that leaves them untouched would still pass the simpler per-field
    /// assertions above; starting "off" and resyncing to "on" is what actually proves the
    /// `Full` arm writes them, not merely that it leaves an already-matching default alone.
    #[test]
    fn a_full_update_replaces_the_mode_facts_too() {
        let mut model = Model::from_snapshot(snapshot(vec![row(vec![narrow_run("aaaaa")])]));
        model.apply(ScreenUpdate::Full {
            screen: snapshot_with_modes_on(vec![row(vec![narrow_run("aaaaa")])], Size::new(5, 1)),
            seq: 7,
        });
        assert_eq!(model.mouse(), Some(mouse_mode()));
        assert!(model.bracketed_paste());
        assert!(model.application_cursor_keys());
        assert!(model.disambiguate_keys());
        assert!(model.alternate_screen());
        let (top_row, oldest_row) = top_and_oldest_row();
        assert_eq!(model.top_row(), top_row);
        assert_eq!(model.oldest_row(), oldest_row);
    }

    #[test]
    fn a_narrow_runs_columns_are_its_own_grapheme_count() {
        assert_eq!(run_columns(&narrow_run("hello")), 5);
    }

    #[test]
    fn a_wide_runs_columns_are_twice_its_own_grapheme_count() {
        // Two wide (CJK) characters, one run (same style) - each is one grapheme and two
        // columns: itself, and the spacer the kernel's own row builder never sends.
        assert_eq!(run_columns(&wide_run("\u{4f60}\u{597d}")), 4);
    }

    #[test]
    fn a_combining_mark_is_one_grapheme_and_one_column_not_two() {
        // "e" + combining acute accent (U+0301): two `char`s, one grapheme cluster, one
        // cell - the reason this counts graphemes, not chars (module doc).
        assert_eq!(run_columns(&narrow_run("e\u{0301}")), 1);
    }

    #[test]
    fn from_snapshot_reads_its_row_count_from_the_snapshots_own_size() {
        // The size's own `rows` (2) differs from `rows.len()` (also 2 here, but given
        // through `snapshot_with_size` rather than derived) - the point this proves is
        // that `from_snapshot` reads `screen.size`, not `screen.rows.len()`.
        let model = Model::from_snapshot(snapshot_with_size(
            vec![
                row(vec![narrow_run("12345")]),
                row(vec![narrow_run("     ")]),
            ],
            Size::new(5, 2),
        ));
        assert_eq!(model.row_count(), 2);
    }

    #[test]
    fn a_blank_first_row_does_not_change_the_row_count() {
        // Found by running the real app against a real server (TASK-1.117, before
        // `Screen.size` existed to read instead): a pane attached before its shell had
        // printed anything has every row's own run list empty, so a row count derived
        // from content would read as 0. `Screen.size` is authoritative regardless -
        // the explicit size here (2) is what this test actually trusts, not the blank
        // rows it's given alongside it.
        let model = Model::from_snapshot(snapshot_with_size(
            vec![row(Vec::new()), row(Vec::new())],
            Size::new(80, 2),
        ));
        assert_eq!(model.row_count(), 2);
    }

    #[test]
    fn a_delta_touches_only_the_rows_it_names_and_leaves_the_size_unchanged() {
        let mut model = Model::from_snapshot(snapshot(vec![
            row(vec![narrow_run("aaaaa")]),
            row(vec![narrow_run("bbbbb")]),
            row(vec![narrow_run("ccccc")]),
        ]));
        model.apply(ScreenUpdate::Delta {
            wraps: Vec::new(),
            rows: vec![(1, row(vec![narrow_run("BBBBB")]))],
            cursor: cursor(),
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys: false,
            disambiguate_keys: false,
            alternate_screen: false,
            top_row: RowId {
                epoch: 0,
                offset: 0,
            },
            oldest_row: RowId {
                epoch: 0,
                offset: 0,
            },
            seq: 1,
        });
        assert_eq!(model.rows()[0], row(vec![narrow_run("aaaaa")]));
        assert_eq!(model.rows()[1], row(vec![narrow_run("BBBBB")]));
        assert_eq!(model.rows()[2], row(vec![narrow_run("ccccc")]));
        // `ScreenUpdate::Delta` never carries a `size` field at all (module doc, doc-14's
        // own "the size of a terminal" section) - a size change always arrives as a `Full`
        // instead, so this is the model's own settled behaviour, not a placeholder.
        assert_eq!(model.row_count(), 3);
    }

    /// TASK-1.153: a cursor-only change (an arrow key, with no cell content
    /// changed) arrives as a `Delta` with no rows at all - this is already
    /// correct today (`apply`'s own `Delta` arm sets `self.cursor` unconditionally,
    /// never gated on `rows` being non-empty), so this proves it rather than
    /// changing it.
    #[test]
    fn a_delta_with_no_rows_still_moves_the_cursor() {
        let mut model = Model::from_snapshot(snapshot(vec![row(vec![narrow_run("aaaaa")])]));
        let moved = Cursor {
            x: 3,
            y: 0,
            ..cursor()
        };
        model.apply(ScreenUpdate::Delta {
            wraps: Vec::new(),
            rows: Vec::new(),
            cursor: moved,
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys: false,
            disambiguate_keys: false,
            alternate_screen: false,
            top_row: RowId {
                epoch: 0,
                offset: 0,
            },
            oldest_row: RowId {
                epoch: 0,
                offset: 0,
            },
            seq: 1,
        });
        assert_eq!(model.cursor(), moved);
        // The row content itself must be exactly as before - a cursor-only
        // delta touches nothing else.
        assert_eq!(model.rows()[0], row(vec![narrow_run("aaaaa")]));
    }

    #[test]
    fn a_full_update_replaces_the_whole_grid_and_its_own_reported_size() {
        let mut model = Model::from_snapshot(snapshot(vec![row(vec![narrow_run("aaaaa")])]));
        model.apply(ScreenUpdate::Full {
            screen: snapshot_with_size(
                vec![
                    row(vec![narrow_run("zzzzz")]),
                    row(vec![narrow_run("yyyyy")]),
                ],
                Size::new(5, 2),
            ),
            seq: 7,
        });
        assert_eq!(
            model.rows(),
            &[
                row(vec![narrow_run("zzzzz")]),
                row(vec![narrow_run("yyyyy")])
            ],
        );
        // The size this model was *built* with (one row) is not what it reports after a
        // `Full` resync - the resync's own `screen.size` (two rows) is, since a fresh
        // `Screen` always carries one and `apply`'s own `Full` arm reads it (module doc:
        // this replaces TASK-1.117's "but not the fixed row count it was built with" test,
        // which this same scenario would now falsify).
        assert_eq!(model.row_count(), 2);
    }

    #[test]
    fn unchanged_touches_nothing() {
        let mut model = Model::from_snapshot(snapshot(vec![row(vec![narrow_run("aaaaa")])]));
        model.apply(ScreenUpdate::Unchanged);
        assert_eq!(model.rows(), &[row(vec![narrow_run("aaaaa")])]);
    }

    #[test]
    fn a_fresh_model_reports_last_seq_zero() {
        let model = Model::from_snapshot(snapshot(vec![row(vec![narrow_run("aaaaa")])]));
        assert_eq!(model.last_seq(), 0);
    }

    #[test]
    fn a_delta_updates_last_seq_to_its_own() {
        let mut model = Model::from_snapshot(snapshot(vec![row(vec![narrow_run("aaaaa")])]));
        model.apply(ScreenUpdate::Delta {
            wraps: Vec::new(),
            rows: Vec::new(),
            cursor: cursor(),
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys: false,
            disambiguate_keys: false,
            alternate_screen: false,
            top_row: RowId {
                epoch: 0,
                offset: 0,
            },
            oldest_row: RowId {
                epoch: 0,
                offset: 0,
            },
            seq: 5,
        });
        assert_eq!(model.last_seq(), 5);
    }

    #[test]
    fn a_full_update_updates_last_seq_to_its_own() {
        let mut model = Model::from_snapshot(snapshot(vec![row(vec![narrow_run("aaaaa")])]));
        model.apply(ScreenUpdate::Full {
            screen: snapshot(vec![row(vec![narrow_run("zzzzz")])]),
            seq: 9,
        });
        assert_eq!(model.last_seq(), 9);
    }

    #[test]
    fn unchanged_never_touches_last_seq() {
        let mut model = Model::from_snapshot(snapshot(vec![row(vec![narrow_run("aaaaa")])]));
        model.apply(ScreenUpdate::Delta {
            wraps: Vec::new(),
            rows: Vec::new(),
            cursor: cursor(),
            mouse: None,
            bracketed_paste: false,
            application_cursor_keys: false,
            disambiguate_keys: false,
            alternate_screen: false,
            top_row: RowId {
                epoch: 0,
                offset: 0,
            },
            oldest_row: RowId {
                epoch: 0,
                offset: 0,
            },
            seq: 3,
        });
        model.apply(ScreenUpdate::Unchanged);
        assert_eq!(model.last_seq(), 3);
    }
}
