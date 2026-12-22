//! Validating a label (doc-15 R10; doc-2 section 4; R7).
//!
//! A label may not contain `/` — the path separator a target is split on —
//! and may not be made only of digits, so a path always reads one way: a
//! part that is all digits is a position, never a label. Every setter
//! (`Session::set_label`, `Tab::set_label`, `Pane::set_label`) and every
//! place a label is given at creation (`Tree::new_session`, `Tree::new_tab`)
//! calls this one function, so the rule lives in exactly one place.
//!
//! R7 widens this with four more bans, reserving the tmux-style grammar a
//! later task makes real: a label may not contain `:` or `.` either (the
//! separators that grammar gives those characters), may not begin with `@`
//! (that grammar's own marked-id sigil), and may not be eight or more
//! characters of nothing but hexadecimal digits (so a label can never be
//! misread as a full identifier).
//!
//! These bans are also what keeps `target.rs`'s match order coherent: a
//! numeric part can never be a label, so it is always free to match as a
//! position (R10's third kind) once no identifier or label has claimed it.
//!
//! A label is matched without regard to case everywhere one is compared
//! (doc-2 section 4; R10): `target.rs::resolve`'s own label kind, and
//! `Tree::set_pane_label`'s uniqueness check (R7). [`eq_ignoring_case`] is
//! the one place that fold is written, so the two cannot drift apart.

use crate::error::Error;

/// Whether `a` and `b` are the same label, without regard to case (R10;
/// doc-2 section 4) - `to_lowercase`, not `eq_ignore_ascii_case`, so a
/// non-ASCII label still folds correctly. Called by both
/// `target.rs::resolve`'s label kind and `Tree::set_pane_label`'s
/// uniqueness check (R7): the one comparison, so they cannot drift apart.
#[must_use]
pub(crate) fn eq_ignoring_case(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Whether `s` has the shape of a full identifier: eight or more
/// characters, every one a hexadecimal digit (`steg_sdk::ids`'s own
/// `format_raw` never prints fewer). [`validate`] refuses a label of this
/// shape (R7) so a label can never be misread as a full identifier; the
/// same test is reused, not copied, by `target.rs`'s own R6 eligibility
/// check (review of `names-for-panes-nobody-named`'s task 05, second
/// round) - no label or generated name can ever have this shape either,
/// so a bare part shaped like one is never a name worth searching for,
/// the same reasoning that already excludes an all-digit part.
///
/// `pub`, re-exported from the crate root (review of task 13,
/// `names-for-panes-nobody-named`), the same narrow way
/// [`crate::target::pane_part_new`] crosses the kernel/server boundary:
/// `crates/server/src/connection.rs::parse_target_pane_id` needs this
/// exact rule - an unmarked part short enough to fail it is never
/// certainly an id, just a short hex-looking coincidence - and must call
/// the kernel's own, rather than keep a second copy of R7's shape test.
#[must_use]
pub fn looks_like_a_full_identifier(s: &str) -> bool {
    s.len() >= 8 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// Whether `s` has the shape of a position (doc-15 R10's third kind,
/// `names-for-panes-nobody-named.R2`'s own length guard): not empty,
/// under eight characters, every one an ASCII digit. [`validate`]'s own
/// `is_all_digits` check is this same test, inlined, for a label instead
/// of a target part; [`looks_like_a_full_identifier`] above is its
/// mirror at the other end of R2's own boundary (eight or more
/// characters, every one hexadecimal) - together the two shapes neither
/// a label nor a name can ever be.
///
/// `pub`, re-exported from the crate root, the same narrow way
/// [`looks_like_a_full_identifier`] already crosses the kernel/server
/// boundary (review of task 12, `names-for-panes-nobody-named`):
/// `crates/server/src/dispatch/lookup.rs::incomplete_target` needs this
/// exact rule to decide whether a part it cannot otherwise resolve has a
/// scope-free form at all - a second, hand-rolled copy of the same test
/// would only need to match this one by coincidence, not by
/// construction.
#[must_use]
pub fn looks_like_a_position(s: &str) -> bool {
    !s.is_empty() && s.len() < 8 && s.chars().all(|c| c.is_ascii_digit())
}

/// Validates a label before it is stored, passing `None` through unchanged.
///
/// # Errors
///
/// Returns [`Error::InvalidLabel`] if the label contains `/`, `:` or `.`;
/// begins with `@`; is made only of digits; or is eight or more characters
/// of nothing but hexadecimal digits (R7, [`looks_like_a_full_identifier`]).
/// An empty string has no digits to be "only digits", and is left as a
/// separate, undecided question — this function does not refuse it.
pub(crate) fn validate(label: Option<String>) -> Result<Option<String>, Error> {
    match label {
        Some(label) => {
            let is_all_digits = !label.is_empty() && label.chars().all(|c| c.is_ascii_digit());
            if label.contains('/')
                || label.contains(':')
                || label.contains('.')
                || label.starts_with('@')
                || is_all_digits
                || looks_like_a_full_identifier(&label)
            {
                Err(Error::InvalidLabel(label))
            } else {
                Ok(Some(label))
            }
        }
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::{eq_ignoring_case, validate};
    use crate::error::Error;

    #[test]
    fn eq_ignoring_case_matches_labels_differing_only_by_case() {
        assert!(eq_ignoring_case("logs", "LOGS"));
        assert!(eq_ignoring_case("Logs", "logs"));
    }

    #[test]
    fn eq_ignoring_case_rejects_genuinely_different_labels() {
        assert!(!eq_ignoring_case("logs", "errors"));
    }

    #[test]
    fn rejects_a_label_containing_a_slash() {
        assert_eq!(
            validate(Some("work/logs".to_string())),
            Err(Error::InvalidLabel("work/logs".to_string()))
        );
    }

    #[test]
    fn rejects_a_label_made_only_of_digits() {
        assert_eq!(
            validate(Some("123".to_string())),
            Err(Error::InvalidLabel("123".to_string()))
        );
    }

    #[test]
    fn rejects_an_all_digit_label_under_eight_characters_the_same_as_before() {
        // Seven digits: caught by the pre-existing all-digit ban, not by
        // the new eight-or-more-hex-digit ban below, which needs eight.
        // Proves the new guard has not replaced the old one.
        assert_eq!(
            validate(Some("1234567".to_string())),
            Err(Error::InvalidLabel("1234567".to_string()))
        );
    }

    #[test]
    fn rejects_a_label_containing_a_colon() {
        assert_eq!(
            validate(Some("work:logs".to_string())),
            Err(Error::InvalidLabel("work:logs".to_string()))
        );
    }

    #[test]
    fn rejects_a_label_containing_a_dot() {
        assert_eq!(
            validate(Some("work.logs".to_string())),
            Err(Error::InvalidLabel("work.logs".to_string()))
        );
    }

    #[test]
    fn rejects_a_label_beginning_with_at() {
        assert_eq!(
            validate(Some("@logs".to_string())),
            Err(Error::InvalidLabel("@logs".to_string()))
        );
    }

    #[test]
    fn rejects_a_label_of_eight_hexadecimal_digits() {
        assert_eq!(
            validate(Some("deadbeef".to_string())),
            Err(Error::InvalidLabel("deadbeef".to_string()))
        );
    }

    #[test]
    fn rejects_a_label_of_more_than_eight_hexadecimal_digits() {
        assert_eq!(
            validate(Some("deadbeef0".to_string())),
            Err(Error::InvalidLabel("deadbeef0".to_string()))
        );
    }

    #[test]
    fn accepts_a_label_of_seven_hexadecimal_digits() {
        assert_eq!(
            validate(Some("deadbee".to_string())),
            Ok(Some("deadbee".to_string()))
        );
    }

    #[test]
    fn accepts_an_ordinary_label() {
        assert_eq!(
            validate(Some("logs".to_string())),
            Ok(Some("logs".to_string()))
        );
    }

    #[test]
    fn accepts_a_label_that_mixes_digits_and_letters() {
        assert_eq!(
            validate(Some("logs2".to_string())),
            Ok(Some("logs2".to_string()))
        );
    }

    #[test]
    fn passes_a_cleared_label_through_unchanged() {
        assert_eq!(validate(None), Ok(None));
    }
}
