//! `names-for-panes-nobody-named/12-target-errors-that-say-what-to-type`'s
//! own "Done when": all seven messages (R9's two live-tree endings and the
//! five message fixes) "asserted through the real `steg` binary against a
//! server of the test's own - not only a kernel- or dispatch-level unit
//! test." Follows `cli_error_candidates.rs`'s own convention: a real socket
//! in a temporary directory, the real `steg` binary spawned as a child
//! process, no `ApiError` built by hand and no in-process `dispatch` call.
//!
//! Review of this task's own pull request: a manual walk against a server
//! of the reviewer's own confirmed every suggestion these messages make
//! resolves when typed back - the property most worth enforcing, so every
//! test below that offers something to type does exactly that, as its own
//! final step, rather than stopping at the message text.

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
/// arbiter lock open - duplicated from `cli_error_candidates.rs`'s own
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

/// Asserts the ordinary shape every refusal below shares: nothing on
/// stdout, the exact status, and stderr's first line exactly the
/// expected message, prefixed `steg: ` the same way every other error
/// this binary prints already is.
fn assert_refusal(output: &Output, expected_status: i32, expected_message: &str) {
    assert!(
        output.stdout.is_empty(),
        "stdout should be empty on a refusal, got {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert_eq!(
        output.status.code(),
        Some(expected_status),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    let first_line = stderr.lines().next().unwrap_or_default();
    assert_eq!(
        first_line,
        format!("steg: {expected_message}"),
        "full stderr: {stderr:?}"
    );
}

/// R9 item 1, and the orchestrator's own departure
/// (`writes-need-a-real-target.R1`, decided 2026-12-21): `pane.close`
/// changes something, so a connection with no target and no context is
/// refused naming *why*, and the refusal still ends in one real,
/// typeable example built from the live tree - typed back here and
/// confirmed to resolve to the exact pane that was refused.
#[test]
fn pane_close_with_no_target_and_no_context_names_why_and_a_working_example() {
    let (_socket_dir, socket) = scoped_socket_path("target-errors-close-why.sock");
    let _server_guard = ServerAtSocket(socket.clone());

    let created = run_steg(&["session", "new", "--json"], &socket);
    assert_eq!(created.status.code(), Some(0));
    let session_id = json_field(&created, "id").expect("session.new carries an id");

    let tabs = run_steg(&["tab", "list", &session_id, "--json"], &socket);
    let tab_id = json_array(&tabs)[0]["id"].as_str().unwrap().to_owned();

    let panes = run_steg(
        &["pane", "list", &format!("{session_id}:{tab_id}"), "--json"],
        &socket,
    );
    let pane_id = json_array(&panes)[0]["id"].as_str().unwrap().to_owned();
    let pane_name = json_array(&panes)[0]["name"].as_str().unwrap().to_owned();

    let attempt = run_steg(&["pane", "close"], &socket);
    assert_refusal(
        &attempt,
        2,
        &format!(
            "no target given, and `pane.close` changes something: give a target, such as \
             `1:1.{pane_name}`, or run this from inside a pane"
        ),
    );

    let typed_back = run_steg(&["tab", "show", "1:1", "--json"], &socket);
    // Sanity on the suggestion's own shape before trusting it: "1:1" is
    // the session:tab prefix the message names (both unlabelled, each
    // this tree's own first and only one) - resolving it to a tab
    // confirms the prefix itself is real before typing the full
    // suggestion back.
    assert_eq!(
        typed_back.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&typed_back.stderr)
    );

    let resolved = run_steg(
        &["pane", "show", &format!("1:1.{pane_name}"), "--json"],
        &socket,
    );
    assert_eq!(
        resolved.status.code(),
        Some(0),
        "the suggested target should resolve: {}",
        String::from_utf8_lossy(&resolved.stderr)
    );
    assert_eq!(
        json_field(&resolved, "id").as_deref(),
        Some(pane_id.as_str()),
        "the suggested target should resolve to the exact pane `pane close` just refused to \
         act on"
    );
}

/// R9 item 1, the other branch: a permitted method (`pane.show`) with
/// no target, no context, and no default the tree can work out (two
/// sessions) is refused with no "why" clause at all - unlike
/// `pane.close` above - but still ends in a real example, typed back
/// here.
#[test]
fn pane_show_with_no_target_and_two_sessions_names_an_example_with_no_why_clause() {
    let (_socket_dir, socket) = scoped_socket_path("target-errors-show-ambiguous.sock");
    let _server_guard = ServerAtSocket(socket.clone());

    let first = run_steg(&["session", "new", "--label", "work", "--json"], &socket);
    assert_eq!(first.status.code(), Some(0));
    let first_id = json_field(&first, "id").expect("session.new carries an id");

    let second = run_steg(&["session", "new", "--json"], &socket);
    assert_eq!(second.status.code(), Some(0));
    let second_id = json_field(&second, "id").expect("session.new carries an id");

    let panes = run_steg(&["pane", "list", "work:1", "--json"], &socket);
    let pane_id = json_array(&panes)[0]["id"].as_str().unwrap().to_owned();
    let pane_name = json_array(&panes)[0]["name"].as_str().unwrap().to_owned();

    let attempt = run_steg(&["pane", "show"], &socket);
    assert_refusal(
        &attempt,
        2,
        &format!(
            "no target given, and this connection has no pane context to fall back on - try \
             `work:1.{pane_name}`"
        ),
    );
    let stderr = String::from_utf8_lossy(&attempt.stderr);
    assert!(
        !stderr.contains("changes something"),
        "pane.show is a read; its refusal should not carry the \"changes something\" clause: \
         {stderr:?}"
    );
    let mut candidate_lines: Vec<&str> = stderr.lines().skip(1).collect();
    candidate_lines.sort_unstable();
    let mut expected_candidates = vec![format!("{first_id} (work)"), format!("{second_id} (2)")];
    expected_candidates.sort_unstable();
    assert_eq!(
        candidate_lines, expected_candidates,
        "full stderr: {stderr:?}"
    );

    let resolved = run_steg(
        &["pane", "show", &format!("work:1.{pane_name}"), "--json"],
        &socket,
    );
    assert_eq!(
        resolved.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&resolved.stderr)
    );
    assert_eq!(
        json_field(&resolved, "id").as_deref(),
        Some(pane_id.as_str())
    );
}

/// R9 item 2, and item 5 of the previous parser task's own reviews: a
/// bare position with no tab in scope has no scope-free form at all, so
/// the refusal completes it into one real `session:tab.pane` target,
/// typed back here and confirmed to resolve to the exact pane the
/// position named.
#[test]
fn pane_show_with_a_bare_position_and_no_tab_completes_it_into_a_working_example() {
    let (_socket_dir, socket) = scoped_socket_path("target-errors-position.sock");
    let _server_guard = ServerAtSocket(socket.clone());

    let created = run_steg(&["session", "new", "--label", "work", "--json"], &socket);
    assert_eq!(created.status.code(), Some(0));

    let panes = run_steg(&["pane", "list", "work:1", "--json"], &socket);
    let first_pane = json_array(&panes)[0]["id"].as_str().unwrap().to_owned();

    // `@`-marked (R3), not the bare id: `pane.split` changes something,
    // so with no context at all it needs a target that resolves on its
    // own, scope-free - the same reason `pane.close` above needs a full
    // `session:tab.pane` target rather than a bare one.
    let split = run_steg(
        &[
            "pane",
            "split",
            "--direction",
            "right",
            &format!("@{first_pane}"),
        ],
        &socket,
    );
    assert_eq!(
        split.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&split.stderr)
    );
    let second_pane = String::from_utf8_lossy(&split.stdout).trim().to_owned();

    let attempt = run_steg(&["pane", "show", "2"], &socket);
    assert_refusal(
        &attempt,
        2,
        "target `2` has no tab, and this connection has no tab context to fall back on: give \
         an explicit session:tab prefix, such as `work:1.2`",
    );

    let resolved = run_steg(&["pane", "show", "work:1.2", "--json"], &socket);
    assert_eq!(
        resolved.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&resolved.stderr)
    );
    assert_eq!(
        json_field(&resolved, "id").as_deref(),
        Some(second_pane.as_str()),
        "position 2 within tab 1 of session work should be the pane just split off"
    );
}

/// Item 4 of the previous parser task's own reviews: a bare, unmarked
/// full identifier with no tab in scope points at the one concrete
/// alternative that already exists for it - the same identifier, typed
/// again with a leading `@` - resolving scope-free, typed back here.
#[test]
fn pane_show_with_a_bare_identifier_and_no_tab_points_at_the_sigil_form() {
    let (_socket_dir, socket) = scoped_socket_path("target-errors-identifier.sock");
    let _server_guard = ServerAtSocket(socket.clone());

    let created = run_steg(&["session", "new", "--json"], &socket);
    assert_eq!(created.status.code(), Some(0));
    let session_id = json_field(&created, "id").expect("session.new carries an id");

    let panes = run_steg(
        &["pane", "list", &format!("{session_id}:1"), "--json"],
        &socket,
    );
    let pane_id = json_array(&panes)[0]["id"].as_str().unwrap().to_owned();

    let attempt = run_steg(&["pane", "show", &pane_id], &socket);
    assert_refusal(
        &attempt,
        2,
        &format!(
            "target `{pane_id}` has no tab, and this connection has no tab context to fall \
             back on: try `@{pane_id}` instead, which resolves from anywhere with no tab \
             needed"
        ),
    );

    let resolved = run_steg(&["pane", "show", &format!("@{pane_id}"), "--json"], &socket);
    assert_eq!(
        resolved.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&resolved.stderr)
    );
    assert_eq!(
        json_field(&resolved, "id").as_deref(),
        Some(pane_id.as_str())
    );
}

/// Item 1 of the previous parser task's own reviews: a sigil whose own
/// text after `@` cannot be read as hexadecimal at all says so
/// directly, never the "matches nothing among 0 candidate(s)" text a
/// real, failed search gives, which would read as though a search ran
/// and found nothing. No suggestion is offered (none exists: the
/// problem is the text itself, not a missing scope), so there is
/// nothing to type back here.
#[test]
fn pane_show_with_a_malformed_sigil_names_the_problem_not_a_false_search() {
    let (_socket_dir, socket) = scoped_socket_path("target-errors-malformed-sigil.sock");
    let _server_guard = ServerAtSocket(socket.clone());

    let created = run_steg(&["session", "new", "--json"], &socket);
    assert_eq!(created.status.code(), Some(0));

    let attempt = run_steg(&["pane", "show", "@zz"], &socket);
    assert_refusal(
        &attempt,
        3,
        "the text after '@' in `@zz` is not hexadecimal, so it cannot be read as an identifier",
    );
}

/// Item 2 of the previous parser task's own reviews: a bare name
/// matching no pane anywhere on the server reports how many it actually
/// searched - two real panes here - not a hardcoded "0" regardless of
/// what exists, and lists them as candidates (task 09's own
/// candidate-printing, confirmed still wired up).
#[test]
fn pane_show_with_a_bare_name_matching_nothing_reports_an_honest_candidate_count() {
    let (_socket_dir, socket) = scoped_socket_path("target-errors-honest-count.sock");
    let _server_guard = ServerAtSocket(socket.clone());

    let created = run_steg(&["session", "new", "--json"], &socket);
    assert_eq!(created.status.code(), Some(0));

    let panes = run_steg(&["pane", "list", "--json"], &socket);
    let first_pane = json_array(&panes)[0]["id"].as_str().unwrap().to_owned();
    let split = run_steg(
        &[
            "pane",
            "split",
            "--direction",
            "right",
            &format!("@{first_pane}"),
        ],
        &socket,
    );
    assert_eq!(split.status.code(), Some(0));
    let second_pane = String::from_utf8_lossy(&split.stdout).trim().to_owned();

    let attempt = run_steg(&["pane", "show", "nonsense123"], &socket);
    assert_refusal(
        &attempt,
        3,
        "\"nonsense123\" matches nothing among 2 candidate(s)",
    );

    let stderr = String::from_utf8_lossy(&attempt.stderr);
    let mut candidates: Vec<&str> = stderr.lines().skip(1).collect();
    candidates.sort_unstable();
    let mut expected = vec![first_pane.as_str(), second_pane.as_str()];
    expected.sort_unstable();
    assert_eq!(candidates, expected, "full stderr: {stderr:?}");
}

/// A separator with nothing before it says nothing (doc-2 section 4), so
/// `:2` and `.2` are completed as `2` is, and `2.1` behind a session. Every
/// target suggested is typed back.
#[test]
fn an_incomplete_target_is_completed_whatever_its_form() {
    let (_socket_dir, socket) = scoped_socket_path("target-errors-forms.sock");
    let _server_guard = ServerAtSocket(socket.clone());
    for args in [
        &["session", "new", "--label", "work"][..],
        &["session", "new", "--label", "other"],
        &["tab", "new", "other", "--label", "logs"],
    ] {
        assert_eq!(run_steg(args, &socket).status.code(), Some(0));
    }

    let missing = |part: &str, kind: &str, example: &str| {
        format!(
            "target `{part}` has no {kind}, and this connection has no {kind} context to fall \
             back on: give an explicit session:tab prefix, such as `{example}`"
        )
    };
    for (noun, part, kind, example) in [
        ("tab", "1", "session", "work:1"),
        ("tab", ":2", "session", "other:2"),
        ("tab", "logs", "session", "other:logs"),
        ("pane", ".1", "tab", "work:1.1"),
        ("pane", "2.1", "session", "other:2.1"),
        ("pane", "logs.1", "session", "other:logs.1"),
        ("pane", "other:1", "tab", "other:1.1"),
    ] {
        let refused = run_steg(&[noun, "show", part], &socket);
        assert_refusal(&refused, 2, &missing(part, kind, example));
        let typed_back = run_steg(&[noun, "show", example], &socket);
        assert_eq!(typed_back.status.code(), Some(0), "{noun} show {example}");
    }

    // A name that is nowhere gets no example, and the sessions there are.
    let nowhere = run_steg(&["tab", "show", "nosuch"], &socket);
    assert_eq!(nowhere.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&nowhere.stderr);
    assert!(!stderr.contains("such as"), "{stderr}");
    assert!(
        stderr.contains("(work)") && stderr.contains("(other)"),
        "{stderr}"
    );
}

/// doc-2 section 6: a target that matched nothing is 3, a command that ran
/// and could not is 1, and only a badly formed one is 2.
#[test]
fn a_refusal_has_the_status_of_what_went_wrong_and_says_it() {
    let (_socket_dir, socket) = scoped_socket_path("target-errors-statuses.sock");
    let _server_guard = ServerAtSocket(socket.clone());
    let created = run_steg(&["session", "new", "--label", "work"], &socket);
    assert_eq!(created.status.code(), Some(0));
    // No `--direction`: it splits to the right.
    let split = run_steg(&["pane", "split", "work:1.1"], &socket);
    assert_eq!(split.status.code(), Some(0));

    for (args, status, words) in [
        (
            &["session", "move", "work", "--position", "99"][..],
            2,
            "position 99 is out of range",
        ),
        (
            &[
                "pane",
                "resize",
                "work:1.1",
                "--direction",
                "right",
                "--by",
                "3",
            ],
            1,
            "has no size yet",
        ),
        (
            &[
                "tab",
                "declare-size",
                "work:1",
                "--columns",
                "80",
                "--rows",
                "24",
            ],
            1,
            "a command from the command line never has",
        ),
        (
            &[
                "pane",
                "declare-size",
                "work:1.1",
                "--columns",
                "80",
                "--rows",
                "24",
            ],
            1,
            "a command from the command line never has",
        ),
        (
            &["pane", "detach", "work:1.1"],
            1,
            "a command from the command line never has",
        ),
        (&["tab", "show", "work:+1"], 3, "matches nothing"),
        (
            &["pane", "show", "steg://other/@1"],
            2,
            "the only host steg:// knows is `local`",
        ),
        (
            &["server", "stop"],
            1,
            "1 session is open; use --force to stop anyway",
        ),
    ] {
        let refused = run_steg(args, &socket);
        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert_eq!(refused.status.code(), Some(status), "{args:?}: {stderr}");
        assert!(stderr.contains(words), "{args:?}: {stderr}");
    }
}
