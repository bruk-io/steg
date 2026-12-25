//! `steg pane send` with neither `--text` nor `--key`: standard input, read
//! to its end, is the text (doc-2 section 6).

use std::io::{IsTerminal, Read};

use serde_json::{Map, Value};
use steg_sdk::MAX_PAYLOAD;

/// What one request keeps for everything but its parameters: its id, the
/// method's name and the JSON around them, rounded well up.
const REQUEST_MARGIN: usize = 4096;

/// Puts standard input into `params` as `text`, unless `text` or `key` was
/// given; then it is not read at all, since a script may hold it open.
///
/// # Errors
/// The message for a bad usage: `input` is a terminal, which steg never
/// reads (doc-2 section 5's `--no-input`), or holds something one request
/// cannot carry.
pub(super) fn fill_text(
    params: &mut Map<String, Value>,
    input: &mut (impl Read + IsTerminal),
) -> Result<(), String> {
    if params.contains_key("text") || params.contains_key("key") {
        return Ok(());
    }
    if input.is_terminal() {
        return Err(
            "nothing to send: give --text or --key, or put the text on standard input".into(),
        );
    }
    let mut bytes = Vec::new();
    // One byte past the limit is enough to know it is over, so input that
    // never ends is still refused.
    input
        .take(MAX_PAYLOAD as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|err| format!("reading standard input: {err}"))?;
    let too_large = || "standard input is too large to send at once".to_owned();
    if bytes.len() > MAX_PAYLOAD {
        return Err(too_large());
    }
    let text =
        String::from_utf8(bytes).map_err(|_| "standard input is not UTF-8 text".to_owned())?;
    params.insert("text".into(), Value::String(text));
    // Measured as JSON, where one control character takes six bytes.
    let encoded = serde_json::to_vec(params)
        .map_err(|err| format!("standard input cannot be sent: {err}"))?
        .len();
    if encoded > MAX_PAYLOAD.saturating_sub(REQUEST_MARGIN) {
        return Err(too_large());
    }
    Ok(())
}
