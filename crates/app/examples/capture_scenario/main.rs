//! `just capture-scenario <name>` (R1): connects to this run's own throwaway `steg` server
//! (started by the `capture-scenario` recipe itself, on a fresh socket of its own - see
//! that recipe's own comment for why), pre-creates the scenario's own session with its
//! explicit program (R4), attaches its own second connection to the pane for the bounded
//! wait (R6), builds the real `AppWindow` off screen through gpui's headless app context,
//! and drives the scripted timeline.
//!
//! **A departure from the task's and the spec's "throwaway home directory" wording (R4),
//! decided by the orchestrator (standing in for the requester) once a previous worker found
//! it could not be built as written:** the production `steg` server always resolves the
//! real account from the password database and runs the real login shell once at start to
//! capture its environment (`crates/steg/src/main.rs::run_server_start`,
//! `crates/server/src/login_env.rs`, doc-8 R99) - there is no override, by design. This
//! run's own server (started by the recipe) captures the real login environment as every
//! server does; the guarantee this tool actually gives is narrower and stated here instead:
//! nothing personal is *shown* (the scenario's own program is fixed and prints nothing from
//! its environment or working directory - see `crates/app/scenarios/echoed-keys.toml`'s own
//! doc), and this tool never touches a server or session a person is using (the checks
//! below). `login_env.rs` and `crates/steg/src/main.rs` are untouched by this task.
//!
//! **Why the server is started by the recipe, not by this example, departing from the
//! task's own "set STEG_SERVER for the example process; the autostarted server inherits
//! it" wording:** found while building this task, not assumed - `steg_sdk::connect`'s own
//! autostart (`Command::spawn` of `steg server start --on-demand`, in
//! `crates/sdk/src/local_socket.rs`) was unreliable when called from *this* example's own
//! process on this machine: the child was spawned, created its own `.lock` file, and
//! repeatedly never bound within a generous 30s bound. The identical call from a bare
//! `crates/sdk/tests/`/`crates/app/tests/` probe binary (no gpui window ever opened)
//! succeeded 5/5 in about 22ms each, and a plain shell spawn of the same command with the
//! same stdio redirection succeeded in about 30ms too - ruled out along the way: the socket
//! path's own length (93 bytes, under the 100-byte budget `crates/steg/tests/support/
//! mod.rs`'s own convention budgets for), `Stdio::null()` versus inherited stdio, and a
//! second autostart from the same parent process (disproven on retest: a single, first
//! autostart call in this example's own process was itself unreliable too). Not diagnosed
//! further - this is `capture-gallery`'s own established shape instead (a background
//! process the recipe itself starts and a `trap` that stops it on every exit path,
//! including a timeout or Ctrl-C), which already works reliably in this justfile.
//! **`crates/app/src/startup.rs::run` - the shipped app's own autostart - uses this exact
//! same `connect()` path, and no existing test exercises it against the real `steg` binary**
//! (`crates/sdk/tests/local_socket.rs`'s own autostart test uses a fixture binary, never the
//! real one; `crates/server/tests/`'s own tests call `serve()` in a thread, never a real
//! process). This is worth Bruk's attention as a latent risk in the shipped app, named on
//! this task's own pull request, not fixed here (out of scope: that path is `startup.rs`'s
//! and the sdk's, neither touched by this task).
//!
//! What makes "nothing personal is shown" hold, each enforced here or by the recipe:
//! - (b) the recipe refuses to proceed if its own server never starts within its own bound;
//!   this example separately refuses if the server it reaches already has any session.
//! - (c) the recipe's own `trap` stops this run's own server and removes its socket
//!   directory on every exit path - success, a failed assertion inside this example, or the
//!   recipe's own script being killed - never only the happy path.
//! - (d) the pane this run draws is verified, against what the server itself reports (never
//!   assumed), to be running the scenario's own program before the scripted timeline starts.

mod sampler;
mod scenario;
mod wait;

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{AnyWindowHandle, Empty, HeadlessAppContext, prelude::*, px, size};
use serde_json::{Map, Value, json};
use steg_app::AppWindow;
use steg_sdk::{
    ClientKind, ConnectOptions, Connection, Incoming, PaneAttached, Response, WireRole, connect,
    description, parse_server_hello,
};

/// The label `crates/app/src/startup.rs`'s own `SESSION_LABEL` constant names - duplicated
/// here as a literal, deliberately, rather than exported from `lib.rs`: this tool reaches no
/// surface `main.rs` itself does not already call (R11). Pre-creating a session under this
/// exact label, with this scenario's own explicit program, before `AppWindow` ever starts,
/// is what gives `AppWindow`'s own `find_or_make_session` a session to *find* rather than
/// one to *make* - closing the "whose program wins" race with no window-side accessor at
/// all, confirmed directly: `find_or_make_session` returns a labelled session's existing id
/// without ever reading `program` once one is found.
const SESSION_LABEL: &str = "steg-app";

// Generous margin against this machine's own CPU contention from other, concurrent builds
// (`.claude/skills/testing/SKILL.md`'s own note: "a test that fails once under load and
// passes alone is reported as such" - the same reasoning `crates/server/tests/attach.rs`'s
// own `stop_server` already gives its own generous bound for the identical reason), not a
// measured minimum.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const READ_TIMEOUT: Duration = Duration::from_secs(30);
const CALL_DEADLINE: Duration = Duration::from_secs(20);

fn main() {
    let name = std::env::args()
        .nth(1)
        .unwrap_or_else(|| panic!("usage: capture_scenario <scenario-name>"));

    let workspace_root = workspace_root();
    let scenario = scenario::Scenario::load(&workspace_root, &name);
    let binary = resolve_binary();

    // (b), first half: the recipe refuses (and never runs this example at all) if its own
    // server does not start within its own bound - this example only ever reads the
    // socket path the recipe already set, failing loudly if it is missing, rather than
    // falling through to whatever a bare, path-less `connect()` would otherwise resolve
    // (a real server, on a real socket, elsewhere).
    let socket_path = std::env::var_os("STEG_SERVER")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            panic!(
                "STEG_SERVER must be set to this run's own fresh socket path - the justfile's \
             own capture-scenario recipe starts the server and sets this; this tool must \
             never fall back to a server it did not just start itself"
            )
        });

    // Never autostarts: the recipe has already started this run's own server (this
    // example's own module doc explains why the autostart moved there) - a missing socket
    // here is refused immediately, not raced against a second attempt to start one.
    let options = ConnectOptions {
        binary: binary.clone(),
        socket_path: Some(socket_path.clone()),
        autostart: false,
        connect_timeout: CONNECT_TIMEOUT,
    };
    let mut stream = connect(&options).unwrap_or_else(|error| {
        panic!("could not reach this run's own throwaway steg server at {socket_path:?}: {error}")
    });
    stream
        .set_read_timeout(Some(READ_TIMEOUT))
        .expect("set a read timeout");

    let mut connection = Connection::new(WireRole::Client, description());
    let hello_bytes = Connection::send_hello("capture-scenario", ClientKind::Cli, None);
    stream.write_all(&hello_bytes).expect("send hello");
    let hello_reply = block_until(&mut stream, &mut connection, |incoming| match incoming {
        Incoming::Hello(payload) => Some(payload),
        Incoming::Request { .. }
        | Incoming::Reply { .. }
        | Incoming::Event { .. }
        | Incoming::UnknownEvent { .. }
        | Incoming::StreamControl { .. }
        | Incoming::Data { .. }
        | Incoming::UnknownStream { .. }
        | Incoming::Malformed(_) => None,
    });
    parse_server_hello(&hello_reply)
        .expect("the server's hello should match this sdk's own protocol version");

    // (b), second half: this run's own fresh server must never already hold a session -
    // if it does, something is wrong with (b)'s first half above, and this refuses rather
    // than ever drawing a session this tool did not itself just create.
    let sessions = ok_value(call(
        &mut stream,
        &mut connection,
        "session.list",
        Map::new(),
    ));
    let sessions = sessions.as_array().expect("session.list returns an array");
    assert!(
        sessions.is_empty(),
        "refusing to run: this run's own fresh server at {socket_path:?} already has a \
         session ({sessions:?}) - this tool must never draw a session someone else is using"
    );

    let mut params = Map::new();
    params.insert("label".to_string(), json!(SESSION_LABEL));
    params.insert("program".to_string(), json!(scenario.program));
    let created = ok_value(call(&mut stream, &mut connection, "session.new", params));
    let session_id = created
        .get("id")
        .and_then(Value::as_str)
        .expect("session.new returns {\"id\": ...}")
        .to_string();

    let mut params = Map::new();
    params.insert("target".to_string(), json!(session_id));
    let tabs = ok_value(call(&mut stream, &mut connection, "tab.list", params));
    let tab_id = tabs
        .as_array()
        .and_then(|tabs| tabs.first())
        .and_then(|tab| tab.get("id"))
        .and_then(Value::as_str)
        .expect("a fresh session has one tab")
        .to_string();

    let tab_target = format!("{session_id}:{tab_id}");

    // `a-window-to-work-in` task 27's own addition (`scenario::SetupCall`'s own doc): every
    // `[[setup]]` call the scenario names, in order, over this same control connection -
    // before `verify_pane_running_the_scenario`/the single `pane.attach` call that follows,
    // and before the headless window (`HeadlessAppContext::open_window`, below) is ever
    // created, so `AppWindow::new` attaches to whatever shape these calls left the tab in,
    // exactly as if a person had typed them at the command line first. A fresh scenario with
    // no `[[setup]]` table (every one before this task) makes this loop a no-op, unchanged
    // from before this task.
    let mut last_pane_params = Map::new();
    last_pane_params.insert("target".to_string(), json!(tab_target));
    let initial_panes = ok_value(call(
        &mut stream,
        &mut connection,
        "pane.list",
        last_pane_params,
    ));
    let mut last_pane_id = initial_panes
        .as_array()
        .and_then(|panes| panes.first())
        .and_then(|pane| pane.get("id"))
        .and_then(Value::as_str)
        .expect(
            "a freshly created session's one tab has one pane, before any setup call has run",
        )
        .to_string();
    for (index, setup_call) in scenario.setup.iter().enumerate() {
        let mut params = setup_call.params.clone();
        if let Some(Value::String(target)) = params.get_mut("target") {
            *target = substitute_target(target, &tab_target, &last_pane_id);
        }
        let response = call(&mut stream, &mut connection, &setup_call.method, params);
        let result = match response {
            Response::Ok(value) => value,
            // This task's own wrapper, not the bare `ok_value` every other call in this file
            // still uses unchanged: `ok_value`'s own panic message names neither the method
            // nor which call in the scenario's own order failed, which a scenario author
            // chasing a refused `[[setup]]` call needs to find it quickly.
            Response::Error(error) => panic!(
                "scenario {name:?}: setup call {index} ({method:?}) was refused by the \
                 server: {error:?}",
                method = setup_call.method,
            ),
        };
        // `pane.split`'s own reply, read directly (confirmed against the real server while
        // building this task, never assumed): `Returns::Identifier`'s wire form for this
        // method is `{"id": "<hex>"}`, an object, never a bare string.
        if let Some(new_pane_id) = result.get("id").and_then(Value::as_str) {
            last_pane_id = new_pane_id.to_string();
        }
    }

    // Proves the setup loop above actually ran, in order, before the window or the first
    // frame exist - not merely before the first *sampled* frame (`a-window-to-work-in`
    // task 27's own "Execution tests owed"): every `[[setup]]` call in this tool's own
    // fixtures is a `pane.split`, so the tab must now hold exactly one pane per setup call
    // plus the one it started with. A scenario with no `[[setup]]` table (every one before
    // this task) still runs this check, harmlessly - it asserts the tab's one original pane
    // is still the only one, the same thing `verify_pane_running_the_scenario` below is
    // about to read anyway.
    let mut panes_after_setup_params = Map::new();
    panes_after_setup_params.insert("target".to_string(), json!(tab_target));
    let panes_after_setup = ok_value(call(
        &mut stream,
        &mut connection,
        "pane.list",
        panes_after_setup_params,
    ));
    let pane_count_after_setup = panes_after_setup
        .as_array()
        .expect("pane.list returns an array")
        .len();
    let expected_pane_count = 1 + scenario.setup.len();
    assert_eq!(
        pane_count_after_setup, expected_pane_count,
        "scenario {name:?}: expected {expected_pane_count} pane(s) after {} setup call(s) \
         (the tab's one original pane plus one per setup call, each a `pane.split` in this \
         tool's own fixtures) but the server reports {pane_count_after_setup} - the setup \
         calls did not run as expected, before the window was ever created",
        scenario.setup.len(),
    );

    let pane_id = verify_pane_running_the_scenario(
        &mut stream,
        &mut connection,
        &tab_target,
        &scenario.program,
    );
    // Left `/`-shaped deliberately, alongside `startup.rs`'s own
    // `attach_target` (that file's own comment has the full reason):
    // `AppWindow::new`, below, runs `startup::run` internally and builds
    // its own `attach_target` independently of this variable, so
    // migrating this one would not even remove the crash - it would
    // only make this file's own exception less visible next to it. Built
    // fresh from `session_id`/`tab_id`, not by appending to `tab_target`
    // above (which is itself colon-joined, migrated): concatenating
    // `/{pane_id}` onto a colon-joined string would mix separators into
    // one string neither grammar accepts as the three-part path it
    // means, found the same way the rest of this exception was - by
    // running the real capture and reading what the server refused.
    let pane_target = format!("{session_id}/{tab_id}/{pane_id}");

    let mut params = Map::new();
    params.insert("target".to_string(), json!(pane_target));
    let (id, bytes) = connection
        .call("pane.attach", params)
        .expect("a valid call");
    stream.write_all(&bytes).expect("send pane.attach");
    let attached_value = ok_value(block_until_reply(&mut stream, &mut connection, id));
    let attached: PaneAttached =
        serde_json::from_value(attached_value).expect("pane.attach's reply is a PaneAttached");
    connection.open_stream(attached.stream);

    // The real, headless, off-screen window (never shown - `HeadlessAppContext::open_window`
    // is the only way a window is opened, per every task in this intent).
    let platform = gpui_platform::current_platform(true);
    let text_system = platform.text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text_system,
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    let scenario_clock = Rc::new(sampler::ScenarioClock::new());
    let typed_window = cx
        .open_window(size(px(900.0), px(600.0)), |window, app| {
            app.new(|cx| {
                AppWindow::new(
                    window,
                    cx,
                    scenario.program.clone(),
                    Rc::clone(&scenario_clock) as Rc<dyn steg_app::clock::Clock>,
                )
            })
        })
        .expect("opening an unshown headless window never touches the screen");
    // `capture_screenshot`/`dispatch_keystroke` take gpui's own type-erased handle;
    // `AppWindow::last_applied_seq` (`sampler::model_seq`'s own doc) needs the typed one back
    // - both name the same window, kept as two handles rather than downcasting on every call.
    let window: AnyWindowHandle = typed_window.into();

    // (b) (task 09): a second, never-shown headless window, alongside the real one - any
    // trivial `Render` (`gpui::Empty` is enough; it is never sampled, never attached to
    // anything pane-side, and its only job is to exist as something `activate_window()` can
    // be called on). Dropping the real window back to inactive needs a second window to
    // hand `TestPlatform`'s one active-window slot to - there is no public "deactivate" call
    // on `Window` or `HeadlessAppContext` at all (confirmed directly against the pinned
    // gpui commit, this task's own pull request).
    let decoy: AnyWindowHandle = cx
        .open_window(size(px(1.0), px(1.0)), |_window, app| app.new(|_cx| Empty))
        .expect("opening an unshown headless window never touches the screen")
        .into();

    // (a) (task 09): activate the real window once it is open, before the first scripted
    // step, the same way a real launch does (`crates/app/src/window.rs::run`'s own
    // `cx.activate(true)`, the nearest existing parallel, though a different, app-wide API
    // on a different context - `Window::activate_window` is the per-window call that
    // actually flips `is_window_active()` under `HeadlessAppContext`). Drained and confirmed
    // immediately, rather than assumed: `TestPlatform::set_active_window` only flips the
    // window's own `active` cell once its own spawned task is drained by
    // `run_until_parked`, never synchronously inside `activate_window()` itself.
    cx.update_window(window, |_, window, _cx| window.activate_window())
        .expect("activate the real window before the scripted timeline starts");
    cx.run_until_parked();
    let activated = cx
        .update_window(window, |_, window, _cx| window.is_window_active())
        .expect("the headless window is still open");
    assert!(
        activated,
        "activate_window() on the real window never flipped is_window_active() to true - \
         refusing to start the scripted timeline against a window the harness cannot \
         confirm is active"
    );

    let out_dir = workspace_root.join("target/scenarios").join(&name);

    let mut drawing = sampler::Drawing {
        cx: &mut cx,
        window,
        typed_window,
        decoy,
        clock: &scenario_clock,
    };

    // Nothing has been seen on the wait connection yet - the attach wait's own first frame
    // seeds this (`wait.rs`'s own doc: `0` is never a real `seq`), and the scripted timeline
    // below keeps comparing against it rather than starting over at `0` as if nothing had
    // happened yet.
    let mut last_seq: u64 = 0;
    // Waits (bounded, R6) for `AppWindow`'s own startup thread to attach and declare its
    // size - this run's own connection never declares one itself, so the next real frame
    // on `attached.stream` can only be that (the module doc on `sampler::wait_for_attach`).
    // Dispatching the scripted timeline's first key before this resolves would reach a
    // window still in `Phase::Connecting`, where nothing is sent anywhere.
    sampler::wait_for_attach(
        &mut drawing,
        &mut stream,
        &mut connection,
        attached.stream,
        &mut last_seq,
        scenario.interval,
    );

    // (d), re-checked immediately before the scripted timeline starts, not only at setup:
    // the pane this run is about to draw must still be running the scenario's own program.
    verify_pane_running_the_scenario(&mut stream, &mut connection, &tab_target, &scenario.program);

    let frame_count = sampler::run(
        &mut drawing,
        &mut stream,
        &mut connection,
        attached.stream,
        &mut last_seq,
        &scenario,
        &out_dir,
    );

    println!(
        "capture-scenario: wrote {} stills and a {}-frame recording for {name:?} to {}",
        scenario.steps.len(),
        frame_count,
        out_dir.display()
    );
}

/// (d): reads `pane.list` for `tab_target`'s own first pane and asserts, against what the
/// server itself reports, that it is running `expected_program` - never assumed from having
/// just started it. Returns the pane's own id. `program_text` in
/// `crates/server/src/dispatch/pane.rs` is `argv.join(" ")` for a `Program::Command` - the
/// same join this mirrors, so the comparison matches the server's own formatting exactly,
/// not an assumption about it.
///
/// # Panics
/// If `tab_target` has no pane, or its pane is not running `expected_program`.
fn verify_pane_running_the_scenario(
    stream: &mut UnixStream,
    connection: &mut Connection,
    tab_target: &str,
    expected_program: &[String],
) -> String {
    let mut params = Map::new();
    params.insert("target".to_string(), json!(tab_target));
    let panes = ok_value(call(stream, connection, "pane.list", params));
    let pane = panes
        .as_array()
        .and_then(|panes| panes.first())
        .unwrap_or_else(|| panic!("{tab_target} has no pane to draw"));
    let expected = expected_program.join(" ");
    assert_eq!(
        pane.get("program").and_then(Value::as_str),
        Some(expected.as_str()),
        "refusing to draw {tab_target}'s pane: the server reports a different program than \
         the scenario's own ({expected:?}) - this tool never draws a pane it cannot confirm \
         is running the scenario it was given"
    );
    assert_eq!(
        pane.get("program_status").and_then(Value::as_str),
        Some("running"),
        "refusing to draw {tab_target}'s pane: its program is not running - a long-lived \
         scenario program should never end on its own (if it did, `resolve_pane`'s own \
         `tab.new` fallback in crates/app/src/startup.rs would otherwise start the real \
         login shell for the next attach, which this tool must never draw)"
    );
    pane.get("id")
        .and_then(Value::as_str)
        .expect("a pane record always has an id")
        .to_string()
}

fn resolve_binary() -> PathBuf {
    std::env::var_os("STEG_BINARY")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            panic!(
                "STEG_BINARY must be set to the built steg binary - this example's own directory \
             (target/<profile>/examples/) never holds it beside itself the way \
             crates/app/src/startup.rs::resolve_binary's other fallback assumes; the \
             justfile's own capture-scenario recipe builds steg and sets this"
            )
        })
}

fn workspace_root() -> PathBuf {
    // Workspace-root-relative, regardless of the directory `cargo run` is invoked from -
    // `crates/app` is two levels under the workspace root this example's own
    // `CARGO_MANIFEST_DIR` resolves to (the same derivation task 05's own narrow example
    // already used).
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/app is two levels under the workspace root")
        .to_path_buf()
}

/// Substitutes a `[[setup]]` call's own `target` parameter, resolved fresh for each call
/// (kept here, in `main.rs`, rather than on `scenario::SetupCall` itself - a setup call for
/// a method still on the server's old, slash-separated target grammar, if one is ever added,
/// would need a different substitution entirely, which is why this stays at the one place
/// that actually knows which methods this task's own scenarios call): `"$tab"` is this run's
/// own tab (`tab_target`, already the new, colon-separated grammar `pane.split`'s own target
/// needs); `"$last_pane"` is the pane the most recent setup call resolved or created, or the
/// tab's one original pane before any setup call has run (`last_pane_id`), in that same
/// grammar's own `[session:]tab.pane` form. Any other string passes through unchanged - a
/// setup call naming a real id directly, not a substitution, is not this function's concern
/// to validate; the server is.
fn substitute_target(target: &str, tab_target: &str, last_pane_id: &str) -> String {
    match target {
        "$tab" => tab_target.to_string(),
        "$last_pane" => format!("{tab_target}.{last_pane_id}"),
        other => other.to_string(),
    }
}

fn ok_value(response: Response) -> Value {
    match response {
        Response::Ok(value) => value,
        Response::Error(error) => panic!("the server refused a call: {error:?}"),
    }
}

/// Validates and sends one call, then blocks (bounded) until its own matching reply (by id)
/// arrives - the same shape `crates/server/tests/attach.rs`'s own `call_and_read_reply`
/// already uses. Every other frame decoded along the way (a `StreamControl` once this
/// connection is attached, for instance) is kept, not lost, and simply ignored here.
fn call(
    stream: &mut UnixStream,
    connection: &mut Connection,
    method: &str,
    params: Map<String, Value>,
) -> Response {
    let (id, bytes) = connection
        .call(method, params)
        .unwrap_or_else(|error| panic!("{method}: {error:?}"));
    stream
        .write_all(&bytes)
        .unwrap_or_else(|error| panic!("sending {method}: {error}"));
    block_until_reply(stream, connection, id)
}

fn block_until_reply(stream: &mut UnixStream, connection: &mut Connection, id: u64) -> Response {
    block_until(stream, connection, |incoming| match incoming {
        Incoming::Reply {
            id: reply_id,
            response,
        } if reply_id == id => Some(response),
        Incoming::Reply { .. }
        | Incoming::Hello(_)
        | Incoming::Request { .. }
        | Incoming::Event { .. }
        | Incoming::UnknownEvent { .. }
        | Incoming::StreamControl { .. }
        | Incoming::Data { .. }
        | Incoming::UnknownStream { .. }
        | Incoming::Malformed(_) => None,
    })
}

/// Reads from `stream` and polls `connection` until `want` recognises something, within
/// [`CALL_DEADLINE`] - bounded, never an open-ended block, the same shape every setup call
/// in this crate's own `startup.rs` already uses.
fn block_until<T>(
    stream: &mut UnixStream,
    connection: &mut Connection,
    mut want: impl FnMut(Incoming) -> Option<T>,
) -> T {
    let deadline = Instant::now() + CALL_DEADLINE;
    loop {
        if let Some(incoming) = connection.poll() {
            if let Some(value) = want(incoming) {
                return value;
            }
            continue;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(!remaining.is_zero(), "timed out waiting for a reply");
        stream
            .set_read_timeout(Some(remaining.min(Duration::from_millis(500))))
            .expect("set a read timeout");
        let mut buf = [0_u8; 65536];
        match stream.read(&mut buf) {
            Ok(0) => panic!("the server closed the connection"),
            Ok(n) => connection.receive(&buf[..n]),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(error) => panic!("reading from the server: {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::substitute_target;

    /// `"$tab"` substitutes to this run's own tab target, not the pane one.
    #[test]
    fn dollar_tab_substitutes_to_the_tab_target() {
        assert_eq!(
            substitute_target("$tab", "session:tab", "pane"),
            "session:tab"
        );
    }

    /// The other half of the same pair (R6's own "a branch... has its own test"):
    /// `"$last_pane"` substitutes to the tab target joined with the last pane's own id, not
    /// the bare tab target `"$tab"` already proves above.
    #[test]
    fn dollar_last_pane_substitutes_to_the_tab_target_joined_with_the_last_pane_id() {
        assert_eq!(
            substitute_target("$last_pane", "session:tab", "pane"),
            "session:tab.pane"
        );
    }

    /// Any other string - a scenario naming a real id directly, not one of the two
    /// substitution forms - passes through unchanged, not silently replaced.
    #[test]
    fn any_other_target_passes_through_unchanged() {
        assert_eq!(
            substitute_target("session:tab.some-real-pane-id", "session:tab", "pane"),
            "session:tab.some-real-pane-id"
        );
    }
}
