//! Whether a row's text runs on into the next, and how far: the one reading of the engine's
//! wrap marks for whoever joins rows (`copy-a-wrapped-line-as-one-line` R2, R3).

use ghostty_vt::screen::{CellWide, RowRef};
use ghostty_vt::terminal::{Point, PointCoordinate};
use ghostty_vt::{Error as EngineError, Terminal as Engine};

use crate::error::Error;

/// The columns the line of the row at `at` runs to when that row wraps, or `None` when its
/// line ends there. The point's own column is not used.
///
/// A row wraps when the engine marks it wrapped and marks the row under it as its
/// continuation. Both are asked for, so that a doubtful case keeps its break (R6); steg's
/// patch to the engine clears the second when a row's edge is rewritten
/// (`third_party/ghostty-wrap-marks.patch`). The line
/// runs to the terminal's width, or a column short of it where the last cell is the gap the
/// engine leaves before a wide character that did not fit.
///
/// # Errors
///
/// Returns [`Error::Engine`] if the engine could not read a row or a cell.
pub(crate) fn line_columns(engine: &Engine, at: Point) -> Result<Option<u16>, Error> {
    let cells = RowRef::new(engine, at).map_err(Error::Engine)?;
    let first = cells.at_column(0).map_err(Error::Engine)?;
    let marked = first.row().and_then(ghostty_vt::screen::Row::is_wrapped);
    if !marked.map_err(Error::Engine)? {
        return Ok(None);
    }
    let continued = match engine.grid_ref(under(at)) {
        Ok(next) => next
            .row()
            .and_then(ghostty_vt::screen::Row::is_wrap_continuation)
            .map_err(Error::Engine)?,
        // There is no row under this one.
        Err(EngineError::InvalidValue) => false,
        Err(other) => return Err(Error::Engine(other)),
    };
    if !continued {
        return Ok(None);
    }
    let cols = engine.cols().map_err(Error::Engine)?;
    let last = cells
        .at_column(cols.saturating_sub(1))
        .and_then(|at| at.cell())
        .and_then(ghostty_vt::screen::Cell::wide)
        .map_err(Error::Engine)?;
    Ok(Some(match last {
        CellWide::SpacerHead => cols.saturating_sub(1),
        CellWide::Narrow | CellWide::Wide | CellWide::SpacerTail => cols,
    }))
}

/// The wrapping rows of the active screen, each by its position from the top with the columns
/// its line runs to: the `wraps` of a screen or an update (R9).
///
/// # Errors
///
/// As [`line_columns`].
pub(crate) fn screen_wraps(engine: &Engine) -> Result<Vec<(u16, u16)>, Error> {
    let mut wraps = Vec::new();
    for y in 0..engine.rows().map_err(Error::Engine)? {
        let at = Point::Active(PointCoordinate {
            x: 0,
            y: u32::from(y),
        });
        if let Some(columns) = line_columns(engine, at)? {
            wraps.push((y, columns));
        }
    }
    Ok(wraps)
}

/// The first cell of the row under the one `at` is on.
fn under(at: Point) -> Point {
    let next = |at: PointCoordinate| PointCoordinate {
        x: 0,
        y: at.y.saturating_add(1),
    };
    match at {
        Point::Active(at) => Point::Active(next(at)),
        Point::Viewport(at) => Point::Viewport(next(at)),
        Point::Screen(at) => Point::Screen(next(at)),
        Point::History(at) => Point::History(next(at)),
    }
}
