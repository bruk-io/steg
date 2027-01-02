//! Functional tests for [`Runtime`]: real programs on a real pty, driven
//! only through `Runtime::handle` (`.claude/rules/testing-rust.md`), the
//! way a real connection will call it once TASK-1.44/1.45 build the
//! socket. `crates/server/src/runtime/`'s own `#[cfg(test)]` modules
//! covers what only has access to `Runtime`'s private pieces (the
//! `apply_event`/`apply_size_changed` cascades, deterministically); this
//! file covers what a real client-shaped caller sees.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see dispatch/main.rs's own comment"
)]

mod support;

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use steg_sdk::{Description, ErrorCode, PaneId, Request, Response, SessionId, TabId, description};
use steg_server::{Context, LoginShell, RealLauncher, Runtime, ServerConfig};

/// How long any one real-pty test waits before failing with a message
/// instead of hanging a job on a misbehaving child (the same bound
/// `real_pty.rs` already uses).
const POLL_TIMEOUT: Duration = Duration::from_secs(20);
const POLL_INTERVAL: Duration = Duration::from_millis(20);

/// A tiny `force_grace` for every test in this file that does not itself
/// need a real window to measure against (TASK-1.78 §3) - the AC #4 stall
/// test builds its own `Runtime` with a deliberately long grace instead
/// (see that test), since a 30ms window would make "returned before the
/// window closed" scheduling noise, not evidence.
const TEST_GRACE: Duration = Duration::from_millis(30);

/// Bounded join (TASK-1.137) - the same shape `tests/support/mod.rs`'s
/// own `run_bounded` uses: a watcher thread does the real join(s), and
/// this only ever blocks on a channel with `POLL_TIMEOUT`, so a thread
/// that never finishes fails with a named message instead of hanging
/// the job. Not pulled from `support` itself: this file never opens a
/// socket, so it has no other reason to include that module.
fn join_bounded<T: Send + 'static>(what: &str, body: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(body());
    });
    rx.recv_timeout(POLL_TIMEOUT)
        .unwrap_or_else(|_| panic!("timed out after {POLL_TIMEOUT:?} waiting for: {what}"))
}

/// A tiny `attach_tick` for every `Runtime::new` in this file that does
/// not itself need a real tick to measure against (TASK-1.47) - none of
/// this file's own tests attach to a pane.
const TEST_TICK: Duration = Duration::from_millis(1);

/// A deterministic `steg_kernel::RandomIndex` double, local to this file:
/// an integration test under `tests/` is its own compilation unit with
/// no access to `crate::runtime::testing` (`steg-server`'s own private,
/// `pub(super)`-scoped module) - `steg_kernel` itself is reachable here
/// only because it is already a regular dependency of `steg-server`
/// (Cargo makes a package's own dependencies available to its
/// integration tests too). A function, not a shared value, so one
/// test's own counter never starts somewhere other than zero because
/// another test running concurrently already advanced a shared
/// instance.
fn test_random() -> Arc<dyn steg_kernel::RandomIndex> {
    #[derive(Debug, Default)]
    struct TestRandom {
        counter: std::sync::atomic::AtomicUsize,
    }

    impl steg_kernel::RandomIndex for TestRandom {
        fn below(&self, n: usize) -> usize {
            self.counter
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                % n
        }
    }

    Arc::new(TestRandom::default())
}

/// A working `PATH` is required (TASK-1.87): `RealLauncher::spawn`'s own
/// `.env_clear()` means a `base_env` with none cannot resolve a relative
/// program name like `"sh"` - this test file's own ambient `PATH` is
/// fine to read here (a test, not production code). Shared by every
/// `LoginShell` this file builds (`runtime()`'s own call, and TASK-1.78's
/// own force-close tests below, each of which needs its own `Runtime`
/// built with its own `force_grace`, not the shared `runtime()` helper's
/// `TEST_GRACE`).
fn login_for_force_tests() -> LoginShell {
    LoginShell {
        argv0: "/bin/sh".to_string(),
        home: "/tmp".to_string(),
        user: None,
        base_env: vec![(
            std::ffi::OsString::from("PATH"),
            std::env::var_os("PATH").unwrap_or_default(),
        )],
    }
}

/// Shared by every test in this file that doesn't care which source of
/// entropy its `Runtime` mints a generated name from - `runtime()`'s own
/// fixed, deterministic double for everything above; the production
/// default (`ServerConfig::default().random`, built from `RealRandom`)
/// for the two tests at the bottom of this file that are specifically
/// about that source.
fn runtime_with_random(random: Arc<dyn steg_kernel::RandomIndex>) -> (Runtime, Description) {
    (
        Runtime::new(
            Arc::new(RealLauncher::default()),
            login_for_force_tests(),
            TEST_GRACE,
            TEST_TICK,
            random,
        ),
        description(),
    )
}

fn runtime() -> (Runtime, Description) {
    runtime_with_random(test_random())
}

/// No real session exists yet, so there is nothing to default to -
/// `session.new` itself never reads `Context` at all, and every other
/// method in these tests is given an explicit target instead of relying
/// on a default.
fn no_context() -> Context {
    Context::none()
}

fn request(method: &str, pairs: Vec<(&str, Value)>) -> Request {
    Request {
        method: method.to_string(),
        params: pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
    }
}

/// Builds an `api.call` of `target`, carrying `pairs` as the target
/// method's own parameters alongside the selector (review finding 1:
/// every one of these must reach `Runtime::start_and_dispatch` exactly
/// as a direct call would). The selector's own key is `method`
/// (TASK-1.81), not `target` - naming the parameter here `target` keeps
/// every one of this file's own call sites unchanged.
fn api_call(target: &str, mut pairs: Vec<(&str, Value)>) -> Request {
    pairs.insert(0, ("method", json!(target)));
    request("api.call", pairs)
}

fn ok(response: Response) -> Value {
    match response {
        Response::Ok(value) => value,
        Response::Error(error) => panic!("expected Response::Ok, got {error:?}"),
    }
}

fn err(response: Response) -> steg_sdk::ApiError {
    match response {
        Response::Error(error) => error,
        Response::Ok(value) => panic!("expected Response::Error, got {value}"),
    }
}

fn id_of(value: &Value) -> String {
    value["id"].as_str().unwrap().to_string()
}

/// Every session/tab/pane this `Runtime` currently holds, flattened to
/// one count - used to prove a rollback left nothing behind, without
/// `Runtime` exposing its tree to a test that only has the public API.
fn counts(runtime: &Runtime, api: &Description) -> (usize, usize) {
    let sessions = ok(runtime.handle(api, &no_context(), &request("session.list", vec![])));
    let sessions = sessions.as_array().unwrap();
    let mut panes = 0;
    for session in sessions {
        let session_id = session["id"].as_str().unwrap();
        let shown = ok(runtime.handle(
            api,
            &no_context(),
            &request("session.show", vec![("target", json!(session_id))]),
        ));
        let tab_id = shown["current_tab"].as_str().unwrap().to_string();
        // Every pane in the one tab a fresh session/tab always has (R94)
        // - these tests never build more than one tab deep, so position
        // 1 is always this tab's only or first pane, and polling further
        // positions would need `pane.list`, not built in this task.
        let context = Context {
            default_session: Some(session_id.parse().unwrap()),
            default_tab: Some(tab_id.parse().unwrap()),
            default_pane: Some(PaneId::from_raw(0)),
        };
        if matches!(
            runtime.handle(
                api,
                &context,
                &request("pane.show", vec![("target", json!("1"))])
            ),
            Response::Ok(_)
        ) {
            panes += 1;
        }
    }
    (sessions.len(), panes)
}

/// Blocks until `probe` returns `Some`, or panics after [`POLL_TIMEOUT`] -
/// used only to wait for a real program's own output to actually land in
/// a snapshot (`stty size`, printed asynchronously once the shell starts),
/// never to wait for this crate's own event delivery, which every other
/// test waits for with a bounded `recv_timeout` instead.
///
/// Bounded sleep-polling, not an event wait (review nit): there is no
/// event for "a snapshot's text changed" to wait on instead - `PaneEvent`
/// only ever carries `Exited`, and an event for a program's own output
/// landing is TASK-1.46's own gap, not this task's to close - so the
/// only alternative to polling the snapshot is blocking forever on text
/// that may never appear.
fn poll<T>(mut probe: impl FnMut() -> Option<T>) -> T {
    let start = std::time::Instant::now();
    loop {
        if let Some(value) = probe() {
            return value;
        }
        assert!(
            start.elapsed() < POLL_TIMEOUT,
            "condition never became true within {POLL_TIMEOUT:?}"
        );
        std::thread::sleep(POLL_INTERVAL);
    }
}

// --- AC #1: starting -------------------------------------------------------

#[test]
fn session_new_with_a_command_starts_it_and_pane_show_reports_it_running_then_ended() {
    let (runtime, api) = runtime();

    let session = ok(runtime.handle(
        &api,
        &no_context(),
        &request(
            "session.new",
            vec![("program", json!(["sh", "-c", "exit 7"]))],
        ),
    ));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let shown = ok(runtime.handle(
        &api,
        &no_context(),
        &request("session.show", vec![("target", json!(id_of(&session)))]),
    ));
    let tab_id: TabId = shown["current_tab"].as_str().unwrap().parse().unwrap();
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    let record = poll(|| {
        let record = ok(runtime.handle(
            &api,
            &context,
            &request("pane.show", vec![("target", json!("1"))]),
        ));
        (record["program_status"] == json!("ended")).then_some(record)
    });

    assert_eq!(record["program_status"], json!("ended"));
    assert_eq!(record["exit_code"], json!(7));
    assert_eq!(record["program"], json!("sh -c exit 7"));
}

#[test]
fn pane_split_with_no_program_or_cwd_runs_the_login_shell_at_home() {
    let (runtime, api) = runtime();
    let session = ok(runtime.handle(&api, &no_context(), &request("session.new", vec![])));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let shown = ok(runtime.handle(
        &api,
        &no_context(),
        &request("session.show", vec![("target", json!(id_of(&session)))]),
    ));
    let tab_id: TabId = shown["current_tab"].as_str().unwrap().parse().unwrap();
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    let record = ok(runtime.handle(
        &api,
        &context,
        &request("pane.show", vec![("target", json!("1"))]),
    ));
    assert_eq!(record["program"], json!("shell"));
    assert_eq!(record["title"], json!("sh"), "the login shell's own name");
    assert_eq!(record["cwd"], json!("/tmp"));
    assert_eq!(record["program_status"], json!("running"));
}

#[test]
fn a_command_that_does_not_exist_fails_and_leaves_no_session_tab_or_pane_behind() {
    let (runtime, api) = runtime();
    let before = counts(&runtime, &api);

    let error = err(runtime.handle(
        &api,
        &no_context(),
        &request(
            "session.new",
            vec![("program", json!(["steg-this-does-not-exist-anywhere"]))],
        ),
    ));

    assert_eq!(error.code, ErrorCode::ProgramFailed);
    assert_eq!(
        counts(&runtime, &api),
        before,
        "nothing should be left behind"
    );
}

/// A launcher whose open step always fails - the shape `.claude/rules/
/// testing-rust.md` asks for (a small type implementing the same trait,
/// holding its state in plain fields, not a mock of anything), standing
/// in for `RealLauncher`'s own open step exhausting every retry attempt
/// (TASK-1.112, AC #3). From `Runtime`'s own point of view these are the
/// identical shape: `ProgramLauncher::spawn` returning `Err` once,
/// synchronously, before anything about the pane exists at all - so this
/// proves the same clean-failure-and-rollback path without needing a
/// real, contrived cross-process race to land on cue inside one test.
#[derive(Debug, Default)]
struct AlwaysFailsToOpenLauncher;

impl steg_server::ProgramLauncher for AlwaysFailsToOpenLauncher {
    fn spawn(
        &self,
        _spec: &steg_server::LaunchSpec,
    ) -> Result<steg_server::SpawnedProgram, steg_server::Error> {
        Err(steg_server::Error::Pty(
            "failed to openpty after 5 attempt(s): simulated exhaustion (TASK-1.112's own test)"
                .into(),
        ))
    }
}

/// AC #3: the open step itself exhausting every attempt (not a bad
/// command reaching `spawn_command`, which the test above this one
/// already covers through the real launcher) still fails cleanly -
/// `ProgramFailed`, and the rollback that already exists for a bad
/// command (`Runtime::start_and_dispatch`'s own `rollback_mint`, read
/// directly: it runs on *any* `Err` from `pane::start`, not one specific
/// to how the error arose) leaves nothing behind here either.
///
/// Control, recorded as a pair of pull request comments, both ways: with
/// `rollback_mint`'s own call site in `runtime/start.rs` temporarily commented
/// out, this test fails (`counts` differs) - restored, it passes.
#[test]
fn a_panes_pty_that_cannot_be_opened_after_every_attempt_fails_cleanly_and_leaves_nothing_behind() {
    let runtime = Runtime::new(
        Arc::new(AlwaysFailsToOpenLauncher),
        login_for_force_tests(),
        TEST_GRACE,
        TEST_TICK,
        test_random(),
    );
    let api = description();
    let before = counts(&runtime, &api);

    let error = err(runtime.handle(&api, &no_context(), &request("session.new", vec![])));

    assert_eq!(error.code, ErrorCode::ProgramFailed);
    assert_eq!(
        counts(&runtime, &api),
        before,
        "nothing should be left behind when the open step itself exhausts every attempt"
    );
}

#[test]
fn tab_new_with_a_bad_command_leaves_no_new_tab_or_pane_behind() {
    let (runtime, api) = runtime();
    let session = ok(runtime.handle(&api, &no_context(), &request("session.new", vec![])));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(TabId::from_raw(0)),
        default_pane: Some(PaneId::from_raw(0)),
    };
    let before = counts(&runtime, &api);

    let error = err(runtime.handle(
        &api,
        &context,
        &request(
            "tab.new",
            vec![
                ("target", json!(id_of(&session))),
                ("program", json!(["steg-this-does-not-exist-anywhere"])),
            ],
        ),
    ));

    assert_eq!(error.code, ErrorCode::ProgramFailed);
    assert_eq!(counts(&runtime, &api), before);
}

#[test]
fn pane_split_with_a_bad_command_leaves_no_new_pane_behind() {
    let (runtime, api) = runtime();
    let session = ok(runtime.handle(&api, &no_context(), &request("session.new", vec![])));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let shown = ok(runtime.handle(
        &api,
        &no_context(),
        &request("session.show", vec![("target", json!(id_of(&session)))]),
    ));
    let tab_id: TabId = shown["current_tab"].as_str().unwrap().parse().unwrap();
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };
    let before = counts(&runtime, &api);

    let error = err(runtime.handle(
        &api,
        &context,
        &request(
            "pane.split",
            vec![
                ("target", json!("1")),
                ("direction", json!("right")),
                ("program", json!(["steg-this-does-not-exist-anywhere"])),
            ],
        ),
    ));

    assert_eq!(error.code, ErrorCode::ProgramFailed);
    assert_eq!(counts(&runtime, &api), before);
}

// --- AC #4: the refusal, and --force's stated gap --------------------------

fn session_with_a_long_running_pane(runtime: &Runtime, api: &Description) -> (SessionId, TabId) {
    let session = ok(runtime.handle(
        api,
        &no_context(),
        &request(
            "session.new",
            vec![("program", json!(["sh", "-c", "sleep 100"]))],
        ),
    ));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let shown = ok(runtime.handle(
        api,
        &no_context(),
        &request("session.show", vec![("target", json!(id_of(&session)))]),
    ));
    let tab_id: TabId = shown["current_tab"].as_str().unwrap().parse().unwrap();
    (session_id, tab_id)
}

#[test]
fn pane_close_refuses_while_its_program_is_running_and_touches_nothing() {
    let (runtime, api) = runtime();
    let (session_id, tab_id) = session_with_a_long_running_pane(&runtime, &api);
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };
    let before = counts(&runtime, &api);

    let error = err(runtime.handle(
        &api,
        &context,
        &request("pane.close", vec![("target", json!("1"))]),
    ));

    assert_eq!(error.code, ErrorCode::ProgramRunning);
    assert_eq!(counts(&runtime, &api), before);
    // Still there, and still running - not partially closed.
    let shown = ok(runtime.handle(
        &api,
        &context,
        &request("pane.show", vec![("target", json!("1"))]),
    ));
    assert_eq!(shown["program_status"], json!("running"));
}

#[test]
fn tab_close_refuses_while_any_of_its_panes_is_running() {
    let (runtime, api) = runtime();
    let (session_id, tab_id) = session_with_a_long_running_pane(&runtime, &api);
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };
    // A second, already-ended pane in the same tab - the refusal must
    // still trigger because of the *other* pane, not only when every
    // pane is running.
    ok(runtime.handle(
        &api,
        &context,
        &request(
            "pane.split",
            vec![
                ("target", json!("1")),
                ("direction", json!("right")),
                ("program", json!(["sh", "-c", "exit 0"])),
            ],
        ),
    ));
    let before = counts(&runtime, &api);

    let error = err(runtime.handle(
        &api,
        &context,
        &request("tab.close", vec![("target", json!(tab_id.to_string()))]),
    ));

    assert_eq!(error.code, ErrorCode::ProgramRunning);
    assert_eq!(counts(&runtime, &api), before);
}

#[test]
fn session_close_refuses_while_any_pane_in_any_of_its_tabs_is_running() {
    let (runtime, api) = runtime();
    let (session_id, _tab_id) = session_with_a_long_running_pane(&runtime, &api);
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(TabId::from_raw(0)),
        default_pane: Some(PaneId::from_raw(0)),
    };
    let before = counts(&runtime, &api);

    let error = err(runtime.handle(
        &api,
        &context,
        &request(
            "session.close",
            vec![("target", json!(id_of_session(session_id)))],
        ),
    ));

    assert_eq!(error.code, ErrorCode::ProgramRunning);
    assert_eq!(counts(&runtime, &api), before);
}

fn id_of_session(id: SessionId) -> String {
    id.to_string()
}

// --- closing-an-idle-pane/02: a shell pane's own close rule ---------------

/// A fresh, empty `$HOME`, with no `.zshrc`/`.zshenv` of its own - the
/// same precaution `crate::runtime::start`'s own `ThrowawayHome` already
/// takes (`a_shell_pane_started_with_a_real_zsh_sources_the_persons_
/// own_zshrc`'s own doc explains why): a bare-invoked `zsh`, attached to
/// a real pty with no arguments, detects itself as interactive and
/// sources the person's own `.zshrc` - found out here the hard way,
/// first-hand: without this, that is *this machine's own developer*
/// `.zshrc`, not a controlled fixture, and its own startup hooks (a
/// prompt, completion, a version manager's activation) fork helper
/// processes that transiently hold the pty's foreground process group
/// for reasons that have nothing to do with anything this file ever
/// sent.
///
/// Its one file turns `HASH_DIRS` off. A pane has the running program's own directory first in
/// `PATH`, which here is cargo's `deps`: build output, hundreds of thousands of files in a
/// checkout that has been used for a while. zsh reads every name in it before its first command,
/// which `/etc/zshrc` already runs, so a shell took seconds to reach its prompt, and longer than
/// this file waits on a busy machine.
struct ThrowawayZshHome {
    path: std::path::PathBuf,
}

impl ThrowawayZshHome {
    fn new() -> Self {
        static UNIQUE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unique = UNIQUE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "steg-close-rule-zsh-home-{}-{unique}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join(".zshenv"), "unsetopt HASH_DIRS\n").unwrap();
        Self { path }
    }

    /// A second `LoginShell`, pointed at a real `zsh` (closing-an-idle-
    /// pane's own spec, "The foreground-job check": `/bin/zsh` is the
    /// shell its design confirmed has job control on the moment it
    /// starts, bare-invoked into a fresh pty - never this file's own
    /// shared `login_for_force_tests()`, which is `/bin/sh`, the shell
    /// whose behaviour here the spec never confirmed), with `HOME`
    /// pointed at this fixture's own directory rather than left
    /// unset (which would fall back to this machine's real account).
    fn login(&self) -> LoginShell {
        LoginShell {
            argv0: "/bin/zsh".to_string(),
            home: self.path.to_str().unwrap().to_string(),
            user: None,
            base_env: vec![
                (
                    std::ffi::OsString::from("HOME"),
                    std::ffi::OsString::from(self.path.as_os_str()),
                ),
                (
                    std::ffi::OsString::from("PATH"),
                    std::env::var_os("PATH").unwrap_or_default(),
                ),
            ],
        }
    }
}

impl Drop for ThrowawayZshHome {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// A plain shell pane (no `program`) - `closing-an-idle-pane`'s own
/// R1/R2 branch, as opposed to [`session_with_a_long_running_pane`]'s
/// command pane (R3's).
fn session_with_a_shell_pane(runtime: &Runtime, api: &Description) -> (SessionId, TabId) {
    let session = ok(runtime.handle(api, &no_context(), &request("session.new", vec![])));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let shown = ok(runtime.handle(
        api,
        &no_context(),
        &request("session.show", vec![("target", json!(id_of(&session)))]),
    ));
    let tab_id: TabId = shown["current_tab"].as_str().unwrap().parse().unwrap();
    (session_id, tab_id)
}

/// `pane.capture`'s own reply is a bare string (`Runtime::capture_and_
/// dispatch`), not an object - read it out the same way every call site
/// below needs to.
fn capture_text(runtime: &Runtime, api: &Description, context: &Context) -> String {
    ok(runtime.handle(
        api,
        context,
        &request("pane.capture", vec![("target", json!("1"))]),
    ))
    .as_str()
    .expect("pane.capture answers a plain string")
    .to_string()
}

/// Polls `pane.capture` (bounded, `.claude/rules/testing-rust.md`: never
/// a bare sleep-to-wait) until its text contains `marker` - the same
/// "wait for a marker in the screen" shape `tests/pane_capture.rs`'s and
/// `tests/pane_send.rs`'s own `wait_for_marker` use, over this file's own
/// `Runtime::handle`-only `pane.capture` instead of a real attached
/// stream.
fn wait_for_marker(runtime: &Runtime, api: &Description, context: &Context, marker: &str) {
    poll(|| {
        capture_text(runtime, api, context)
            .contains(marker)
            .then_some(())
    });
}

/// A shell pane running `sleep 100` in the foreground. Returns once the pane itself says that it
/// blocks a close, which `pane.show` reads with the same check that refuses one.
///
/// The shell has printed a word of its own before `sleep` is typed: until it reads its input,
/// nothing it was sent is running, and a close is right to go through.
fn session_with_a_foreground_job(
    runtime: &Runtime,
    api: &Description,
) -> (SessionId, TabId, Context) {
    let context = shell_after(runtime, api, "echo 'shell'-'ready'", "shell-ready");
    type_line(runtime, api, &context, "sleep 100");
    // One read each time: the job can start between two, which then rightly differ.
    poll(|| {
        let show = request("pane.show", vec![("target", json!("1"))]);
        let shown = ok(runtime.handle(api, &context, &show));
        (shown["blocks_close"] == json!(true)).then_some(())
    });
    (
        context.default_session.unwrap(),
        context.default_tab.unwrap(),
        context,
    )
}

/// R1, R2: the three login-shell-dependent behaviours the spec's design
/// names, each on its own fresh session/pane (a plain close consumes
/// the pane, so the three cannot share one) - run once per login shell
/// by this file's own two `#[test]` wrappers below, which must see the
/// same outcome from both (the task's own stop-and-report clause if they
/// ever do not).
fn close_rule_behaviours_for_login(login: LoginShell) {
    // 1. An idle shell closes with no `--force` (R1).
    {
        let runtime = Runtime::new(
            Arc::new(RealLauncher::default()),
            login.clone(),
            TEST_GRACE,
            TEST_TICK,
            test_random(),
        );
        let api = description();
        let (session_id, tab_id) = session_with_a_shell_pane(&runtime, &api);
        let context = Context {
            default_session: Some(session_id),
            default_tab: Some(tab_id),
            default_pane: Some(PaneId::from_raw(0)),
        };

        ok(runtime.handle(
            &api,
            &context,
            &request("pane.close", vec![("target", json!("1"))]),
        ));
    }

    // 2. A foreground job refuses, and is still running afterwards (R2).
    {
        let runtime = Runtime::new(
            Arc::new(RealLauncher::default()),
            login.clone(),
            TEST_GRACE,
            TEST_TICK,
            test_random(),
        );
        let api = description();
        let (_session_id, _tab_id, context) = session_with_a_foreground_job(&runtime, &api);

        // Still running afterwards - polled across several more
        // attempts, not asserted once (`.claude/rules/testing.md`): a
        // single refusal would not tell "the job is really running"
        // apart from "the one close call happened to land mid-race."
        for _ in 0..5 {
            let error = err(runtime.handle(
                &api,
                &context,
                &request("pane.close", vec![("target", json!("1"))]),
            ));
            assert_eq!(error.code, ErrorCode::ProgramRunning);
            std::thread::sleep(POLL_INTERVAL);
        }

        // Cleanup: end the real `sleep` rather than leaving it behind.
        ok(runtime.handle(
            &api,
            &context,
            &request(
                "pane.close",
                vec![("target", json!("1")), ("force", json!(true))],
            ),
        ));
    }

    // 3. A background-only job closes clean, once the shell is back at
    // its own prompt (R1).
    {
        let runtime = Runtime::new(
            Arc::new(RealLauncher::default()),
            login.clone(),
            TEST_GRACE,
            TEST_TICK,
            test_random(),
        );
        let api = description();
        // One line, not two: `cmd &` hands the pty back to the shell at
        // once, so the `echo` right after it runs as soon as the shell
        // is back at its own prompt, giving a marker to poll for that
        // needs no assumption about this shell's own prompt string.
        let line = "sleep 100 & echo 'back'-'ground'";
        let context = shell_after(&runtime, &api, line, "back-ground");

        ok(runtime.handle(
            &api,
            &context,
            &request("pane.close", vec![("target", json!("1"))]),
        ));
    }
}

#[test]
fn close_rule_matches_for_a_real_zsh() {
    // `home` must outlive the call below: its own directory is what
    // `login()`'s `HOME` points at, read once when each pane's `zsh`
    // actually starts.
    let home = ThrowawayZshHome::new();
    close_rule_behaviours_for_login(home.login());
}

#[test]
fn close_rule_matches_for_a_real_sh() {
    close_rule_behaviours_for_login(login_for_force_tests());
}

/// R3: the two branches `close_and_dispatch` picks between really
/// differ for the same reason (a foreground `sleep 100`), inside the
/// very same tab, through the very same close check - not just two
/// separate tests that could coincidentally agree. A command pane's own
/// program (`closes_on_exit() == false`) still refuses exactly as
/// before this task (`program_status() == Running`, unchanged); a shell
/// pane beside it, idle, closes clean (R1) - `has_foreground_job` is
/// never even consulted for the first, and `program_status` is never
/// consulted for the second. The three pre-existing refusal tests
/// above (`pane_close_refuses_while_its_program_is_running_and_touches_
/// nothing` and its siblings) already prove the command-pane branch on
/// its own and stay green, unmodified, by this task (the plan's own C3
/// finding: they never exercised a shell pane's refusal to begin with,
/// so nothing there needed moving).
///
/// Negative control for this test (recorded on the pull request):
/// deciding every pane by `has_foreground_job` alone, instead of
/// branching on `closes_on_exit` first, must make the command pane's
/// own refusal below fail - `sh -c "sleep 100"` execs `sleep` in place
/// (the same pid the pane started with), so `has_foreground_job` would
/// then read this pane as idle.
#[test]
fn a_command_panes_foreground_job_still_refuses_unlike_a_shell_pane_in_the_same_tab() {
    let (runtime, api) = runtime();
    let session = ok(runtime.handle(
        &api,
        &no_context(),
        &request(
            "session.new",
            vec![("program", json!(["sh", "-c", "sleep 100"]))],
        ),
    ));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let shown = ok(runtime.handle(
        &api,
        &no_context(),
        &request("session.show", vec![("target", json!(id_of(&session)))]),
    ));
    let tab_id: TabId = shown["current_tab"].as_str().unwrap().parse().unwrap();
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    // A second, idle shell pane in the same tab - R1's own branch,
    // right beside the command pane's R3 branch.
    ok(runtime.handle(
        &api,
        &context,
        &request(
            "pane.split",
            vec![("target", json!("1")), ("direction", json!("right"))],
        ),
    ));

    let error = err(runtime.handle(
        &api,
        &context,
        &request("pane.close", vec![("target", json!("1"))]),
    ));
    assert_eq!(error.code, ErrorCode::ProgramRunning);

    ok(runtime.handle(
        &api,
        &context,
        &request("pane.close", vec![("target", json!("2"))]),
    ));
}

/// `a-window-to-work-in` R40: whether pane 1 says it blocks a close, asserting that
/// `pane.show`, `pane.list` and both through `api.call` say the same.
fn says_it_blocks_a_close(runtime: &Runtime, api: &Description, context: &Context) -> Value {
    let read = |request: Request| ok(runtime.handle(api, context, &request));
    let shown = read(request("pane.show", vec![("target", json!("1"))]))["blocks_close"].clone();
    for other in [
        &read(api_call("pane.show", vec![("target", json!("1"))])),
        &read(request("pane.list", vec![]))[0],
        &read(api_call("pane.list", vec![]))[0],
    ] {
        assert_eq!(other["blocks_close"], shown);
    }
    shown
}

/// Asserts that pane 1 says `blocks`, and that a plain close then does what it said.
fn assert_a_close_does_what_the_record_says(
    runtime: &Runtime,
    api: &Description,
    context: &Context,
    blocks: bool,
) {
    assert_eq!(says_it_blocks_a_close(runtime, api, context), json!(blocks));
    let closed = runtime.handle(
        api,
        context,
        &request("pane.close", vec![("target", json!("1"))]),
    );
    if blocks {
        assert_eq!(err(closed).code, ErrorCode::ProgramRunning);
    } else {
        ok(closed);
    }
}

fn context_of((session, tab): (SessionId, TabId)) -> Context {
    Context {
        default_session: Some(session),
        default_tab: Some(tab),
        default_pane: Some(PaneId::from_raw(0)),
    }
}

/// A shell that has read `line` and printed `marker`, which `line` must not spell out: the
/// terminal echoes what is typed.
fn shell_after(runtime: &Runtime, api: &Description, line: &str, marker: &str) -> Context {
    assert!(!line.contains(marker));
    let context = context_of(session_with_a_shell_pane(runtime, api));
    type_line(runtime, api, &context, line);
    wait_for_marker(runtime, api, &context, marker);
    context
}

fn type_line(runtime: &Runtime, api: &Description, context: &Context, line: &str) {
    let text = json!(format!("{line}\n"));
    ok(runtime.handle(
        api,
        context,
        &request("pane.send", vec![("target", json!("1")), ("text", text)]),
    ));
}

#[test]
fn an_idle_shell_says_a_close_goes_through() {
    let (runtime, api) = runtime();
    let context = shell_after(&runtime, &api, "echo 'shell'-'ready'", "shell-ready");

    assert_a_close_does_what_the_record_says(&runtime, &api, &context, false);
}

/// `/bin/sh` here has no shell integration, so no mark says a command is running.
#[test]
fn a_shell_with_a_foreground_job_and_no_marks_says_a_close_is_refused() {
    let (runtime, api) = runtime();
    let (_, _, context) = session_with_a_foreground_job(&runtime, &api);

    assert_a_close_does_what_the_record_says(&runtime, &api, &context, true);
}

#[test]
fn a_shell_with_only_a_background_job_says_a_close_goes_through() {
    let (runtime, api) = runtime();
    let line = "sleep 100 & echo 'back'-'ground'";
    let context = shell_after(&runtime, &api, line, "back-ground");

    assert_a_close_does_what_the_record_says(&runtime, &api, &context, false);
}

#[test]
fn a_running_command_says_a_close_is_refused() {
    let (runtime, api) = runtime();
    let context = context_of(session_with_a_long_running_pane(&runtime, &api));

    assert_a_close_does_what_the_record_says(&runtime, &api, &context, true);
}

#[test]
fn an_ended_command_says_a_close_goes_through() {
    let (runtime, api) = runtime();
    let session = ok(runtime.handle(
        &api,
        &no_context(),
        &request("session.new", vec![("program", json!(["true"]))]),
    ));
    let target = vec![("target", json!(id_of(&session)))];
    let shown = ok(runtime.handle(&api, &no_context(), &request("session.show", target)));
    let tab = shown["current_tab"].as_str().unwrap().parse().unwrap();
    let context = context_of((id_of(&session).parse().unwrap(), tab));
    poll(|| {
        let shown = ok(runtime.handle(
            &api,
            &context,
            &request("pane.show", vec![("target", json!("1"))]),
        ));
        (shown["program_status"] == json!("ended")).then_some(())
    });

    assert_a_close_does_what_the_record_says(&runtime, &api, &context, false);
}

/// R4: `tab.close`/`session.close` apply R1 and R2 the same way `pane.
/// close` does, per pane in their own scope - `panes_in_close_scope`
/// unchanged, only `close_and_dispatch`'s own per-pane check reused.
#[test]
fn tab_close_with_only_an_idle_shell_pane_closes_with_no_force() {
    let (runtime, api) = runtime();
    let (session_id, tab_id) = session_with_a_shell_pane(&runtime, &api);
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    ok(runtime.handle(
        &api,
        &context,
        &request("tab.close", vec![("target", json!(tab_id.to_string()))]),
    ));
}

#[test]
fn session_close_with_only_an_idle_shell_pane_closes_with_no_force() {
    let (runtime, api) = runtime();
    let (session_id, _tab_id) = session_with_a_shell_pane(&runtime, &api);
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(TabId::from_raw(0)),
        default_pane: Some(PaneId::from_raw(0)),
    };

    ok(runtime.handle(
        &api,
        &context,
        &request(
            "session.close",
            vec![("target", json!(id_of_session(session_id)))],
        ),
    ));
}

/// R4: a tab with a foreground job in one of several panes does not
/// close, mirroring R2 one level up - its own negative control, the
/// same mechanism as R2's own (recorded on the pull request): with
/// `close_and_dispatch`'s `has_foreground_job` check removed and the
/// old `any_pane_running`-only check left in its place, this must be
/// seen to succeed instead of refusing.
#[test]
fn tab_close_refuses_while_one_of_its_panes_has_a_foreground_job() {
    let (runtime, api) = runtime();
    let (_session_id, tab_id, context) = session_with_a_foreground_job(&runtime, &api);

    // A second, already-idle pane in the same tab - the refusal must
    // still trigger because of the *other* pane, not only when every
    // pane in the tab is blocking.
    ok(runtime.handle(
        &api,
        &context,
        &request(
            "pane.split",
            vec![("target", json!("1")), ("direction", json!("right"))],
        ),
    ));

    let error = err(runtime.handle(
        &api,
        &context,
        &request("tab.close", vec![("target", json!(tab_id.to_string()))]),
    ));
    assert_eq!(error.code, ErrorCode::ProgramRunning);

    // Cleanup: end the real `sleep` rather than leaving it behind.
    ok(runtime.handle(
        &api,
        &context,
        &request(
            "tab.close",
            vec![
                ("target", json!(tab_id.to_string())),
                ("force", json!(true)),
            ],
        ),
    ));
}

#[test]
fn session_close_refuses_while_one_of_its_panes_has_a_foreground_job() {
    let (runtime, api) = runtime();
    let (session_id, _tab_id, context) = session_with_a_foreground_job(&runtime, &api);

    ok(runtime.handle(
        &api,
        &context,
        &request(
            "pane.split",
            vec![("target", json!("1")), ("direction", json!("right"))],
        ),
    ));

    let error = err(runtime.handle(
        &api,
        &context,
        &request(
            "session.close",
            vec![("target", json!(id_of_session(session_id)))],
        ),
    ));
    assert_eq!(error.code, ErrorCode::ProgramRunning);

    // Cleanup: end the real `sleep` rather than leaving it behind.
    ok(runtime.handle(
        &api,
        &context,
        &request(
            "session.close",
            vec![
                ("target", json!(id_of_session(session_id))),
                ("force", json!(true)),
            ],
        ),
    ));
}

/// R5: `pane send` to an idle shell still succeeds - a regression test,
/// since this is existing, unchanged behaviour this task must not
/// break (`any_pane_running`, which `pane.send`'s own refusal still
/// calls exactly as before, is untouched, in body and in meaning).
/// Negative control (recorded on the pull request): pointing `pane.
/// send`'s own refusal at the new `has_foreground_job`-based check
/// instead of `any_pane_running` must make this fail - typing into an
/// idle shell would then be wrongly refused.
#[test]
fn pane_send_to_an_idle_shell_pane_still_succeeds() {
    let (runtime, api) = runtime();
    let (session_id, tab_id) = session_with_a_shell_pane(&runtime, &api);
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    ok(runtime.handle(
        &api,
        &context,
        &request(
            "pane.send",
            vec![("target", json!("1")), ("text", json!("echo hi\n"))],
        ),
    ));
}

/// Whether a process with this id still exists, reaped or not - the same
/// `kill -0` probe `crate::pane`'s own tests already use.
fn process_exists(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .status()
        .unwrap()
        .success()
}

/// Starts a session whose program reports its own pid by writing it to a
/// real file, then `exec`s into `then` - the pid stays the same across
/// that `exec`, so this is the pid of whatever ends up actually running.
/// A plain file, not a `PaneEvent`, because the pid itself is the one
/// thing no event carries - `Exited`, the only variant, is about the
/// *end* of a run, not its start.
fn session_with_a_pane_reporting_its_pid(
    runtime: &Runtime,
    api: &Description,
    then: &str,
) -> (SessionId, TabId, u32) {
    static UNIQUE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let unique = UNIQUE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let pid_file = std::env::temp_dir().join(format!(
        "steg-runtime-test-pid-{}-{unique}.pid",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&pid_file);

    let session = ok(runtime.handle(
        api,
        &no_context(),
        &request(
            "session.new",
            vec![(
                "program",
                json!([
                    "sh",
                    "-c",
                    format!("echo $$ > {} ; exec {then}", pid_file.display())
                ]),
            )],
        ),
    ));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let shown = ok(runtime.handle(
        api,
        &no_context(),
        &request("session.show", vec![("target", json!(id_of(&session)))]),
    ));
    let tab_id: TabId = shown["current_tab"].as_str().unwrap().parse().unwrap();

    let pid = poll(|| {
        std::fs::read_to_string(&pid_file)
            .ok()
            .and_then(|text| text.trim().parse().ok())
    });
    let _ = std::fs::remove_file(&pid_file);

    (session_id, tab_id, pid)
}

#[test]
fn pane_close_with_force_actually_ends_a_program_producing_output() {
    // AC #1: a program that is producing output (`yes`), not only a
    // silent one. The pane's own pid, read back from a real file, is what
    // proves the *process* ended, not only the tree entry.
    let (runtime, api) = runtime();
    let (session_id, tab_id, pid) =
        session_with_a_pane_reporting_its_pid(&runtime, &api, "yes >/dev/null");
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };
    assert!(process_exists(pid), "must be running before the force");

    ok(runtime.handle(
        &api,
        &context,
        &request(
            "pane.close",
            vec![("target", json!("1")), ("force", json!(true))],
        ),
    ));

    assert!(
        !process_exists(pid),
        "the program itself must be ended, not merely orphaned"
    );
    let sessions = ok(runtime.handle(&api, &no_context(), &request("session.list", vec![])));
    assert_eq!(
        sessions,
        json!([]),
        "the pane, its tab and its session (R94) are gone from the tree"
    );
}

#[test]
fn pane_close_with_force_actually_ends_a_silent_program() {
    // AC #1's other half: a program that prints nothing at all - the
    // case TASK-1.40 left (a silent program kept the relay blocked in
    // `read` and the child alive).
    let (runtime, api) = runtime();
    let (session_id, tab_id, pid) =
        session_with_a_pane_reporting_its_pid(&runtime, &api, "sleep 1000");
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };
    assert!(process_exists(pid), "must be running before the force");

    ok(runtime.handle(
        &api,
        &context,
        &request(
            "pane.close",
            vec![("target", json!("1")), ("force", json!(true))],
        ),
    ));

    assert!(
        !process_exists(pid),
        "a silent program must be ended too, not left running because it \
         never produced output for the relay thread to read"
    );
}

#[test]
fn pane_close_with_force_ends_a_program_that_traps_the_polite_signal() {
    // AC #2: the escalation, through the public path, not only `pane::
    // ending_tests`'s own direct-handle version - a program trapping the
    // polite signal is still ended, by the stated bound.
    let (runtime, api) = runtime();
    let (session_id, tab_id, pid) = session_with_a_pane_reporting_its_pid(
        &runtime,
        &api,
        "sh -c \"trap '' HUP; touch /tmp/steg-trap-ready-marker-$$ ; exec sleep 1000\"",
    );
    let marker = format!("/tmp/steg-trap-ready-marker-{pid}");
    poll(|| std::path::Path::new(&marker).exists().then_some(()));
    let _ = std::fs::remove_file(&marker);
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    ok(runtime.handle(
        &api,
        &context,
        &request(
            "pane.close",
            vec![("target", json!("1")), ("force", json!(true))],
        ),
    ));

    assert!(
        !process_exists(pid),
        "a program trapping the polite signal must still be ended, by escalating"
    );
}

#[test]
fn a_flooding_program_that_exits_by_itself_mid_grace_completes_promptly_as_a_regression() {
    // TASK-1.78's review, finding 1: a flooding program's own real exit,
    // arriving naturally during the grace window, must not be
    // misclassified as "still running" purely because its own backlog
    // of `PtyBytes` has not drained through the worker's queue yet -
    // which would otherwise cause a pointless `SIGKILL` and an extra
    // `ESCALATE_CONFIRM_TIMEOUT` wait (2s) on top of the grace period
    // itself. A deliberately long grace (3s) is what makes "it returned
    // promptly" a meaningful assertion rather than noise under the
    // *fixed* mechanism - but the review's second round found this is
    // not a proof: it still passes with `await_exit` routed back through
    // the worker's own queue, because the kernel's own pty buffer
    // throttles the writing shell well before a 20,000-line flood builds
    // the backlog this bug actually needs (confirmed by hand, recorded as
    // a check at the time, not hidden). A real, deterministic proof needs
    // a backlog this task does not depend on any OS buffering to build,
    // which is what `pane::ending_tests::await_exit_is_not_delayed_by_a_
    // backlog_on_the_workers_own_queue` (two separate handles, a real
    // 1,000,000-item backlog built directly through the handle's own
    // `send_input`) does instead - *that* test is this mechanism's actual
    // proof, with its own recorded negative control; this one is kept as
    // a realistic end-to-end regression only, named for exactly that.
    let grace = Duration::from_secs(3);
    let runtime = Runtime::new(
        Arc::new(RealLauncher::default()),
        login_for_force_tests(),
        grace,
        TEST_TICK,
        test_random(),
    );
    let api = description();
    // Floods a real backlog (20,000 lines through the pty, not a file -
    // confirmed by hand to take well under a second for a shell's own
    // builtin loop+echo) then exits on its own with a distinct code,
    // never signalled by this task's own mechanism at all.
    let session = ok(runtime.handle(
        &api,
        &no_context(),
        &request(
            "session.new",
            vec![(
                "program",
                json!([
                    "sh",
                    "-c",
                    "i=0; while [ $i -lt 20000 ]; do echo xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx; i=$((i+1)); done; exit 7"
                ]),
            )],
        ),
    ));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let shown = ok(runtime.handle(
        &api,
        &no_context(),
        &request("session.show", vec![("target", json!(id_of(&session)))]),
    ));
    let tab_id: TabId = shown["current_tab"].as_str().unwrap().parse().unwrap();
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    let start = std::time::Instant::now();
    ok(runtime.handle(
        &api,
        &context,
        &request(
            "pane.close",
            vec![("target", json!("1")), ("force", json!(true))],
        ),
    ));
    let elapsed = start.elapsed();

    assert!(
        elapsed < Duration::from_millis(1500),
        "force-closing a flooding program that had already exited on its \
         own took {elapsed:?} - close to the grace ({grace:?}) plus the \
         escalation-confirm margin would mean it was misclassified as a \
         straggler and needlessly killed"
    );
}

#[test]
fn tab_close_with_force_ends_every_program_in_scope_within_one_grace_window() {
    // Brief item 4: several running panes at once, over one *shared*
    // grace window, not one per pane. Every one of the four panes traps
    // the polite signal, so every one needs the escalation - a serial
    // "signal, wait the whole grace, escalate" loop would cost roughly
    // `4 * grace` at minimum; a shared window costs roughly one `grace`
    // regardless of how many panes. The grace here (1s) is
    // deliberately real, not `TEST_GRACE`'s usual 30ms: a bound tight
    // enough to separate "one window" from "four windows" needs a
    // window wide enough that scheduling noise cannot close the gap: a
    // hosted CI runner once took 1.09s with a 500ms grace.
    let grace = Duration::from_secs(1);
    let runtime = Runtime::new(
        Arc::new(RealLauncher::default()),
        login_for_force_tests(),
        grace,
        TEST_TICK,
        test_random(),
    );
    let api = description();

    // The marker file's own content is the pid (`echo $$`, not a bare
    // `touch`) - one file doubles as both "the trap is installed" and
    // "this is who to check for afterward", with no second file needed.
    fn trapping_pane_program(ready: &std::path::Path) -> Vec<String> {
        vec![
            "sh".to_string(),
            "-c".to_string(),
            format!(
                "trap '' HUP; echo $$ > {} ; exec sleep 1000",
                ready.display()
            ),
        ]
    }
    fn ready_marker(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "steg-tab-close-ready-{}-{tag}.marker",
            std::process::id()
        ))
    }

    let first_ready = ready_marker("0");
    let _ = std::fs::remove_file(&first_ready);
    let session = ok(runtime.handle(
        &api,
        &no_context(),
        &request(
            "session.new",
            vec![("program", json!(trapping_pane_program(&first_ready)))],
        ),
    ));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let shown = ok(runtime.handle(
        &api,
        &no_context(),
        &request("session.show", vec![("target", json!(id_of(&session)))]),
    ));
    let tab_id: TabId = shown["current_tab"].as_str().unwrap().parse().unwrap();
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    // Three more panes in the same tab, each its own real program,
    // trapping the polite signal too - `tab.close --force` has to end
    // all four, every one by escalating.
    let mut readies = vec![first_ready];
    for i in 1..4 {
        let ready = ready_marker(&i.to_string());
        let _ = std::fs::remove_file(&ready);
        ok(runtime.handle(
            &api,
            &context,
            &request(
                "pane.split",
                vec![
                    ("target", json!("1")),
                    ("direction", json!("right")),
                    ("program", json!(trapping_pane_program(&ready))),
                ],
            ),
        ));
        readies.push(ready);
    }
    // Every pane must have reached its own trap+marker before forcing,
    // the same race `pane::ending_tests`' own trapping test found and
    // fixed the same way - and each marker's own content is that pane's
    // real pid, read back for the dead-afterward check below.
    let pids: Vec<u32> = readies
        .iter()
        .map(|ready| {
            let pid = poll(|| {
                std::fs::read_to_string(ready)
                    .ok()
                    .and_then(|text| text.trim().parse().ok())
            });
            let _ = std::fs::remove_file(ready);
            pid
        })
        .collect();

    let start = std::time::Instant::now();
    ok(runtime.handle(
        &api,
        &context,
        &request(
            "tab.close",
            vec![
                ("target", json!(tab_id.to_string())),
                ("force", json!(true)),
            ],
        ),
    ));
    let elapsed = start.elapsed();

    assert!(
        elapsed < grace * 2,
        "ending four trapping panes at once took {elapsed:?}, more than \
         twice one grace window ({grace:?}) - the bound this task's own \
         force_end gives is one shared window regardless of pane count, \
         not `panes * grace`, which four of them would already exceed \
         on its own ({:?})",
        grace * 4
    );
    for pid in &pids {
        assert!(
            !process_exists(*pid),
            "pane with pid {pid} must actually be dead, not only removed from the tree"
        );
    }
    let sessions = ok(runtime.handle(&api, &no_context(), &request("session.list", vec![])));
    assert_eq!(
        sessions,
        json!([]),
        "the whole session closed with the tab (R94)"
    );
}

#[test]
fn session_close_with_force_ends_every_pane_of_every_tab() {
    // `session.close` itself, directly - `tab.close`'s own test above
    // already proves the one-grace-window bound this task's own
    // `force_end` gives either method; this proves `session.close`'s own
    // dispatch arm reaches the same `close_and_dispatch` wrapper, over a
    // session with two tabs, not only one.
    let (runtime, api) = runtime();
    let (session_id, tab_id, first_pid) =
        session_with_a_pane_reporting_its_pid(&runtime, &api, "sleep 1000");
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };
    let pid_file = std::env::temp_dir().join(format!(
        "steg-runtime-test-pid-second-tab-{}.pid",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&pid_file);
    ok(runtime.handle(
        &api,
        &context,
        &request(
            "tab.new",
            vec![(
                "program",
                json!([
                    "sh",
                    "-c",
                    format!("echo $$ > {} ; exec sleep 1000", pid_file.display())
                ]),
            )],
        ),
    ));
    let second_pid: u32 = poll(|| {
        std::fs::read_to_string(&pid_file)
            .ok()
            .and_then(|text| text.trim().parse().ok())
    });
    let _ = std::fs::remove_file(&pid_file);
    assert!(process_exists(first_pid));
    assert!(process_exists(second_pid));

    ok(runtime.handle(
        &api,
        &context,
        &request(
            "session.close",
            vec![
                ("target", json!(id_of_session(session_id))),
                ("force", json!(true)),
            ],
        ),
    ));

    assert!(!process_exists(first_pid));
    assert!(!process_exists(second_pid));
    let sessions = ok(runtime.handle(&api, &no_context(), &request("session.list", vec![])));
    assert_eq!(sessions, json!([]));
}

#[test]
fn pane_close_on_an_already_ended_pane_succeeds_without_force() {
    // A plain close (no `--force`) of a pane whose program had already
    // ended must succeed, not refuse - `ProgramRunning` only fires while
    // something genuinely is. This is the externally-observable half;
    // the idle-handle fix itself (TASK-1.78 §5, item 2 - a stale
    // `PaneHandle` and its worker thread, never visible through this
    // public API) is proven at the kernel-access level instead, in
    // `src/runtime/close.rs`'s own `#[cfg(test)]` module, where `state.panes`
    // can actually be read (DRAFT-1: this test's own assertions below
    // would pass identically with or without that fix, so it is not
    // offered as proof of it).
    let (runtime, api) = runtime();
    let session = ok(runtime.handle(
        &api,
        &no_context(),
        &request(
            "session.new",
            vec![("program", json!(["sh", "-c", "exit 0"]))],
        ),
    ));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let shown = ok(runtime.handle(
        &api,
        &no_context(),
        &request("session.show", vec![("target", json!(id_of(&session)))]),
    ));
    let tab_id: TabId = shown["current_tab"].as_str().unwrap().parse().unwrap();
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };
    // Waits for the real exit first (R97: a command pane stays), so the
    // program is genuinely `Ended`, not merely assumed to be by now.
    poll(|| {
        let shown = ok(runtime.handle(
            &api,
            &context,
            &request("pane.show", vec![("target", json!("1"))]),
        ));
        // TASK-1.89 renamed the clock-free fact this polls for to
        // `program_status` (`status` is now doc-11's richer value,
        // typed `Status`, which has no `"ended"` word at all).
        (shown["program_status"] == json!("ended")).then_some(())
    });

    // No `--force` needed - nothing is running, so this is the *plain*
    // close path, not the forced one, which is exactly the case the gap
    // was in.
    ok(runtime.handle(
        &api,
        &context,
        &request("pane.close", vec![("target", json!("1"))]),
    ));

    let sessions = ok(runtime.handle(&api, &no_context(), &request("session.list", vec![])));
    assert_eq!(sessions, json!([]));
}

#[test]
fn a_pane_being_forced_is_unreachable_by_another_request_meanwhile() {
    // AC #4's second clause, in full (TASK-1.78 §6): not only a second
    // `--force`, but *any* method naming the pane being forced - proven
    // with a deliberately long grace (see this test's own `runtime`, not
    // the shared tiny `TEST_GRACE`) and a trapping program, so the window
    // is wide enough for "refused at once, not after the grace" to be
    // real evidence rather than scheduling noise.
    let runtime = Runtime::new(
        Arc::new(RealLauncher::default()),
        login_for_force_tests(),
        Duration::from_secs(5),
        TEST_TICK,
        test_random(),
    );
    let api = description();
    let (session_id, tab_id, pid) = session_with_a_pane_reporting_its_pid(
        &runtime,
        &api,
        "sh -c \"trap '' HUP; touch /tmp/steg-unreachable-ready-$$ ; exec sleep 1000\"",
    );
    let marker = format!("/tmp/steg-unreachable-ready-{pid}");
    poll(|| std::path::Path::new(&marker).exists().then_some(()));
    let _ = std::fs::remove_file(&marker);
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    let runtime = std::sync::Arc::new(runtime);
    let forcing_context = context;
    let forced_runtime = std::sync::Arc::clone(&runtime);
    let forcing = std::thread::spawn(move || {
        forced_runtime.handle(
            &description(),
            &forcing_context,
            &request(
                "pane.close",
                vec![("target", json!("1")), ("force", json!(true))],
            ),
        )
    });

    // Give the forcing thread a moment to acquire the lock and start the
    // close - not a proof of ordering by itself (the second assertion
    // below, which checks the *response*, is), just enough that this
    // request is reasonably likely to land mid-force rather than before
    // it starts at all.
    std::thread::sleep(Duration::from_millis(50));
    let during = std::time::Instant::now();
    let meanwhile = runtime.handle(
        &api,
        &context,
        &request("pane.show", vec![("target", json!("1"))]),
    );
    let elapsed = during.elapsed();

    assert!(
        elapsed < Duration::from_secs(1),
        "a request for the pane being forced took {elapsed:?} - it must be \
         refused at once (the pane is already gone, close-first), never \
         stalled for the grace window"
    );
    assert!(
        matches!(meanwhile, Response::Error(_)),
        "the pane being forced must be unreachable, not shown as if nothing \
         were happening"
    );

    join_bounded(
        "the forcing thread to finish its force_end call",
        move || forcing.join().unwrap(),
    );
    assert!(!process_exists(pid));
}

/// TASK-1.78's review, finding 2: AC #4's "unreachable by any method"
/// guarantee was claimed for every method but tested only for
/// `pane.show` and a second `--force` - this covers every other method
/// that can name a pane: a plain `pane.close` (no `--force`), `pane.
/// split` (names an existing pane as its own source - the review's own
/// nit), `pane.swap`, `pane.move`, `pane.set`, `pane.unset`, `pane.
/// focus`. `pane.send`/`pane.capture`/`pane.wait` are left
/// out - not implemented yet (`dispatch/pane.rs`'s own `not_implemented_
/// yet` arms), so there is nothing here to prove unreachable. One
/// parameterised test, not seven separate ones, so a failure names the
/// method that let the forced pane through.
#[test]
fn a_pane_being_forced_is_unreachable_by_every_method_that_can_name_it() {
    let runtime = Runtime::new(
        Arc::new(RealLauncher::default()),
        login_for_force_tests(),
        Duration::from_secs(5),
        TEST_TICK,
        test_random(),
    );
    let api = description();
    let (session_id, tab_id, pid) = session_with_a_pane_reporting_its_pid(
        &runtime,
        &api,
        "sh -c \"trap '' HUP; touch /tmp/steg-method-coverage-ready-$$ ; exec sleep 1000\"",
    );
    let marker = format!("/tmp/steg-method-coverage-ready-{pid}");
    poll(|| std::path::Path::new(&marker).exists().then_some(()));
    let _ = std::fs::remove_file(&marker);
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    let runtime = std::sync::Arc::new(runtime);
    let forcing_context = context;
    let forced_runtime = std::sync::Arc::clone(&runtime);
    let forcing = std::thread::spawn(move || {
        forced_runtime.handle(
            &description(),
            &forcing_context,
            &request(
                "pane.close",
                vec![("target", json!("1")), ("force", json!(true))],
            ),
        )
    });
    std::thread::sleep(Duration::from_millis(50));

    let probes: Vec<(&str, Vec<(&str, Value)>)> = vec![
        ("pane.close", vec![("target", json!("1"))]),
        (
            "pane.split",
            vec![("target", json!("1")), ("direction", json!("right"))],
        ),
        (
            "pane.swap",
            vec![("target", json!("1")), ("with", json!("2"))],
        ),
        (
            "pane.move",
            vec![("target", json!("1")), ("to", json!("1"))],
        ),
        (
            "pane.set",
            vec![("target", json!("1")), ("label", json!("x"))],
        ),
        (
            "pane.unset",
            vec![("target", json!("1")), ("label", json!(true))],
        ),
        ("pane.focus", vec![("target", json!("1"))]),
    ];
    for (method, params) in probes {
        let during = std::time::Instant::now();
        let response = runtime.handle(&api, &context, &request(method, params));
        let elapsed = during.elapsed();

        assert!(
            elapsed < Duration::from_secs(1),
            "{method} against a pane being forced took {elapsed:?} - it \
             must be refused at once, never stalled for the grace window"
        );
        assert!(
            matches!(response, Response::Error(_)),
            "{method} must find the pane being forced unreachable, not \
             act on it as if nothing were happening"
        );
    }

    join_bounded(
        "the forcing thread to finish its force_end call",
        move || forcing.join().unwrap(),
    );
    assert!(!process_exists(pid));
}

/// The same guarantee, for a tab being forced: `tab.close` (plain), `tab.
/// move`, `tab.set`, `tab.unset`, `tab.focus`. `tab.list`/`tab.show` are
/// left out - not implemented yet.
#[test]
fn a_tab_being_forced_is_unreachable_by_every_method_that_can_name_it() {
    let runtime = Runtime::new(
        Arc::new(RealLauncher::default()),
        login_for_force_tests(),
        Duration::from_secs(5),
        TEST_TICK,
        test_random(),
    );
    let api = description();
    let (session_id, tab_id, pid) = session_with_a_pane_reporting_its_pid(
        &runtime,
        &api,
        "sh -c \"trap '' HUP; touch /tmp/steg-tab-coverage-ready-$$ ; exec sleep 1000\"",
    );
    let marker = format!("/tmp/steg-tab-coverage-ready-{pid}");
    poll(|| std::path::Path::new(&marker).exists().then_some(()));
    let _ = std::fs::remove_file(&marker);
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    let runtime = std::sync::Arc::new(runtime);
    let forcing_context = context;
    let forced_runtime = std::sync::Arc::clone(&runtime);
    let forcing = std::thread::spawn(move || {
        forced_runtime.handle(
            &description(),
            &forcing_context,
            &request(
                "tab.close",
                vec![("target", json!("1")), ("force", json!(true))],
            ),
        )
    });
    std::thread::sleep(Duration::from_millis(50));

    let probes: Vec<(&str, Vec<(&str, Value)>)> = vec![
        ("tab.close", vec![("target", json!("1"))]),
        ("tab.move", vec![("target", json!("1")), ("to", json!("1"))]),
        (
            "tab.set",
            vec![("target", json!("1")), ("label", json!("x"))],
        ),
        (
            "tab.unset",
            vec![("target", json!("1")), ("label", json!(true))],
        ),
        ("tab.focus", vec![("target", json!("1"))]),
    ];
    for (method, params) in probes {
        let during = std::time::Instant::now();
        let response = runtime.handle(&api, &context, &request(method, params));
        let elapsed = during.elapsed();

        assert!(
            elapsed < Duration::from_secs(1),
            "{method} against a tab being forced took {elapsed:?} - it \
             must be refused at once, never stalled for the grace window"
        );
        assert!(
            matches!(response, Response::Error(_)),
            "{method} must find the tab being forced unreachable, not \
             act on it as if nothing were happening"
        );
    }

    join_bounded(
        "the forcing thread to finish its force_end call",
        move || forcing.join().unwrap(),
    );
    assert!(!process_exists(pid));
}

/// The same guarantee, for a session being forced: `session.close`
/// (plain), `session.show`, `session.move`, `session.set`, `session.
/// unset`. `session.focus` is left out - not implemented yet.
#[test]
fn a_session_being_forced_is_unreachable_by_every_method_that_can_name_it() {
    let runtime = Runtime::new(
        Arc::new(RealLauncher::default()),
        login_for_force_tests(),
        Duration::from_secs(5),
        TEST_TICK,
        test_random(),
    );
    let api = description();
    let (session_id, tab_id, pid) = session_with_a_pane_reporting_its_pid(
        &runtime,
        &api,
        "sh -c \"trap '' HUP; touch /tmp/steg-session-coverage-ready-$$ ; exec sleep 1000\"",
    );
    let marker = format!("/tmp/steg-session-coverage-ready-{pid}");
    poll(|| std::path::Path::new(&marker).exists().then_some(()));
    let _ = std::fs::remove_file(&marker);
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    let runtime = std::sync::Arc::new(runtime);
    let forcing_context = context;
    let forced_runtime = std::sync::Arc::clone(&runtime);
    let forcing = std::thread::spawn(move || {
        forced_runtime.handle(
            &description(),
            &forcing_context,
            &request(
                "session.close",
                vec![("target", json!("1")), ("force", json!(true))],
            ),
        )
    });
    std::thread::sleep(Duration::from_millis(50));

    let probes: Vec<(&str, Vec<(&str, Value)>)> = vec![
        ("session.close", vec![("target", json!("1"))]),
        ("session.show", vec![("target", json!("1"))]),
        (
            "session.move",
            vec![("target", json!("1")), ("position", json!(1))],
        ),
        (
            "session.set",
            vec![("target", json!("1")), ("label", json!("x"))],
        ),
        (
            "session.unset",
            vec![("target", json!("1")), ("label", json!(true))],
        ),
    ];
    for (method, params) in probes {
        let during = std::time::Instant::now();
        let response = runtime.handle(&api, &context, &request(method, params));
        let elapsed = during.elapsed();

        assert!(
            elapsed < Duration::from_secs(1),
            "{method} against a session being forced took {elapsed:?} - \
             it must be refused at once, never stalled for the grace \
             window"
        );
        assert!(
            matches!(response, Response::Error(_)),
            "{method} must find the session being forced unreachable, \
             not act on it as if nothing were happening"
        );
    }

    join_bounded(
        "the forcing thread to finish its force_end call",
        move || forcing.join().unwrap(),
    );
    assert!(!process_exists(pid));
}

#[test]
fn a_force_racing_another_force_on_the_same_pane_never_double_acts() {
    // AC #4's own single-remover invariant, proven under real
    // concurrency: two threads force the same pane at once - exactly one
    // of them actually ends the program (the other's own call either
    // lands first and does the real work, or lands second and finds the
    // pane already gone) - never both signalling or both closing. Stated
    // plainly, not overclaimed (DRAFT-1): this holds because
    // `close_and_dispatch` runs the whole of `panes_in_close_scope` +
    // `dispatch::dispatch` under one `Mutex`, which already serialises
    // the two callers regardless of close-first versus the first draft's
    // own force-before-close order - it is `a_pane_being_forced_is_
    // unreachable_by_another_request_meanwhile`'s own stall assertion,
    // not this one, that close-first's negative control (§9) actually
    // moves. This test still earns its place: the Mutex giving mutual
    // exclusion is exactly what AC #4's "never both" needs, and nothing
    // here depends on which lock-holding order produces it.
    let runtime = Runtime::new(
        Arc::new(RealLauncher::default()),
        login_for_force_tests(),
        Duration::from_secs(2),
        TEST_TICK,
        test_random(),
    );
    let (session_id, tab_id, pid) =
        session_with_a_pane_reporting_its_pid(&runtime, &description(), "sleep 1000");
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };
    let runtime = std::sync::Arc::new(runtime);

    let mut threads = Vec::new();
    for _ in 0..2 {
        let runtime = std::sync::Arc::clone(&runtime);
        threads.push(std::thread::spawn(move || {
            runtime.handle(
                &description(),
                &context,
                &request(
                    "pane.close",
                    vec![("target", json!("1")), ("force", json!(true))],
                ),
            )
        }));
    }
    let results: Vec<_> = join_bounded(
        "both racing pane.close --force threads to finish",
        move || threads.into_iter().map(|t| t.join().unwrap()).collect(),
    );

    let ok_count = results
        .iter()
        .filter(|r| matches!(r, Response::Ok(_)))
        .count();
    assert_eq!(
        ok_count, 1,
        "exactly one of the two concurrent forces must perform the real \
         close; the other must find the pane already gone"
    );
    assert!(!process_exists(pid));
}

// --- Review finding 1: api.call must start a program too ------------------

#[test]
fn session_new_through_api_call_starts_a_real_program() {
    let (runtime, api) = runtime();

    let session = ok(runtime.handle(
        &api,
        &no_context(),
        &api_call(
            "session.new",
            vec![("program", json!(["sh", "-c", "exit 9"]))],
        ),
    ));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let shown = ok(runtime.handle(
        &api,
        &no_context(),
        &request("session.show", vec![("target", json!(id_of(&session)))]),
    ));
    let tab_id: TabId = shown["current_tab"].as_str().unwrap().parse().unwrap();
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    let record = poll(|| {
        let record = ok(runtime.handle(
            &api,
            &context,
            &request("pane.show", vec![("target", json!("1"))]),
        ));
        (record["program_status"] == json!("ended")).then_some(record)
    });
    assert_eq!(record["exit_code"], json!(9));
}

#[test]
fn session_new_through_api_call_with_no_program_runs_the_login_shell() {
    let (runtime, api) = runtime();

    let session = ok(runtime.handle(&api, &no_context(), &api_call("session.new", vec![])));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let shown = ok(runtime.handle(
        &api,
        &no_context(),
        &request("session.show", vec![("target", json!(id_of(&session)))]),
    ));
    let tab_id: TabId = shown["current_tab"].as_str().unwrap().parse().unwrap();
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    let record = ok(runtime.handle(
        &api,
        &context,
        &request("pane.show", vec![("target", json!("1"))]),
    ));
    assert_eq!(record["program"], json!("shell"));
    assert_eq!(record["program_status"], json!("running"));
}

#[test]
fn tab_new_through_api_call_starts_a_real_program() {
    let (runtime, api) = runtime();
    let session = ok(runtime.handle(&api, &no_context(), &request("session.new", vec![])));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(TabId::from_raw(0)),
        default_pane: Some(PaneId::from_raw(0)),
    };

    // No explicit inner `target` here: under the current wire scheme
    // `api.call`'s own selector key is *also* called `target`
    // (TASK-1.81 renames it to `method`, not yet merged), so the two
    // would collide in the same params map. Relying on
    // `context.default_session` instead is exactly what
    // `api_call_of_pane_split_gives_the_same_response_a_direct_call_would`
    // (dispatch/api.rs) already does for the same reason.
    let tab = ok(runtime.handle(
        &api,
        &context,
        &api_call("tab.new", vec![("program", json!(["sh", "-c", "exit 4"]))]),
    ));
    let tab_id: TabId = id_of(&tab).parse().unwrap();
    let tab_context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    let record = poll(|| {
        let record = ok(runtime.handle(
            &api,
            &tab_context,
            &request("pane.show", vec![("target", json!("1"))]),
        ));
        (record["program_status"] == json!("ended")).then_some(record)
    });
    assert_eq!(record["exit_code"], json!(4));
}

#[test]
fn pane_split_through_api_call_starts_a_real_program() {
    let (runtime, api) = runtime();
    let session = ok(runtime.handle(&api, &no_context(), &request("session.new", vec![])));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let shown = ok(runtime.handle(
        &api,
        &no_context(),
        &request("session.show", vec![("target", json!(id_of(&session)))]),
    ));
    let tab_id: TabId = shown["current_tab"].as_str().unwrap().parse().unwrap();
    // The first pane's real id, resolved through a direct call (no
    // `target`/selector collision risk there) - used below as
    // `context.default_pane`, so `pane.split` through `api.call` can
    // omit its own `target` entirely and still split the right pane,
    // avoiding the same `target`-key collision named above.
    let lookup_context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };
    let first_pane: PaneId = ok(runtime.handle(
        &api,
        &lookup_context,
        &request("pane.show", vec![("target", json!("1"))]),
    ))["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(first_pane),
    };

    let split = ok(runtime.handle(
        &api,
        &context,
        &api_call(
            "pane.split",
            vec![
                ("direction", json!("right")),
                ("program", json!(["sh", "-c", "exit 2"])),
            ],
        ),
    ));
    let new_pane_context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(id_of(&split).parse().unwrap()),
    };

    let record = poll(|| {
        let record = ok(runtime.handle(&api, &new_pane_context, &request("pane.show", vec![])));
        (record["program_status"] == json!("ended")).then_some(record)
    });
    assert_eq!(record["exit_code"], json!(2));
}

#[test]
fn a_bad_command_through_api_call_leaves_nothing_behind() {
    let (runtime, api) = runtime();
    let before = counts(&runtime, &api);

    let error = err(runtime.handle(
        &api,
        &no_context(),
        &api_call(
            "session.new",
            vec![("program", json!(["steg-this-does-not-exist-anywhere"]))],
        ),
    ));

    assert_eq!(error.code, ErrorCode::ProgramFailed);
    assert_eq!(counts(&runtime, &api), before);
}

// --- Review finding 4: a caller-given `cwd` that does not exist ------------
//
// "Success for something that did not happen" (the engineer's own words):
// a nonexistent directory must refuse with `ProgramFailed` and leave
// nothing behind, the same shape as the bad-command tests above - never
// silently redirected to the login shell's home, which is rule A/B's own
// fallback for a request that named no `cwd` at all, not for one that
// named a bad one.

/// A path `std::fs` guarantees does not exist, without ever creating or
/// touching anything - fresher than any fixed literal (`std::process::id`
/// makes it unique per test run, so parallel runs of this file never
/// collide on it).
fn nonexistent_cwd() -> String {
    std::env::temp_dir()
        .join(format!("steg-no-such-directory-{}", std::process::id()))
        .to_str()
        .unwrap()
        .to_string()
}

#[test]
fn session_new_with_a_nonexistent_cwd_fails_and_leaves_nothing_behind() {
    let (runtime, api) = runtime();
    let before = counts(&runtime, &api);

    let error = err(runtime.handle(
        &api,
        &no_context(),
        &request("session.new", vec![("cwd", json!(nonexistent_cwd()))]),
    ));

    assert_eq!(error.code, ErrorCode::ProgramFailed);
    assert_eq!(
        counts(&runtime, &api),
        before,
        "nothing should be left behind"
    );
}

#[test]
fn tab_new_with_a_nonexistent_cwd_leaves_no_new_tab_or_pane_behind() {
    let (runtime, api) = runtime();
    let session = ok(runtime.handle(&api, &no_context(), &request("session.new", vec![])));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(TabId::from_raw(0)),
        default_pane: Some(PaneId::from_raw(0)),
    };
    let before = counts(&runtime, &api);

    let error = err(runtime.handle(
        &api,
        &context,
        &request(
            "tab.new",
            vec![
                ("target", json!(id_of(&session))),
                ("cwd", json!(nonexistent_cwd())),
            ],
        ),
    ));

    assert_eq!(error.code, ErrorCode::ProgramFailed);
    assert_eq!(counts(&runtime, &api), before);
}

#[test]
fn pane_split_with_a_nonexistent_cwd_leaves_no_new_pane_behind() {
    let (runtime, api) = runtime();
    let session = ok(runtime.handle(&api, &no_context(), &request("session.new", vec![])));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let shown = ok(runtime.handle(
        &api,
        &no_context(),
        &request("session.show", vec![("target", json!(id_of(&session)))]),
    ));
    let tab_id: TabId = shown["current_tab"].as_str().unwrap().parse().unwrap();
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };
    let before = counts(&runtime, &api);

    let error = err(runtime.handle(
        &api,
        &context,
        &request(
            "pane.split",
            vec![
                ("target", json!("1")),
                ("direction", json!("right")),
                ("cwd", json!(nonexistent_cwd())),
            ],
        ),
    ));

    assert_eq!(error.code, ErrorCode::ProgramFailed);
    assert_eq!(counts(&runtime, &api), before);
}

#[test]
fn a_nonexistent_cwd_through_api_call_leaves_nothing_behind() {
    let (runtime, api) = runtime();
    let before = counts(&runtime, &api);

    let error = err(runtime.handle(
        &api,
        &no_context(),
        &api_call("session.new", vec![("cwd", json!(nonexistent_cwd()))]),
    ));

    assert_eq!(error.code, ErrorCode::ProgramFailed);
    assert_eq!(counts(&runtime, &api), before);
}

// --- Real randomness (names-for-panes-nobody-named, step 3): the
// production source actually varies between runtimes, and the fixed
// test source stays deterministic ------------------------------------------

/// Builds one session (its own first pane already minted a generated
/// name) and splits that same first pane seven more times - eight panes
/// total, all in the one tab a fresh session always has (R94) - then
/// reads every one of their `name` fields back through `pane.list`, the
/// wire's own reply (doc-16 R101: a test at this level sees only what a
/// real connection would), in `pane.list`'s own left-to-right order
/// (R112), which is stable for a layout built the same way every time.
/// Splitting the *same* pane each time (its real id, captured once, not
/// the shifting position `"1"`) rather than splitting whatever the
/// previous split left current avoids depending on which pane a split
/// leaves focused. No client ever declares a size for this tab, so
/// `Tab::would_violate_floor_inserting` never triggers `SplitTooSmall`
/// (`crates/kernel/src/tab.rs`: "`false` (never violates) if `self.size`
/// is `None`") - safe to split eight ways with no sizing of its own.
fn eight_generated_names(runtime: &Runtime, api: &Description) -> Vec<String> {
    let session = ok(runtime.handle(api, &no_context(), &request("session.new", vec![])));
    let session_id: SessionId = id_of(&session).parse().unwrap();
    let shown = ok(runtime.handle(
        api,
        &no_context(),
        &request("session.show", vec![("target", json!(id_of(&session)))]),
    ));
    let tab_id: TabId = shown["current_tab"].as_str().unwrap().parse().unwrap();
    let context = Context {
        default_session: Some(session_id),
        default_tab: Some(tab_id),
        default_pane: Some(PaneId::from_raw(0)),
    };

    let first_pane = ok(runtime.handle(
        api,
        &context,
        &request("pane.list", vec![("target", json!(tab_id.to_string()))]),
    ));
    let first_pane_id = id_of(&first_pane.as_array().unwrap()[0]);

    for _ in 0..7 {
        ok(runtime.handle(
            api,
            &context,
            &request(
                "pane.split",
                vec![
                    ("target", json!(first_pane_id)),
                    ("direction", json!("right")),
                ],
            ),
        ));
    }

    let list = ok(runtime.handle(
        api,
        &context,
        &request("pane.list", vec![("target", json!(tab_id.to_string()))]),
    ));
    list.as_array()
        .unwrap()
        .iter()
        .map(|record| record["name"].as_str().unwrap().to_string())
        .collect()
}

/// R4 (`names-for-panes-nobody-named`), proved at the level this task
/// adds: two `Runtime`s, each built with `ServerConfig::default()`'s own
/// `random` field (`RealRandom`, the production source this task wires
/// in - never a fake here, since a fake is exactly what would make this
/// pass for the wrong reason), mint two different eight-name sequences.
///
/// **Odds of a false failure, stated plainly:** each pane's generated
/// name is one of 10,000 pairs (100 adjectives x 100 nouns,
/// `crates/kernel/src/name.rs`); comparing the two *whole* eight-name
/// sequences (not one name at a time) means a false failure needs all
/// eight of one runtime's own names to coincide with all eight of the
/// other's, in the same order - at most (1/10,000)^8, several orders of
/// magnitude below anything this suite's own flaky-under-load tolerance
/// has ever needed to accept. (The true odds are smaller still: a mint's
/// own retry-on-collision within one run correlates its later picks with
/// its earlier ones, which only makes an accidental cross-run match
/// rarer, never more likely.)
///
/// Negative control (recorded on the pull request): with
/// `RealRandom::below` scratch-edited to always return `0` (the real
/// entropy removed, the counter and the per-instance seed both
/// ignored), this test fails - both runtimes mint the identical
/// deterministic sequence. Restored, it passes.
#[test]
fn two_runtimes_built_with_the_production_random_source_mint_different_name_sequences() {
    let (runtime_a, api_a) = runtime_with_random(ServerConfig::default().random);
    let (runtime_b, api_b) = runtime_with_random(ServerConfig::default().random);

    let names_a = eight_generated_names(&runtime_a, &api_a);
    let names_b = eight_generated_names(&runtime_b, &api_b);

    assert_eq!(names_a.len(), 8);
    assert_eq!(names_b.len(), 8);
    assert_ne!(
        names_a, names_b,
        "two independently-seeded RealRandom sources minted the same eight-name sequence"
    );
}

/// The complement of the test above, proving this suite's own
/// determinism rather than assuming it: two `Runtime`s, each built with
/// a *fresh* `test_random()` double (the fixed source every other test
/// in this file already relies on), mint the *same* eight-name
/// sequence - a fresh double per construction starts its counter at
/// zero every time (`test_random`'s own doc), so nothing about which
/// other tests ran first or concurrently can change what either of
/// these two runtimes mints.
#[test]
fn two_runtimes_built_with_the_fixed_test_source_mint_the_same_name_sequence() {
    let (runtime_a, api_a) = runtime_with_random(test_random());
    let (runtime_b, api_b) = runtime_with_random(test_random());

    let names_a = eight_generated_names(&runtime_a, &api_a);
    let names_b = eight_generated_names(&runtime_b, &api_b);

    assert_eq!(names_a.len(), 8);
    assert_eq!(
        names_a, names_b,
        "the fixed test double must mint the identical sequence every construction"
    );
}

// --- keep-more-scrollback R3: a new pane keeps what the setting says --------

/// Prints 30,000 numbered lines, says it has, and stays.
fn prints_30000_lines() -> Value {
    json!([
        "sh",
        "-c",
        "seq -f 'line-%g' 1 30000; echo end-of-print; exec sleep 600"
    ])
}

fn set_scrollback(runtime: &Runtime, api: &Description, lines: &str) {
    ok(runtime.handle(
        api,
        &no_context(),
        &request(
            "setting.set",
            vec![
                ("target", json!("scrollback-lines")),
                ("value", json!(lines)),
            ],
        ),
    ));
}

/// What `method` lists under `target`, each as a target of its own.
fn listed(runtime: &Runtime, api: &Description, method: &str, target: Option<&str>) -> Vec<String> {
    let pairs = target.map(|target| vec![("target", json!(target))]);
    ok(runtime.handle(
        api,
        &no_context(),
        &request(method, pairs.unwrap_or_default()),
    ))
    .as_array()
    .unwrap()
    .iter()
    .map(|record| format!("@{}", id_of(record)))
    .collect()
}

/// Every pane the server holds, each as a target.
fn pane_ids(runtime: &Runtime, api: &Description) -> Vec<String> {
    listed(runtime, api, "session.list", None)
        .iter()
        .flat_map(|session| listed(runtime, api, "tab.list", Some(session)))
        .flat_map(|tab| listed(runtime, api, "pane.list", Some(&tab)))
        .collect()
}

/// Everything `pane` keeps, once its program has printed all it will.
fn everything_kept(runtime: &Runtime, api: &Description, pane: &str) -> String {
    poll(|| {
        let text = ok(runtime.handle(
            api,
            &no_context(),
            &request(
                "pane.capture",
                vec![("target", json!(pane)), ("scrollback", json!(true))],
            ),
        ));
        let text = text.as_str().unwrap().to_string();
        text.contains("end-of-print").then_some(text)
    })
}

/// Makes a pane by each of `session.new`, `tab.new` and `pane.split`, directly and through
/// `api.call`, all printing the same lines. Gives their ids.
fn one_pane_made_each_way(runtime: &Runtime, api: &Description) -> Vec<String> {
    let mut panes: Vec<String> = Vec::new();
    for through_api_call in [false, true] {
        for method in ["session.new", "tab.new", "pane.split"] {
            let before = pane_ids(runtime, api);
            let mut pairs = vec![("program", prints_30000_lines())];
            if method == "tab.new" {
                let sessions = listed(runtime, api, "session.list", None);
                pairs.push(("target", json!(sessions[0])));
            }
            if method == "pane.split" {
                pairs.push(("target", json!(before.last().unwrap())));
                pairs.push(("direction", json!("right")));
            }
            let call = if through_api_call {
                api_call(method, pairs)
            } else {
                request(method, pairs)
            };
            ok(runtime.handle(api, &no_context(), &call));
            let made: Vec<String> = pane_ids(runtime, api)
                .into_iter()
                .filter(|id| !before.contains(id))
                .collect();
            assert_eq!(made.len(), 1, "{method} makes one pane");
            panes.extend(made);
        }
    }
    panes
}

#[test]
fn every_way_of_making_a_pane_follows_the_scrollback_setting() {
    let (runtime, api) = runtime();
    set_scrollback(&runtime, &api, "50000");

    for pane in one_pane_made_each_way(&runtime, &api) {
        let text = everything_kept(&runtime, &api, &pane);
        assert!(
            text.starts_with("line-1\n"),
            "pane {pane} lost its first line; it starts {:?}",
            text.lines().next()
        );
    }
}

#[test]
fn a_pane_made_at_the_default_drops_the_first_of_30000_lines() {
    let (runtime, api) = runtime();
    ok(runtime.handle(
        &api,
        &no_context(),
        &request("session.new", vec![("program", prints_30000_lines())]),
    ));

    let text = everything_kept(&runtime, &api, &pane_ids(&runtime, &api)[0]);

    assert!(!text.starts_with("line-1\n"));
    assert!(
        text.contains("\nline-21000\n"),
        "about its newest 10,000 are kept; it starts {:?} and has {} lines",
        text.lines().next(),
        text.lines().count()
    );
}

#[test]
fn a_pane_made_at_0_keeps_less_than_one_engine_page() {
    let (runtime, api) = runtime();
    set_scrollback(&runtime, &api, "0");
    ok(runtime.handle(
        &api,
        &no_context(),
        &request("session.new", vec![("program", prints_30000_lines())]),
    ));

    let text = everything_kept(&runtime, &api, &pane_ids(&runtime, &api)[0]);

    let lines = text.lines().count();
    assert!(lines < 1000, "{lines} lines kept");
}

// --- keep-more-scrollback R4 to R6: raising, lowering and reading a pane's limit ---

/// Prints `count` lines named `tag-1` onward.
fn prints(tag: &str, count: usize) -> String {
    format!("seq -f '{tag}-%g' 1 {count}")
}

/// Makes a session whose one pane runs `script`, and gives that pane.
fn pane_running(runtime: &Runtime, api: &Description, script: &str) -> String {
    let before = pane_ids(runtime, api);
    ok(runtime.handle(
        api,
        &no_context(),
        &request(
            "session.new",
            vec![("program", json!(["sh", "-c", script]))],
        ),
    ));
    pane_ids(runtime, api)
        .into_iter()
        .find(|id| !before.contains(id))
        .expect("session.new makes a pane")
}

/// The pane's history and screen, once they hold `marker`.
fn kept_once(runtime: &Runtime, api: &Description, pane: &str, marker: &str) -> Vec<String> {
    poll(|| {
        let text = ok(runtime.handle(
            api,
            &no_context(),
            &request(
                "pane.capture",
                vec![("target", json!(pane)), ("scrollback", json!(true))],
            ),
        ));
        let text = text.as_str().unwrap();
        text.contains(marker)
            .then(|| text.lines().map(str::to_owned).collect())
    })
}

fn has(lines: &[String], line: &str) -> bool {
    lines.iter().any(|kept| kept == line)
}

fn send_enter(runtime: &Runtime, api: &Description, pane: &str) {
    ok(runtime.handle(
        api,
        &no_context(),
        &request(
            "pane.send",
            vec![("target", json!(pane)), ("text", json!("\n"))],
        ),
    ));
}

fn record_of(runtime: &Runtime, api: &Description, pane: &str) -> Value {
    ok(runtime.handle(
        api,
        &no_context(),
        &request("pane.show", vec![("target", json!(pane))]),
    ))
}

fn run_again_once_ended(runtime: &Runtime, api: &Description, pane: &str) {
    poll(|| (record_of(runtime, api, pane)["program_status"] != "running").then_some(()));
    ok(runtime.handle(
        api,
        &no_context(),
        &request("pane.start", vec![("target", json!(pane))]),
    ));
}

/// A script whose first run does `first`, and every later run `later`.
fn first_then(mark: &std::path::Path, first: &str, later: &str) -> String {
    let mark = mark.display();
    format!("if [ -e '{mark}' ]; then {later}; else touch '{mark}'; {first}; fi")
}

fn unset_scrollback(runtime: &Runtime, api: &Description) {
    ok(runtime.handle(
        api,
        &no_context(),
        &request("setting.unset", vec![("target", json!("scrollback-lines"))]),
    ));
}

/// Raises panes made at `made_at`, to 20,000 by `set` or to the default by `unset`: one running,
/// one ended and then run again, and one on the alternate screen.
fn assert_a_raise_reaches_panes_already_there(made_at: usize, by_unset: bool) {
    let (runtime, api) = runtime();
    let folder = support::ScopedTempDir::new();
    let raised = if by_unset { 10_000 } else { 20_000 };
    // More than the new limit, so that what is kept of it is what the limit says.
    let new = prints("new", raised + 2_000);
    let old = prints("old", 3_000);
    set_scrollback(&runtime, &api, &made_at.to_string());

    let running = pane_running(
        &runtime,
        &api,
        &format!("{old}; echo printed-old; read x; {new}; echo printed-new; exec sleep 600"),
    );
    let ended = pane_running(
        &runtime,
        &api,
        &first_then(
            &folder.path("ran"),
            &format!("{old}; echo printed-old"),
            &format!("{new}; echo printed-new; exec sleep 600"),
        ),
    );
    let alternate = pane_running(
        &runtime,
        &api,
        &format!(
            "{old}; printf '\\033[?1049h'; echo on-alternate; read x; \
             printf '\\033[?1049l'; {new}; echo printed-new; exec sleep 600"
        ),
    );
    let before = kept_once(&runtime, &api, &running, "printed-old");
    kept_once(&runtime, &api, &ended, "printed-old");
    // A history capture is empty on the alternate screen, so the screen is what is read.
    poll(|| {
        let screen = ok(runtime.handle(
            &api,
            &no_context(),
            &request("pane.capture", vec![("target", json!(alternate))]),
        ));
        screen.as_str()?.contains("on-alternate").then_some(())
    });
    assert!(!has(&before, "old-1"), "made at {made_at}, it dropped none");
    poll(|| (record_of(&runtime, &api, &ended)["program_status"] != "running").then_some(()));

    if by_unset {
        unset_scrollback(&runtime, &api);
    } else {
        set_scrollback(&runtime, &api, &raised.to_string());
    }

    let after = kept_once(&runtime, &api, &running, "printed-old");
    assert_eq!(after, before, "nothing dropped comes back");
    send_enter(&runtime, &api, &running);
    run_again_once_ended(&runtime, &api, &ended);
    send_enter(&runtime, &api, &alternate);

    for (name, pane) in [
        ("running", running),
        ("ended", ended),
        ("alternate", alternate),
    ] {
        let kept = kept_once(&runtime, &api, &pane, "printed-new");
        let oldest_wanted = format!("new-{}", raised + 2_000 - raised);
        assert!(
            has(&kept, &oldest_wanted),
            "{name}, made at {made_at}: fewer than {raised} kept, starting {:?}",
            kept.first()
        );
        assert!(!has(&kept, "old-1"), "{name}: a dropped line came back");
        assert_eq!(record_of(&runtime, &api, &pane)["scrollback_limit"], raised);
    }
}

#[test]
fn raising_by_set_reaches_panes_already_there() {
    assert_a_raise_reaches_panes_already_there(1_000, false);
}

#[test]
fn raising_by_unset_reaches_panes_already_there() {
    assert_a_raise_reaches_panes_already_there(1_000, true);
}

#[test]
fn raising_from_0_by_set_reaches_panes_already_there() {
    assert_a_raise_reaches_panes_already_there(0, false);
}

#[test]
fn raising_from_0_by_unset_reaches_panes_already_there() {
    assert_a_raise_reaches_panes_already_there(0, true);
}

/// Lowers under panes made at 20,000, to 100 by `set` or to the default by `unset`.
fn assert_a_lowering_drops_nothing(by_unset: bool) {
    let (runtime, api) = runtime();
    let folder = support::ScopedTempDir::new();
    let old = prints("old", 15_000);
    let more = prints("more", 2_000);
    set_scrollback(&runtime, &api, "20000");
    let running = pane_running(
        &runtime,
        &api,
        &format!("{old}; echo printed-old; read x; {more}; echo printed-more; exec sleep 600"),
    );
    let ended = pane_running(
        &runtime,
        &api,
        &first_then(
            &folder.path("ran"),
            &format!("{old}; echo printed-old"),
            &format!("{more}; echo printed-more; exec sleep 600"),
        ),
    );
    kept_once(&runtime, &api, &running, "printed-old");
    kept_once(&runtime, &api, &ended, "printed-old");

    let lowered = if by_unset {
        unset_scrollback(&runtime, &api);
        10_000
    } else {
        set_scrollback(&runtime, &api, "100");
        100
    };
    send_enter(&runtime, &api, &running);
    run_again_once_ended(&runtime, &api, &ended);

    for pane in [&running, &ended] {
        let kept = kept_once(&runtime, &api, pane, "printed-more");
        assert!(has(&kept, "old-1"), "it starts {:?}", kept.first());
        assert_eq!(record_of(&runtime, &api, pane)["scrollback_limit"], 20_000);
    }
    let new = pane_running(
        &runtime,
        &api,
        &format!("{old}; echo printed-old; exec sleep 600"),
    );
    let kept = kept_once(&runtime, &api, &new, "printed-old");
    assert!(!has(&kept, "old-1"), "a new pane follows the lower value");
    assert_eq!(record_of(&runtime, &api, &new)["scrollback_limit"], lowered);
}

#[test]
fn lowering_by_set_drops_no_history() {
    assert_a_lowering_drops_nothing(false);
}

#[test]
fn lowering_by_unset_drops_no_history() {
    assert_a_lowering_drops_nothing(true);
}

#[test]
fn pane_show_and_pane_list_give_the_highest_limit_the_pane_has_had() {
    let (runtime, api) = runtime();
    set_scrollback(&runtime, &api, "1000");
    let pane = pane_running(&runtime, &api, "exec sleep 600");
    let limits = || {
        let tab = listed(
            &runtime,
            &api,
            "tab.list",
            Some(&listed(&runtime, &api, "session.list", None)[0]),
        )
        .remove(0);
        let listing = ok(runtime.handle(
            &api,
            &no_context(),
            &request("pane.list", vec![("target", json!(tab))]),
        ));
        (
            record_of(&runtime, &api, &pane)["scrollback_limit"].clone(),
            listing[0]["scrollback_limit"].clone(),
        )
    };
    assert_eq!(limits(), (json!(1_000), json!(1_000)), "at creation");

    ok(runtime.handle(
        &api,
        &no_context(),
        &api_call(
            "setting.set",
            vec![
                ("target", json!("scrollback-lines")),
                ("value", json!("30000")),
            ],
        ),
    ));
    assert_eq!(limits(), (json!(30_000), json!(30_000)), "after a raise");

    set_scrollback(&runtime, &api, "5");
    assert_eq!(limits(), (json!(30_000), json!(30_000)), "after a lowering");
}
