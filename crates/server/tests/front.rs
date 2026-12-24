//! What a pane says it is running, and where, as a person works in a stock zsh (doc-9 R16):
//! the shell a Mac gives everyone, started as steg starts it, with nothing set up. The events
//! a client is sent and the record `pane.show` gives must say the same.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see dispatch/main.rs's own comment"
)]

#[path = "support/mod.rs"]
mod support;

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use steg_sdk::{ClientKind, Connection, Incoming, Response, TreeEvent, parse_server_hello};
use steg_server::{LoginShell, ServerConfig, Stopper, serve};
use support::{ScopedTempDir, run_bounded, scoped_socket_path};

/// How long any one step may take. Loading a machine's own `/etc/zshrc` is the slow one.
const BOUND: Duration = Duration::from_secs(20);

/// One connection, which both calls and watches.
struct Client {
    stream: UnixStream,
    connection: Connection,
}

impl Client {
    fn connect(socket: &Path) -> Self {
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

    /// Makes a call and passes over the events that come before its answer.
    fn call(&mut self, method: &str, params: Value) -> Value {
        let Value::Object(params) = params else {
            panic!("parameters are an object");
        };
        let (id, bytes) = self.connection.call(method, params).expect("a valid call");
        self.stream.write_all(&bytes).unwrap();
        self.answer(id)
    }

    /// Starts the events, and returns the tree they start from.
    fn watch(&mut self) -> Value {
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
                Some(_) => {}
                None => self.receive(),
            }
        }
    }

    /// The next title and folder event, whichever it is.
    fn next_change(&mut self) -> TreeEvent {
        loop {
            match self.connection.poll() {
                Some(Incoming::Event { name, body })
                    if matches!(name.as_str(), "pane.title_changed" | "pane.cwd_changed") =>
                {
                    return TreeEvent::parse(&name, body).expect("a described event");
                }
                Some(_) => {}
                None => self.receive(),
            }
        }
    }

    fn type_line(&mut self, pane: &str, line: &str) {
        self.call(
            "pane.send",
            json!({ "target": pane, "text": format!("{line}\r") }),
        );
    }

    fn shown(&mut self, pane: &str) -> (String, String) {
        let record = self.call("pane.show", json!({ "target": pane }));
        let text = |field: &str| record[field].as_str().unwrap().to_owned();
        (text("title"), text("cwd"))
    }
}

/// A server whose login shell is zsh with an empty home, so that only the machine's own files
/// are read. The empty `.zshrc` keeps zsh from asking a new user questions.
fn with_zsh(test: impl FnOnce(&mut Client, &str)) {
    let (socket_dir, socket): (ScopedTempDir, _) = scoped_socket_path("s.sock");
    let home = socket.parent().unwrap().canonicalize().unwrap();
    std::fs::write(home.join(".zshrc"), "").unwrap();
    std::fs::create_dir(home.join("work")).unwrap();
    let home = home.to_str().unwrap().to_owned();
    let config = ServerConfig {
        socket_path: Some(socket.clone()),
        login: LoginShell {
            argv0: "/bin/zsh".to_owned(),
            home: home.clone(),
            user: None,
            base_env: vec![
                ("PATH".into(), std::env::var_os("PATH").unwrap_or_default()),
                ("HOME".into(), home.clone().into()),
            ],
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
    test(&mut Client::connect(&socket), &home);
    stop.stop();
    run_bounded("the server to end", Duration::from_secs(90), move || {
        server.join().expect("the server thread should not panic");
    });
    drop(socket_dir);
}

#[test]
fn a_stock_zsh_pane_follows_cd_and_names_what_it_runs() {
    with_zsh(|client, home| {
        client.call("session.new", json!({}));
        let tree = client.watch();
        let id = tree["sessions"][0]["tabs"][0]["panes"][0]["id"].clone();
        let id = id.as_str().expect("a session has a pane");
        let pane = id.parse().unwrap();
        let id = format!("@{id}");
        assert_eq!(client.shown(&id), ("shell".to_owned(), home.to_owned()));

        client.type_line(&id, "cd work");
        let work = format!("{home}/work");
        let moved = TreeEvent::PaneCwdChanged {
            pane,
            cwd: work.clone(),
        };
        assert_eq!(client.next_change(), moved);
        assert_eq!(client.shown(&id), ("shell".to_owned(), work.clone()));

        let titled = |title: &str| TreeEvent::PaneTitleChanged {
            pane,
            title: title.to_owned(),
        };
        client.type_line(&id, "cat");
        assert_eq!(client.next_change(), titled("cat"));
        assert_eq!(client.shown(&id), ("cat".to_owned(), work.clone()));

        // Ctrl-D, which ends `cat` and brings the prompt back.
        client.call("pane.send", json!({ "target": id, "text": "\u{4}" }));
        assert_eq!(client.next_change(), titled("shell"));
        assert_eq!(client.shown(&id), ("shell".to_owned(), work));
    });
}
