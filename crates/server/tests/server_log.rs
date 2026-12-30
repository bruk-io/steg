//! What a server writes to its log, from a real `listen::run` on a thread with
//! a temporary state folder. A server killed outright is proved through the
//! real binary, in `crates/steg/tests/server_log_process.rs`.

#![expect(clippy::unwrap_used, reason = "this whole file is a test")]

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use steg_sdk::{
    ClientKind, Connection, Incoming, Response, WireRole as Role, description, parse_server_hello,
};
use steg_server::{LoginShell, ServerConfig, Stopper, serve};

#[path = "support/mod.rs"]
mod support;
use support::{ScopedTempDir, run_bounded, scoped_socket_path};

const BOUND: Duration = Duration::from_secs(10);

fn config(socket: &Path, state: &Path, idle_timeout: Option<Duration>) -> ServerConfig {
    ServerConfig {
        socket_path: Some(socket.to_path_buf()),
        state_dir: Some(state.to_path_buf()),
        idle_timeout,
        login: LoginShell {
            argv0: "/bin/sh".to_string(),
            home: "/tmp".to_string(),
            user: None,
            base_env: vec![("PATH".into(), "/usr/bin:/bin".into())],
        },
        ..ServerConfig::default()
    }
}

/// A server on a thread, once it accepts connections.
fn start(config: ServerConfig) -> (Stopper, JoinHandle<()>) {
    let socket = config.socket_path.clone().unwrap();
    let stop = Stopper::new();
    let thread = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            serve(&config, &stop, None).unwrap();
        })
    };
    let deadline = Instant::now() + BOUND;
    while UnixStream::connect(&socket).is_err() {
        assert!(Instant::now() < deadline, "server never started accepting");
        std::thread::sleep(Duration::from_millis(5));
    }
    (stop, thread)
}

fn ended(thread: JoinHandle<()>) {
    run_bounded("the server to end", BOUND, move || thread.join().unwrap());
}

/// Makes each call in turn on one connection and expects each to succeed.
fn call(socket: &Path, calls: &[(&str, Value)]) {
    let mut stream = UnixStream::connect(socket).unwrap();
    stream.set_read_timeout(Some(BOUND)).unwrap();
    stream
        .write_all(&Connection::send_hello(
            "server-log-test",
            ClientKind::Cli,
            None,
        ))
        .unwrap();
    let mut connection = Connection::new(Role::Client, description());
    let next = |stream: &mut UnixStream, connection: &mut Connection| loop {
        if let Some(incoming) = connection.poll() {
            return incoming;
        }
        let mut buf = [0_u8; 4096];
        let n = stream.read(&mut buf).expect("reading from the server");
        assert!(n > 0, "server closed early");
        connection.receive(&buf[..n]);
    };
    let Incoming::Hello(hello) = next(&mut stream, &mut connection) else {
        panic!("expected the server's hello");
    };
    parse_server_hello(&hello).unwrap();

    for (method, params) in calls {
        let params: Map<String, Value> = params.as_object().unwrap().clone();
        let (_, bytes) = connection.call(method, params).unwrap();
        stream.write_all(&bytes).unwrap();
        let Incoming::Reply { response, .. } = next(&mut stream, &mut connection) else {
            panic!("expected a reply to {method}");
        };
        assert!(
            matches!(response, Response::Ok(_)),
            "{method}: {response:?}"
        );
    }
}

/// The log files in `state`, in name order.
fn logs(state: &Path) -> Vec<PathBuf> {
    let mut logs: Vec<PathBuf> = std::fs::read_dir(state)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "log"))
        .collect();
    logs.sort();
    logs
}

/// Each line of a log, less its time.
fn records(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log)
        .unwrap()
        .lines()
        .map(|line| {
            let (at, record) = line.split_once(' ').unwrap();
            assert!(at.ends_with('Z') && at.contains('T'), "{line}");
            record.to_string()
        })
        .collect()
}

fn assert_start(record: &str, on_demand: bool) {
    assert!(
        record.starts_with(&format!("start pid={} commit=", std::process::id())),
        "{record}"
    );
    assert!(
        record.ends_with(&format!(" on_demand={on_demand}")),
        "{record}"
    );
}

/// The records of one server that was asked to stop with `server.stop`.
fn asked_stop(idle_timeout: Option<Duration>) -> Vec<String> {
    let (dir, socket) = scoped_socket_path("s.sock");
    let state = dir.path("steg");
    let (_stop, thread) = start(config(&socket, &state, idle_timeout));

    call(&socket, &[("server.stop", json!({}))]);
    ended(thread);

    let [log] = &logs(&state)[..] else {
        panic!("expected one log, got {:?}", logs(&state));
    };
    records(log)
}

#[test]
fn an_explicit_server_told_to_stop_records_its_start_and_an_asked_stop() {
    let records = asked_stop(None);

    assert_eq!(records.len(), 2, "{records:?}");
    assert_start(&records[0], false);
    assert_eq!(records[1], "stop reason=asked");
}

#[test]
fn an_on_demand_server_told_to_stop_records_an_asked_stop() {
    let records = asked_stop(Some(Duration::from_secs(600)));

    assert_eq!(records.len(), 2, "{records:?}");
    assert_start(&records[0], true);
    assert_eq!(records[1], "stop reason=asked");
}

#[test]
fn an_on_demand_server_left_alone_records_an_idle_stop() {
    let (dir, socket) = scoped_socket_path("s.sock");
    let state = dir.path("steg");
    let config = config(&socket, &state, Some(Duration::from_millis(200)));
    let stop = Stopper::new();

    // Not through `start`: the server can be gone before a connect finds it.
    ended(std::thread::spawn(move || {
        serve(&config, &stop, None).unwrap();
    }));

    let records = records(&logs(&state)[0]);
    assert_eq!(records.len(), 2, "{records:?}");
    assert_start(&records[0], true);
    assert_eq!(records[1], "stop reason=idle");
}

#[test]
fn two_servers_on_two_sockets_leave_two_logs_each_with_one_start() {
    let shared = ScopedTempDir::new();
    let state = shared.path("steg");
    let (_one_dir, one) = scoped_socket_path("one.sock");
    let (_two_dir, two) = scoped_socket_path("two.sock");

    let first = start(config(&one, &state, None));
    let second = start(config(&two, &state, None));
    for (stop, thread) in [first, second] {
        stop.stop();
        ended(thread);
    }

    let logs = logs(&state);
    assert_eq!(logs.len(), 2, "{logs:?}");
    for log in logs {
        let records = records(&log);
        assert_eq!(records.len(), 2, "{records:?}");
        assert_start(&records[0], false);
    }
}

/// `XDG_STATE_HOME` naming a plain file: there is no folder to make.
#[test]
fn a_log_that_cannot_be_written_stops_neither_a_session_nor_the_server() {
    let (dir, socket) = scoped_socket_path("s.sock");
    let plain = dir.path("plain");
    std::fs::write(&plain, "kept").unwrap();
    let state = steg_sdk::state_dir(Some(&plain), None).unwrap();
    let (_stop, thread) = start(config(&socket, &state, None));

    call(
        &socket,
        &[
            (
                "session.new",
                json!({ "program": ["sh", "-c", "sleep 60"] }),
            ),
            ("server.stop", json!({ "force": true })),
        ],
    );
    ended(thread);

    assert_eq!(std::fs::read_to_string(&plain).unwrap(), "kept");
}
