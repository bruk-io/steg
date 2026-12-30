//! What the log holds of a real `steg server start`, ended in ways only a
//! process can be.

#![expect(clippy::unwrap_used, reason = "this whole file is a test")]

use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

#[path = "support/mod.rs"]
mod support;

use support::{StegServer, scoped_socket_path, state_home};

const BOUND: Duration = Duration::from_secs(10);

/// Kills and reaps the server if a test leaves it running.
struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Server {
    fn start(socket: &Path) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_steg"));
        command
            .args(["server", "start"])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .steg_server(socket)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Self(command.spawn().expect("steg spawns"))
    }

    fn ended(&mut self) -> ExitStatus {
        let mut status = None;
        wait_for("the server to end", || {
            status = self.0.try_wait().unwrap();
            status.is_some()
        });
        status.unwrap()
    }
}

/// Nothing tells another process of a change to a file or a socket, so this
/// looks again until `done` or the bound.
fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + BOUND;
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Everything in the logs of the server on `socket`.
fn log_of(socket: &Path) -> String {
    let Ok(entries) = std::fs::read_dir(state_home(socket).join("steg")) else {
        return String::new();
    };
    entries
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "log"))
        .map(|path| std::fs::read_to_string(path).unwrap())
        .collect()
}

fn server_stop(socket: &Path) {
    let status = Command::new(env!("CARGO_BIN_EXE_steg"))
        .args(["server", "stop"])
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .steg_server(socket)
        .stdin(Stdio::null())
        .status()
        .expect("steg runs");
    assert!(status.success(), "{status}");
}

#[test]
fn a_server_killed_outright_records_no_stop() {
    let (_dir, socket) = scoped_socket_path("s.sock");
    let mut server = Server::start(&socket);
    wait_for("the start record", || log_of(&socket).ends_with('\n'));

    server.0.kill().unwrap();
    server.ended();

    let log = log_of(&socket);
    assert_eq!(log.lines().count(), 1, "{log}");
    assert!(
        log.contains(&format!(" start pid={} ", server.0.id())),
        "{log}"
    );
}

/// The control for the test above: the same server, told to stop.
#[test]
fn a_server_told_to_stop_records_the_stop() {
    let (_dir, socket) = scoped_socket_path("s.sock");
    let mut server = Server::start(&socket);
    wait_for("the start record", || log_of(&socket).ends_with('\n'));

    server_stop(&socket);
    assert!(server.ended().success());

    let log = log_of(&socket);
    assert_eq!(log.lines().count(), 2, "{log}");
    assert!(log.ends_with(" stop reason=asked\n"), "{log}");
}

#[test]
fn a_server_whose_state_home_is_a_plain_file_starts_and_stops() {
    let (_dir, socket) = scoped_socket_path("s.sock");
    std::fs::write(state_home(&socket), "kept").unwrap();
    let mut server = Server::start(&socket);
    wait_for("the socket", || UnixStream::connect(&socket).is_ok());

    server_stop(&socket);

    assert!(server.ended().success());
    assert_eq!(
        std::fs::read_to_string(state_home(&socket)).unwrap(),
        "kept"
    );
}
