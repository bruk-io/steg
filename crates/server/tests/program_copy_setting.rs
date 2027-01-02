//! The `program-clipboard` setting over a real socket: real programs on real pseudo-terminals
//! that each wait for a line before they print, with clients already viewing them.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see routing.rs's own comment"
)]

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use steg_sdk::{
    ClientKind, Connection, ErrorCode, Incoming, PaneAttached, Response, TreeEvent,
    WireRole as Role, description, parse_server_hello,
};
use steg_server::{LoginShell, ServerConfig, Stopper, serve};

#[path = "support/mod.rs"]
mod support;
use support::{ScopedTempDir, run_bounded, scoped_socket_path};

/// Longer than anything here takes, so a broken one fails and does not hang.
const BOUND: Duration = Duration::from_secs(30);

/// How long a copy that should not arrive is waited for.
const QUIET: Duration = Duration::from_secs(1);

struct Server {
    dir: ScopedTempDir,
    socket: PathBuf,
    stop: Stopper,
    thread: std::thread::JoinHandle<()>,
}

impl Server {
    fn start() -> Self {
        let (dir, socket) = scoped_socket_path("s.sock");
        let config = ServerConfig {
            socket_path: Some(socket.clone()),
            handshake_timeout: Duration::from_secs(5),
            login: LoginShell {
                argv0: "/bin/sh".to_string(),
                home: std::env::temp_dir().to_str().unwrap().to_string(),
                user: None,
                base_env: vec![(
                    std::ffi::OsString::from("PATH"),
                    std::env::var_os("PATH").unwrap_or_default(),
                )],
            },
            ..ServerConfig::default()
        };
        let stop = Stopper::new();
        let thread = {
            let stop = stop.clone();
            std::thread::spawn(move || {
                let _ = serve(&config, &stop, None);
            })
        };
        let deadline = Instant::now() + BOUND;
        while UnixStream::connect(&socket).is_err() {
            assert!(Instant::now() < deadline, "server never started accepting");
            std::thread::sleep(Duration::from_millis(5));
        }
        Self {
            dir,
            socket,
            stop,
            thread,
        }
    }

    fn stop(self) {
        self.stop.stop();
        run_bounded("the server to stop", Duration::from_secs(90), move || {
            self.thread.join().expect("the server should not panic");
        });
        drop(self.dir);
    }
}

/// One connection, and what it has been sent that these tests are about.
struct Client {
    stream: UnixStream,
    connection: Connection,
    /// The text of each `pane.copied`, in the order read.
    copies: Vec<String>,
    titles: Vec<String>,
    /// How many `setting.changed` events have been read.
    settings_changed: usize,
}

impl Client {
    fn connect(socket: &Path) -> Self {
        let mut stream = UnixStream::connect(socket).unwrap();
        stream.set_read_timeout(Some(BOUND)).unwrap();
        stream
            .write_all(&Connection::send_hello(
                "program-copy-setting",
                ClientKind::Cli,
                None,
            ))
            .unwrap();
        let mut connection = Connection::new(Role::Client, description());
        let hello = loop {
            if let Some(Incoming::Hello(payload)) = connection.poll() {
                break payload;
            }
            let mut buf = [0_u8; 4096];
            let n = stream.read(&mut buf).expect("reading the hello");
            assert!(n > 0, "server closed before its hello");
            connection.receive(&buf[..n]);
        };
        parse_server_hello(&hello).unwrap();
        Self {
            stream,
            connection,
            copies: Vec::new(),
            titles: Vec::new(),
            settings_changed: 0,
        }
    }

    /// Handles the next message, reading until `deadline` for one. `None` once it passes.
    fn next(&mut self, deadline: Instant) -> Option<Incoming> {
        loop {
            if let Some(incoming) = self.connection.poll() {
                self.note(&incoming);
                return Some(incoming);
            }
            let left = deadline.checked_duration_since(Instant::now())?;
            self.stream
                .set_read_timeout(Some(left.max(Duration::from_millis(1))))
                .unwrap();
            let mut buf = vec![0_u8; 1 << 16];
            match self.stream.read(&mut buf) {
                Ok(0) => panic!("the server closed the connection"),
                Ok(n) => self.connection.receive(&buf[..n]),
                Err(err)
                    if matches!(
                        err.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(err) => panic!("read failed: {err}"),
            }
        }
    }

    fn note(&mut self, incoming: &Incoming) {
        if let Incoming::Event { name, body } = incoming {
            let event = TreeEvent::parse(name, body.clone()).unwrap();
            if let TreeEvent::PaneCopied { text, .. } = event {
                self.copies.push(text);
            } else if let TreeEvent::PaneTitleChanged { title, .. } = event {
                self.titles.push(title);
            } else if let TreeEvent::SettingChanged { .. } = event {
                self.settings_changed += 1;
            }
        }
    }

    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + BOUND;
        while !done(self) {
            assert!(
                self.next(deadline).is_some(),
                "timed out waiting for {what}"
            );
        }
    }

    /// Waits for the program to say it has done its `step`th line, then reads everything that
    /// arrives within [`QUIET`]: a copy is written after the title that follows it.
    fn after_step(&mut self, step: usize) {
        let title = format!("step-{step}");
        self.until(&title, |c| c.titles.contains(&title));
        self.settle();
    }

    fn settle(&mut self) {
        let deadline = Instant::now() + QUIET;
        while self.next(deadline).is_some() {}
    }

    fn reply(&mut self, id: u64, bytes: &[u8]) -> Response {
        self.stream.write_all(bytes).unwrap();
        let deadline = Instant::now() + BOUND;
        loop {
            let incoming = self.next(deadline).expect("a reply");
            if let Incoming::Reply {
                id: answered,
                response,
            } = incoming
                && answered == id
            {
                return response;
            }
        }
    }

    fn ask(&mut self, method: &str, params: &Value) -> Response {
        let params = params.as_object().unwrap().clone();
        let (id, bytes) = self.connection.call(method, params).expect("a valid call");
        self.reply(id, &bytes)
    }

    fn call(&mut self, method: &str, params: &Value) -> Value {
        match self.ask(method, params) {
            Response::Ok(value) => value,
            Response::Error(error) => panic!("{error:?}"),
        }
    }

    fn watch(&mut self) {
        let (id, bytes) = self.connection.watch(None, None, true).unwrap();
        self.reply(id, &bytes);
    }

    /// Views `pane`, and so its session.
    fn attach(&mut self, pane: &str) {
        let value = self.call("pane.attach", &json!({ "target": pane }));
        let attached: PaneAttached = serde_json::from_value(value).unwrap();
        self.connection.open_stream(attached.stream);
    }

    /// A new session running `script`, as its pane's target.
    fn session(&mut self, script: &str) -> String {
        let made = self.call("session.new", &json!({ "program": ["sh", "-c", script] }));
        let session = made["id"].as_str().unwrap().to_string();
        let tabs = self.call("tab.list", &json!({ "target": session }));
        let tab = tabs[0]["id"].as_str().unwrap().to_string();
        let panes = self.call(
            "pane.list",
            &json!({ "target": format!("{session}:{tab}") }),
        );
        format!("{session}:{tab}.{}", panes[0]["id"].as_str().unwrap())
    }

    /// Lets the program waiting for a line in `pane` go on.
    fn go(&mut self, pane: &str) {
        self.call("pane.send", &json!({ "target": pane, "text": "\r" }));
    }

    fn set(&mut self, value: &str) {
        self.call(
            "setting.set",
            &json!({ "target": "program-clipboard", "value": value }),
        );
    }

    fn unset(&mut self) {
        self.call("setting.unset", &json!({ "target": "program-clipboard" }));
    }

    fn value(&mut self) -> String {
        let shown = self.call("setting.show", &json!({ "target": "program-clipboard" }));
        shown["value"].as_str().unwrap().to_string()
    }
}

/// For each line it reads, copies `<name><n>` and then sets its title to `step-<n>`.
fn copies_each_line(name: &str) -> String {
    format!(
        "n=0; while read go; do n=$((n+1)); \
         printf '\\033]52;c;%s\\a' \"$(printf '%s' \"{name}$n\" | base64)\"; \
         printf '\\033]2;step-%s\\a' \"$n\"; done"
    )
}

#[test]
fn set_and_unset_change_what_is_shown_and_whether_a_running_programs_copy_arrives() {
    let server = Server::start();
    let mut viewer = Client::connect(&server.socket);
    viewer.watch();
    let pane = viewer.session(&copies_each_line("copy"));
    viewer.attach(&pane);
    // A second connection, as a pane's program makes one.
    let mut other = Client::connect(&server.socket);
    assert_eq!(viewer.value(), "on");

    viewer.set("off");
    assert_eq!(viewer.value(), "off");
    viewer.go(&pane);
    viewer.after_step(1);
    assert_eq!(viewer.copies, Vec::<String>::new());

    let refused = viewer.ask(
        "setting.set",
        &json!({ "target": "program-clipboard", "value": "maybe" }),
    );
    assert!(
        matches!(&refused, Response::Error(error) if error.code == ErrorCode::BadRequest),
        "{refused:?}"
    );
    assert_eq!(viewer.value(), "off");

    other.set("on");
    assert_eq!(viewer.value(), "on");
    viewer.go(&pane);
    viewer.after_step(2);
    assert_eq!(viewer.copies, ["copy2"]);

    other.set("off");
    viewer.go(&pane);
    viewer.after_step(3);
    assert_eq!(viewer.copies, ["copy2"]);

    other.unset();
    assert_eq!(viewer.value(), "on");
    viewer.go(&pane);
    viewer.after_step(4);
    assert_eq!(viewer.copies, ["copy2", "copy4"]);

    server.stop();
}

#[test]
fn off_holds_for_two_sessions_and_viewers_and_nothing_copied_then_arrives_later() {
    let server = Server::start();
    let mut driver = Client::connect(&server.socket);
    let panes = ["a", "b"].map(|name| driver.session(&copies_each_line(name)));
    let mut viewers = [(); 2].map(|()| Client::connect(&server.socket));
    for (viewer, pane) in viewers.iter_mut().zip(&panes) {
        viewer.watch();
        viewer.attach(pane);
    }

    driver.set("off");
    for pane in &panes {
        driver.go(pane);
    }
    for viewer in &mut viewers {
        viewer.after_step(1);
    }
    driver.set("on");
    for viewer in &mut viewers {
        viewer.settle();
        assert_eq!(viewer.copies, Vec::<String>::new());
    }

    for pane in &panes {
        driver.go(pane);
    }
    for (viewer, copy) in viewers.iter_mut().zip(["a2", "b2"]) {
        viewer.after_step(2);
        assert_eq!(viewer.copies, [copy]);
    }

    server.stop();
}

#[test]
fn nothing_a_program_prints_changes_the_setting() {
    // OSC 52 and other sequences naming the setting (`b2Zm` is "off", `b24=` "on").
    let script = "n=0; while read go; do n=$((n+1)); \
        for value in off on b2Zm b24=; do \
        printf '\\033]52;c;%s\\a' \"$value\"; \
        printf '\\033]52;program-clipboard;%s\\a' \"$value\"; \
        printf '\\033]1337;SetUserVar=program-clipboard=%s\\a' \"$value\"; \
        printf '\\033]777;program-clipboard;%s\\a' \"$value\"; \
        printf '\\033]5522;program-clipboard=%s\\a' \"$value\"; \
        printf '\\033]program-clipboard;%s\\a' \"$value\"; \
        done; printf '\\033]2;step-%s\\a' \"$n\"; done";
    let server = Server::start();
    let mut viewer = Client::connect(&server.socket);
    viewer.watch();
    let pane = viewer.session(script);
    viewer.attach(&pane);

    viewer.go(&pane);
    viewer.after_step(1);
    assert_eq!(viewer.value(), "on");
    assert_eq!(viewer.settings_changed, 0);

    viewer.set("off");
    viewer.settle();
    viewer.go(&pane);
    viewer.after_step(2);
    assert_eq!(viewer.value(), "off");
    assert_eq!(viewer.settings_changed, 1, "the one set made here");

    server.stop();
}

#[test]
fn a_server_that_has_just_started_is_on_whatever_another_was_set_to() {
    let first = Server::start();
    let mut client = Client::connect(&first.socket);
    client.set("off");
    let second = Server::start();

    assert_eq!(Client::connect(&second.socket).value(), "on");
    assert_eq!(client.value(), "off");

    second.stop();
    first.stop();
}
