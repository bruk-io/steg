//! The one-line description `steg` alone pairs with each noun (R7) - text
//! with no other home: `Description::nouns()` (`shapes.rs`) returns bare
//! `&str`s derived from method names, with nothing describing a noun
//! itself. Sourced verbatim from `docs/spec/doc-2 - Spec-CLI.md` section 3's
//! "What it is" column, trimmed only for `setting` (that row's own text
//! shortened to its first clause, so it reads as one line).

/// The one-line description for `noun`, or `None` if it isn't one of the
/// nine nouns `description()`'s own `*_methods()` functions cover today
/// (`mod.rs`'s own `description()`). A noun with no matching entry
/// here still prints, with a blank description rather than a panic - see
/// `main.rs`'s own `unwrap_or_default()` - and `tests::every_noun_has_a_
/// summary` is what actually enforces coverage, the same drift-prevention
/// shape R32 already gives method coverage.
pub fn noun_summary(noun: &str) -> Option<&'static str> {
    match noun {
        "session" => Some("A named, long-lived workspace on one host"),
        "tab" => Some("An ordered page within a session"),
        "pane" => Some("A region of a tab running one thing"),
        "server" => Some("The steg server on this host"),
        "event" => Some("Something the server reports as it happens"),
        "api" => Some("The API's own description, and a way to call any method"),
        "client" => Some("One connection to the server: a window of the app, a CLI call, a plugin"),
        "setting" => Some(
            "A value the server remembers, overriding its default until changed again or \
             until the server stops",
        ),
        "theme" => Some("A set of colours the terminal can be drawn with"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::description::methods::description;

    use super::noun_summary;

    /// R7's own drift guard: a noun added to `description()` with no
    /// matching entry above fails the build, the same shape
    /// `methods::tests` already gives method coverage.
    #[test]
    fn every_noun_has_a_summary() {
        for noun in description().nouns() {
            assert!(
                noun_summary(noun).is_some(),
                "noun {noun:?} has no noun_summary entry"
            );
        }
    }
}
