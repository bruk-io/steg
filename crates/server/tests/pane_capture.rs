//! `pane.capture` over a real socket (TASK-1.139): prints a pane's screen,
//! and its scrollback when asked, from the server's own terminal with no
//! window open - proven the same way `attach.rs`/`pane_send.rs` already
//! prove the rest of the API, with real pty programs. The worker-thread
//! mechanism itself (`PaneCommand::Capture`, `render_capture`/
//! `render_rows`) and the hand-off's own lock-release proof are both
//! proven directly, without a socket, in `crates/server/src/pane.rs`'s
//! own `capture_tests` module and `crates/server/src/runtime/input.rs`'s
//! own test module; this file proves the dispatch/`Runtime` wiring on top
//! of them, through a real socket, the same split `attach.rs`'s own
//! module doc describes.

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
    ClientKind, Connection, EndReason, ErrorCode, Incoming, PaneAttached, Response, ScreenUpdate,
    WireRole as Role, description, parse_server_hello,
};
use steg_server::{LoginShell, ServerConfig, Stopper, serve};

#[path = "support/mod.rs"]
mod support;
use support::{ScopedTempDir, run_bounded, scoped_socket_path};

#[path = "support/resize.rs"]
mod resize;
use resize::declare_and_see_size;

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

fn wait_for_marker(
    stream: &mut UnixStream,
    connection: &mut Connection,
    held: &mut steg_sdk::Screen,
    attachment_stream: u32,
    marker: &str,
    timeout: Duration,
) {
    let deadline = Instant::now() + timeout;
    while !screen_text(held).contains(marker) {
        assert!(
            Instant::now() < deadline,
            "never saw {marker:?}; last screen was: {:?}",
            screen_text(held)
        );
        let remaining = deadline.saturating_duration_since(Instant::now());
        let update = next_update(stream, connection, attachment_stream, remaining);
        apply_update(held, update);
    }
}

fn next_ended(
    stream: &mut UnixStream,
    connection: &mut Connection,
    wanted_stream: u32,
    timeout: Duration,
) -> EndReason {
    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(
            !remaining.is_zero(),
            "Ended never arrived on stream {wanted_stream}"
        );
        if let ScreenUpdate::Ended { reason } =
            next_update(stream, connection, wanted_stream, remaining)
        {
            return reason;
        }
    }
}

fn capture(
    stream: &mut UnixStream,
    connection: &mut Connection,
    pane: &str,
    scrollback: bool,
) -> Response {
    capture_as(stream, connection, pane, scrollback, false)
}

fn capture_as(
    stream: &mut UnixStream,
    connection: &mut Connection,
    pane: &str,
    scrollback: bool,
    unwrap: bool,
) -> Response {
    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    if scrollback {
        params.insert("scrollback".to_string(), json!(true));
    }
    if unwrap {
        params.insert("unwrap".to_string(), json!(true));
    }
    call_and_read_reply(stream, connection, "pane.capture", params)
}

fn close_pane_forced(stream: &mut UnixStream, connection: &mut Connection, pane: &str) {
    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    params.insert("force".to_string(), json!(true));
    let response = call_and_read_reply(stream, connection, "pane.close", params);
    assert!(matches!(response, Response::Ok(_)), "{response:?}");
}

/// AC #1: `pane.capture` returns the pane's screen as text, matching
/// exactly what a real program echoed, including trimming real,
/// explicitly written trailing spaces - the text sent has three of them
/// before its own newline, which `cat` echoes back verbatim, so this row
/// really is padded, not merely short with nothing after it (review
/// finding 1: an *unwritten* cell past a row's own content renders as an
/// empty run on this engine, never a padded one, so a row with nothing
/// explicitly written after it cannot tell `render_rows`'s own
/// `trim_end` (`crates/server/src/pane.rs`) apart from its absence at
/// all).
#[test]
fn pane_capture_returns_the_screen_a_real_program_wrote() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);
    let (mut observer_stream, mut observer_connection) = connect_and_handshake(&socket_path);

    let pane = new_pane_running(&mut sender_stream, &mut sender_connection, vec!["cat"]);

    let attached = attach(&mut observer_stream, &mut observer_connection, &pane);
    let mut held = attached.snapshot.clone();

    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    params.insert("text".to_string(), json!("hello capture   \n"));
    let response = call_and_read_reply(
        &mut sender_stream,
        &mut sender_connection,
        "pane.send",
        params,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    wait_for_marker(
        &mut observer_stream,
        &mut observer_connection,
        &mut held,
        attached.stream,
        "hello capture",
        Duration::from_secs(15),
    );

    let response = capture(&mut sender_stream, &mut sender_connection, &pane, false);
    let Response::Ok(value) = response else {
        panic!("pane.capture failed: {response:?}")
    };
    let text = value.as_str().expect("pane.capture returns a plain string");
    assert!(
        text.lines().any(|line| line == "hello capture"),
        "expected a line reading exactly \"hello capture\" (the real, written \
         trailing spaces trimmed), got: {text:?}"
    );

    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}

/// AC #1/#3: `--scrollback` includes earlier lines ahead of the screen,
/// oldest first; without it, those same earlier lines are absent.
/// Negative control, run by hand against this exact test (not committed
/// as a toggle): with `render_capture`'s own `scrollback` branch
/// short-circuited to the plain `screen()` path regardless of the flag,
/// the "`--scrollback` must contain the earliest line" assertion below
/// failed - recorded on the task; reverted before this test was
/// committed.
#[test]
fn pane_capture_scrollback_includes_earlier_lines_only_when_asked() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);
    let (mut observer_stream, mut observer_connection) = connect_and_handshake(&socket_path);

    // An explicit program, never $SHELL: prints 40 numbered lines (well
    // past the pane's own default 24-row screen, TASK-1.76 AC #3 -
    // enough on its own to push the earliest lines into scrollback, no
    // declared size needed) then sits idle reading nothing more.
    let pane = new_pane_running(
        &mut sender_stream,
        &mut sender_connection,
        vec![
            "sh",
            "-c",
            "i=0; while [ $i -lt 40 ]; do echo \"line $i\"; i=$((i+1)); done; cat",
        ],
    );

    let attached = attach(&mut observer_stream, &mut observer_connection, &pane);
    let mut held = attached.snapshot.clone();
    wait_for_marker(
        &mut observer_stream,
        &mut observer_connection,
        &mut held,
        attached.stream,
        "line 39",
        Duration::from_secs(15),
    );

    let without = capture(&mut sender_stream, &mut sender_connection, &pane, false);
    let Response::Ok(without) = without else {
        panic!("pane.capture (no scrollback) failed: {without:?}")
    };
    let without_text = without.as_str().unwrap();
    assert!(
        !without_text.contains("line 0\n") && !without_text.lines().any(|l| l == "line 0"),
        "without --scrollback, the earliest printed line must not be present: {without_text:?}"
    );

    let with = capture(&mut sender_stream, &mut sender_connection, &pane, true);
    let Response::Ok(with) = with else {
        panic!("pane.capture (scrollback) failed: {with:?}")
    };
    let with_text = with.as_str().unwrap();
    let lines: Vec<&str> = with_text.lines().collect();
    let first_index = lines
        .iter()
        .position(|&l| l == "line 0")
        .expect("with --scrollback, the earliest printed line must be present");
    let last_index = lines
        .iter()
        .position(|&l| l == "line 39")
        .expect("with --scrollback, a later line must also be present");
    assert!(
        first_index < last_index,
        "scrollback must come oldest-first, ahead of the screen: {lines:?}"
    );

    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}

/// AC #3; doc-2 section 6: "A pane started with a program stays when the
/// program ends: its screen can still be captured." Negative control, run
/// by hand against this exact test (not committed as a toggle): adding a
/// mistaken `any_pane_running` refusal to `dispatch::pane::capture` made
/// this test fail (wrongly refused) - recorded on the task; reverted
/// before this test was committed.
#[test]
fn pane_capture_still_answers_after_the_program_has_exited() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);
    let (mut observer_stream, mut observer_connection) = connect_and_handshake(&socket_path);

    let pane = new_pane_running(
        &mut sender_stream,
        &mut sender_connection,
        vec!["sh", "-c", "printf 'before exit'; exit 0"],
    );

    let attached = attach(&mut observer_stream, &mut observer_connection, &pane);
    next_ended(
        &mut observer_stream,
        &mut observer_connection,
        attached.stream,
        Duration::from_secs(15),
    );

    let response = capture(&mut sender_stream, &mut sender_connection, &pane, false);
    let Response::Ok(value) = response else {
        panic!(
            "pane.capture must still answer once the program has ended (doc-2 section 6), got: {response:?}"
        )
    };
    let text = value.as_str().unwrap();
    assert!(
        text.contains("before exit"),
        "expected the last screen's real content, got: {text:?}"
    );

    stop_server(&stop, handle);
}

/// Waits until an update on `attachment_stream` reports `alternate_screen` as
/// `want`, whichever variant (`Full`/`Delta`) carries it.
fn wait_for_alternate_screen(
    stream: &mut UnixStream,
    connection: &mut Connection,
    attachment_stream: u32,
    want: bool,
    timeout: Duration,
) {
    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(
            !remaining.is_zero(),
            "alternate_screen was never reported as {want}"
        );
        match next_update(stream, connection, attachment_stream, remaining) {
            ScreenUpdate::Full { screen, .. } if screen.alternate_screen == want => return,
            ScreenUpdate::Delta {
                alternate_screen, ..
            } if alternate_screen == want => return,
            ScreenUpdate::Unchanged
            | ScreenUpdate::Full { .. }
            | ScreenUpdate::Delta { .. }
            | ScreenUpdate::Ended { .. } => {}
        }
    }
}

/// Behaviour change from `main`, found by the review on pull request 133's second
/// round: `pane.capture --scrollback` now returns nothing while a full-screen
/// program has the alternate screen active - `render_capture`'s own `scrollback`
/// branch (`crates/server/src/pane.rs`) calls `Terminal::page`, which refuses every
/// request while the alternate screen is active (the kernel fix this pull request
/// posts). On `main`, the same call silently returned the alternate screen's own
/// content instead, mislabelled as the primary screen's scrollback - the same root
/// confusion the kernel fix is about, reached from this call site too. Plain
/// `pane.capture` (no flag) is unaffected: it still returns the current screen.
#[test]
fn pane_capture_scrollback_returns_nothing_while_the_alternate_screen_is_active() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);
    let (mut observer_stream, mut observer_connection) = connect_and_handshake(&socket_path);

    // Push real scrollback behind the live screen first (the same shape
    // `pane_capture_scrollback_includes_earlier_lines_only_when_asked` uses), then
    // wait on a line of input before entering the alternate screen (mode 1049) and
    // sitting there - a real pre-excursion floor exists to be mislabelled were the old
    // behaviour still in force. The `read -r` barrier (task 17) is what makes this
    // deterministic: nothing about when `attach` happens can let the shell reach the
    // alternate screen ahead of this test's own primary-screen assertions below, since
    // the shell cannot pass `read` until this test explicitly says to (TASK-1.114's
    // `send_input`/`pane.send` idiom, `pane_send.rs`'s `echo_lines_program`).
    let pane = new_pane_running(
        &mut sender_stream,
        &mut sender_connection,
        vec![
            "sh",
            "-c",
            "i=0; while [ $i -lt 40 ]; do echo \"line $i\"; i=$((i+1)); done; \
             read -r _; printf '\\033[?1049h'; cat",
        ],
    );

    let attached = attach(&mut observer_stream, &mut observer_connection, &pane);
    assert!(
        !attached.snapshot.alternate_screen,
        "the pane must start on the primary screen"
    );

    // Only now may the pane's own `read` unblock and the alternate screen begin -
    // ordered on this signal, never on how long `attach` or anything above it took.
    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    params.insert("text".to_string(), json!("go\n"));
    let response = call_and_read_reply(
        &mut sender_stream,
        &mut sender_connection,
        "pane.send",
        params,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    wait_for_alternate_screen(
        &mut observer_stream,
        &mut observer_connection,
        attached.stream,
        true,
        Duration::from_secs(15),
    );

    let with_scrollback = capture(&mut sender_stream, &mut sender_connection, &pane, true);
    let Response::Ok(with_scrollback) = with_scrollback else {
        panic!("pane.capture (scrollback) failed: {with_scrollback:?}")
    };
    assert_eq!(
        with_scrollback.as_str().unwrap(),
        "",
        "pane.capture --scrollback must return nothing while the alternate screen is \
         active, never the alternate screen's own content mislabelled as the primary \
         screen's scrollback"
    );

    let without_scrollback = capture(&mut sender_stream, &mut sender_connection, &pane, false);
    assert!(
        matches!(without_scrollback, Response::Ok(_)),
        "plain pane.capture (no flag) must still answer normally while the alternate \
         screen is active: {without_scrollback:?}"
    );

    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}

/// A pane that is fully closed (not merely ended) answers `NoSuchTarget` -
/// the ordinary `target_pane` refusal, no mechanism of this task's own.
#[test]
fn pane_capture_of_a_closed_pane_is_no_such_target() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);

    let pane = new_pane_running(&mut sender_stream, &mut sender_connection, vec!["cat"]);
    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);

    let response = capture(&mut sender_stream, &mut sender_connection, &pane, false);
    let Response::Error(error) = response else {
        panic!("expected NoSuchTarget for a closed pane, got: {response:?}")
    };
    assert_eq!(error.code, ErrorCode::NoSuchTarget, "{error:?}");

    stop_server(&stop, handle);
}

/// A line of 200 characters: three rows of the pane's 80 columns, the last of them short.
fn long_line() -> String {
    ('a'..='z').cycle().take(200).collect()
}

/// The text of a capture that answered.
fn captured(
    stream: &mut UnixStream,
    connection: &mut Connection,
    pane: &str,
    scrollback: bool,
    unwrap: bool,
) -> String {
    let response = capture_as(stream, connection, pane, scrollback, unwrap);
    let Response::Ok(value) = response else {
        panic!("pane.capture failed: {response:?}")
    };
    value
        .as_str()
        .expect("pane.capture returns a plain string")
        .to_string()
}

/// Runs `script` with `sh` in a new pane, waits for `marker` on its screen, then hands the
/// pane to `check` along with a connection to ask through.
fn after_running(
    script: &str,
    marker: &str,
    check: impl FnOnce(&mut UnixStream, &mut Connection, &str),
) {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);
    let (mut observer_stream, mut observer_connection) = connect_and_handshake(&socket_path);
    let pane = new_pane_running(
        &mut sender_stream,
        &mut sender_connection,
        vec!["sh", "-c", script],
    );
    let attached = attach(&mut observer_stream, &mut observer_connection, &pane);
    let mut held = attached.snapshot.clone();
    wait_for_marker(
        &mut observer_stream,
        &mut observer_connection,
        &mut held,
        attached.stream,
        marker,
        Duration::from_secs(15),
    );
    check(&mut sender_stream, &mut sender_connection, &pane);
    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}

/// `copy-a-wrapped-line-as-one-line` R2, R7 and R8.
#[test]
fn a_wrapped_line_is_one_line_only_when_unwrap_is_asked_for() {
    let long = long_line();
    let script = format!("printf '%s\\nEND' {long}; cat");
    after_running(&script, "END", |stream, connection, pane| {
        let rows = format!("{}\n{}\n{}\nEND", &long[..80], &long[80..160], &long[160..]);
        for scrollback in [false, true] {
            let plain = captured(stream, connection, pane, scrollback, false);
            assert_eq!(plain.trim_end(), rows, "scrollback {scrollback}");
            let joined = captured(stream, connection, pane, scrollback, true);
            assert_eq!(
                joined.trim_end(),
                format!("{long}\nEND"),
                "scrollback {scrollback}"
            );
        }
    });
}

/// R7: a wrapped line that has left the screen.
#[test]
fn a_wrapped_line_in_scrollback_is_one_line() {
    let long = long_line();
    let script = format!(
        "printf '%s\\n' {long}; i=0; while [ $i -lt 40 ]; do echo \"row $i\"; i=$((i+1)); \
         done; printf END; cat"
    );
    after_running(&script, "END", |stream, connection, pane| {
        let joined = captured(stream, connection, pane, true, true);
        assert_eq!(joined.lines().next(), Some(long.as_str()), "{joined:?}");
        let screen = captured(stream, connection, pane, false, true);
        assert!(!screen.contains(&long[..80]), "{screen:?}");
    });
}

/// R7: without `--scrollback`, a line that began above the screen starts at its first row.
#[test]
fn a_line_that_began_above_the_screen_starts_at_its_first_row() {
    let long = long_line();
    // Three rows of the line and 22 more, on a screen of 24.
    let script = format!(
        "printf '%s\\n' {long}; i=0; while [ $i -lt 21 ]; do echo \"row $i\"; i=$((i+1)); \
         done; printf END; cat"
    );
    after_running(&script, "END", |stream, connection, pane| {
        let screen = captured(stream, connection, pane, false, true);
        assert_eq!(screen.lines().next(), Some(&long[80..]), "{screen:?}");
        let kept = captured(stream, connection, pane, true, true);
        assert_eq!(kept.lines().next(), Some(long.as_str()), "{kept:?}");
    });
}

/// R7: the alternate screen has no scrollback, and its own screen is joined.
#[test]
fn a_wrapped_line_on_the_alternate_screen_is_one_line() {
    let long = long_line();
    let script = format!("printf '\\033[?1049h%s\\nEND' {long}; cat");
    after_running(&script, "END", |stream, connection, pane| {
        let screen = captured(stream, connection, pane, false, true);
        assert_eq!(screen.trim_end(), format!("{long}\nEND"));
        assert_eq!(captured(stream, connection, pane, true, true), "");
    });
}

/// R7: a pane whose program has ended.
#[test]
fn an_ended_pane_captures_a_wrapped_line_as_one_line() {
    let long = long_line();
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);
    let (mut observer_stream, mut observer_connection) = connect_and_handshake(&socket_path);
    let script = format!("printf '%s' {long}");
    let pane = new_pane_running(
        &mut sender_stream,
        &mut sender_connection,
        vec!["sh", "-c", &script],
    );
    let attached = attach(&mut observer_stream, &mut observer_connection, &pane);
    next_ended(
        &mut observer_stream,
        &mut observer_connection,
        attached.stream,
        Duration::from_secs(15),
    );
    for scrollback in [false, true] {
        let joined = captured(
            &mut sender_stream,
            &mut sender_connection,
            &pane,
            scrollback,
            true,
        );
        assert_eq!(joined.trim_end(), long, "scrollback {scrollback}");
    }
    stop_server(&stop, handle);
}

// --- Fifty thousand lines (`keep-more-scrollback` R12) ------------------------------------------

/// Sets `scrollback-lines` to 50,000, then starts a pane that waits for a line and prints 50,000
/// numbered lines, each `columns` wide. Answers once the last of them is on the screen.
fn fifty_thousand_lines(
    stream: &mut UnixStream,
    connection: &mut Connection,
    socket_path: &std::path::Path,
    columns: u16,
) -> String {
    let mut params = Map::new();
    params.insert("target".to_string(), json!("scrollback-lines"));
    params.insert("value".to_string(), json!("50000"));
    let response = call_and_read_reply(stream, connection, "setting.set", params);
    assert!(matches!(response, Response::Ok(_)), "{response:?}");

    let fill = columns - 6;
    let script = format!(
        "read gate; awk 'BEGIN {{ x = sprintf(\"%{fill}s\", \"\"); gsub(/ /, \"x\", x); \
         for (i = 0; i < 50000; i++) printf \"%06d%s\\n\", i, x }}'; exec cat"
    );
    let pane = new_pane_running(stream, connection, vec!["sh", "-c", &script]);

    let (mut watching, mut watcher) = connect_and_handshake(socket_path);
    let attached = attach(&mut watching, &mut watcher, &pane);
    let mut held = attached.snapshot.clone();
    if columns != held.size.columns() {
        let (tab, _) = pane.rsplit_once('.').unwrap();
        declare_and_see_size(
            &mut watching,
            &mut watcher,
            tab,
            attached.stream,
            &mut held,
            (columns, 24),
        );
    }

    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    params.insert("text".to_string(), json!("go\n"));
    let response = call_and_read_reply(stream, connection, "pane.send", params);
    assert!(matches!(response, Response::Ok(_)), "{response:?}");
    wait_for_marker(
        &mut watching,
        &mut watcher,
        &mut held,
        attached.stream,
        "049999x",
        Duration::from_secs(60),
    );
    pane
}

#[test]
fn fifty_thousand_lines_of_eighty_columns_are_captured_whole() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let pane = fifty_thousand_lines(&mut stream, &mut connection, &socket_path, 80);

    let response = capture(&mut stream, &mut connection, &pane, true);
    let Response::Ok(value) = response else {
        panic!("pane.capture failed: {response:?}")
    };
    let text = value.as_str().expect("pane.capture returns a plain string");
    // The line typed to start it is above the first of them.
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.is_empty() && *line != "go")
        .collect();
    assert_eq!(lines.len(), 50_000);
    assert_eq!(lines[0], format!("000000{}", "x".repeat(74)));
    assert_eq!(lines[49_999], format!("049999{}", "x".repeat(74)));

    close_pane_forced(&mut stream, &mut connection, &pane);
    stop_server(&stop, handle);
}

#[test]
fn a_history_too_large_for_one_reply_is_an_error_and_no_text() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    // 50,000 lines of 200 columns are about 10 MB, and one reply holds 8 MiB.
    let pane = fifty_thousand_lines(&mut stream, &mut connection, &socket_path, 200);

    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    params.insert("scrollback".to_string(), json!(true));
    let response = call_and_read_reply(&mut stream, &mut connection, "pane.capture", params);
    let Response::Error(error) = response else {
        panic!("a text over the limit must be refused, not cut short")
    };
    assert!(
        error.message.contains("too large to send in one reply"),
        "{error:?}"
    );

    close_pane_forced(&mut stream, &mut connection, &pane);
    stop_server(&stop, handle);
}
