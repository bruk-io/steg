//! A screen too large for one frame of the wire (decision-2 section 3: 8 MiB), over a real
//! socket with a real program drawing it. The person sees the whole screen, and the pane goes
//! on working afterwards. The helpers are this folder's usual ones, as in `pane_page.rs`.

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
    ClientKind, Connection, EndReason, Incoming, MAX_PAYLOAD, PaneAttached, Response, Rgb, Screen,
    ScreenUpdate, WireRole as Role, description, parse_server_hello,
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

fn tab_path_of(pane_path: &str) -> String {
    let (tab_path, _pane) = pane_path
        .rsplit_once('.')
        .expect("a pane path is always session:tab.pane");
    tab_path.to_string()
}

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

fn drain_until_size(
    stream: &mut UnixStream,
    connection: &mut Connection,
    wanted_stream: u32,
    columns: u16,
    rows: u16,
) -> Screen {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        assert!(Instant::now() < deadline, "never saw size {columns}x{rows}");
        let remaining = deadline.saturating_duration_since(Instant::now());
        let update = next_update(stream, connection, wanted_stream, remaining);
        if let ScreenUpdate::Full { screen, .. } = update
            && screen.size.columns() == columns
            && screen.size.rows() == rows
        {
            return screen;
        }
    }
}

const DEFAULT_READ_TIMEOUT: Duration = Duration::from_secs(15);

/// About what a window filling a 4K display holds.
const COLUMNS: u16 = 400;
const ROWS: u16 = 125;

/// Long enough for an unoptimised build to encode and decode tens of megabytes of JSON.
const LARGE_SCREEN_TIMEOUT: Duration = Duration::from_secs(60);

fn letter(row: u16, column: u16) -> char {
    char::from(b'a' + u8::try_from((u32::from(row) * 7 + u32::from(column)) % 26).unwrap())
}

fn colour(row: u16, column: u16) -> Rgb {
    Rgb {
        r: u8::try_from(100 + row).unwrap(),
        g: u8::try_from(100 + column % 150).unwrap(),
        b: u8::try_from(100 + column / 150).unwrap(),
    }
}

/// Every cell in colours of its own, so no two share a run.
fn picture() -> String {
    let mut out = String::new();
    for row in 0..ROWS {
        write!(out, "\x1b[{};1H", row + 1).unwrap();
        for column in 0..COLUMNS {
            let Rgb { r, g, b } = colour(row, column);
            write!(
                out,
                "\x1b[38;2;{r};{g};{b};48;2;{g};{b};{r}m{}",
                letter(row, column)
            )
            .unwrap();
        }
    }
    out
}

fn picture_text() -> String {
    (0..ROWS)
        .map(|row| {
            (0..COLUMNS)
                .map(|column| letter(row, column))
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn assert_shows_the_picture(screen: &Screen) {
    assert_eq!(screen_text(screen), picture_text());
    for row in [0, ROWS / 2, ROWS - 1] {
        let runs = &screen.rows[usize::from(row)];
        assert_eq!(runs.len(), usize::from(COLUMNS));
        let last = runs.last().unwrap();
        assert_eq!(last.style.fg, Some(colour(row, COLUMNS - 1)));
    }
    assert!(
        serde_json::to_vec(screen).unwrap().len() > MAX_PAYLOAD,
        "the picture must be too large for one frame, or this proves nothing"
    );
}

/// Applies updates until `held` satisfies `done`, so a screen that arrives in parts is judged
/// only once it is whole.
fn wait_until_screen(
    stream: &mut UnixStream,
    connection: &mut Connection,
    attached: u32,
    held: &mut Screen,
    done: impl Fn(&str) -> bool,
) {
    let deadline = Instant::now() + LARGE_SCREEN_TIMEOUT;
    while !done(&screen_text(held)) {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let update = next_update(stream, connection, attached, remaining);
        apply_update(held, update);
    }
}

/// A client attached to a pane of the large size, whose program draws the picture once it is
/// sent a line and then goes on to `afterwards`.
struct Drawn {
    stream: UnixStream,
    connection: Connection,
    pane: String,
    attached: u32,
    held: Screen,
}

fn draw_the_picture(socket_path: &std::path::Path, dir: &ScopedTempDir, afterwards: &str) -> Drawn {
    let file = dir.path("picture");
    std::fs::write(&file, picture()).unwrap();
    let (mut stream, mut connection) = connect_and_handshake(socket_path);
    let script = format!("read _gate; cat '{}'; {afterwards}", file.display());
    let pane = new_pane_running(&mut stream, &mut connection, vec!["sh", "-c", &script]);
    let attached = attach(&mut stream, &mut connection, &pane);
    let response = declare_size(
        &mut stream,
        &mut connection,
        &tab_path_of(&pane),
        COLUMNS,
        ROWS,
    );
    assert!(matches!(response, Response::Ok(_)), "{response:?}");
    let mut held = drain_until_size(&mut stream, &mut connection, attached.stream, COLUMNS, ROWS);
    send_input(&mut stream, &connection, attached.stream, b"go\n");
    wait_until_screen(
        &mut stream,
        &mut connection,
        attached.stream,
        &mut held,
        |text| text == picture_text(),
    );
    Drawn {
        stream,
        connection,
        pane,
        attached: attached.stream,
        held,
    }
}

#[test]
fn a_screen_too_large_for_one_frame_is_shown_whole_and_the_pane_goes_on() {
    let (socket_dir, socket_path, stop, handle) = start_server();
    let mut drawn = draw_the_picture(
        &socket_path,
        &socket_dir,
        r"read _gate; printf '\033[H\033[0mstill-here'; cat",
    );
    assert_shows_the_picture(&drawn.held);

    // The typed line's echo scrolls the picture, so this redraws nearly all of it again.
    send_input(
        &mut drawn.stream,
        &drawn.connection,
        drawn.attached,
        b"go\n",
    );
    wait_until_screen(
        &mut drawn.stream,
        &mut drawn.connection,
        drawn.attached,
        &mut drawn.held,
        |text| text.starts_with("still-here"),
    );
    stop_server(&stop, handle);
}

#[test]
fn attaching_to_a_pane_with_a_screen_too_large_for_one_frame_shows_it_whole() {
    let (socket_dir, socket_path, stop, handle) = start_server();
    let drawn = draw_the_picture(&socket_path, &socket_dir, "cat");

    // Nothing more is printed, so what the attach reply leaves out must follow by itself.
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let attached = attach(&mut stream, &mut connection, &drawn.pane);
    let mut held = attached.snapshot;
    assert_eq!(held.size.columns(), COLUMNS);
    assert_eq!(held.rows.len(), usize::from(ROWS));
    wait_until_screen(
        &mut stream,
        &mut connection,
        attached.stream,
        &mut held,
        |text| text == picture_text(),
    );
    assert_shows_the_picture(&held);
    stop_server(&stop, handle);
}

#[test]
fn a_program_that_ended_leaves_its_too_large_screen_to_be_seen() {
    let (socket_dir, socket_path, stop, handle) = start_server();
    let mut drawn = draw_the_picture(&socket_path, &socket_dir, "exit 0");
    while !matches!(
        next_update(
            &mut drawn.stream,
            &mut drawn.connection,
            drawn.attached,
            LARGE_SCREEN_TIMEOUT
        ),
        ScreenUpdate::Ended { .. }
    ) {}

    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let attached = attach(&mut stream, &mut connection, &drawn.pane);
    let mut held = attached.snapshot;
    let reason = loop {
        let update = next_update(
            &mut stream,
            &mut connection,
            attached.stream,
            LARGE_SCREEN_TIMEOUT,
        );
        if let ScreenUpdate::Ended { reason } = update {
            break reason;
        }
        apply_update(&mut held, update);
    };
    assert_eq!(reason, EndReason::ProgramExited { exit_code: 0 });
    assert_shows_the_picture(&held);
    stop_server(&stop, handle);
}

#[test]
fn capturing_scrollback_too_large_for_one_frame_is_an_error_not_a_dropped_connection() {
    const WIDE: u16 = 1_000;
    const LINES: usize = 9_500;

    let (socket_dir, socket_path, stop, handle) = start_server();
    let file = socket_dir.path("lines");
    let line = "x".repeat(usize::from(WIDE) - 1);
    std::fs::write(&file, format!("{line}\n").repeat(LINES) + "all-printed").unwrap();
    let (mut stream, mut connection) = connect_and_handshake(&socket_path);
    let script = format!("read _gate; cat '{}'; cat", file.display());
    let pane = new_pane_running(&mut stream, &mut connection, vec!["sh", "-c", &script]);
    let attached = attach(&mut stream, &mut connection, &pane);
    let response = declare_size(&mut stream, &mut connection, &tab_path_of(&pane), WIDE, 24);
    assert!(matches!(response, Response::Ok(_)), "{response:?}");
    let mut held = drain_until_size(&mut stream, &mut connection, attached.stream, WIDE, 24);
    send_input(&mut stream, &connection, attached.stream, b"go\n");
    wait_until_screen(
        &mut stream,
        &mut connection,
        attached.stream,
        &mut held,
        |text| text.contains("all-printed"),
    );

    // On a connection of its own, where the reply is the only thing to read.
    let (mut asking, mut asking_connection) = connect_and_handshake(&socket_path);
    let mut capture = |scrollback: bool| {
        let mut params = Map::new();
        params.insert("target".to_string(), json!(pane));
        params.insert("scrollback".to_string(), json!(scrollback));
        call_and_read_reply(&mut asking, &mut asking_connection, "pane.capture", params)
    };
    let Response::Error(error) = capture(true) else {
        panic!("more than a frame holds cannot have been sent")
    };
    assert!(error.message.contains("too large"), "{error:?}");
    assert!(matches!(capture(false), Response::Ok(Value::String(_))));
    stop_server(&stop, handle);
}
