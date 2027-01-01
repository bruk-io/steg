//! The `session` noun's methods.

use crate::description::shapes::{ErrorCode, Field, Follows, Method, Returns, ValueKind};

use super::shared::{
    FIRST, FOURTH_ADDITION, THIRD_ADDITION, field, flag, method, program, switch, target,
};

/// The five words of [`crate::Colour`], which `methods::tests` holds them to.
pub(super) fn colour() -> ValueKind {
    ValueKind::Choice(vec![
        "violet".into(),
        "pink".into(),
        "orange".into(),
        "blue".into(),
        "green".into(),
    ])
}

/// doc-14's session row: `id`, `label`, `position`, `colour`,
/// `current_tab`. Exactly `SessionRecord`'s fields (`crate::record`) — the
/// one place this module is checked against a real type, by
/// `crate::record::tests`.
pub(super) fn session_fields() -> Vec<Field> {
    vec![
        field("id", ValueKind::Text, "The session's full identifier"),
        field("label", ValueKind::Text, "Its label, if it has one"),
        field(
            "position",
            ValueKind::Integer,
            "Its one-based position among the server's sessions",
        ),
        field("colour", colour(), "Its colour"),
        field(
            "current_tab",
            ValueKind::Text,
            "The identifier of its current tab",
        ),
        field(
            "key",
            ValueKind::Integer,
            "Its lasting key, which a restart keeps. It is not a target",
        ),
    ]
}

pub(super) fn session_methods() -> Vec<Method> {
    vec![
        Method {
            name: method("session", "list"),
            summary: "Every session on the host".into(),
            // R6's order.
            details: "One record per session, in the server's own order.".into(),
            params: Vec::new(),
            returns: Returns::Records {
                fields: session_fields(),
            },
            errors: vec![ErrorCode::BadRequest],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("session", "show"),
            summary: "One session, in full".into(),
            details: String::new(),
            params: vec![target(
                "The session to show. Defaults to the current session",
            )],
            returns: Returns::Record {
                fields: session_fields(),
            },
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
            ],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("session", "new"),
            summary: "Create a session".into(),
            details: "The target is none: a session has no parent. The new session's \
                      identifier is the result, so a script can capture it."
                .into(),
            params: vec![
                flag("label", ValueKind::Text, false, "The new session's label"),
                flag(
                    "cwd",
                    ValueKind::Path,
                    false,
                    "The new program's working directory",
                ),
                switch(
                    "focus",
                    "Move keyboard focus to the new session. It does by default",
                )
                .with_off_summary("Leave keyboard focus where it is"),
                program(),
            ],
            returns: Returns::Identifier {
                of: "session".into(),
                field: "id".into(),
            },
            errors: vec![ErrorCode::BadRequest, ErrorCode::ProgramFailed],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("session", "close"),
            summary: "End a session, and whatever runs in it".into(),
            details: String::new(),
            params: vec![
                target("The session to close. Defaults to the current session"),
                switch("force", "Close it even though programs are still running")
                    .with_off_summary("Refuse while a program is still running (the default)"),
            ],
            returns: Returns::Nothing,
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
                ErrorCode::ProgramRunning,
            ],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("session", "move"),
            summary: "Reorder a session among the server's sessions".into(),
            details: String::new(),
            params: vec![
                target("The session to move. Defaults to the current session"),
                flag(
                    "position",
                    ValueKind::Integer,
                    true,
                    "Where it goes among the server's sessions, counted from 1",
                ),
            ],
            returns: Returns::Nothing,
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
                ErrorCode::PositionOutOfRange,
            ],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("session", "set"),
            summary: "Change a session's properties".into(),
            details: "Each property is a flag. A property left out is unchanged.".into(),
            params: vec![
                target("The session to change. Defaults to the current session"),
                flag("label", ValueKind::Text, false, "The session's label"),
                flag("colour", colour(), false, "The session's colour"),
            ],
            returns: Returns::Nothing,
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
            ],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("session", "unset"),
            summary: "Clear a session's properties".into(),
            details: String::new(),
            params: vec![
                target("The session to change. Defaults to the current session"),
                switch("label", "Clear the session's label")
                    .with_off_summary("Leave the label as it is (the default)"),
            ],
            returns: Returns::Nothing,
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
            ],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("session", "focus"),
            summary: "Ask a client to show this session".into(),
            // R87. No focus the server holds changes (R88).
            details: "A request to one client. It succeeds once the request is queued: the \
                      server does not wait for the client to act on it."
                .into(),
            params: vec![
                target("The session to show. Defaults to the current session"),
                flag(
                    "client",
                    ValueKind::Target,
                    false,
                    "The client to ask. Defaults to the app's client when exactly one is \
                     connected",
                ),
            ],
            returns: Returns::Nothing,
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
                ErrorCode::NotImplementedYet,
            ],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("session", "declare-keyboard"),
            summary: "Declare whether the caller's window has the keyboard".into(),
            // doc-15 R91, `trust-full-screen-programs` R11.
            details: "Says for the target session, which the caller shows, whether the caller's \
                      window has the keyboard. The current pane of the session's current tab \
                      then has it, and a program there with focus reporting (mode 1004) on is \
                      told of each change. It is not input: no client becomes latest. Refused \
                      unless this connection is attached to a pane in the session, so from the \
                      command line it always fails: a command makes a new connection each time."
                .into(),
            params: vec![
                target("The session shown. Defaults to the current session"),
                switch("keyboard", "The window has the keyboard")
                    .with_off_summary("It does not have it (the default)"),
            ],
            returns: Returns::Nothing,
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
                ErrorCode::NotAttached,
            ],
            follows: Follows::Nothing,
            since: THIRD_ADDITION,
        },
        Method {
            name: method("session", "declare-theme-colours"),
            summary: "Declare the colours the caller's window draws with".into(),
            // `trust-full-screen-programs` R14.
            details: "Says for the target session, which the caller shows, what text and \
                      background colour the caller's window draws a terminal with. A program \
                      there that asks (OSC 10 or 11) is told those of the latest window that \
                      has said, and they are kept after it leaves. It is not input: no client \
                      becomes latest. Refused unless this connection is attached to a pane in \
                      the session, so from the command line it always fails: a command makes a \
                      new connection each time."
                .into(),
            params: vec![
                target("The session shown. Defaults to the current session"),
                flag(
                    "text",
                    ValueKind::Text,
                    true,
                    "The text colour, written #rrggbb",
                ),
                flag(
                    "background",
                    ValueKind::Text,
                    true,
                    "The background colour, written #rrggbb",
                ),
            ],
            returns: Returns::Nothing,
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
                ErrorCode::NotAttached,
            ],
            follows: Follows::Nothing,
            since: FOURTH_ADDITION,
        },
    ]
}
