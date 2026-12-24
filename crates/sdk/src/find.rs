//! Finding text in a pane: the shapes `pane.find` answers with, and its limits.
//!
//! A pane is searched a part at a time, newest first. A caller that wants all of it asks
//! again, each time from the [`Found::Matches::next`] of the answer before, until that is
//! `None`. The server keeps nothing between two requests.

use serde::{Deserialize, Serialize};

use crate::RowId;

/// The most characters a text to find may have. The least is one.
pub const MAX_FIND_TEXT: usize = 256;

/// The most matches in one answer. A part that finds this many ends there, and
/// [`Found::Matches::next`] goes on from the last of them.
pub const MAX_FIND_MATCHES: usize = 1000;

/// An edge between two cells of a row: the left edge of the cell at `column`, or the right
/// edge of the row when `column` is its width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FindPosition {
    /// The row, named as `pane.page` names it.
    pub row: RowId,
    /// The column, counted in cells from 0.
    pub column: u16,
}

/// One place the text was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FindMatch {
    /// The left edge of its first cell.
    pub start: FindPosition,
    /// The right edge of its last cell, so `end.column` is one past the last column it covers.
    /// In a later row than `start` when the text runs over a wrap.
    pub end: FindPosition,
}

/// What one part of a search found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Found {
    /// The part was read.
    Matches {
        /// Every match that begins in the part, newest first. Matches may overlap.
        matches: Vec<FindMatch>,
        /// Where to go on from: what begins before it has not been searched. `None` when the
        /// oldest row has been.
        next: Option<FindPosition>,
    },
    /// The position asked about is gone: its row was pruned, or its epoch has ended.
    Gone,
    /// A full-screen program has the alternate screen up, so there is no scrollback to search.
    AlternateScreen,
}
