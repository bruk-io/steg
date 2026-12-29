//! What carries over from one server to the next on a socket
//! (`restore-layout-after-restart`), through the real `steg` binary: no
//! identifier is used twice.

use std::collections::HashSet;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

#[path = "support/mod.rs"]
mod support;

use support::{ScopedTempDir, StegServer, state_home};

fn steg_binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_steg"))
}

fn steg(args: &[&str], socket: &Path) -> Output {
    Command::new(steg_binary())
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .steg_server(socket)
        .output()
        .expect("the real steg binary should run to completion")
}

fn json(output: &Output) -> serde_json::Value {
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("a JSON reply on stdout")
}

/// Makes a session on whatever server `run` reaches, and gives the
/// identifiers of it, its tab and its pane.
fn mint(run: &dyn Fn(&[&str]) -> Output) -> [String; 3] {
    let id = |value: &serde_json::Value| value["id"].as_str().expect("an id").to_owned();
    let session = id(&json(&run(&["session", "new", "--json"])));
    let tab = id(&json(&run(&["tab", "list", &session, "--json"]))[0]);
    let pane = id(&json(&run(&[
        "pane",
        "list",
        &format!("{session}:{tab}"),
        "--json",
    ]))[0]);
    [session, tab, pane]
}

/// Stops the server and waits for its socket to go, which is the last thing
/// it does before giving up its lock.
fn stop(run: &dyn Fn(&[&str]) -> Output, socket: &Path) {
    let stopped = run(&["server", "stop", "--force"]);
    assert_eq!(
        stopped.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&stopped.stderr)
    );
    let deadline = Instant::now() + Duration::from_secs(30);
    while socket.exists() {
        assert!(Instant::now() < deadline, "the server never stopped");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Kills, on drop, whatever holds the arbiter lock of this socket.
struct ServerAtSocket(PathBuf);

impl Drop for ServerAtSocket {
    fn drop(&mut self) {
        let mut lock_path = self.0.as_os_str().to_owned();
        lock_path.push(".lock");
        let Ok(output) = Command::new("lsof").arg("-t").arg(&lock_path).output() else {
            return;
        };
        let text = String::from_utf8_lossy(&output.stdout);
        for pid in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
            let _ = Command::new("kill").args(["-9", pid]).status();
        }
    }
}

/// The names in the state folder of the server on `socket`, in order.
fn state_files(socket: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(state_home(socket).join("steg"))
        .expect("the server should have made its state folder")
        .map(|entry| {
            entry
                .expect("a readable entry")
                .file_name()
                .into_string()
                .expect("a UTF-8 name")
        })
        .collect();
    names.sort();
    names
}

fn mode(path: &Path) -> u32 {
    std::fs::symlink_metadata(path)
        .expect("the file is there")
        .mode()
        & 0o7777
}

fn two_servers_in_a_row_share_no_identifier(remove_the_mark: bool) {
    let dir = ScopedTempDir::new();
    let socket = dir.path("s.sock");
    let _server = ServerAtSocket(socket.clone());
    assert_no_identifier_is_shared(&socket, &|args| steg(args, &socket), &|| {
        if remove_the_mark {
            std::fs::remove_dir_all(state_home(&socket)).expect("the mark was written");
        }
    });
}

/// Mints on one server, stops it, calls `between`, mints on the next, and
/// holds an identifier from the first against it.
fn assert_no_identifier_is_shared(
    socket: &Path,
    run: &dyn Fn(&[&str]) -> Output,
    between: &dyn Fn(),
) {
    let first = mint(run);
    stop(run, socket);
    between();
    let second = mint(run);

    let all: HashSet<&String> = first.iter().chain(&second).collect();
    assert_eq!(all.len(), 6, "first {first:?}, second {second:?}");

    let held = run(&["pane", "show", &format!("@{}", first[2])]);
    assert_eq!(
        held.status.code(),
        Some(3),
        "stderr: {}",
        String::from_utf8_lossy(&held.stderr)
    );
}

#[test]
fn a_restarted_server_uses_no_identifier_again() {
    two_servers_in_a_row_share_no_identifier(false);
}

#[test]
fn a_restarted_server_with_no_mark_uses_no_identifier_again() {
    two_servers_in_a_row_share_no_identifier(true);
}

/// With neither variable there is no folder to keep a mark in, and the clock
/// alone keeps the two servers apart.
#[test]
fn a_restarted_server_with_no_state_folder_uses_no_identifier_again() {
    let dir = ScopedTempDir::new();
    let socket = dir.path("s.sock");
    let _server = ServerAtSocket(socket.clone());

    assert_no_identifier_is_shared(
        &socket,
        &|args| {
            Command::new(steg_binary())
                .args(args)
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .env("STEG_SERVER", &socket)
                .output()
                .expect("the real steg binary should run to completion")
        },
        &|| {},
    );
}

#[test]
fn two_sockets_have_two_mark_files_that_only_their_owner_can_read() {
    let dir = ScopedTempDir::new();
    let one = dir.path("one.sock");
    let two = dir.path("two.sock");
    let _one = ServerAtSocket(one.clone());
    let _two = ServerAtSocket(two.clone());

    mint(&|args| steg(args, &one));
    mint(&|args| steg(args, &two));

    let names = state_files(&one);
    assert_eq!(names.len(), 2, "{names:?}");
    let folder = state_home(&one).join("steg");
    assert_eq!(mode(&folder), 0o700);
    for name in &names {
        assert!(name.starts_with("ids-"), "{names:?}");
        assert_eq!(mode(&folder.join(name)), 0o600);
    }
}

/// A `steg` run inside a pane has `STEG_SERVER` set to the default socket,
/// and a server it starts has to find the same file.
#[test]
fn the_default_socket_has_one_fixed_file_name_also_when_named_outright() {
    let dir = ScopedTempDir::new();
    let socket = dir.path("steg.sock");
    let tmp_dir = socket.parent().unwrap().to_path_buf();
    let _server = ServerAtSocket(socket.clone());
    let steg_in = |args: &[&str], named: bool| {
        let mut command = Command::new(steg_binary());
        command
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("TMPDIR", &tmp_dir)
            .env("XDG_STATE_HOME", state_home(&socket));
        if named {
            command.env("STEG_SERVER", &socket);
        }
        command
            .output()
            .expect("the real steg binary should run to completion")
    };

    mint(&|args| steg_in(args, false));
    assert_eq!(state_files(&socket), ["ids"]);
    stop(&|args| steg_in(args, false), &socket);

    mint(&|args| steg_in(args, true));
    assert_eq!(state_files(&socket), ["ids"]);
}
