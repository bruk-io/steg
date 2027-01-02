//! The `pane` noun's methods.

use crate::description::shapes::{ErrorCode, Field, Follows, Method, Returns, ValueKind};

use super::shared::{FIRST, direction, field, flag, method, program, switch, target};

/// doc-14's pane row. `status` is [`crate::Status`] (`Running`, `Finished`
/// or `Failed{exit_code}`, doc-11) or none, and `size` is columns and rows.
pub(super) fn pane_fields() -> Vec<Field> {
    vec![
        field("id", ValueKind::Text, "The pane's full identifier"),
        field("label", ValueKind::Text, "Its label, if it has one"),
        field("title", ValueKind::Text, "Its title, if it has one"),
        field(
            "kind",
            ValueKind::Choice(vec!["terminal".into()]),
            "What kind of thing it runs",
        ),
        field("cwd", ValueKind::Path, "Its program's working directory"),
        field("program", ValueKind::Text, "What runs in it"),
        field(
            "exit_code",
            ValueKind::Integer,
            "Its program's exit code, once it has ended",
        ),
        field(
            "program_status",
            ValueKind::Text,
            "The one clock-free fact about its program right now: running, or ended. \
             `exit_code` has the code",
        ),
        field(
            "status",
            ValueKind::Structured,
            "What steg knows about its program right now, if anything",
        ),
        field(
            "size",
            ValueKind::Structured,
            "Its terminal's size in whole cells, if it has one: its own declared size \
             (`pane.declare-size`) if a client has declared one directly, else its share of \
             its tab's declared size (`tab.declare-size`) by ratio if the tab has one, else \
             none at all",
        ),
        field(
            "name",
            ValueKind::Text,
            "Its name: the label if it has one, the generated name otherwise",
        ),
        field(
            "blocks_close",
            ValueKind::Boolean,
            "Whether closing it without `force` would be refused, because something is \
             running in it. Absent when the server does not say",
        ),
        field(
            "restored",
            ValueKind::Boolean,
            "Whether it was restored and nothing has been typed or sent into it since. Absent \
             when the server does not say",
        ),
        field(
            "scrollback_limit",
            ValueKind::Integer,
            "How many lines of history it keeps. Absent when the server does not say",
        ),
    ]
}

pub(super) fn pane_methods() -> Vec<Method> {
    vec![
        Method {
            name: method("pane", "list"),
            summary: "The panes of a tab".into(),
            // R112's order: the layout tree's leaves.
            details: "In the order they are laid out, left to right.".into(),
            params: vec![target(
                "The tab whose panes are listed. Defaults to the current tab",
            )],
            returns: Returns::Records {
                fields: pane_fields(),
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
            name: method("pane", "show"),
            summary: "One pane, in full".into(),
            details: String::new(),
            params: vec![target("The pane to show. Defaults to the current pane")],
            returns: Returns::Record {
                fields: pane_fields(),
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
            name: method("pane", "split"),
            summary: "Split a pane and run a program in the new one".into(),
            details: "Divides the target pane in the given direction and starts a program in the \
                      new pane. The new pane's identifier is the result, so a script can capture \
                      it."
            .into(),
            params: vec![
                target("The pane to split. Defaults to the current pane"),
                flag(
                    "direction",
                    direction(),
                    false,
                    "Which side of the target the new pane takes. Defaults to right",
                ),
                flag(
                    "cwd",
                    ValueKind::Path,
                    false,
                    "The new program's working directory",
                ),
                flag("label", ValueKind::Text, false, "A label for the new pane"),
                switch(
                    "focus",
                    "Move keyboard focus to the new pane. It does by default",
                )
                .with_off_summary("Leave keyboard focus where it is"),
                program(),
            ],
            returns: Returns::Identifier {
                of: "pane".into(),
                field: "id".into(),
            },
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
                ErrorCode::SplitTooSmall,
                ErrorCode::ProgramFailed,
            ],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("pane", "close"),
            summary: "End a pane, and whatever runs in it".into(),
            details: String::new(),
            params: vec![
                target("The pane to close. Defaults to the current pane"),
                switch("force", "Close it even though a program is still running")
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
            name: method("pane", "start"),
            summary: "Run a pane's command again, once it has ended".into(),
            details: "The same command, in the directory the pane was started in and at the \
                      size it has now. What it printed before stays, and what it prints next \
                      starts on a line of its own under that. Refused while its program is \
                      running. A pane's runs are numbered from 1, and `run` is the number of \
                      the one whose ending was seen, which the reply to `pane.attach` gives: \
                      with it, two requests made for one ending run the command once."
                .into(),
            params: vec![
                target("The pane whose program has ended. Defaults to the current pane"),
                flag(
                    "run",
                    ValueKind::Integer,
                    false,
                    "Refuse if this is not the pane's latest run, counted from 1",
                ),
            ],
            returns: Returns::Nothing,
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
                ErrorCode::ProgramRunning,
                ErrorCode::ProgramFailed,
            ],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("pane", "move"),
            summary: "Move a pane to another tab".into(),
            details: String::new(),
            params: vec![
                target("The pane to move. Defaults to the current pane"),
                flag("to", ValueKind::Target, true, "The tab to move it to"),
            ],
            returns: Returns::Nothing,
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
                ErrorCode::AlreadyInTab,
                ErrorCode::SplitTooSmall,
            ],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("pane", "set"),
            summary: "Change a pane's properties".into(),
            details: "Each property is a flag. A property left out is unchanged.".into(),
            params: vec![
                target("The pane to change. Defaults to the current pane"),
                flag("label", ValueKind::Text, false, "The pane's label"),
                switch("zoomed", "The pane fills its tab")
                    .with_off_summary("The pane goes back to its place in the layout"),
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
            name: method("pane", "unset"),
            summary: "Clear a pane's properties".into(),
            details: String::new(),
            params: vec![
                target("The pane to change. Defaults to the current pane"),
                switch("label", "Clear the pane's label")
                    .with_off_summary("Leave the label as it is (the default)"),
                switch("zoomed", "The pane goes back to its place in the layout")
                    .with_off_summary("Leave the pane as it is (the default)"),
                switch(
                    "status",
                    "Clear a finished or failed status, as dealt with. A running one stays",
                )
                .with_off_summary("Leave the status as it is (the default)"),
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
            name: method("pane", "focus"),
            summary: "Make a pane the current pane of its tab".into(),
            details: "With `direction`, the target is the pane the move starts from, and the \
                      pane that gains focus is its neighbour; at the edge of the layout focus \
                      does not move and this exits 0, and `wrap` continues from the other side."
                .into(),
            params: vec![
                target("The pane to focus, or to move from with `direction`"),
                flag("direction", direction(), false, "Which way to move focus"),
                switch(
                    "wrap",
                    "With `direction`, continue from the other side at the edge",
                )
                .with_off_summary("Stop at the edge (the default)"),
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
            name: method("pane", "resize"),
            summary: "Move the border of a pane's split".into(),
            details: "The border moves the way `direction` says, making the pane larger, or the \
                      other way when `by` is negative. It stops where a pane would be smaller \
                      than 20 columns by 4 rows, which is not an error. Refused when no client \
                      has given the tab a size yet: there are no cells to count."
                .into(),
            params: vec![
                target("The pane to resize. Defaults to the current pane"),
                flag(
                    "direction",
                    direction(),
                    true,
                    "Which side's border to move",
                ),
                flag(
                    "by",
                    ValueKind::Integer,
                    true,
                    "How far to move the border, in character cells",
                ),
            ],
            returns: Returns::Nothing,
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
                ErrorCode::NoSplitInDirection,
                ErrorCode::TabHasNoSize,
            ],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("pane", "declare-size"),
            summary: "Declare the caller's own size for a pane".into(),
            // doc-15 R91 and decision-6's rule for a tab, applied per pane: a client that draws
            // several panes itself is the authority on each one's real size, which the server's
            // ratio arithmetic cannot know (task a-window-to-work-in/28-pane-declare-size).
            details: "The size is the calling client's for the target pane, independent of its \
                      siblings and of any size declared for its tab. A pane uses the size \
                      declared for it; without one it takes its share of its tab's declared \
                      size, or has no size if the tab has none. Refused unless this connection is \
                      attached to the pane, so from the command line it always fails: a command \
                      makes a new connection each time."
                .into(),
            params: vec![
                target("The pane to declare a size for. Defaults to the current pane"),
                flag(
                    "columns",
                    ValueKind::Integer,
                    true,
                    "The declared width, in whole cells. Must be at least 1",
                ),
                flag(
                    "rows",
                    ValueKind::Integer,
                    true,
                    "The declared height, in whole cells. Must be at least 1",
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
            since: FIRST,
        },
        Method {
            name: method("pane", "swap"),
            summary: "Exchange two panes' positions".into(),
            details: String::new(),
            params: vec![
                target("The pane to swap. Defaults to the current pane"),
                flag(
                    "with",
                    ValueKind::Target,
                    true,
                    "The pane to exchange places with",
                ),
            ],
            returns: Returns::Nothing,
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
                ErrorCode::PanesNotInSameTab,
            ],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("pane", "send"),
            summary: "Send text or keys to the program in a pane".into(),
            details: "With neither `text` nor `key`, the CLI reads standard input to its end \
                      and sends that. Over the API one of them is needed. Success means the \
                      input is queued for the program, not that the program has read it. Input \
                      waits behind input the program has not yet read, Ctrl-C included."
                .into(),
            params: vec![
                target("The pane to send to. Defaults to the current pane"),
                flag("text", ValueKind::Text, false, "Text to send"),
                flag(
                    "key",
                    ValueKind::Choice(crate::keys::key_names()),
                    false,
                    // doc-2's "may be given more than once" waits on a
                    // list-valued flag kind.
                    "A key to send, by name. One key for each call",
                ),
                switch(
                    "force",
                    "Send to a restored pane that nothing has been typed or sent into yet",
                )
                .with_off_summary("Refuse to send to a restored pane (the default)"),
            ],
            returns: Returns::Nothing,
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
                ErrorCode::ProgramNotRunning,
                ErrorCode::InputNotTaken,
                ErrorCode::TimedOut,
                ErrorCode::PaneRestored,
            ],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("pane", "capture"),
            summary: "Print a pane's screen, and scrollback when asked".into(),
            // How much is kept is doc-9 R15; that an ended pane stays readable is doc-2 section 6.
            details: "Each row is plain text, with trailing whitespace trimmed, and rows are \
                      joined by a single newline. With `scrollback`, every scrollback row the \
                      server keeps comes first, oldest to newest, ahead of the screen; \
                      `pane.page` fetches scrollback a part at a time. `scrollback` returns \
                      nothing while a full-screen program has the alternate screen up: ask again \
                      once it has left. With `unwrap`, a line that wrapped is one line: nothing is put \
                      between the rows it covers, and whitespace is trimmed from the end of the \
                      line only, not of each row. A line break the program printed is kept, and \
                      so is one where a row was rewritten after it wrapped. Without `scrollback`, \
                      a line that began above the screen starts at the screen's first row. Works \
                      on a pane whose program has ended."
                .into(),
            params: vec![
                target("The pane to capture. Defaults to the current pane"),
                switch("scrollback", "Include scrollback, not just the screen")
                    .with_off_summary("Only the screen (the default)"),
                switch("unwrap", "Print a line that wrapped as one line")
                    .with_off_summary("One line for each row (the default)"),
            ],
            returns: Returns::Text,
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
            ],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("pane", "page"),
            summary: "A page of scrollback rows, by absolute row identity".into(),
            details: format!(
                "Fetches rows by their own absolute identity, not by their position on \
                 screen, so a view that is scrolled back keeps working as new output \
                 arrives: `epoch` and `offset` together name the starting row, and `rows` \
                 is how many to fetch from there. Rows that have already been pruned, or \
                 that belonged to an identity epoch that has since ended (a primary-screen \
                 resize that changes the column count starts a new one), are simply \
                 missing from the result rather than an error - asking for rows that are \
                 gone answers that they are gone. `epoch` and `offset` must each be a \
                 non-negative integer that fits a `u64`, and `rows` must be between 1 and \
                 {max_rows} (a limit on how many rows one request may ask for, not on how \
                 much scrollback exists). Any of the three outside that range is a bad \
                 request, not a value silently clamped into range. The reply can still hold \
                 fewer rows than asked for, even within that limit, when the full count \
                 would be too large to send in one reply: only an empty reply means there \
                 is nothing there - a short, non-empty one means to ask again, starting from \
                 the last row actually received, at its own offset plus one.",
                max_rows = crate::screen::MAX_PAGE_ROWS,
            ),
            params: vec![
                target("The pane to page. Defaults to the current pane"),
                flag(
                    "epoch",
                    ValueKind::Integer,
                    true,
                    "The starting row's identity epoch, as a row's own id names it",
                ),
                flag(
                    "offset",
                    ValueKind::Integer,
                    true,
                    "The starting row's position within that epoch, as a row's own id names it",
                ),
                flag(
                    "rows",
                    ValueKind::Integer,
                    true,
                    &format!(
                        "How many rows to fetch, from 1 to {}",
                        crate::screen::MAX_PAGE_ROWS
                    ),
                ),
            ],
            returns: Returns::Nested {
                of: "Page".into(),
                summary: "the rows actually found, each with its own absolute row identity".into(),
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
            name: method("pane", "find"),
            summary: "Find text in a pane, scrollback included, one part at a time".into(),
            details: format!(
                "Searches one part of the pane, from its newest row towards older ones, and \
                 answers with the matches that begin in it, newest first. Each is from the \
                 left edge of its first cell to the right edge of its last, by the row's own \
                 identity and the column. `next` is where to go on from: ask again with its \
                 `epoch`, `offset` and `column`, until it is null. How much one part reads is \
                 limited, however much the pane keeps, and one with {max_matches} matches ends \
                 at the last of them. Case is ignored. A row that wraps runs on into the next, \
                 and matches may overlap. The answer is `Gone` when the position's row has \
                 been pruned or its epoch has ended, and `AlternateScreen` while a full-screen \
                 program has that screen up. Works on a pane whose program has ended.",
                max_matches = crate::find::MAX_FIND_MATCHES,
            ),
            params: vec![
                target("The pane to search. Defaults to the current pane"),
                flag(
                    "text",
                    ValueKind::Text,
                    true,
                    &format!(
                        "The text to find, from 1 to {} characters",
                        crate::find::MAX_FIND_TEXT
                    ),
                ),
                flag(
                    "epoch",
                    ValueKind::Integer,
                    false,
                    "The identity epoch of the row to search before. Given together with \
                     offset and column, or not at all",
                ),
                flag(
                    "offset",
                    ValueKind::Integer,
                    false,
                    "That row's position within its epoch",
                ),
                flag(
                    "column",
                    ValueKind::Integer,
                    false,
                    "The column in that row to search before, counted from 0",
                ),
            ],
            returns: Returns::Nested {
                of: "Found".into(),
                summary: "the matches in this part and where to go on from, or why there are none"
                    .into(),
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
            name: method("pane", "wait"),
            summary: "Block until a named condition, then exit".into(),
            // `exit` is a condition of this method's own, not an event name such as event.watch's
            // `for` takes (doc-2 section 5).
            details: "Exits 0 once the condition is met, and prints the program's own exit code. \
                      A wait that times out is status 1, so a script can tell \"the wait \
                      failed\" from \"the program failed\"."
                .into(),
            params: vec![
                target("The pane to wait on. Defaults to the current pane"),
                flag(
                    "for",
                    ValueKind::Choice(vec!["exit".into()]),
                    true,
                    "What to wait for. `exit` is the pane's program ending",
                ),
                flag(
                    "timeout",
                    ValueKind::Integer,
                    false,
                    "Give up after this many seconds, with status 1. 0 checks once and answers at once",
                ),
            ],
            returns: Returns::Record {
                fields: vec![field(
                    "exit_code",
                    ValueKind::Integer,
                    "The program's own exit code",
                )],
            },
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
                ErrorCode::TimedOut,
            ],
            follows: Follows::Nothing,
            since: FIRST,
        },
        Method {
            name: method("pane", "attach"),
            summary: "Opens a stream to the pane's screen".into(),
            // The end of a stream is doc-14's "The end of a pane, on its stream". The command
            // exists because every method has one (R32); the stream is for the app and plugins
            // (decision-2, doc-16 R101).
            details: "The reply is the stream's id, its opening snapshot and `run`, the number \
                      of the run it shows, counted from 1; updates that follow arrive on that \
                      stream, not as this call's own output. The last update is `Ended`, sent \
                      once the pane's program exits or the pane is closed, after which the \
                      stream is closed on both sides. `steg pane attach` prints the id and the \
                      snapshot once and exits; a program that wants the stream itself uses the \
                      sdk's `Connection`."
                .into(),
            params: vec![target(
                "The pane to attach to. Defaults to the current pane",
            )],
            returns: Returns::Nested {
                of: "PaneAttached".into(),
                summary: "the new stream's id, and the pane's screen at the moment of \
                          attaching"
                    .into(),
            },
            follows: Follows::Attachment {
                item: Returns::Nested {
                    of: "ScreenUpdate".into(),
                    summary: "the rows that changed, a whole screen when a client fell \
                              behind, or the pane ending"
                        .into(),
                },
                stream_id_field: "stream".into(),
            },
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
            ],
            since: FIRST,
        },
        Method {
            name: method("pane", "detach"),
            summary: "Ends this connection's attachment to the pane".into(),
            details: "A no-op from the client's own point of view either way - the attachment \
                      is gone once this returns - but refused when this connection has no \
                      attachment to the target pane at all, so a mistaken target is not silently \
                      accepted. From the command line it always fails: a command makes a new \
                      connection each time."
                .into(),
            params: vec![target("The attached pane. Defaults to the current pane")],
            returns: Returns::Nothing,
            follows: Follows::Nothing,
            errors: vec![
                ErrorCode::BadRequest,
                ErrorCode::NoSuchTarget,
                ErrorCode::AmbiguousTarget,
                ErrorCode::NotAttached,
            ],
            since: FIRST,
        },
    ]
}
