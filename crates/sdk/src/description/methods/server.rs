//! The `server` noun's methods.

use crate::description::shapes::{ErrorCode, Field, Follows, Method, Returns, ValueKind};

use super::shared::{FIRST, field, method, switch};

pub(super) fn server_fields() -> Vec<Field> {
    vec![
        field("version", ValueKind::Text, "The server's own version"),
        field(
            "uptime",
            ValueKind::Integer,
            "How long it has been running, in seconds",
        ),
        field("sessions", ValueKind::Integer, "How many sessions it holds"),
        field(
            "clients",
            ValueKind::Integer,
            "How many clients are connected",
        ),
        field(
            "build_commit",
            ValueKind::Text,
            "The commit it was built from, empty outside a git checkout",
        ),
        field(
            "build_changed",
            ValueKind::Boolean,
            "Whether its source had uncommitted changes",
        ),
        field(
            "build_time",
            ValueKind::Integer,
            "When it was built, in milliseconds since 1970",
        ),
        field(
            "save_error",
            ValueKind::Text,
            "Why saving the layout is failing, empty when it is saved",
        ),
        field(
            "not_restored",
            ValueKind::Text,
            "Why the saved layout found at start could not be used, empty otherwise",
        ),
        field(
            "not_restored_file",
            ValueKind::Text,
            "Where that unused layout file is, empty otherwise",
        ),
        field(
            "restores",
            ValueKind::Boolean,
            "Whether the next server brings the sessions, tabs and splits back",
        ),
        field(
            "restored_sessions",
            ValueKind::Integer,
            "How many sessions it restored when it started",
        ),
        field(
            "restored_panes",
            ValueKind::Integer,
            "How many panes it restored when it started",
        ),
    ]
}

pub(super) fn server_methods() -> Vec<Method> {
    vec![
        Method {
            name: method("server", "show"),
            summary: "The server's own state".into(),
            details: String::new(),
            params: Vec::new(),
            returns: Returns::Record {
                fields: server_fields(),
            },
            errors: vec![ErrorCode::BadRequest],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("server", "start"),
            summary: "Start the server, with no clients attached".into(),
            // doc-8 R99. `steg server start --on-demand` is what the sdk's local-socket provider
            // runs (TASK-1.70).
            details: "Stays up with no clients, and so does a server that was already running, \
                      however it was started. With `on_demand`, it is the kind a client starts \
                      when it finds no server: it stops itself after 30 seconds with no sessions \
                      and no clients."
                .into(),
            params: vec![
                switch(
                    "on_demand",
                    "Start as an on-demand server, which stops itself after 30 seconds with \
                     no sessions and no clients, rather than staying up until \
                     told to stop",
                )
                .with_off_summary("Stay up until told to stop (the default)"),
            ],
            returns: Returns::Nothing,
            errors: vec![ErrorCode::BadRequest],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("server", "stop"),
            summary: "Stop the server".into(),
            details: String::new(),
            params: vec![
                switch("force", "Stop it even though sessions exist")
                    .with_off_summary("Refuse while sessions exist (the default)"),
            ],
            returns: Returns::Nothing,
            errors: vec![ErrorCode::BadRequest, ErrorCode::ProgramRunning],
            follows: Follows::Nothing,
            since: FIRST,
        },
    ]
}
