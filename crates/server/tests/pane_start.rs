//! `pane.start` against a real server and real programs (`a-window-to-work-in` R50, R52): a
//! pane whose program has ended runs it again. What the terminal is like afterwards is proven
//! in the kernel, beside `Terminal::start_again`.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see routing.rs's own comment"
)]

use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use steg_sdk::{
    ApiError, ClientKind, Connection, ErrorCode, Incoming, PaneAttached, Response, ScreenUpdate,
    Status, TreeEvent, WireRole, description, parse_server_hello,
};
use steg_server::{LoginShell, ServerConfig, Stopper, serve};

#[path = "support/mod.rs"]
mod support;
use support::{ScopedTempDir, run_bounded, scoped_socket_path};

const BOUND: Duration = Duration::from_secs(20);

/// A server, and a folder for a test's programs to run in.
struct Server {
    folder: ScopedTempDir,
    socket: PathBuf,
    stop: Stopper,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    fn new() -> Self {
        let (folder, socket) = scoped_socket_path("s.sock");
        let config = ServerConfig {
            socket_path: Some(socket.clone()),
            login: LoginShell {
                argv0: "/bin/sh".to_string(),
                home: "/tmp".to_string(),
                user: None,
                base_env: vec![("PATH".into(), "/usr/bin:/bin".into())],
            },
            ..ServerConfig::default()
        };
        let stop = Stopper::new();
        let stopper = stop.clone();
        let thread = std::thread::spawn(move || {
            let _ = serve(&config, &stopper, None);
        });
        let deadline = Instant::now() + BOUND;
        while UnixStream::connect(&socket).is_err() {
            assert!(Instant::now() < deadline, "the server never answered");
            std::thread::sleep(Duration::from_millis(5));
        }
        Self {
            folder,
            socket,
            stop,
            thread: Some(thread),
        }
    }

    /// A folder of its own, by its real path, which is how `pwd` gives it.
    fn folder(&self) -> PathBuf {
        let folder = self.socket.parent().unwrap().join("work");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::canonicalize(folder).unwrap()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = &self.folder;
        self.stop.stop();
        let thread = self.thread.take().unwrap();
        if !std::thread::panicking() {
            run_bounded("the server to stop", BOUND * 2, move || {
                thread.join().unwrap();
            });
        }
    }
}

struct Client {
    stream: UnixStream,
    connection: Connection,
}

impl Client {
    fn new(server: &Server) -> Self {
        let mut stream = UnixStream::connect(&server.socket).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        stream
            .write_all(&Connection::send_hello("test", ClientKind::Cli, None))
            .unwrap();
        let mut client = Self {
            stream,
            connection: Connection::new(WireRole::Client, description()),
        };
        client.read_until("the hello", |incoming| {
            let Incoming::Hello(hello) = incoming else {
                return None;
            };
            Some(parse_server_hello(&hello).unwrap())
        });
        client
    }

    fn read_until<T>(&mut self, what: &str, mut wanted: impl FnMut(Incoming) -> Option<T>) -> T {
        let deadline = Instant::now() + BOUND;
        loop {
            while let Some(incoming) = self.connection.poll() {
                if let Some(found) = wanted(incoming) {
                    return found;
                }
            }
            assert!(Instant::now() < deadline, "no sign of {what}");
            let mut buf = [0_u8; 65536];
            match self.stream.read(&mut buf) {
                Ok(0) => panic!("the server closed the connection before {what}"),
                Ok(n) => self.connection.receive(&buf[..n]),
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                Err(error) => panic!("read failed: {error}"),
            }
        }
    }

    fn call(&mut self, method: &str, params: Value) -> Result<Value, ApiError> {
        let Value::Object(params) = params else {
            panic!("{params}")
        };
        let (call, bytes) = self.connection.call(method, params).expect("a valid call");
        self.stream.write_all(&bytes).unwrap();
        let response = self.read_until(method, |incoming| {
            let Incoming::Reply { id, response } = incoming else {
                return None;
            };
            (id == call).then_some(response)
        });
        match response {
            Response::Ok(value) => Ok(value),
            Response::Error(error) => Err(error),
        }
    }

    /// Runs `program` in a new session, and gives the path of its pane.
    fn run(&mut self, program: &Value, folder: &Path) -> String {
        let params = json!({"program": program, "cwd": folder});
        let session = self.call("session.new", params).unwrap();
        let tab = format!("{}:1", session["id"].as_str().unwrap());
        let panes = self.call("pane.list", json!({"target": tab})).unwrap();
        format!("{tab}.{}", panes[0]["id"].as_str().unwrap())
    }

    fn start(&mut self, pane: &str) -> Result<Value, ApiError> {
        self.call("pane.start", json!({"target": pane}))
    }

    fn start_after(&mut self, pane: &str, run: i64) -> Result<Value, ApiError> {
        self.call("pane.start", json!({"target": pane, "run": run}))
    }

    fn wait_for_the_end(&mut self, pane: &str) -> i64 {
        let params = json!({"target": pane, "for": "exit", "timeout": BOUND.as_secs()});
        let ended = self.call("pane.wait", params).unwrap();
        ended["exit_code"].as_i64().unwrap()
    }

    fn show(&mut self, pane: &str) -> Value {
        self.call("pane.show", json!({"target": pane})).unwrap()
    }

    /// Everything the pane is keeping, a line for each row.
    fn output(&mut self, pane: &str) -> Vec<String> {
        let params = json!({"target": pane, "scrollback": true});
        let text = self.call("pane.capture", params).unwrap();
        let text = text.as_str().unwrap().trim_end();
        text.lines().map(|line| line.trim_end().into()).collect()
    }

    fn wait_for_output(&mut self, pane: &str, wanted: &str) {
        let deadline = Instant::now() + BOUND;
        while !self.output(pane).iter().any(|line| line == wanted) {
            assert!(Instant::now() < deadline, "{wanted:?} was never printed");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn attach(&mut self, pane: &str) -> PaneAttached {
        let attached = self.call("pane.attach", json!({"target": pane})).unwrap();
        let attached: PaneAttached = serde_json::from_value(attached).unwrap();
        self.connection.open_stream(attached.stream);
        attached
    }

    fn watch(&mut self) {
        self.call("event.watch", json!({"all": true})).unwrap();
    }

    fn event(&mut self, what: &str, mut wanted: impl FnMut(&TreeEvent) -> bool) {
        self.read_until(what, |incoming| {
            let Incoming::Event { name, body } = incoming else {
                return None;
            };
            wanted(&TreeEvent::parse(&name, body).unwrap()).then_some(())
        });
    }
}

fn sh(script: &str) -> Value {
    json!(["sh", "-c", script])
}

fn touch(path: PathBuf) {
    std::fs::write(path, "").unwrap();
}

fn assert_ended_with(client: &mut Client, pane: &str, output: &[&str]) {
    assert_eq!(client.show(pane)["exit_code"], 0);
    assert_eq!(client.output(pane), output);
    assert_eq!(client.attach(pane).run, Some(1));
}

#[test]
fn a_second_run_is_under_the_first_and_starts_where_the_first_was_started() {
    let server = Server::new();
    let folder = server.folder();
    let (mut client, mut watcher) = (Client::new(&server), Client::new(&server));
    watcher.watch();
    // The first run says it has gone elsewhere, and does not end its last line.
    let pane = client.run(
        &sh("pwd; if [ ! -e go ]; then \
             printf '\\033]2;busy\\033\\\\\\033]7;file:///usr\\033\\\\'; \
             while [ ! -e go ]; do sleep 0.02; done; fi; printf end"),
        &folder,
    );
    watcher.event(
        "the title",
        |event| matches!(event, TreeEvent::PaneTitleChanged { title, .. } if title == "busy"),
    );
    watcher.event(
        "the folder",
        |event| matches!(event, TreeEvent::PaneCwdChanged { cwd, .. } if cwd == "/usr"),
    );
    touch(folder.join("go"));
    client.wait_for_the_end(&pane);
    assert_eq!(client.show(&pane)["cwd"], "/usr");
    assert_eq!(client.show(&pane)["title"], "busy");

    assert_eq!(client.start(&pane).unwrap(), Value::Null);
    let started_in = folder.to_str().unwrap();
    watcher.event("the status", |event| {
        matches!(
            event,
            TreeEvent::PaneStatusChanged {
                status: Some(Status::Running),
                ..
            }
        )
    });
    watcher.event(
        "the title to go",
        |event| matches!(event, TreeEvent::PaneTitleChanged { title, .. } if title != "busy"),
    );
    watcher.event(
        "the folder to go",
        |event| matches!(event, TreeEvent::PaneCwdChanged { cwd, .. } if cwd == started_in),
    );
    client.wait_for_the_end(&pane);
    assert_eq!(client.show(&pane)["cwd"], started_in);
    assert_ne!(client.show(&pane)["title"], "busy");
    let printed: String = client.output(&pane).join("\n");
    // The folder's path may be longer than a row.
    assert_eq!(
        printed.replace('\n', ""),
        format!("{started_in}end{started_in}end")
    );
    assert!(printed.contains("end\n"), "{printed}");
}

#[test]
fn a_new_run_is_told_its_terminals_own_size_with_no_window_left() {
    let server = Server::new();
    let mut client = Client::new(&server);
    let pane = client.run(
        &sh("[ -e go ] || { echo ready; while [ ! -e go ]; do sleep 0.02; done; }; stty size"),
        &server.folder(),
    );
    client.wait_for_output(&pane, "ready");
    let mut window = Client::new(&server);
    window.attach(&pane);
    let size = json!({"target": pane, "columns": 101, "rows": 31});
    window.call("pane.declare-size", size).unwrap();
    touch(server.folder().join("go"));
    client.wait_for_the_end(&pane);
    drop(window);
    // Once the window's size has gone from the tree, only the terminal has it.
    let deadline = Instant::now() + BOUND;
    while !client.show(&pane)["size"].is_null() {
        assert!(Instant::now() < deadline, "the window never went");
        std::thread::sleep(Duration::from_millis(5));
    }

    client.start(&pane).unwrap();
    client.wait_for_the_end(&pane);
    assert_eq!(client.output(&pane), ["ready", "31 101", "31 101"]);
}

#[test]
fn a_program_that_ends_at_once_has_ended_every_time() {
    let server = Server::new();
    let mut client = Client::new(&server);
    let pane = client.run(&json!(["true"]), &server.folder());
    for run in 1..=50 {
        assert_eq!(client.wait_for_the_end(&pane), 0);
        let attached = client.attach(&pane);
        assert_eq!(attached.run, Some(run));
        client.read_until("the end on the stream", |incoming| {
            let Incoming::StreamControl { stream, payload } = incoming else {
                return None;
            };
            let ended = matches!(
                serde_json::from_slice(&payload).unwrap(),
                ScreenUpdate::Ended { .. }
            );
            (stream == attached.stream && ended).then_some(())
        });
        client.start_after(&pane, run.try_into().unwrap()).unwrap();
    }
}

#[test]
fn two_requests_for_one_ending_run_it_once() {
    let server = Server::new();
    let folder = server.folder();
    let (mut client, mut other) = (Client::new(&server), Client::new(&server));
    let pane = client.run(
        &sh(
            "echo run >> runs; [ $(wc -l < runs) -eq 1 ] || while [ ! -e go ]; do sleep 0.02; done",
        ),
        &folder,
    );
    client.wait_for_the_end(&pane);

    client.start_after(&pane, 1).unwrap();
    let while_it_runs = other.start_after(&pane, 1).unwrap_err();
    assert_eq!(while_it_runs.code, ErrorCode::ProgramRunning);
    assert!(while_it_runs.message.contains("still running"));
    let unnamed = other.start(&pane).unwrap_err();
    assert_eq!(unnamed.code, ErrorCode::ProgramRunning);

    touch(folder.join("go"));
    client.wait_for_the_end(&pane);
    let after_it = other.start_after(&pane, 1).unwrap_err();
    assert_eq!(after_it.code, ErrorCode::ProgramRunning);
    assert!(after_it.message.contains("not its latest run"));
    assert_eq!(client.show(&pane)["exit_code"], 0);
    let runs = std::fs::read_to_string(folder.join("runs")).unwrap();
    assert_eq!(runs.lines().count(), 2);

    // The ending there is now can be named.
    other.start_after(&pane, 2).unwrap();
    client.wait_for_the_end(&pane);
    assert_eq!(client.attach(&pane).run, Some(3));
}

#[test]
fn with_its_directory_gone_the_pane_stays_as_it_was() {
    let server = Server::new();
    let folder = server.folder();
    let mut client = Client::new(&server);
    let pane = client.run(&sh("echo out"), &folder);
    client.wait_for_the_end(&pane);
    std::fs::remove_dir_all(&folder).unwrap();

    let refused = client.start(&pane).unwrap_err();
    assert_eq!(refused.code, ErrorCode::ProgramFailed);
    assert_ended_with(&mut client, &pane, &["out"]);
}

#[test]
fn with_its_program_gone_the_pane_stays_as_it_was() {
    let server = Server::new();
    let folder = server.folder();
    let program = folder.join("program");
    std::os::unix::fs::symlink("/bin/echo", &program).unwrap();
    let mut client = Client::new(&server);
    let pane = client.run(&json!([program, "out"]), &folder);
    client.wait_for_the_end(&pane);
    std::fs::remove_file(&program).unwrap();

    let refused = client.start(&pane).unwrap_err();
    assert_eq!(refused.code, ErrorCode::ProgramFailed);
    assert_ended_with(&mut client, &pane, &["out"]);

    // And it can be run once the program is back.
    std::os::unix::fs::symlink("/bin/echo", &program).unwrap();
    client.start(&pane).unwrap();
    client.wait_for_the_end(&pane);
    assert_eq!(client.output(&pane), ["out", "out"]);
}

#[test]
fn a_shells_pane_is_refused_and_so_is_a_number_no_run_has() {
    let server = Server::new();
    let mut client = Client::new(&server);
    let shell = client.call("session.new", json!({})).unwrap();
    let shell = format!("{}:1.1", shell["id"].as_str().unwrap());
    let refused = client.start(&shell).unwrap_err();
    assert_eq!(refused.code, ErrorCode::ProgramRunning);

    let pane = client.run(&json!(["true"]), &server.folder());
    client.wait_for_the_end(&pane);
    for run in [0, -1] {
        let refused = client.start_after(&pane, run).unwrap_err();
        assert_eq!(refused.code, ErrorCode::BadRequest, "{run}");
    }
    let refused = client.start_after(&pane, 2).unwrap_err();
    assert_eq!(refused.code, ErrorCode::ProgramRunning);
}

#[test]
fn a_program_that_died_on_the_alternate_screen_leaves_nothing_of_it_to_the_next_run() {
    let server = Server::new();
    let mut client = Client::new(&server);
    let pane = client.run(
        &sh("echo out; [ -e again ] || { touch again; \
             printf '\\033[?1049h\\033[?1000h\\033[?25ldrawn'; exit 3; }"),
        &server.folder(),
    );
    assert_eq!(client.wait_for_the_end(&pane), 3);
    let before = client.attach(&pane).snapshot;
    assert!(before.alternate_screen && before.mouse.is_some() && !before.cursor.visible);

    client.start(&pane).unwrap();
    assert_eq!(client.wait_for_the_end(&pane), 0);
    let after = client.attach(&pane).snapshot;
    assert!(!after.alternate_screen && after.mouse.is_none() && after.cursor.visible);
    assert_eq!(client.output(&pane), ["out", "out"]);
}

#[test]
fn what_is_typed_reaches_the_new_run() {
    let server = Server::new();
    let mut client = Client::new(&server);
    let pane = client.run(&sh("read line; echo got $line"), &server.folder());
    for line in ["one", "two"] {
        let text = format!("{line}\n");
        client
            .call("pane.send", json!({"target": pane, "text": text}))
            .unwrap();
        client.wait_for_the_end(&pane);
        client.wait_for_output(&pane, &format!("got {line}"));
        client.start(&pane).unwrap();
    }
    client
        .call("pane.close", json!({"target": pane, "force": true}))
        .unwrap();
}

/// R83, and doc-14, Status: `pane.unset` with `status` ends a finished or failed status, says so
/// once, and leaves everything else, a running status among it.
#[test]
fn a_status_can_be_dismissed_once_its_program_has_ended() {
    let server = Server::new();
    let mut client = Client::new(&server);
    let mut watcher = Client::new(&server);
    watcher.watch();
    let gate = server.folder().join("go");
    let script = format!(
        "until [ -e {} ]; do sleep 0.01; done; exit 3",
        gate.display()
    );
    let pane = client.run(&sh(&script), &server.folder());

    let dismiss = json!({"target": pane, "status": true});
    client.call("pane.unset", dismiss.clone()).unwrap();
    assert_eq!(client.show(&pane)["status"], json!("running"));

    touch(gate);
    assert_eq!(client.wait_for_the_end(&pane), 3);
    let failed = json!({"failed": {"exit_code": 3}});
    assert_eq!(client.show(&pane)["status"], failed);
    let keep = json!({"target": pane, "status": false});
    client.call("pane.unset", keep).unwrap();
    client.call("pane.unset", json!({"target": pane})).unwrap();
    assert_eq!(client.show(&pane)["status"], failed);

    client.call("pane.unset", dismiss.clone()).unwrap();
    let shown = client.show(&pane);
    assert_eq!(shown["status"], Value::Null);
    assert_eq!(shown["exit_code"], json!(3), "how it ended is kept");
    client.call("pane.unset", dismiss).unwrap();

    // Closing it is the last thing told, so every status event is before it.
    client.call("pane.close", json!({"target": pane})).unwrap();
    let mut told = Vec::new();
    watcher.event("the close", |event| {
        if let TreeEvent::PaneStatusChanged { status, .. } = event {
            told.push(*status);
        }
        matches!(event, TreeEvent::PaneClosed { .. })
    });
    assert_eq!(
        told.iter().filter(|status| status.is_none()).count(),
        1,
        "{told:?}"
    );
}
