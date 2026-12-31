//! What carries over from one server to the next on a socket
//! (`restore-layout-after-restart`), through the real `steg` binary: no
//! identifier is used twice.

use std::collections::HashSet;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output};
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
        // The log is not what these tests are about (`server_log.rs` is).
        // Nor is a file being written, which is gone a moment later.
        .filter(|name| !name.starts_with("server") && !name.starts_with('.'))
        .collect();
    names.sort();
    names
}

/// The mark files alone: the layout is written beside them as it changes.
fn mark_files(socket: &Path) -> Vec<String> {
    let mut names = state_files(socket);
    names.retain(|name| name.starts_with("ids"));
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

    let names = mark_files(&one);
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
    assert_eq!(mark_files(&socket), ["ids"]);
    stop(&|args| steg_in(args, false), &socket);

    mint(&|args| steg_in(args, true));
    // The second server found the first's file, so it kept a copy of it.
    assert_eq!(
        state_files(&socket),
        ["ids", "layout.json", "layout.json.restored"]
    );
}

/// The layout file of the one server that has written one in the state folder
/// of `socket`.
fn layout_of(socket: &Path) -> serde_json::Value {
    let names: Vec<String> = state_files(socket)
        .into_iter()
        .filter(|name| name.starts_with("layout"))
        .collect();
    let [name] = names.as_slice() else {
        panic!("expected one layout file, got {names:?}");
    };
    let path = state_home(socket).join("steg").join(name);
    assert_eq!(mode(&path), 0o600);
    serde_json::from_slice(&std::fs::read(path).expect("the layout is readable"))
        .expect("the layout is JSON")
}

/// Runs a command that must succeed, and gives what it printed, trimmed.
fn ok(socket: &Path, args: &[&str]) -> String {
    let output = steg(args, socket);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

#[test]
fn a_stopped_server_leaves_the_arrangement_it_had() {
    let dir = ScopedTempDir::new();
    let socket = dir.path("s.sock");
    let _server = ServerAtSocket(socket.clone());

    let session = ok(&socket, &["session", "new", "--label", "work", "-q"]);
    ok(&socket, &["session", "set", &session, "--colour", "green"]);
    let first_tab = json(&steg(&["tab", "list", &session, "--json"], &socket))[0]["id"]
        .as_str()
        .expect("an id")
        .to_owned();
    let tab = format!("{session}:{first_tab}");
    let panes = |socket: &Path| json(&steg(&["pane", "list", &tab, "--json"], socket));
    let top = panes(&socket)[0]["id"].as_str().expect("an id").to_owned();
    let bottom = ok(
        &socket,
        &[
            "pane",
            "split",
            &format!("@{top}"),
            "--direction",
            "down",
            "--label",
            "logs",
            "-q",
        ],
    );
    ok(&socket, &["pane", "set", &format!("@{bottom}"), "--zoomed"]);
    let top_name = panes(&socket)[0]["name"].clone();
    ok(
        &socket,
        &["tab", "new", &session, "--label", "second", "--no-focus"],
    );
    ok(&socket, &["session", "new", "--label", "other"]);

    stop(&|args| steg(args, &socket), &socket);
    let layout = layout_of(&socket);

    assert_eq!(layout["format"], 1);
    let sessions = layout["sessions"].as_array().expect("sessions");
    assert_eq!(sessions.len(), 2, "{layout}");
    let work = &sessions[0];
    assert_eq!(work["label"], "work");
    assert_eq!(work["colour"], "green");
    assert_eq!(work["current_tab"], 0);
    assert_eq!(work["tabs"][1]["label"], "second");
    let first = &work["tabs"][0];
    assert_eq!(first["current_pane"], 1);
    assert_eq!(first["filled_pane"], 1);
    assert_eq!(
        first["layout"][0],
        serde_json::json!({ "split": "vertical", "ratio": 500 })
    );
    assert_eq!(first["layout"][1]["name"], top_name);
    assert_eq!(first["layout"][2]["label"], "logs");
    assert_eq!(sessions[1]["label"], "other");
    assert_ne!(sessions[1]["key"], work["key"]);
}

/// Every file under `folder` holding `marker`.
fn files_holding(folder: &Path, marker: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).expect("a readable folder") {
        let path = entry.expect("a readable entry").path();
        if path.is_dir() {
            found.extend(files_holding(&path, marker));
        } else {
            let bytes = std::fs::read(&path).expect("a readable file");
            if bytes
                .windows(marker.len())
                .any(|part| part == marker.as_bytes())
            {
                found.push(path);
            }
        }
    }
    found
}

/// A marker put everywhere a layout must not keep it from.
#[test]
fn nothing_typed_printed_or_run_is_saved() {
    let dir = ScopedTempDir::new();
    let socket = dir.path("s.sock");
    let _server = ServerAtSocket(socket.clone());
    let marker = "zqmarkerzq";
    // The first command starts the server, which takes this environment.
    let started = Command::new(steg_binary())
        .args(["session", "new", "--label", "kept", "-q"])
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("STEG_TEST_MARKER", marker)
        .steg_server(&socket)
        .output()
        .expect("the real steg binary should run to completion");
    assert_eq!(started.status.code(), Some(0));
    let session = String::from_utf8_lossy(&started.stdout).trim().to_owned();
    let tab = json(&steg(&["tab", "list", &session, "--json"], &socket))[0]["id"]
        .as_str()
        .expect("an id")
        .to_owned();
    let first = json(&steg(
        &["pane", "list", &format!("{session}:{tab}"), "--json"],
        &socket,
    ))[0]["id"]
        .as_str()
        .expect("an id")
        .to_owned();

    // A pane whose command line holds it, and which sets its title to it,
    // reports it as a status message and prints it.
    let script = "printf '\\033]0;%s\\007\\033]9;%s\\007%s\\n' \"$1\" \"$1\" \"$1\"; sleep 600";
    let pane = ok(
        &socket,
        &[
            "pane",
            "split",
            &format!("@{first}"),
            "-q",
            "--",
            "/bin/sh",
            "-c",
            script,
            "sh",
            marker,
        ],
    );
    let pane = format!("@{pane}");
    ok(&socket, &["pane", "send", &pane, "--text", marker]);
    let deadline = Instant::now() + Duration::from_secs(30);
    while !ok(&socket, &["pane", "capture", &pane]).contains(marker) {
        assert!(Instant::now() < deadline, "the marker was never printed");
        std::thread::sleep(Duration::from_millis(20));
    }

    stop(&|args| steg(args, &socket), &socket);

    assert_eq!(layout_of(&socket)["sessions"][0]["label"], "kept");
    let found = files_holding(&state_home(&socket), marker);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn two_sockets_write_two_layout_files() {
    let dir = ScopedTempDir::new();
    let one = dir.path("one.sock");
    let two = dir.path("two.sock");
    let _one = ServerAtSocket(one.clone());
    let _two = ServerAtSocket(two.clone());
    ok(&one, &["session", "new", "--label", "one"]);
    ok(&two, &["session", "new", "--label", "two"]);

    stop(&|args| steg(args, &one), &one);
    stop(&|args| steg(args, &two), &two);

    let folder = state_home(&one).join("steg");
    let mut labels: Vec<String> = state_files(&one)
        .iter()
        .filter(|name| name.starts_with("layout-"))
        .map(|name| {
            let bytes = std::fs::read(folder.join(name)).expect("the layout is readable");
            let layout: serde_json::Value = serde_json::from_slice(&bytes).expect("JSON");
            layout["sessions"][0]["label"]
                .as_str()
                .expect("a label")
                .to_owned()
        })
        .collect();
    labels.sort();
    assert_eq!(labels, ["one", "two"]);
}

/// Waits until `ready` says so.
fn until(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !ready() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Starts `steg server start` as its own process, each stop signal ignored if
/// `ignored` names it and at its default otherwise, whatever this test's own
/// runner does with it. `perl` sets them: a shell cannot undo an ignore.
fn start_server(socket: &Path, ignored: &[&str], flags: &[&str]) -> Child {
    let set = format!(
        "$SIG{{$_}} = 'DEFAULT' for qw(TERM INT HUP); $SIG{{$_}} = 'IGNORE' for qw({}); \
         exec @ARGV",
        ignored.join(" ")
    );
    let server = Command::new("/usr/bin/perl")
        .args(["-e", &set, "--"])
        .arg(steg_binary())
        .args(["server", "start"])
        .args(flags)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .steg_server(socket)
        .spawn()
        .expect("the real steg binary should start");
    support::wait_for_socket(socket, Duration::from_secs(30));
    server
}

fn send(signal: &str, server: &Child) {
    let sent = Command::new("/bin/kill")
        .args([format!("-{signal}"), server.id().to_string()])
        .status()
        .expect("kill should run");
    assert!(sent.success());
}

/// Waits for the server to end as it does for `server stop`: status 0 and no
/// socket.
fn ends_cleanly(server: &mut Child, socket: &Path) {
    let mut status = None;
    until("the server never ended", || {
        status = server.try_wait().expect("waiting for the server");
        status.is_some()
    });
    assert_eq!(status.and_then(|status| status.code()), Some(0));
    assert!(!socket.exists(), "the socket is left behind");
}

/// A change and then at once a signal: the change is in the file and the server
/// ends as it does for `server stop`.
fn a_signal_saves_and_stops(signal: &str, ignored: &[&str], flags: &[&str]) {
    let dir = ScopedTempDir::new();
    let socket = dir.path("s.sock");
    let _server = ServerAtSocket(socket.clone());
    let mut server = start_server(&socket, ignored, flags);
    let [session, ..] = mint(&|args| steg(args, &socket));

    ok(&socket, &["session", "set", &session, "--label", "last"]);
    send(signal, &server);

    ends_cleanly(&mut server, &socket);
    assert_eq!(layout_of(&socket)["sessions"][0]["label"], "last");
}

/// `nohup` and a shell's background job start a program with a signal ignored,
/// and a server a person starts that way goes on running.
#[test]
fn an_explicit_start_leaves_an_ignored_signal_ignored() {
    let dir = ScopedTempDir::new();
    let socket = dir.path("s.sock");
    let _server = ServerAtSocket(socket.clone());
    let mut server = start_server(&socket, &["HUP", "INT"], &[]);
    let [session, ..] = mint(&|args| steg(args, &socket));

    send("HUP", &server);
    send("INT", &server);
    ok(&socket, &["session", "set", &session, "--label", "after"]);
    // The save comes long after a signal that was waited for would have stopped
    // the server.
    until("the change was never saved", || {
        state_files(&socket)
            .iter()
            .any(|name| name.starts_with("layout"))
            && layout_of(&socket)["sessions"][0]["label"] == "after"
    });

    assert_eq!(server.try_wait().expect("waiting for the server"), None);
    ok(&socket, &["session", "list"]);
    send("TERM", &server);
    ends_cleanly(&mut server, &socket);
}

/// The client that happens to start a server on demand may itself ignore a
/// signal. The server does not take that over.
#[test]
fn a_server_started_on_demand_stops_on_a_signal_its_starter_ignored() {
    a_signal_saves_and_stops("HUP", &["TERM", "INT", "HUP"], &["--on-demand"]);
}

#[test]
fn sigterm_saves_the_layout_and_stops_the_server() {
    a_signal_saves_and_stops("TERM", &[], &[]);
}

#[test]
fn sigint_saves_the_layout_and_stops_the_server() {
    a_signal_saves_and_stops("INT", &[], &[]);
}

#[test]
fn sighup_saves_the_layout_and_stops_the_server() {
    a_signal_saves_and_stops("HUP", &[], &[]);
}

/// The signals the server blocks are open in a pane: each ends the shell that
/// sends it to itself.
#[test]
fn a_program_in_a_pane_is_still_ended_by_the_signals() {
    let dir = ScopedTempDir::new();
    let socket = dir.path("s.sock");
    let _server = ServerAtSocket(socket.clone());
    let out = dir.path("out");
    let script = format!(
        "for s in TERM INT HUP; do sh -c \"kill -$s \\$\\$; echo $s >> {out}\"; done; \
         echo done >> {out}; exec sleep 1000",
        out = out.display()
    );

    ok(&socket, &["session", "new", "--", "sh", "-c", &script]);

    let mut printed = String::new();
    until("the program never finished", || {
        printed = std::fs::read_to_string(&out).unwrap_or_default();
        printed.ends_with("done\n")
    });
    assert_eq!(printed, "done\n");
}

#[test]
fn server_show_says_why_a_layout_was_not_restored_and_where_it_is() {
    let dir = ScopedTempDir::new();
    let socket = dir.path("s.sock");
    let _server = ServerAtSocket(socket.clone());
    ok(&socket, &["session", "new"]);
    stop(&|args| steg(args, &socket), &socket);
    let folder = state_home(&socket).join("steg");
    let name = state_files(&socket)
        .into_iter()
        .find(|name| name.starts_with("layout") && name.ends_with(".json"))
        .expect("the stopped server saved a layout");
    std::fs::write(folder.join(&name), "{").expect("the layout can be damaged");

    // The first command starts the next server.
    ok(&socket, &["session", "new"]);
    let record = json(&steg(&["server", "show", "--json"], &socket));
    let plain = ok(&socket, &["server", "show"]);

    let copy = folder.join(format!("{name}.unreadable"));
    let copy = copy.to_str().expect("a UTF-8 path");
    assert_eq!(record["not_restored"], "it is damaged or cut short");
    assert_eq!(record["not_restored_file"], copy);
    assert!(plain.contains("it is damaged or cut short"), "{plain}");
    assert!(plain.contains(copy), "{plain}");
}
