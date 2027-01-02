//! What can go wrong asking the tree to do something.

use std::fmt;

use steg_sdk::{ClientId, Direction, PaneId, SessionId, TabId};

use crate::target::Candidate;

/// An error from an operation on the tree.
///
/// One variant per thing a caller can tell apart (rust.md).
///
/// Not `Copy` (the former derive, kept while every variant was a plain id
/// or two `usize`s): `InvalidLabel`, `LabelCollidesWithPaneName`,
/// `InvalidTargetPath`, `TargetNotFound`, `TargetAmbiguous` and
/// `IncompleteTarget` each own a `String` or a `Vec`, and nothing in this
/// crate relies on `Error` being `Copy` — every use is `?`,
/// `.ok_or(...)`, `.expect(...)` or `assert_eq!`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No session in the tree has this id.
    SessionNotFound(SessionId),
    /// No tab in the tree has this id.
    TabNotFound(TabId),
    /// No pane in the tree has this id.
    PaneNotFound(PaneId),
    /// A move or reorder was asked to place something at a position beyond
    /// the end of its siblings.
    PositionOutOfRange {
        /// How many siblings there are to place it among.
        len: usize,
        /// The position that was asked for, counted from zero.
        position: usize,
    },
    /// A label contained `/`, `:` or `.`, began with `@`, was made only of
    /// digits, or was eight or more hexadecimal digits (doc-2 section 4,
    /// R7; see `label::validate`).
    InvalidLabel(String),
    /// A new label equalled another pane's current name - generated or
    /// chosen (R7). New information, not a reuse of `InvalidLabel`, which
    /// is about a label's own shape, never about what else holds it.
    LabelCollidesWithPaneName {
        /// The label that was asked for.
        label: String,
        /// The other pane that already holds it as its name.
        holder: PaneId,
    },
    /// A target path had the wrong number of `/`-separated segments, or an
    /// empty one — bad usage (doc-2 section 6's status 2), never "matched
    /// nothing" (status 3): an empty segment can never come from a real
    /// id, label, position or suffix.
    InvalidTargetPath(String),
    /// A target's part matched nothing at that level (doc-15 R10). Carries
    /// every candidate at that level, so a caller can show what it could
    /// have meant.
    TargetNotFound {
        /// The part that was tried.
        part: String,
        /// Every candidate at that level.
        candidates: Vec<Candidate>,
    },
    /// A target's part matched more than one thing at the first kind that
    /// matched at all (doc-15 R10: "An ambiguous target is an error, never
    /// a guess"). Carries only the candidates that matched.
    TargetAmbiguous {
        /// The part that was tried.
        part: String,
        /// The candidates that matched.
        candidates: Vec<Candidate>,
    },
    /// A new-grammar target (`names-for-panes-nobody-named`) left out a
    /// session or a tab part, no scope-free match (the `@` sigil, or R6's
    /// whole-server name fallback) applied or succeeded, and the caller
    /// gave no default for the part still missing - decided here, by the
    /// kernel, only after every such alternative has already been tried
    /// (review of task 05's own pull request: a caller must not refuse
    /// this before the kernel is even asked, since a scope-free target
    /// often needs no default at all).
    IncompleteTarget {
        /// The whole target string, as given.
        part: String,
        /// Which context the resolution still needed: `"session"` or
        /// `"tab"`.
        needs: &'static str,
    },
    /// A split (or a move to another tab, which splits the target tab's
    /// current pane the same way) would leave a pane under doc-15 R100's
    /// floor of 20 columns by 4 rows.
    SplitTooSmall {
        /// The pane that was asked to be divided.
        pane: PaneId,
    },
    /// A resize named a pane with no split bordering it on that side
    /// (R113's ancestor walk found nothing).
    NoSplitInDirection {
        /// The pane a resize was asked to act from.
        pane: PaneId,
        /// The side with no bordering split.
        direction: Direction,
    },
    /// A resize counted in cells was asked of a tab no client has given a
    /// size, so there are no cells to count.
    TabHasNoSize(TabId),
    /// A swap was asked of two panes that are not both in the same tab
    /// (R9: that is "moved to another tab", a different capability).
    PanesNotInSameTab {
        /// The first pane named.
        a: PaneId,
        /// The second pane named.
        b: PaneId,
    },
    /// A move named a target tab that is already this pane's own tab.
    AlreadyInTab {
        /// The pane that was asked to move.
        pane: PaneId,
        /// The tab it is already in.
        tab: TabId,
    },
    /// The terminal engine (`ghostty-vt`) failed (TASK-1.39).
    Engine(ghostty_vt::Error),
    /// `Tree::start_program` was called on a pane that already has one
    /// (doc-15 R97; TASK-1.40). A pane's program is started exactly once;
    /// running the same command again is `Tree::restart_program`.
    ProgramAlreadyStarted(PaneId),
    /// `Tree::record_exit` was called on a pane with no program yet.
    ProgramNotStarted(PaneId),
    /// `Tree::restart_program` was called on a pane whose program has not
    /// ended (including a pane with no program yet at all - there is
    /// nothing to restart either way).
    ProgramStillRunning(PaneId),
    /// `Tree::restart_program` was called on a pane started as a plain
    /// shell: a shell pane closes when it exits (R97), rather than
    /// offering anything to restart.
    ShellCannotRestart(PaneId),
    /// No client in the tree has this id.
    ClientNotFound(ClientId),
    /// A client was asked to stop viewing, or send input on, a pane it is
    /// not attached to (TASK-1.42).
    ClientNotViewingPane {
        /// The client that was asked.
        client: ClientId,
        /// The pane it is not attached to.
        pane: PaneId,
    },
    /// A client declared a size for a tab without being attached to any
    /// pane in that tab's session (TASK-1.42: a client must view before it
    /// declares, matching doc-14's "at attach and whenever...").
    ClientNotViewingTab {
        /// The client that was asked.
        client: ClientId,
        /// The tab it has no attachment in.
        tab: TabId,
    },
    /// A client said whether its window has the keyboard in a session it is attached to no pane
    /// of.
    ClientNotViewingSession {
        /// The client that was asked.
        client: ClientId,
        /// The session it has no attachment in.
        session: SessionId,
    },
    /// No setting in `steg_sdk::settings()` has this name (R80; TASK-1.48).
    UnknownSetting(String),
    /// A setting's value did not match its own declared kind
    /// (`steg_sdk::settings()`; TASK-1.48).
    InvalidSettingValue {
        /// The setting's name.
        name: String,
        /// The value that was given.
        value: String,
        /// What the setting's own rule says it takes, when it says.
        reason: Option<String>,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::SessionNotFound(id) => write!(f, "no session with id {id}"),
            Error::TabNotFound(id) => write!(f, "no tab with id {id}"),
            Error::PaneNotFound(id) => write!(f, "no pane with id {id}"),
            Error::PositionOutOfRange { len, position } => {
                // `position` is an index; a person counts from one (doc-2 section 4).
                let position = position + 1;
                write!(f, "position {position} is out of range for {len} siblings")
            }
            Error::InvalidLabel(label) => {
                write!(
                    f,
                    "{label:?} is not a valid label: a label may not contain '/', ':' or '.', \
                     begin with '@', be made only of digits, or be eight or more hexadecimal \
                     digits"
                )
            }
            Error::LabelCollidesWithPaneName { label, holder } => {
                write!(f, "{label:?} is already pane {holder}'s current name")
            }
            Error::InvalidTargetPath(path) => {
                // `names-for-panes-nobody-named` task 07 (R1): a part
                // containing `/` - the removed grammar's own separator -
                // gets the task's own prescribed wording, naming what to
                // type instead; every other cause of this same variant
                // (an empty part, an embedded `:` where none belongs, and
                // so on) keeps the generic text, unchanged.
                if path.starts_with("steg://") {
                    write!(
                        f,
                        "{path:?} is not a valid target: the only host steg:// knows is `local`, \
                         as in `steg://local/work:2`"
                    )
                } else if path.contains('/') {
                    write!(
                        f,
                        "{path:?} is not a valid target: use ':' between a session and what \
                         follows it, '.' between a tab and a pane, never '/'"
                    )
                } else {
                    write!(f, "{path:?} is not a valid target path")
                }
            }
            Error::TargetNotFound { part, candidates } => {
                // Task 12, item 1: a sigil lookup (`target::sigil_not_
                // found`) reaches this same variant - same `ErrorCode`,
                // `NoSuchTarget`, not changed by this - both when the
                // text after `@` fails to parse as hexadecimal at all
                // (`@zz`, a bare `@`) and when it parses fine but
                // matches no id. The two are different problems: the
                // first never ran a search at all, so "matches
                // nothing" - true, but reads as though a
                // search ran and found nothing, hiding the more useful
                // fact that the text itself could not even be read as
                // an id. Told apart here, from `part` alone (no new
                // field, no new variant - every other arm's own shape is
                // unchanged): `part` is the only thing that is ever
                // `@`-prefixed and reaches `TargetNotFound` at all
                // (`sigil_not_found`'s own doc), so re-trying the same
                // hex parse the sigil lookup itself just failed is exact,
                // not a guess.
                // Quoted with backticks, not `{part:?}`'s own double
                // quotes, to match `crates/server/src/dispatch/
                // lookup.rs`'s own new messages (review of this task's
                // own pull request, third nit: one style for the same
                // situation - chosen here since the review's own three
                // rewordings all use it, and it is what `incomplete_
                // target`'s pre-existing text already used). Carries the
                // same pre-existing exposure that text already had:
                // unlike `{:?}`, a backtick does not escape a literal
                // backtick in `part` itself.
                if let Some(hex) = part.strip_prefix('@')
                    && u64::from_str_radix(hex, 16).is_err()
                {
                    write!(
                        f,
                        "the text after '@' in `{part}` is not hexadecimal, so it cannot be \
                         read as an identifier"
                    )
                } else if candidates.is_empty() {
                    // An identifier has no candidates, so there is nothing to count.
                    write!(f, "{part:?} matches nothing")
                } else {
                    write!(
                        f,
                        "{part:?} matches nothing among {} candidate(s)",
                        candidates.len()
                    )
                }
            }
            Error::TargetAmbiguous { part, candidates } => {
                write!(
                    f,
                    "{part:?} matches {} candidates, not one",
                    candidates.len()
                )
            }
            Error::IncompleteTarget { part, needs } => {
                write!(f, "{part:?} needs a {needs}, and none was given")
            }
            Error::SplitTooSmall { pane } => {
                write!(
                    f,
                    "splitting pane {pane} would leave a pane under the floor"
                )
            }
            Error::NoSplitInDirection { pane, direction } => {
                let side = match direction {
                    Direction::Left => "on its left side",
                    Direction::Right => "on its right side",
                    Direction::Up => "above it",
                    Direction::Down => "below it",
                };
                write!(f, "pane {pane} has no split {side}")
            }
            Error::TabHasNoSize(tab) => {
                write!(
                    f,
                    "tab {tab} has no size yet, so its cells cannot be counted: no client has shown it"
                )
            }
            Error::PanesNotInSameTab { a, b } => {
                write!(f, "panes {a} and {b} are not in the same tab")
            }
            Error::AlreadyInTab { pane, tab } => {
                write!(f, "pane {pane} is already in tab {tab}")
            }
            Error::Engine(cause) => write!(f, "the terminal engine failed: {cause}"),
            Error::ProgramAlreadyStarted(pane) => {
                write!(f, "pane {pane} already has a program")
            }
            Error::ProgramNotStarted(pane) => {
                write!(f, "pane {pane} has no program yet")
            }
            Error::ProgramStillRunning(pane) => {
                write!(
                    f,
                    "pane {pane}'s program has not ended, so it cannot be restarted"
                )
            }
            Error::ShellCannotRestart(pane) => {
                write!(
                    f,
                    "pane {pane} is a plain shell, which closes rather than restarting"
                )
            }
            Error::ClientNotFound(id) => write!(f, "no client with id {id}"),
            Error::ClientNotViewingPane { client, pane } => {
                write!(f, "client {client} is not attached to pane {pane}")
            }
            Error::ClientNotViewingTab { client, tab } => {
                write!(
                    f,
                    "client {client} is not attached to any pane in tab {tab}"
                )
            }
            Error::ClientNotViewingSession { client, session } => {
                write!(
                    f,
                    "client {client} is not attached to any pane in session {session}"
                )
            }
            Error::UnknownSetting(name) => write!(f, "no setting named {name:?}"),
            Error::InvalidSettingValue {
                name,
                value,
                reason,
            } => {
                write!(f, "{value:?} is not a valid value for {name:?}")?;
                match reason {
                    Some(reason) => write!(f, ": {reason}"),
                    None => Ok(()),
                }
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Engine(cause) => Some(cause),
            Error::SessionNotFound(_)
            | Error::TabNotFound(_)
            | Error::PaneNotFound(_)
            | Error::PositionOutOfRange { .. }
            | Error::InvalidLabel(_)
            | Error::LabelCollidesWithPaneName { .. }
            | Error::InvalidTargetPath(_)
            | Error::TargetNotFound { .. }
            | Error::TargetAmbiguous { .. }
            | Error::IncompleteTarget { .. }
            | Error::SplitTooSmall { .. }
            | Error::NoSplitInDirection { .. }
            | Error::TabHasNoSize(_)
            | Error::PanesNotInSameTab { .. }
            | Error::AlreadyInTab { .. }
            | Error::ProgramAlreadyStarted(_)
            | Error::ProgramNotStarted(_)
            | Error::ProgramStillRunning(_)
            | Error::ShellCannotRestart(_)
            | Error::ClientNotFound(_)
            | Error::ClientNotViewingPane { .. }
            | Error::ClientNotViewingTab { .. }
            | Error::ClientNotViewingSession { .. }
            | Error::UnknownSetting(_)
            | Error::InvalidSettingValue { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use steg_sdk::{Direction, PaneId};

    use super::Error;

    #[test]
    fn a_position_out_of_range_is_named_as_a_person_counts_it() {
        let error = Error::PositionOutOfRange {
            len: 3,
            position: 98,
        };
        assert_eq!(
            error.to_string(),
            "position 99 is out of range for 3 siblings"
        );
    }

    #[test]
    fn a_missing_split_is_named_by_its_side() {
        let error = Error::NoSplitInDirection {
            pane: PaneId::from_raw(0x27),
            direction: Direction::Left,
        };
        assert_eq!(
            error.to_string(),
            "pane 00000027 has no split on its left side"
        );
    }

    #[test]
    fn a_wrong_host_is_told_which_one_there_is() {
        let message = Error::InvalidTargetPath("steg://other/@b".into()).to_string();
        assert!(
            message.contains("the only host steg:// knows is `local`"),
            "{message}"
        );
    }
}
