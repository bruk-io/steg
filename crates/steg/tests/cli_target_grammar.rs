//! `names-for-panes-nobody-named`, step 5's own task document: the new
//! tmux-style grammar, proven through the real `steg` binary - the
//! CLI-level old-form refusal (task 07, R1: a `/`-joined target, once a
//! regression this file proved still resolved, is now refused outright),
//! a handful of new-grammar rows, and the shell-safety check the task
//! itself asks for (the spec's own Design section ran the same check by
//! hand and recorded it as a transcript; this proves it again, through
//! an automated test, for bash and zsh).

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

fn json_array(output: &Output) -> Vec<serde_json::Value> {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "expected a JSON array on stdout, got {:?}: {error}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

/// Kills, on drop, whatever process `lsof` finds holding `socket_path`'s
/// arbiter lock open - duplicated from `cli_api_call.rs`'s own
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

/// `names-for-panes-nobody-named` task 07 (R1): a `/`-joined target - a
/// daily-driver script typed before this intent would have worked
/// unchanged during the migration task's own transition window - is now
/// refused outright, through the real binary and a real server, with
/// the message naming what to type instead.
#[test]
fn an_old_slash_shaped_target_is_now_refused_through_the_real_cli() {
    let (_socket_dir, socket) = scoped_socket_path("target-grammar-old.sock");
    let _server_guard = ServerAtSocket(socket.clone());

    let created = run_steg(&["session", "new", "--json"], &socket);
    assert_eq!(
        created.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&created.stderr)
    );
    let session_id = json_field(&created, "id").expect("session.new carries an id");

    let tabs = run_steg(&["tab", "list", &session_id, "--json"], &socket);
    let tab_id = json_array(&tabs)[0]["id"]
        .as_str()
        .expect("the first tab has an id")
        .to_owned();
    let tab_target = format!("{session_id}/{tab_id}");

    let attempt = run_steg(&["tab", "show", &tab_target, "--json"], &socket);
    assert_eq!(
        attempt.status.code(),
        Some(2),
        "a slash-joined target should be refused as bad usage; stderr: {}",
        String::from_utf8_lossy(&attempt.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&attempt.stderr),
        format!(
            "steg: {tab_target:?} is not a valid target: use ':' between a session and what \
             follows it, '.' between a tab and a pane, never '/'\n"
        )
    );
}

/// A handful of rows of the new grammar's own partial-target table,
/// through the real binary: fully explicit (`session:tab.pane`), and a
/// session label with an explicit tab id and a positional pane.
#[test]
fn a_handful_of_new_grammar_rows_resolve_through_the_real_cli() {
    let (_socket_dir, socket) = scoped_socket_path("target-grammar-new.sock");
    let _server_guard = ServerAtSocket(socket.clone());

    let created = run_steg(&["session", "new", "--label", "work", "--json"], &socket);
    assert_eq!(
        created.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&created.stderr)
    );
    let session_id = json_field(&created, "id").expect("session.new carries an id");

    let tabs = run_steg(&["tab", "list", "work", "--json"], &socket);
    let tab_id = json_array(&tabs)[0]["id"]
        .as_str()
        .expect("the first tab has an id")
        .to_owned();

    let panes = run_steg(
        &["pane", "list", &format!("{session_id}:{tab_id}"), "--json"],
        &socket,
    );
    let pane_id = json_array(&panes)[0]["id"]
        .as_str()
        .expect("the first pane has an id")
        .to_owned();

    for target in [
        format!("{session_id}:{tab_id}.{pane_id}"),
        format!("work:{tab_id}.1"),
    ] {
        let shown = run_steg(&["pane", "show", &target, "--json"], &socket);
        assert_eq!(
            shown.status.code(),
            Some(0),
            "target {target:?}, stderr: {}",
            String::from_utf8_lossy(&shown.stderr)
        );
        assert_eq!(
            json_field(&shown, "id").as_deref(),
            Some(pane_id.as_str()),
            "target {target:?}"
        );
    }
}

/// Runs `printf '%s' "$1"` under `shell -c`, with `literal` as `$1`, and
/// returns what landed on stdout - `None` when `shell` is not on `PATH`
/// on this machine, so a caller can skip rather than fail. `literal` is
/// passed as a real `Command` argument (`$1`), not interpolated into the
/// `-c` script itself, so the shell's own word-splitting and
/// quote-removal on an *unquoted* word is what this actually exercises -
/// the same thing a person types at an interactive prompt.
fn shell_echoes_its_argument_unchanged(shell: &str, literal: &str) -> Option<String> {
    if Command::new(shell).arg("--version").output().is_err() {
        return None;
    }
    let output = Command::new(shell)
        .arg("-c")
        .arg(r#"printf '%s' "$1""#)
        .arg(shell) // $0, unused, but a literal argument still needs one
        .arg(literal) // $1
        .output()
        .unwrap_or_else(|error| panic!("{shell} should run to completion: {error}"));
    Some(
        String::from_utf8(output.stdout)
            .unwrap_or_else(|error| panic!("{shell}'s own stdout should be valid UTF-8: {error}")),
    )
}

/// The shell-safety case the task's own text names: `@d`, `1:2.@d` and
/// `steg://local/1:2.1`, each run as a literal, unquoted argument to a
/// trivial command under bash and zsh, where that shell is on `PATH`
/// (skipped, not failed, when it is not) - proving the sigil and the
/// `steg://` scheme round-trip through a real shell's own word-splitting
/// unchanged, the same check this intent's own `spec.md` Design section
/// ran by hand and recorded as a transcript, now automated. Fish is
/// recorded as checked from its own documentation only (C8), never run
/// here - this machine has no fish installed.
#[test]
fn a_sigil_marked_target_survives_bash_and_zsh_as_a_literal_unquoted_argument() {
    let mut any_shell_checked = false;
    for literal in ["@d", "1:2.@d", "steg://local/1:2.1"] {
        for shell in ["bash", "zsh"] {
            match shell_echoes_its_argument_unchanged(shell, literal) {
                Some(echoed) => {
                    any_shell_checked = true;
                    assert_eq!(
                        echoed, literal,
                        "{shell} should hand {literal:?} back unchanged, unquoted"
                    );
                }
                None => eprintln!("skipping {shell}: not found on PATH on this machine"),
            }
        }
    }
    assert!(
        any_shell_checked,
        "neither bash nor zsh was found on PATH - this test proved nothing"
    );
}

/// Review of this task's own pull request: a scope-free target (the `@`
/// sigil, or a bare pane name, R6) must resolve from a shell outside any
/// pane - no `STEG_SESSION`/`STEG_TAB`/`STEG_PANE` at all, the commonest
/// way a person or a script actually runs these commands. `run_steg`
/// (above) already `env_clear()`s every call in this file, so none of
/// them ever had those three variables set - this test names that
/// explicitly, through the real binary and a real server, rather than
/// leaving it implicit.
#[test]
fn a_scope_free_target_resolves_through_the_real_cli_with_no_context_variables_set() {
    let (_socket_dir, socket) = scoped_socket_path("target-grammar-no-ctx.sock");
    let _server_guard = ServerAtSocket(socket.clone());

    let created = run_steg(&["session", "new", "--json"], &socket);
    assert_eq!(
        created.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&created.stderr)
    );
    let session_id = json_field(&created, "id").expect("session.new carries an id");

    let tabs = run_steg(&["tab", "list", &session_id, "--json"], &socket);
    let tab_id = json_array(&tabs)[0]["id"]
        .as_str()
        .expect("the first tab has an id")
        .to_owned();

    let panes = run_steg(
        &["pane", "list", &format!("{session_id}:{tab_id}"), "--json"],
        &socket,
    );
    let pane_id = json_array(&panes)[0]["id"]
        .as_str()
        .expect("the first pane has an id")
        .to_owned();

    // A bare marked pane id, with no session or tab part at all - every
    // call in this test (including the two above) already runs with no
    // `STEG_*` context variables set (`run_steg`'s own `env_clear()`).
    let pane_hex = u64::from_str_radix(&pane_id, 16).expect("a pane id is hexadecimal");
    let sigil_target = format!("@{pane_hex:x}");
    let shown = run_steg(&["pane", "show", &sigil_target, "--json"], &socket);
    assert_eq!(
        shown.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&shown.stderr)
    );
    assert_eq!(json_field(&shown, "id").as_deref(), Some(pane_id.as_str()));

    // A bare position, with no `.` or `:` at all, still needs a tab -
    // there is no scope-free fallback for a position (R2) - refused with
    // the same missing-context message a connection with no context
    // always gets for a part it has no default for.
    let position_attempt = run_steg(&["pane", "show", "1", "--json"], &socket);
    assert_ne!(
        position_attempt.status.code(),
        Some(0),
        "a bare position with no tab context should fail, not succeed"
    );
    assert!(
        String::from_utf8_lossy(&position_attempt.stderr).contains("has no tab"),
        "stderr should name the missing tab: {}",
        String::from_utf8_lossy(&position_attempt.stderr)
    );
}
