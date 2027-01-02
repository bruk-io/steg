//! The `event` noun's methods, and the events this build describes.

use crate::description::shapes::{ErrorCode, Event, Follows, Method, Returns, ValueKind};

use super::shared::{FIRST, SECOND_ADDITION, SIXTH_ADDITION, field, flag, method, switch, target};

pub(super) fn event_methods(event_names: &[String]) -> Vec<Method> {
    vec![Method {
        name: method("event", "watch"),
        summary: "Subscribe to events, after reading the tree once".into(),
        // The tree is a `TreeSnapshot`, the sdk's own type for it (decision-1, TASK-1.46).
        details: "The reply is the tree: every session, with its tabs, each with its panes, \
                      as of the moment the watch began. Every event after it is one record: \
                      which event it is, and its own fields. A setting has no session of its \
                      own, so a setting change reaches every watch whose `for` allows it, \
                      whatever session is watched. `timeout` is kept by the client: the server \
                      accepts it and leaves the subscription open until the connection ends."
            .into(),
        params: vec![
            target("The session to watch. Defaults to the current session"),
            flag(
                "for",
                ValueKind::Choice(event_names.to_vec()),
                false,
                "Which events to keep, filtered on the server. Defaults to every event",
            ),
            flag(
                "timeout",
                ValueKind::Integer,
                false,
                "Stop watching after this many seconds, with status 1",
            ),
            switch("all", "Every session on the host, not just the target's")
                .with_off_summary("Only the target's own session (the default)"),
        ],
        returns: Returns::Nested {
            of: "TreeSnapshot".into(),
            summary: "Every session, with its tabs, each with its panes, as of the moment \
                      this subscription began"
                .into(),
        },
        follows: Follows::Events(Returns::Records {
            fields: vec![
                field("event", ValueKind::Text, "The event's name"),
                field(
                    "data",
                    ValueKind::Structured,
                    "The event's own fields, as a JSON object",
                ),
            ],
        }),
        errors: vec![
            ErrorCode::BadRequest,
            ErrorCode::NoSuchTarget,
            ErrorCode::AmbiguousTarget,
        ],
        since: FIRST,
    }]
}

/// doc-8 R38's M1 events: session, tab and pane created, closed and
/// focused; terminal working directory, title, bell, exit and program
/// status changed; a session's label or colour changed. `setting.changed`, `tab.layout_changed`
/// and `pane.changed` are not among R38's own M1 names; doc-14 asks for the last two.
pub(super) fn events() -> Vec<Event> {
    let path_fields = || {
        vec![
            field("session", ValueKind::Text, "The session on this path"),
            field("tab", ValueKind::Text, "The tab on this path"),
            field("pane", ValueKind::Text, "The pane on this path"),
        ]
    };

    vec![
        Event {
            name: "session.created".into(),
            summary: "A session was created".into(),
            fields: vec![
                field("id", ValueKind::Text, "The new session's identifier"),
                field("label", ValueKind::Text, "Its label, if it has one"),
            ],
            since: FIRST,
        },
        Event {
            name: "session.closed".into(),
            summary: "A session ended, and with it every tab and pane in it".into(),
            fields: vec![field("id", ValueKind::Text, "The session's identifier")],
            since: FIRST,
        },
        Event {
            name: "session.changed".into(),
            summary: "A session's label, colour or position changed".into(),
            fields: vec![
                field("id", ValueKind::Text, "The session's identifier"),
                field("label", ValueKind::Text, "Its label now, if it has one"),
                field("colour", super::session::colour(), "Its colour now"),
                field(
                    "position",
                    ValueKind::Integer,
                    "Its one-based position among the sessions now",
                ),
            ],
            since: FIRST,
        },
        Event {
            name: "tab.created".into(),
            summary: "A tab was created".into(),
            fields: vec![
                field("id", ValueKind::Text, "The new tab's identifier"),
                field("session", ValueKind::Text, "The session it was created in"),
                field("label", ValueKind::Text, "Its label, if it has one"),
            ],
            since: FIRST,
        },
        Event {
            name: "tab.changed".into(),
            summary: "A tab's label or position changed".into(),
            fields: vec![
                field("id", ValueKind::Text, "The tab's identifier"),
                field("label", ValueKind::Text, "Its label now, if it has one"),
                field(
                    "position",
                    ValueKind::Integer,
                    "Its one-based position among its session's tabs now",
                ),
            ],
            since: SECOND_ADDITION,
        },
        Event {
            name: "tab.closed".into(),
            summary: "A tab ended, and with it every pane in it".into(),
            fields: vec![field("id", ValueKind::Text, "The tab's identifier")],
            since: FIRST,
        },
        Event {
            name: "tab.focused".into(),
            summary: "A tab became the current tab of its session, whatever caused it".into(),
            fields: path_fields(),
            since: FIRST,
        },
        Event {
            name: "tab.layout_changed".into(),
            summary:
                "A tab's layout changed: a split, a close, a move, a swap, a resize, or a pane \
                      filling the tab or no longer filling it"
                    .into(),
            fields: vec![
                field("tab", ValueKind::Text, "The tab"),
                field(
                    "layout",
                    ValueKind::Structured,
                    "Its new layout, whole, as its own JSON shape",
                ),
                field(
                    "zoomed",
                    ValueKind::Text,
                    "The pane that fills the tab, if any",
                ),
            ],
            since: FIRST,
        },
        Event {
            name: "pane.created".into(),
            summary: "A pane was created".into(),
            fields: vec![
                field("id", ValueKind::Text, "The new pane's identifier"),
                field("tab", ValueKind::Text, "The tab it was created in"),
                field("label", ValueKind::Text, "Its label, if it has one"),
            ],
            since: FIRST,
        },
        Event {
            name: "pane.closed".into(),
            summary: "A pane ended, and with it whatever ran in it".into(),
            fields: vec![field("id", ValueKind::Text, "The pane's identifier")],
            since: FIRST,
        },
        Event {
            name: "pane.changed".into(),
            summary: "A pane's label changed".into(),
            fields: vec![
                field("id", ValueKind::Text, "The pane's identifier"),
                field("label", ValueKind::Text, "Its label now, if it has one"),
                field(
                    "name",
                    ValueKind::Text,
                    "The name it goes by now: its label, or else its generated one",
                ),
            ],
            since: FIRST,
        },
        Event {
            name: "pane.focused".into(),
            summary: "A pane became the current pane of its tab, whatever caused it. When its tab \
                      became current with it, `tab.focused` says both"
                .into(),
            fields: path_fields(),
            since: FIRST,
        },
        Event {
            name: "pane.cwd_changed".into(),
            summary: "A pane's program changed its working directory".into(),
            fields: vec![
                field("pane", ValueKind::Text, "The pane"),
                field("cwd", ValueKind::Path, "Its new working directory"),
            ],
            since: FIRST,
        },
        Event {
            name: "pane.title_changed".into(),
            summary: "A pane's program changed its title".into(),
            fields: vec![
                field("pane", ValueKind::Text, "The pane"),
                field("title", ValueKind::Text, "Its new title"),
            ],
            since: FIRST,
        },
        Event {
            name: "pane.bell".into(),
            summary: "A pane's program rang the bell".into(),
            fields: vec![field("pane", ValueKind::Text, "The pane")],
            since: FIRST,
        },
        Event {
            name: "pane.exited".into(),
            summary: "A pane's program ended".into(),
            fields: vec![
                field("pane", ValueKind::Text, "The pane"),
                field("exit_code", ValueKind::Integer, "The program's exit code"),
            ],
            since: FIRST,
        },
        Event {
            name: "pane.status_changed".into(),
            summary: "A pane's status changed".into(),
            fields: vec![
                field("pane", ValueKind::Text, "The pane"),
                field(
                    "status",
                    ValueKind::Structured,
                    "The new status, as its own JSON shape, or none",
                ),
            ],
            since: FIRST,
        },
        Event {
            name: "pane.copied".into(),
            summary: "A pane's program copied text. Only a client viewing the pane's session \
                      is sent this"
                .into(),
            fields: vec![
                field("pane", ValueKind::Text, "The pane"),
                field("text", ValueKind::Text, "What the program copied"),
            ],
            since: SIXTH_ADDITION,
        },
        Event {
            name: "setting.changed".into(),
            summary: "A setting's value changed".into(),
            fields: vec![
                field("name", ValueKind::Text, "The setting's name"),
                field("value", ValueKind::Text, "Its new value"),
            ],
            since: FIRST,
        },
    ]
}
