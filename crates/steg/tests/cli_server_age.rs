//! What the CLI is told about the build of the server it talks to, through the real binary.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

#[path = "support/mod.rs"]
mod support;
use support::{run_bounded, scoped_socket_path};

/// Runs the real binary against `socket` with a minimal, explicit environment: this process's
/// own environment is never handed to a child.
fn run_steg(args: &'static [&'static str], socket: &Path) -> Output {
    let socket = socket.to_path_buf();
    run_bounded("steg", Duration::from_secs(20), move || {
        Command::new(PathBuf::from(env!("CARGO_BIN_EXE_steg")))
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("STEG_SERVER", socket)
            .stdin(Stdio::null())
            .output()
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
