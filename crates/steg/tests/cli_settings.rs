//! `steg setting list`, `show`, `set` and `unset` for `option-key`
//! (`type-as-in-any-mac-terminal` R1), the five font settings
//! (`choose-the-terminal-font-and-text-size` R1, R2) and `bar-position`
//! (`put-the-bar-on-the-side` R1), through the real `steg` binary against a real server.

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

fn json(output: &Output) -> serde_json::Value {
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("a JSON reply on stdout")
}

/// Stops the server this test started, also when an assertion fails.
struct Server(PathBuf);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = steg(&["server", "stop", "--force"], &self.0);
    }
}

#[test]
fn option_key_is_listed_shown_set_and_unset_and_an_unknown_value_changes_nothing() {
    let (_dir, socket) = scoped_socket_path("s.sock");
    let _server = Server(socket.clone());
    // Making a session starts the server.
    json(&steg(&["session", "new", "--json"], &socket));
    let value = || json(&steg(&["setting", "show", "option-key", "--json"], &socket));

    let listed = json(&steg(&["setting", "list", "--json"], &socket));
    let record = listed
        .as_array()
        .expect("a list")
        .iter()
        .find(|record| record["name"] == "option-key")
        .expect("option-key is listed");
    assert_eq!(record["value"], "characters");
    assert_eq!(record["default"], "characters");
    assert_eq!(value()["value"], "characters");

    let set = steg(&["setting", "set", "option-key", "--value", "alt"], &socket);
    assert_eq!(set.status.code(), Some(0), "{set:?}");
    assert_eq!(value()["value"], "alt");

    let refused = steg(
        &["setting", "set", "option-key", "--value", "meta"],
        &socket,
    );
    assert_ne!(refused.status.code(), Some(0), "{refused:?}");
    assert_eq!(value()["value"], "alt");

    let unset = steg(&["setting", "unset", "option-key"], &socket);
    assert_eq!(unset.status.code(), Some(0), "{unset:?}");
    assert_eq!(value()["value"], "characters");
}

#[test]
fn the_five_font_settings_are_listed_shown_set_and_unset() {
    let (_dir, socket) = scoped_socket_path("s.sock");
    let _server = Server(socket.clone());
    json(&steg(&["session", "new", "--json"], &socket));
    let value =
        |name: &str| json(&steg(&["setting", "show", name, "--json"], &socket))["value"].clone();

    for (name, default, chosen) in [
        ("font", "auto", "SF Mono"),
        ("font-size", "13", "18"),
        ("line-height", "auto", "24"),
        ("ligatures", "off", "on"),
        ("font-fallbacks", "", "Menlo, Apple Symbols"),
    ] {
        let listed = json(&steg(&["setting", "list", "--json"], &socket));
        let record = listed
            .as_array()
            .expect("a list")
            .iter()
            .find(|record| record["name"] == name)
            .unwrap_or_else(|| panic!("{name} is listed"));
        assert_eq!(record["value"], default, "{name}");
        assert_eq!(record["default"], default, "{name}");
        assert_eq!(value(name), default, "{name}");

        let set = steg(&["setting", "set", name, "--value", chosen], &socket);
        assert_eq!(set.status.code(), Some(0), "{set:?}");
        assert_eq!(value(name), chosen, "{name}");

        let unset = steg(&["setting", "unset", name], &socket);
        assert_eq!(unset.status.code(), Some(0), "{unset:?}");
        assert_eq!(value(name), default, "{name}");
    }

    let refused = steg(&["setting", "set", "font-size", "--value", "200"], &socket);
    assert_ne!(refused.status.code(), Some(0), "{refused:?}");
    assert_eq!(value("font-size"), "13");

    // The empty list of fallbacks is a value that can be given, not only the default.
    let emptied = steg(
        &["setting", "set", "font-fallbacks", "--value", ""],
        &socket,
    );
    assert_eq!(emptied.status.code(), Some(0), "{emptied:?}");
    assert_eq!(value("font-fallbacks"), "");
}

#[test]
fn bar_position_is_listed_shown_set_and_unset_and_an_unknown_value_changes_nothing() {
    let (_dir, socket) = scoped_socket_path("s.sock");
    let _server = Server(socket.clone());
    json(&steg(&["session", "new", "--json"], &socket));
    let value = || {
        json(&steg(
            &["setting", "show", "bar-position", "--json"],
            &socket,
        ))["value"]
            .clone()
    };

    let listed = json(&steg(&["setting", "list", "--json"], &socket));
    let record = listed
        .as_array()
        .expect("a list")
        .iter()
        .find(|record| record["name"] == "bar-position")
        .expect("bar-position is listed");
    assert_eq!(record["value"], "top");
    assert_eq!(record["default"], "top");
    assert_eq!(value(), "top");

    let set = |chosen: &str| {
        steg(
            &["setting", "set", "bar-position", "--value", chosen],
            &socket,
        )
    };
    for chosen in ["side", "top", "side"] {
        let output = set(chosen);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert_eq!(value(), chosen);
    }

    let refused = set("bottom");
    assert_ne!(refused.status.code(), Some(0), "{refused:?}");
    assert_eq!(value(), "side");

    let unset = steg(&["setting", "unset", "bar-position"], &socket);
    assert_eq!(unset.status.code(), Some(0), "{unset:?}");
    assert_eq!(value(), "top");
}
