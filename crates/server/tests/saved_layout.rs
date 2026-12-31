//! The layout file of a running server (`restore-layout-after-restart` R6,
//! R22): each kind of change, asked for over the socket, is in it soon after.

#![expect(clippy::unwrap_used, reason = "this whole file is a test")]

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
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

/// How soon a change has to be in the file (R6).
const SAVED_WITHIN: Duration = Duration::from_secs(2);
const BOUND: Duration = Duration::from_secs(20);

/// A server on a thread that keeps its state in a folder of the test's own,
/// and one connection to it.
struct Server {
    state: ScopedTempDir,
    stop: Stopper,
    thread: Option<JoinHandle<()>>,
    stream: UnixStream,
    connection: Connection,
    _socket_dir: ScopedTempDir,
}

impl Server {
    fn start() -> Self {
        let (socket_dir, socket) = scoped_socket_path("s.sock");
        let state = ScopedTempDir::new();
        let config = ServerConfig {
            socket_path: Some(socket.clone()),
            state_dir: Some(state.path("steg")),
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
            if let Ok(stream) = UnixStream::connect(&socket) {
                break stream;
            }
            assert!(Instant::now() < deadline, "server never started accepting");
            std::thread::sleep(Duration::from_millis(5));
        };
        stream.set_read_timeout(Some(BOUND)).unwrap();
        stream
            .write_all(&Connection::send_hello(
                "saved-layout-test",
                ClientKind::Cli,
                None,
            ))
            .unwrap();
        let mut server = Self {
            state,
            stop,
            thread: Some(thread),
            stream,
            connection: Connection::new(Role::Client, description()),
            _socket_dir: socket_dir,
        };
        let Incoming::Hello(hello) = server.next() else {
            panic!("expected the server's hello");
        };
        parse_server_hello(&hello).unwrap();
        server
    }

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
        // An attachment's screens arrive between replies.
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

    /// The folder the server writes in.
    fn folder(&self) -> PathBuf {
        self.state.path("steg")
    }

    fn file(&self) -> Option<PathBuf> {
        std::fs::read_dir(self.folder())
            .ok()?
            .map(|entry| entry.unwrap().path())
            .find(|path| {
                let name = path.file_name().unwrap().to_string_lossy();
                name.starts_with("layout") && name.ends_with(".json")
            })
    }

    fn saved(&self) -> Option<Value> {
        let bytes = std::fs::read(self.file()?).unwrap();
        Some(serde_json::from_slice(&bytes).unwrap())
    }

    /// Waits for the file's sessions to be what `wanted` accepts.
    fn saves(&self, what: &str, wanted: impl Fn(&Value) -> bool) {
        let deadline = Instant::now() + SAVED_WITHIN;
        loop {
            let saved = self.saved();
            if saved.as_ref().is_some_and(|file| wanted(&file["sessions"])) {
                return;
            }
            assert!(Instant::now() < deadline, "{what} was not saved: {saved:?}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn end(&mut self) {
        self.stop.stop();
        if let Some(thread) = self.thread.take() {
            run_bounded("the server to end", BOUND, move || thread.join().unwrap());
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.end();
        }
    }
}

fn program() -> Value {
    json!(["sh", "-c", "sleep 1000"])
}

fn text(value: &Value) -> String {
    value.as_str().expect("a string").to_owned()
}

/// A new session, its tab and its pane.
fn session(server: &mut Server) -> (String, String, String) {
    let session = text(&server.call("session.new", json!({"program": program()}))["id"]);
    let tabs = server.call("tab.list", json!({"target": session}));
    let tab = format!("{session}:{}", text(&tabs[0]["id"]));
    let pane = format!("@{}", text(&tabs[0]["current_pane"]));
    (session, tab, pane)
}

fn split(server: &mut Server, pane: &str) -> String {
    let made = server.call(
        "pane.split",
        json!({"target": pane, "direction": "right", "program": program()}),
    );
    format!("@{}", text(&made["id"]))
}

/// How many panes a saved tab has.
fn panes(tab: &Value) -> usize {
    tab["layout"].as_array().map_or(0, |nodes| {
        nodes
            .iter()
            .filter(|node| node.get("split").is_none())
            .count()
    })
}

#[test]
fn what_is_made_and_split_is_saved() {
    let mut server = Server::start();
    let (first, _, pane) = session(&mut server);
    server.saves("a new session", |s| s.as_array().unwrap().len() == 1);
    server.call("tab.new", json!({"target": first, "program": program()}));
    server.saves("a new tab", |s| s[0]["tabs"].as_array().unwrap().len() == 2);
    split(&mut server, &pane);
    server.saves("a split", |s| panes(&s[0]["tabs"][0]) == 2);
}

#[test]
fn names_colours_and_places_are_saved() {
    let mut server = Server::start();
    let (first, tab, pane) = session(&mut server);
    let (second, ..) = session(&mut server);

    server.call("session.set", json!({"target": first, "label": "work"}));
    server.saves("a session's label", |s| s[0]["label"] == "work");
    server.call("session.set", json!({"target": first, "colour": "green"}));
    server.saves("a session's colour", |s| s[0]["colour"] == "green");
    server.call("tab.set", json!({"target": tab, "label": "edit"}));
    server.saves("a tab's label", |s| s[0]["tabs"][0]["label"] == "edit");
    server.call("pane.set", json!({"target": pane, "label": "logs"}));
    server.saves("a pane's label", |s| {
        s[0]["tabs"][0]["layout"][0]["label"] == "logs"
    });
    server.call("session.move", json!({"target": second, "position": 1}));
    server.saves("a session's place", |s| s[1]["label"] == "work");
    server.call("tab.new", json!({"target": first, "program": program()}));
    server.call("tab.move", json!({"target": tab, "position": 2}));
    server.saves("a tab's place", |s| s[1]["tabs"][1]["label"] == "edit");
}

#[test]
fn resizes_moves_and_swaps_are_saved() {
    let mut server = Server::start();
    let (first, tab, pane) = session(&mut server);
    let right = split(&mut server, &pane);
    server.call("pane.set", json!({"target": pane, "label": "left"}));
    server.saves("a split", |s| s[0]["tabs"][0]["layout"][0]["ratio"] == 500);

    // A resize counts in cells, so the tab needs a size first, which only an
    // attached client can give it.
    server.call("pane.attach", json!({"target": pane}));
    server.call(
        "tab.declare-size",
        json!({"target": tab, "columns": 100, "rows": 40}),
    );
    server.call(
        "pane.resize",
        json!({"target": pane, "direction": "right", "by": 20}),
    );
    server.saves("a resize", |s| {
        s[0]["tabs"][0]["layout"][0]["ratio"]
            .as_u64()
            .is_some_and(|ratio| ratio > 600)
    });
    server.call("pane.swap", json!({"target": pane, "with": right}));
    server.saves("a swap", |s| {
        s[0]["tabs"][0]["layout"][2]["label"] == "left"
    });
    server.call("tab.new", json!({"target": first, "program": program()}));
    let other = server.call("tab.list", json!({"target": first}));
    let other = format!("{first}:{}", text(&other[1]["id"]));
    server.call("pane.move", json!({"target": pane, "to": other}));
    server.saves("a move", |s| {
        panes(&s[0]["tabs"][0]) == 1 && panes(&s[0]["tabs"][1]) == 2
    });
    assert_ne!(tab, other);
}

#[test]
fn what_is_current_and_what_fills_a_tab_are_saved() {
    let mut server = Server::start();
    let (first, tab, pane) = session(&mut server);
    let right = split(&mut server, &pane);

    server.call("pane.focus", json!({"target": right}));
    server.saves("the current pane", |s| s[0]["tabs"][0]["current_pane"] == 1);
    server.call("pane.set", json!({"target": pane, "zoomed": true}));
    server.saves("a fill", |s| s[0]["tabs"][0]["filled_pane"] == 0);
    server.call("pane.unset", json!({"target": pane, "zoomed": true}));
    server.saves("the fill's end", |s| {
        s[0]["tabs"][0]["filled_pane"].is_null()
    });
    server.call("tab.new", json!({"target": first, "program": program()}));
    server.call("tab.focus", json!({"target": tab}));
    server.saves("the current tab", |s| s[0]["current_tab"] == 0);
}

#[test]
fn closes_and_a_shells_exit_are_saved() {
    let mut server = Server::start();
    let (first, _, pane) = session(&mut server);
    let right = split(&mut server, &pane);
    server.call("tab.new", json!({"target": first, "program": program()}));
    let (second, ..) = session(&mut server);
    server.saves("two sessions", |s| s.as_array().unwrap().len() == 2);

    server.call("pane.close", json!({"target": right, "force": true}));
    server.saves("a closed pane", |s| panes(&s[0]["tabs"][0]) == 1);
    let tabs = server.call("tab.list", json!({"target": first}));
    let tab = format!("{first}:{}", text(&tabs[1]["id"]));
    server.call("tab.close", json!({"target": tab, "force": true}));
    server.saves("a closed tab", |s| {
        s[0]["tabs"].as_array().unwrap().len() == 1
    });
    server.call("session.close", json!({"target": second, "force": true}));
    server.saves("a closed session", |s| s.as_array().unwrap().len() == 1);

    // No request closes this one: the pane's own program ending does.
    let made = server.call("pane.split", json!({"target": pane}));
    let shell = format!("@{}", text(&made["id"]));
    server.saves("a shell pane", |s| panes(&s[0]["tabs"][0]) == 2);
    server.call("pane.send", json!({"target": shell, "text": "exit\n"}));
    server.saves("a shell's exit", |s| panes(&s[0]["tabs"][0]) == 1);
}

#[test]
fn a_change_followed_at_once_by_a_stop_is_saved() {
    let mut server = Server::start();
    let (first, ..) = session(&mut server);

    server.call("session.set", json!({"target": first, "label": "last"}));
    server.call("server.stop", json!({"force": true}));
    server.end();

    assert_eq!(server.saved().unwrap()["sessions"][0]["label"], "last");
}

#[test]
fn saving_into_a_read_only_folder_fails_and_is_said() {
    let mut server = Server::start();
    let (first, ..) = session(&mut server);
    server.saves("a new session", |s| s.as_array().unwrap().len() == 1);
    assert_eq!(server.call("server.show", json!({}))["save_error"], "");
    let file = server.file().unwrap();
    let before = std::fs::read(&file).unwrap();
    let folder = server.folder();
    set_mode(&folder, 0o500);

    server.call("session.set", json!({"target": first, "label": "unsaved"}));
    let deadline = Instant::now() + BOUND;
    while server.call("server.show", json!({}))["save_error"] == "" {
        assert!(Instant::now() < deadline, "saving never said it failed");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(std::fs::read(&file).unwrap(), before);

    // Writable again, the next change is written and nothing more is said.
    set_mode(&folder, 0o700);
    server.call("session.set", json!({"target": first, "label": "saved"}));
    server.saves("the next change", |s| s[0]["label"] == "saved");
    let deadline = Instant::now() + BOUND;
    while server.call("server.show", json!({}))["save_error"] != "" {
        assert!(Instant::now() < deadline, "still said to be failing");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn set_mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// The saved folder of the first tab's pane at `node` of its layout.
fn folder_of(sessions: &Value, node: usize) -> &str {
    sessions[0]["tabs"][0]["layout"][node]["folder"]
        .as_str()
        .unwrap_or_default()
}

/// `/usr` and `/usr/bin` have no links in them, so they are saved as written.
#[test]
fn a_shells_folder_is_saved_after_a_cd_and_at_a_stop_and_a_reported_one_is_not() {
    let mut server = Server::start();
    let (_, _, pane) = session(&mut server);
    let made = server.call("pane.split", json!({"target": pane}));
    let shell = format!("@{}", text(&made["id"]));
    server.saves("a shell pane", |s| panes(&s[0]["tabs"][0]) == 2);

    server.call("pane.send", json!({"target": shell, "text": "cd /usr\n"}));
    server.saves("the new folder", |s| folder_of(s, 2) == "/usr");

    let report = "cd /usr/bin; printf '\\033]7;file:///usr/share\\007'\n";
    server.call("pane.send", json!({"target": shell, "text": report}));
    server.saves("the next folder", |s| folder_of(s, 2) == "/usr/bin");
    let deadline = Instant::now() + BOUND;
    while server.call("pane.show", json!({"target": shell}))["cwd"] != "/usr/share" {
        assert!(Instant::now() < deadline, "the report never arrived");
        std::thread::sleep(Duration::from_millis(10));
    }

    server.end();

    let saved = server.saved().unwrap();
    assert_eq!(folder_of(&saved["sessions"], 2), "/usr/bin");
    assert!(!saved.to_string().contains("/usr/share"), "{saved}");
}

/// Nothing is printed after the move, so only the stop's own read sees it.
#[test]
fn a_folder_changed_with_no_output_is_saved_by_a_stop() {
    let mut server = Server::start();
    let moved = server.state.path("moved");
    let program = format!("sleep 1; cd /usr; : > {}; exec sleep 1000", moved.display());
    server.call("session.new", json!({"program": ["sh", "-c", program]}));
    let deadline = Instant::now() + BOUND;
    while !moved.exists() {
        assert!(Instant::now() < deadline, "the program never moved");
        std::thread::sleep(Duration::from_millis(10));
    }

    server.end();

    assert_eq!(folder_of(&server.saved().unwrap()["sessions"], 0), "/usr");
}
