//! Reproduces the defect the review of `names-for-panes-nobody-named` task
//! `13-nothing-takes-a-target-string-apart` found in its own fix (pull
//! request 240): `crates/server/src/connection.rs::parse_target_pane_id`'s
//! fallback for a pane that has already closed treated *any* target
//! segment that happens to parse as hexadecimal as if it were a genuine
//! raw `PaneId`, with no check that the text was actually marked (`@`) or
//! a full identifier. Session, tab, pane and client ids all come from one
//! small, shared, sequential counter, so a short hex-looking segment -
//! including one appearing where a target's own grammar expects a bare
//! name, not an id at all - collides with a real, currently attached
//! pane's raw id almost immediately in ordinary use.
//!
//! This file proves two shapes of that collision releasing the **wrong**,
//! still-live pane's attachment - a fully scoped target naming a
//! different session and tab, and a bare, unscoped target - each as its
//! own test, in its own file per the testing skill's bug procedure, not
//! folded into `pane_detach_new_grammar_target.rs`'s own, already-
//! reviewed test. It also confirms the fix's own stated exceptions still
//! work: a *marked* short id (`@` followed by few hex digits) still
//! releases the pane it actually names, once that pane has closed.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see attach.rs's own comment"
)]

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use steg_sdk::{
    ClientKind, Connection, Incoming, PaneAttached, Response, ScreenUpdate, WireRole as Role,
    description, parse_server_hello,
};
use steg_server::{LoginShell, ServerConfig, Stopper, serve};

#[path = "support/mod.rs"]
mod support;
use support::{ScopedTempDir, run_bounded, scoped_socket_path};

/// This file's own connections' default read timeout, the same value
/// `attach.rs` uses and for the same reason (TASK-1.123).
const DEFAULT_READ_TIMEOUT: Duration = Duration::from_secs(15);

/// The deadline every reply-waiting helper below uses, the same margin
/// above `DEFAULT_READ_TIMEOUT` `attach.rs` gives its own copy.
const REPLY_DEADLINE: Duration = DEFAULT_READ_TIMEOUT.saturating_add(Duration::from_secs(5));

/// A working `PATH` is required: this file's own tests start real
/// programs over the real socket, the same reasoning `attach.rs`'s own
/// `test_login` gives.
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
        Duration::from_secs(90),
        move || {
            handle.join().expect("the server thread should not panic");
        },
    );
}

/// Same shape as `attach.rs`'s own `connect_and_handshake`.
fn connect_and_handshake(socket_path: &std::path::Path) -> (UnixStream, Connection) {
    let mut stream = UnixStream::connect(socket_path).unwrap();
    stream.set_read_timeout(Some(DEFAULT_READ_TIMEOUT)).unwrap();
    let hello_bytes =
        Connection::send_hello("short-id-collision-test-client", ClientKind::Cli, None);
    stream.write_all(&hello_bytes).unwrap();

    let mut connection = Connection::new(Role::Client, description());
    let hello_reply = loop {
        if let Some(Incoming::Hello(payload)) = connection.poll() {
            break payload;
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

/// Same shape as `attach.rs`'s own `call_and_read_reply`.
fn call_and_read_reply(
    stream: &mut UnixStream,
    connection: &mut Connection,
    method: &str,
    params: Map<String, Value>,
) -> Response {
    let (id, bytes) = connection.call(method, params).expect("a valid call");
    stream.write_all(&bytes).unwrap();
    let deadline = Instant::now() + REPLY_DEADLINE;
    loop {
        match connection.poll() {
            Some(Incoming::Reply {
                id: reply_id,
                response,
            }) => {
                assert_eq!(reply_id, id, "the reply must carry the id this call minted");
                return response;
            }
            Some(_) => continue,
            None => {}
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for a reply to {method}"
        );
        let mut buf = [0_u8; 65536];
        let n = stream.read(&mut buf).expect("reading the reply");
        assert!(n > 0, "server closed before replying");
        connection.receive(&buf[..n]);
    }
}

/// Starts a real session whose one pane runs `program`, over the real
/// socket, and returns its session id, tab id and pane id separately -
/// the same shape `pane_detach_new_grammar_target.rs`'s own copy of this
/// helper uses, needed here too since this file builds targets that mix
/// ids from two different sessions.
fn new_pane_running(
    stream: &mut UnixStream,
    connection: &mut Connection,
    program: Vec<&str>,
) -> (String, String, String) {
    let mut params = Map::new();
    params.insert("program".to_string(), json!(program));
    let response = call_and_read_reply(stream, connection, "session.new", params);
    let Response::Ok(session_id) = response else {
        panic!("session.new failed: {response:?}")
    };
    let session_id = session_id
        .get("id")
        .and_then(Value::as_str)
        .expect("session.new returns {\"id\": ...}")
        .to_string();

    let mut params = Map::new();
    params.insert("target".to_string(), json!(session_id));
    let response = call_and_read_reply(stream, connection, "tab.list", params);
    let Response::Ok(tabs) = response else {
        panic!("tab.list failed: {response:?}")
    };
    let tab_id = tabs
        .as_array()
        .expect("tab.list returns an array")
        .first()
        .expect("the new session has one tab")
        .get("id")
        .and_then(Value::as_str)
        .expect("each tab record has an id")
        .to_string();

    let mut params = Map::new();
    params.insert(
        "target".to_string(),
        json!(format!("{session_id}:{tab_id}")),
    );
    let response = call_and_read_reply(stream, connection, "pane.list", params);
    let Response::Ok(panes) = response else {
        panic!("pane.list failed: {response:?}")
    };
    let pane_id = panes
        .as_array()
        .expect("pane.list returns an array")
        .first()
        .expect("the new session has one pane")
        .get("id")
        .and_then(Value::as_str)
        .expect("each pane record has an id")
        .to_string();

    (session_id, tab_id, pane_id)
}

/// Same shape as `attach.rs`'s own `attach`.
fn attach(stream: &mut UnixStream, connection: &mut Connection, pane: &str) -> PaneAttached {
    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    let (id, bytes) = connection
        .call("pane.attach", params)
        .expect("a valid call");
    stream.write_all(&bytes).unwrap();

    let deadline = Instant::now() + REPLY_DEADLINE;
    let response = loop {
        match connection.poll() {
            Some(Incoming::Reply {
                id: reply_id,
                response,
            }) => {
                assert_eq!(reply_id, id, "the reply must carry the id this call minted");
                break response;
            }
            Some(Incoming::UnknownStream { stream: s, .. }) => {
                panic!(
                    "decision-2 section 3's ordering rule was violated: a frame for stream {s} \
                     arrived before the pane.attach reply naming it did"
                );
            }
            Some(_) => {}
            None => {
                assert!(
                    Instant::now() < deadline,
                    "timed out waiting for pane.attach's reply"
                );
                let mut buf = [0_u8; 65536];
                let n = stream.read(&mut buf).expect("reading the reply");
                assert!(n > 0, "server closed before replying");
                connection.receive(&buf[..n]);
            }
        }
    };
    let Response::Ok(value) = response else {
        panic!("pane.attach failed: {response:?}")
    };
    let attached: PaneAttached =
        serde_json::from_value(value).expect("pane.attach's reply is a PaneAttached");
    connection.open_stream(attached.stream);
    attached
}

/// Same shape as `attach.rs`'s own `send_input`.
fn send_input(
    stream: &mut UnixStream,
    connection: &Connection,
    attachment_stream: u32,
    bytes: &[u8],
) {
    let frame = connection
        .send_data(attachment_stream, bytes)
        .expect("a stream this connection has open");
    stream.write_all(&frame).unwrap();
}

/// Same shape as `attach.rs`'s own `next_update`.
fn next_update(
    stream: &mut UnixStream,
    connection: &mut Connection,
    wanted_stream: u32,
    timeout: Duration,
) -> ScreenUpdate {
    let deadline = Instant::now() + timeout;
    loop {
        match connection.poll() {
            Some(Incoming::StreamControl {
                stream: frame_stream,
                payload,
            }) if frame_stream == wanted_stream => {
                return serde_json::from_slice(&payload)
                    .expect("a screen update always deserialises");
            }
            Some(Incoming::UnknownStream {
                stream: frame_stream,
                ..
            }) if frame_stream == wanted_stream => {
                panic!(
                    "decision-2 section 3's ordering rule was violated: a frame for stream \
                     {wanted_stream} arrived before this client was told it existed"
                );
            }
            Some(_) => {}
            None => {
                assert!(
                    Instant::now() < deadline,
                    "no update arrived on stream {wanted_stream} within {timeout:?}"
                );
                stream
                    .set_read_timeout(Some(Duration::from_millis(200)))
                    .unwrap();
                let mut buf = [0_u8; 65536];
                match stream.read(&mut buf) {
                    Ok(0) => panic!("the server closed before an update arrived"),
                    Ok(n) => connection.receive(&buf[..n]),
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            || e.kind() == std::io::ErrorKind::TimedOut => {}
                    Err(e) => panic!("reading an update: {e}"),
                }
                stream.set_read_timeout(Some(DEFAULT_READ_TIMEOUT)).unwrap();
            }
        }
    }
}

/// Same shape as `attach.rs`'s own `apply_update`.
fn apply_update(held: &mut steg_sdk::Screen, update: ScreenUpdate) {
    match update {
        ScreenUpdate::Unchanged | ScreenUpdate::Ended { .. } => {}
        ScreenUpdate::Full { screen, .. } => *held = screen,
        ScreenUpdate::Delta { rows, cursor, .. } => {
            for (position, row) in rows {
                if let Some(slot) = held.rows.get_mut(usize::from(position)) {
                    *slot = row;
                }
            }
            held.cursor = cursor;
        }
    }
}

/// Same shape as `attach.rs`'s own `screen_text`.
fn screen_text(screen: &steg_sdk::Screen) -> String {
    screen
        .rows
        .iter()
        .map(|row| row.iter().map(|run| run.text.as_str()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

/// `full_id`'s own raw hex id, stripped of every leading zero - the short,
/// unmarked text this file's own tests use as the colliding segment.
/// Panics if the result is empty (the id was all zeros) or is made only
/// of ASCII digits (would risk the *tree's own* position matching, kind
/// 3, accidentally resolving it within whatever tab the test's own
/// target names, rather than the target genuinely failing to resolve and
/// reaching the fallback this file is about) - callers are expected to
/// have already chosen a pane whose id avoids this
/// ([`new_pane_with_a_letter_in_its_short_id`]), so firing here means
/// that choice was skipped, not that the server did anything wrong.
fn short_unmarked_form(full_id: &str) -> String {
    let short = full_id.trim_start_matches('0');
    assert!(
        !short.is_empty(),
        "a real pane id was all zeros ({full_id:?}) - this test's own collision construction \
         assumes otherwise"
    );
    assert!(
        !short.chars().all(|c| c.is_ascii_digit()),
        "a real pane id's short form ({short:?}, from {full_id:?}) is made only of digits - \
         this test's own target could then accidentally match the tree's own position kind \
         instead of exercising parse_target_pane_id's fallback at all"
    );
    short.to_string()
}

/// Mints real panes running `program`, each its own new session, until
/// one's own raw id's short form ([`short_unmarked_form`]) contains at
/// least one non-digit hex character (`a`-`f`) - the collision shape
/// every test in this file needs. Ids come from one small, shared,
/// sequential counter, so which exact raw value the first pane in a
/// fresh server gets depends on how many ids whatever else the server
/// does at startup already consumed - found to differ between
/// environments directly (the review that found this bug saw `12`
/// first; this same test, run here, sees `3` first) - so this loop
/// finds a usable id rather than this test assuming one particular
/// value stays fixed. Every earlier, unwanted candidate is a short-
/// lived session left idle for the rest of the test (harmless: this
/// file's own tests only ever look at the one pane this function
/// returns).
///
/// # Panics
/// If no candidate in 64 attempts has a short form with a letter in it -
/// this server's id counter would have to be producing an unexpectedly
/// narrow range of values for that to happen.
fn new_pane_with_a_letter_in_its_short_id(
    stream: &mut UnixStream,
    connection: &mut Connection,
    program: Vec<&str>,
) -> (String, String, String) {
    for _ in 0..64 {
        let candidate = new_pane_running(stream, connection, program.clone());
        let short = candidate.2.trim_start_matches('0');
        if !short.is_empty() && !short.chars().all(|c| c.is_ascii_digit()) {
            return candidate;
        }
    }
    panic!(
        "no pane's own raw id produced a short form with a hex letter in it within 64 \
         attempts - this server's own id counter may have changed shape"
    );
}

/// The reviewer's own case, reproduced directly: a fully scoped target
/// naming a *different* session and tab than the live pane it collides
/// with, ending in that pane's id's short, unmarked form - a shape that
/// cannot resolve in that other tab (nothing there is named or positioned
/// that way), so `pane.detach` falls back to `parse_target_pane_id`,
/// which must not treat "a short hex-looking segment" as "a genuine raw
/// id" there either.
#[test]
fn detaching_a_cross_session_target_ending_in_a_short_unmarked_segment_does_not_release_an_unrelated_live_pane()
 {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);

    // The live, still-attached victim: a real program that keeps
    // running and echoes input, so this test can later prove it is
    // still delivering, not merely still present in a map.
    let (session_a, tab_a, pane_a) =
        new_pane_with_a_letter_in_its_short_id(&mut stream, &mut connection, vec!["cat"]);
    let target_a = format!("{session_a}:{tab_a}.{pane_a}");
    let attached_a = attach(&mut stream, &mut connection, &target_a);
    assert!(attached_a.stream > 0);

    let short = short_unmarked_form(&pane_a);

    // A second, unrelated session and tab - the malicious target below
    // names *this* tab, not pane A's own, with a trailing part that
    // resolves to nothing inside it.
    let (session_b, tab_b, _pane_c) =
        new_pane_running(&mut stream, &mut connection, vec!["sh", "-c", "exit 0"]);

    let malicious_target = format!("{session_b}:{tab_b}.{short}");
    let mut params = Map::new();
    params.insert("target".to_string(), json!(malicious_target.clone()));
    let response = call_and_read_reply(&mut stream, &mut connection, "pane.detach", params);
    assert!(
        !matches!(response, Response::Ok(_)),
        "detaching {malicious_target:?} - naming a different session and tab, with a \
         short, unmarked trailing segment that resolves to nothing there - must not succeed: \
         a success here means pane A's own attachment (raw id {pane_a}) was silently released \
         by coincidence, not by anything this target actually named: {response:?}"
    );

    // Still delivers: pane A's real program still echoes input sent now,
    // proving the attachment above was never actually torn down.
    send_input(
        &mut stream,
        &connection,
        attached_a.stream,
        b"still-alive\n",
    );
    let mut held = attached_a.snapshot;
    let deadline = Instant::now() + Duration::from_secs(5);
    while !screen_text(&held).contains("still-alive") {
        assert!(
            Instant::now() < deadline,
            "pane A never echoed input sent after the malicious detach attempt, holding: {:?}",
            screen_text(&held)
        );
        let update = next_update(
            &mut stream,
            &mut connection,
            attached_a.stream,
            Duration::from_secs(5),
        );
        apply_update(&mut held, update);
    }

    // Still held: a real detach, by pane A's own full target, must still
    // find and release this connection's own attachment to it now.
    let mut params = Map::new();
    params.insert("target".to_string(), json!(target_a));
    let response = call_and_read_reply(&mut stream, &mut connection, "pane.detach", params);
    assert!(
        matches!(response, Response::Ok(_)),
        "pane A's own attachment should still be held, and releasable by its real target: \
         {response:?}"
    );

    stop_server(&stop, handle);
}

/// The same coincidence, unscoped: a bare target with no session or tab
/// part at all, naming nothing by label or generated name, whose text
/// happens to equal a live pane's raw id in its short form. The review
/// found this shape already mis-resolves this way on `origin/main`,
/// before this task - proved here on this branch, at its own final
/// commit, like the scoped case above.
#[test]
fn detaching_a_bare_unscoped_short_unmarked_target_does_not_release_an_unrelated_live_pane() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);

    let (session_a, tab_a, pane_a) =
        new_pane_with_a_letter_in_its_short_id(&mut stream, &mut connection, vec!["cat"]);
    let target_a = format!("{session_a}:{tab_a}.{pane_a}");
    let attached_a = attach(&mut stream, &mut connection, &target_a);
    assert!(attached_a.stream > 0);

    let short = short_unmarked_form(&pane_a);

    let mut params = Map::new();
    params.insert("target".to_string(), json!(short.clone()));
    let response = call_and_read_reply(&mut stream, &mut connection, "pane.detach", params);
    assert!(
        !matches!(response, Response::Ok(_)),
        "detaching the bare, unscoped target {short:?} - naming no label or generated name - \
         must not succeed: a success here means pane A's own attachment (raw id {pane_a}) was \
         silently released by coincidence: {response:?}"
    );

    send_input(
        &mut stream,
        &connection,
        attached_a.stream,
        b"still-alive\n",
    );
    let mut held = attached_a.snapshot;
    let deadline = Instant::now() + Duration::from_secs(5);
    while !screen_text(&held).contains("still-alive") {
        assert!(
            Instant::now() < deadline,
            "pane A never echoed input sent after the malicious detach attempt, holding: {:?}",
            screen_text(&held)
        );
        let update = next_update(
            &mut stream,
            &mut connection,
            attached_a.stream,
            Duration::from_secs(5),
        );
        apply_update(&mut held, update);
    }

    let mut params = Map::new();
    params.insert("target".to_string(), json!(target_a));
    let response = call_and_read_reply(&mut stream, &mut connection, "pane.detach", params);
    assert!(
        matches!(response, Response::Ok(_)),
        "pane A's own attachment should still be held, and releasable by its real target: \
         {response:?}"
    );

    stop_server(&stop, handle);
}

/// Confirmation, not a bug reproduction: a *marked* short id still
/// releases the pane it actually names, once that pane has closed - the
/// fix's own stated exception (an exact id match, marked or not, needs
/// no tree, and a short marked id is never a coincidence the way an
/// unmarked one is: nothing else could have matched `@` followed by this
/// exact pane's own digits).
#[test]
fn detaching_a_closed_pane_by_a_marked_short_id_still_releases_it() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);

    let (session_a, tab_a, pane_a) = new_pane_with_a_letter_in_its_short_id(
        &mut stream,
        &mut connection,
        vec!["sh", "-c", "exit 0"],
    );
    let target_a = format!("{session_a}:{tab_a}.{pane_a}");
    let attached_a = attach(&mut stream, &mut connection, &target_a);
    assert!(attached_a.stream > 0);

    let short = short_unmarked_form(&pane_a);
    let marked_short = format!("@{short}");

    let mut params = Map::new();
    params.insert("target".to_string(), json!(target_a));
    params.insert("force".to_string(), json!(true));
    let response = call_and_read_reply(&mut stream, &mut connection, "pane.close", params);
    assert!(
        matches!(response, Response::Ok(_)),
        "pane.close failed: {response:?}"
    );

    let mut params = Map::new();
    params.insert("target".to_string(), json!(marked_short.clone()));
    let response = call_and_read_reply(&mut stream, &mut connection, "pane.detach", params);
    assert!(
        matches!(response, Response::Ok(_)),
        "detaching the already-closed pane by its own marked short id {marked_short:?} must \
         still succeed: {response:?}"
    );

    // Released, not merely replied Ok: a second detach of the same
    // target now finds nothing left to remove.
    let mut params = Map::new();
    params.insert("target".to_string(), json!(marked_short));
    let response = call_and_read_reply(&mut stream, &mut connection, "pane.detach", params);
    assert!(
        matches!(response, Response::Error(_)),
        "detaching the same already-closed pane twice must not succeed twice: {response:?}"
    );

    stop_server(&stop, handle);
}
