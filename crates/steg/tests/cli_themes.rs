//! `steg theme list` and `theme show` through the real `steg` binary, against
//! a real server whose login home is a temporary folder (`fixture_server`),
//! so that no test reads the person's own themes.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

#[path = "support/mod.rs"]
mod support;

use support::{StegServer, run_bounded, scoped_socket_path};

fn steg(args: &[&str], socket: &Path) -> Output {
    let mut command = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_steg")));
    command
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env(
            "HOME",
            socket.parent().expect("a socket path has a directory"),
        )
        .steg_server(socket);
    run_bounded("steg", Duration::from_secs(30), move || {
        command
            .output()
            .expect("the real steg binary should run to completion")
    })
}

fn stdout(output: &Output) -> String {
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).expect("UTF-8 on stdout")
}

fn json(output: &Output) -> serde_json::Value {
    serde_json::from_str(&stdout(output)).expect("a JSON reply on stdout")
}

/// A server on a socket of its own, its login home the socket's folder.
/// Stopped on drop, also when an assertion fails.
struct Server {
    socket: PathBuf,
    child: Child,
}

impl Server {
    fn start(socket: &Path) -> Self {
        let home = socket.parent().expect("a socket path has a directory");
        let child = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_fixture_server")))
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("STEG_TEST_LOGIN_SHELL", "/bin/zsh")
            .env("STEG_TEST_LOGIN_HOME", home)
            .env("STEG_TEST_LOGIN_USER", "steg-test-user")
            .steg_server(socket)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the fixture server should spawn");
        let server = Self {
            socket: socket.to_path_buf(),
            child,
        };
        let deadline = Instant::now() + Duration::from_secs(20);
        while std::os::unix::net::UnixStream::connect(socket).is_err() {
            assert!(Instant::now() < deadline, "nothing answered at {socket:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
        server
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = steg(&["server", "stop", "--force"], &self.socket);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn stegs_own_two_themes_are_listed_and_shown() {
    let (_dir, socket) = scoped_socket_path("s.sock");
    let _server = Server::start(&socket);

    let listed = json(&steg(&["theme", "list", "--json"], &socket));
    let own = |name: &str| serde_json::json!({"name": name, "source": "builtin", "usable": true, "reason": null});
    assert_eq!(
        listed,
        serde_json::json!([own("steg light"), own("steg dark")])
    );
    let table = stdout(&steg(&["theme", "list"], &socket));
    assert!(table.starts_with("NAME"), "{table}");
    assert!(table.contains("steg light"), "{table}");

    let shown = json(&steg(&["theme", "show", "steg dark", "--json"], &socket));
    assert_eq!(shown["background"], "#1c1b21");
    assert_eq!(shown["foreground"], "#ecebee");
    assert_eq!(shown["selection_background"], "#38354d");
    let palette = shown["palette"].as_array().expect("a palette");
    assert_eq!(palette.len(), 16);
    assert_eq!(palette[0], "#2c2a33");
    assert_eq!(palette[15], "#ecebee");
    let text = stdout(&steg(&["theme", "show", "steg dark"], &socket));
    for line in ["BACKGROUND:", "PALETTE:", "#1c1b21", "#6fb1ff"] {
        assert!(text.contains(line), "{line} in {text}");
    }

    let unknown = steg(&["theme", "show", "solarised"], &socket);
    assert_ne!(unknown.status.code(), Some(0), "{unknown:?}");
    assert!(
        String::from_utf8_lossy(&unknown.stderr).contains("solarised"),
        "{unknown:?}"
    );
}

#[test]
fn a_theme_file_is_listed_and_shown_and_a_broken_one_says_why() {
    let (_dir, socket) = scoped_socket_path("s.sock");
    let _server = Server::start(&socket);
    // Added while the server runs.
    let folder = socket
        .parent()
        .expect("a socket path has a directory")
        .join(".config/steg/themes");
    std::fs::create_dir_all(&folder).expect("the themes folder");
    let mut good = "background = #101112\nforeground = #eeeeee\n\
                    selection-background = #333333\n"
        .to_owned();
    for n in 0..16 {
        good.push_str(&format!("palette = {n}=#0000{n:02}\n"));
    }
    std::fs::write(folder.join("Dusk"), &good).expect("a theme file");
    std::fs::write(folder.join("broken"), "background = teal\n").expect("a theme file");

    let listed = json(&steg(&["theme", "list", "--json"], &socket));
    assert_eq!(
        listed[2],
        serde_json::json!({"name": "Dusk", "source": "file", "usable": true, "reason": null})
    );
    let why = "line 1: background is not a colour written #RRGGBB";
    assert_eq!(
        listed[3],
        serde_json::json!({"name": "broken", "source": "file", "usable": false, "reason": why})
    );
    let table = stdout(&steg(&["theme", "list"], &socket));
    for part in ["Dusk", "file", why] {
        assert!(table.contains(part), "{part} in {table}");
    }

    let shown = json(&steg(&["theme", "show", "Dusk", "--json"], &socket));
    assert_eq!(shown["background"], "#101112");
    assert_eq!(shown["palette"].as_array().expect("a palette").len(), 16);
    let text = stdout(&steg(&["theme", "show", "Dusk"], &socket));
    assert!(text.contains("#101112"), "{text}");

    let broken = json(&steg(&["theme", "show", "broken", "--json"], &socket));
    assert_eq!(broken["reason"], why);
    assert!(broken["background"].is_null(), "{broken}");
    let text = stdout(&steg(&["theme", "show", "broken"], &socket));
    assert!(text.contains(why) && !text.contains("teal"), "{text}");
}

#[test]
fn the_two_theme_settings_are_listed_shown_set_and_unset() {
    let (_dir, socket) = scoped_socket_path("s.sock");
    let _server = Server::start(&socket);
    let folder = socket
        .parent()
        .expect("a socket path has a directory")
        .join(".config/steg/themes");
    std::fs::create_dir_all(&folder).expect("the themes folder");
    std::fs::write(folder.join("broken"), "background = teal\n").expect("a theme file");
    let value =
        |name: &str| json(&steg(&["setting", "show", name, "--json"], &socket))["value"].clone();
    let listed = json(&steg(&["setting", "list", "--json"], &socket));

    for (name, own) in [
        ("terminal-theme-light", "steg light"),
        ("terminal-theme-dark", "steg dark"),
    ] {
        let record = serde_json::json!({"name": name, "value": own, "default": own});
        assert!(
            listed.as_array().expect("a list").contains(&record),
            "{listed}"
        );
        assert_eq!(value(name), own);

        // A dark theme may be chosen for light.
        stdout(&steg(
            &["setting", "set", name, "--value", "steg dark"],
            &socket,
        ));
        assert_eq!(value(name), "steg dark");

        let refused = steg(&["setting", "set", name, "--value", "broken"], &socket);
        assert_ne!(refused.status.code(), Some(0), "{refused:?}");
        let why = String::from_utf8_lossy(&refused.stderr);
        assert!(why.contains("line 1: background is not a colour"), "{why}");
        assert_eq!(value(name), "steg dark");

        stdout(&steg(&["setting", "unset", name], &socket));
        assert_eq!(value(name), own);
    }
}
