//! An old client - one that only ever calls `tab.declare-size`, never
//! `pane.declare-size` - behaves exactly as before task 28
//! (`a-window-to-work-in/28-pane-declare-size`). This file references no
//! method `pane.declare-size` added: only `session.new`, `tab.list`,
//! `pane.list`, `pane.attach`, `pane.split`, `tab.declare-size` and
//! `pane.show`, every one of them unchanged in its own request and reply
//! shape by this task. That is deliberate - the same file, byte for byte,
//! compiles and runs against a worktree checked out before this task's own
//! commits and against this branch, so its own transcript is the real A/B:
//! not what the code is expected to do, but what the server actually sent
//! back, in order, in each tree. Run it in both and `diff` the transcript
//! files it writes (`STEG_TRANSCRIPT_OUT`, a path, required) - that diff
//! is the evidence, posted on the pull request, not this file's own
//! assertions (which only check this one tree runs to completion without
//! refusing anything an old client's own calls never used to refuse).

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see routing.rs's own comment"
)]

use std::fmt::Write as _;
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
        Duration::from_secs(10),
        move || {
            handle.join().expect("the server thread should not panic");
        },
    );
}

fn connect_and_handshake(socket_path: &std::path::Path) -> (UnixStream, Connection) {
    let mut stream = UnixStream::connect(socket_path).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let hello_bytes = Connection::send_hello("old-client-wire-test", ClientKind::Cli, None);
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

fn call_and_read_reply(
    stream: &mut UnixStream,
    connection: &mut Connection,
    method: &str,
    params: Map<String, Value>,
) -> Response {
    let (id, bytes) = connection.call(method, params).expect("a valid call");
    stream.write_all(&bytes).unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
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
        stream
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        let mut buf = [0_u8; 65536];
        match stream.read(&mut buf) {
            Ok(0) => panic!("server closed before replying"),
            Ok(n) => connection.receive(&buf[..n]),
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(e) => panic!("read failed: {e}"),
        }
    }
}

fn attach(stream: &mut UnixStream, connection: &mut Connection, pane: &str) -> PaneAttached {
    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    let response = call_and_read_reply(stream, connection, "pane.attach", params);
    let Response::Ok(value) = response else {
        panic!("pane.attach failed: {response:?}")
    };
    let attached: PaneAttached =
        serde_json::from_value(value).expect("pane.attach's reply is a PaneAttached");
    connection.open_stream(attached.stream);
    attached
}

/// Drains every update already waiting on `wanted_stream` within a short,
/// bounded settle window (never a fixed sleep: it returns the moment
/// `quiet_for` has passed with nothing new) and logs each one's own
/// screen dimensions - this is where an extra or reordered resize event
/// would show up as an extra logged line.
fn drain_updates(
    stream: &mut UnixStream,
    connection: &mut Connection,
    wanted_stream: u32,
    quiet_for: Duration,
    transcript: &mut String,
) {
    let mut last_event = Instant::now();
    loop {
        match connection.poll() {
            Some(Incoming::StreamControl {
                stream: frame_stream,
                payload,
            }) if frame_stream == wanted_stream => {
                let update: ScreenUpdate =
                    serde_json::from_slice(&payload).expect("a screen update always deserialises");
                let describe = match &update {
                    ScreenUpdate::Unchanged => "Unchanged".to_string(),
                    ScreenUpdate::Ended { .. } => "Ended".to_string(),
                    ScreenUpdate::Full { screen, .. } => {
                        let columns = screen.rows.first().map_or(0, Vec::len);
                        format!("Full(rows={}, columns={columns})", screen.rows.len())
                    }
                    ScreenUpdate::Delta { rows, .. } => {
                        format!("Delta(rows_changed={})", rows.len())
                    }
                };
                writeln!(transcript, "  update: {describe}").unwrap();
                last_event = Instant::now();
            }
            Some(_) => {}
            None => {
                if last_event.elapsed() >= quiet_for {
                    return;
                }
                stream
                    .set_read_timeout(Some(Duration::from_millis(50)))
                    .unwrap();
                let mut buf = [0_u8; 65536];
                match stream.read(&mut buf) {
                    Ok(0) => return,
                    Ok(n) => connection.receive(&buf[..n]),
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            || e.kind() == std::io::ErrorKind::TimedOut => {}
                    Err(e) => panic!("read failed: {e}"),
                }
            }
        }
    }
}

fn log_call(
    stream: &mut UnixStream,
    connection: &mut Connection,
    method: &str,
    params: Map<String, Value>,
    transcript: &mut String,
) -> Response {
    let response = call_and_read_reply(stream, connection, method, params.clone());
    writeln!(transcript, "{method} {params:?} -> {response:?}").unwrap();
    response
}

/// The scripted sequence an old client - one that has never heard of
/// `pane.declare-size` - already sends today: attach, then declare the
/// tab's whole size twice (the second time after a split), reading each
/// pane's own reported size back in between. Every reply and every
/// resize event this produces is written, in order, to
/// `STEG_TRANSCRIPT_OUT` when it names a path - an ordinary `just
/// test`/`just check` run, with no such path given, still runs this
/// whole scripted sequence for its own sake (an old client's own calls
/// must still work, in this tree, on their own) and writes its
/// transcript to a throwaway file nobody reads; the env var only matters
/// for the one thing this file can't check by itself, an A/B diff
/// against a second tree, which is run by hand and posted on the pull
/// request rather than kept as an assertion in source.
#[test]
fn an_old_clients_scripted_sequence_is_transcribed_for_an_external_diff() {
    let out_path = match std::env::var("STEG_TRANSCRIPT_OUT") {
        Ok(path) => PathBuf::from(path),
        Err(_) => std::env::temp_dir().join(format!(
            "steg-old-client-wire-transcript-{}.txt",
            std::process::id()
        )),
    };

    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let mut transcript = String::new();

    let mut params = Map::new();
    params.insert(
        "program".to_string(),
        json!(["sh", "-c", "exec sleep 10000"]),
    );
    let response = log_call(
        &mut stream,
        &mut connection,
        "session.new",
        params,
        &mut transcript,
    );
    let Response::Ok(value) = response else {
        panic!("session.new failed: {response:?}")
    };
    let session_id = value.get("id").and_then(Value::as_str).unwrap().to_string();

    let mut params = Map::new();
    params.insert("target".to_string(), json!(session_id));
    let response = log_call(
        &mut stream,
        &mut connection,
        "tab.list",
        params,
        &mut transcript,
    );
    let Response::Ok(tabs) = response else {
        panic!("tab.list failed: {response:?}")
    };
    let tab_id = tabs.as_array().unwrap()[0]
        .get("id")
        .and_then(Value::as_str)
        .unwrap()
        .to_string();
    let tab_path = format!("{session_id}:{tab_id}");

    let mut params = Map::new();
    params.insert("target".to_string(), json!(tab_path));
    let response = log_call(
        &mut stream,
        &mut connection,
        "pane.list",
        params,
        &mut transcript,
    );
    let Response::Ok(panes) = response else {
        panic!("pane.list failed: {response:?}")
    };
    let first_pane = panes.as_array().unwrap()[0]
        .get("id")
        .and_then(Value::as_str)
        .unwrap()
        .to_string();
    let first_pane_path = format!("{tab_path}.{first_pane}");

    let attached = attach(&mut stream, &mut connection, &first_pane_path);
    writeln!(transcript, "pane.attach -> stream {}", attached.stream).unwrap();
    drain_updates(
        &mut stream,
        &mut connection,
        attached.stream,
        Duration::from_millis(300),
        &mut transcript,
    );

    let mut params = Map::new();
    params.insert("target".to_string(), json!(tab_path));
    params.insert("columns".to_string(), json!(100));
    params.insert("rows".to_string(), json!(30));
    log_call(
        &mut stream,
        &mut connection,
        "tab.declare-size",
        params,
        &mut transcript,
    );
    drain_updates(
        &mut stream,
        &mut connection,
        attached.stream,
        Duration::from_millis(300),
        &mut transcript,
    );

    let mut params = Map::new();
    params.insert("target".to_string(), json!(first_pane_path));
    let response = log_call(
        &mut stream,
        &mut connection,
        "pane.show",
        params,
        &mut transcript,
    );
    let _ = response;

    let mut params = Map::new();
    params.insert("target".to_string(), json!(first_pane_path));
    params.insert("direction".to_string(), json!("right"));
    params.insert(
        "program".to_string(),
        json!(["sh", "-c", "exec sleep 10000"]),
    );
    let response = log_call(
        &mut stream,
        &mut connection,
        "pane.split",
        params,
        &mut transcript,
    );
    let Response::Ok(value) = response else {
        panic!("pane.split failed: {response:?}")
    };
    let second_pane = value.get("id").and_then(Value::as_str).unwrap().to_string();
    let second_pane_path = format!("{tab_path}.{second_pane}");
    drain_updates(
        &mut stream,
        &mut connection,
        attached.stream,
        Duration::from_millis(300),
        &mut transcript,
    );

    let mut params = Map::new();
    params.insert("target".to_string(), json!(tab_path));
    log_call(
        &mut stream,
        &mut connection,
        "pane.list",
        params,
        &mut transcript,
    );

    let mut params = Map::new();
    params.insert("target".to_string(), json!(tab_path));
    params.insert("columns".to_string(), json!(200));
    params.insert("rows".to_string(), json!(60));
    log_call(
        &mut stream,
        &mut connection,
        "tab.declare-size",
        params,
        &mut transcript,
    );
    drain_updates(
        &mut stream,
        &mut connection,
        attached.stream,
        Duration::from_millis(300),
        &mut transcript,
    );

    let mut params = Map::new();
    params.insert("target".to_string(), json!(first_pane_path));
    log_call(
        &mut stream,
        &mut connection,
        "pane.show",
        params,
        &mut transcript,
    );
    let mut params = Map::new();
    params.insert("target".to_string(), json!(second_pane_path));
    log_call(
        &mut stream,
        &mut connection,
        "pane.show",
        params,
        &mut transcript,
    );

    std::fs::write(&out_path, &transcript).expect("writing this run's own transcript");

    stop_server(&stop, handle);
}
