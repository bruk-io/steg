//! What a starting server does with the layout file it finds
//! (`restore-layout-after-restart` R20, R23), asked over the socket.

#![expect(clippy::unwrap_used, reason = "this whole file is a test")]

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use std::sync::Arc;
use steg_sdk::{
    ClientKind, Connection, Incoming, Response, WireRole as Role, description, parse_server_hello,
};

use steg_server::{
    LaunchSpec, LoginShell, ProgramLauncher, RealLauncher, ServerConfig, SpawnedProgram, Stopper,
    serve,
};

#[path = "support/mod.rs"]
mod support;
use support::{ScopedTempDir, run_bounded, scoped_socket_path};

const BOUND: Duration = Duration::from_secs(20);
const HOLDS_SESSIONS: &[u8] = include_bytes!("fixtures/layout-format-1.json");

/// A state folder that outlives the servers run on it, one at a time, all on
/// one socket.
struct Machine {
    state: ScopedTempDir,
    socket: PathBuf,
    _socket_dir: ScopedTempDir,
}

/// One of those servers and a connection to it.
struct Server {
    stop: Stopper,
    thread: JoinHandle<()>,
    stream: UnixStream,
    connection: Connection,
}

impl Machine {
    fn new() -> Self {
        let (socket_dir, socket) = scoped_socket_path("s.sock");
        Self {
            state: ScopedTempDir::new(),
            socket,
            _socket_dir: socket_dir,
        }
    }

    /// The file in the state folder whose name starts `layout` and ends
    /// `suffix`.
    fn file(&self, suffix: &str) -> Option<PathBuf> {
        fs::read_dir(self.state.path("steg"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| {
                let name = path.file_name().unwrap().to_string_lossy();
                name.starts_with("layout") && name.ends_with(suffix)
            })
    }

    /// Where this socket's layout file is, learned from a server that saved.
    fn layout_path(&self) -> PathBuf {
        let mut server = self.start();
        server.session();
        server.end();
        let path = self.file(".json").unwrap();
        fs::remove_file(&path).unwrap();
        path
    }

    fn start(&self) -> Server {
        self.start_with(Arc::new(RealLauncher::default()))
    }

    fn start_with(&self, launcher: Arc<dyn ProgramLauncher>) -> Server {
        let config = ServerConfig {
            launcher,
            socket_path: Some(self.socket.clone()),
            state_dir: Some(self.state.path("steg")),
            login: LoginShell {
                argv0: "/bin/sh".to_string(),
                home: "/tmp".to_string(),
                user: None,
                base_env: vec![("PATH".into(), "/usr/bin:/bin".into())],
            },
            force_grace: Duration::from_millis(200),
            ..ServerConfig::default()
        };
        let stop = Stopper::new();
        let thread = {
            let stop = stop.clone();
            std::thread::spawn(move || serve(&config, &stop, None).map(drop).unwrap())
        };
        let deadline = Instant::now() + BOUND;
        let mut stream = loop {
            if let Ok(stream) = UnixStream::connect(&self.socket) {
                break stream;
            }
            assert!(Instant::now() < deadline, "server never started accepting");
            std::thread::sleep(Duration::from_millis(5));
        };
        stream.set_read_timeout(Some(BOUND)).unwrap();
        stream
            .write_all(&Connection::send_hello(
                "restore-test",
                ClientKind::Cli,
                None,
            ))
            .unwrap();
        let mut server = Server {
            stop,
            thread,
            stream,
            connection: Connection::new(Role::Client, description()),
        };
        let Incoming::Hello(hello) = server.next() else {
            panic!("expected the server's hello");
        };
        parse_server_hello(&hello).unwrap();
        server
    }
}

impl Server {
    fn next(&mut self) -> Incoming {
        loop {
            if let Some(incoming) = self.connection.poll() {
                return incoming;
            }
            let mut buf = [0_u8; 4096];
            let n = self.stream.read(&mut buf).expect("reading from the server");
            assert!(n > 0, "server closed early");
            self.connection.receive(&buf[..n]);
        }
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        let params: Map<String, Value> = params.as_object().unwrap().clone();
        let (_, bytes) = self.connection.call(method, params).unwrap();
        self.stream.write_all(&bytes).unwrap();
        let response = loop {
            if let Incoming::Reply { response, .. } = self.next() {
                break response;
            }
        };
        match response {
            Response::Ok(value) => value,
            Response::Error(error) => panic!("{method}: {error:?}"),
        }
    }

    fn session(&mut self) {
        self.call(
            "session.new",
            json!({"program": ["sh", "-c", "sleep 1000"]}),
        );
    }

    fn show(&mut self) -> Value {
        self.call("server.show", json!({}))
    }

    fn end(self) {
        self.stop.stop();
        let thread = self.thread;
        run_bounded("the server to end", BOUND, move || thread.join().unwrap());
    }
}

/// A server started on a file holding `bytes` has no sessions, keeps the file
/// as the unreadable copy and says so.
fn is_set_aside(bytes: &[u8], why: &str) {
    let machine = Machine::new();
    let layout = machine.layout_path();
    fs::write(&layout, bytes).unwrap();

    let mut server = machine.start();

    assert_eq!(server.call("session.list", json!({})), json!([]));
    let record = server.show();
    let copy = machine.file(".unreadable").expect("an unreadable copy");
    assert_eq!(fs::read(&copy).unwrap(), bytes);
    assert_eq!(record["not_restored"], why);
    assert_eq!(record["not_restored_file"], copy.to_str().unwrap());
    assert_eq!(record["save_error"], "");
    server.session();
    server.end();
    assert_eq!(fs::read(&copy).unwrap(), bytes);
    assert!(layout.exists(), "saving goes on");
}

#[test]
fn a_file_cut_short_is_set_aside() {
    is_set_aside(
        &HOLDS_SESSIONS[..HOLDS_SESSIONS.len() / 2],
        "it is damaged or cut short",
    );
}

#[test]
fn a_garbled_file_is_set_aside() {
    is_set_aside(b"\x00\xffnot a layout", "it is damaged or cut short");
}

#[test]
fn a_later_format_is_set_aside() {
    is_set_aside(
        br#"{"format":2,"sessions":[]}"#,
        "it is in a format this build does not know",
    );
}

#[test]
fn a_newer_unreadable_copy_replaces_the_older() {
    let machine = Machine::new();
    let layout = machine.layout_path();
    for bytes in ["first", "second"] {
        fs::write(&layout, bytes).unwrap();
        machine.start().end();
    }

    let copy = machine.file(".unreadable").unwrap();

    assert_eq!(fs::read(copy).unwrap(), b"second");
}

#[test]
fn one_copy_of_each_kind_is_kept_and_it_is_the_newer() {
    let machine = Machine::new();
    let layout = machine.layout_path();
    let newer = String::from_utf8(HOLDS_SESSIONS.to_vec())
        .unwrap()
        .replace("work", "later");
    assert_ne!(newer.as_bytes(), HOLDS_SESSIONS);
    for bytes in [HOLDS_SESSIONS, b"first", newer.as_bytes(), b"second"] {
        fs::write(&layout, bytes).unwrap();
        machine.start().end();
    }

    let restored = machine.file(".restored").unwrap();
    assert_eq!(fs::read(restored).unwrap(), newer.as_bytes());
    let mut kept: Vec<String> = fs::read_dir(machine.state.path("steg"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("layout"))
        .map(|name| name.split_once('.').unwrap().1.to_owned())
        .collect();
    kept.sort();
    assert_eq!(kept, ["json", "json.restored", "json.unreadable"]);
}

#[test]
fn a_refused_file_is_never_written_over() {
    let machine = Machine::new();
    let layout = machine.layout_path();
    fs::write(&layout, HOLDS_SESSIONS).unwrap();
    fs::set_permissions(&layout, fs::Permissions::from_mode(0o620)).unwrap();

    let mut server = machine.start();

    assert_eq!(server.call("session.list", json!({})), json!([]));
    let record = server.show();
    assert_eq!(
        record["not_restored"],
        "it can be written to by more than its owner"
    );
    assert_eq!(record["not_restored_file"], layout.to_str().unwrap());
    assert_ne!(record["save_error"], "");
    // Put right while the server runs, when a write would no longer be
    // refused: the file is still left alone for this server's life.
    fs::set_permissions(&layout, fs::Permissions::from_mode(0o600)).unwrap();
    server.session();
    server.end();
    assert_eq!(fs::read(&layout).unwrap(), HOLDS_SESSIONS);
    assert_eq!(machine.file(".unreadable"), None);
}

#[test]
fn the_restored_copy_is_the_file_read_also_after_changes() {
    let machine = Machine::new();
    let layout = machine.layout_path();
    fs::write(&layout, HOLDS_SESSIONS).unwrap();

    let mut server = machine.start();
    assert_eq!(server.show()["not_restored"], "");
    server.session();
    server.end();

    let copy = machine.file(".restored").expect("a restored copy");
    assert_eq!(fs::read(copy).unwrap(), HOLDS_SESSIONS);
    assert_ne!(fs::read(layout).unwrap(), HOLDS_SESSIONS);
}

#[test]
fn a_copy_that_cannot_be_written_keeps_the_layout_and_is_said() {
    let machine = Machine::new();
    let layout = machine.layout_path();
    fs::write(&layout, HOLDS_SESSIONS).unwrap();
    let mut copy = layout.clone().into_os_string();
    copy.push(".restored");
    fs::create_dir(copy).unwrap();

    let mut server = machine.start();

    assert_ne!(server.show()["save_error"], "");
    server.session();
    server.end();
    assert_eq!(fs::read(layout).unwrap(), HOLDS_SESSIONS);
}

/// Refuses to start anything in one folder.
struct FailsIn(PathBuf);

impl ProgramLauncher for FailsIn {
    fn spawn(&self, spec: &LaunchSpec) -> Result<SpawnedProgram, steg_server::Error> {
        if std::path::Path::new(&spec.cwd) == self.0 {
            return Err(steg_server::Error::Pty("not in this folder".into()));
        }
        RealLauncher::default().spawn(spec)
    }
}

/// Waits until `ready` says so.
fn until(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + BOUND;
    while !ready() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The committed format 1 layout, and a pane whose shell cannot be started.
#[test]
fn a_pane_whose_shell_cannot_be_started_stays_and_says_why() {
    let machine = Machine::new();
    let layout = machine.layout_path();
    let folder = ScopedTempDir::new();
    let folder = folder.path("project");
    fs::create_dir(&folder).unwrap();
    let held =
        String::from_utf8_lossy(HOLDS_SESSIONS).replace("/tmp/project", folder.to_str().unwrap());
    fs::write(&layout, held).unwrap();
    let mut server = machine.start_with(Arc::new(FailsIn(folder.clone())));

    let sessions = server.call("session.list", json!({}));
    assert_eq!(sessions.as_array().unwrap().len(), 1);
    assert_eq!(sessions[0]["label"], "work");
    assert_eq!(server.show()["restored_panes"], 4);
    let pane = json!({ "target": "work:1.2" });
    until("the pane never ended", || {
        server.call("pane.show", pane.clone())["program_status"] == "ended"
    });
    // The line wraps at the pane's 80 columns, which a capture shows.
    let captured = server.call("pane.capture", pane.clone()).to_string();
    let text = captured.replace("\\n", "");
    assert!(text.contains("not in this folder"), "{text}");
    for other in ["work:1.1", "work:1.3", "work:2.1"] {
        let shown = server.call("pane.show", json!({ "target": other }));
        assert_eq!(shown["program_status"], "running", "{shown}");
    }
    // A shell pane whose program ends is closed at once, so one still here after
    // its end is one the layout keeps for good.
    server.call("pane.show", pane.clone());
    server.end();
    let saved = fs::read_to_string(&layout).unwrap();
    assert!(saved.contains(folder.to_str().unwrap()), "{saved}");

    // Run again where a shell can be started, it is a shell like any other.
    let mut server = machine.start();
    let shown = server.call("pane.show", pane.clone());
    assert_eq!(shown["program_status"], "running");
    server.end();
}

/// The wait is past the 5 seconds a pane closed by its program ending stays
/// in the saved layout, on the real clock the server holds it by.
#[test]
fn a_pane_whose_shell_cannot_be_started_is_still_saved_after_the_hold() {
    let machine = Machine::new();
    let layout = machine.layout_path();
    let folder = ScopedTempDir::new();
    let folder = folder.path("project");
    fs::create_dir(&folder).unwrap();
    let held =
        String::from_utf8_lossy(HOLDS_SESSIONS).replace("/tmp/project", folder.to_str().unwrap());
    fs::write(&layout, held).unwrap();
    let server = machine.start_with(Arc::new(FailsIn(folder.clone())));

    std::thread::sleep(Duration::from_secs(7));

    let saved = fs::read_to_string(&layout).unwrap();
    assert!(saved.contains(folder.to_str().unwrap()), "{saved}");
    server.end();
}

#[test]
fn a_pane_that_could_not_be_started_can_be_run_again() {
    let machine = Machine::new();
    let layout = machine.layout_path();
    fs::write(&layout, HOLDS_SESSIONS).unwrap();
    let launcher = Arc::new(FailsOnce::default());
    let mut server = machine.start_with(launcher);
    let mut ended = "";
    until("no pane ended", || {
        ended = ["work:1.1", "work:1.2", "work:1.3", "work:2.1"]
            .into_iter()
            .find(|target| {
                server.call("pane.show", json!({ "target": target }))["program_status"] == "ended"
            })
            .unwrap_or_default();
        !ended.is_empty()
    });

    server.call("pane.start", json!({ "target": ended }));

    let shown = server.call("pane.show", json!({ "target": ended }));
    assert_eq!(shown["program_status"], "running");
    assert_eq!(shown["status"], Value::Null);
    server.end();
}

/// Fails the first program it is asked for.
#[derive(Default)]
struct FailsOnce(std::sync::atomic::AtomicBool);

impl ProgramLauncher for FailsOnce {
    fn spawn(&self, spec: &LaunchSpec) -> Result<SpawnedProgram, steg_server::Error> {
        if !self.0.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return Err(steg_server::Error::Pty("not yet".into()));
        }
        RealLauncher::default().spawn(spec)
    }
}
