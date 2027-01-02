//! Fits a screen into frames. One frame holds at most [`steg_sdk::MAX_PAYLOAD`] bytes
//! (decision-2 section 3), and a large window full of differently coloured cells needs more.
//!
//! Such a screen goes out in parts, each an update every client already applies: a `Full` whose
//! later rows are still blank, then `Delta`s that fill them in. All the parts of one update carry
//! the same `seq`.
//!
//! Each part lists the wrapping rows that may be joined with what its receiver then holds
//! ([`wraps_beside`]), so the last part has them all.

use std::collections::BTreeSet;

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
                let (mut screen, rest) = fill(screen.clone(), room);
                screen.wraps = wraps_without(&screen.wraps, &rest);
                (
                    Some(encoded(&ScreenUpdate::Full { screen, seq: *seq })),
                    rest,
                )
            };
            let delta = |rows, wraps| ScreenUpdate::Delta {
                rows,
                wraps,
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
                .chain(deltas(rest, &screen.wraps, limit, delta))
                .collect()
        }
        ScreenUpdate::Delta {
            rows,
            wraps,
            cursor,
            mouse,
            bracketed_paste,
            application_cursor_keys,
            disambiguate_keys,
            alternate_screen,
            top_row,
            oldest_row,
            seq,
        } => deltas(rows.clone(), wraps, limit, |rows, wraps| {
            ScreenUpdate::Delta {
                rows,
                wraps,
                cursor: *cursor,
                mouse: *mouse,
                bracketed_paste: *bracketed_paste,
                application_cursor_keys: *application_cursor_keys,
                disambiguate_keys: *disambiguate_keys,
                alternate_screen: *alternate_screen,
                top_row: *top_row,
                oldest_row: *oldest_row,
                seq: *seq,
            }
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
    let (mut screen, rest) = fill(screen, room);
    screen.wraps = wraps_without(&screen.wraps, &rest);
    (screen, !rest.is_empty())
}

/// The entries of `wraps` that may go with a payload after which the receiver does not yet
/// hold the rows `blank` names: they are to come in a later part, or are too large for any
/// frame. An entry joins its row onto the next, so neither of the two may be one of those
/// (`copy-a-wrapped-line-as-one-line` R6).
fn wraps_beside(wraps: &[(u16, u16)], blank: impl Fn(u16) -> bool) -> Vec<(u16, u16)> {
    wraps
        .iter()
        .copied()
        .filter(|&(row, _)| !blank(row) && !row.checked_add(1).is_some_and(&blank))
        .collect()
}

/// [`wraps_beside`] for a screen that `rest` was cut from.
fn wraps_without(wraps: &[(u16, u16)], rest: &[(u16, Row)]) -> Vec<(u16, u16)> {
    let cut: BTreeSet<u16> = rest.iter().map(|(row, _)| *row).collect();
    wraps_beside(wraps, |row| cut.contains(&row))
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
        wraps: screen.wraps.clone(),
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

/// Encodes `rows` as as few of `delta`'s updates as `limit` allows, in order, each with what
/// of `wraps` may go with it.
fn deltas(
    rows: Vec<(u16, Row)>,
    wraps: &[(u16, u16)],
    limit: usize,
    delta: impl Fn(Vec<(u16, Row)>, Vec<(u16, u16)>) -> ScreenUpdate,
) -> Vec<Vec<u8>> {
    // Room is measured beside the whole list, which no part's own is longer than.
    let room = limit.saturating_sub(encoded(&delta(Vec::new(), wraps.to_vec())).len());
    let mut unsent: BTreeSet<u16> = rows.iter().map(|(row, _)| *row).collect();
    let mut too_large = BTreeSet::new();
    let mut parts = Vec::new();
    let mut part = Vec::new();
    let mut used = 0;
    for mut row in rows {
        let mut cost = row_size(&row.1) + NUMBERING;
        if cost > room {
            too_large.insert(row.0);
            row.1 = Row::new();
            cost = BLANK_ROW + NUMBERING;
        }
        if used + cost > room && !part.is_empty() {
            parts.push(std::mem::take(&mut part));
            used = 0;
        }
        used += cost;
        part.push(row);
    }
    if !part.is_empty() {
        parts.push(part);
    }
    parts
        .into_iter()
        .map(|part| {
            for (row, _) in &part {
                unsent.remove(row);
            }
            let wraps = wraps_beside(wraps, |row| {
                unsent.contains(&row) || too_large.contains(&row)
            });
            encoded(&delta(part, wraps))
        })
        .collect()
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
            wraps: Vec::new(),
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

    /// 40 columns by 12 rows, every row but the last running on into the next.
    fn wrapped() -> Screen {
        let mut screen = colourful();
        screen.wraps = (0..11).map(|row| (row, 40)).collect();
        screen
    }

    fn rows_listed(wraps: &[(u16, u16)]) -> Vec<u16> {
        wraps.iter().map(|(row, _)| *row).collect()
    }

    /// Checks each update's list against what a client holds once it has applied it, when
    /// its rows not yet sent are `held`'s, and returns the last list.
    fn lists_join_only_sent_rows(held: &Screen, updates: &[ScreenUpdate]) -> Vec<u16> {
        let mut sent = vec![false; held.rows.len()];
        let mut last = Vec::new();
        for update in updates {
            let wraps = match update {
                ScreenUpdate::Full { screen, .. } => {
                    for (index, row) in screen.rows.iter().enumerate() {
                        sent[index] = !row.is_empty();
                    }
                    &screen.wraps
                }
                ScreenUpdate::Delta { rows, wraps, .. } => {
                    for (index, row) in rows {
                        sent[usize::from(*index)] = !row.is_empty();
                    }
                    wraps
                }
                ScreenUpdate::Unchanged | ScreenUpdate::Ended { .. } => panic!("no screen"),
            };
            last = rows_listed(wraps);
            let joinable: Vec<u16> = (0..11)
                .filter(|&row| sent[usize::from(row)] && sent[usize::from(row) + 1])
                .collect();
            assert_eq!(last, joinable);
        }
        last
    }

    #[test]
    fn no_part_of_a_full_screen_joins_onto_a_row_not_yet_sent() {
        let screen = wrapped();
        let limit = serde_json::to_vec(&screen).unwrap().len() / 3;
        // A client that knows the size holds old rows, which are no better to join onto.
        for knows_size in [false, true] {
            let sent = payloads(&full(screen.clone()), knows_size, limit);
            let updates = decoded(&sent, limit);
            assert!(updates.len() > 2);
            let last = lists_join_only_sent_rows(&screen, &updates);
            assert_eq!(last, (0..11).collect::<Vec<_>>());
        }
    }

    #[test]
    fn no_part_of_a_delta_joins_onto_a_row_not_yet_sent() {
        let screen = wrapped();
        let limit = serde_json::to_vec(&screen).unwrap().len() / 3;
        let delta = ScreenUpdate::Delta {
            rows: super::numbered(screen.rows.clone()),
            wraps: screen.wraps.clone(),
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
        assert!(updates.len() > 2);
        lists_join_only_sent_rows(&screen, &updates);
    }

    #[test]
    fn a_row_sent_blank_takes_its_own_entry_and_the_one_above() {
        let mut screen = wrapped();
        let limit = serde_json::to_vec(&screen.rows[0]).unwrap().len() + 1_000;
        let mut wide = screen.rows[3].clone();
        wide.extend(screen.rows[4].clone());
        screen.rows[3] = wide;
        for knows_size in [false, true] {
            let sent = payloads(&full(screen.clone()), knows_size, limit);
            let updates = decoded(&sent, limit);
            let last = lists_join_only_sent_rows(&screen, &updates);
            assert_eq!(last, [0, 1, 4, 5, 6, 7, 8, 9, 10]);
        }
    }

    #[test]
    fn an_attach_snapshot_cut_short_joins_no_row_it_left_blank() {
        let screen = wrapped();
        let limit = serde_json::to_vec(&screen).unwrap().len() / 2;
        let (cut, _) = screen_within(screen, limit);
        let blank = cut.rows.iter().position(Vec::is_empty).unwrap();
        let expected: Vec<u16> = (0..u16::try_from(blank).unwrap() - 1).collect();
        assert_eq!(rows_listed(&cut.wraps), expected);
    }
}
