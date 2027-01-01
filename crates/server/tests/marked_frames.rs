//! Synchronised output (mode 2026) with a real program (`trust-full-screen-programs` R7 to R9):
//! what an attachment and `pane.capture` show while it holds a frame back, and what ends the hold.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see routing.rs's own comment"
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

/// This file's own connections' default read timeout - the same bound
/// `attach.rs`/`pane_send.rs` already settled on (TASK-1.123).
const DEFAULT_READ_TIMEOUT: Duration = Duration::from_secs(15);

/// A working `PATH` is required (TASK-1.87): every program this file
/// starts is given explicitly (never the caller's own `$SHELL`/`$HOME`).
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
    stream.set_read_timeout(Some(DEFAULT_READ_TIMEOUT)).unwrap();
    let hello_bytes = Connection::send_hello("capture-test-client", ClientKind::Cli, None);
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
    // `next_update` leaves its own short timeout on the socket, which would end this wait.
    stream.set_read_timeout(Some(DEFAULT_READ_TIMEOUT)).unwrap();
    let (id, bytes) = connection.call(method, params).expect("a valid call");
    stream.write_all(&bytes).unwrap();
    let deadline = Instant::now() + Duration::from_secs(20); // above DEFAULT_READ_TIMEOUT (15s)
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
/// socket, and returns that pane's own full `session/tab/pane` path - the
/// same helper `attach.rs`/`pane_send.rs` each already have their own
/// copy of.
fn new_pane_running(
    stream: &mut UnixStream,
    connection: &mut Connection,
    program: Vec<&str>,
) -> String {
    let mut params = Map::new();
    params.insert("program".to_string(), json!(program));
    let response = call_and_read_reply(stream, connection, "session.new", params);
    let Response::Ok(session_id) = response else {
        panic!("session.new failed: {response:?}")
    };
    let session_id = session_id
        .get("id")
        .and_then(Value::as_str)
        .expect("session.new returns {\"id\": ...}");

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
        .expect("each pane record has an id");

    format!("{session_id}:{tab_id}.{pane_id}")
}

fn attach(stream: &mut UnixStream, connection: &mut Connection, pane: &str) -> PaneAttached {
    // `next_update` leaves its own short timeout on the socket, which would end this wait.
    stream.set_read_timeout(Some(DEFAULT_READ_TIMEOUT)).unwrap();
    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    let (id, bytes) = connection
        .call("pane.attach", params)
        .expect("a valid call");
    stream.write_all(&bytes).unwrap();

    let deadline = Instant::now() + Duration::from_secs(20);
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
                    Err(e) => panic!("read failed: {e}"),
                }
            }
        }
    }
}

fn screen_text(screen: &steg_sdk::Screen) -> String {
    screen
        .rows
        .iter()
        .map(|row| row.iter().map(|run| run.text.as_str()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

/// A server, one client of it, and that client's one pane.
struct Fixture {
    _socket_dir: ScopedTempDir,
    stop: Stopper,
    server: Option<std::thread::JoinHandle<()>>,
    stream: UnixStream,
    connection: Connection,
    pane: String,
}

impl Fixture {
    /// A pane running `script`, which starts with its terminal not echoing and says `ready`.
    /// It is returned once it has said so.
    fn start(script: &str) -> Self {
        let (socket_dir, socket_path, stop, server) = start_server();
        let (mut stream, mut connection) = connect_and_handshake(&socket_path);
        let script = format!("stty -echo; echo ready; {script}");
        let pane = new_pane_running(&mut stream, &mut connection, vec!["sh", "-c", &script]);
        let mut fixture = Self {
            _socket_dir: socket_dir,
            stop,
            server: Some(server),
            stream,
            connection,
            pane,
        };
        fixture.wait_until_written("ready");
        fixture
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        let Value::Object(params) = params else {
            panic!("params are an object")
        };
        match call_and_read_reply(&mut self.stream, &mut self.connection, method, params) {
            Response::Ok(value) => value,
            Response::Error(error) => panic!("{method} failed: {error:?}"),
        }
    }

    /// Sends the line the program is waiting to read.
    fn go(&mut self) {
        let pane = self.pane.clone();
        self.call("pane.send", json!({"target": pane, "text": "\n"}));
    }

    fn capture(&mut self, scrollback: bool) -> String {
        let pane = self.pane.clone();
        let reply = self.call(
            "pane.capture",
            json!({"target": pane, "scrollback": scrollback}),
        );
        reply.as_str().unwrap().to_string()
    }

    /// Waits until the program has written `marker`, held back or not: `pane capture
    /// --scrollback` reads the terminal as it stands.
    fn wait_until_written(&mut self, marker: &str) {
        let deadline = Instant::now() + DEFAULT_READ_TIMEOUT;
        while !self.capture(true).contains(marker) {
            assert!(Instant::now() < deadline, "{marker:?} was never written");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn attach(&mut self) -> PaneAttached {
        attach(&mut self.stream, &mut self.connection, &self.pane)
    }

    /// The first whole screen or changed rows on `stream` that show `marker`, as text.
    fn wait_for_update(&mut self, stream: u32, marker: &str) -> String {
        let deadline = Instant::now() + DEFAULT_READ_TIMEOUT;
        loop {
            let update = next_update(
                &mut self.stream,
                &mut self.connection,
                stream,
                DEFAULT_READ_TIMEOUT,
            );
            let text = match update {
                ScreenUpdate::Full { screen, .. } => screen_text(&screen),
                ScreenUpdate::Delta { rows, .. } => rows
                    .iter()
                    .flat_map(|(_, row)| row.iter().map(|run| run.text.as_str()))
                    .collect(),
                other @ (ScreenUpdate::Unchanged | ScreenUpdate::Ended { .. }) => {
                    panic!("{other:?} arrived before {marker:?}")
                }
            };
            if text.contains(marker) {
                return text;
            }
            assert!(Instant::now() < deadline, "{marker:?} never arrived");
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Some(server) = self.server.take() {
            stop_server(&self.stop, server);
        }
    }
}

#[test]
fn a_marked_frame_is_held_from_capture_and_attach_until_it_ends() {
    let mut pane = Fixture::start(
        "read a; printf '\\033[?2026h'; echo held; read b; printf '\\033[?2026l'; read c",
    );
    pane.go();
    pane.wait_until_written("held");
    assert!(!pane.capture(false).contains("held"));
    let attached = pane.attach();
    assert!(screen_text(&attached.snapshot).contains("ready"));
    assert!(!screen_text(&attached.snapshot).contains("held"));

    pane.go();
    pane.wait_for_update(attached.stream, "held");
    assert!(pane.capture(false).contains("held"));
}

#[test]
fn each_frame_is_shown_when_the_next_begins_in_the_same_write() {
    let mut pane = Fixture::start(
        "printf '\\033[?2026h'; for n in 1 2 3 4; do read a; \
         printf '\\033[?2026l\\033[2J\\033[Hframe%s\\033[?2026h\\033[Hhidden' $n; done; read b",
    );
    let attached = pane.attach();
    for n in 1..=4 {
        pane.go();
        let shown = pane.wait_for_update(attached.stream, &format!("frame{n}"));
        assert!(!shown.contains("hidden"), "{shown:?}");
    }
}

#[test]
fn a_mark_never_ended_is_released_after_a_second() {
    let mut pane = Fixture::start("read a; printf '\\033[?2026h'; echo held; read b");
    let attached = pane.attach();
    let before = Instant::now();
    pane.go();
    pane.wait_for_update(attached.stream, "held");
    let held_for = before.elapsed();
    assert!(held_for >= Duration::from_secs(1), "{held_for:?}");
    assert!(held_for < Duration::from_secs(10), "{held_for:?}");
}

#[test]
fn marking_again_does_not_restart_the_second() {
    // Marked again every fifth of a second, for longer than the test waits: were each mark
    // to restart the second, nothing would be shown.
    let mut pane = Fixture::start(
        "read a; printf '\\033[?2026h'; echo held; n=0; \
         while [ $n -lt 150 ]; do sleep 0.2; printf '\\033[?2026h'; n=$((n+1)); done",
    );
    let attached = pane.attach();
    let before = Instant::now();
    pane.go();
    pane.wait_for_update(attached.stream, "held");
    let held_for = before.elapsed();
    assert!(held_for >= Duration::from_secs(1), "{held_for:?}");
    assert!(held_for < Duration::from_secs(10), "{held_for:?}");
}

#[test]
fn a_resize_ends_a_frame_with_nothing_lost() {
    let mut pane = Fixture::start("read a; printf '\\033[?2026h'; echo held; read b");
    let attached = pane.attach();
    pane.go();
    pane.wait_until_written("held");
    assert!(!pane.capture(false).contains("held"));

    let tab = pane.pane.rsplit_once('.').unwrap().0.to_string();
    let size = json!({"target": tab, "columns": 60, "rows": attached.snapshot.size.rows()});
    pane.call("tab.declare-size", size);
    let shown = pane.capture(false);
    assert!(
        shown.contains("ready") && shown.contains("held"),
        "{shown:?}"
    );
}

#[test]
fn a_reset_ends_a_frame() {
    let mut pane = Fixture::start(
        "read a; printf '\\033[?2026h'; echo held; printf '\\033c'; echo after-reset; read b",
    );
    pane.go();
    pane.wait_until_written("after-reset");
    assert!(pane.capture(false).contains("after-reset"));
}

#[test]
fn a_program_that_ends_mid_frame_leaves_what_it_wrote() {
    let mut pane = Fixture::start("read a; printf '\\033[?2026h'; echo last-words");
    let attached = pane.attach();
    pane.go();
    pane.wait_for_update(attached.stream, "last-words");
    assert!(pane.capture(false).contains("last-words"));
}
