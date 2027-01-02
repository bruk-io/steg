//! Who is sent the text a program copies with OSC 52, over a real socket: a real program on a
//! real pseudo-terminal waits for input, then copies, so the client is attached first.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see routing.rs's own comment"
)]

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use steg_sdk::{
    ClientKind, Connection, Incoming, PaneAttached, Response, ScreenUpdate, TreeEvent,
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

/// How long the echo of typed input may take while a program floods.
const ECHO_BOUND: Duration = Duration::from_secs(10);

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
    exited: usize,
    titles: Vec<String>,
    /// Everything the attached pane's screen updates have drawn, as text.
    drawn: String,
}

impl Client {
    fn connect(socket: &Path) -> Self {
        let mut stream = UnixStream::connect(socket).unwrap();
        stream.set_read_timeout(Some(BOUND)).unwrap();
        stream
            .write_all(&Connection::send_hello(
                "program-copy",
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
            exited: 0,
            titles: Vec::new(),
            drawn: String::new(),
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
            } else if let TreeEvent::PaneExited { .. } = event {
                self.exited += 1;
            } else if let TreeEvent::PaneTitleChanged { title, .. } = event {
                self.titles.push(title);
            }
        } else if let Incoming::StreamControl { payload, .. } = incoming {
            let update: ScreenUpdate = serde_json::from_slice(payload).unwrap();
            let rows = match update {
                ScreenUpdate::Full { screen, .. } => screen.rows,
                ScreenUpdate::Delta { rows, .. } => rows.into_iter().map(|(_, row)| row).collect(),
                ScreenUpdate::Unchanged | ScreenUpdate::Ended { .. } => Vec::new(),
            };
            for row in rows {
                self.drawn.extend(row.iter().map(|run| run.text.as_str()));
                self.drawn.push('\n');
            }
        }
    }

    fn until(&mut self, what: &str, bound: Duration, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + bound;
        while !done(self) {
            assert!(
                self.next(deadline).is_some(),
                "timed out waiting for {what}"
            );
        }
    }

    /// Reads everything that arrives within [`QUIET`].
    fn settle(&mut self) {
        let deadline = Instant::now() + QUIET;
        while self.next(deadline).is_some() {}
    }

    fn reply(&mut self, id: u64, bytes: &[u8]) -> Value {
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
                match response {
                    Response::Ok(value) => return value,
                    Response::Error(error) => panic!("{error:?}"),
                }
            }
        }
    }

    fn call(&mut self, method: &str, params: &Value) -> Value {
        let params = params.as_object().unwrap().clone();
        let (id, bytes) = self.connection.call(method, params).expect("a valid call");
        self.reply(id, &bytes)
    }

    fn watch(&mut self) {
        let (id, bytes) = self.connection.watch(None, None, true).unwrap();
        self.reply(id, &bytes);
    }

    /// Views `pane`, and so its session.
    fn attach(&mut self, pane: &str) -> u32 {
        let value = self.call("pane.attach", &json!({ "target": pane }));
        let attached: PaneAttached = serde_json::from_value(value).unwrap();
        self.connection.open_stream(attached.stream);
        attached.stream
    }

    fn type_in(&mut self, stream: u32, text: &str) {
        let frame = self
            .connection
            .send_data(stream, text.as_bytes())
            .expect("an open stream");
        self.stream.write_all(&frame).unwrap();
    }

    /// A new session running `script`: its id, its tab's and its pane as a target.
    fn session(&mut self, script: &str) -> (String, String, String) {
        let made = self.call("session.new", &json!({ "program": ["sh", "-c", script] }));
        let session = made["id"].as_str().unwrap().to_string();
        let tabs = self.call("tab.list", &json!({ "target": session }));
        let tab = tabs[0]["id"].as_str().unwrap().to_string();
        let pane = self.only_pane(&session, &tab);
        (session, tab, pane)
    }

    fn only_pane(&mut self, session: &str, tab: &str) -> String {
        let panes = self.call(
            "pane.list",
            &json!({ "target": format!("{session}:{tab}") }),
        );
        let pane = panes[0]["id"].as_str().unwrap();
        format!("{session}:{tab}.{pane}")
    }

    /// Lets the program waiting for a line in `pane` go on.
    fn go(&mut self, pane: &str) {
        self.call("pane.send", &json!({ "target": pane, "text": "\r" }));
    }
}

/// The shell command that asks for `text` to be copied.
fn copy(text: &str) -> String {
    format!("printf '\\033]52;c;%s\\a' \"$(printf '%s' '{text}' | base64)\"")
}

/// Waits for a line, copies `text` and ends.
fn copy_once(text: &str) -> String {
    format!("read go; {}", copy(text))
}

#[test]
fn a_viewer_is_sent_copies_from_any_pane_of_its_session_and_no_other() {
    let server = Server::start();
    let mut driver = Client::connect(&server.socket);
    let (session, _tab, shown) = driver.session("exec sleep 100");
    let split = driver.call(
        "pane.split",
        &json!({ "target": shown, "direction": "right",
                 "program": ["sh", "-c", copy_once("not current")] }),
    );
    let (tab_and, _) = shown.rsplit_once('.').unwrap();
    let not_current = format!("{tab_and}.{}", split["id"].as_str().unwrap());
    driver.call("pane.focus", &json!({ "target": shown }));
    let made = driver.call(
        "tab.new",
        &json!({ "target": session, "program": ["sh", "-c", copy_once("another tab")] }),
    );
    let other_tab = driver.only_pane(&session, made["id"].as_str().unwrap());
    let (_, _, elsewhere) = driver.session(&copy_once("another session"));

    let mut viewer = Client::connect(&server.socket);
    viewer.watch();
    viewer.attach(&shown);

    driver.go(&elsewhere);
    // The pane's worker reports the copy before the exit, so the copy has been dealt with.
    viewer.until("the other session's exit", BOUND, |c| c.exited == 1);
    viewer.settle();
    assert_eq!(viewer.copies, Vec::<String>::new());

    driver.go(&not_current);
    viewer.until("the first copy", BOUND, |c| c.copies.len() == 1);
    driver.go(&other_tab);
    viewer.until("the second copy", BOUND, |c| c.copies.len() == 2);
    assert_eq!(viewer.copies, ["not current", "another tab"]);

    server.stop();
}

#[test]
fn a_copy_with_no_client_attached_is_sent_to_none_then_or_later() {
    let server = Server::start();
    let mut watcher = Client::connect(&server.socket);
    watcher.watch();
    let (_, _, pane) = watcher.session(&copy_once("nobody is looking"));

    watcher.go(&pane);
    watcher.until("the program to end", BOUND, |c| c.exited == 1);
    watcher.settle();
    watcher.attach(&pane);
    watcher.settle();

    assert_eq!(watcher.copies, Vec::<String>::new());
    server.stop();
}

/// Waits for a line, then copies `count` control characters, and says so in its title.
fn copy_controls(count: usize) -> String {
    format!(
        "read go; printf '\\033]52;c;'; head -c {count} /dev/zero | tr '\\0' '\\001' \
         | base64 | tr -d '\\n'; printf '\\a\\033]2;copied\\a'; read go; {}; exec sleep 100",
        copy("after")
    )
}

#[test]
fn a_mebibyte_of_control_characters_arrives_byte_for_byte() {
    let server = Server::start();
    let mut viewer = Client::connect(&server.socket);
    viewer.watch();
    let (_, _, pane) = viewer.session(&copy_controls(1 << 20));
    viewer.attach(&pane);

    viewer.go(&pane);
    viewer.until("the copy", BOUND, |c| !c.copies.is_empty());

    assert_eq!(viewer.copies[0].len(), 1 << 20);
    assert!(viewer.copies[0].bytes().all(|byte| byte == 1));
    server.stop();
}

#[test]
fn a_copy_too_large_for_a_frame_is_not_sent_and_changes_nothing() {
    let server = Server::start();
    let mut viewer = Client::connect(&server.socket);
    viewer.watch();
    // Six bytes each as JSON writes them: half as much again as a frame holds.
    let (_, _, pane) = viewer.session(&copy_controls(2 << 20));
    viewer.attach(&pane);

    viewer.go(&pane);
    // The title is reported after the copy, by the same thread.
    viewer.until("the title", BOUND, |c| {
        c.titles.iter().any(|t| t == "copied")
    });
    viewer.go(&pane);
    viewer.until("the next copy", BOUND, |c| !c.copies.is_empty());

    assert_eq!(viewer.copies, ["after"]);
    server.stop();
}

#[test]
fn a_client_that_does_not_read_a_flood_stays_connected_and_gets_the_last_copy() {
    let server = Server::start();
    let done = server.socket.with_file_name("flooded");
    assert!(
        Command::new("mkfifo")
            .arg(&done)
            .status()
            .unwrap()
            .success()
    );
    let mut viewer = Client::connect(&server.socket);
    viewer.watch();
    let script = format!(
        "read go; text=$(head -c 3000 /dev/zero | tr '\\0' 'a' | base64 | tr -d '\\n'); i=0; \
         while [ $i -lt 3000 ]; do printf '\\033]52;c;%s\\a' \"$text\"; i=$((i+1)); done; \
         {}; echo > '{}'; read typed; echo \"heard-$typed\"; exec sleep 100",
        copy("the last"),
        done.display()
    );
    let (_, _, pane) = viewer.session(&script);
    let stream = viewer.attach(&pane);

    viewer.type_in(stream, "\r");
    // Nothing is read until the program has made every copy.
    run_bounded("the flood to end", BOUND, move || {
        std::fs::read(done).unwrap()
    });
    viewer.until("the last copy", BOUND, |c| {
        c.copies.last().is_some_and(|text| text == "the last")
    });
    viewer.type_in(stream, "typed\r");
    viewer.until("the echo", ECHO_BOUND, |c| c.drawn.contains("heard-typed"));

    server.stop();
}

#[test]
fn a_client_reading_a_flood_still_hears_what_it_types() {
    let server = Server::start();
    let mut viewer = Client::connect(&server.socket);
    viewer.watch();
    // One writer for both, so that the echo never lands inside a copy's sequence.
    let script = r#"read go; stty -icanon -echo min 1; exec perl -e '
        $| = 1;
        my $copy = "\e]52;c;" . ("eHl6" x 4000) . "\a";
        while (1) {
            print $copy;
            my $ready = "";
            vec($ready, 0, 1) = 1;
            if (select($ready, undef, undef, 0) > 0) {
                sysread(STDIN, my $in, 100) or exit;
                print "heard-$in\r\n";
            }
        }'"#;
    let (_, _, pane) = viewer.session(script);
    let stream = viewer.attach(&pane);

    viewer.type_in(stream, "\r");
    viewer.until("the flood", BOUND, |c| c.copies.len() >= 20);
    viewer.type_in(stream, "typed");
    viewer.until("the echo", ECHO_BOUND, |c| c.drawn.contains("heard-typed"));
    // And the flood was still going.
    let before = viewer.copies.len();
    viewer.until("more copies", BOUND, |c| c.copies.len() > before);

    server.stop();
}
