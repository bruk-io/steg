//! Replaces this crate's own former placeholder (TASK-1.49's `run.rs`)
//! outright with the real path (TASK-1.119 AC #1): find or start a
//! server through the sdk, hand the parsed command's own method and
//! params to it over the wire, and exit with the status doc-2 section 6
//! gives. `api.call` is `main.rs`'s own special case, answered by
//! [`super::api_call::run`] instead, which shares this module's own
//! [`connect_and_handshake`]/[`block_until_reply`] - everything else,
//! including `server.start`'s own hand-written case, reaches
//! [`run`] below exactly once each (`server.start` through `main.rs`'s
//! own `run_server_start`, never through here).

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use clap::ArgMatches;
use steg_sdk::{
    ApiError, BUILD, ClientKind, ComesBack, ConnectError, ConnectOptions, Connection, Description,
    ErrorCode, Follows, Method, Response, ServerAge, ServerHello, WaitError, WireRole,
    compare_builds, connect_handshaken, description, parse_server_hello, wait_for,
    what_a_restart_ends,
};

use super::console::{Printed, note, print};
use super::exit::{
    api_error_status, bad_usage_status, connect_error_status, protocol_refused_status,
};
use super::output::render;
use super::params::extract_params;
use super::tree::{autostart_flag, json_flag, quiet_flag, verbose_flag};
use super::{api_show, pane_send, watch};

/// How long [`steg_sdk::connect_handshaken`] may spend finding or
/// starting a server, and waiting for its hello reply, per attempt - the
/// same 10 s the app's own `crates/app/src/startup.rs` uses for its
/// equivalent wait. Worst case (one EOF, one retry) is bounded by twice
/// this.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// The real path every generated command but `server.start`/`api.call`
/// takes. `api` is the same compiled-in [`Description`] `main.rs` already
/// built the command tree from; `method` is the one this invocation
/// resolved to; `matches` is that method's own leaf `ArgMatches` (also
/// where the global `--autostart`/`--no-autostart`/`--json`/`-q` flags
/// are read from, since they are `global(true)` on the root command). A
/// successful reply's own bytes are [`super::output::render`]'s job
/// (TASK-1.120), not this function's - it only writes whatever that
/// returns (or nothing, for `Returns::Nothing`'s own empty `Vec`). A method
/// that events follow goes on to print those ([`watch::follow`]).
#[must_use]
pub fn run(api: &Description, method: &Method, matches: &ArgMatches) -> i32 {
    let mut params = extract_params(method, matches);
    let dotted = method.name.dotted();
    let streams = matches!(method.follows, Follows::Events(_));

    // Both before any server is found or started: they are bad usage.
    let prepared = if dotted == "pane.send" {
        pane_send::fill_text(&mut params, &mut std::io::stdin()).map(|()| None)
    } else if streams {
        watch::take_timeout(&mut params)
    } else {
        Ok(None)
    };
    let whole_api = dotted == "api.show" && !params.contains_key("target");
    let timeout = match prepared {
        Ok(timeout) => timeout,
        Err(message) => {
            eprintln!("steg: {message}");
            return bad_usage_status();
        }
    };

    let autostart = autostart_flag(matches);
    let json = json_flag(matches);
    let quiet = quiet_flag(matches);
    let verbose = verbose_flag(matches);

    let connected = if dotted == "server.stop" {
        connect_to_stop(autostart, verbose)
    } else {
        connect_and_handshake(autostart, verbose)
    };
    let (mut stream, mut connection) = match connected {
        Ok(pair) => pair,
        Err(status) => return status,
    };
    note(verbose, &format!("calling {dotted}"));

    let (id, bytes) = match connection.call(&dotted, params) {
        Ok(pair) => pair,
        Err(err) => return report_api_error(api, &err),
    };
    if let Err(err) = stream.write_all(&bytes) {
        eprintln!("steg: writing to the server: {err}");
        return connect_error_status(&ConnectError::Io(err));
    }

    match block_until_reply(&mut stream, &mut connection, id) {
        Ok(Response::Ok(value)) => {
            let rendered = if whole_api {
                api_show::render_whole(&value, json, quiet)
            } else {
                render(&method.returns, &value, json, quiet)
            };
            match rendered {
                Ok(bytes) => {
                    let printed = print(&bytes);
                    if streams && printed == Printed::All {
                        return watch_events(api, &mut stream, &mut connection, timeout);
                    }
                    printed.status()
                }
                Err(err) => {
                    eprintln!("steg: {err}");
                    // `err` (a `RenderError`) is the `io::Error`'s own
                    // source, not flattened into a `String` first (.claude/
                    // rules/rust.md: "add context... never by turning it
                    // into a string") - `io::Error::other` takes anything
                    // `Into<Box<dyn Error + Send + Sync>>`, which `RenderError`
                    // already satisfies through its own `std::error::Error`
                    // impl.
                    connect_error_status(&ConnectError::Io(std::io::Error::other(err)))
                }
            }
        }
        Ok(Response::Error(err)) => report_api_error(api, &err),
        Err(err) => {
            eprintln!("steg: {err}");
            connect_error_status(&err)
        }
    }
}

/// Prints a refusal, then what the target could have been, one to a line
/// (doc-2 section 4), and gives its exit status.
pub(super) fn report_api_error(api: &Description, err: &ApiError) -> i32 {
    eprintln!("steg: {}", err.message);
    for candidate in &err.candidates {
        eprintln!("{candidate}");
    }
    api_error_status(api, err.code)
}

/// Prints events until something ends the watch, and gives its exit status.
fn watch_events(
    api: &Description,
    stream: &mut UnixStream,
    connection: &mut Connection,
    timeout: Option<u64>,
) -> i32 {
    match watch::follow(stream, connection, &mut std::io::stdout(), timeout) {
        watch::Ended::TimedOut => {
            let seconds = timeout.unwrap_or_default();
            eprintln!("steg: the watch's own {seconds} second timeout passed");
            api_error_status(api, ErrorCode::TimedOut)
        }
        watch::Ended::ReaderGone => Printed::ReaderGone.status(),
        watch::Ended::OutputFailed => Printed::Failed.status(),
        watch::Ended::Failed(err) => {
            eprintln!("steg: {err}");
            connect_error_status(&ConnectError::Io(err))
        }
    }
}

/// Finds or starts a server (through the sdk, with the retry-once EOF
/// protection TASK-1.119 AC #4 adds), shakes hands, and hands back a
/// connected stream and a fresh [`Connection`] ready to [`Connection::call`]
/// on - the shared first half of both [`run`] and `super::api_call::run`.
/// On any failure, the message is already printed to stderr and `Err`
/// carries the exit status doc-2 section 6 gives it, so every caller only
/// has to `return` it.
///
/// Reads `STEG_SESSION`/`STEG_TAB`/`STEG_PANE` off this process's own
/// environment and carries them on the hello (TASK-1.51, doc-2 §4): the
/// server sets exactly these three in a pane's own program's environment
/// (`crates/server/src/env.rs`), so a `steg` invoked with no target, run as
/// a pane's own program, tells the server which pane, tab and session it is,
/// with every other client (or a CLI run outside any pane) simply having all
/// three absent, the same `None` this crate's own `connect_handshaken` call
/// already sent before this task. No code reads or sets `STEG_SERVER` here:
/// `steg_sdk::local_socket::resolve_path` already reads it directly (the
/// identical explicit-override environment variable `STEG_SOCKET_PATH`
/// named before TASK-1.147's rename), since `ConnectOptions.socket_path`
/// below is already `None`, so adding a second reader of the same variable
/// in this crate would be a second place that decides which socket to dial
/// (`.claude/rules/architecture.md`: the sdk is steg's public interface, and
/// a consumer only ever supplies the transport).
pub(super) fn connect_and_handshake(
    autostart: bool,
    verbose: bool,
) -> Result<(UnixStream, Connection), i32> {
    connect_or_report(autostart, verbose, |err| {
        eprintln!("steg: {err}");
        connect_error_status(err)
    })
}

/// [`connect_and_handshake`] for `server stop`, which never starts a server:
/// with none running there is nothing to stop, and that is success (doc-2
/// section 8). `--no-autostart` keeps its status 4.
fn connect_to_stop(autostart: bool, verbose: bool) -> Result<(UnixStream, Connection), i32> {
    connect_or_report(false, verbose, |err| {
        eprintln!("steg: {err}");
        if autostart && matches!(err, ConnectError::NoServerRunning) {
            0
        } else {
            connect_error_status(err)
        }
    })
}

fn connect_or_report(
    autostart: bool,
    verbose: bool,
    failed: impl FnOnce(&ConnectError) -> i32,
) -> Result<(UnixStream, Connection), i32> {
    let binary = match std::env::current_exe() {
        Ok(path) => path,
        Err(err) => {
            eprintln!("steg: could not find my own binary to autostart with: {err}");
            return Err(4);
        }
    };
    let options = ConnectOptions {
        binary,
        socket_path: None,
        autostart,
        connect_timeout: CONNECT_TIMEOUT,
    };

    let session = std::env::var("STEG_SESSION").ok();
    let tab = std::env::var("STEG_TAB").ok();
    let pane = std::env::var("STEG_PANE").ok();

    let (stream, hello_payload) = match connect_handshaken(
        &options,
        &format!("steg-cli/{}", env!("CARGO_PKG_VERSION")),
        ClientKind::Cli,
        None,
        session.as_deref(),
        tab.as_deref(),
        pane.as_deref(),
    ) {
        Ok(pair) => pair,
        Err(err) => return Err(failed(&err)),
    };

    let mut stream = stream;
    let mut connection = Connection::new(WireRole::Client, description());
    match parse_server_hello(&hello_payload) {
        Ok(hello) => {
            note(verbose, &format!("connected to {}", hello.server));
            tell_server_age(&hello, &mut stream, &mut connection);
        }
        Err(message) => {
            eprintln!("steg: {message}");
            return Err(protocol_refused_status());
        }
    }

    Ok((stream, connection))
}

/// Says on standard error, in one line, that the server and this `steg` are different builds,
/// and which is older. One nobody can read is not worth failing over.
fn tell_server_age(hello: &ServerHello, stream: &mut UnixStream, connection: &mut Connection) {
    let age = compare_builds(&BUILD, hello.build.as_ref());
    // What a restart brings back is the running server's to say, so an older one is asked.
    let comes_back = match age {
        ServerAge::ServerOlder => ask_what_comes_back(stream, connection),
        ServerAge::Same | ServerAge::ServerNewer => ComesBack::Nothing,
    };
    if let Some(notice) = age_notice(age, comes_back) {
        let _ = writeln!(std::io::stderr(), "steg: {notice}");
    }
}

/// Asks the running server what a restart of it brings back. One that does not answer, or
/// does not say, brings nothing back.
fn ask_what_comes_back(stream: &mut UnixStream, connection: &mut Connection) -> ComesBack {
    let Ok((id, bytes)) = connection.call("server.show", serde_json::Map::new()) else {
        return ComesBack::Nothing;
    };
    if stream.write_all(&bytes).is_err() {
        return ComesBack::Nothing;
    }
    match block_until_reply(stream, connection, id) {
        Ok(Response::Ok(record)) if record["restores"] == true => ComesBack::Layout,
        _ => ComesBack::Nothing,
    }
}

/// The notice for `age`, or none when the two are the same build. It never names `--force`,
/// which would end sessions without asking.
fn age_notice(age: ServerAge, comes_back: ComesBack) -> Option<String> {
    match age {
        ServerAge::Same => None,
        ServerAge::ServerOlder => Some(format!(
            "the running server is an older build than this steg; restart it with \
             `steg server stop`: {}",
            what_a_restart_ends(comes_back)
        )),
        ServerAge::ServerNewer => {
            Some("this steg is an older build than the running server".to_owned())
        }
    }
}

/// Asks the server that is already running to stay up with no clients, as one
/// started explicitly does (doc-8 R3). Starts none, and prints nothing but that
/// the server is another build: one that stops by itself just now is the
/// caller's to replace, not a failure.
///
/// # Errors
/// Whatever kept the server from being asked or from answering.
pub fn keep_server_up() -> Result<(), ConnectError> {
    let other = |message: String| ConnectError::Io(std::io::Error::other(message));
    let options = ConnectOptions {
        // Never run: `autostart` is off.
        binary: std::path::PathBuf::new(),
        socket_path: None,
        autostart: false,
        connect_timeout: CONNECT_TIMEOUT,
    };
    let client = format!("steg-cli/{}", env!("CARGO_PKG_VERSION"));
    let (mut stream, hello) =
        connect_handshaken(&options, &client, ClientKind::Cli, None, None, None, None)?;
    let hello = parse_server_hello(&hello).map_err(other)?;

    let mut connection = Connection::new(WireRole::Client, description());
    let (id, bytes) = connection
        .call("server.start", serde_json::Map::new())
        .map_err(|err| other(err.message))?;
    stream.write_all(&bytes).map_err(ConnectError::Io)?;
    match block_until_reply(&mut stream, &mut connection, id)? {
        Response::Ok(_) => {
            tell_server_age(&hello, &mut stream, &mut connection);
            Ok(())
        }
        Response::Error(err) => Err(other(err.message)),
    }
}

/// Reads from `stream` until the reply to the call `id` arrives.
pub(super) fn block_until_reply(
    stream: &mut UnixStream,
    connection: &mut Connection,
    id: u64,
) -> Result<Response, ConnectError> {
    let other = |message: String| ConnectError::Io(std::io::Error::other(message));
    wait_for(
        |buf| stream.read(buf),
        connection,
        |incoming| incoming.into_reply_to(id),
    )
    .map_err(|err| match err {
        WaitError::Io(err) => ConnectError::Io(err),
        WaitError::Malformed(message) => other(message),
        WaitError::Closed => other("the server closed the connection before answering".into()),
    })
}
