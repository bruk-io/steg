//! Which pane has the keyboard, told to the program in it (`trust-full-screen-programs` R11 to
//! R13): a window attaches and says whether it has the keyboard, and real programs with focus
//! reporting (mode 1004) on print what they are sent.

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
    ClientKind, Connection, ErrorCode, Incoming, PaneAttached, Response, WireRole as Role,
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

fn connect_and_handshake(
    socket_path: &std::path::Path,
    kind: ClientKind,
) -> (UnixStream, Connection) {
    let mut stream = UnixStream::connect(socket_path).unwrap();
    stream.set_read_timeout(Some(DEFAULT_READ_TIMEOUT)).unwrap();
    let hello_bytes = Connection::send_hello("window-facts-test", kind, None);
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

/// A program that turns focus reporting on, says `ready` and shows what it is sent.
const REPORTING: &str = "stty raw -echo; printf '\\033[?1004hready'; exec cat -u -v";

/// The same, without turning it on.
const NOT_REPORTING: &str = "stty raw -echo; printf 'ready'; exec cat -u -v";

const IN: &str = "^[[I";
const OUT: &str = "^[[O";

/// One connection to the server.
struct Client {
    stream: UnixStream,
    connection: Connection,
}

impl Client {
    fn answer(&mut self, method: &str, params: Value) -> Response {
        let Value::Object(params) = params else {
            panic!("params are an object")
        };
        call_and_read_reply(&mut self.stream, &mut self.connection, method, params)
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        match self.answer(method, params) {
            Response::Ok(value) => value,
            Response::Error(error) => panic!("{method} failed: {error:?}"),
        }
    }

    fn attach(&mut self, pane: &Pane) -> PaneAttached {
        let value = self.call("pane.attach", json!({"target": pane.path}));
        let attached: PaneAttached = serde_json::from_value(value).unwrap();
        self.connection.open_stream(attached.stream);
        attached
    }

    fn declare(&mut self, session: &str, keyboard: bool) {
        let params = json!({"target": session, "keyboard": keyboard});
        self.call("session.declare-keyboard", params);
    }

    /// A new session whose one pane runs `program`, or the login shell when it is empty.
    fn new_session(&mut self, program: &str) -> Pane {
        let mut params = json!({});
        if !program.is_empty() {
            params["program"] = json!(["sh", "-c", program]);
        }
        let session = self.call("session.new", params);
        let session = session["id"].as_str().unwrap().to_string();
        let tabs = self.call("tab.list", json!({"target": session}));
        let tab = tabs[0]["id"].as_str().unwrap().to_string();
        let tab = format!("{session}:{tab}");
        let panes = self.call("pane.list", json!({"target": tab}));
        let pane = panes[0]["id"].as_str().unwrap();
        Pane {
            path: format!("{tab}.{pane}"),
            session,
            tab,
        }
    }

    /// A second pane beside `pane`, which becomes the current one, running `program` or the login
    /// shell when it is empty.
    fn split(&mut self, pane: &Pane, program: &str) -> Pane {
        let mut params = json!({"target": pane.path, "direction": "right"});
        if !program.is_empty() {
            params["program"] = json!(["sh", "-c", program]);
        }
        let made = self.call("pane.split", params);
        Pane {
            path: format!("{}.{}", pane.tab, made["id"].as_str().unwrap()),
            session: pane.session.clone(),
            tab: pane.tab.clone(),
        }
    }

    fn shown(&mut self, pane: &Pane) -> String {
        let reply = self.call(
            "pane.capture",
            json!({"target": pane.path, "scrollback": true, "unwrap": true}),
        );
        reply.as_str().unwrap().trim_end().to_string()
    }

    /// Waits until `pane` shows `ready` and then exactly `reports`. A report too many would
    /// be there at this wait or at the next.
    fn wait_for(&mut self, pane: &Pane, reports: &[&str]) {
        let wanted = format!("ready{}", reports.concat());
        let deadline = Instant::now() + DEFAULT_READ_TIMEOUT;
        loop {
            let shown = self.shown(pane);
            if shown.ends_with(&wanted) {
                return;
            }
            assert!(Instant::now() < deadline, "{shown:?}, wanted {wanted:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Types a mark into `pane` and waits for it after `reports`, so that nothing more was
    /// sent before it.
    fn nothing_but(&mut self, pane: &Pane, reports: &[&str]) {
        self.call("pane.send", json!({"target": pane.path, "text": "end"}));
        let mut reports = reports.to_vec();
        reports.push("end");
        self.wait_for(pane, &reports);
    }
}

#[derive(Debug, Clone)]
struct Pane {
    path: String,
    session: String,
    tab: String,
}

/// A server, a window and a command line connected to it.
struct Fixture {
    _socket_dir: ScopedTempDir,
    socket: PathBuf,
    stop: Stopper,
    server: Option<std::thread::JoinHandle<()>>,
    window: Client,
    cli: Client,
}

fn connect(socket: &std::path::Path, kind: ClientKind) -> Client {
    let (stream, connection) = connect_and_handshake(socket, kind);
    Client { stream, connection }
}

impl Fixture {
    fn start() -> Self {
        let (socket_dir, socket, stop, server) = start_server();
        let window = connect(&socket, ClientKind::App);
        let cli = connect(&socket, ClientKind::Cli);
        Self {
            _socket_dir: socket_dir,
            socket,
            stop,
            server: Some(server),
            window,
            cli,
        }
    }

    /// A session with one reporting pane, which the window shows and has the keyboard of.
    fn shown() -> (Self, Pane) {
        let mut fixture = Self::start();
        let pane = fixture.cli.new_session(REPORTING);
        fixture.cli.wait_for(&pane, &[]);
        fixture.window.attach(&pane);
        fixture.window.declare(&pane.session, true);
        fixture.cli.wait_for(&pane, &[IN]);
        (fixture, pane)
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
fn what_a_window_says_is_reported_once_for_each_change_and_its_leaving_too() {
    let (mut fixture, pane) = Fixture::shown();

    fixture.window.declare(&pane.session, true);
    fixture.window.declare(&pane.session, false);
    fixture.cli.wait_for(&pane, &[IN, OUT]);
    fixture.window.declare(&pane.session, true);
    fixture.cli.wait_for(&pane, &[IN, OUT, IN]);

    // The window's process ending, with nothing said first.
    let window = connect(&fixture.socket, ClientKind::App);
    drop(std::mem::replace(&mut fixture.window, window));
    fixture.cli.wait_for(&pane, &[IN, OUT, IN, OUT]);
    fixture.cli.nothing_but(&pane, &[IN, OUT, IN, OUT]);
}

#[test]
fn pane_focus_split_and_close_are_reported_from_the_window_and_from_the_cli() {
    let (mut fixture, first) = Fixture::shown();

    let second = fixture.cli.split(&first, REPORTING);
    fixture.cli.wait_for(&first, &[IN, OUT]);
    fixture.cli.wait_for(&second, &[IN]);

    fixture
        .window
        .call("pane.focus", json!({"target": first.path}));
    fixture.cli.wait_for(&first, &[IN, OUT, IN]);
    fixture.cli.wait_for(&second, &[IN, OUT]);

    fixture
        .cli
        .call("pane.focus", json!({"target": second.path}));
    fixture.cli.wait_for(&first, &[IN, OUT, IN, OUT]);

    let params = json!({"target": second.path, "force": true});
    fixture.window.call("pane.close", params);
    fixture.cli.wait_for(&first, &[IN, OUT, IN, OUT, IN]);
    fixture.cli.nothing_but(&first, &[IN, OUT, IN, OUT, IN]);
}

#[test]
fn a_shells_own_exit_gives_the_keyboard_to_the_pane_left() {
    let (mut fixture, first) = Fixture::shown();

    let second = fixture.cli.split(&first, "");
    fixture.cli.wait_for(&first, &[IN, OUT]);
    fixture.cli.call(
        "pane.send",
        json!({"target": second.path, "text": "exit\n"}),
    );

    fixture.cli.wait_for(&first, &[IN, OUT, IN]);
    fixture.cli.nothing_but(&first, &[IN, OUT, IN]);
}

#[test]
fn another_tab_and_another_session_are_reported() {
    let (mut fixture, first) = Fixture::shown();

    fixture
        .cli
        .call("tab.new", json!({"target": first.session}));
    fixture.cli.wait_for(&first, &[IN, OUT]);
    fixture
        .window
        .call("tab.focus", json!({"target": first.tab}));
    fixture.cli.wait_for(&first, &[IN, OUT, IN]);

    // The window shows another session: it attaches there and detaches here.
    let other = fixture.cli.new_session(REPORTING);
    fixture.cli.wait_for(&other, &[]);
    fixture.window.attach(&other);
    fixture.window.declare(&other.session, true);
    fixture.cli.wait_for(&other, &[IN]);
    fixture
        .window
        .call("pane.detach", json!({"target": first.path}));
    fixture.cli.wait_for(&first, &[IN, OUT, IN, OUT]);

    // And back. The other session keeps nothing of the window's.
    fixture.window.attach(&first);
    fixture.window.declare(&first.session, true);
    fixture.cli.wait_for(&first, &[IN, OUT, IN, OUT, IN]);
    fixture
        .window
        .call("pane.detach", json!({"target": other.path}));
    fixture.cli.wait_for(&other, &[IN, OUT]);
    fixture.cli.nothing_but(&other, &[IN, OUT]);
    fixture.cli.nothing_but(&first, &[IN, OUT, IN, OUT, IN]);
}

#[test]
fn a_client_that_views_no_pane_of_the_session_is_refused() {
    let mut fixture = Fixture::start();
    let pane = fixture.cli.new_session(REPORTING);
    fixture.cli.wait_for(&pane, &[]);

    let params = json!({"target": pane.session, "keyboard": true});
    let response = fixture.cli.answer("session.declare-keyboard", params);

    let Response::Error(error) = response else {
        panic!("{response:?}")
    };
    assert_eq!(error.code, ErrorCode::NotAttached);
    fixture.cli.nothing_but(&pane, &[]);
}

#[test]
fn a_pane_that_did_not_turn_reporting_on_is_sent_nothing() {
    let (mut fixture, first) = Fixture::shown();

    let second = fixture.cli.split(&first, NOT_REPORTING);
    fixture.cli.wait_for(&second, &[]);
    fixture.window.declare(&first.session, false);
    fixture.window.declare(&first.session, true);

    fixture.cli.nothing_but(&second, &[]);
}

#[test]
fn a_report_changes_no_panes_size_and_clears_no_status() {
    let mut fixture = Fixture::start();
    let pane = fixture.cli.new_session("");
    let line = "printf '\\033]133;C\\007\\033]133;D;1\\007'; stty raw -echo; \
                printf '\\033[?1004hready'; exec cat -u -v\n";
    fixture
        .cli
        .call("pane.send", json!({"target": pane.path, "text": line}));
    fixture.cli.wait_for(&pane, &[]);

    let mut other = connect(&fixture.socket, ClientKind::App);
    fixture.window.attach(&pane);
    other.attach(&pane);
    let size = |columns: u16| json!({"target": pane.tab, "columns": columns, "rows": 20});
    fixture.window.call("tab.declare-size", size(100));
    // The other window is now the latest.
    other.call("tab.declare-size", size(90));
    let status = fixture.cli.call("pane.show", json!({"target": pane.path}))["status"].clone();
    assert_eq!(status, json!({"failed": {"exit_code": 1}}));

    fixture.window.declare(&pane.session, true);
    fixture.cli.wait_for(&pane, &[IN]);

    let shown = fixture.cli.call("pane.show", json!({"target": pane.path}));
    assert_eq!(shown["status"], status);
    let columns = fixture.cli.attach(&pane).snapshot.size.columns();
    assert_eq!(columns, 90);
}

/// Asks for the text and ground colour each time it is typed a `g`, and shows between angle
/// brackets what it is sent, up to the reply to where the cursor is, which it asks last.
const ASKING: &str = "stty raw -echo; printf ready; \
    while [ \"$(dd bs=1 count=1 2>/dev/null)\" = g ]; do \
    printf '\\033]10;?\\007\\033]11;?\\007\\033[6n'; r=; c=; \
    while [ \"$c\" != R ]; do c=$(dd bs=1 count=1 2>/dev/null | od -An -c | tr -d ' \\n'); r=$r$c; done; \
    printf '<%s>' \"$r\"; done";

impl Client {
    fn declare_colours(&mut self, session: &str, text: &str, background: &str) -> Response {
        let params = json!({"target": session, "text": text, "background": background});
        self.answer("session.declare-theme-colours", params)
    }

    /// What `pane`'s program is told when it asks now, the cursor's place left off.
    fn told(&mut self, pane: &Pane) -> String {
        let answers = self.shown(pane).matches('>').count();
        self.call("pane.send", json!({"target": pane.path, "text": "g"}));
        let deadline = Instant::now() + DEFAULT_READ_TIMEOUT;
        loop {
            let shown = self.shown(pane);
            if shown.matches('>').count() > answers {
                let reply = &shown[shown.rfind('<').unwrap() + 1..shown.rfind('>').unwrap()];
                return reply[..reply.rfind("033[").unwrap()].to_string();
            }
            assert!(Instant::now() < deadline, "{shown:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// The two answers, as `od -c` shows them.
fn colours(text: &str, ground: &str) -> String {
    format!("033]10;rgb:{text}\\a033]11;rgb:{ground}\\a")
}

#[test]
fn colours_are_the_latest_windows_and_are_kept_after_it_has_gone() {
    let mut fixture = Fixture::start();
    let pane = fixture.cli.new_session(ASKING);
    fixture.cli.wait_for(&pane, &[]);
    assert_eq!(fixture.cli.told(&pane), "", "no window has said");

    fixture.window.attach(&pane);
    fixture
        .window
        .declare_colours(&pane.session, "#ECEBEE", "#1c1b21");
    let dark = colours("ecec/ebeb/eeee", "1c1c/1b1b/2121");
    assert_eq!(fixture.cli.told(&pane), dark);

    let mut other = connect(&fixture.socket, ClientKind::App);
    other.attach(&pane);
    other.declare_colours(&pane.session, "#000000", "#ffffff");
    let light = colours("0000/0000/0000", "ffff/ffff/ffff");
    assert_eq!(fixture.cli.told(&pane), light);

    // The first window becomes the latest.
    let size = json!({"target": pane.tab, "columns": 100, "rows": 20});
    fixture.window.call("tab.declare-size", size);
    assert_eq!(fixture.cli.told(&pane), dark);

    drop(other);
    drop(std::mem::replace(
        &mut fixture.window,
        connect(&fixture.socket, ClientKind::App),
    ));
    let deadline = Instant::now() + DEFAULT_READ_TIMEOUT;
    while fixture
        .cli
        .call("client.list", json!({}))
        .as_array()
        .unwrap()
        .len()
        > 2
    {
        assert!(Instant::now() < deadline, "the windows never left");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(fixture.cli.told(&pane), dark);

    // A pane made after they left is told them too.
    let second = fixture.cli.split(&pane, ASKING);
    fixture.cli.wait_for(&second, &[]);
    assert_eq!(fixture.cli.told(&second), dark);
}

#[test]
fn a_colour_not_written_as_six_hex_digits_is_refused_and_so_is_a_stranger() {
    let mut fixture = Fixture::start();
    let pane = fixture.cli.new_session(ASKING);
    fixture.cli.wait_for(&pane, &[]);

    let response = fixture
        .cli
        .declare_colours(&pane.session, "#000000", "#ffffff");
    let Response::Error(error) = response else {
        panic!("{response:?}")
    };
    assert_eq!(error.code, ErrorCode::NotAttached);

    fixture.window.attach(&pane);
    for wrong in [
        "fff",
        "#fff",
        "#12345g",
        "#1234567",
        "#+12345",
        "red",
        "#000000\n",
    ] {
        for (text, ground) in [(wrong, "#000000"), ("#000000", wrong)] {
            let response = fixture.window.declare_colours(&pane.session, text, ground);
            let Response::Error(error) = response else {
                panic!("{wrong:?} was taken")
            };
            assert_eq!(error.code, ErrorCode::BadRequest, "{wrong:?}");
        }
    }
    assert_eq!(fixture.cli.told(&pane), "");
}
