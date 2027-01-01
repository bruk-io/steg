//! Fits a screen into frames. One frame holds at most [`steg_sdk::MAX_PAYLOAD`] bytes
//! (decision-2 section 3), and a large window full of differently coloured cells needs more.
//!
//! Such a screen goes out in parts, each an update every client already applies: a `Full` whose
//! later rows are still blank, then `Delta`s that fill them in. All the parts of one update carry
//! the same `seq`.

use steg_sdk::{Row, Screen, ScreenUpdate};

/// The bytes of a blank row, `[]`.
const BLANK_ROW: usize = 2;

/// The most bytes a `Delta` puts around a row: `[65535,`, `]` and a comma.
const NUMBERING: usize = 9;

/// The payloads that carry `update`, in the order they must be sent: one when it fits in `limit`
/// bytes, as nearly every update does.
///
/// `knows_size` is whether the receiver already holds a screen of this size. One that does is
/// sent a too large `Full` as `Delta`s alone, which replace every row without blanking any first.
///
/// A row too large for a frame of its own, which takes tens of thousands of columns, is sent
/// blank: nothing on the wire can carry part of a row.
pub(crate) fn payloads(update: &ScreenUpdate, knows_size: bool, limit: usize) -> Vec<Vec<u8>> {
    let whole = encoded(update);
    if whole.len() <= limit {
        return vec![whole];
    }
    match update {
        ScreenUpdate::Full { screen, seq } => {
            let (first, rest) = if knows_size {
                (None, numbered(screen.rows.clone()))
            } else {
                let empty = ScreenUpdate::Full {
                    screen: without_rows(screen),
                    seq: *seq,
                };
                let room = limit.saturating_sub(encoded(&empty).len());
                let (screen, rest) = fill(screen.clone(), room);
                (
                    Some(encoded(&ScreenUpdate::Full { screen, seq: *seq })),
                    rest,
                )
            };
            let delta = |rows| ScreenUpdate::Delta {
                rows,
                cursor: screen.cursor,
                mouse: screen.mouse,
                bracketed_paste: screen.bracketed_paste,
                application_cursor_keys: screen.application_cursor_keys,
                disambiguate_keys: screen.disambiguate_keys,
                alternate_screen: screen.alternate_screen,
                top_row: screen.top_row,
                oldest_row: screen.oldest_row,
                seq: *seq,
            };
            first
                .into_iter()
                .chain(deltas(rest, limit, delta))
                .collect()
        }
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
        } => deltas(rows.clone(), limit, |rows| ScreenUpdate::Delta {
            rows,
            cursor: *cursor,
            mouse: *mouse,
            bracketed_paste: *bracketed_paste,
            application_cursor_keys: *application_cursor_keys,
            disambiguate_keys: *disambiguate_keys,
            alternate_screen: *alternate_screen,
            top_row: *top_row,
            oldest_row: *oldest_row,
            seq: *seq,
        }),
        // A few dozen bytes each: they always fit.
        ScreenUpdate::Unchanged | ScreenUpdate::Ended { .. } => vec![whole],
    }
}

/// As much of `screen` as `limit` bytes hold, from the top, with the rows that did not fit left
/// blank - and whether any were.
pub(crate) fn screen_within(screen: Screen, limit: usize) -> (Screen, bool) {
    if screen_size(&screen) <= limit {
        return (screen, false);
    }
    let room = limit.saturating_sub(screen_size(&without_rows(&screen)));
    let (screen, rest) = fill(screen, room);
    (screen, !rest.is_empty())
}

fn encoded(update: &ScreenUpdate) -> Vec<u8> {
    serde_json::to_vec(update).expect("ScreenUpdate always serialises to JSON")
}

fn screen_size(screen: &Screen) -> usize {
    serde_json::to_vec(screen)
        .expect("a Screen always serialises to JSON")
        .len()
}

fn row_size(row: &Row) -> usize {
    serde_json::to_vec(row)
        .expect("a Row always serialises to JSON")
        .len()
}

fn numbered(rows: Vec<Row>) -> Vec<(u16, Row)> {
    (0..=u16::MAX).zip(rows).collect()
}

/// `screen` with every row blank, which is still as many rows.
fn without_rows(screen: &Screen) -> Screen {
    Screen {
        rows: vec![Row::new(); screen.rows.len()],
        cursor: screen.cursor,
        size: screen.size,
        mouse: screen.mouse,
        bracketed_paste: screen.bracketed_paste,
        application_cursor_keys: screen.application_cursor_keys,
        disambiguate_keys: screen.disambiguate_keys,
        alternate_screen: screen.alternate_screen,
        top_row: screen.top_row,
        oldest_row: screen.oldest_row,
    }
}

/// Keeps `screen`'s rows from the top while they take no more than `room` bytes beyond a blank
/// one each, blanks the others, and hands those back.
fn fill(mut screen: Screen, mut room: usize) -> (Screen, Vec<(u16, Row)>) {
    let mut rest = Vec::new();
    for (index, row) in (0..=u16::MAX).zip(&mut screen.rows) {
        let cost = row_size(row) - BLANK_ROW;
        if rest.is_empty() && cost <= room {
            room -= cost;
        } else {
            rest.push((index, std::mem::take(row)));
        }
    }
    (screen, rest)
}

/// Encodes `rows` as as few of `delta`'s updates as `limit` allows, in order.
fn deltas(
    rows: Vec<(u16, Row)>,
    limit: usize,
    delta: impl Fn(Vec<(u16, Row)>) -> ScreenUpdate,
) -> Vec<Vec<u8>> {
    let room = limit.saturating_sub(encoded(&delta(Vec::new())).len());
    let mut parts = Vec::new();
    let mut part = Vec::new();
    let mut used = 0;
    for mut row in rows {
        let mut cost = row_size(&row.1) + NUMBERING;
        if cost > room {
            row.1 = Row::new();
            cost = BLANK_ROW + NUMBERING;
        }
        if used + cost > room && !part.is_empty() {
            parts.push(encoded(&delta(std::mem::take(&mut part))));
            used = 0;
        }
        used += cost;
        part.push(row);
    }
    if !part.is_empty() {
        parts.push(encoded(&delta(part)));
    }
    parts
}

#[cfg(test)]
mod tests {
    use steg_kernel::Terminal;
    use steg_sdk::{Screen, ScreenUpdate};

    use super::{payloads, screen_within};

    const LIMIT: usize = 4_000;

    /// 40 columns by 12 rows, no two neighbouring cells alike.
    fn colourful() -> Screen {
        let mut terminal = Terminal::new(40, 12, 0).unwrap();
        for row in 0..12 {
            let mut line = format!("\x1b[{};1H", row + 1);
            for column in 0..40 {
                line += &format!("\x1b[38;2;{row};{column};9mx");
            }
            terminal.write(line.as_bytes());
        }
        terminal.screen().unwrap()
    }

    fn full(screen: Screen) -> ScreenUpdate {
        ScreenUpdate::Full { screen, seq: 7 }
    }

    fn decoded(payloads: &[Vec<u8>], limit: usize) -> Vec<ScreenUpdate> {
        payloads
            .iter()
            .map(|payload| {
                assert!(payload.len() <= limit, "{} > {limit}", payload.len());
                serde_json::from_slice(payload).unwrap()
            })
            .collect()
    }

    /// What a client holds after `updates`, starting from `held`.
    fn applied(mut held: Screen, updates: Vec<ScreenUpdate>) -> Screen {
        for update in updates {
            match update {
                ScreenUpdate::Full { screen, .. } => held = screen,
                ScreenUpdate::Delta { rows, cursor, .. } => {
                    for (index, row) in rows {
                        held.rows[usize::from(index)] = row;
                    }
                    held.cursor = cursor;
                }
                ScreenUpdate::Unchanged | ScreenUpdate::Ended { .. } => panic!("no screen"),
            }
        }
        held
    }

    fn blank() -> Screen {
        Terminal::new(40, 12, 0).unwrap().screen().unwrap()
    }

    #[test]
    fn an_update_that_fits_is_sent_as_it_is() {
        let update = full(blank());
        let sent = payloads(&update, false, LIMIT);
        assert_eq!(sent, [serde_json::to_vec(&update).unwrap()]);
    }

    #[test]
    fn a_screen_that_does_not_fit_arrives_whole_in_parts() {
        let screen = colourful();
        // Each part holds one row at the least, so a range of limits moves where the parts end.
        let row = serde_json::to_vec(&screen.rows[0]).unwrap().len();
        for limit in (row + 1_000..row * 4).step_by(501) {
            let updates = decoded(&payloads(&full(screen.clone()), false, limit), limit);
            assert!(updates.len() > 1);
            assert!(matches!(updates[0], ScreenUpdate::Full { .. }));
            assert_eq!(applied(blank(), updates), screen);
        }
    }

    #[test]
    fn a_client_that_knows_the_size_is_never_sent_a_partly_blank_screen() {
        let screen = colourful();
        let limit = serde_json::to_vec(&screen).unwrap().len() / 3;
        let updates = decoded(&payloads(&full(screen.clone()), true, limit), limit);
        assert!(
            updates
                .iter()
                .all(|update| matches!(update, ScreenUpdate::Delta { seq: 7, .. }))
        );
        assert_eq!(applied(blank(), updates), screen);
    }

    #[test]
    fn a_delta_that_does_not_fit_arrives_whole_in_parts() {
        let screen = colourful();
        let limit = serde_json::to_vec(&screen).unwrap().len() / 3;
        let delta = ScreenUpdate::Delta {
            rows: super::numbered(screen.rows.clone()),
            cursor: screen.cursor,
            mouse: screen.mouse,
            bracketed_paste: screen.bracketed_paste,
            application_cursor_keys: screen.application_cursor_keys,
            disambiguate_keys: screen.disambiguate_keys,
            alternate_screen: screen.alternate_screen,
            top_row: screen.top_row,
            oldest_row: screen.oldest_row,
            seq: 7,
        };
        let updates = decoded(&payloads(&delta, true, limit), limit);
        assert!(updates.len() > 1);
        assert_eq!(applied(blank(), updates), screen);
    }

    #[test]
    fn a_row_too_large_for_any_frame_is_blank_and_the_others_are_kept() {
        let mut screen = colourful();
        let limit = serde_json::to_vec(&screen.rows[0]).unwrap().len() + 1_000;
        let mut wide = screen.rows[3].clone();
        wide.extend(screen.rows[4].clone());
        screen.rows[3] = wide;
        let updates = decoded(&payloads(&full(screen.clone()), false, limit), limit);
        screen.rows[3].clear();
        assert_eq!(applied(blank(), updates), screen);
    }

    #[test]
    fn a_screen_cut_to_a_limit_keeps_its_top_and_its_number_of_rows() {
        let screen = colourful();
        let limit = serde_json::to_vec(&screen).unwrap().len() / 2;
        let (cut, incomplete) = screen_within(screen.clone(), limit);
        assert!(incomplete);
        assert!(serde_json::to_vec(&cut).unwrap().len() <= limit);
        assert_eq!(cut.rows.len(), screen.rows.len());
        assert_eq!(cut.rows[..4], screen.rows[..4]);
        assert!(cut.rows[11].is_empty());

        assert_eq!(screen_within(screen.clone(), usize::MAX), (screen, false));
    }
}
