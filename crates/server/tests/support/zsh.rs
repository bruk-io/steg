//! A real server whose login shell is `/bin/zsh`, with a throwaway home, and one connection that
//! types in its first pane and reads what it is told. For the files under `tests/` that prove
//! what a person sees in a stock zsh; each includes `support/mod.rs` as well.

#![allow(
    dead_code,
    reason = "no one file under tests/ that includes this module calls all of it"
)]

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use steg_sdk::{
    ClientKind, Connection, Incoming, PaneAttached, PaneId, Response, Screen, ScreenUpdate, Status,
    TreeEvent, parse_server_hello,
};
use steg_server::{LoginShell, ServerConfig, Stopper, serve};

use crate::support::{ScopedTempDir, run_bounded, scoped_socket_path};

/// How long any one step may take. Loading a machine's own `/etc/zshrc` is the slow one: over 20
/// seconds on a loaded machine. A step that is broken never ends at all.
pub const BOUND: Duration = Duration::from_secs(60);

/// One connection, which both calls and watches.
pub struct Client {
    stream: UnixStream,
    connection: Connection,
    /// Events that came before the answer to a call, not looked at yet.
    passed: VecDeque<(String, Value)>,
    /// The screen of the pane this has attached to, as the updates so far leave it.
    screen: Option<Screen>,
}

impl Client {
    pub fn connect(socket: &Path) -> Self {
        let deadline = Instant::now() + BOUND;
        let mut stream = loop {
            match UnixStream::connect(socket) {
                Ok(stream) => break stream,
                Err(error) => assert!(Instant::now() < deadline, "never accepted: {error}"),
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        stream.set_read_timeout(Some(BOUND)).unwrap();
        let hello = Connection::send_hello("front-test-client", ClientKind::Cli, None);
        stream.write_all(&hello).unwrap();
        let mut client = Self {
            stream,
            connection: Connection::new(steg_sdk::WireRole::Client, steg_sdk::description()),
            passed: VecDeque::new(),
            screen: None,
        };
        let reply = loop {
            if let Some(Incoming::Hello(line)) = client.connection.poll() {
                break line;
            }
            client.receive();
        };
        parse_server_hello(&reply).expect("the same version");
        client
    }

    fn receive(&mut self) {
        let mut buf = [0_u8; 65536];
        let n = self.stream.read(&mut buf).expect("something in time");
        assert!(n > 0, "the server closed the connection");
        self.connection.receive(&buf[..n]);
    }

    /// Makes a call. Events that come before its answer are kept.
    pub fn call(&mut self, method: &str, params: Value) -> Value {
        let Value::Object(params) = params else {
            panic!("parameters are an object");
        };
        let (id, bytes) = self.connection.call(method, params).expect("a valid call");
        self.stream.write_all(&bytes).unwrap();
        self.answer(id)
    }

    /// Starts the events, and returns the tree they start from.
    pub fn watch(&mut self) -> Value {
        let (id, bytes) = self.connection.watch(None, None, true).expect("a watch");
        self.stream.write_all(&bytes).unwrap();
        self.answer(id)
    }

    fn answer(&mut self, call: u64) -> Value {
        loop {
            match self.connection.poll() {
                Some(Incoming::Reply { id, response }) if id == call => match response {
                    Response::Ok(value) => return value,
                    Response::Error(error) => panic!("refused: {error:?}"),
                },
                Some(Incoming::Event { name, body }) => self.passed.push_back((name, body)),
                Some(Incoming::StreamControl { payload, .. }) => self.update(&payload),
                Some(_) => {}
                None => self.receive(),
            }
        }
    }

    /// The next title or folder event, whichever it is.
    pub fn next_change(&mut self) -> TreeEvent {
        self.next_event(&["pane.title_changed", "pane.cwd_changed"])
    }

    /// The status the next status event gives.
    pub fn next_status(&mut self) -> Option<Status> {
        let event = self.next_event(&["pane.status_changed"]);
        let TreeEvent::PaneStatusChanged { status, .. } = event else {
            panic!("asked for a status, got {event:?}");
        };
        status
    }

    fn next_event(&mut self, names: &[&str]) -> TreeEvent {
        loop {
            let (name, body) = match self.passed.pop_front() {
                Some(event) => event,
                None => match self.connection.poll() {
                    Some(Incoming::Event { name, body }) => (name, body),
                    Some(Incoming::StreamControl { payload, .. }) => {
                        self.update(&payload);
                        continue;
                    }
                    Some(_) => continue,
                    None => {
                        self.receive();
                        continue;
                    }
                },
            };
            if names.contains(&name.as_str()) {
                return TreeEvent::parse(&name, body).expect("a described event");
            }
        }
    }

    /// Attaches to `pane`, and follows its screen from here. One pane to a connection.
    pub fn attach(&mut self, pane: &str) {
        let reply = self.call("pane.attach", json!({ "target": pane }));
        let attached: PaneAttached = serde_json::from_value(reply).expect("an attachment");
        self.connection.open_stream(attached.stream);
        self.screen = Some(attached.snapshot);
    }

    fn update(&mut self, payload: &[u8]) {
        let update = serde_json::from_slice(payload).expect("a screen update");
        let screen = self.screen.as_mut().expect("an attachment");
        match update {
            ScreenUpdate::Unchanged | ScreenUpdate::Ended { .. } => {}
            ScreenUpdate::Full { screen: full, .. } => *screen = full,
            ScreenUpdate::Delta {
                rows,
                disambiguate_keys,
                ..
            } => {
                for (at, row) in rows {
                    screen.rows[usize::from(at)] = row;
                }
                screen.disambiguate_keys = disambiguate_keys;
            }
        }
    }

    /// Waits until the attached screen is one `wanted` says yes to, and returns it. Of the
    /// screen's fields, only its rows and `disambiguate_keys` follow the updates.
    #[track_caller]
    pub fn wait_for_screen(&mut self, wanted: impl Fn(&Screen) -> bool) -> &Screen {
        while !wanted(self.screen.as_ref().expect("an attachment")) {
            match self.connection.poll() {
                Some(Incoming::StreamControl { payload, .. }) => self.update(&payload),
                Some(Incoming::Event { name, body }) => self.passed.push_back((name, body)),
                Some(_) => {}
                None => self.receive(),
            }
        }
        self.screen.as_ref().expect("an attachment")
    }

    /// Types `text` in `pane`, exactly as given.
    pub fn type_text(&mut self, pane: &str, text: &str) {
        self.call("pane.send", json!({ "target": pane, "text": text }));
    }

    pub fn type_line(&mut self, pane: &str, line: &str) {
        self.type_text(pane, &format!("{line}\r"));
    }

    /// Waits for `pane.show` to give `value` for `field`.
    #[track_caller]
    pub fn wait_until(&mut self, pane: &str, field: &str, value: &str) {
        let deadline = Instant::now() + BOUND;
        loop {
            let record = self.call("pane.show", json!({ "target": pane }));
            if record[field] == value {
                return;
            }
            let last = &record[field];
            assert!(Instant::now() < deadline, "{field}: {last}, never {value}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn shown(&mut self, pane: &str) -> (String, String) {
        let record = self.call("pane.show", json!({ "target": pane }));
        let text = |field: &str| record[field].as_str().unwrap().to_owned();
        (text("title"), text("cwd"))
    }
}

/// A throwaway home. The empty `.zshrc` keeps zsh from asking a new user questions.
pub struct Home {
    _dir: ScopedTempDir,
    pub path: PathBuf,
}

impl Home {
    pub fn new() -> Self {
        let (dir, file) = scoped_socket_path(".zshrc");
        std::fs::write(&file, "").unwrap();
        let path = file.parent().unwrap().canonicalize().unwrap();
        Self { _dir: dir, path }
    }

    pub fn write(&self, name: &str, text: &str) {
        let file = self.path.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    pub fn str(&self) -> &str {
        self.path.to_str().unwrap()
    }

    /// Waits for a file a shell writes to end with the line `end`, and returns what came before.
    pub fn wait_for(&self, name: &str) -> String {
        let deadline = Instant::now() + BOUND;
        loop {
            let text = std::fs::read_to_string(self.path.join(name)).unwrap_or_default();
            if let Some(text) = text.strip_suffix("end\n") {
                return text.to_owned();
            }
            assert!(Instant::now() < deadline, "{name} never ended: {text}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// Where a server on `socket` keeps its part of a zsh.
pub fn steg_folder(socket: &Path) -> PathBuf {
    let mut folder = socket.as_os_str().to_owned();
    folder.push(".zsh");
    folder.into()
}

/// The first pane of a client's first session, as an event names it and as a target does.
pub fn first_pane(client: &mut Client) -> (PaneId, String) {
    client.call("session.new", json!({}));
    let tree = client.watch();
    let id = &tree["sessions"][0]["tabs"][0]["panes"][0]["id"];
    let id = id.as_str().expect("a session has a pane");
    (id.parse().unwrap(), format!("@{id}"))
}

/// Runs `test` with a server whose login shell is zsh in `home`, so that only `home`'s files
/// and the machine's own are read.
pub fn with_zsh(home: &Home, test: impl FnOnce(&mut Client, &Path)) {
    with_zsh_from(home, &[], |_| (), test);
}

/// [`with_zsh`], with `login_env` added to the login environment, and `before` given the
/// socket's path while there is no server yet.
pub fn with_zsh_from(
    home: &Home,
    login_env: &[(&str, &str)],
    before: impl FnOnce(&Path),
    test: impl FnOnce(&mut Client, &Path),
) {
    let (socket_dir, socket) = scoped_socket_path("s.sock");
    before(&socket);
    let mut base_env = vec![
        ("PATH".into(), "/usr/bin:/bin:/usr/sbin:/sbin".into()),
        ("HOME".into(), home.str().into()),
    ];
    base_env.extend(login_env.iter().map(|(k, v)| (k.into(), v.into())));
    let config = ServerConfig {
        socket_path: Some(socket.clone()),
        login: LoginShell {
            argv0: "/bin/zsh".to_owned(),
            home: home.str().to_owned(),
            user: None,
            base_env,
        },
        ..ServerConfig::default()
    };
    let stop = Stopper::new();
    let server = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            let _ = serve(&config, &stop, None);
        })
    };
    test(&mut Client::connect(&socket), &socket);
    stop.stop();
    run_bounded("the server to end", Duration::from_secs(90), move || {
        server.join().expect("the server thread should not panic");
    });
    drop(socket_dir);
}
