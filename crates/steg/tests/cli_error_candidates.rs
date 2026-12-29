//! `names-for-panes-nobody-named`, task `09-cli-discoverability` (R9):
//! `steg_sdk::ApiError.candidates` is already populated server-side for
//! `NoSuchTarget`/`AmbiguousTarget` (`crates/server/src/dispatch/
//! kernel_error.rs::map_kernel_error`) but `crates/steg/src/cli/
//! connect.rs::run`'s error-printing arm printed only `err.message`
//! before this task - the candidates never reached a terminal. These
//! tests drive a real reply of each kind through the real binary and a
//! real server (the same convention `cli_target_grammar.rs` already
//! uses), rather than constructing an `ApiError` by hand and calling
//! `connect::run` in-process, since `run` does its own socket I/O with no
//! trait boundary a fake could stand behind (`.claude/rules/
//! testing-rust.md`: a real socket in a temporary directory is cheap and
//! is not a double).

use std::path::PathBuf;
use std::process::{Command, Output};

#[path = "support/mod.rs"]
mod support;

use support::StegServer;
use support::scoped_socket_path;

fn steg_binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_steg"))
}

fn run_steg(args: &[&str], socket: &std::path::Path) -> Output {
    Command::new(steg_binary())
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .steg_server(socket)
        .output()
        .expect("the real steg binary should run to completion")
}

fn json_field(output: &Output, field: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    value
        .get(field)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

/// Kills, on drop, whatever process `lsof` finds holding `socket_path`'s
/// arbiter lock open - duplicated from `cli_target_grammar.rs`'s own
/// `ServerAtSocket` (this crate's own convention for a throwaway,
/// autostarted server in one of these tests).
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

/// A target that matches no session (`tab list`'s own target is a
/// session) comes back `NoSuchTarget` with every session actually on the
/// server as its candidates (`crates/kernel/src/target.rs::resolve_new`'s
/// `NotFound` arm: `candidates_of(&items)`, the whole scope it searched,
/// not an empty list) - one real session here is enough to prove the CLI
/// now prints that candidate, not merely that the server carries it.
#[test]
fn a_no_such_target_errors_candidates_print_on_stderr_one_per_line() {
    let (_socket_dir, socket) = scoped_socket_path("error-candidates-not-found.sock");
    let _server_guard = ServerAtSocket(socket.clone());

    let created = run_steg(&["session", "new", "--json"], &socket);
    assert_eq!(
        created.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&created.stderr)
    );
    let session_id = json_field(&created, "id").expect("session.new carries an id");

    let attempt = run_steg(&["tab", "list", "no-such-session"], &socket);
    assert_eq!(
        attempt.status.code(),
        Some(3),
        "a target matching no session should fail with status 3 (doc-2 section 6); stderr: {}",
        String::from_utf8_lossy(&attempt.stderr)
    );

    let stderr = String::from_utf8_lossy(&attempt.stderr);
    let lines: Vec<&str> = stderr.lines().collect();
    assert!(
        lines.first().is_some_and(|line| line.starts_with("steg: ")),
        "the first stderr line should be the error message: {stderr:?}"
    );
    assert_eq!(
        &lines[1..],
        &[session_id.as_str()],
        "every candidate the server carried should print, one per line, after the message: \
         {stderr:?}"
    );
}

/// Two sessions sharing one label (nothing stops this - `R7`'s own
/// collision check is about a pane's label against another pane's
/// current *name*, not about two sessions sharing a label) resolve that
/// label `AmbiguousTarget`, candidates both session ids - the simplest
/// real way to reach this error kind at all (a pane's own generated name
/// is unique by construction, R4, so an ambiguous pane-by-name match is
/// unreachable in practice).
#[test]
fn an_ambiguous_target_errors_candidates_print_on_stderr_one_per_line() {
    let (_socket_dir, socket) = scoped_socket_path("error-candidates-ambiguous.sock");
    let _server_guard = ServerAtSocket(socket.clone());

    let first = run_steg(&["session", "new", "--label", "work", "--json"], &socket);
    assert_eq!(
        first.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let first_id = json_field(&first, "id").expect("session.new carries an id");

    let second = run_steg(&["session", "new", "--label", "work", "--json"], &socket);
    assert_eq!(
        second.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&second.stderr)
    );
    let second_id = json_field(&second, "id").expect("session.new carries an id");

    let attempt = run_steg(&["tab", "list", "work"], &socket);
    assert_eq!(
        attempt.status.code(),
        Some(3),
        "a target matching more than one session should fail with status 3 (doc-2 section 6); \
         stderr: {}",
        String::from_utf8_lossy(&attempt.stderr)
    );

    let stderr = String::from_utf8_lossy(&attempt.stderr);
    let lines: Vec<&str> = stderr.lines().collect();
    assert!(
        lines.first().is_some_and(|line| line.starts_with("steg: ")),
        "the first stderr line should be the error message: {stderr:?}"
    );
    let mut candidates: Vec<&str> = lines[1..].to_vec();
    candidates.sort_unstable();
    let mut expected = vec![first_id.as_str(), second_id.as_str()];
    expected.sort_unstable();
    assert_eq!(
        candidates, expected,
        "both ambiguous sessions should print as candidates, one per line, after the message: \
         {stderr:?}"
    );
}
