//! `steg theme list` and `theme show` for steg's own two themes, through the
//! real `steg` binary against a real server.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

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

/// Stops the server this test started, also when an assertion fails.
struct Server(PathBuf);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = steg(&["server", "stop", "--force"], &self.0);
    }
}

#[test]
fn stegs_own_two_themes_are_listed_and_shown() {
    let (_dir, socket) = scoped_socket_path("s.sock");
    let _server = Server(socket.clone());
    // Making a session starts the server.
    json(&steg(&["session", "new", "--json"], &socket));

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
