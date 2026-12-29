//! What the CLI is told about the build of the server it talks to, through the real binary.

use std::borrow::Cow;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use steg_sdk::{
    BUILD, BuildIdentity, ClientId, Connection, Decoder, Incoming, Kind, Response, WireRole,
    description,
};

#[path = "support/mod.rs"]
mod support;
use support::{StegServer, run_bounded, scoped_socket_path};

/// Runs the real binary against `socket` with a minimal, explicit environment: this process's
/// own environment is never handed to a child.
fn run_steg(args: &'static [&'static str], socket: &Path) -> Output {
    let socket = socket.to_path_buf();
    run_bounded("steg", Duration::from_secs(20), move || {
        Command::new(PathBuf::from(env!("CARGO_BIN_EXE_steg")))
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .steg_server(socket)
            .stdin(Stdio::null())
            .output()
            .expect("the real steg binary should run to completion")
    })
}

/// As [`run_steg`], with `input` on standard input.
fn run_steg_with_input(
    args: &'static [&'static str],
    socket: &Path,
    input: &'static str,
) -> Output {
    let socket = socket.to_path_buf();
    run_bounded("steg", Duration::from_secs(20), move || {
        let mut child = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_steg")))
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .steg_server(socket)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the real steg binary should spawn");
        child
            .stdin
            .take()
            .expect("piped")
            .write_all(input.as_bytes())
            .expect("writing its input");
        child
            .wait_with_output()
            .expect("the real steg binary should run to completion")
    })
}

/// R1: the server the test's binary starts and this test, which link the sdk built by the same
/// invocation of cargo, report one build.
#[test]
fn server_show_gives_the_build_this_binary_was_built_with() {
    let (_socket_dir, socket_path) = scoped_socket_path("s.sock");
    // Autostarts the on-demand server.
    let show = run_steg(&["server", "show", "--json"], &socket_path);
    let stop = run_steg(&["server", "stop"], &socket_path);
    assert_eq!(show.status.code(), Some(0), "{show:?}");
    assert_eq!(stop.status.code(), Some(0), "{stop:?}");

    let value: serde_json::Value =
        serde_json::from_slice(&show.stdout).expect("server show --json prints JSON");
    assert_eq!(
        value["build_commit"],
        serde_json::json!(steg_sdk::BUILD.commit)
    );
    assert_eq!(
        value["build_changed"],
        serde_json::json!(steg_sdk::BUILD.changed)
    );
    assert_eq!(
        value["build_time"],
        serde_json::json!(steg_sdk::BUILD.built)
    );
}

/// The methods a fake server has been asked for, in order.
type Asked = Arc<Mutex<Vec<String>>>;

/// A server whose hello says it is `build`. It answers every call, and after `event.watch`
/// sends one event.
fn fake_server(socket: &Path, build: Option<BuildIdentity>) -> Asked {
    let listener = UnixListener::bind(socket).expect("binding the fake server");
    let asked = Asked::default();
    let seen = Arc::clone(&asked);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let stream = stream.expect("accepting a client");
            let (build, seen) = (build.clone(), Arc::clone(&seen));
            std::thread::spawn(move || serve(stream, build.as_ref(), &seen));
        }
    });
    asked
}

fn serve(mut stream: UnixStream, build: Option<&BuildIdentity>, asked: &Asked) {
    let mut buf = [0_u8; 4096];
    let mut decoder = Decoder::new();
    let hello = loop {
        if let Some(frame) = decoder.next_frame().expect("a frame") {
            assert_eq!(frame.kind, Kind::Hello);
            break frame.payload;
        }
        let n = stream.read(&mut buf).expect("reading the hello");
        if n == 0 {
            return;
        }
        decoder.push(&buf[..n]);
    };
    let (_, bytes) =
        Connection::accept_or_refuse(&hello, "fake", "1.0", ClientId::from_raw(1), build);
    stream.write_all(&bytes).expect("answering the hello");

    // The client sends nothing more until it has that answer.
    let mut connection = Connection::new(WireRole::Server, description());
    loop {
        match connection.poll() {
            Some(Incoming::Request { id, request }) => {
                asked
                    .lock()
                    .expect("not poisoned")
                    .push(request.method.clone());
                let result = match request.method.as_str() {
                    "session.list" => json!([{ "id": "s1", "label": "one" }]),
                    "event.watch" => json!({ "sessions": [] }),
                    _ => Value::Null,
                };
                let mut bytes = Connection::reply(id, Response::Ok(result));
                if request.method == "event.watch" {
                    bytes.extend(Connection::emit_event("pane.bell", json!({ "pane": "p1" })));
                }
                if stream.write_all(&bytes).is_err() {
                    return;
                }
            }
            Some(_) => {}
            None => match stream.read(&mut buf) {
                Ok(0) | Err(_) => return,
                Ok(n) => connection.receive(&buf[..n]),
            },
        }
    }
}

/// A build of another commit, `later` or earlier than this one by a second.
fn another_build(later: bool) -> BuildIdentity {
    BuildIdentity {
        commit: Cow::Borrowed("another"),
        changed: false,
        built: if later {
            BUILD.built + 1000
        } else {
            BUILD.built - 1000
        },
    }
}

/// Every way of connecting: a plain command, `--json`, `-q`, a watch, `api call` and
/// `server start` with a server already there.
const COMMANDS: &[&[&str]] = &[
    &["session", "list"],
    &["session", "list", "--json"],
    &["session", "list", "-q"],
    &["event", "watch", "--all", "--timeout", "1"],
    &["api", "call", "session.list"],
    &["server", "start"],
];

/// What `args` does against a fake server of `build`.
fn against(args: &'static [&'static str], build: Option<BuildIdentity>) -> Output {
    let (_socket_dir, socket) = scoped_socket_path("f.sock");
    let asked = fake_server(&socket, build);
    let output = if args.first() == Some(&"api") {
        run_steg_with_input(args, &socket, "{}")
    } else {
        run_steg(args, &socket)
    };
    let asked = asked.lock().expect("not poisoned");
    assert!(!asked.is_empty(), "{args:?} asked nothing: {output:?}");
    assert!(
        !asked.iter().any(|method| method == "server.stop"),
        "{args:?} asked the server to stop: {asked:?}"
    );
    output
}

/// The one line `args` adds to standard error against a server of `build`, with standard
/// output and exit status as they are against a server of this build.
fn notice(args: &'static [&'static str], build: Option<BuildIdentity>) -> String {
    let same = against(args, Some(BUILD));
    let other = against(args, build);
    assert_eq!(other.stdout, same.stdout, "{args:?}");
    assert_eq!(other.status.code(), same.status.code(), "{args:?}");
    let other = String::from_utf8(other.stderr).expect("UTF-8");
    let same = String::from_utf8(same.stderr).expect("UTF-8");
    let added = other
        .strip_suffix(&same)
        .unwrap_or_else(|| panic!("{args:?}: {other:?} does not end with {same:?}"));
    assert_eq!(added.lines().count(), 1, "{args:?}: {added:?}");
    added.to_owned()
}

/// R4, R8 and R13.
#[test]
fn an_older_server_is_told_of_in_one_line_on_standard_error() {
    for args in COMMANDS {
        for build in [Some(another_build(false)), None] {
            let line = notice(args, build);
            assert!(line.contains("server is an older build"), "{line}");
            assert!(line.contains("`steg server stop`"), "{line}");
            assert!(!line.contains("--force"), "{line}");
            assert!(
                line.contains("every session, tab, split and running program ends"),
                "{line}"
            );
        }
    }
}

/// R5 and R8.
#[test]
fn a_newer_server_is_told_of_with_no_restart_named() {
    for args in COMMANDS {
        let line = notice(args, Some(another_build(true)));
        assert_eq!(
            line,
            "steg: this steg is an older build than the running server\n"
        );
    }
}

/// The negative control: of this build, nothing is said.
#[test]
fn a_server_of_the_same_build_is_not_told_of() {
    for args in COMMANDS {
        let output = against(args, Some(BUILD));
        let stderr = String::from_utf8(output.stderr).expect("UTF-8");
        assert!(!stderr.contains("older build"), "{args:?}: {stderr}");
        if args.first() != Some(&"event") {
            assert_eq!(stderr, "", "{args:?}");
            assert_eq!(output.status.code(), Some(0), "{args:?}");
        }
    }
}
