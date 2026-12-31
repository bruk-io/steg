//! The server, the CLI, and the entry point that starts a server, shipped as
//! one binary (R61, doc-16). This crate holds the CLI; a thin client whose
//! commands come from the API description (R32), with no protocol code of
//! its own (R101) - and no server logic of its own (R98).
//!
//! `server start [--on-demand]` (TASK-1.77) stays the one hand-written case
//! for what it *does* (TASK-1.49's own dependency note): starting a server
//! calls `steg_server::attempt`/`run`/`detach` directly, which a command that is *calling* a method (generated,
//! `steg::cli::build`) never does - a server being started never had a
//! server to connect to in the first place. But there is only one parser:
//! the generated tree reads every invocation, including `server start`'s
//! own, so `--on-demand`/`--no-on-demand` (doc-2 section 5: both always
//! accepted, last one wins), an unrecognised flag, and `--help` all mean
//! what the description says they mean, with no second grammar to drift
//! from it - a review finding on this task's first pass found the earlier
//! version matched `server start`'s literal argv instead, so
//! `--no-on-demand` fell through to the placeholder below, parsed as
//! valid, silently. Every other command is built from the API description
//! at run time (TASK-1.49); `api.call` is `steg::cli::api_call::run`'s own
//! case (TASK-1.119 AC #5: parameters from stdin, output always JSON); every
//! remaining command reaches `steg::cli::run`, which really connects and
//! calls now (TASK-1.119 AC #1, replacing that task's own placeholder
//! outright).

use std::io::IsTerminal as _;

use serde_json::Value;
use steg_sdk::ConnectError;
use steg_server::Arbitration;

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    std::process::exit(run_generated(argv));
}

/// The whole tree `steg::cli::build` generates from the API description,
/// `version` and `completion` (doc-2 section 2's two non-method commands),
/// and `steg`/`steg <noun>` alone listing rather than failing (this task's
/// own engineer decision 1, taken). `server.start` is the one method whose
/// parsed result is handed to this crate's own hand-written behaviour
/// (`run_server_start`) instead of the placeholder - still parsed, validated
/// and `--help`ed by the one generated tree, same as every other method.
fn run_generated(argv: Vec<String>) -> i32 {
    let api = steg_sdk::description();
    let colour = steg::cli::colour_choice(&argv, std::io::stdout().is_terminal());
    let tree = steg::cli::build(&api).color(colour);
    let matches = tree.get_matches_from(argv);

    match matches.subcommand() {
        None => {
            let rows: Vec<(&str, &str)> = api
                .nouns()
                .into_iter()
                .map(|noun| (noun, steg_sdk::noun_summary(noun).unwrap_or_default()))
                .collect();
            steg::cli::print(steg::cli::align_two_columns(&rows).as_bytes()).status()
        }
        Some(("version", _)) => {
            steg::cli::print(concat!(env!("CARGO_PKG_VERSION"), "\n").as_bytes()).status()
        }
        Some(("completion", sub)) => {
            let shell = *sub
                .get_one::<clap_complete::Shell>("shell")
                .expect("required");
            // Into memory first: `generate` panics when its writer fails.
            let mut script = Vec::new();
            clap_complete::generate(shell, &mut steg::cli::build(&api), "steg", &mut script);
            steg::cli::print(&script).status()
        }
        Some((noun, noun_matches)) => match noun_matches.subcommand() {
            None => {
                let rows: Vec<(&str, &str)> = api
                    .verbs_of(noun)
                    .iter()
                    .map(|method| (method.name.verb.as_str(), method.summary.as_str()))
                    .collect();
                steg::cli::print(steg::cli::align_two_columns(&rows).as_bytes()).status()
            }
            Some((verb, verb_matches)) => {
                let dotted = format!("{noun}.{verb}");
                let method = api
                    .method(&dotted)
                    .expect("every generated subcommand names a described method");
                if dotted == "server.start" {
                    let params = steg::cli::extract_params(method, verb_matches);
                    // Absent (neither flag given) is off, same as every
                    // other switch left out (doc-2 section 3: "a property
                    // left out is unchanged") - `server.start` has no
                    // existing state for it to leave unchanged, so absent
                    // means the explicit, stays-up-with-no-clients kind.
                    let on_demand = params
                        .get("on_demand")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    run_server_start(on_demand, steg::cli::verbose_flag(verb_matches))
                } else if dotted == "api.call" {
                    steg::cli::api_call::run(&api, verb_matches)
                } else {
                    steg::cli::run(&api, method, verb_matches)
                }
            }
        },
    }
}

/// Starts a server, explicitly (`on_demand: false`) or on demand. An explicit
/// start that finds one running has that one stay up instead. Prints nothing
/// on success (doc-2 section 3), says what happened when `verbose`, and returns the exit status doc-2
/// section 6 gives for each outcome (the plan's own table).
fn run_server_start(on_demand: bool, verbose: bool) -> i32 {
    // First, while this is the only thread. Held until this is the server.
    let signals = match steg_server::StopSignals::block(!on_demand) {
        Ok(signals) => signals,
        Err(err) => {
            eprintln!("steg: could not start a server: {err}");
            return 4;
        }
    };
    let mut config = steg_server::ServerConfig::default();
    // The login identity (doc-8 R99, TASK-1.87) - cheap (a local
    // passwd lookup, no child process), so resolved here, before the
    // socket is even bound: a directory-service-bound account's own
    // lookup *can* stall (TASK-1.77's own accepted risk for this exact
    // call), bounded by `login_identity_timeout`. Capturing the actual
    // environment is deliberately *not* done here - see below, after
    // the socket is bound.
    config.login = steg_server::LoginShell::resolve_identity(config.login_identity_timeout);
    let xdg_state_home = std::env::var_os("XDG_STATE_HOME").map(std::path::PathBuf::from);
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    config.state_dir = steg_sdk::state_dir(xdg_state_home.as_deref(), home.as_deref());
    config.ids_from_clock = true;
    let socket_path = steg_server::resolve_socket_path(&config);
    let mut tries = 3;
    let arbitration = loop {
        let arbitration = steg_server::attempt(&config, &socket_path);
        if on_demand || !matches!(arbitration, Ok(Arbitration::AlreadyRunning)) {
            break arbitration;
        }
        // The running server may be one that stops by itself, and an explicit
        // start means one that does not (doc-8 R3).
        tries -= 1;
        match steg::cli::keep_server_up() {
            Ok(()) => break arbitration,
            Err(err) if tries == 0 || matches!(err, ConnectError::Timeout) => {
                eprintln!("steg: could not keep the running server up: {err}");
                return steg::cli::exit::connect_error_status(&err);
            }
            // It was stopping as this found it, so start one in its place.
            Err(_) => {}
        }
    };
    match arbitration {
        Ok(Arbitration::AlreadyRunning) => {
            steg::cli::note(verbose, "a server is already running");
            0
        }
        Ok(Arbitration::Refuse(reason)) => {
            eprintln!("steg: could not start a server: {reason}");
            4
        }
        Err(err) => {
            eprintln!("steg: could not start a server: {err}");
            4
        }
        Ok(Arbitration::Became(handle)) => {
            let stopper = steg_server::Stopper::new();
            if let Err(err) = signals.stop(stopper.clone()) {
                eprintln!("steg: could not start a server: {err}");
                return 4;
            }

            // Said strictly after `attempt` has already bound the listener
            // (`Arbitration::Became` is only ever returned once `bind_with_mode`
            // has already succeeded) - a client connecting the instant this
            // line appears is guaranteed to succeed, not racing the bind.
            steg::cli::note(verbose, "started a new server");
            if on_demand && let Err(err) = steg_server::detach() {
                eprintln!(
                    "steg: could not detach from this terminal ({err}); continuing \
                     attached - closing this terminal will end this server"
                );
            }

            // R99's idle stop (TASK-1.86): only an on-demand start ever gets
            // one, and explicitly, never as `ServerConfig::default()`'s own
            // default - that default is shared between this branch and an
            // explicit start, and R99 forbids an explicit one from ever
            // idle-stopping.
            if on_demand {
                config.idle_timeout = Some(steg_server::DEFAULT_IDLE_TIMEOUT);
            }

            // The login shell's own environment (doc-8 R99, TASK-1.87) -
            // captured here, deliberately: the socket is already bound
            // (so a client's `connect()` already succeeds, racing
            // nothing), and `run` below has not been called yet (so this
            // bounded wait delays a client's *first request*, never its
            // `connect()`). On any failure, the fallback is a fixed,
            // minimal environment, never this process's own inherited
            // one - reported here, since `steg-server` itself prints
            // nothing. `build_login_shell` is the one place this
            // "capture, then report a fallback" step is written - shared
            // with TASK-1.87's own fixture-only entry point for tests
            // (`crates/steg/tests/fixtures/fixture_server.rs`), which
            // calls it with a fabricated identity instead of the real
            // one just resolved above.
            let identity = steg_server::LoginIdentity {
                shell: std::path::PathBuf::from(&config.login.argv0),
                home: std::path::PathBuf::from(&config.login.home),
                user: config.login.user.clone(),
            };
            let (login, fallback_reason) =
                steg_server::build_login_shell(identity, config.login_environment_timeout);
            config.login = login;
            if let Some(reason) = fallback_reason {
                eprintln!(
                    "steg: could not capture the login shell's environment ({reason:?}); \
                     panes will start with a minimal default environment instead"
                );
            }

            match steg_server::run(handle, &socket_path, &config, &stopper, None) {
                Ok(()) => 0,
                Err(_) => 1,
            }
        }
    }
}
