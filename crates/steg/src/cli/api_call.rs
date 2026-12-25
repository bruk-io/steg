//! `api call <method>` (TASK-1.119 AC #5): the one command this task
//! special-cases outside the generic path in `connect.rs`, for two
//! reasons doc-2 states about it specifically (section 2, section 3):
//! its parameters are read from standard input as one JSON object, not
//! from flags, and its own output is JSON by its nature - never gated on
//! `--json` the way every other generated command's success output is
//! (TASK-1.119 AC #3's own exception). `-q`/`--quiet` gets the same
//! exception, read and silently ignored (TASK-1.120): the called
//! method's own `Returns` may not even be known to this binary - `api
//! call` exists precisely for "a method a plugin adds before the CLI
//! knows it" (`crates/sdk/src/description/methods/api.rs`'s own doc
//! comment) - so there is nothing for `output::render`'s own `fields[0]`
//! rule to read a reduction from.

use std::io::Write as _;
use std::io::{IsTerminal as _, Read};

use clap::ArgMatches;
use serde_json::Value;
use steg_sdk::{ConnectError, Description, MAX_PAYLOAD, Response};

use super::connect::{block_until_reply, connect_and_handshake, report_api_error};
use super::console::{note, print};
use super::exit::{connect_error_status, malformed_api_call_input_status};
use super::tree::{autostart_flag, verbose_flag};

/// How much of [`MAX_PAYLOAD`] standard input may use, leaving the rest as
/// margin for the frame's own wrapper around it (the `Control::Request`
/// envelope: `id`, the method name, the JSON structure itself, none of
/// which this crate names a second time; a few hundred bytes at most, so
/// 4 KiB is a generous, simple bound rather than a measured exact one).
///
/// A review finding on this task: oversized stdin used to reach
/// `Connection::call_unvalidated`'s own `encode_frame(...).expect(...)`
/// and panic (exit 101) instead of this command's own documented bad
/// usage status, 2. Checked before anything is parsed, so a pathological
/// input costs nothing beyond reading it.
const STDIN_MARGIN: usize = 4096;

/// `api` is the compiled-in [`Description`], used only for its `errors`
/// table (`api_error_status`) - `api.call`'s own request is never
/// validated against it client-side (that is the whole point of
/// `Connection::call_unvalidated`, which this calls). `matches` is `api
/// call`'s own leaf `ArgMatches`: its one positional, `method` (the
/// method to call, by its dotted name), and the global
/// `--autostart`/`--no-autostart` flags this command still honours like
/// every other.
///
/// # Panics
/// Never in practice: `method` is `api.call`'s own required positional
/// (`tree.rs`'s own `Role::Target` mapping, `required(param.required)`
/// with `required: true` for `api.call`'s one param), so clap itself
/// refuses to reach this function at all without it.
#[must_use]
pub fn run(api: &Description, matches: &ArgMatches) -> i32 {
    let method_name = matches
        .get_one::<String>("method")
        .expect("api.call's own target is required")
        .clone();

    // steg never reads from a terminal (doc-2 section 5's `--no-input`).
    if std::io::stdin().is_terminal() {
        eprintln!("steg: put the method's parameters on standard input, as one JSON object");
        return malformed_api_call_input_status();
    }
    let mut input = String::new();
    if let Err(err) = std::io::stdin().read_to_string(&mut input) {
        eprintln!("steg: reading standard input: {err}");
        return malformed_api_call_input_status();
    }
    if input.len() > MAX_PAYLOAD.saturating_sub(STDIN_MARGIN) {
        eprintln!(
            "steg: standard input is too large ({} bytes, over the frame's own cap)",
            input.len()
        );
        return malformed_api_call_input_status();
    }
    let parsed: Value = match serde_json::from_str(&input) {
        Ok(value) => value,
        Err(err) => {
            eprintln!("steg: standard input is not valid JSON: {err}");
            return malformed_api_call_input_status();
        }
    };
    let Value::Object(mut params) = parsed else {
        eprintln!("steg: standard input must be a JSON object");
        return malformed_api_call_input_status();
    };
    let calling = format!("calling {method_name}");
    params.insert("method".to_owned(), Value::String(method_name));

    let autostart = autostart_flag(matches);
    let verbose = verbose_flag(matches);
    let (mut stream, mut connection) = match connect_and_handshake(autostart, verbose) {
        Ok(pair) => pair,
        Err(status) => return status,
    };
    note(verbose, &calling);

    let (id, bytes) = connection.call_unvalidated("api.call", params);
    if let Err(err) = stream.write_all(&bytes) {
        eprintln!("steg: writing to the server: {err}");
        return connect_error_status(&ConnectError::Io(err));
    }

    match block_until_reply(&mut stream, &mut connection, id) {
        // `api call`'s own output is always JSON (doc-2 section 3), never
        // gated on `--json` - the stated exception to the generic path.
        Ok(Response::Ok(value)) => print(format!("{value}\n").as_bytes()).status(),
        Ok(Response::Error(err)) => report_api_error(api, &err),
        Err(err) => {
            eprintln!("steg: {err}");
            connect_error_status(&err)
        }
    }
}
