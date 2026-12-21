//! `pane.page` over a real socket (this intent's own task 04): a page of
//! scrollback rows, by absolute row identity, from the server's own
//! terminal with no window open - proven the same way `pane_capture.rs`
//! already proves `pane.capture`, with real pty programs. The worker-thread
//! mechanism itself (`PaneCommand::Page`, `Terminal::page`/`oldest_row`) is
//! already proven directly, without a socket, by the kernel's own tests
//! (TASK-1.115); this file proves the dispatch/`Runtime` wiring on top of
//! it, through a real socket, the same split `pane_capture.rs`'s own module
//! doc describes.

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
    ClientKind, Connection, ErrorCode, Incoming, MAX_PAGE_ROWS, Page, PaneAttached, Response,
    RowId, ScreenUpdate, WireRole as Role, description, parse_server_hello,
};
use steg_server::{LoginShell, ServerConfig, Stopper, serve};

#[path = "support/mod.rs"]
mod support;
use support::{ScopedTempDir, run_bounded, scoped_socket_path};

/// This file's own connections' default read timeout - the same bound
/// `pane_capture.rs` already settled on (TASK-1.123).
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
    let hello_bytes = Connection::send_hello("page-test-client", ClientKind::Cli, None);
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
/// same helper `pane_capture.rs` already has its own copy of.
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

/// Each row's runs concatenated and trailing whitespace trimmed - the same
/// rendering `render_rows` (`crates/server/src/pane.rs`) gives `pane.
/// capture`'s own text, read here from a decoded [`Page`] instead.
fn page_lines(page: &Page) -> Vec<String> {
    page.rows
        .iter()
        .map(|(_, row)| {
            let line: String = row.iter().map(|run| run.text.as_str()).collect();
            line.trim_end().to_string()
        })
        .collect()
}

fn page(
    stream: &mut UnixStream,
    connection: &mut Connection,
    pane: &str,
    epoch: u64,
    offset: u64,
    rows: u16,
) -> Response {
    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    params.insert("epoch".to_string(), json!(epoch));
    params.insert("offset".to_string(), json!(offset));
    params.insert("rows".to_string(), json!(rows));
    call_and_read_reply(stream, connection, "pane.page", params)
}

/// `page`'s own params, but each one a raw [`Value`] rather than `u64`/
/// `u16` - the only way this file can put a negative number, or a value
/// `rows`' own `u16` can never hold, on the wire at all. Used only by the
/// refusal tests below: every acceptance test (including the one for an
/// `offset` above `i64::MAX`) fits through `page` itself unchanged, since
/// `offset`/`epoch` are already `u64` there.
fn page_raw(
    stream: &mut UnixStream,
    connection: &mut Connection,
    pane: &str,
    epoch: Value,
    offset: Value,
    rows: Value,
) -> Response {
    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    params.insert("epoch".to_string(), epoch);
    params.insert("offset".to_string(), offset);
    params.insert("rows".to_string(), rows);
    call_and_read_reply(stream, connection, "pane.page", params)
}

fn close_pane_forced(stream: &mut UnixStream, connection: &mut Connection, pane: &str) {
    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    params.insert("force".to_string(), json!(true));
    let response = call_and_read_reply(stream, connection, "pane.close", params);
    assert!(matches!(response, Response::Ok(_)), "{response:?}");
}

/// Sends raw bytes on an attachment's own stream - `attach.rs`'s own
/// `send_input`, duplicated here the same way every other per-file
/// helper in this test suite already is.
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

/// The tab a `new_pane_running`/`attach` pane path names, as its own
/// target string (`session:tab`, the pane's own last segment dropped) -
/// `attach.rs`'s own `tab_path_of`, duplicated here for the same reason
/// as `send_input`, above: `tab.declare-size` names a tab, not a pane.
fn tab_path_of(pane_path: &str) -> String {
    let (tab_path, _pane) = pane_path
        .rsplit_once('.')
        .expect("a pane path is always session:tab.pane");
    tab_path.to_string()
}

/// `tab.declare-size` - the same bounded call-and-read-reply shape
/// every other method in this file uses, `attach.rs`'s own helper of
/// the same name.
fn declare_size(
    stream: &mut UnixStream,
    connection: &mut Connection,
    tab: &str,
    columns: u16,
    rows: u16,
) -> Response {
    let (id, bytes) = connection
        .declare_size(Some(tab), columns, rows)
        .expect("a valid call");
    stream.write_all(&bytes).unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(Incoming::Reply {
            id: reply_id,
            response,
        }) = connection.poll()
        {
            assert_eq!(reply_id, id, "the reply must carry the id this call minted");
            return response;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for tab.declare-size's reply"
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

/// Waits (bounded, on real `Full` updates - never a sleep) until this
/// attachment's stream reports the exact `columns`x`rows` size - proof
/// that a declared resize actually reached this terminal before any
/// test built on it goes on, the same pattern `attach.rs`'s own
/// `drain_until_size` already uses.
fn drain_until_size(
    stream: &mut UnixStream,
    connection: &mut Connection,
    wanted_stream: u32,
    columns: u16,
    rows: u16,
) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        assert!(Instant::now() < deadline, "never saw size {columns}x{rows}");
        let remaining = deadline.saturating_duration_since(Instant::now());
        let update = next_update(stream, connection, wanted_stream, remaining);
        if let ScreenUpdate::Full { screen, .. } = &update
            && screen.size.columns() == columns
            && screen.size.rows() == rows
        {
            return;
        }
    }
}

/// Probes `epoch`'s own oldest row by trying each offset from `0` up to
/// (and including) `probe_limit`, bounded and on real replies (no
/// sleep), stopping at the first one `pane.page` answers with a
/// non-empty page. Exists because this file has no sanctioned,
/// wire-level way to learn a fresh epoch's own starting offset other
/// than this: `Terminal::oldest_row` (the kernel's own bootstrap for
/// exactly this) is not reachable from a client at all, only from
/// inside the kernel's own tests - a gap `RowId`'s own doc names, not
/// one this task closes. A column-changing resize is the only thing in
/// this file that ever starts a fresh epoch, and - because nothing is
/// written to the pane before that resize in this test - the new
/// epoch's own oldest offset is a small, knowable number (the resize's
/// own declared row count, so long as nothing has been written and
/// nothing has wrapped), but this probes for it rather than asserting
/// that reasoning as fact: a wrong guess fails loudly here, at the
/// probe, rather than silently miscounting rows somewhere later.
fn find_oldest_offset(
    stream: &mut UnixStream,
    connection: &mut Connection,
    pane: &str,
    epoch: u64,
    probe_limit: u64,
) -> u64 {
    for candidate in 0..=probe_limit {
        let response = page(stream, connection, pane, epoch, candidate, 1);
        let Response::Ok(value) = response else {
            panic!("probing epoch {epoch} offset {candidate} failed: {response:?}");
        };
        let decoded: Page = serde_json::from_value(value).expect("pane.page's reply is a Page");
        if !decoded.rows.is_empty() {
            return candidate;
        }
    }
    panic!(
        "never found a non-empty row for epoch {epoch} within offset 0..={probe_limit} - either \
         the resize this test relies on never took effect, or its own oldest offset is further \
         out than this probe looked"
    );
}

/// `pane.page` returns rows matching exactly what a real program wrote,
/// fetched from the terminal's own oldest row (epoch `0`, offset `0`: a
/// freshly started pane's scrollback is empty, so this is also its
/// screen's own first row) - the same real-program proof `pane_capture.
/// rs`'s own `pane_capture_returns_the_screen_a_real_program_wrote` gives
/// for `pane.capture`, read back by absolute row identity instead of
/// rendered as one block of text.
#[test]
fn pane_page_returns_rows_a_real_program_wrote() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);
    let (mut observer_stream, mut observer_connection) = connect_and_handshake(&socket_path);

    let pane = new_pane_running(&mut sender_stream, &mut sender_connection, vec!["cat"]);

    let attached = attach(&mut observer_stream, &mut observer_connection, &pane);
    let mut held = attached.snapshot.clone();

    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane));
    params.insert("text".to_string(), json!("hello page   \n"));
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
        "hello page",
        Duration::from_secs(15),
    );

    let response = page(&mut sender_stream, &mut sender_connection, &pane, 0, 0, 100);
    let Response::Ok(value) = response else {
        panic!("pane.page failed: {response:?}")
    };
    let decoded: Page = serde_json::from_value(value).expect("pane.page's reply is a Page");
    let lines = page_lines(&decoded);
    assert!(
        lines.iter().any(|line| line == "hello page"),
        "expected a row reading exactly \"hello page\" (the real, written \
         trailing spaces trimmed), got: {lines:?}"
    );

    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}

/// A page starting at the terminal's own oldest row (`epoch` `0`, `offset`
/// `0`) covers scrollback ahead of the screen, oldest first - the same
/// "earliest line present, in order" proof `pane_capture.rs`'s own
/// `pane_capture_scrollback_includes_earlier_lines_only_when_asked` gives
/// for `pane.capture --scrollback`, over `pane.page`'s own absolute-identity
/// addressing instead.
#[test]
fn pane_page_from_the_oldest_row_covers_scrollback_oldest_first() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);
    let (mut observer_stream, mut observer_connection) = connect_and_handshake(&socket_path);

    // Explicit program, never $SHELL: prints 40 numbered lines (well past
    // the pane's own default 24-row screen, TASK-1.76 AC #3 - enough on
    // its own to push the earliest lines into scrollback) then sits idle.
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

    let response = page(&mut sender_stream, &mut sender_connection, &pane, 0, 0, 100);
    let Response::Ok(value) = response else {
        panic!("pane.page failed: {response:?}")
    };
    let decoded: Page = serde_json::from_value(value).expect("pane.page's reply is a Page");
    let lines = page_lines(&decoded);
    let first_index = lines
        .iter()
        .position(|l| l == "line 0")
        .expect("the oldest row must be present, starting from epoch 0/offset 0");
    let last_index = lines
        .iter()
        .position(|l| l == "line 39")
        .expect("a later line must also be present");
    assert!(
        first_index < last_index,
        "a page from the oldest row must come oldest-first: {lines:?}"
    );

    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}

/// This intent's own task 15 ("a-terminal-to-use-every-day/
/// 15-top-row-identity"): `Screen::top_row`/`Screen::oldest_row`, read from a
/// real `pane.attach` snapshot over the real socket - the same "page
/// immediately before top_row" proof the kernel's own unit test gives
/// (`the_rows_immediately_before_top_row_are_exactly_what_scrolled_off_and_
/// are_contiguous_with_the_live_screen`, `crates/kernel/src/terminal.rs`),
/// here through the real `pane.attach`/`pane.page` dispatch instead of
/// calling the kernel directly. A second, fresh attach reads a `Screen`
/// whose `top_row`/`oldest_row` are both current as of that exact moment -
/// simpler than reconstructing them from a sequence of `Delta`s, which this
/// file's own `apply_update` does not track either field for (it is not
/// this test's own job to prove the delta path; `screen_reports_top_row_and_
/// oldest_row_live_not_a_placeholder` and the mode-fact Delta tests beside
/// it already prove `changes_since` carries both fields, in the kernel's own
/// unit tests).
#[test]
fn pane_page_immediately_before_top_row_is_contiguous_with_the_live_screen() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);
    let (mut observer_stream, mut observer_connection) = connect_and_handshake(&socket_path);

    // 40 numbered lines, well past the pane's own default 24-row screen
    // (the same shape `pane_page_from_the_oldest_row_covers_scrollback_
    // oldest_first`, above, uses) - enough to push real content into
    // scrollback, so `top_row` and `oldest_row` genuinely differ.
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

    // A fresh, second attach gets its own `Screen`, with `top_row`/
    // `oldest_row` read fresh at that exact moment (module doc).
    let (mut observer2_stream, mut observer2_connection) = connect_and_handshake(&socket_path);
    let reattached = attach(&mut observer2_stream, &mut observer2_connection, &pane);
    let screen = reattached.snapshot;

    assert_eq!(
        screen.top_row.epoch, screen.oldest_row.epoch,
        "no resize happened in this test, so both stay in one epoch"
    );
    assert!(
        screen.top_row.offset > screen.oldest_row.offset,
        "40 lines into a 24-row screen must leave real scrollback behind the live screen: \
         top_row {:?}, oldest_row {:?}",
        screen.top_row,
        screen.oldest_row
    );
    let scrolled_off = screen.top_row.offset - screen.oldest_row.offset;
    let scrolled_off_rows =
        u16::try_from(scrolled_off).expect("this test's own fixture is far below u16::MAX");
    assert!(
        scrolled_off_rows <= MAX_PAGE_ROWS,
        "this test's own fixture must stay within one page: {scrolled_off_rows}"
    );

    let response = page(
        &mut sender_stream,
        &mut sender_connection,
        &pane,
        screen.oldest_row.epoch,
        screen.oldest_row.offset,
        scrolled_off_rows,
    );
    let Response::Ok(value) = response else {
        panic!("pane.page failed: {response:?}")
    };
    let before: Page = serde_json::from_value(value).expect("pane.page's reply is a Page");
    assert_eq!(
        before.rows.len(),
        usize::from(scrolled_off_rows),
        "no gap and no repeat: exactly the rows between oldest_row and top_row"
    );

    // Contiguous with the live screen: the row right after the last one
    // `before` returned - i.e. `top_row` itself - is exactly `screen.rows[0]`.
    let response = page(
        &mut sender_stream,
        &mut sender_connection,
        &pane,
        screen.top_row.epoch,
        screen.top_row.offset,
        1,
    );
    let Response::Ok(value) = response else {
        panic!("pane.page failed: {response:?}")
    };
    let at_top: Page = serde_json::from_value(value).expect("pane.page's reply is a Page");
    assert_eq!(
        at_top.rows[0].1, screen.rows[0],
        "top_row must name exactly the live screen's own top row"
    );

    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}

/// doc-9 R15/decision-2 section 3: "asking for rows that are gone answers
/// that they are gone" - never an error. An epoch far ahead of the
/// terminal's own current one (still freshly started, so still at epoch
/// `0`) names rows that do not exist yet in any epoch this terminal has
/// ever held, the same "every row asked for is gone" case `Terminal::
/// page`'s own doc names for a stale epoch - answered with an empty page,
/// not `ApiError`.
#[test]
fn pane_page_of_a_future_epoch_answers_an_empty_page_not_an_error() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);

    let pane = new_pane_running(&mut sender_stream, &mut sender_connection, vec!["cat"]);

    let response = page(&mut sender_stream, &mut sender_connection, &pane, 1, 0, 10);
    let Response::Ok(value) = response else {
        panic!("pane.page must answer Ok with an empty page, not an error: {response:?}")
    };
    let decoded: Page = serde_json::from_value(value).expect("pane.page's reply is a Page");
    assert!(
        decoded.rows.is_empty(),
        "an epoch this terminal has never reached must answer an empty page: {:?}",
        decoded.rows
    );

    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}

/// A pane that is fully closed (not merely ended) answers `NoSuchTarget` -
/// the ordinary `target_pane` refusal, no mechanism of this task's own -
/// the same proof `pane_capture.rs`'s own `pane_capture_of_a_closed_pane_
/// is_no_such_target` gives for `pane.capture`.
#[test]
fn pane_page_of_a_closed_pane_is_no_such_target() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);

    let pane = new_pane_running(&mut sender_stream, &mut sender_connection, vec!["cat"]);
    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);

    let response = page(&mut sender_stream, &mut sender_connection, &pane, 0, 0, 10);
    let Response::Error(error) = response else {
        panic!("expected NoSuchTarget for a closed pane, got: {response:?}")
    };
    assert_eq!(error.code, ErrorCode::NoSuchTarget, "{error:?}");

    stop_server(&stop, handle);
}

// --- Out-of-range `epoch`/`offset`/`rows`: refused, not clamped (this
// task's own review finding) ----------------------------------------
//
// Every test below calls `pane.page` against a pane that is alive and
// resolves cleanly, never a missing or closed one (`pane_page_of_a_
// closed_pane_is_no_such_target`, above, already proves that ordinary
// target refusal) - so a `BadRequest` here can only be this task's own
// range check, never the target resolution these tests are not about.

/// A negative `epoch` is refused, not read as `0` (which would have
/// quietly matched a freshly started pane's own real epoch and answered
/// as if the request had asked for the oldest row on purpose).
#[test]
fn pane_page_rejects_a_negative_epoch_as_bad_request() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);

    let pane = new_pane_running(&mut sender_stream, &mut sender_connection, vec!["cat"]);

    let response = page_raw(
        &mut sender_stream,
        &mut sender_connection,
        &pane,
        json!(-1),
        json!(0),
        json!(10),
    );
    let Response::Error(error) = response else {
        panic!("expected BadRequest for a negative epoch, got: {response:?}")
    };
    assert_eq!(error.code, ErrorCode::BadRequest, "{error:?}");

    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}

/// A negative `offset` is refused, not read as `0` (which would have
/// quietly matched the oldest row still kept, the same silent-success
/// risk `epoch`'s own test above names).
#[test]
fn pane_page_rejects_a_negative_offset_as_bad_request() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);

    let pane = new_pane_running(&mut sender_stream, &mut sender_connection, vec!["cat"]);

    let response = page_raw(
        &mut sender_stream,
        &mut sender_connection,
        &pane,
        json!(0),
        json!(-1),
        json!(10),
    );
    let Response::Error(error) = response else {
        panic!("expected BadRequest for a negative offset, got: {response:?}")
    };
    assert_eq!(error.code, ErrorCode::BadRequest, "{error:?}");

    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}

/// `rows` of `0` is refused, not read as "fetch nothing" - the same
/// reply an exhausted, fully-pruned page gives, so a `0` answered `Ok`
/// would be indistinguishable from "every row you asked for is gone".
#[test]
fn pane_page_rejects_rows_of_zero_as_bad_request() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);

    let pane = new_pane_running(&mut sender_stream, &mut sender_connection, vec!["cat"]);

    let response = page(&mut sender_stream, &mut sender_connection, &pane, 0, 0, 0);
    let Response::Error(error) = response else {
        panic!("expected BadRequest for rows == 0, got: {response:?}")
    };
    assert_eq!(error.code, ErrorCode::BadRequest, "{error:?}");

    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}

/// `rows` one past [`MAX_PAGE_ROWS`] is refused outright - a client
/// asking for more than the bound learns the limit from the refusal,
/// rather than silently getting a reply clamped down to it.
#[test]
fn pane_page_rejects_rows_above_the_bound_as_bad_request() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);

    let pane = new_pane_running(&mut sender_stream, &mut sender_connection, vec!["cat"]);

    let response = page(
        &mut sender_stream,
        &mut sender_connection,
        &pane,
        0,
        0,
        MAX_PAGE_ROWS + 1,
    );
    let Response::Error(error) = response else {
        panic!(
            "expected BadRequest for rows == MAX_PAGE_ROWS + 1 ({}), got: {response:?}",
            MAX_PAGE_ROWS + 1
        )
    };
    assert_eq!(error.code, ErrorCode::BadRequest, "{error:?}");

    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}

/// `rows` of exactly `1`, the low edge of the accepted range, is served,
/// not refused.
#[test]
fn pane_page_accepts_rows_of_one() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);

    let pane = new_pane_running(&mut sender_stream, &mut sender_connection, vec!["cat"]);

    let response = page(&mut sender_stream, &mut sender_connection, &pane, 0, 0, 1);
    assert!(
        matches!(response, Response::Ok(_)),
        "rows == 1 must be accepted: {response:?}"
    );

    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}

/// `rows` of exactly [`MAX_PAGE_ROWS`], the high edge of the accepted
/// range, is served, not refused - the bound refuses what is *past* it,
/// never the boundary value itself.
#[test]
fn pane_page_accepts_rows_at_the_bound() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);

    let pane = new_pane_running(&mut sender_stream, &mut sender_connection, vec!["cat"]);

    let response = page(
        &mut sender_stream,
        &mut sender_connection,
        &pane,
        0,
        0,
        MAX_PAGE_ROWS,
    );
    assert!(
        matches!(response, Response::Ok(_)),
        "rows == MAX_PAGE_ROWS ({MAX_PAGE_ROWS}) must be accepted: {response:?}"
    );

    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}

/// An `offset` above `i64::MAX` - a value `param_i64`'s own `as_i64`
/// cannot read at all - is accepted as the valid `u64` it is, not
/// refused and not zeroed: read in the pane's own current epoch (`0`,
/// freshly started), it names a row far past the newest one this
/// terminal has ever held, so `Terminal::page`'s own `start >= total`
/// arm answers an empty page - exactly the ordinary "asking for rows
/// that are gone answers that they are gone" case, never an error, and
/// proof this reads the real `u64` rather than losing it to `0` (which
/// would instead have matched the oldest row and answered real content).
#[test]
fn pane_page_of_an_offset_past_i64_max_and_past_the_newest_row_is_simply_empty() {
    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);

    let pane = new_pane_running(&mut sender_stream, &mut sender_connection, vec!["cat"]);

    let past_i64_max = u64::try_from(i64::MAX).expect("i64::MAX fits a u64") + 1;
    let response = page(
        &mut sender_stream,
        &mut sender_connection,
        &pane,
        0,
        past_i64_max,
        10,
    );
    let Response::Ok(value) = response else {
        panic!(
            "an offset past i64::MAX must still be answered Ok with an empty page, not an \
             error: {response:?}"
        )
    };
    let decoded: Page = serde_json::from_value(value).expect("pane.page's reply is a Page");
    assert!(
        decoded.rows.is_empty(),
        "an offset this far past the newest row must answer an empty page: {:?}",
        decoded.rows
    );

    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}

// --- A wide, heavily-styled page is trimmed to fit the wire, never
// dropped (this pull request's own re-review finding) -----------------
//
// `MAX_PAGE_ROWS` bounds how many rows a *request* may ask for, but the
// wire's frame cap is a byte limit, and nothing bounds a pane's own
// width - `tab.declare-size` accepts any `1..=u16::MAX` - so a request
// fully within `MAX_PAGE_ROWS` can still try to build a reply over the
// cap. `Connection::reply` used to turn that into a panic, dropping the
// requesting client's own connection, not an error. The fix
// (`PAGE_REPLY_BUDGET`'s trim, `crates/server/src/runtime/input.rs`) is
// proved below, over a real socket, against a tab declared wide enough
// that a full `MAX_PAGE_ROWS` reply of this content, *untrimmed*, would
// exceed not just `PAGE_REPLY_BUDGET` but `steg_sdk::MAX_PAYLOAD` itself
// (confirmed by this file's own negative control, posted on the pull
// request: with the trim scratch-edited out, this is the test that
// reproduces the original dropped connection, not merely a changed row
// count) - filled with real output a real program wrote: alternating
// 24-bit SGR foreground colours, one escape per character, so no two
// adjacent cells merge into a single run - the same shape of content a
// syntax-highlighted file or a colourful CLI tool actually produces,
// not a synthetic worst case.

#[test]
fn pane_page_of_a_wide_heavily_styled_pane_is_trimmed_to_fit_the_wire_not_dropped() {
    const COLUMNS: u16 = 300;
    const ROWS: u16 = 24;
    const LINES: u32 = 150;

    let (_socket_dir, socket_path, stop, handle) = start_server();
    let (mut sender_stream, mut sender_connection) = connect_and_handshake(&socket_path);
    let (mut observer_stream, mut observer_connection) = connect_and_handshake(&socket_path);

    // Blocks on `read` until `send_input` unblocks it, below - so every
    // coloured row this writes is written only once the resize beneath
    // it has already taken effect, never racing it. Each row alternates
    // between two distinct 24-bit colours, one escape per cell, so
    // `CellStyle`-merging never shrinks the row below what a real,
    // heavily-styled terminal program can actually produce.
    let script = format!(
        r#"
read _gate
i=0
while [ $i -lt {LINES} ]; do
  c=0
  while [ $c -lt {COLUMNS} ]; do
    if [ $((c % 2)) -eq 0 ]; then
      printf '\033[38;2;255;0;0mX'
    else
      printf '\033[38;2;0;255;0mX'
    fi
    c=$((c + 1))
  done
  printf '\n'
  i=$((i + 1))
done
printf 'wide-page-done-marker\n'
cat
"#
    );
    let pane = new_pane_running(
        &mut sender_stream,
        &mut sender_connection,
        vec!["sh", "-c", &script],
    );
    let tab = tab_path_of(&pane);

    let attached = attach(&mut observer_stream, &mut observer_connection, &pane);
    let mut held = attached.snapshot.clone();

    let response = declare_size(
        &mut observer_stream,
        &mut observer_connection,
        &tab,
        COLUMNS,
        ROWS,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");
    drain_until_size(
        &mut observer_stream,
        &mut observer_connection,
        attached.stream,
        COLUMNS,
        ROWS,
    );

    // Exactly one column-changing resize happens in this test, and a
    // fresh terminal always starts at epoch `0`, so the resize above
    // started epoch `1` - a plain counter, needing no probe the way the
    // offset below does.
    let epoch: u64 = 1;
    let start_offset = find_oldest_offset(
        &mut sender_stream,
        &mut sender_connection,
        &pane,
        epoch,
        200,
    );

    send_input(
        &mut observer_stream,
        &observer_connection,
        attached.stream,
        b"go\n",
    );
    wait_for_marker(
        &mut observer_stream,
        &mut observer_connection,
        &mut held,
        attached.stream,
        "wide-page-done-marker",
        Duration::from_secs(30),
    );

    let response = page(
        &mut sender_stream,
        &mut sender_connection,
        &pane,
        epoch,
        start_offset,
        MAX_PAGE_ROWS,
    );
    let Response::Ok(value) = response else {
        panic!(
            "a wide, heavily-styled page must still get a reply, not a dropped connection: \
             {response:?}"
        )
    };
    let first_page: Page = serde_json::from_value(value).expect("pane.page's reply is a Page");

    assert!(
        !first_page.rows.is_empty(),
        "some rows must fit under the budget - this is not the \"gone\" case"
    );
    assert!(
        first_page.rows.len() < usize::from(MAX_PAGE_ROWS),
        "a page this wide and heavily styled must be trimmed to fewer rows than MAX_PAGE_ROWS \
         ({MAX_PAGE_ROWS}) asked for, not the full count: got {}",
        first_page.rows.len()
    );
    let (first_row_id, _) = &first_page.rows[0];
    assert_eq!(
        *first_row_id,
        RowId {
            epoch,
            offset: start_offset
        },
        "a trimmed page must still begin at the row the caller asked to start at, never a hole \
         and never the wrong end"
    );

    // The continuation protocol `Page`'s own doc names: ask again right
    // after the last row actually returned. 150 lines were written,
    // well past what the first, trimmed page could hold, so this must
    // find more real content, not an empty page - proving both the
    // connection stayed usable and the continuation protocol works.
    let (last_row_id, _) = first_page
        .rows
        .last()
        .expect("just asserted this page is non-empty");
    let response = page(
        &mut sender_stream,
        &mut sender_connection,
        &pane,
        last_row_id.epoch,
        last_row_id.offset + 1,
        MAX_PAGE_ROWS,
    );
    let Response::Ok(value) = response else {
        panic!("a follow-up request must still get a reply over the same connection: {response:?}")
    };
    let second_page: Page = serde_json::from_value(value).expect("pane.page's reply is a Page");
    assert!(
        !second_page.rows.is_empty(),
        "more rows existed past the first, trimmed page - the follow-up must find them"
    );

    close_pane_forced(&mut sender_stream, &mut sender_connection, &pane);
    stop_server(&stop, handle);
}
