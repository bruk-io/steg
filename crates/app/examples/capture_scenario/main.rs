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
//! - (e) a scenario that gives a `zshrc` draws a real shell, so the recipe starts it a server
//!   of its own, `crates/server/examples/zsh_server.rs`, whose login home is a throwaway one.
//!   Before any shell starts there, [`start_probe_in_the_throwaway_home`] has the server show
//!   that home; against any other server this refuses, having started only `/bin/cat`.
//!
//! Usage: `capture_scenario <name> <home>`, where `<home>` is this run's throwaway home. With
//! `--write-zshrc` after it, only writes the scenario's `.zshrc` there, and its theme files, if it gives them, which
//! is how the recipe learns which server to start.

mod calls;
mod sampler;
mod scenario;
mod wait;

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{AnyWindowHandle, Empty, HeadlessAppContext, WindowAppearance, prelude::*, px, size};
use scenario::{Appearance, PaneProgram};
use serde_json::{Map, Value, json};
use steg_app::{Accessibility, AppWindow, Opening};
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
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (name, home, write_zshrc) = match args.as_slice() {
        [name, home] => (name.clone(), PathBuf::from(home), false),
        [name, home, flag] if flag == "--write-zshrc" => (name.clone(), PathBuf::from(home), true),
        _ => panic!("usage: capture_scenario <scenario-name> <home> [--write-zshrc]"),
    };

    let workspace_root = workspace_root();
    let scenario = scenario::Scenario::load(&workspace_root, &name);
    if write_zshrc {
        if let PaneProgram::Zsh { zshrc } = &scenario.program {
            std::fs::create_dir(&home).expect("make this run's throwaway home");
            std::fs::write(home.join(".zshrc"), zshrc).expect("write the scenario's .zshrc");
            if !scenario.themes.is_empty() {
                // Where the server looks for this home, which sets no XDG_CONFIG_HOME.
                let folder = home.join(".config/steg/themes");
                std::fs::create_dir_all(&folder).expect("make the themes folder");
                for (name, text) in &scenario.themes {
                    std::fs::write(folder.join(name), text).expect("write a scenario's theme");
                }
            }
        }
        return;
    }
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

    // (e): nothing below this may start a shell until the server's own home is known.
    let probe = match &scenario.program {
        PaneProgram::Zsh { .. } => Some(start_probe_in_the_throwaway_home(
            &mut stream,
            &mut connection,
            &home,
        )),
        PaneProgram::Command(_) => None,
    };

    // No `cwd`, on purpose: the server's own home is where the pane must start.
    let mut params = Map::new();
    params.insert("label".to_string(), json!(SESSION_LABEL));
    if let PaneProgram::Command(argv) = &scenario.program {
        params.insert("program".to_string(), json!(argv));
    }
    let created = ok_value(call(&mut stream, &mut connection, "session.new", params));
    if let Some(probe) = probe {
        close_session(&mut stream, &mut connection, &probe);
    }
    let session_id = created
        .get("id")
        .and_then(Value::as_str)
        .expect("session.new returns {\"id\": ...}")
        .to_string();

    let tab_id = first_id(&mut stream, &mut connection, "tab.list", &session_id);

    let tab_target = format!("{session_id}:{tab_id}");

    // `a-window-to-work-in` task 27's own addition (`scenario::SetupCall`'s own doc): every
    // `[[setup]]` call the scenario names, in order, over this same control connection -
    // before `verify_pane_running_the_scenario`/the single `pane.attach` call that follows,
    // and before the headless window (`HeadlessAppContext::open_window`, below) is ever
    // created, so `AppWindow::new` attaches to whatever shape these calls left the tab in,
    // exactly as if a person had typed them at the command line first. A fresh scenario with
    // no `[[setup]]` table (every one before this task) makes this loop a no-op, unchanged
    // from before this task.
    let first_pane_id = first_id(&mut stream, &mut connection, "pane.list", &tab_target);
    let mut targets = calls::Targets {
        session: session_id.clone(),
        tab: tab_target.clone(),
        last_pane: first_pane_id,
        last_tab: tab_id.clone(),
        last_session: session_id.clone(),
    };
    for (index, setup_call) in scenario.setup.iter().enumerate() {
        let mut params = setup_call.params.clone();
        if let Some(Value::String(target)) = params.get_mut("target") {
            *target = calls::substitute_target(target, &targets);
        }
        let response = call(&mut stream, &mut connection, &setup_call.method, params);
        let result = calls::ok_or_panic(
            response,
            &format!("scenario {name:?}: setup call {index}"),
            &setup_call.method,
        );
        calls::update_targets_from_reply(&setup_call.method, &result, &mut targets);
    }

    // What used to stand here - a check that the setup loop above actually ran, in order,
    // before the window or the first frame exist (`a-window-to-work-in` task 27's own
    // "Execution tests owed") - compared the server's own `pane.list` count against a
    // *predicted* one, `expected_pane_count = 1 + scenario.setup.len()`, assuming every
    // `[[setup]]` call was a `pane.split`. `a-window-to-work-in` task 09's own departure 4:
    // that assumption stopped holding the moment a scenario could also `pane.focus` or
    // `pane.close` from a `[[setup]]` table - a count predicted from call count can never be
    // right for those, so this tool no longer predicts one. Each call's own reply is already
    // checked above (`calls::ok_or_panic`), which is what actually proves the loop ran, in
    // order, before anything after it runs; a scenario that wants its own setup's pane count
    // checked declaratively adds a `[[step]] expect_pane_count = N` as its own first step
    // instead - the same mechanism a mid-scenario `Step::Call` uses for its own proof, counted
    // fresh from the server every time, never inferred.

    let pane_id = verify_pane_running_the_scenario(
        &mut stream,
        &mut connection,
        &tab_target,
        &scenario.program,
    );
    // `:`/`.`-joined, not `/` (`names-for-panes-nobody-named` R1, task
    // 07: the slash form no longer exists at all - this file's own
    // previous exception, left deliberately `/`-shaped because fixing it
    // alone would not have removed `window.rs`'s own crash, no longer
    // applies once the server refuses `/` everywhere a target is read).
    let pane_target = format!("{session_id}:{tab_id}.{pane_id}");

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
                    // A capture reads and writes nobody's record of the session shown last.
                    Opening {
                        program: scenario.program.argv().to_vec(),
                        last_session: None,
                    },
                    Rc::clone(&scenario_clock) as Rc<dyn steg_app::clock::Clock>,
                    Accessibility {
                        reduce_motion: always(scenario.reduce_motion),
                        increase_contrast: always(scenario.increase_contrast),
                    },
                    match scenario.appearance {
                        Appearance::Light => |_| WindowAppearance::Light,
                        Appearance::Dark => |_| WindowAppearance::Dark,
                    },
                    // There is no macOS window to move.
                    Rc::new(|_, _| {}),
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
    // step, the same way a real launch does (`crates/app/src/window.rs::open`'s own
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
        &mut targets,
    );

    if scenario.recording {
        println!(
            "capture-scenario: wrote {} stills and a {}-frame recording for {name:?} to {}",
            scenario.steps.len(),
            frame_count,
            out_dir.display()
        );
    } else if scenario.stills {
        println!(
            "capture-scenario: wrote {} stills for {name:?} to {}",
            scenario.steps.len(),
            out_dir.display()
        );
    } else {
        println!(
            "capture-scenario: ran {} steps for {name:?} and wrote no images, as it asks",
            scenario.steps.len()
        );
    }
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
    expected_program: &PaneProgram,
) -> String {
    let mut params = Map::new();
    params.insert("target".to_string(), json!(tab_target));
    let panes = ok_value(call(stream, connection, "pane.list", params));
    let pane = panes
        .as_array()
        .and_then(|panes| panes.first())
        .unwrap_or_else(|| panic!("{tab_target} has no pane to draw"));
    let expected = expected_program.reported();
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

/// (e): starts `/bin/cat` in a session of its own, naming no `cwd`, so that the server puts it
/// in its own login home (`resolve_default_cwd`, `crates/server/src/runtime/start.rs`), and
/// checks that this is `home`. A shell started later in the same server then reads its
/// start-up files from `home` and nowhere else. Returns the session, for the caller to close.
///
/// # Panics
/// If the server's home is any other folder, once the session is closed. The message names
/// neither folder: one of them would be a person's.
fn start_probe_in_the_throwaway_home(
    stream: &mut UnixStream,
    connection: &mut Connection,
    home: &Path,
) -> String {
    let home = home
        .canonicalize()
        .expect("this run's throwaway home should exist");
    let mut params = Map::new();
    params.insert("program".to_string(), json!(["/bin/cat"]));
    let created = ok_value(call(stream, connection, "session.new", params));
    let session = created
        .get("id")
        .and_then(Value::as_str)
        .expect("session.new returns {\"id\": ...}")
        .to_string();

    let tab = first_id(stream, connection, "tab.list", &session);
    let pane = first_id(stream, connection, "pane.list", &format!("{session}:{tab}"));
    let mut params = Map::new();
    params.insert(
        "target".to_string(),
        json!(format!("{session}:{tab}.{pane}")),
    );
    let shown = ok_value(call(stream, connection, "pane.show", params));
    let server_home = shown
        .get("cwd")
        .and_then(Value::as_str)
        .and_then(|cwd| Path::new(cwd).canonicalize().ok());
    if server_home.as_ref() != Some(&home) {
        close_session(stream, connection, &session);
        panic!(
            "refusing to start a shell: this server's home is not this run's throwaway one, so \
             a shell in it would read a person's own start-up files"
        );
    }
    session
}

/// A setting that is `on` whenever it is read.
fn always(on: bool) -> fn() -> bool {
    if on { || true } else { || false }
}

/// The id of the first thing `method` lists in `target`: a fresh session has one tab, and that
/// tab one pane.
fn first_id(
    stream: &mut UnixStream,
    connection: &mut Connection,
    method: &str,
    target: &str,
) -> String {
    let mut params = Map::new();
    params.insert("target".to_string(), json!(target));
    ok_value(call(stream, connection, method, params))
        .as_array()
        .and_then(|records| records.first())
        .and_then(|record| record.get("id"))
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("{method} lists nothing in a freshly made {target}"))
        .to_string()
}

fn close_session(stream: &mut UnixStream, connection: &mut Connection, session: &str) {
    let mut params = Map::new();
    params.insert("target".to_string(), json!(session));
    params.insert("force".to_string(), json!(true));
    ok_value(call(stream, connection, "session.close", params));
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

// `substitute_target`'s own unit tests moved to `calls.rs`'s own test module, alongside the
// function itself (`a-window-to-work-in` task 09's own departure 4: shared, not copied).
