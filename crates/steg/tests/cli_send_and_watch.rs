//! The two commands whose work is not one request and one reply:
//! `steg pane send` with its content on standard input (doc-2 section 6),
//! and `steg event watch`, the one stream (doc-2 sections 3 and 5) - the
//! real binary against a real, autostarted server.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::Value;

#[path = "support/mod.rs"]
mod support;

use support::StegServer;
use support::{run_bounded, scoped_socket_path};

/// Longer than any step here should need, short enough to fail by name.
const BOUND: Duration = Duration::from_secs(20);

/// Finds the pid holding `socket_path`'s arbiter lock open, via `lsof -t`
/// (`server_start.rs`'s own `find_server_pid`) - needed because a server
/// this test's own command *autostarts* is spawned and immediately
/// dropped by the sdk's own `connect()`, so no `Child` value here ever
/// refers to it directly.
fn find_server_pid(socket_path: &std::path::Path) -> Option<u32> {
    let mut lock_path = socket_path.as_os_str().to_owned();
    lock_path.push(".lock");
    let output = Command::new("lsof")
        .arg("-t")
        .arg(&lock_path)
        .output()
        .expect("lsof should be runnable on this machine");
    let text = String::from_utf8_lossy(&output.stdout);
    let pids: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    match pids.as_slice() {
        [] => None,
        [one] => Some(
            one.parse()
                .unwrap_or_else(|err| panic!("lsof reported a non-numeric pid {one:?}: {err}")),
        ),
        many => panic!("expected at most one pid holding {lock_path:?}, got {many:?}"),
    }
}

/// Kills, on drop, whatever process `lsof` finds holding `socket_path`
/// open - the cleanup for a server this test's own command autostarted
/// indirectly (`server_start.rs`'s own `ServerAtSocket`). Never kills by
/// name - only the specific pid found holding this test's own throwaway
/// socket's lock.
struct ServerAtSocket(PathBuf);

impl Drop for ServerAtSocket {
    fn drop(&mut self) {
        if let Some(pid) = find_server_pid(&self.0) {
            let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
        }
    }
}

fn steg(args: &[&str], socket: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_steg"));
    command
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .steg_server(socket)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn run(args: &[&str], socket: &Path) -> Output {
    let mut command = steg(args, socket);
    run_bounded("steg", BOUND, move || command.output().expect("steg runs"))
}

fn run_with_stdin(args: &[&str], socket: &Path, stdin: Vec<u8>) -> Output {
    let mut command = steg(args, socket);
    command.stdin(Stdio::piped());
    run_bounded("steg with standard input", BOUND, move || {
        let mut child = command.spawn().expect("steg spawns");
        // Refusing input that is too long closes the pipe early.
        let _ = child.stdin.take().expect("piped").write_all(&stdin);
        child.wait_with_output().expect("steg runs")
    })
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A session called `work` whose one pane runs `cat`.
fn start_cat(socket: &Path) {
    let made = run(
        &["session", "new", "--label", "work", "--", "/bin/cat"],
        socket,
    );
    assert_eq!(made.status.code(), Some(0), "{}", text(&made.stderr));
}

/// Reads the pane until its screen has `wanted`.
fn wait_for_screen(wanted: &str, socket: &Path) {
    let deadline = Instant::now() + BOUND;
    loop {
        let screen = text(&run(&["pane", "capture", "work:1.1"], socket).stdout);
        if screen.contains(wanted) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{wanted:?} never reached the pane, which shows {screen:?}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A running `steg event watch`, killed if a test ends early.
struct Watch {
    child: Child,
    lines: mpsc::Receiver<Value>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Watch {
    fn start(args: &[&str], socket: &Path) -> Self {
        let mut child = steg(args, socket).spawn().expect("steg spawns");
        let stdout = BufReader::new(child.stdout.take().expect("piped"));
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in stdout.lines().map_while(Result::ok) {
                let value = serde_json::from_str(&line).expect("each line is one JSON value");
                if tx.send(value).is_err() {
                    return;
                }
            }
        });
        Self { child, lines }
    }

    fn next(&self) -> Value {
        self.lines
            .recv_timeout(BOUND)
            .expect("the watch should have printed another line")
    }

    fn wait(&mut self) -> std::process::ExitStatus {
        let deadline = Instant::now() + BOUND;
        loop {
            if let Some(status) = self.child.try_wait().expect("the child is ours") {
                return status;
            }
            assert!(Instant::now() < deadline, "the watch never ended");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[test]
fn send_with_no_text_and_no_key_sends_standard_input() {
    let (_dir, socket) = scoped_socket_path("send.sock");
    let _server = ServerAtSocket(socket.clone());
    start_cat(&socket);

    let sent = run_with_stdin(
        &["pane", "send", "work:1.1"],
        &socket,
        b"from-stdin\nand-a-second-line\n".to_vec(),
    );
    assert_eq!(sent.status.code(), Some(0), "{}", text(&sent.stderr));
    assert!(sent.stdout.is_empty());
    wait_for_screen("from-stdin", &socket);
    wait_for_screen("and-a-second-line", &socket);
}

/// A script's standard input can be a pipe nobody ever closes.
#[test]
fn send_with_text_or_a_key_leaves_standard_input_alone() {
    let (_dir, socket) = scoped_socket_path("text.sock");
    let _server = ServerAtSocket(socket.clone());
    start_cat(&socket);

    for flags in [["--text", "typed"], ["--key", "enter"]] {
        let mut command = steg(&["pane", "send", "work:1.1", flags[0], flags[1]], &socket);
        let mut child = command.stdin(Stdio::piped()).spawn().expect("steg spawns");
        let held_open = child.stdin.take();
        let sent = run_bounded("a send with its content in a flag", BOUND, move || {
            child.wait_with_output().expect("steg runs")
        });
        drop(held_open);
        assert_eq!(sent.status.code(), Some(0), "{}", text(&sent.stderr));
    }
    wait_for_screen("typed", &socket);
}

/// doc-2 section 5's `--no-input`: never read from the terminal, which is
/// already the default. `script` gives the command a real terminal.
#[test]
fn send_refuses_a_terminal_instead_of_waiting_for_it() {
    let (dir, socket) = scoped_socket_path("tty.sock");
    let typescript = dir.path("typescript");
    let mut command = Command::new("/usr/bin/script");
    command.arg("-q").arg(&typescript).args([
        env!("CARGO_BIN_EXE_steg"),
        "pane",
        "send",
        "work:1.1",
    ]);
    let mut child = command
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .steg_server(&socket)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("script runs");
    // Held open, so nothing ends the terminal's input.
    let held_open = child.stdin.take();
    let status = run_bounded("a send from a terminal", BOUND, move || {
        child.wait().expect("the child is ours")
    });
    drop(held_open);

    let shown = text(&std::fs::read(&typescript).expect("the typescript"));
    assert_eq!(status.code(), Some(2), "{shown}");
    assert!(shown.contains("--text"), "{shown}");
    assert!(!socket.exists(), "bad usage contacts no server");
}

#[test]
fn send_refuses_an_unknown_key_name_with_the_accepted_ones() {
    let (_dir, socket) = scoped_socket_path("key.sock");
    for name in ["alt+x", "ctrl-c"] {
        let sent = run(&["pane", "send", "work:1.1", "--key", name], &socket);
        let shown = text(&sent.stderr);
        assert_eq!(sent.status.code(), Some(2), "{name}: {shown}");
        for accepted in ["enter", "ctrl+c", "shift+tab"] {
            assert!(shown.contains(accepted), "{name}: {shown}");
        }
    }
    assert!(!socket.exists(), "bad usage contacts no server");
}

#[test]
fn send_refuses_input_it_cannot_carry() {
    let (_dir, socket) = scoped_socket_path("bad.sock");
    let nine_mib = 9 * 1024 * 1024;
    for (what, input) in [
        ("bytes that are not text", vec![0xff, 0xfe]),
        ("more than a request holds", vec![b'x'; nine_mib]),
        // Each of these is six bytes once written as JSON.
        ("more once it is encoded", vec![0x01; nine_mib / 4]),
    ] {
        let sent = run_with_stdin(&["pane", "send", "work:1.1"], &socket, input);
        assert_eq!(
            sent.status.code(),
            Some(2),
            "{what}: {}",
            text(&sent.stderr)
        );
        assert!(!sent.stderr.is_empty(), "{what}");
    }
    assert!(!socket.exists(), "bad usage contacts no server");
}

#[test]
fn watch_prints_each_event_until_it_is_interrupted() {
    let (_dir, socket) = scoped_socket_path("watch.sock");
    let _server = ServerAtSocket(socket.clone());
    start_cat(&socket);

    let mut watch = Watch::start(&["event", "watch", "work"], &socket);
    assert!(watch.next().get("sessions").is_some(), "the tree is first");

    for _ in 0..2 {
        let made = run(&["tab", "new", "work", "--", "/bin/cat"], &socket);
        let id = text(&made.stdout).trim().to_owned();
        loop {
            let line = watch.next();
            if line["event"] == "tab.created" {
                assert_eq!(line["data"]["id"], id.as_str());
                break;
            }
        }
    }

    assert!(
        Command::new("kill")
            .args(["-INT", &watch.child.id().to_string()])
            .status()
            .expect("kill runs")
            .success()
    );
    assert_eq!(watch.wait().signal(), Some(2), "130 in a shell");
}

#[test]
fn watch_for_one_event_prints_no_other() {
    let (_dir, socket) = scoped_socket_path("for.sock");
    let _server = ServerAtSocket(socket.clone());
    start_cat(&socket);

    let watch = Watch::start(&["event", "watch", "--all", "--for", "tab.closed"], &socket);
    let _tree = watch.next();
    let made = run(&["tab", "new", "work", "--", "/bin/cat"], &socket);
    let id = text(&made.stdout).trim().to_owned();
    let target = format!("@{id}");
    let closed = run(&["tab", "close", &target, "--force"], &socket);
    assert_eq!(closed.status.code(), Some(0), "{}", text(&closed.stderr));

    let line = watch.next();
    assert_eq!(line["event"], "tab.closed");
    assert_eq!(line["data"]["id"], id.as_str());
}

#[test]
fn watch_gives_up_after_its_timeout_with_status_1() {
    let (_dir, socket) = scoped_socket_path("limit.sock");
    let _server = ServerAtSocket(socket.clone());
    start_cat(&socket);

    for seconds in ["0", "1"] {
        let started = Instant::now();
        let ended = run(&["event", "watch", "--all", "--timeout", seconds], &socket);
        assert_eq!(ended.status.code(), Some(1), "{}", text(&ended.stderr));
        assert!(started.elapsed().as_secs() >= seconds.parse().expect("a number"));
        assert_eq!(text(&ended.stdout).lines().count(), 1, "only the tree");
        assert!(
            text(&ended.stderr).contains(&format!("{seconds} second")),
            "{}",
            text(&ended.stderr)
        );
    }
}

#[test]
fn watch_refuses_a_negative_timeout_before_contacting_a_server() {
    let (_dir, socket) = scoped_socket_path("minus.sock");
    let ended = run(&["event", "watch", "--all", "--timeout", "-1"], &socket);
    assert_eq!(ended.status.code(), Some(2), "{}", text(&ended.stderr));
    assert!(
        text(&ended.stderr).contains("must not be negative"),
        "{}",
        text(&ended.stderr)
    );
    assert!(!socket.exists(), "bad usage contacts no server");
}

#[test]
fn watch_fails_with_status_4_when_the_server_goes_away() {
    let (_dir, socket) = scoped_socket_path("gone.sock");
    let _server = ServerAtSocket(socket.clone());
    start_cat(&socket);

    let mut watch = Watch::start(&["event", "watch", "--all"], &socket);
    let _tree = watch.next();
    let stopped = run(&["server", "stop", "--force"], &socket);
    assert_eq!(stopped.status.code(), Some(0), "{}", text(&stopped.stderr));
    assert_eq!(watch.wait().code(), Some(4));
}

/// `steg event watch | head -1` ends quietly.
#[test]
fn watch_ends_quietly_when_its_reader_has_gone() {
    let (_dir, socket) = scoped_socket_path("pipe.sock");
    let _server = ServerAtSocket(socket.clone());
    start_cat(&socket);

    let mut child = steg(&["event", "watch", "--all"], &socket)
        .spawn()
        .expect("steg spawns");
    let mut tree = String::new();
    // Dropped after one line, which closes the pipe.
    BufReader::new(child.stdout.take().expect("piped"))
        .read_line(&mut tree)
        .expect("the tree");
    run(&["tab", "new", "work", "--", "/bin/cat"], &socket);

    let ended = run_bounded("a watch nobody reads", BOUND, move || {
        child.wait_with_output().expect("steg runs")
    });
    assert_eq!(ended.status.code(), Some(0), "{}", text(&ended.stderr));
    assert!(ended.stderr.is_empty(), "{}", text(&ended.stderr));
}
