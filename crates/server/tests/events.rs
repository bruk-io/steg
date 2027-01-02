//! TASK-1.46: the tree snapshot, subscribing, and this task's own events,
//! proved over a real socket with the sdk's own `Connection` - the same
//! shape `routing.rs` already uses for its own real-connection proofs.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see dispatch/main.rs's own comment"
)]

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use steg_sdk::{
    ClientKind, Colour, Connection, ErrorCode, Incoming, Response, SessionTree, TreeEvent,
    TreeSnapshot, WireRole as Role, description, parse_server_hello,
};
use steg_server::{LoginShell, ServerConfig, Stopper, serve};

#[path = "support/mod.rs"]
mod support;
use support::{ScopedTempDir, run_bounded, scoped_socket_path};

/// Same reasoning as `routing.rs`'s own `test_login`: a working `PATH` is
/// required (TASK-1.87) for any test here that starts a real program.
fn test_login() -> LoginShell {
    LoginShell {
        argv0: "/bin/sh".to_string(),
        home: std::env::temp_dir().to_str().unwrap().to_string(),
        user: None,
        base_env: vec![(
            std::ffi::OsString::from("PATH"),
            std::env::var_os("PATH").unwrap_or_default(),
        )],
    }
}

fn start_server() -> (ScopedTempDir, PathBuf, Stopper, std::thread::JoinHandle<()>) {
    let (socket_dir, socket_path) = scoped_socket_path("s.sock");
    let config = ServerConfig {
        socket_path: Some(socket_path.clone()),
        handshake_timeout: Duration::from_secs(5),
        login: test_login(),
        ..ServerConfig::default()
    };
    let stop = Stopper::new();
    let handle = {
        let config = config.clone();
        let stop = stop.clone();
        std::thread::spawn(move || {
            let _ = serve(&config, &stop, None);
        })
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if UnixStream::connect(&socket_path).is_ok() {
            break;
        }
        assert!(Instant::now() < deadline, "server never started accepting");
        std::thread::sleep(Duration::from_millis(5));
    }
    (socket_dir, socket_path, stop, handle)
}

fn stop_server(stop: &Stopper, handle: std::thread::JoinHandle<()>) {
    stop.stop();
    run_bounded(
        "the server thread to end after stop()",
        READ_DEADLINE,
        move || {
            handle.join().expect("the server thread should not panic");
        },
    );
}

/// Same shape as `routing.rs`'s own `connect_and_handshake`.
fn connect_and_handshake(socket_path: &std::path::Path) -> (UnixStream, Connection) {
    let mut stream = UnixStream::connect(socket_path).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let hello_bytes = Connection::send_hello("events-test-client", ClientKind::Cli, None);
    stream.write_all(&hello_bytes).unwrap();

    let mut connection = Connection::new(Role::Client, description());
    let hello_reply = loop {
        if let Some(incoming) = connection.poll() {
            match incoming {
                Incoming::Hello(payload) => break payload,
                other @ (Incoming::Request { .. }
                | Incoming::Reply { .. }
                | Incoming::Event { .. }
                | Incoming::UnknownEvent { .. }
                | Incoming::StreamControl { .. }
                | Incoming::Data { .. }
                | Incoming::UnknownStream { .. }
                | Incoming::Malformed(_)) => {
                    panic!("expected the server's hello reply, got {other:?}")
                }
            }
        }
        let mut buf = [0_u8; 4096];
        let n = stream
            .read(&mut buf)
            .expect("reading the server's hello reply");
        assert!(n > 0, "server closed before replying to the hello");
        connection.receive(&buf[..n]);
    };
    parse_server_hello(&hello_reply).expect("a matching protocol version should be accepted");
    (stream, connection)
}

/// One deadline for the whole wait - `routing.rs`'s own flood test found
/// a per-read bound alone lets the total time grow without one.
const READ_DEADLINE: Duration = Duration::from_secs(10);

fn read_reply(stream: &mut UnixStream, connection: &mut Connection, id: u64) -> Response {
    let deadline = Instant::now() + READ_DEADLINE;
    loop {
        if let Some(Incoming::Reply {
            id: reply_id,
            response,
        }) = connection.poll()
        {
            assert_eq!(reply_id, id, "the reply must carry the id this call minted");
            return response;
        }
        assert!(Instant::now() < deadline, "timed out waiting for a reply");
        let mut buf = [0_u8; 65536];
        let n = stream.read(&mut buf).expect("reading the reply");
        assert!(n > 0, "server closed before replying");
        connection.receive(&buf[..n]);
    }
}

fn read_event(stream: &mut UnixStream, connection: &mut Connection) -> TreeEvent {
    let deadline = Instant::now() + READ_DEADLINE;
    loop {
        match connection.poll() {
            Some(Incoming::Event { name, body }) => {
                return TreeEvent::parse(&name, body).expect("a described event parses");
            }
            Some(other) => panic!("expected an event, got {other:?}"),
            None => {}
        }
        assert!(Instant::now() < deadline, "timed out waiting for an event");
        let mut buf = [0_u8; 65536];
        let n = stream.read(&mut buf).expect("reading the event");
        assert!(n > 0, "server closed before sending an event");
        connection.receive(&buf[..n]);
    }
}

/// Subscribes (`event.watch`) and reads the reply as a `TreeSnapshot` -
/// the one call every test below that needs a subscription starts with.
fn subscribe(
    stream: &mut UnixStream,
    connection: &mut Connection,
    target: Option<&str>,
    for_: Option<&str>,
    all: bool,
) -> TreeSnapshot {
    let (id, bytes) = connection.watch(target, for_, all).expect("a valid watch");
    stream.write_all(&bytes).unwrap();
    match read_reply(stream, connection, id) {
        Response::Ok(value) => serde_json::from_value(value).expect("a TreeSnapshot"),
        Response::Error(error) => panic!("event.watch failed: {error:?}"),
    }
}

fn call(
    stream: &mut UnixStream,
    connection: &mut Connection,
    method: &str,
    params: Map<String, Value>,
) -> Response {
    let (id, bytes) = connection.call(method, params).expect("a valid call");
    stream.write_all(&bytes).unwrap();
    read_reply(stream, connection, id)
}

fn ok_id(response: Response) -> String {
    match response {
        Response::Ok(value) => value["id"].as_str().unwrap().to_string(),
        Response::Error(error) => panic!("expected success, got {error:?}"),
    }
}

// --- AC #1: the snapshot --------------------------------------------------

#[test]
fn subscribing_to_a_fresh_server_replies_with_an_empty_tree() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);

    let snapshot = subscribe(&mut stream, &mut connection, None, None, true);

    assert_eq!(snapshot.sessions, Vec::new());
    stop_server(&stop, handle);
}

// --- AC #2: creation, outermost first -------------------------------------

#[test]
fn session_new_emits_session_created_tab_created_and_pane_created_in_order() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(&mut sub_stream, &mut sub_connection, None, None, true);

    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let session_id = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));

    let first = read_event(&mut sub_stream, &mut sub_connection);
    let TreeEvent::SessionCreated { id, .. } = &first else {
        panic!("expected session.created first, got {first:?}");
    };
    assert_eq!(id.to_string(), session_id);

    let second = read_event(&mut sub_stream, &mut sub_connection);
    assert!(
        matches!(second, TreeEvent::TabCreated { .. }),
        "expected tab.created second, got {second:?}"
    );

    let third = read_event(&mut sub_stream, &mut sub_connection);
    assert!(
        matches!(third, TreeEvent::PaneCreated { .. }),
        "expected pane.created third, got {third:?}"
    );

    stop_server(&stop, handle);
}

// --- AC #2: closure, innermost first ---------------------------------------

#[test]
/// Two tabs, two panes each (the plan's own proof, not the one-tab-one
/// -pane shape a first draft of this test used, which cannot show order
/// *across* tabs at all) - every pane closed, then its own tab, repeated
/// per tab in the session's own order, then the session itself.
fn session_close_emits_the_whole_cascade_innermost_first() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let session_id = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));
    // The session's own default tab (position 1), split into two panes.
    let mut split_params = Map::new();
    split_params.insert("target".to_string(), json!(format!("{session_id}:1.1")));
    split_params.insert("direction".to_string(), json!("right"));
    call(
        &mut client_stream,
        &mut client_connection,
        "pane.split",
        split_params,
    );
    // A second tab, also split into two panes.
    let mut tab_params = Map::new();
    tab_params.insert("target".to_string(), json!(session_id.clone()));
    let second_tab = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "tab.new",
        tab_params,
    ));
    let mut split_params = Map::new();
    split_params.insert(
        "target".to_string(),
        json!(format!("{session_id}:{second_tab}.1")),
    );
    split_params.insert("direction".to_string(), json!("right"));
    call(
        &mut client_stream,
        &mut client_connection,
        "pane.split",
        split_params,
    );

    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(&mut sub_stream, &mut sub_connection, None, None, true);

    let mut params = Map::new();
    params.insert("target".to_string(), json!(session_id.clone()));
    // session.new's own default program is a shell, which is "running"
    // until it exits - force is needed, the same as any other close of a
    // session with a live program in it.
    params.insert("force".to_string(), json!(true));
    let response = call(
        &mut client_stream,
        &mut client_connection,
        "session.close",
        params,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    // First tab: both its panes, then itself.
    let first = read_event(&mut sub_stream, &mut sub_connection);
    assert!(matches!(first, TreeEvent::PaneClosed { .. }), "{first:?}");
    let second = read_event(&mut sub_stream, &mut sub_connection);
    assert!(matches!(second, TreeEvent::PaneClosed { .. }), "{second:?}");
    let third = read_event(&mut sub_stream, &mut sub_connection);
    assert!(
        matches!(third, TreeEvent::TabClosed { .. }),
        "expected the first tab's own tab.closed third, got {third:?}"
    );
    // Second tab: both its panes, then itself.
    let fourth = read_event(&mut sub_stream, &mut sub_connection);
    assert!(matches!(fourth, TreeEvent::PaneClosed { .. }), "{fourth:?}");
    let fifth = read_event(&mut sub_stream, &mut sub_connection);
    assert!(matches!(fifth, TreeEvent::PaneClosed { .. }), "{fifth:?}");
    let sixth = read_event(&mut sub_stream, &mut sub_connection);
    let TreeEvent::TabClosed { id } = sixth else {
        panic!("expected the second tab's own tab.closed sixth, got {sixth:?}");
    };
    assert_eq!(id.to_string(), second_tab);
    // Finally, the session itself.
    let seventh = read_event(&mut sub_stream, &mut sub_connection);
    let TreeEvent::SessionClosed { id } = seventh else {
        panic!("expected session.closed seventh, got {seventh:?}");
    };
    assert_eq!(id.to_string(), session_id);
    assert_nothing_arrives_within(
        &mut sub_stream,
        &mut sub_connection,
        Duration::from_millis(300),
    );

    stop_server(&stop, handle);
}

/// Important review finding: `pane.close` on the last pane of a tab that
/// is *not* the last tab in its session must still emit `tab.closed` for
/// the tab the kernel's own cascade also removed (R94) - the session
/// must not close, since another tab remains.
#[test]
fn pane_close_on_the_last_pane_of_a_tab_that_is_not_the_last_tab_closes_the_tab_too() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let session_id = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));
    let mut tab_params = Map::new();
    tab_params.insert("target".to_string(), json!(session_id.clone()));
    let second_tab = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "tab.new",
        tab_params,
    ));

    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(&mut sub_stream, &mut sub_connection, None, None, true);

    // The second tab's own one pane, by position - closing it is closing
    // that tab's last pane, so the tab closes too, but the session must
    // not (the first tab still holds it open).
    let mut close_params = Map::new();
    close_params.insert(
        "target".to_string(),
        json!(format!("{session_id}:{second_tab}.1")),
    );
    close_params.insert("force".to_string(), json!(true));
    let response = call(
        &mut client_stream,
        &mut client_connection,
        "pane.close",
        close_params,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    let first = read_event(&mut sub_stream, &mut sub_connection);
    assert!(matches!(first, TreeEvent::PaneClosed { .. }), "{first:?}");
    let second = read_event(&mut sub_stream, &mut sub_connection);
    let TreeEvent::TabClosed { id } = second else {
        panic!("expected tab.closed second, got {second:?}");
    };
    assert_eq!(id.to_string(), second_tab);
    // The tab closed was the current one (R114).
    let third = read_event(&mut sub_stream, &mut sub_connection);
    assert!(matches!(third, TreeEvent::TabFocused { .. }), "{third:?}");
    assert_nothing_arrives_within(
        &mut sub_stream,
        &mut sub_connection,
        Duration::from_millis(300),
    );

    stop_server(&stop, handle);
}

/// Important review finding, the case the review itself reproduced
/// against a running server: `pane.close` on the last pane of the *last*
/// tab in a session must cascade all three events, in order - before this
/// fix, only `pane.closed` was ever emitted, though the kernel's own
/// `close_pane` already reported the tab and the session closing too.
#[test]
fn pane_close_on_the_last_pane_of_the_last_tab_closes_pane_tab_and_session_in_order() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let session_id = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));

    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(&mut sub_stream, &mut sub_connection, None, None, true);

    let mut close_params = Map::new();
    close_params.insert("target".to_string(), json!(format!("{session_id}:1.1")));
    close_params.insert("force".to_string(), json!(true));
    let response = call(
        &mut client_stream,
        &mut client_connection,
        "pane.close",
        close_params,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    let first = read_event(&mut sub_stream, &mut sub_connection);
    assert!(matches!(first, TreeEvent::PaneClosed { .. }), "{first:?}");
    let second = read_event(&mut sub_stream, &mut sub_connection);
    assert!(matches!(second, TreeEvent::TabClosed { .. }), "{second:?}");
    let third = read_event(&mut sub_stream, &mut sub_connection);
    let TreeEvent::SessionClosed { id } = third else {
        panic!("expected session.closed third, got {third:?}");
    };
    assert_eq!(id.to_string(), session_id);
    assert_nothing_arrives_within(
        &mut sub_stream,
        &mut sub_connection,
        Duration::from_millis(300),
    );

    stop_server(&stop, handle);
}

/// Important review finding, the mirror case on `tab.close`: closing the
/// last tab of a session must emit every one of its own panes closed,
/// then the tab, then the session, in that order.
#[test]
fn tab_close_on_the_last_tab_closes_its_panes_then_the_tab_then_the_session() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let session_id = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));
    let mut split_params = Map::new();
    split_params.insert("target".to_string(), json!(format!("{session_id}:1.1")));
    split_params.insert("direction".to_string(), json!("right"));
    call(
        &mut client_stream,
        &mut client_connection,
        "pane.split",
        split_params,
    );

    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(&mut sub_stream, &mut sub_connection, None, None, true);

    let mut close_params = Map::new();
    close_params.insert("target".to_string(), json!(format!("{session_id}:1")));
    close_params.insert("force".to_string(), json!(true));
    let response = call(
        &mut client_stream,
        &mut client_connection,
        "tab.close",
        close_params,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    let first = read_event(&mut sub_stream, &mut sub_connection);
    assert!(matches!(first, TreeEvent::PaneClosed { .. }), "{first:?}");
    let second = read_event(&mut sub_stream, &mut sub_connection);
    assert!(matches!(second, TreeEvent::PaneClosed { .. }), "{second:?}");
    let third = read_event(&mut sub_stream, &mut sub_connection);
    assert!(matches!(third, TreeEvent::TabClosed { .. }), "{third:?}");
    let fourth = read_event(&mut sub_stream, &mut sub_connection);
    let TreeEvent::SessionClosed { id } = fourth else {
        panic!("expected session.closed fourth, got {fourth:?}");
    };
    assert_eq!(id.to_string(), session_id);
    assert_nothing_arrives_within(
        &mut sub_stream,
        &mut sub_connection,
        Duration::from_millis(300),
    );

    stop_server(&stop, handle);
}

/// Important review finding, the second round: `pane.move` can empty its
/// source tab exactly as `pane.close` can (R94's own cascade,
/// `Tree::move_pane_to_tab`'s `source_tab_closed`) - here the session the
/// tab belonged to still holds another tab, so only `tab.closed` fires,
/// never `session.closed`. No `pane.closed` either: the pane is not
/// closed, it has moved into another tab, whose new layout says so.
#[test]
fn pane_move_emptying_a_tab_that_is_not_the_sessions_last_closes_only_the_tab() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let session_id = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));
    let mut show_params = Map::new();
    show_params.insert("target".to_string(), json!(format!("{session_id}:1")));
    let first_tab = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "tab.show",
        show_params,
    ));
    let mut tab_params = Map::new();
    tab_params.insert("target".to_string(), json!(session_id.clone()));
    let second_tab = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "tab.new",
        tab_params,
    ));

    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(&mut sub_stream, &mut sub_connection, None, None, true);

    // The first tab's own one pane (by position), moved into the second
    // tab - emptying the first tab, which is not this session's last.
    let mut move_params = Map::new();
    move_params.insert("target".to_string(), json!(format!("{session_id}:1.1")));
    move_params.insert(
        "to".to_string(),
        json!(format!("{session_id}:{second_tab}")),
    );
    let response = call(
        &mut client_stream,
        &mut client_connection,
        "pane.move",
        move_params,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    let first = read_event(&mut sub_stream, &mut sub_connection);
    let TreeEvent::TabClosed { id } = first else {
        panic!("expected tab.closed first, got {first:?}");
    };
    assert_eq!(id.to_string(), first_tab);
    let gained = read_event(&mut sub_stream, &mut sub_connection);
    assert!(
        matches!(gained, TreeEvent::TabLayoutChanged { .. }),
        "{gained:?}"
    );
    let current = read_event(&mut sub_stream, &mut sub_connection);
    assert!(
        matches!(current, TreeEvent::PaneFocused { .. }),
        "{current:?}"
    );
    assert_nothing_arrives_within(
        &mut sub_stream,
        &mut sub_connection,
        Duration::from_millis(300),
    );

    stop_server(&stop, handle);
}

/// The mirror case: the tab `pane.move` empties is the session's *last*
/// tab, so the cascade goes all the way - `tab.closed` then
/// `session.closed`, innermost first, same rule as every close path.
#[test]
fn pane_move_emptying_the_sessions_last_tab_closes_the_tab_then_the_session() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let source_session = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));
    let target_session = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));

    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(&mut sub_stream, &mut sub_connection, None, None, true);

    // The source session's only pane, in its only tab, moved into the
    // target session's own default tab - emptying and closing the source
    // tab, which was the source session's last, so the source session
    // closes too.
    let mut move_params = Map::new();
    move_params.insert("target".to_string(), json!(format!("{source_session}:1.1")));
    move_params.insert("to".to_string(), json!(format!("{target_session}:1")));
    let response = call(
        &mut client_stream,
        &mut client_connection,
        "pane.move",
        move_params,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    let first = read_event(&mut sub_stream, &mut sub_connection);
    assert!(matches!(first, TreeEvent::TabClosed { .. }), "{first:?}");
    let second = read_event(&mut sub_stream, &mut sub_connection);
    let TreeEvent::SessionClosed { id } = second else {
        panic!("expected session.closed second, got {second:?}");
    };
    assert_eq!(id.to_string(), source_session);
    let gained = read_event(&mut sub_stream, &mut sub_connection);
    assert!(
        matches!(gained, TreeEvent::TabLayoutChanged { .. }),
        "{gained:?}"
    );
    let current = read_event(&mut sub_stream, &mut sub_connection);
    assert!(
        matches!(current, TreeEvent::PaneFocused { .. }),
        "{current:?}"
    );
    assert_nothing_arrives_within(
        &mut sub_stream,
        &mut sub_connection,
        Duration::from_millis(300),
    );

    stop_server(&stop, handle);
}

// --- AC #2: focus, whole path -----------------------------------------------

#[test]
fn tab_focus_emits_tab_focused_with_the_whole_path() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let session_id = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));
    let mut tab_params = Map::new();
    tab_params.insert("target".to_string(), json!(session_id));
    let tab_id = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "tab.new",
        tab_params,
    ));

    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(&mut sub_stream, &mut sub_connection, None, None, true);

    // Every connection has no context today (`Context::none`, confirmed
    // by reading `dispatch/mod.rs`) - a bare, single-segment tab target
    // needs a session to scope it within (doc-2 section 4's own grammar),
    // so the full `session/tab` path is given explicitly rather than
    // relying on a context fallback this connection does not have.
    let mut focus_params = Map::new();
    focus_params.insert(
        "target".to_string(),
        json!(format!("{session_id}:{tab_id}")),
    );
    let response = call(
        &mut client_stream,
        &mut client_connection,
        "tab.focus",
        focus_params,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    let event = read_event(&mut sub_stream, &mut sub_connection);
    let TreeEvent::TabFocused { session, tab, .. } = event else {
        panic!("expected tab.focused, got {event:?}");
    };
    assert_eq!(session.to_string(), session_id);
    assert_eq!(tab.to_string(), tab_id);

    stop_server(&stop, handle);
}

// --- AC #3: narrowed by name and by session --------------------------------

#[test]
fn a_filter_by_name_keeps_only_that_event() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let session_id = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));

    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(
        &mut sub_stream,
        &mut sub_connection,
        Some(&session_id),
        Some("tab.created"),
        false,
    );

    let mut tab_params = Map::new();
    tab_params.insert("target".to_string(), json!(session_id));
    call(
        &mut client_stream,
        &mut client_connection,
        "tab.new",
        tab_params,
    );

    // Only tab.created should arrive - pane.created, also caused by this
    // same request, must never reach a subscriber filtered to one name.
    let event = read_event(&mut sub_stream, &mut sub_connection);
    assert!(
        matches!(event, TreeEvent::TabCreated { .. }),
        "expected only tab.created, got {event:?}"
    );
    assert_nothing_arrives_within(
        &mut sub_stream,
        &mut sub_connection,
        Duration::from_millis(300),
    );

    stop_server(&stop, handle);
}

#[test]
fn a_filter_by_session_excludes_another_sessions_events() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let watched_session = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));
    let other_session = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));

    let (mut narrow_stream, mut narrow_connection) = connect_and_handshake(&socket_path);
    subscribe(
        &mut narrow_stream,
        &mut narrow_connection,
        Some(&watched_session),
        None,
        false,
    );
    let (mut wide_stream, mut wide_connection) = connect_and_handshake(&socket_path);
    subscribe(&mut wide_stream, &mut wide_connection, None, None, true);

    let mut tab_params = Map::new();
    tab_params.insert("target".to_string(), json!(other_session));
    call(
        &mut client_stream,
        &mut client_connection,
        "tab.new",
        tab_params,
    );

    // The narrowly-subscribed connection must see nothing from the other
    // session; the `--all` one must see both of its creation events.
    assert_nothing_arrives_within(
        &mut narrow_stream,
        &mut narrow_connection,
        Duration::from_millis(300),
    );
    let first = read_event(&mut wide_stream, &mut wide_connection);
    assert!(matches!(first, TreeEvent::TabCreated { .. }), "{first:?}");
    let second = read_event(&mut wide_stream, &mut wide_connection);
    assert!(
        matches!(second, TreeEvent::PaneCreated { .. }),
        "{second:?}"
    );

    stop_server(&stop, handle);
}

/// `a-window-to-work-in` task 10's own "Done when" criterion, literally: a connection
/// subscribed with `event.watch --for <one of the six>` and a target session, no `--all`,
/// receives that event when it is broadcast for that session and not when broadcast for a
/// different one. Task 10's own real subscription passes no `for` at all (its own pull
/// request's departure - `Filter::name` is one `ValueKind::Choice` value, never a list), so
/// this proves the mechanism that subscription still relies on (`Filter::matches` needs
/// both `name_ok` and `scope_ok`), narrowed by name here only because the criterion's own
/// text asks for exactly that shape.
#[test]
fn a_filter_by_name_and_session_together_excludes_the_same_name_on_another_session() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let watched_session = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));
    let other_session = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));

    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(
        &mut sub_stream,
        &mut sub_connection,
        Some(&watched_session),
        Some("pane.closed"),
        false,
    );

    // The other session's own pane closes with the exact name this subscription is
    // watching for - narrowed out by session alone, so nothing must arrive.
    let mut close_other = Map::new();
    close_other.insert("target".to_string(), json!(format!("{other_session}:1.1")));
    close_other.insert("force".to_string(), json!(true));
    let response = call(
        &mut client_stream,
        &mut client_connection,
        "pane.close",
        close_other,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");
    assert_nothing_arrives_within(
        &mut sub_stream,
        &mut sub_connection,
        Duration::from_millis(300),
    );

    // The watched session's own pane closes with the same name - both halves of the
    // filter now match, so this one must arrive.
    let mut close_watched = Map::new();
    close_watched.insert(
        "target".to_string(),
        json!(format!("{watched_session}:1.1")),
    );
    close_watched.insert("force".to_string(), json!(true));
    let response = call(
        &mut client_stream,
        &mut client_connection,
        "pane.close",
        close_watched,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    let event = read_event(&mut sub_stream, &mut sub_connection);
    assert!(
        matches!(event, TreeEvent::PaneClosed { .. }),
        "expected pane.closed for the watched session, got {event:?}"
    );

    stop_server(&stop, handle);
}

/// Asserts nothing further arrives on `stream` within `bound` - checking
/// `connection`'s own already-decoded buffer *first*, not just whether
/// new bytes land on the raw socket: a single `read()` can (and does)
/// pull the bytes of more than one queued frame in one call, so a frame
/// already fully received and sitting inside `connection`'s own decoder,
/// never drained by an earlier `poll()` call, would otherwise go
/// unnoticed here - found exactly that way while building this test.
fn assert_nothing_arrives_within(
    stream: &mut UnixStream,
    connection: &mut Connection,
    bound: Duration,
) {
    if let Some(incoming) = connection.poll() {
        panic!("expected nothing, but connection already had this buffered: {incoming:?}");
    }
    stream.set_read_timeout(Some(bound)).unwrap();
    let mut buf = [0_u8; 65536];
    match stream.read(&mut buf) {
        Ok(0) => {}
        Ok(n) => {
            connection.receive(&buf[..n]);
            let incoming = connection.poll();
            panic!("expected nothing, got {n} bytes decoding to {incoming:?}");
        }
        Err(err) => assert_eq!(
            err.kind(),
            std::io::ErrorKind::WouldBlock,
            "expected a plain timeout, got {err:?}"
        ),
    }
}

// --- AC #1/#3: ending a subscription is disconnecting ----------------------

#[test]
fn disconnecting_ends_a_subscription_with_no_panic_and_no_further_broadcast() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);

    {
        let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
        subscribe(&mut sub_stream, &mut sub_connection, None, None, true);
        // Dropped here: the connection closes, same as a real client
        // disconnecting.
    }

    // A real mutation right after - the server must not panic or block
    // broadcasting to a subscriber that is already gone.
    let response = call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    stop_server(&stop, handle);
}

// --- AC #3: a slow subscriber is closed, never blocked on ------------------
//
// Proved at the unit level, in `runtime/events.rs`'s own test module
// (`a_slow_subscribers_connection_is_shut_down_once_its_queue_is_full`),
// not here: driving `Outbound`'s own `CONTROL_CAP` (256) to genuinely
// overflow needs the writer thread to never drain it at all, which is
// deterministic and immediate with a direct `broadcast` call in a tight
// loop, and flaky here - tried first, real-socket, pipelining thousands of
// requests to out-race a real writer thread and a real OS socket buffer of
// an unknown, platform-dependent size, which is exactly the instability
// this comment is warning the next reader away from repeating.

// --- AC #1: atomicity - the reply always precedes any event, under a race -

#[test]
fn the_snapshots_reply_always_precedes_any_event_under_a_real_race() {
    let (_socket_dir, socket_path, stop, handle) = start_server();

    for _ in 0..20 {
        let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
        let (mut mutator_stream, mut mutator_connection) = connect_and_handshake(&socket_path);

        // Both threads start as close together as `Barrier` can manage,
        // so the mutation genuinely can land before, during or after
        // this connection's own subscribe - never only "after", which
        // would prove nothing about the race.
        let barrier = Arc::new(Barrier::new(2));
        let mutate_barrier = Arc::clone(&barrier);
        let mutator = std::thread::spawn(move || {
            mutate_barrier.wait();
            call(
                &mut mutator_stream,
                &mut mutator_connection,
                "session.new",
                Map::new(),
            )
        });

        barrier.wait();
        let (id, bytes) = sub_connection.watch(None, None, true).unwrap();
        sub_stream.write_all(&bytes).unwrap();

        // The very first thing decoded off this connection must be the
        // reply (the tree), never an event - proving this by reading the
        // first `Incoming` directly, not by calling the `subscribe`
        // helper (which would itself only ever look for a reply and so
        // could not catch an event arriving first).
        let first = loop {
            if let Some(incoming) = sub_connection.poll() {
                break incoming;
            }
            let mut buf = [0_u8; 65536];
            let n = sub_stream.read(&mut buf).unwrap();
            assert!(n > 0);
            sub_connection.receive(&buf[..n]);
        };
        let snapshot = match first {
            Incoming::Reply {
                id: reply_id,
                response: Response::Ok(value),
            } => {
                assert_eq!(reply_id, id);
                serde_json::from_value::<TreeSnapshot>(value).unwrap()
            }
            Incoming::Reply {
                response: Response::Error(error),
                ..
            } => panic!("event.watch failed: {error:?}"),
            other @ (Incoming::Hello(_)
            | Incoming::Request { .. }
            | Incoming::Event { .. }
            | Incoming::UnknownEvent { .. }
            | Incoming::StreamControl { .. }
            | Incoming::Data { .. }
            | Incoming::UnknownStream { .. }
            | Incoming::Malformed(_)) => {
                panic!("expected the reply first, got {other:?} instead")
            }
        };

        let new_session_id = ok_id(run_bounded(
            "the mutator thread to finish creating the racing session",
            READ_DEADLINE,
            move || mutator.join().unwrap(),
        ));

        // Exactly once: either the race's own session (with its own tab
        // and pane - `session.new` mints all three atomically, so either
        // the whole triple is in the snapshot or none of it is) is
        // already in the snapshot (it won the race to the lock), or its
        // own three creation events and its focus arrive right after (never zero,
        // never duplicated).
        let in_snapshot = snapshot
            .sessions
            .iter()
            .any(|session: &SessionTree| session.session.id.to_string() == new_session_id);
        if !in_snapshot {
            let first = read_event(&mut sub_stream, &mut sub_connection);
            let TreeEvent::SessionCreated { id, .. } = first else {
                panic!("expected session.created, got {first:?}");
            };
            assert_eq!(id.to_string(), new_session_id);
            let second = read_event(&mut sub_stream, &mut sub_connection);
            assert!(matches!(second, TreeEvent::TabCreated { .. }), "{second:?}");
            let third = read_event(&mut sub_stream, &mut sub_connection);
            assert!(matches!(third, TreeEvent::PaneCreated { .. }), "{third:?}");
            let fourth = read_event(&mut sub_stream, &mut sub_connection);
            assert!(matches!(fourth, TreeEvent::TabFocused { .. }), "{fourth:?}");
        }
        assert_nothing_arrives_within(
            &mut sub_stream,
            &mut sub_connection,
            Duration::from_millis(100),
        );
    }

    stop_server(&stop, handle);
}

// --- No periodic wake-up: a quiet window produces nothing ------------------

#[test]
fn a_quiet_window_produces_nothing_and_a_change_right_after_produces_exactly_one_event() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let session_id = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));
    let mut tab_params = Map::new();
    tab_params.insert("target".to_string(), json!(session_id.clone()));
    let other_tab = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "tab.new",
        tab_params,
    ));

    // Subscribed only after every creation event above has already
    // happened - `tab.focus` below is the one, single event this test
    // is actually about; `session.new`/`tab.new` legitimately produce
    // three and two events respectively (proven by their own tests), so
    // neither belongs in a test asserting "exactly one".
    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(&mut sub_stream, &mut sub_connection, None, None, true);

    assert_nothing_arrives_within(
        &mut sub_stream,
        &mut sub_connection,
        Duration::from_millis(500),
    );

    let mut focus_params = Map::new();
    focus_params.insert(
        "target".to_string(),
        json!(format!("{session_id}:{other_tab}")),
    );
    call(
        &mut client_stream,
        &mut client_connection,
        "tab.focus",
        focus_params,
    );
    let event = read_event(&mut sub_stream, &mut sub_connection);
    assert!(matches!(event, TreeEvent::TabFocused { .. }), "{event:?}");
    assert_nothing_arrives_within(
        &mut sub_stream,
        &mut sub_connection,
        Duration::from_millis(300),
    );

    stop_server(&stop, handle);
}

// --- setting.changed: scope-free, this task's own §6/§7 --------------------

/// Proof: `setting.set` on `appearance` (the one setting that already
/// exists - `cursor-animation` does not exist until task 06) broadcasts
/// `setting.changed` to a subscriber watching with `--all`/`session:
/// None`, never scoped to any session - unlike every other event here.
///
/// Negative control: deleting the one call to `emit_setting_changed_event`
/// in `runtime/mod.rs`'s own dispatch arm makes this test fail - nothing
/// ever broadcasts `setting.changed` at all. Swapping `broadcast_to_every_
/// subscriber` for the existing, session-scoped `broadcast` does *not*
/// make it fail: with this subscription's own `filter.session` already
/// `None` (`--all`), `Filter::matches`'s own `scope_ok` is vacuously true
/// regardless of what scope a session-scoped `broadcast` is given, so
/// that particular swap cannot tell the two functions apart here -
/// `a_session_scoped_subscriber_still_receives_setting_changed`, below,
/// is the test that swap actually fails against. Both runs, posted on
/// the pull request.
#[test]
fn setting_set_broadcasts_setting_changed_to_every_subscriber_regardless_of_session() {
    let (_socket_dir, socket_path, stop, handle) = start_server();

    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(
        &mut sub_stream,
        &mut sub_connection,
        None,
        Some("setting.changed"),
        true,
    );

    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let mut set_params = Map::new();
    set_params.insert("target".to_string(), json!("appearance"));
    set_params.insert("value".to_string(), json!("dark"));
    let response = call(
        &mut client_stream,
        &mut client_connection,
        "setting.set",
        set_params,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    let event = read_event(&mut sub_stream, &mut sub_connection);
    assert_eq!(
        event,
        TreeEvent::SettingChanged {
            name: "appearance".into(),
            value: "dark".into(),
        }
    );

    stop_server(&stop, handle);
}

/// `the-cursor-animates-by-default` R4: the same, for `cursor-animation`.
#[test]
fn setting_set_on_cursor_animation_broadcasts_setting_changed() {
    let (_socket_dir, socket_path, stop, handle) = start_server();

    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(
        &mut sub_stream,
        &mut sub_connection,
        None,
        Some("setting.changed"),
        true,
    );

    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let mut set_params = Map::new();
    set_params.insert("target".to_string(), json!("cursor-animation"));
    set_params.insert("value".to_string(), json!("off"));
    let response = call(
        &mut client_stream,
        &mut client_connection,
        "setting.set",
        set_params,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    let event = read_event(&mut sub_stream, &mut sub_connection);
    assert_eq!(
        event,
        TreeEvent::SettingChanged {
            name: "cursor-animation".into(),
            value: "off".into(),
        }
    );

    stop_server(&stop, handle);
}

/// The other verb §5 names: `setting.unset` reverts `appearance` to its
/// own registry default (`system`, `crates/kernel/src/setting.rs`'s own
/// `unset_after_set_reverts_to_the_default`) - and broadcasts that
/// *resulting* value, read from `state.settings.value_of` after dispatch,
/// never from the request's own params (`setting.unset` carries no
/// `value` at all, unlike `setting.set`).
#[test]
fn setting_unset_broadcasts_setting_changed_with_the_reverted_default() {
    let (_socket_dir, socket_path, stop, handle) = start_server();

    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let mut set_params = Map::new();
    set_params.insert("target".to_string(), json!("appearance"));
    set_params.insert("value".to_string(), json!("dark"));
    let response = call(
        &mut client_stream,
        &mut client_connection,
        "setting.set",
        set_params,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    // Subscribed only after the `set` above, so the one event this test
    // is about is the only one it has to read.
    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(
        &mut sub_stream,
        &mut sub_connection,
        None,
        Some("setting.changed"),
        true,
    );

    let mut unset_params = Map::new();
    unset_params.insert("target".to_string(), json!("appearance"));
    let response = call(
        &mut client_stream,
        &mut client_connection,
        "setting.unset",
        unset_params,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    let event = read_event(&mut sub_stream, &mut sub_connection);
    assert_eq!(
        event,
        TreeEvent::SettingChanged {
            name: "appearance".into(),
            value: "system".into(),
        }
    );

    stop_server(&stop, handle);
}

/// `keep-more-scrollback` R1: the setting is shown, listed, set and unset as the others are.
#[test]
fn scrollback_lines_is_10000_on_a_new_server_and_set_and_unset_each_say_it_changed() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(
        &mut sub_stream,
        &mut sub_connection,
        None,
        Some("setting.changed"),
        true,
    );
    let mut ask = |method: &str, params: Value| {
        let params = params.as_object().expect("named parameters").clone();
        match call(&mut client_stream, &mut client_connection, method, params) {
            Response::Ok(value) => value,
            Response::Error(error) => panic!("{method} failed: {error:?}"),
        }
    };
    let record =
        |value: &str| json!({"name": "scrollback-lines", "value": value, "default": "10000"});
    let target = json!({"target": "scrollback-lines"});
    let listed = |list: &Value| {
        list.as_array()
            .unwrap()
            .iter()
            .find(|record| record["name"] == json!("scrollback-lines"))
            .cloned()
            .expect("listed")
    };

    assert_eq!(ask("setting.show", target.clone()), record("10000"));
    assert_eq!(listed(&ask("setting.list", json!({}))), record("10000"));

    for (method, params, value) in [
        (
            "setting.set",
            json!({"target": "scrollback-lines", "value": "50000"}),
            "50000",
        ),
        ("setting.unset", target.clone(), "10000"),
    ] {
        ask(method, params);
        assert_eq!(
            read_event(&mut sub_stream, &mut sub_connection),
            TreeEvent::SettingChanged {
                name: "scrollback-lines".into(),
                value: value.into(),
            }
        );
        assert_eq!(ask("setting.show", target.clone()), record(value));
        assert_eq!(listed(&ask("setting.list", json!({}))), record(value));
    }

    stop_server(&stop, handle);
}

/// `keep-more-scrollback` R10: a chosen limit lasts until the server stops.
#[test]
fn a_new_server_does_not_remember_the_scrollback_lines_of_the_last() {
    let show = |socket_path: &std::path::Path, set: Option<&str>| {
        let (mut stream, mut connection) = connect_and_handshake(socket_path);
        let mut params = Map::new();
        params.insert("target".to_string(), json!("scrollback-lines"));
        if let Some(value) = set {
            let mut set_params = params.clone();
            set_params.insert("value".to_string(), json!(value));
            let response = call(&mut stream, &mut connection, "setting.set", set_params);
            assert!(matches!(response, Response::Ok(_)), "{response:?}");
        }
        match call(&mut stream, &mut connection, "setting.show", params) {
            Response::Ok(record) => record["value"].clone(),
            Response::Error(error) => panic!("{error:?}"),
        }
    };

    let (_first_dir, first_path, stop, handle) = start_server();
    assert_eq!(show(&first_path, Some("50000")), json!("50000"));
    stop_server(&stop, handle);

    let (_second_dir, second_path, stop, handle) = start_server();
    assert_eq!(show(&second_path, None), json!("10000"));
    stop_server(&stop, handle);
}

/// C2's own asymmetry, proven against a subscriber that is *not* `--all`,
/// with `filter.session` set to one real session, never checked for a
/// setting change (spec.md's own "a deliberate asymmetry from every
/// other event"). The primary proof above already uses `--all`/`session:
/// None`, which the task's own text names for its negative control - but
/// `Filter::matches`'s own `scope_ok` is vacuously true whenever `self.
/// session` is `None`, regardless of the `scope` a session-scoped
/// `broadcast` is given, so that control cannot actually tell `broadcast`
/// and `broadcast_to_every_subscriber` apart for a `--all` subscriber.
/// This test, subscribed to one session and never `--all`, is what a
/// session-scoped `broadcast` call (wrong `scope`) really fails against -
/// see this test's own negative control, posted on the pull request.
#[test]
fn a_session_scoped_subscriber_still_receives_setting_changed() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    let session_id = ok_id(call(
        &mut client_stream,
        &mut client_connection,
        "session.new",
        Map::new(),
    ));

    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(
        &mut sub_stream,
        &mut sub_connection,
        Some(&session_id),
        Some("setting.changed"),
        false,
    );

    let mut set_params = Map::new();
    set_params.insert("target".to_string(), json!("appearance"));
    set_params.insert("value".to_string(), json!("dark"));
    let response = call(
        &mut client_stream,
        &mut client_connection,
        "setting.set",
        set_params,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    let event = read_event(&mut sub_stream, &mut sub_connection);
    assert_eq!(
        event,
        TreeEvent::SettingChanged {
            name: "appearance".into(),
            value: "dark".into(),
        }
    );

    stop_server(&stop, handle);
}

/// Changes a session, or asks for what it already has.
fn change(
    (stream, connection): &mut (UnixStream, Connection),
    method: &str,
    session: &str,
    property: (&str, Value),
) {
    let params = Map::from_iter([
        ("target".to_owned(), json!(session)),
        (property.0.to_owned(), property.1),
    ]);
    let response = call(stream, connection, method, params);
    assert!(matches!(response, Response::Ok(_)), "{response:?}");
}

/// A session's label and colour, whoever changed them, reach one client that watches it and one
/// that watches every session. A request that changes neither tells nobody, and neither does
/// another session's change reach the first. Each of those is followed by a change that is told
/// of, which has then to be the next event.
#[test]
fn session_changed_reaches_every_watching_client_and_only_when_something_changed() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let mut client = connect_and_handshake(&socket_path);
    let [first, second] = [(), ()].map(|()| {
        ok_id(call(
            &mut client.0,
            &mut client.1,
            "session.new",
            Map::new(),
        ))
    });
    let mut one = connect_and_handshake(&socket_path);
    subscribe(&mut one.0, &mut one.1, Some(&first), None, false);
    let mut all = connect_and_handshake(&socket_path);
    subscribe(&mut all.0, &mut all.1, None, None, true);

    let told = |label: Option<&str>, colour: Colour| TreeEvent::SessionChanged {
        id: first.parse().expect("an identifier"),
        label: label.map(str::to_owned),
        colour,
        position: Some(1),
    };
    let steps = [
        ("session.set", ("label", json!("work")), true),
        ("session.set", ("label", json!("work")), false),
        ("session.set", ("colour", json!("green")), true),
        ("session.set", ("colour", json!("green")), false),
        ("session.unset", ("label", json!(true)), true),
        ("session.unset", ("label", json!(true)), false),
        ("session.set", ("colour", json!("pink")), true),
    ];
    let mut expected = [
        told(Some("work"), Colour::Violet),
        told(Some("work"), Colour::Green),
        told(None, Colour::Green),
        told(None, Colour::Pink),
    ]
    .into_iter();
    for (method, property, is_told) in steps {
        change(&mut client, method, &first, property);
        if is_told {
            let event = expected.next().expect("one for each");
            assert_eq!(read_event(&mut one.0, &mut one.1), event);
            assert_eq!(read_event(&mut all.0, &mut all.1), event);
        }
    }

    change(
        &mut client,
        "session.set",
        &second,
        ("colour", json!("blue")),
    );
    change(
        &mut client,
        "session.set",
        &first,
        ("colour", json!("orange")),
    );
    let last = told(None, Colour::Orange);
    assert_eq!(read_event(&mut one.0, &mut one.1), last);
    let other = read_event(&mut all.0, &mut all.1);
    assert!(
        matches!(&other, TreeEvent::SessionChanged { id, .. } if id.to_string() == second),
        "{other:?}"
    );
    assert_eq!(read_event(&mut all.0, &mut all.1), last);
    stop_server(&stop, handle);
}

/// A move tells of each session whose place it changed, and of no other. Closing one tells only
/// that it closed.
#[test]
fn moving_a_session_tells_the_new_place_of_each_that_shifted() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let mut client = connect_and_handshake(&socket_path);
    let [first, second, third] = [(), (), ()].map(|()| {
        ok_id(call(
            &mut client.0,
            &mut client.1,
            "session.new",
            Map::new(),
        ))
    });
    let mut all = connect_and_handshake(&socket_path);
    subscribe(&mut all.0, &mut all.1, None, Some("session.changed"), true);
    let mut places = |count: usize| -> Vec<(String, Option<usize>)> {
        let place = |event| {
            let TreeEvent::SessionChanged { id, position, .. } = event else {
                panic!("expected session.changed, got {event:?}");
            };
            (id.to_string(), position)
        };
        (0..count)
            .map(|_| place(read_event(&mut all.0, &mut all.1)))
            .collect()
    };

    change(&mut client, "session.move", &second, ("position", json!(1)));
    let swapped = [(second.clone(), Some(1)), (first.clone(), Some(2))];
    assert_eq!(places(2), swapped);

    change(&mut client, "session.move", &second, ("position", json!(1)));
    change(
        &mut client,
        "session.close",
        &second,
        ("force", json!(true)),
    );
    change(&mut client, "session.set", &third, ("label", json!("last")));
    assert_eq!(
        places(1),
        [(third, Some(2))],
        "neither of those told of any"
    );
    stop_server(&stop, handle);
}

/// What is told of a pane's label, and the name it then goes by, whether set or cleared.
#[test]
fn pane_changed_tells_the_label_and_the_name_only_when_the_label_changed() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut on, pane) = Watched::start(&socket_path);
    let generated = text(&on.ask("pane.show", &json!({ "target": at(&pane) }))["name"]);
    let session = on.session.clone();
    let mut watcher = connect_and_handshake(&socket_path);
    subscribe(
        &mut watcher.0,
        &mut watcher.1,
        Some(&session),
        Some("pane.changed"),
        false,
    );
    for (method, label) in [
        ("pane.set", json!("build")),
        ("pane.set", json!("build")),
        ("pane.unset", json!(true)),
        ("pane.unset", json!(true)),
        ("pane.set", json!("last")),
    ] {
        on.ask(method, &json!({ "target": at(&pane), "label": label }));
    }
    let told = |label: Option<&str>, name: &str| TreeEvent::PaneChanged {
        id: pane.parse().expect("an identifier"),
        label: label.map(str::to_owned),
        name: name.to_owned(),
    };
    for expected in [
        told(Some("build"), "build"),
        told(None, &generated),
        told(Some("last"), "last"),
    ] {
        assert_eq!(read_event(&mut watcher.0, &mut watcher.1), expected);
    }
    stop_server(&stop, handle);
}

#[test]
fn a_tabs_title_is_its_current_panes() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut on, first) = Watched::start(&socket_path);
    let shell = on.ask("pane.show", &json!({ "target": at(&first) }))["title"].clone();
    assert!(shell.is_string(), "{shell:?}");
    assert_eq!(on.tab("1")["title"], shell);

    let split = json!({ "target": at(&first), "direction": "right", "program": ["sleep", "60"] });
    on.ask("pane.split", &split);
    assert_eq!(on.tab("1")["title"], json!("sleep 60"));
    stop_server(&stop, handle);
}

// --- Every change of layout and of focus, whatever caused it (doc-14, R38) ---

/// One client that changes a session and one that watches it.
struct Watched {
    client: (UnixStream, Connection),
    watcher: (UnixStream, Connection),
    session: String,
}

impl Watched {
    /// A session of one tab with one pane, already watched. Returns that pane too.
    fn start(socket_path: &std::path::Path) -> (Self, String) {
        let mut client = connect_and_handshake(socket_path);
        let made = call(&mut client.0, &mut client.1, "session.new", Map::new());
        let session = ok_id(made);
        let mut watcher = connect_and_handshake(socket_path);
        subscribe(&mut watcher.0, &mut watcher.1, Some(&session), None, false);
        let mut watched = Self {
            client,
            watcher,
            session,
        };
        let pane = watched.current_pane("1");
        (watched, pane)
    }

    fn ask(&mut self, method: &str, params: &Value) -> Value {
        let params = params.as_object().expect("named parameters").clone();
        match call(&mut self.client.0, &mut self.client.1, method, params) {
            Response::Ok(value) => value,
            Response::Error(error) => panic!("{method} failed: {error:?}"),
        }
    }

    fn tab(&mut self, tab: &str) -> Value {
        let target = format!("{}:{tab}", self.session);
        self.ask("tab.show", &json!({ "target": target }))
    }

    fn current_pane(&mut self, tab: &str) -> String {
        text(&self.tab(tab)["current_pane"])
    }

    /// What the watcher hears next, in short, up to `wanted` of them. What a shell says of
    /// itself as it starts is left out.
    fn hear(&mut self, wanted: usize) -> Vec<String> {
        let mut heard = Vec::new();
        while heard.len() < wanted {
            let event = read_event(&mut self.watcher.0, &mut self.watcher.1);
            heard.extend(in_short(&event));
        }
        heard
    }

    /// Makes a change, and returns its answer and everything the watcher heard of it: what
    /// arrives before a change of the session's label that is made straight after.
    fn after(&mut self, method: &str, params: &Value) -> (Value, Vec<String>) {
        let answer = self.ask(method, params);
        (answer, self.heard())
    }

    /// Makes a change that is refused, and returns why and everything the watcher heard of it.
    fn refused(&mut self, method: &str, params: &Value) -> (ErrorCode, Vec<String>) {
        let params = params.as_object().expect("named parameters").clone();
        let code = match call(&mut self.client.0, &mut self.client.1, method, params) {
            Response::Ok(value) => panic!("{method} succeeded: {value}"),
            Response::Error(error) => error.code,
        };
        (code, self.heard())
    }

    fn heard(&mut self) -> Vec<String> {
        let session = self.session.clone();
        self.ask("session.set", &json!({ "target": session, "label": "z" }));
        self.ask(
            "session.unset",
            &json!({ "target": session, "label": true }),
        );
        let mut heard = Vec::new();
        let mut ends = 0;
        while ends < 2 {
            let event = read_event(&mut self.watcher.0, &mut self.watcher.1);
            if matches!(event, TreeEvent::SessionChanged { .. }) {
                ends += 1;
            } else {
                heard.extend(in_short(&event));
            }
        }
        heard
    }
}

/// A pane as a target that resolves from anywhere.
fn at(pane: &str) -> String {
    format!("@{pane}")
}

fn text(value: &Value) -> String {
    value.as_str().expect("text").to_owned()
}

/// An event as its name and what of it these tests are about.
fn in_short(event: &TreeEvent) -> Option<String> {
    let (name, body) = event.to_wire();
    Some(match event {
        TreeEvent::PaneStatusChanged { .. }
        | TreeEvent::PaneTitleChanged { .. }
        | TreeEvent::PaneCwdChanged { .. } => return None,
        TreeEvent::TabLayoutChanged { tab, layout, .. } => {
            let leaves: Vec<String> = layout.leaves().iter().map(ToString::to_string).collect();
            let zoomed = body["zoomed"].as_str().unwrap_or("none");
            format!("{name} {tab} [{}] zoomed {zoomed}", leaves.join(" "))
        }
        TreeEvent::TabFocused { tab, pane, .. } | TreeEvent::PaneFocused { tab, pane, .. } => {
            format!("{name} {tab} {pane}")
        }
        TreeEvent::TabChanged {
            id,
            label,
            position,
        } => format!(
            "{name} {id} {} {position}",
            label.as_deref().unwrap_or("none")
        ),
        TreeEvent::SessionCreated { .. }
        | TreeEvent::SessionClosed { .. }
        | TreeEvent::SessionChanged { .. }
        | TreeEvent::TabCreated { .. }
        | TreeEvent::TabClosed { .. }
        | TreeEvent::PaneCreated { .. }
        | TreeEvent::PaneClosed { .. }
        | TreeEvent::PaneChanged { .. }
        | TreeEvent::PaneBell { .. }
        | TreeEvent::PaneExited { .. }
        | TreeEvent::PaneCopied { .. }
        | TreeEvent::SettingChanged { .. } => name,
    })
}

#[test]
fn splitting_swapping_and_closing_tell_the_whole_layout_and_the_new_focus() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut on, first) = Watched::start(&socket_path);
    let tab = text(&on.tab("1")["id"]);
    let split = json!({ "target": at(&first), "direction": "right" });

    let (made, heard) = on.after("pane.split", &split);
    let second = text(&made["id"]);
    assert_eq!(
        heard,
        [
            "pane.created".to_owned(),
            format!("tab.layout_changed {tab} [{first} {second}] zoomed none"),
            format!("pane.focused {tab} {second}"),
        ]
    );

    let swap = json!({ "target": at(&first), "with": at(&second) });
    let swapped = format!("tab.layout_changed {tab} [{second} {first}] zoomed none");
    assert_eq!(on.after("pane.swap", &swap).1, [swapped]);

    let close = json!({ "target": at(&second), "force": true });
    assert_eq!(
        on.after("pane.close", &close).1,
        [
            "pane.closed".to_owned(),
            format!("tab.layout_changed {tab} [{first}] zoomed none"),
            format!("pane.focused {tab} {first}"),
        ]
    );

    let mut unfocused = split;
    unfocused["focus"] = json!(false);
    let (made, heard) = on.after("pane.split", &unfocused);
    let third = text(&made["id"]);
    let changed = format!("tab.layout_changed {tab} [{first} {third}] zoomed none");
    assert_eq!(heard, ["pane.created".to_owned(), changed]);

    stop_server(&stop, handle);
}

/// R96: which pane fills a tab can be read, and a change of it is told of.
#[test]
fn a_zoomed_pane_can_be_read_and_is_told_of_once() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut on, first) = Watched::start(&socket_path);
    let tab = text(&on.tab("1")["id"]);
    let (made, _) = on.after(
        "pane.split",
        &json!({ "target": at(&first), "direction": "right" }),
    );
    let second = text(&made["id"]);
    assert_eq!(on.tab("1").get("zoomed"), Some(&Value::Null));

    let zoom = json!({ "target": at(&first), "zoomed": true });
    let told =
        |zoomed: &str| format!("tab.layout_changed {tab} [{first} {second}] zoomed {zoomed}");
    let focused = format!("pane.focused {tab} {first}");
    assert_eq!(on.after("pane.set", &zoom).1, [told(&first), focused]);
    assert_eq!(on.tab("1")["zoomed"], json!(first));
    assert_eq!(on.after("pane.set", &zoom).1, [""; 0], "it already was");

    let unzoom = json!({ "target": at(&first), "zoomed": false });
    assert_eq!(on.after("pane.set", &unzoom).1, [told("none")]);
    assert_eq!(on.tab("1")["zoomed"], Value::Null);

    stop_server(&stop, handle);
}

/// Focus moving off the filled pane ends the fill, and is told of as both.
#[test]
fn focusing_another_pane_tells_that_the_fill_ended_and_then_of_the_focus() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut on, first) = Watched::start(&socket_path);
    let tab = text(&on.tab("1")["id"]);
    let (made, _) = on.after(
        "pane.split",
        &json!({ "target": at(&first), "direction": "right" }),
    );
    let second = text(&made["id"]);
    let zoom = json!({ "target": at(&second), "zoomed": true });
    let restored = format!("tab.layout_changed {tab} [{first} {second}] zoomed none");

    // An edge with no wrap, and the filled pane itself, leave the fill.
    on.after("pane.set", &zoom);
    for stays in [
        json!({ "target": at(&second), "direction": "right", "wrap": false }),
        json!({ "target": at(&second) }),
    ] {
        let heard = on.after("pane.focus", &stays).1;
        assert_eq!(heard, [format!("pane.focused {tab} {second}")], "{stays}");
        assert_eq!(on.tab("1")["zoomed"], json!(second), "{stays}");
    }

    for moves in [
        json!({ "target": at(&second), "direction": "left" }),
        json!({ "target": at(&first) }),
    ] {
        on.after("pane.set", &zoom);
        assert_eq!(
            on.after("pane.focus", &moves).1,
            [restored.clone(), format!("pane.focused {tab} {first}")],
            "{moves}"
        );
    }

    stop_server(&stop, handle);
}

#[test]
fn a_split_whose_program_cannot_start_leaves_the_fill_and_the_current_pane() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut on, first) = Watched::start(&socket_path);
    let (made, _) = on.after(
        "pane.split",
        &json!({ "target": at(&first), "direction": "right" }),
    );
    let second = text(&made["id"]);
    // The split's target is not the current pane, filled or not.
    let split = json!({ "target": at(&first), "program": ["/no/such/program"] });

    for zoomed in [false, true] {
        if zoomed {
            on.after(
                "pane.set",
                &json!({ "target": at(&second), "zoomed": true }),
            );
        }
        let (code, heard) = on.refused("pane.split", &split);
        assert_eq!(code, ErrorCode::ProgramFailed);
        assert_eq!(heard, [""; 0]);
        let tab = on.tab("1");
        assert_eq!(tab["current_pane"], json!(second));
        let filled = if zoomed { json!(second) } else { Value::Null };
        assert_eq!(tab["zoomed"], filled);
    }

    stop_server(&stop, handle);
}

#[test]
fn a_close_refused_for_a_running_program_keeps_the_fill() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut on, first) = Watched::start(&socket_path);
    let (made, _) = on.after(
        "pane.split",
        &json!({ "target": at(&first), "program": ["sleep", "60"] }),
    );
    let second = text(&made["id"]);
    on.after("pane.set", &json!({ "target": at(&first), "zoomed": true }));

    let (code, heard) = on.refused("pane.close", &json!({ "target": at(&second) }));

    assert_eq!(code, ErrorCode::ProgramRunning);
    assert_eq!(heard, [""; 0]);
    assert_eq!(on.tab("1")["zoomed"], json!(first));
    stop_server(&stop, handle);
}

#[test]
fn moving_a_pane_tells_both_tabs_layouts() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut on, first) = Watched::start(&socket_path);
    let here = text(&on.tab("1")["id"]);
    let (made, _) = on.after(
        "pane.split",
        &json!({ "target": at(&first), "direction": "right" }),
    );
    let second = text(&made["id"]);
    let session = on.session.clone();
    let (made, _) = on.after("tab.new", &json!({ "target": session, "focus": false }));
    let there = text(&made["id"]);
    let third = on.current_pane("2");

    let to = json!({ "target": at(&second), "to": format!("{session}:{there}") });
    assert_eq!(
        on.after("pane.move", &to).1,
        [
            format!("tab.layout_changed {here} [{first}] zoomed none"),
            format!("tab.layout_changed {there} [{third} {second}] zoomed none"),
            format!("pane.focused {here} {first}"),
            format!("pane.focused {there} {second}"),
        ]
    );

    stop_server(&stop, handle);
}

/// R114 and R115. A tab made without focus moves none.
#[test]
fn making_and_closing_a_tab_tells_which_is_current() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut on, first) = Watched::start(&socket_path);
    let tab = text(&on.tab("1")["id"]);
    let session = on.session.clone();
    let created = ["tab.created", "pane.created"];

    let (made, heard) = on.after("tab.new", &json!({ "target": session }));
    let second = text(&made["id"]);
    let pane = on.current_pane("2");
    assert_eq!(heard[..2], created);
    assert_eq!(heard[2..], [format!("tab.focused {second} {pane}")]);

    let unfocused = json!({ "target": session, "focus": false });
    assert_eq!(on.after("tab.new", &unfocused).1, created);

    let on_first = json!({ "target": format!("{session}:{tab}") });
    let back = format!("tab.focused {tab} {first}");
    assert_eq!(on.after("tab.focus", &on_first).1, [back]);

    let close = json!({ "target": format!("{session}:{tab}"), "force": true });
    let (_, heard) = on.after("tab.close", &close);
    assert_eq!(heard[..2], ["pane.closed", "tab.closed"]);
    assert_eq!(heard[2..], [format!("tab.focused {second} {pane}")]);

    stop_server(&stop, handle);
}

#[test]
fn a_shell_that_exits_tells_the_layout_and_focus_it_leaves() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut on, first) = Watched::start(&socket_path);
    let tab = text(&on.tab("1")["id"]);
    let (made, _) = on.after(
        "pane.split",
        &json!({ "target": at(&first), "direction": "right" }),
    );
    let second = text(&made["id"]);

    on.ask(
        "pane.send",
        &json!({ "target": at(&second), "text": "exit 0\r" }),
    );
    assert_eq!(
        on.hear(4),
        [
            "pane.exited".to_owned(),
            "pane.closed".to_owned(),
            format!("tab.layout_changed {tab} [{first}] zoomed none"),
            format!("pane.focused {tab} {first}"),
        ]
    );

    stop_server(&stop, handle);
}

/// What the watcher heard of tabs having another label or place.
fn tab_changes(heard: Vec<String>) -> Vec<String> {
    heard
        .into_iter()
        .filter(|event| event.starts_with("tab.changed"))
        .collect()
}

/// A label set or cleared is told of once, and each tab a move shifts once. A call that changes
/// nothing tells of none, and neither does a tab made or closed.
#[test]
fn tab_changed_tells_the_label_and_place_only_when_one_changed() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut on, _) = Watched::start(&socket_path);
    let session = on.session.clone();
    let first = text(&on.tab("1")["id"]);
    let mut ids = vec![first.clone()];
    for _ in 0..2 {
        let (made, heard) = on.after("tab.new", &json!({ "target": session }));
        assert_eq!(tab_changes(heard), [""; 0]);
        ids.push(text(&made["id"]));
    }
    let (second, third) = (ids[1].clone(), ids[2].clone());
    let told =
        |tab: &str, label: &str, position: usize| format!("tab.changed {tab} {label} {position}");
    let mut changes = |method: &str, params: Value| tab_changes(on.after(method, &params).1);

    let set = json!({ "target": at_tab(&second), "label": "build" });
    assert_eq!(changes("tab.set", set.clone()), [told(&second, "build", 2)]);
    assert_eq!(changes("tab.set", set), [""; 0]);
    let unset = json!({ "target": at_tab(&second), "label": true });
    assert_eq!(
        changes("tab.unset", unset.clone()),
        [told(&second, "none", 2)]
    );
    assert_eq!(changes("tab.unset", unset), [""; 0]);

    let to_front = json!({ "target": at_tab(&third), "position": 1 });
    assert_eq!(
        changes("tab.move", to_front.clone()),
        [
            told(&third, "none", 1),
            told(&first, "none", 2),
            told(&second, "none", 3),
        ]
    );
    assert_eq!(changes("tab.move", to_front), [""; 0]);

    let close = json!({ "target": at_tab(&first), "force": true });
    assert_eq!(changes("tab.close", close), [""; 0]);
    let set = json!({ "target": at_tab(&second), "label": "last" });
    assert_eq!(changes("tab.set", set), [told(&second, "last", 2)]);
    stop_server(&stop, handle);
}

/// A tab as a target that resolves from anywhere.
fn at_tab(tab: &str) -> String {
    format!("@{tab}")
}

/// `choose-terminal-colour-themes`: a window reads a theme's colours again on this event, so
/// choosing the name already chosen sends it too.
#[test]
fn choosing_the_same_terminal_theme_again_broadcasts_setting_changed() {
    let (_socket_dir, socket_path, stop, handle) = start_server();

    let (mut sub_stream, mut sub_connection) = connect_and_handshake(&socket_path);
    subscribe(
        &mut sub_stream,
        &mut sub_connection,
        None,
        Some("setting.changed"),
        true,
    );

    let (mut client_stream, mut client_connection) = connect_and_handshake(&socket_path);
    for _ in 0..2 {
        let mut params = Map::new();
        params.insert("target".to_string(), json!("terminal-theme-dark"));
        params.insert("value".to_string(), json!("steg dark"));
        let response = call(
            &mut client_stream,
            &mut client_connection,
            "setting.set",
            params,
        );
        assert!(matches!(response, Response::Ok(_)), "{response:?}");

        assert_eq!(
            read_event(&mut sub_stream, &mut sub_connection),
            TreeEvent::SettingChanged {
                name: "terminal-theme-dark".into(),
                value: "steg dark".into(),
            }
        );
    }

    stop_server(&stop, handle);
}
