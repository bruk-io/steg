//! `steg`/`steg <noun>` alone (R7): the word and its one-line description,
//! two columns, left-padded to the widest word plus two spaces, with no
//! header - a command listing is not a data table, so it does not get a
//! data table's upper-case header row. Visually similar to a table's own
//! column padding, deliberately not the same function: Design keeps the
//! two kinds of listing visibly different.

/// Pairs each `rows` entry's word with its description, the word
/// left-padded to the widest word in `rows` plus two spaces. Never a
/// header line. Empty for an empty `rows`.
#[must_use]
pub fn align_two_columns(rows: &[(&str, &str)]) -> String {
    let width = rows
        .iter()
        .map(|(word, _)| word.chars().count())
        .max()
        .unwrap_or(0);

    let mut out = String::new();
    for (word, description) in rows {
        out.push_str(word);
        for _ in word.chars().count()..width {
            out.push(' ');
        }
        out.push_str("  ");
        out.push_str(description);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::align_two_columns;

    #[test]
    fn empty_rows_is_empty() {
        assert_eq!(align_two_columns(&[]), "");
    }

    #[test]
    fn one_row_is_padded_two_spaces_past_its_own_word() {
        assert_eq!(
            align_two_columns(&[("pane", "one line")]),
            "pane  one line\n"
        );
    }

    /// The widest word sets every row's own padding - the narrower word
    /// gains the extra spaces the wider one does not need.
    #[test]
    fn rows_are_padded_to_the_widest_word_plus_two_spaces() {
        let rows = [("api", "short"), ("session", "longer word")];
        assert_eq!(
            align_two_columns(&rows),
            "api      short\nsession  longer word\n"
        );
    }

    /// No header line, ever - a command listing is not a data table
    /// (R1's own upper-case header row does not apply here).
    #[test]
    fn there_is_no_header_line() {
        let rows = [("pane", "A region of a tab running one thing")];
        let out = align_two_columns(&rows);
        assert!(!out.to_uppercase().starts_with("NOUN"));
        assert_eq!(out.lines().count(), 1);
    }

    /// A missing description (`unwrap_or_default()` at the call site)
    /// still produces a row, never a panic - the padding and the
    /// trailing two spaces are unaffected by an empty second column.
    #[test]
    fn an_empty_description_still_produces_a_row() {
        assert_eq!(align_two_columns(&[("ninth", "")]), "ninth  \n");
    }
}
