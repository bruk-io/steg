//! Reproduces the defect the orchestrator found reviewing task
//! `names-for-panes-nobody-named/10-steg-local-scheme`'s own pull
//! request, in its own file per the testing skill's bug procedure
//! (`.claude/skills/testing/SKILL.md`, "Bugs"), not folded into
//! `pane_detach_new_grammar_target.rs`'s own passing test for the bare
//! new-grammar target.
//!
//! `crates/server/src/connection.rs::parse_target_pane_id` is
//! `pane.detach`'s own fallback for a pane that has already closed (see
//! `pane_detach_new_grammar_target.rs`'s own doc comment for the full
//! shape of why it exists). It decides which grammar to read the raw
//! target string as by checking that string's own, *unstripped*
//! characters for `/` - so a `steg://local/`-wrapped target (three
//! literal `/` characters, the scheme itself) is always read as the
//! *old* grammar there, taking its `target.rsplit('/').next()` branch
//! instead of `steg_kernel::pane_part_new`. For a fully-scoped
//! `steg://local/<session>:<tab>.<pane>` target, that yields the whole
//! `<session>:<tab>.<pane>` string (there is no `/` inside the scheme's
//! own payload to split on), which is not a bare hex `PaneId`, so the
//! fallback finds nothing and the original tree error (the pane no
//! longer exists) reaches the client instead: this connection's own
//! `pane_streams` bookkeeping for that stream is never released.
//!
//! This file is otherwise `pane_detach_new_grammar_target.rs` unchanged
//! (same server, same real socket, same real program) - the one
//! difference is the target `pane.detach` itself is sent, which is
//! wrapped in `steg://local/` where that file's own is not.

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
    ClientKind, Connection, Incoming, PaneAttached, Response, WireRole as Role, description,
    parse_server_hello,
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

/// A working `PATH` is required: this file's own test starts a real
/// program over the real socket, the same reasoning `attach.rs`'s own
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
    let hello_bytes = Connection::send_hello("detach-scheme-test-client", ClientKind::Cli, None);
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

/// Same shape as `pane_detach_new_grammar_target.rs`'s own
/// `new_pane_running`.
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

/// The bug, reproduced directly: a pane already closed, detached by a
/// `steg://local/`-wrapped, fully-scoped (`session:tab.pane`) target,
/// must still release this connection's own attachment bookkeeping for
/// it - exactly as `pane_detach_new_grammar_target.rs`'s own test
/// already proves for the bare, unwrapped form.
#[test]
fn detaching_a_pane_that_already_closed_still_releases_the_stream_for_a_steg_scheme_target() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);

    let (session_id, tab_id, pane_id) =
        new_pane_running(&mut stream, &mut connection, vec!["sh", "-c", "exit 0"]);
    let bare_target = format!("{session_id}:{tab_id}.{pane_id}");
    let wrapped_target = format!("steg://local/{bare_target}");

    let attached = attach(&mut stream, &mut connection, &bare_target);
    assert!(attached.stream > 0);

    let mut params = Map::new();
    params.insert("target".to_string(), json!(bare_target.clone()));
    params.insert("force".to_string(), json!(true));
    let response = call_and_read_reply(&mut stream, &mut connection, "pane.close", params);
    assert!(
        matches!(response, Response::Ok(_)),
        "pane.close failed: {response:?}"
    );

    // The one line this file is actually about: the target is wrapped
    // in `steg://local/` here, where `pane_detach_new_grammar_target.rs`
    // sends the bare form.
    let mut params = Map::new();
    params.insert("target".to_string(), json!(wrapped_target.clone()));
    let response = call_and_read_reply(&mut stream, &mut connection, "pane.detach", params);
    assert!(
        matches!(response, Response::Ok(_)),
        "detaching an already-closed pane by a steg://local/-wrapped target must still \
         succeed, not fail at target resolution: {response:?}"
    );

    // The real proof the stream was actually released, not merely that
    // the first detach's own reply said Ok - same reasoning as
    // `pane_detach_new_grammar_target.rs`'s own second call.
    let mut params = Map::new();
    params.insert("target".to_string(), json!(wrapped_target));
    let response = call_and_read_reply(&mut stream, &mut connection, "pane.detach", params);
    assert!(
        matches!(response, Response::Error(_)),
        "detaching the same already-closed pane twice must not succeed twice - the first \
         detach should already have released this connection's own attachment to it, leaving \
         nothing for a second detach to find: {response:?}"
    );

    stop_server(&stop, handle);
}
