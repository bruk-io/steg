//! `pane.declare-size` over a real socket (`a-window-to-work-in` task 28):
//! a pane's own declared size, independent of its siblings and of any size
//! declared for its tab. Proven with real programs in real ptys, the same
//! shape `pane_send.rs` already uses - a new file, not that one, for the
//! same reason that file is not `attach.rs` (`tests/support/mod.rs`'s own
//! doc: "each file under `tests/` is its own compilation unit"); the
//! helpers below (the handshake, `call_and_read_reply`, `new_pane_running`,
//! `attach`) are this file's own small, self-contained copies.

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
    ClientKind, Connection, ErrorCode, Incoming, PaneAttached, Response, ScreenUpdate,
    WireRole as Role, description, parse_server_hello,
};
use steg_server::{LoginShell, ServerConfig, Stopper, serve};

#[path = "support/mod.rs"]
mod support;
use support::{ScopedTempDir, run_bounded, scoped_socket_path};

/// A working `PATH` is required (TASK-1.87) - every program this file
/// starts is given explicitly (never the caller's own `$SHELL`/`HOME`).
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

/// Starts a real server on its own socket, inside its own scoped
/// temporary directory - the same shape `pane_send.rs`'s own
/// `start_server` already has.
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
    let hello_bytes =
        Connection::send_hello("pane-declare-size-test-client", ClientKind::Cli, None);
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

/// Starts a real session whose one pane runs `program`, returning the
/// `session:tab` path and the one pane's own `session:tab.pane` path - the
/// same shape `pane_send.rs`'s own `new_pane_running` has, widened to hand
/// back the tab path too (every test below needs it, to split from or to
/// declare a tab-wide size against). Also attaches `stream`/`connection`
/// itself to the new pane, discarding the resulting attachment: both
/// `tab.declare-size` and `pane.declare-size` require the calling client
/// to already view some pane in the target's own session (doc-14: "a
/// client attaches before it declares") - every test below declares a
/// size with this same connection, so it must be a viewer of this
/// session from the start, the same way a real drawing client (the app)
/// already is by the time it ever calls either method.
fn new_session_with_pane(
    stream: &mut UnixStream,
    connection: &mut Connection,
    program: Vec<&str>,
) -> (String, String) {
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
    let tab_path = format!("{session_id}:{tab_id}");

    let mut params = Map::new();
    params.insert("target".to_string(), json!(tab_path));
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
    let pane_path = format!("{tab_path}.{pane_id}");

    let _ = attach(stream, connection, &pane_path);

    (tab_path, pane_path)
}

/// Splits `pane`, running `program` in the new one - returns the new
/// pane's own `session:tab.pane` path.
fn split_pane(
    stream: &mut UnixStream,
    connection: &mut Connection,
    pane: &str,
    program: Vec<&str>,
) -> String {
    let tab_path = tab_path_of(pane);
    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    params.insert("direction".to_string(), json!("right"));
    params.insert("program".to_string(), json!(program));
    let response = call_and_read_reply(stream, connection, "pane.split", params);
    let Response::Ok(value) = response else {
        panic!("pane.split failed: {response:?}")
    };
    let new_pane = value
        .get("id")
        .and_then(Value::as_str)
        .expect("pane.split returns {\"id\": ...}");
    format!("{tab_path}.{new_pane}")
}

/// The tab a pane path names, as its own target string (`session:tab`,
/// the pane's own last segment dropped) - the same shape `pane_send.rs`'s
/// own `tab_path_of` already has.
fn tab_path_of(pane_path: &str) -> String {
    let (tab_path, _pane) = pane_path
        .rsplit_once('.')
        .expect("a pane path is always session:tab.pane");
    tab_path.to_string()
}

fn declare_tab_size(
    stream: &mut UnixStream,
    connection: &mut Connection,
    tab: &str,
    columns: u16,
    rows: u16,
) -> Response {
    let mut params = Map::new();
    params.insert("target".to_string(), json!(tab));
    params.insert("columns".to_string(), json!(columns));
    params.insert("rows".to_string(), json!(rows));
    call_and_read_reply(stream, connection, "tab.declare-size", params)
}

fn declare_pane_size(
    stream: &mut UnixStream,
    connection: &mut Connection,
    pane: &str,
    columns: u16,
    rows: u16,
) -> Response {
    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    params.insert("columns".to_string(), json!(columns));
    params.insert("rows".to_string(), json!(rows));
    call_and_read_reply(stream, connection, "pane.declare-size", params)
}

/// `pane.show`'s own `size` field, as `(columns, rows)` - `None` exactly
/// when the wire value is JSON `null` (no size at all, never guessed).
fn shown_size(
    stream: &mut UnixStream,
    connection: &mut Connection,
    pane: &str,
) -> Option<(u16, u16)> {
    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    let response = call_and_read_reply(stream, connection, "pane.show", params);
    let Response::Ok(value) = response else {
        panic!("pane.show failed: {response:?}")
    };
    match value.get("size") {
        None | Some(Value::Null) => None,
        Some(size) => {
            let columns = size
                .get("columns")
                .and_then(Value::as_u64)
                .expect("size.columns");
            let rows = size.get("rows").and_then(Value::as_u64).expect("size.rows");
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a real size never exceeds u16::MAX - the API itself refuses that"
            )]
            Some((columns as u16, rows as u16))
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

fn detach(stream: &mut UnixStream, connection: &mut Connection, pane: &str) {
    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    let response = call_and_read_reply(stream, connection, "pane.detach", params);
    assert!(
        matches!(response, Response::Ok(Value::Null)),
        "pane.detach: {response:?}"
    );
}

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

fn screen_text(screen: &steg_sdk::Screen) -> String {
    screen
        .rows
        .iter()
        .map(|row| row.iter().map(|run| run.text.as_str()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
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

/// Drains every update already waiting on `wanted_stream` within a short,
/// bounded settle window (never a fixed sleep: returns the moment
/// `quiet_for` has passed with nothing new) - used to consume whatever an
/// attach or an earlier call already produced, so only the specific
/// sequence a test is actually about remains to examine with
/// [`next_update`]/[`assert_no_update_within`].
fn drain_updates_quiet(
    stream: &mut UnixStream,
    connection: &mut Connection,
    wanted_stream: u32,
    quiet_for: Duration,
) {
    let mut last_event = Instant::now();
    loop {
        match connection.poll() {
            Some(Incoming::StreamControl {
                stream: frame_stream,
                ..
            }) if frame_stream == wanted_stream => {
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

/// Asserts no update arrives on `wanted_stream` within `timeout` - the real proof that a
/// call changed nothing observable for this pane, not merely that this test did not
/// happen to read one before its own deadline.
fn assert_no_update_within(
    stream: &mut UnixStream,
    connection: &mut Connection,
    wanted_stream: u32,
    timeout: Duration,
) {
    let deadline = Instant::now() + timeout;
    loop {
        match connection.poll() {
            Some(Incoming::StreamControl {
                stream: frame_stream,
                payload,
            }) if frame_stream == wanted_stream => {
                let update: ScreenUpdate =
                    serde_json::from_slice(&payload).expect("a screen update always deserialises");
                panic!(
                    "expected no update on stream {wanted_stream} within {timeout:?}, got \
                     {update:?}"
                );
            }
            Some(_) => {}
            None => {
                if Instant::now() >= deadline {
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

/// Waits (bounded) for `ScreenUpdate::Ended` on `wanted_stream` - the
/// program behind the attached pane has really exited, not merely
/// printed something that looks like it has.
fn wait_for_ended(
    stream: &mut UnixStream,
    connection: &mut Connection,
    wanted_stream: u32,
    timeout: Duration,
) {
    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(
            !remaining.is_zero(),
            "never saw the program end within {timeout:?}"
        );
        if matches!(
            next_update(stream, connection, wanted_stream, remaining),
            ScreenUpdate::Ended { .. }
        ) {
            return;
        }
    }
}

/// A program that prints `stty size`'s own two numbers (rows, then
/// columns) in a loop, one line per read - resized, it reports the pty's
/// *current* size each time around, which is what every real-resize proof
/// below waits for. `-icanon`/`min 1 time 0` so a short loop body does not
/// buffer this program's own output waiting for a full line from stdin it
/// never reads from; `stty size` itself needs no raw mode to work.
fn stty_size_program() -> Vec<&'static str> {
    vec!["sh", "-c", "while :; do stty size; sleep 0.1; done"]
}

/// Waits (bounded, via real reads, never a sleep-poll) until the last
/// `stty size` line `held`'s own text shows is exactly `"{rows} {columns}"` -
/// the proof that the pane's own real pty, not only the API's own
/// bookkeeping, was actually resized.
fn wait_for_stty_size(
    stream: &mut UnixStream,
    connection: &mut Connection,
    held: &mut steg_sdk::Screen,
    attachment_stream: u32,
    columns: u16,
    rows: u16,
    timeout: Duration,
) {
    let wanted = format!("{rows} {columns}");
    let deadline = Instant::now() + timeout;
    loop {
        let last_line = screen_text(held)
            .lines()
            .map(str::trim)
            .rfind(|line| !line.is_empty())
            .unwrap_or("")
            .to_string();
        if last_line == wanted {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "never saw stty size report {wanted:?}; last line was {last_line:?}, full screen: \
             {:?}",
            screen_text(held)
        );
        let remaining = deadline.saturating_duration_since(Instant::now());
        let update = next_update(stream, connection, attachment_stream, remaining);
        apply_update(held, update);
    }
}

// --- 1. Two panes, two sizes, two real resizes --------------------------

#[test]
fn two_panes_declare_different_sizes_each_reports_its_own_and_is_really_resized() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let (_tab, first) = new_session_with_pane(&mut stream, &mut connection, stty_size_program());
    let second = split_pane(&mut stream, &mut connection, &first, stty_size_program());

    let (mut first_obs_stream, mut first_obs_connection) = connect_and_handshake(&socket_path);
    let first_attached = attach(&mut first_obs_stream, &mut first_obs_connection, &first);
    let mut first_held = first_attached.snapshot;
    let (mut second_obs_stream, mut second_obs_connection) = connect_and_handshake(&socket_path);
    let second_attached = attach(&mut second_obs_stream, &mut second_obs_connection, &second);
    let mut second_held = second_attached.snapshot;

    let response = declare_pane_size(&mut stream, &mut connection, &first, 40, 10);
    assert!(
        matches!(response, Response::Ok(Value::Null)),
        "pane.declare-size (first): {response:?}"
    );
    let response = declare_pane_size(&mut stream, &mut connection, &second, 100, 30);
    assert!(
        matches!(response, Response::Ok(Value::Null)),
        "pane.declare-size (second): {response:?}"
    );

    // Each reports its own declared size, not the other's - the control
    // for this half is the two expected values swapped below, in the
    // comment that names it; shown separately on the pull request, not
    // reproduced in source, since a real control changes the code under
    // test, not the test's own expectation.
    assert_eq!(
        shown_size(&mut stream, &mut connection, &first),
        Some((40, 10)),
        "the first pane's own pane.show must report its own declared size"
    );
    assert_eq!(
        shown_size(&mut stream, &mut connection, &second),
        Some((100, 30)),
        "the second pane's own pane.show must report its own declared size, not the first's"
    );

    // Each pane's own real pty was actually resized to its own size - not
    // only the API's own bookkeeping.
    wait_for_stty_size(
        &mut first_obs_stream,
        &mut first_obs_connection,
        &mut first_held,
        first_attached.stream,
        40,
        10,
        Duration::from_secs(15),
    );
    wait_for_stty_size(
        &mut second_obs_stream,
        &mut second_obs_connection,
        &mut second_held,
        second_attached.stream,
        100,
        30,
        Duration::from_secs(15),
    );

    stop_server(&stop, handle);
}

// --- 2. An undeclared sibling keeps its ratio size -----------------------

#[test]
fn an_undeclared_sibling_keeps_its_ratio_size() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let (tab, first) = new_session_with_pane(&mut stream, &mut connection, stty_size_program());
    let second = split_pane(&mut stream, &mut connection, &first, stty_size_program());

    let response = declare_tab_size(&mut stream, &mut connection, &tab, 100, 30);
    assert!(
        matches!(response, Response::Ok(Value::Null)),
        "tab.declare-size: {response:?}"
    );
    // A horizontal split at the kernel's own 1:1 ratio halves the tab's
    // own columns, keeping its rows - confirmed directly, not assumed,
    // the same arithmetic `a-window-to-work-in` task 28's own kernel unit
    // tests already check.
    let ratio_share = (50, 30);
    assert_eq!(
        shown_size(&mut stream, &mut connection, &second),
        Some(ratio_share),
        "before declaring anything for the second pane, it already shows its ratio share"
    );

    let response = declare_pane_size(&mut stream, &mut connection, &first, 20, 5);
    assert!(
        matches!(response, Response::Ok(Value::Null)),
        "pane.declare-size (first only): {response:?}"
    );

    assert_eq!(
        shown_size(&mut stream, &mut connection, &first),
        Some((20, 5)),
        "the declaring pane reports its own size"
    );
    assert_eq!(
        shown_size(&mut stream, &mut connection, &second),
        Some(ratio_share),
        "the undeclared sibling still reports its ratio share, unchanged by the other pane's \
         own declaration"
    );

    stop_server(&stop, handle);
}

// --- 3. A pane's own size needs no tab-wide size to exist ----------------

#[test]
fn a_panes_own_size_needs_no_tab_wide_size_to_exist() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let (_tab, first) = new_session_with_pane(&mut stream, &mut connection, stty_size_program());
    let second = split_pane(&mut stream, &mut connection, &first, stty_size_program());

    // No `tab.declare-size` call anywhere in this test - confirmed
    // directly: both panes report no size at all before either is
    // declared.
    assert_eq!(shown_size(&mut stream, &mut connection, &first), None);
    assert_eq!(shown_size(&mut stream, &mut connection, &second), None);

    let (mut obs_stream, mut obs_connection) = connect_and_handshake(&socket_path);
    let attached = attach(&mut obs_stream, &mut obs_connection, &first);
    let mut held = attached.snapshot;

    let response = declare_pane_size(&mut stream, &mut connection, &first, 40, 10);
    assert!(
        matches!(response, Response::Ok(Value::Null)),
        "pane.declare-size with no tab-wide size ever declared: {response:?}"
    );

    assert_eq!(
        shown_size(&mut stream, &mut connection, &first),
        Some((40, 10)),
        "the declaring pane reports its own size even though the tab has none"
    );
    assert_eq!(
        shown_size(&mut stream, &mut connection, &second),
        None,
        "the undeclared sibling reports no size at all - never a ratio share, since there is \
         no tab-wide size to divide, never an error"
    );
    wait_for_stty_size(
        &mut obs_stream,
        &mut obs_connection,
        &mut held,
        attached.stream,
        40,
        10,
        Duration::from_secs(15),
    );

    stop_server(&stop, handle);
}

// --- 4. A tab-wide re-declaration does not clobber a pane's own, in either
// --- order ----------------------------------------------------------------

#[test]
fn a_tab_wide_redeclaration_does_not_clobber_a_panes_own_in_either_order() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);

    // Order one: tab-wide, then per-pane (`a-window-to-work-in` task 04's
    // own stated order) - a fresh session and tab of its own, so neither
    // ordering's own state leaks into the other.
    {
        let (tab, first) = new_session_with_pane(&mut stream, &mut connection, stty_size_program());
        let second = split_pane(&mut stream, &mut connection, &first, stty_size_program());
        declare_tab_size(&mut stream, &mut connection, &tab, 100, 30);
        declare_pane_size(&mut stream, &mut connection, &first, 40, 10);
        declare_tab_size(&mut stream, &mut connection, &tab, 200, 60);
        assert_eq!(
            shown_size(&mut stream, &mut connection, &first),
            Some((40, 10)),
            "tab-wide first, then per-pane: the pane's own declaration survives a later \
             tab-wide re-declaration"
        );
        assert_eq!(
            shown_size(&mut stream, &mut connection, &second),
            Some((100, 60)),
            "tab-wide first, then per-pane: the undeclared sibling re-derives by ratio from \
             the new tab-wide total"
        );
    }

    // Order two: per-pane, then tab-wide - proves the guarantee does not
    // secretly depend on the first ordering, now that neither call can
    // refuse for lack of the other.
    {
        let (tab, first) = new_session_with_pane(&mut stream, &mut connection, stty_size_program());
        let second = split_pane(&mut stream, &mut connection, &first, stty_size_program());
        declare_pane_size(&mut stream, &mut connection, &first, 40, 10);
        declare_tab_size(&mut stream, &mut connection, &tab, 200, 60);
        assert_eq!(
            shown_size(&mut stream, &mut connection, &first),
            Some((40, 10)),
            "per-pane first, then tab-wide: the pane's own declaration still survives"
        );
        assert_eq!(
            shown_size(&mut stream, &mut connection, &second),
            Some((100, 60)),
            "per-pane first, then tab-wide: the undeclared sibling still re-derives by ratio"
        );
    }

    stop_server(&stop, handle);
}

// --- 5. Detaching drops the declaration; the ratio size returns ---------

#[test]
fn detaching_drops_the_declaration_and_the_ratio_size_returns() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let (tab, first) = new_session_with_pane(&mut stream, &mut connection, stty_size_program());
    let second = split_pane(&mut stream, &mut connection, &first, stty_size_program());
    declare_tab_size(&mut stream, &mut connection, &tab, 100, 30);

    // The declaring client stays attached to `second` throughout, so it
    // remains this session's latest client (and a viewer of it) after it
    // detaches from `first` - otherwise detaching from its only pane
    // would drop it from being a candidate "latest" client at all, and
    // the ratio share would return for that reason alone, telling
    // nothing apart from whether `forget_pane` itself ran.
    let second_attached = attach(&mut stream, &mut connection, &second);

    let response = declare_pane_size(&mut stream, &mut connection, &first, 40, 10);
    assert!(
        matches!(response, Response::Ok(Value::Null)),
        "pane.declare-size: {response:?}"
    );
    assert_eq!(
        shown_size(&mut stream, &mut connection, &first),
        Some((40, 10))
    );

    detach(&mut stream, &mut connection, &first);

    assert_eq!(
        shown_size(&mut stream, &mut connection, &first),
        Some((50, 30)),
        "once the declaring client detaches, the ratio share returns"
    );
    assert_eq!(
        shown_size(&mut stream, &mut connection, &second),
        Some((50, 30)),
        "the sibling was always ratio-derived and is unaffected either way"
    );

    let _ = second_attached;
    stop_server(&stop, handle);
}

// --- 6. A closed pane refuses cleanly -------------------------------------

#[test]
fn declare_size_against_a_closed_pane_refuses_cleanly() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let (_tab, first) = new_session_with_pane(&mut stream, &mut connection, stty_size_program());
    let second = split_pane(&mut stream, &mut connection, &first, stty_size_program());

    let mut params = Map::new();
    params.insert("target".to_string(), json!(first));
    params.insert("force".to_string(), json!(true));
    let response = call_and_read_reply(&mut stream, &mut connection, "pane.close", params);
    assert!(
        matches!(response, Response::Ok(Value::Null)),
        "pane.close: {response:?}"
    );

    // Corroboration, not the proof (the same honest distinction
    // `pane_send.rs`'s own `pane_send_refuses_a_pane_with_no_running_
    // program` already draws): the surviving sibling's own reported size
    // is read both before and after the refused call, to show the
    // refusal leaves the rest of the tab exactly as it was - this cannot,
    // on its own, tell "refused" apart from "silently accepted with
    // nothing observable to show for it." The error code below is the
    // real, controlled proof. "Nothing is written" to the closed pane's
    // own id specifically is unobservable through the wire once it is
    // gone (nothing can ever target it again to ask); that half is
    // proven at the kernel level instead
    // (`declare_pane_size_on_a_closed_pane_is_refused_and_writes_nothing`,
    // `crates/kernel/src/tree.rs`), which can read `Client::declared_
    // pane_size` directly.
    let before = shown_size(&mut stream, &mut connection, &second);

    let response = declare_pane_size(&mut stream, &mut connection, &first, 40, 10);
    let Response::Error(error) = response else {
        panic!("expected pane.declare-size to refuse a closed pane, got {response:?}")
    };
    assert_eq!(error.code, ErrorCode::NoSuchTarget);

    let after = shown_size(&mut stream, &mut connection, &second);
    assert_eq!(
        before, after,
        "the refused call leaves the rest of the tab exactly as it was"
    );

    stop_server(&stop, handle);
}

// --- An ended pane (its program has exited, but the pane itself has not
// --- been closed) --------------------------------------------------------

#[test]
fn declare_size_against_an_ended_pane_succeeds_and_resizes_nothing() {
    // Distinct from "closed" (above): `pane.close` removes the pane from
    // the tree itself, so `pane.declare-size` refuses before it ever
    // reaches a real pty handle. A program merely *ending* leaves the
    // pane's own record in the tree exactly as it was (still listed,
    // still targetable, `program_status: "ended"`) - only the pane's own
    // OS-level pty handle is gone. `pane.declare-size` has no reason to
    // refuse a target the tree still holds, so this call must succeed;
    // the real question is only whether the size change it reports is
    // ever written anywhere real once there is no live handle left to
    // write it to.
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let (tab, first) =
        new_session_with_pane(&mut stream, &mut connection, vec!["sh", "-c", "exit 0"]);
    let second = split_pane(&mut stream, &mut connection, &first, stty_size_program());
    declare_tab_size(&mut stream, &mut connection, &tab, 100, 30);

    let (mut obs_stream, mut obs_connection) = connect_and_handshake(&socket_path);
    let attached = attach(&mut obs_stream, &mut obs_connection, &first);
    wait_for_ended(
        &mut obs_stream,
        &mut obs_connection,
        attached.stream,
        Duration::from_secs(10),
    );

    let response = declare_pane_size(&mut stream, &mut connection, &first, 40, 10);
    assert!(
        matches!(response, Response::Ok(Value::Null)),
        "pane.declare-size against an ended pane must succeed (the tree still holds it): \
         {response:?}"
    );
    assert_eq!(
        shown_size(&mut stream, &mut connection, &first),
        Some((40, 10)),
        "the kernel's own bookkeeping still takes the declaration - this pane may yet be \
         read back before it is ever closed"
    );
    assert_eq!(
        shown_size(&mut stream, &mut connection, &second),
        Some((50, 30)),
        "the sibling, a live pane, is unaffected by a declaration against its ended neighbour"
    );

    // No crash and no stuck state is the other half of "resizes nothing
    // real": the server is still answering ordinary calls after this.
    let response = declare_pane_size(&mut stream, &mut connection, &second, 20, 8);
    assert!(
        matches!(response, Response::Ok(Value::Null)),
        "the server must still be healthy after declaring a size against an ended pane: \
         {response:?}"
    );

    stop_server(&stop, handle);
}

// --- `writes-need-a-real-target` R1: a worked-out default is for reads
// --- only - `pane.declare-size` resizes a program, so it may not use one,
// --- even against a one-session server where the guess would have been
// --- unambiguous -----------------------------------------------------------

#[test]
fn declare_size_with_no_target_and_no_context_is_refused_and_resizes_nothing() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let (tab, first) = new_session_with_pane(&mut stream, &mut connection, stty_size_program());
    declare_tab_size(&mut stream, &mut connection, &tab, 100, 30);
    let before = shown_size(&mut stream, &mut connection, &first);

    // A second connection, with no session, tab or pane of its own kind
    // in its own `Context` - never attached, never split anything - is
    // the "connection with no context" R1 names: the only session that
    // exists belongs to the first connection above, so a worked-out
    // default would (before R1) have picked it unambiguously.
    let (mut other_stream, mut other_connection) = connect_and_handshake(&socket_path);
    let mut params = Map::new();
    params.insert("columns".to_string(), json!(40));
    params.insert("rows".to_string(), json!(10));
    let response = call_and_read_reply(
        &mut other_stream,
        &mut other_connection,
        "pane.declare-size",
        params,
    );
    let Response::Error(error) = response else {
        panic!(
            "expected pane.declare-size with no target and no context to refuse, got {response:?}"
        )
    };
    assert_eq!(error.code, ErrorCode::BadRequest);
    assert!(
        !error.candidates.is_empty(),
        "R1's own refusal names the server's sessions as candidates (R9)"
    );

    assert_eq!(
        shown_size(&mut stream, &mut connection, &first),
        before,
        "the refused call must not have resized the one pane a worked-out default would \
         have picked"
    );

    stop_server(&stop, handle);
}

// --- 7. An old client, declaring only the tab, behaves byte for byte as
// --- before ----------------------------------------------------------------

#[test]
fn an_old_client_declaring_only_the_tab_behaves_as_before() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let (tab, first) = new_session_with_pane(&mut stream, &mut connection, stty_size_program());
    let second = split_pane(&mut stream, &mut connection, &first, stty_size_program());

    // This client never calls `pane.declare-size` anywhere in this test -
    // only `tab.declare-size`, the one call every client before this task
    // already makes.
    let response = declare_tab_size(&mut stream, &mut connection, &tab, 333, 77);
    assert!(
        matches!(response, Response::Ok(Value::Null)),
        "tab.declare-size: {response:?}"
    );

    // The kernel's own 1:1 ratio, confirmed directly against
    // `Layout::split_extent`'s own floor division (the same arithmetic
    // `a-window-to-work-in` task 28's own kernel unit tests check):
    // 333 * 500 / 1000 = 166 (floored), the remainder (167) to the second
    // leaf.
    assert_eq!(
        shown_size(&mut stream, &mut connection, &first),
        Some((166, 77)),
        "exactly leaf_sizes' own ratio division, as it reported before this task existed"
    );
    assert_eq!(
        shown_size(&mut stream, &mut connection, &second),
        Some((167, 77)),
        "exactly leaf_sizes' own ratio division, as it reported before this task existed"
    );

    stop_server(&stop, handle);
}

// --- `a-window-to-work-in` task 04's own call order (tab-wide, then each pane, on every
// --- resize): a resize changes each pane's size once, never flickering it through its
// --- own ratio share first - proven at the wire, reproducing window.rs's own real
// --- sequence through the real server, not merely asserted from reading its code. ------

#[test]
fn a_resize_in_the_apps_own_order_never_flickers_either_pane_through_its_ratio_size() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let (tab, first) = new_session_with_pane(
        &mut stream,
        &mut connection,
        vec!["sh", "-c", "exec sleep 10000"],
    );
    let second = split_pane(
        &mut stream,
        &mut connection,
        &first,
        vec!["sh", "-c", "exec sleep 10000"],
    );

    // Attach-time baseline, in the app's own order: tab-wide, then each pane - establishes
    // both panes' own declarations before the resize this test is actually about, so the
    // attach-only ratio-sized instant task 04's own document names is already behind both
    // of them by the time the resize below happens.
    declare_tab_size(&mut stream, &mut connection, &tab, 100, 30);
    declare_pane_size(&mut stream, &mut connection, &first, 40, 10);
    declare_pane_size(&mut stream, &mut connection, &second, 55, 25);

    let (mut first_obs_stream, mut first_obs_connection) = connect_and_handshake(&socket_path);
    let first_attached = attach(&mut first_obs_stream, &mut first_obs_connection, &first);
    let (mut second_obs_stream, mut second_obs_connection) = connect_and_handshake(&socket_path);
    let second_attached = attach(&mut second_obs_stream, &mut second_obs_connection, &second);
    drain_updates_quiet(
        &mut first_obs_stream,
        &mut first_obs_connection,
        first_attached.stream,
        Duration::from_millis(300),
    );
    drain_updates_quiet(
        &mut second_obs_stream,
        &mut second_obs_connection,
        second_attached.stream,
        Duration::from_millis(300),
    );

    // The resize itself, in window.rs's own order: tab-wide first, then each pane.
    declare_tab_size(&mut stream, &mut connection, &tab, 200, 60);

    // The tab-wide call alone changes nothing either pane can observe: both already have
    // their own declarations, which `declared.or(ratio)` keeps over the new ratio share -
    // the real proof, not an assertion against this test's own expectation of what should
    // happen.
    assert_no_update_within(
        &mut first_obs_stream,
        &mut first_obs_connection,
        first_attached.stream,
        Duration::from_millis(400),
    );
    assert_no_update_within(
        &mut second_obs_stream,
        &mut second_obs_connection,
        second_attached.stream,
        Duration::from_millis(400),
    );
    assert_eq!(
        shown_size(&mut stream, &mut connection, &first),
        Some((40, 10)),
        "the tab-wide call alone must not have changed the first pane's own reported size"
    );
    assert_eq!(
        shown_size(&mut stream, &mut connection, &second),
        Some((55, 25)),
        "the tab-wide call alone must not have changed the second pane's own reported size"
    );

    // Now each pane's own call - each changes only that one pane, exactly once.
    declare_pane_size(&mut stream, &mut connection, &first, 80, 20);
    let first_update = next_update(
        &mut first_obs_stream,
        &mut first_obs_connection,
        first_attached.stream,
        Duration::from_secs(10),
    );
    let ScreenUpdate::Full { screen, .. } = first_update else {
        panic!("expected a Full update reflecting the first pane's own new size: {first_update:?}")
    };
    assert_eq!(
        screen.rows.len(),
        20,
        "the first pane's own update reflects its own new row count, not the tab-wide one"
    );
    assert_no_update_within(
        &mut second_obs_stream,
        &mut second_obs_connection,
        second_attached.stream,
        Duration::from_millis(300),
    );

    declare_pane_size(&mut stream, &mut connection, &second, 90, 45);
    let second_update = next_update(
        &mut second_obs_stream,
        &mut second_obs_connection,
        second_attached.stream,
        Duration::from_secs(10),
    );
    let ScreenUpdate::Full { screen, .. } = second_update else {
        panic!(
            "expected a Full update reflecting the second pane's own new size: {second_update:?}"
        )
    };
    assert_eq!(
        screen.rows.len(),
        45,
        "the second pane's own update reflects its own new row count"
    );

    assert_eq!(
        shown_size(&mut stream, &mut connection, &first),
        Some((80, 20))
    );
    assert_eq!(
        shown_size(&mut stream, &mut connection, &second),
        Some((90, 45))
    );

    stop_server(&stop, handle);
}

// --- `a-window-to-work-in` task 04's own call order, reversed by the owner's own
// --- correction (2026-12-22, after this task's own first round): the reviewer found a
// --- one-pane window's program resized twice at every attach under the tab-first order
// --- this file's own control below reproduces - a pane's own call now goes first, the
// --- tab-wide one last, at both attach and resize. --------------------------------------

/// Extracts `(columns, rows)` from a `ScreenUpdate::Full` - every update this file's own
/// tests observe is one (a size change is always a full reflow, never a delta) - panics
/// naming the update otherwise, so a wrongly-shaped update fails loudly rather than being
/// silently skipped.
fn full_update_size(update: &ScreenUpdate) -> (u16, u16) {
    let ScreenUpdate::Full { screen, .. } = update else {
        panic!("expected a Full update, got {update:?}")
    };
    (screen.size.columns(), screen.size.rows())
}

#[test]
fn attach_in_the_new_order_resizes_each_pane_exactly_once_to_its_own_size() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let (tab, first) = new_session_with_pane(
        &mut stream,
        &mut connection,
        vec!["sh", "-c", "exec sleep 10000"],
    );
    let second = split_pane(
        &mut stream,
        &mut connection,
        &first,
        vec!["sh", "-c", "exec sleep 10000"],
    );

    let (mut first_obs_stream, mut first_obs_connection) = connect_and_handshake(&socket_path);
    let first_attached = attach(&mut first_obs_stream, &mut first_obs_connection, &first);
    let (mut second_obs_stream, mut second_obs_connection) = connect_and_handshake(&socket_path);
    let second_attached = attach(&mut second_obs_stream, &mut second_obs_connection, &second);
    drain_updates_quiet(
        &mut first_obs_stream,
        &mut first_obs_connection,
        first_attached.stream,
        Duration::from_millis(300),
    );
    drain_updates_quiet(
        &mut second_obs_stream,
        &mut second_obs_connection,
        second_attached.stream,
        Duration::from_millis(300),
    );

    // window.rs's own new attach order: each pane's own call first, then the tab-wide one.
    declare_pane_size(&mut stream, &mut connection, &first, 40, 10);
    let first_update = next_update(
        &mut first_obs_stream,
        &mut first_obs_connection,
        first_attached.stream,
        Duration::from_secs(10),
    );
    assert_eq!(
        full_update_size(&first_update),
        (40, 10),
        "the first pane's own program must be resized straight to its own size"
    );

    declare_pane_size(&mut stream, &mut connection, &second, 55, 25);
    let second_update = next_update(
        &mut second_obs_stream,
        &mut second_obs_connection,
        second_attached.stream,
        Duration::from_secs(10),
    );
    assert_eq!(
        full_update_size(&second_update),
        (55, 25),
        "the second pane's own program must be resized straight to its own size"
    );

    // The tab-wide call, last - a worked-out ratio share of 100x30 would be (50, 30) for
    // each pane; neither pane may ever see that, because each already has its own
    // declaration by the time this lands.
    declare_tab_size(&mut stream, &mut connection, &tab, 100, 30);
    assert_no_update_within(
        &mut first_obs_stream,
        &mut first_obs_connection,
        first_attached.stream,
        Duration::from_millis(400),
    );
    assert_no_update_within(
        &mut second_obs_stream,
        &mut second_obs_connection,
        second_attached.stream,
        Duration::from_millis(400),
    );

    stop_server(&stop, handle);
}

#[test]
fn attach_in_the_new_order_resizes_a_lone_pane_exactly_once_to_its_own_size() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let (tab, first) = new_session_with_pane(
        &mut stream,
        &mut connection,
        vec!["sh", "-c", "exec sleep 10000"],
    );

    let (mut obs_stream, mut obs_connection) = connect_and_handshake(&socket_path);
    let attached = attach(&mut obs_stream, &mut obs_connection, &first);
    drain_updates_quiet(
        &mut obs_stream,
        &mut obs_connection,
        attached.stream,
        Duration::from_millis(300),
    );

    // The one-pane scenario's own wire shape: its own call first.
    declare_pane_size(&mut stream, &mut connection, &first, 110, 28);
    let update = next_update(
        &mut obs_stream,
        &mut obs_connection,
        attached.stream,
        Duration::from_secs(10),
    );
    assert_eq!(full_update_size(&update), (110, 28));

    // The tab-wide call, sent last, would (before this correction) have been the window's
    // whole content area - larger than the one pane's own rectangle by the gap - but it
    // changes nothing observable now: this one pane already has its own declaration.
    declare_tab_size(&mut stream, &mut connection, &tab, 111, 29);
    assert_no_update_within(
        &mut obs_stream,
        &mut obs_connection,
        attached.stream,
        Duration::from_millis(400),
    );

    stop_server(&stop, handle);
}

#[test]
fn resize_in_the_new_order_resizes_each_pane_exactly_once_to_its_own_new_size() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let (tab, first) = new_session_with_pane(
        &mut stream,
        &mut connection,
        vec!["sh", "-c", "exec sleep 10000"],
    );
    let second = split_pane(
        &mut stream,
        &mut connection,
        &first,
        vec!["sh", "-c", "exec sleep 10000"],
    );

    // Attach-time baseline, in the app's own new order: each pane's own call first, then
    // the tab-wide one - establishes both panes' own declarations before the resize this
    // test is actually about.
    declare_pane_size(&mut stream, &mut connection, &first, 40, 10);
    declare_pane_size(&mut stream, &mut connection, &second, 55, 25);
    declare_tab_size(&mut stream, &mut connection, &tab, 100, 30);

    let (mut first_obs_stream, mut first_obs_connection) = connect_and_handshake(&socket_path);
    let first_attached = attach(&mut first_obs_stream, &mut first_obs_connection, &first);
    let (mut second_obs_stream, mut second_obs_connection) = connect_and_handshake(&socket_path);
    let second_attached = attach(&mut second_obs_stream, &mut second_obs_connection, &second);
    drain_updates_quiet(
        &mut first_obs_stream,
        &mut first_obs_connection,
        first_attached.stream,
        Duration::from_millis(300),
    );
    drain_updates_quiet(
        &mut second_obs_stream,
        &mut second_obs_connection,
        second_attached.stream,
        Duration::from_millis(300),
    );

    // The resize itself, in the app's own new order: each pane's own call first.
    declare_pane_size(&mut stream, &mut connection, &first, 80, 20);
    let first_update = next_update(
        &mut first_obs_stream,
        &mut first_obs_connection,
        first_attached.stream,
        Duration::from_secs(10),
    );
    assert_eq!(full_update_size(&first_update), (80, 20));
    assert_no_update_within(
        &mut second_obs_stream,
        &mut second_obs_connection,
        second_attached.stream,
        Duration::from_millis(300),
    );

    declare_pane_size(&mut stream, &mut connection, &second, 90, 45);
    let second_update = next_update(
        &mut second_obs_stream,
        &mut second_obs_connection,
        second_attached.stream,
        Duration::from_secs(10),
    );
    assert_eq!(full_update_size(&second_update), (90, 45));

    // The tab-wide call, last - changes nothing observable for either pane.
    declare_tab_size(&mut stream, &mut connection, &tab, 200, 60);
    assert_no_update_within(
        &mut first_obs_stream,
        &mut first_obs_connection,
        first_attached.stream,
        Duration::from_millis(400),
    );
    assert_no_update_within(
        &mut second_obs_stream,
        &mut second_obs_connection,
        second_attached.stream,
        Duration::from_millis(400),
    );

    stop_server(&stop, handle);
}

/// The negative control the owner's own message names explicitly: "the old order (tab
/// first): the test must fail with two resizes." Not a source edit - the call order
/// itself is the thing under test, so this scripts the *old* order by hand, on a fresh
/// pane with no prior declaration (the attach case, where the difference actually
/// showed): the tab-wide call first, then the pane's own. Proves directly that the old
/// order really did send each pane's own program through the ratio size first - the
/// `assert_eq!` in `attach_in_the_new_order_resizes_a_lone_pane_exactly_once_to_its_own_
/// size` above (one update, straight to 110x28) would have failed against this sequence:
/// here, the *first* update is the ratio size (111x29, the tab-wide call's own, since no
/// pane has declared yet), and only the *second* is the pane's own correct one - two
/// resizes, not one, exactly what the owner's own review found.
#[test]
fn the_old_tab_first_order_resizes_a_lone_pane_twice_control() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let (tab, first) = new_session_with_pane(
        &mut stream,
        &mut connection,
        vec!["sh", "-c", "exec sleep 10000"],
    );

    let (mut obs_stream, mut obs_connection) = connect_and_handshake(&socket_path);
    let attached = attach(&mut obs_stream, &mut obs_connection, &first);
    drain_updates_quiet(
        &mut obs_stream,
        &mut obs_connection,
        attached.stream,
        Duration::from_millis(300),
    );

    // The old order: tab-wide first.
    declare_tab_size(&mut stream, &mut connection, &tab, 111, 29);
    let first_update = next_update(
        &mut obs_stream,
        &mut obs_connection,
        attached.stream,
        Duration::from_secs(10),
    );
    assert_eq!(
        full_update_size(&first_update),
        (111, 29),
        "the old order's own first resize: the ratio share of the tab-wide call, since \
         this pane has not declared its own size yet"
    );

    // Then the pane's own call - a second, different resize, immediately after.
    declare_pane_size(&mut stream, &mut connection, &first, 110, 28);
    let second_update = next_update(
        &mut obs_stream,
        &mut obs_connection,
        attached.stream,
        Duration::from_secs(10),
    );
    assert_eq!(
        full_update_size(&second_update),
        (110, 28),
        "the old order's own second resize: the pane's own, correct size, a moment later"
    );
    assert_ne!(
        full_update_size(&first_update),
        full_update_size(&second_update),
        "two different sizes, not one - the flicker the owner's own review found"
    );

    stop_server(&stop, handle);
}

// --- pane.resize (a-window-to-work-in task 37) -----------------------------

/// Each call moves the border the way it names, or the other way by a negative number, and
/// stops at the smallest pane. Another client hears of each move once, with the layout whole,
/// and of a call that moves nothing not at all: the one event read last is from after it.
#[test]
fn a_resize_moves_the_border_and_every_subscriber_hears_the_new_layout() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let (tab, left) = new_session_with_pane(&mut stream, &mut connection, vec!["cat"]);
    let right = split_pane(&mut stream, &mut connection, &left, vec!["cat"]);
    let below = {
        let params = json!({"target": right, "direction": "down", "program": ["cat"]});
        let made = call_and_read_reply(
            &mut stream,
            &mut connection,
            "pane.split",
            params.as_object().unwrap().clone(),
        );
        let Response::Ok(made) = made else {
            panic!("pane.split failed: {made:?}")
        };
        format!("{tab}.{}", made["id"].as_str().unwrap())
    };
    let mut resize = |pane: &str, direction: &str, by: i64| {
        let params = json!({"target": pane, "direction": direction, "by": by});
        let params = params.as_object().unwrap().clone();
        call_and_read_reply(&mut stream, &mut connection, "pane.resize", params)
    };

    let refused = resize(&left, "right", 10);
    let Response::Error(error) = refused else {
        panic!("a tab with no size has no cells to count: {refused:?}")
    };
    assert_eq!(error.code, steg_sdk::ErrorCode::TabHasNoSize);

    let sized = declare_tab_size(&mut stream, &mut connection, &tab, 100, 40);
    assert!(matches!(sized, Response::Ok(_)), "{sized:?}");
    let mut watcher = connect_and_handshake(&socket_path);
    let watching = call_and_read_reply(
        &mut watcher.0,
        &mut watcher.1,
        "event.watch",
        Map::from_iter([("all".to_owned(), json!(true))]),
    );
    assert!(matches!(watching, Response::Ok(_)), "{watching:?}");

    // The columns of the left pane and the rows of the one at the top right.
    let mut after = |pane: &str, direction: &str, by: i64| {
        let mut params = json!({"target": pane, "direction": direction, "by": by});
        let params = std::mem::take(params.as_object_mut().unwrap());
        let moved = call_and_read_reply(&mut stream, &mut connection, "pane.resize", params);
        assert!(matches!(moved, Response::Ok(_)), "{moved:?}");
        let layout = next_layout(&mut watcher.0, &mut watcher.1);
        let sizes = layout.leaf_sizes(steg_sdk::Size::new(100, 40));
        (sizes[0].1.columns(), sizes[1].1.rows())
    };
    assert_eq!(after(&left, "right", 10), (60, 20));
    assert_eq!(after(&right, "left", 25), (35, 20));
    assert_eq!(after(&left, "right", -5), (30, 20));
    assert_eq!(after(&right, "down", 4), (30, 24));
    assert_eq!(after(&below, "up", 6), (30, 18));
    assert_eq!(after(&below, "up", 1000), (30, 4));
    assert_eq!(after(&left, "right", 1000), (80, 4));
    let (still, params) = (
        shown_size(&mut stream, &mut connection, &left),
        json!({"target": left, "direction": "right", "by": 1}),
    );
    assert_eq!(still, Some((80, 40)));
    for _ in 0..2 {
        let params = params.as_object().unwrap().clone();
        let stopped = call_and_read_reply(&mut stream, &mut connection, "pane.resize", params);
        assert!(matches!(stopped, Response::Ok(_)), "{stopped:?}");
    }
    let back = json!({"target": left, "direction": "right", "by": -30});
    let back = back.as_object().unwrap().clone();
    call_and_read_reply(&mut stream, &mut connection, "pane.resize", back);
    let sizes =
        next_layout(&mut watcher.0, &mut watcher.1).leaf_sizes(steg_sdk::Size::new(100, 40));
    assert_eq!(
        sizes[0].1.columns(),
        50,
        "no event for the two that moved nothing"
    );

    let edge = json!({"target": left, "direction": "left", "by": 1});
    let edge = edge.as_object().unwrap().clone();
    let edge = call_and_read_reply(&mut stream, &mut connection, "pane.resize", edge);
    let Response::Error(error) = edge else {
        panic!("there is no border on the tab's own edge: {edge:?}")
    };
    assert_eq!(error.code, steg_sdk::ErrorCode::NoSplitInDirection);

    stop_server(&stop, handle);
}

/// The next `tab.layout_changed`; any other event is a failure.
fn next_layout(stream: &mut UnixStream, connection: &mut Connection) -> steg_sdk::Layout {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match connection.poll() {
            Some(Incoming::Event { name, body }) => {
                let event = steg_sdk::TreeEvent::parse(&name, body).expect("a described event");
                let steg_sdk::TreeEvent::TabLayoutChanged { layout, .. } = event else {
                    panic!("expected tab.layout_changed, got {event:?}")
                };
                return layout;
            }
            Some(other) => panic!("expected an event, got {other:?}"),
            None => {}
        }
        assert!(Instant::now() < deadline, "no tab.layout_changed arrived");
        let mut buf = [0_u8; 65536];
        match stream.read(&mut buf) {
            Ok(n) => connection.receive(&buf[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(e) => panic!("read failed: {e}"),
        }
    }
}
