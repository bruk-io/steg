//! What stopping the running server ends, and what comes back, in the words every client uses.

/// What the running server says comes back after it is stopped. A server that says nothing
/// about restoring brings nothing back, so that is the default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ComesBack {
    #[default]
    Nothing,
}

/// What a restart of the running server ends, as a clause to put in a sentence.
#[must_use]
pub const fn what_a_restart_ends(comes_back: ComesBack) -> &'static str {
    match comes_back {
        ComesBack::Nothing => {
            "every session, tab, split and running program ends, and none of them comes back"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ComesBack, what_a_restart_ends};

    #[test]
    fn a_server_that_says_nothing_about_restoring_is_told_as_losing_everything() {
        assert_eq!(
            what_a_restart_ends(ComesBack::default()),
            "every session, tab, split and running program ends, and none of them comes back"
        );
    }
}
