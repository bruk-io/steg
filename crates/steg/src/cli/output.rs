//! The plain-text / `--json` / `-q` renderer (TASK-1.120): one pure
//! function from a method's declared [`Returns`] (steg-sdk's own
//! description) plus the raw reply [`Value`] to the bytes doc-2 section 6
//! wants - no server, no clap, no sdk connection types in [`render`]'s own
//! signature, so every case is a unit test with no process involved.
//! [`crate::cli::connect::run`] is the one caller; it writes [`render`]'s
//! bytes to stdout (or none, for an empty `Vec`) and keeps its own
//! `eprintln!`/exit-status job for the `Err` case.
//!
//! Matched exhaustively on `Returns`'s six variants - the workspace's own
//! `clippy::wildcard_enum_match_arm` lint (`#![deny(warnings)]` via
//! `just lint`) already refuses a catch-all arm here, so a seventh
//! `Returns` variant fails the build with no extra guard needed in this
//! module to make that true (R32's own "no catch-all" criterion).

use serde_json::{Map, Value};
use steg_sdk::{Field, Returns, ValueKind};

/// The server's reply did not have the shape its own method declared -
/// never a panic (see the module doc). Should never happen in practice
/// (one [`steg_sdk::Description`] compiled into both the server and this
/// binary); proved defensively in this module's own tests with a
/// hand-built mismatched [`Value`], never reachable through a real
/// server. One variant per shape a caller could tell apart (`.claude/
/// rules/rust.md`: "one variant per thing a caller can tell apart"),
/// each carrying the value that actually arrived as data, not folded
/// into a pre-built `String` - what actually declared each shape is
/// named by which [`render`] call site constructs the variant (the
/// doc comment on each), not repeated as a field here.
#[derive(Debug, PartialEq, Eq)]
pub enum RenderError {
    /// `Returns::Identifier`'s own reply did not carry a string field
    /// named `field` (always `"id"`, today).
    MissingStringField { field: &'static str, value: Value },
    /// `Returns::Record`'s own reply, or one element of
    /// `Returns::Records`'s own reply, was not a JSON object.
    NotAnObject { value: Value },
    /// `Returns::Records`'s own reply was not a JSON array.
    NotAnArray { value: Value },
    /// `Returns::Text`'s own reply was not a JSON string.
    NotAString { value: Value },
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (expected, value) = match self {
            Self::MissingStringField { field, value } => {
                (format!("a string field {field:?}"), value)
            }
            Self::NotAnObject { value } => ("a JSON object".to_owned(), value),
            Self::NotAnArray { value } => ("a JSON array".to_owned(), value),
            Self::NotAString { value } => ("a JSON string".to_owned(), value),
        };
        write!(
            f,
            "the server's reply did not match its own declared shape: expected {expected}, got \
             {value}"
        )
    }
}

impl std::error::Error for RenderError {}

/// Renders one method's reply to the bytes its three output forms
/// produce (doc-2 section 6): `json` is `--json`, `quiet` is `-q`/
/// `--quiet`. Matched exhaustively on `returns` - see the module doc.
pub fn render(
    returns: &Returns,
    value: &Value,
    json: bool,
    quiet: bool,
) -> Result<Vec<u8>, RenderError> {
    match returns {
        Returns::Nothing => render_nothing(),
        Returns::Identifier { .. } => render_identifier(value, json),
        Returns::Record { fields } => render_record(fields, value, json, quiet),
        Returns::Records { fields } => render_records(fields, value, json, quiet),
        Returns::Text => render_text(value, json, quiet),
        Returns::Nested { .. } => render_nested(value),
    }
}

/// `Returns::Nothing`: silent in every combination of `--json`/`-q`
/// (decision 3: "an action's reply prints nothing with `--json` too", not
/// today's pre-this-task raw passthrough, which no test ever locked in).
fn render_nothing() -> Result<Vec<u8>, RenderError> {
    Ok(Vec::new())
}

/// `Returns::Identifier`: the reply is `{"id": "..."}` (confirmed against
/// `cli_exit_statuses.rs`'s own existing JSON-round-trip test). `--json`
/// prints that object unchanged; otherwise (`-q` or not - doc-2 section 5:
/// "where it prints one new identifier, that is unchanged") the bare id
/// alone on a line.
fn render_identifier(value: &Value, json: bool) -> Result<Vec<u8>, RenderError> {
    if json {
        return Ok(json_line(value));
    }
    let id = string_field(value, "id")?;
    Ok(line(&id))
}

/// `Returns::Record`: one object. `--json` prints it unchanged; plain
/// text is one tab-separated line, `fields`-order columns (decision 6:
/// control characters replaced with a single space); `-q` reduces to
/// `fields[0]`'s own value alone (decision 4) - checked directly: `"id"`
/// is already `fields[0]` everywhere a record has one (`session`/`tab`/
/// `pane`/`client`'s own `_fields()` functions), so this is a
/// generalisation of "the full identifier," not a second rule. A record
/// with no declared fields at all prints nothing, in every form - not
/// reachable through any method described today, proved only by this
/// module's own unit tests with a hand-built empty `fields` list.
fn render_record(
    fields: &[Field],
    value: &Value,
    json: bool,
    quiet: bool,
) -> Result<Vec<u8>, RenderError> {
    if fields.is_empty() {
        return Ok(Vec::new());
    }
    let object = expect_object(value)?;
    if quiet {
        let first = field_value(object, &fields[0].name);
        return Ok(if json {
            json_line(&first)
        } else {
            line(&scalar_text(&first))
        });
    }
    if json {
        return Ok(json_line(value));
    }
    Ok(line(&record_row(fields, object)))
}

/// `Returns::Records`: one array of objects. `--json` prints it
/// unchanged; plain text is one tab-separated line per element, nothing
/// for zero elements; `-q` prints `fields[0]`'s value per line (one JSON
/// array of them together with `--json`, doc-2 section 5's own
/// orchestrator-filled note, generalised the same way `render_record`'s
/// own doc explains). Zero declared fields: nothing, for the same reason
/// and with the same caveat as `render_record`.
fn render_records(
    fields: &[Field],
    value: &Value,
    json: bool,
    quiet: bool,
) -> Result<Vec<u8>, RenderError> {
    if fields.is_empty() {
        return Ok(Vec::new());
    }
    let elements = expect_array(value)?;
    let objects: Vec<&Map<String, Value>> = elements
        .iter()
        .map(expect_object)
        .collect::<Result<_, _>>()?;

    if quiet {
        let firsts: Vec<Value> = objects
            .iter()
            .map(|object| field_value(object, &fields[0].name))
            .collect();
        return Ok(if json {
            json_line(&Value::Array(firsts))
        } else {
            lines(firsts.iter().map(scalar_text))
        });
    }
    if json {
        return Ok(json_line(value));
    }
    Ok(render_table(fields, &objects))
}

/// `Returns::Text`: free text (`pane capture`'s own screen text is the
/// one method reaching this through the real tree - `api.call`'s own
/// `Returns::Text` never passes through this renderer at all, since
/// `main.rs` special-cases it to `api_call.rs::run` directly). Plain text
/// is the string's own bytes, unaltered - no control-character
/// replacement (decision 6 is about *fields in a tab-separated row*;
/// nothing here is a column to keep tab-separated) and no newline added
/// or removed, so a captured screen's own exact text survives. `--json`
/// prints the value (a JSON string) unchanged. `-q` has no reduction
/// (decision 5) - ignored, either way.
fn render_text(value: &Value, json: bool, _quiet: bool) -> Result<Vec<u8>, RenderError> {
    if json {
        return Ok(json_line(value));
    }
    let Value::String(text) = value else {
        return Err(RenderError::NotAString {
            value: value.clone(),
        });
    };
    Ok(text.clone().into_bytes())
}

/// `Returns::Nested`: prints as JSON unconditionally (decision 1) - the
/// reply has no `fields` to flatten into a tab-separated row at all
/// (`shapes.rs`'s own `Nested { of, summary }` carries none), so plain
/// text and `--json` are the same bytes for every `Nested` method
/// (`pane.attach`, `event.watch`'s own one-shot reply) - doc-2 section 3's
/// `pane attach` row already said this for one of them explicitly
/// ("as JSON", not gated on `--json`); decision 1 generalises it. `-q` has
/// nothing left to reduce once plain text already *is* the whole reply -
/// ignored, the same reasoning `render_text` already has for `Text`.
fn render_nested(value: &Value) -> Result<Vec<u8>, RenderError> {
    Ok(json_line(value))
}

/// `value` serialised compactly, with the one trailing newline every
/// `--json`/`Nested` output already carried before this task (the
/// pre-existing `println!("{value}")` this module replaces).
///
/// # Panics
/// Never in practice: serialising a [`Value`] that was itself built by
/// parsing valid JSON cannot fail - there is no custom `Serialize` impl
/// here that could return an error.
fn json_line(value: &Value) -> Vec<u8> {
    let mut bytes = serde_json::to_string(value)
        .unwrap_or_else(|err| panic!("serialising a serde_json::Value cannot fail: {err}"))
        .into_bytes();
    bytes.push(b'\n');
    bytes
}

/// One plain-text line, `text` followed by a single newline.
fn line(text: &str) -> Vec<u8> {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(b'\n');
    bytes
}

/// Zero or more plain-text lines, each followed by a newline - the whole
/// `Vec` is empty for an empty iterator, never a single blank line
/// (`Returns::Records` with zero elements prints nothing, doc-2 section
/// 6's own "nothing printed for zero elements").
fn lines(texts: impl Iterator<Item = String>) -> Vec<u8> {
    let mut bytes = Vec::new();
    for text in texts {
        bytes.extend_from_slice(text.as_bytes());
        bytes.push(b'\n');
    }
    bytes
}

/// One record's own tab-separated row, `fields`-order columns.
fn record_row(fields: &[Field], object: &Map<String, Value>) -> String {
    fields
        .iter()
        .map(|field| scalar_text(&field_value(object, &field.name)))
        .collect::<Vec<_>>()
        .join("\t")
}

/// `fields`, reordered for display (R5) - a pure, presentation-only
/// function over a method's own declared fields, never a change to them:
/// what the sdk declares (`pane_fields`, `session_fields`, and so on)
/// stays exactly as it is, append-only, since `api show`'s own `--json`
/// reply, `-q`'s `fields[0]` and every other reader of the description
/// depend on that order unchanged. `fields[0]` (always the record's own
/// identifying column, decision 4's own reasoning) stays first, always.
/// Of the rest: a field named `name` moves to second if the method
/// declares one; else a field named `label` moves to second if it
/// declares one; else nothing moves for this step. Every other field
/// keeps its declared relative order, except a field whose declared
/// [`ValueKind`] is [`ValueKind::Path`] (today, only `pane_fields.cwd`),
/// which moves to the very end, after everything else. Called once by
/// both `render_table` (R1) and, from task `04-show-as-labelled-lines`,
/// `show`'s own renderer, so the two never drift from each other.
fn display_order(fields: &[Field]) -> Vec<&Field> {
    let Some((first, rest)) = fields.split_first() else {
        return Vec::new();
    };

    let promoted_name = rest
        .iter()
        .find(|field| field.name == "name")
        .or_else(|| rest.iter().find(|field| field.name == "label"))
        .map(|field| field.name.as_str());

    let mut ordered: Vec<&Field> = vec![first];
    if let Some(name) = promoted_name {
        let promoted = rest
            .iter()
            .find(|field| field.name == name)
            .expect("promoted_name was just found by the same search, above");
        ordered.push(promoted);
    }

    let mut trailing: Vec<&Field> = Vec::new();
    for field in rest {
        if Some(field.name.as_str()) == promoted_name {
            continue;
        }
        if field.value == ValueKind::Path {
            trailing.push(field);
        } else {
            ordered.push(field);
        }
    }
    ordered.extend(trailing);
    ordered
}

/// One cell of `render_table` (R1) or `show`'s own field-line form (R4,
/// task `04-show-as-labelled-lines`) - matches the real [`Value`]
/// directly, the same way `scalar_text` already does, never the field's
/// own declared `ValueKind`. `Value::Null`, or an absent field
/// (`field_value`, below, already substitutes `Value::Null` for one) -
/// `"-"`, not an empty run of spaces, which is harder to read at a
/// glance (Bruk's own pasted output). `Value::Bool` - `"yes"`/`"no"`, not
/// `"true"`/`"false"` - a new, table-only rendering rule; `scalar_text`
/// itself, `-q`'s own call site (R6), is untouched. A JSON object with
/// exactly the two integer keys `columns` and `rows` - the shape
/// `pane_fields.size` actually carries - `"{columns}x{rows}"`, matching
/// the shape, not the field's name, so the same rule reaches any future
/// field of the same shape with no second case to add. Everything else
/// falls back to `scalar_text`'s own existing sanitisation for a literal
/// tab/newline/carriage-return, kept as a separate function from
/// `scalar_text` itself for the same reason: `-q`'s own call site must
/// never call this.
fn table_cell_text(value: &Value) -> String {
    match value {
        Value::Null => "-".to_owned(),
        Value::Bool(flag) => (if *flag { "yes" } else { "no" }).to_owned(),
        Value::Object(map) if is_size_shape(map) => {
            format!("{}x{}", map["columns"], map["rows"])
        }
        Value::Number(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => {
            scalar_text(value)
        }
    }
}

/// `map` carries exactly the two integer keys `columns` and `rows` -
/// `pane_fields.size`'s own real shape - and nothing else.
fn is_size_shape(map: &Map<String, Value>) -> bool {
    map.len() == 2 && is_integer(map.get("columns")) && is_integer(map.get("rows"))
}

fn is_integer(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Number(number)) if number.is_i64() || number.is_u64())
}

/// One upper-case header line (`display_order`'s own field names), then
/// one row per object, each cell `table_cell_text`'s own text (R1): every
/// column but the last two-space-padded to its own widest value, header
/// included, counted in `char`s, not display cells (R3's own named
/// limit) - the last column carries no trailing padding, since nothing
/// follows it on the line. A zero-record list prints nothing at all, not
/// even the header, exactly as before this task's own `render_records`
/// with no elements already printed nothing; likewise for zero declared
/// fields (not reachable through any method described today, the same
/// caveat `render_record`/`render_records` already carry).
fn render_table(fields: &[Field], objects: &[&Map<String, Value>]) -> Vec<u8> {
    if fields.is_empty() || objects.is_empty() {
        return Vec::new();
    }

    let ordered = display_order(fields);
    let header: Vec<String> = ordered
        .iter()
        .map(|field| field.name.to_uppercase())
        .collect();
    let rows: Vec<Vec<String>> = objects
        .iter()
        .map(|object| {
            ordered
                .iter()
                .map(|field| table_cell_text(&field_value(object, &field.name)))
                .collect()
        })
        .collect();

    let widths: Vec<usize> = header
        .iter()
        .enumerate()
        .map(|(index, name)| {
            rows.iter()
                .map(|row| row[index].chars().count())
                .chain(std::iter::once(name.chars().count()))
                .max()
                .unwrap_or(0)
        })
        .collect();

    let mut bytes = table_row(&header, &widths);
    for row in &rows {
        bytes.extend(table_row(row, &widths));
    }
    bytes
}

/// One table row: every cell but the last padded with spaces to its own
/// column's width, two literal spaces between columns, then a newline.
fn table_row(cells: &[String], widths: &[usize]) -> Vec<u8> {
    let mut text = String::new();
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            text.push_str("  ");
        }
        text.push_str(cell);
        if index + 1 < cells.len() {
            let pad = widths[index].saturating_sub(cell.chars().count());
            text.push_str(&" ".repeat(pad));
        }
    }
    text.push('\n');
    text.into_bytes()
}

/// `object`'s own value at `name`, or `Value::Null` when the key is
/// absent (`pane_fields.exit_code` before a program has ended, for
/// instance) - a missing field is an empty column, never a dropped one
/// (doc-2 section 6's fixed column count).
fn field_value(object: &Map<String, Value>, name: &str) -> Value {
    object.get(name).cloned().unwrap_or(Value::Null)
}

/// One field's own plain-text column - matches the real [`Value`]
/// variant directly, never the field's own declared `ValueKind`. This is
/// what renders `tab_fields`'s `layout`/`shown_status` and `pane_fields`'s
/// `status`/`size` correctly with no per-field-name special case: each is
/// declared `ValueKind::Text` but its real reply value is an object, an
/// array, or null (their own doc comments in `methods/tab.rs`/`pane.rs`
/// say so) - matching the real `Value` handles every one of those for
/// free. Decision 6: any `\t`/`\n`/`\r` inside the result becomes a
/// single space, so "tab-separated" and "one record per line" hold
/// unconditionally, not merely in the common case.
fn scalar_text(value: &Value) -> String {
    let raw = match value {
        Value::Null => String::new(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.clone(),
        Value::Array(_) | Value::Object(_) => serde_json::to_string(value)
            .unwrap_or_else(|err| panic!("serialising a serde_json::Value cannot fail: {err}")),
    };
    sanitize_for_plain_text(&raw)
}

fn sanitize_for_plain_text(raw: &str) -> String {
    raw.chars()
        .map(|character| match character {
            '\t' | '\n' | '\r' => ' ',
            other => other,
        })
        .collect()
}

/// `value.get(name)`'s own string, or a shape error naming both why
/// (`Returns::Identifier`'s own reply is declared as `{"id": "..."}"`,
/// checked here rather than assumed).
fn string_field(value: &Value, name: &'static str) -> Result<String, RenderError> {
    value
        .get(name)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| RenderError::MissingStringField {
            field: name,
            value: value.clone(),
        })
}

fn expect_object(value: &Value) -> Result<&Map<String, Value>, RenderError> {
    value.as_object().ok_or_else(|| RenderError::NotAnObject {
        value: value.clone(),
    })
}

fn expect_array(value: &Value) -> Result<&Vec<Value>, RenderError> {
    value.as_array().ok_or_else(|| RenderError::NotAnArray {
        value: value.clone(),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};
    use steg_sdk::{Field, Returns, ValueKind};

    use super::{display_order, render, render_table, table_cell_text};

    fn field(name: &str, kind: ValueKind) -> Field {
        Field {
            name: name.to_owned(),
            value: kind,
            summary: String::new(),
        }
    }

    fn id_label_fields() -> Vec<Field> {
        vec![
            field("id", ValueKind::Text),
            field("label", ValueKind::Text),
        ]
    }

    fn as_text(bytes: Vec<u8>) -> String {
        String::from_utf8(bytes).expect("render() only ever produces UTF-8 text")
    }

    // --- Nothing -----------------------------------------------------------

    #[test]
    fn nothing_prints_nothing_in_every_combination() {
        let value = Value::Null;
        for json in [false, true] {
            for quiet in [false, true] {
                let bytes = render(&Returns::Nothing, &value, json, quiet).unwrap();
                assert!(bytes.is_empty(), "json={json} quiet={quiet}: {bytes:?}");
            }
        }
    }

    // --- Identifier ----------------------------------------------------------

    #[test]
    fn identifier_plain_prints_the_bare_id_alone() {
        let returns = Returns::Identifier { of: "pane".into() };
        let value = json!({"id": "abc123"});
        let bytes = render(&returns, &value, false, false).unwrap();
        assert_eq!(as_text(bytes), "abc123\n");
    }

    #[test]
    fn identifier_json_prints_the_object_unchanged() {
        let returns = Returns::Identifier { of: "pane".into() };
        let value = json!({"id": "abc123"});
        let bytes = render(&returns, &value, true, false).unwrap();
        assert_eq!(as_text(bytes), "{\"id\":\"abc123\"}\n");
    }

    /// Decision 5's own wording ("that is unchanged"): `-q` makes no
    /// difference to `Identifier`, plain or `--json`.
    #[test]
    fn identifier_quiet_is_the_same_as_without_quiet_either_way() {
        let returns = Returns::Identifier { of: "pane".into() };
        let value = json!({"id": "abc123"});
        for json_flag in [false, true] {
            let with_quiet = render(&returns, &value, json_flag, true).unwrap();
            let without_quiet = render(&returns, &value, json_flag, false).unwrap();
            assert_eq!(with_quiet, without_quiet, "json={json_flag}");
        }
    }

    #[test]
    fn identifier_with_no_id_field_is_a_shape_error_not_a_panic() {
        let returns = Returns::Identifier { of: "pane".into() };
        let value = json!({"not_id": "abc123"});
        assert!(render(&returns, &value, false, false).is_err());
    }

    // --- Record --------------------------------------------------------------

    #[test]
    fn record_plain_is_one_tab_separated_line_in_fields_order() {
        let returns = Returns::Record {
            fields: id_label_fields(),
        };
        let value = json!({"id": "s1", "label": "work"});
        let bytes = render(&returns, &value, false, false).unwrap();
        assert_eq!(as_text(bytes), "s1\twork\n");
    }

    #[test]
    fn record_json_prints_the_object_unchanged() {
        let returns = Returns::Record {
            fields: id_label_fields(),
        };
        let value = json!({"id": "s1", "label": "work"});
        let bytes = render(&returns, &value, true, false).unwrap();
        assert_eq!(as_text(bytes), "{\"id\":\"s1\",\"label\":\"work\"}\n");
    }

    /// Decision 4: `-q` on a record reduces to `fields[0]`'s own value -
    /// here `"id"`, since it is declared first.
    #[test]
    fn record_quiet_prints_fields_zero_alone() {
        let returns = Returns::Record {
            fields: id_label_fields(),
        };
        let value = json!({"id": "s1", "label": "work"});
        let bytes = render(&returns, &value, false, true).unwrap();
        assert_eq!(as_text(bytes), "s1\n");
    }

    /// Decision 4 applied to a record whose first field is not literally
    /// named `"id"` (`setting_fields`'s own `"name"`, `pane.wait`'s own
    /// `"exit_code"`) - `-q` still reduces to `fields[0]`, no lookup for
    /// a field named `"id"` anywhere in this module.
    #[test]
    fn record_quiet_with_no_id_field_prints_the_first_declared_field() {
        let returns = Returns::Record {
            fields: vec![
                field("exit_code", ValueKind::Integer),
                field("program", ValueKind::Text),
            ],
        };
        let value = json!({"exit_code": 0, "program": "/bin/cat"});
        let bytes = render(&returns, &value, false, true).unwrap();
        assert_eq!(as_text(bytes), "0\n");
    }

    #[test]
    fn record_quiet_with_json_prints_fields_zero_as_json() {
        let returns = Returns::Record {
            fields: id_label_fields(),
        };
        let value = json!({"id": "s1", "label": "work"});
        let bytes = render(&returns, &value, true, true).unwrap();
        assert_eq!(as_text(bytes), "\"s1\"\n");
    }

    /// Decision 4's second clause, proved only here - no described method
    /// has zero fields today, so the real binary can never reach this.
    #[test]
    fn record_with_no_declared_fields_prints_nothing_in_every_combination() {
        let returns = Returns::Record { fields: Vec::new() };
        let value = json!({"anything": "at all"});
        for json_flag in [false, true] {
            for quiet in [false, true] {
                let bytes = render(&returns, &value, json_flag, quiet).unwrap();
                assert!(
                    bytes.is_empty(),
                    "json={json_flag} quiet={quiet}: {bytes:?}"
                );
            }
        }
    }

    #[test]
    fn record_with_a_non_object_reply_is_a_shape_error_not_a_panic() {
        let returns = Returns::Record {
            fields: id_label_fields(),
        };
        let value = json!(["not", "an", "object"]);
        assert!(render(&returns, &value, false, false).is_err());
    }

    // --- Records ---------------------------------------------------------------

    /// `render()`'s own `Records` plain-text branch is wired to
    /// `render_table` (R1), proved here at `render()`'s own level, not
    /// only by `render_table`'s own unit tests below: a bare header plus
    /// two rows, each column two-space-padded to its own widest value
    /// (header included), the last column carrying no trailing padding.
    #[test]
    fn records_plain_is_a_table_nothing_for_zero() {
        let returns = Returns::Records {
            fields: id_label_fields(),
        };
        let empty = json!([]);
        assert!(render(&returns, &empty, false, false).unwrap().is_empty());

        let two = json!([
            {"id": "s1", "label": "work"},
            {"id": "s2", "label": "play"},
        ]);
        let bytes = render(&returns, &two, false, false).unwrap();
        assert_eq!(as_text(bytes), "ID  LABEL\ns1  work\ns2  play\n");
    }

    #[test]
    fn records_json_prints_the_array_unchanged() {
        let returns = Returns::Records {
            fields: id_label_fields(),
        };
        let value = json!([{"id": "s1", "label": "work"}]);
        let bytes = render(&returns, &value, true, false).unwrap();
        assert_eq!(as_text(bytes), "[{\"id\":\"s1\",\"label\":\"work\"}]\n");
    }

    #[test]
    fn records_quiet_prints_fields_zero_per_line() {
        let returns = Returns::Records {
            fields: id_label_fields(),
        };
        let value = json!([
            {"id": "s1", "label": "work"},
            {"id": "s2", "label": "play"},
        ]);
        let bytes = render(&returns, &value, false, true).unwrap();
        assert_eq!(as_text(bytes), "s1\ns2\n");
    }

    /// Decision 4 + doc-2 section 5's own orchestrator-filled note,
    /// combined: `-q` together with `--json` on a list is one JSON array
    /// of the reduced values.
    #[test]
    fn records_quiet_with_json_is_one_json_array_of_fields_zero() {
        let returns = Returns::Records {
            fields: id_label_fields(),
        };
        let value = json!([
            {"id": "s1", "label": "work"},
            {"id": "s2", "label": "play"},
        ]);
        let bytes = render(&returns, &value, true, true).unwrap();
        assert_eq!(as_text(bytes), "[\"s1\",\"s2\"]\n");
    }

    #[test]
    fn records_with_no_declared_fields_prints_nothing_in_every_combination() {
        let returns = Returns::Records { fields: Vec::new() };
        let value = json!([{"anything": "at all"}, {"more": "still nothing"}]);
        for json_flag in [false, true] {
            for quiet in [false, true] {
                let bytes = render(&returns, &value, json_flag, quiet).unwrap();
                assert!(
                    bytes.is_empty(),
                    "json={json_flag} quiet={quiet}: {bytes:?}"
                );
            }
        }
    }

    #[test]
    fn records_with_a_non_array_reply_is_a_shape_error_not_a_panic() {
        let returns = Returns::Records {
            fields: id_label_fields(),
        };
        let value = json!({"not": "an array"});
        assert!(render(&returns, &value, false, false).is_err());
    }

    #[test]
    fn records_with_a_non_object_element_is_a_shape_error_not_a_panic() {
        let returns = Returns::Records {
            fields: id_label_fields(),
        };
        let value = json!(["not an object"]);
        assert!(render(&returns, &value, false, false).is_err());
    }

    // --- The one field-value design that removes a whole class of special-casing ---

    /// `tab_fields`'s `layout`/`shown_status`, `pane_fields`'s `status`/
    /// `size`: declared `ValueKind::Text` but really structured JSON -
    /// rendered correctly with no per-field-name code, because this
    /// module matches the real `Value`, never the declared `ValueKind`.
    #[test]
    fn a_field_declared_text_but_really_structured_renders_its_own_compact_json() {
        let returns = Returns::Record {
            fields: vec![
                field("id", ValueKind::Text),
                field("layout", ValueKind::Text),
            ],
        };
        let value = json!({"id": "t1", "layout": {"split": "horizontal", "panes": ["p1", "p2"]}});
        let bytes = render(&returns, &value, false, false).unwrap();
        assert_eq!(
            as_text(bytes),
            "t1\t{\"split\":\"horizontal\",\"panes\":[\"p1\",\"p2\"]}\n"
        );
    }

    #[test]
    fn a_null_field_renders_as_an_empty_column_never_a_dropped_one() {
        let returns = Returns::Record {
            fields: vec![
                field("id", ValueKind::Text),
                field("exit_code", ValueKind::Integer),
            ],
        };
        // The key is absent entirely, not merely null - `pane.exit_code`
        // before the program has ended (doc-2 section 6's fixed column
        // count: a missing field is an empty column, never one fewer tab).
        let value = json!({"id": "p1"});
        let bytes = render(&returns, &value, false, false).unwrap();
        assert_eq!(as_text(bytes), "p1\t\n");
    }

    /// Decision 6: a literal tab, newline and carriage return inside a
    /// field's own value each become a single space in plain text, so
    /// "tab-separated" and "one record per line" hold unconditionally -
    /// `pane_fields.title`, for instance, comes from the program and is
    /// not otherwise bounded. A record (not `Records`) is enough to
    /// prove the substitution itself; `scalar_text` is shared by both.
    ///
    /// Negative control, performed by hand and reverted before
    /// committing (not left as a second `#[test]`): with
    /// `sanitize_for_plain_text` changed to return `raw.to_owned()`
    /// unconditionally (a no-op), this test fails - `label`'s own
    /// column keeps its literal `\t`/`\n`/`\r` instead of spaces, so the
    /// row has more than four tab-separated fields and the assertion
    /// below does not match.
    #[test]
    fn a_tab_newline_and_carriage_return_inside_a_field_become_single_spaces_in_plain_text() {
        let returns = Returns::Record {
            fields: vec![
                field("id", ValueKind::Text),
                field("label", ValueKind::Text),
            ],
        };
        let value = json!({"id": "p1", "label": "a\tb\nc\rd"});
        let bytes = render(&returns, &value, false, false).unwrap();
        assert_eq!(as_text(bytes), "p1\ta b c d\n");
    }

    /// Decision 6's other half: `--json` keeps the exact value, every
    /// control character included - `serde_json`'s own escaping is that
    /// format's business, not this module's to touch.
    #[test]
    fn a_tab_newline_and_carriage_return_inside_a_field_are_exact_under_json() {
        let returns = Returns::Record {
            fields: vec![
                field("id", ValueKind::Text),
                field("label", ValueKind::Text),
            ],
        };
        let value = json!({"id": "p1", "label": "a\tb\nc\rd"});
        let bytes = render(&returns, &value, true, false).unwrap();
        assert_eq!(
            as_text(bytes),
            "{\"id\":\"p1\",\"label\":\"a\\tb\\nc\\rd\"}\n"
        );
    }

    // --- Text ------------------------------------------------------------------

    #[test]
    fn text_plain_is_the_string_unaltered() {
        let value = json!("line one\nline two\n");
        let bytes = render(&Returns::Text, &value, false, false).unwrap();
        assert_eq!(as_text(bytes), "line one\nline two\n");
    }

    #[test]
    fn text_json_prints_the_string_value_unchanged() {
        let value = json!("line one\nline two\n");
        let bytes = render(&Returns::Text, &value, true, false).unwrap();
        assert_eq!(as_text(bytes), "\"line one\\nline two\\n\"\n");
    }

    /// Decision 5: `-q` leaves `Text` unchanged.
    #[test]
    fn text_quiet_is_the_same_as_without_quiet_either_way() {
        let value = json!("some text");
        for json_flag in [false, true] {
            let with_quiet = render(&Returns::Text, &value, json_flag, true).unwrap();
            let without_quiet = render(&Returns::Text, &value, json_flag, false).unwrap();
            assert_eq!(with_quiet, without_quiet, "json={json_flag}");
        }
    }

    #[test]
    fn text_with_a_non_string_reply_is_a_shape_error_not_a_panic() {
        let value = json!(42);
        assert!(render(&Returns::Text, &value, false, false).is_err());
    }

    // --- Nested ------------------------------------------------------------------

    /// Decision 1: plain text and `--json` are the same bytes for a
    /// `Nested` reply.
    #[test]
    fn nested_plain_and_json_are_identical_bytes() {
        let returns = Returns::Nested {
            of: "PaneAttached".into(),
            summary: String::new(),
        };
        let value = json!({"stream": "st1", "snapshot": {"rows": []}});
        let plain = render(&returns, &value, false, false).unwrap();
        let with_json = render(&returns, &value, true, false).unwrap();
        assert_eq!(plain, with_json);
        assert_eq!(
            as_text(plain),
            "{\"stream\":\"st1\",\"snapshot\":{\"rows\":[]}}\n"
        );
    }

    /// Decision 1 again: `-q` makes no difference either, for the same
    /// reason `Text` is unaffected by it.
    #[test]
    fn nested_quiet_makes_no_difference() {
        let returns = Returns::Nested {
            of: "TreeSnapshot".into(),
            summary: String::new(),
        };
        let value = json!({"sessions": []});
        for json_flag in [false, true] {
            let with_quiet = render(&returns, &value, json_flag, true).unwrap();
            let without_quiet = render(&returns, &value, json_flag, false).unwrap();
            assert_eq!(with_quiet, without_quiet, "json={json_flag}");
        }
    }

    // --- The negative control the plan names: a seventh `Returns` variant ---
    //
    // Not a test that can be written here - adding a variant to
    // `steg_sdk::description::shapes::Returns` and observing that
    // `render`'s own exhaustive match fails to build is the control the
    // plan names, performed by hand against a scratch edit of
    // `crates/sdk/src/description/shapes.rs`, confirmed, then reverted -
    // recorded on the task, not expressible as a `#[test]` in this crate.

    // --- display_order (R5) --------------------------------------------------

    fn names<'a>(fields: &[&'a Field]) -> Vec<&'a str> {
        fields.iter().map(|field| field.name.as_str()).collect()
    }

    /// `fields[0]` always stays first, and with neither a `name` nor a
    /// `label` field among the rest, nothing else moves.
    #[test]
    fn display_order_keeps_fields_zero_first_and_moves_nothing_with_no_name_or_label() {
        let fields = vec![
            field("version", ValueKind::Text),
            field("uptime", ValueKind::Text),
            field("sessions", ValueKind::Integer),
            field("clients", ValueKind::Integer),
        ];
        assert_eq!(
            names(&display_order(&fields)),
            vec!["version", "uptime", "sessions", "clients"]
        );
    }

    /// A field named `name` is promoted to second, ahead of a `label`
    /// field that would otherwise have been promoted instead - `name`
    /// wins when both are declared.
    #[test]
    fn display_order_promotes_name_to_second_over_label() {
        let fields = vec![
            field("id", ValueKind::Text),
            field("title", ValueKind::Text),
            field("label", ValueKind::Text),
            field("name", ValueKind::Text),
        ];
        assert_eq!(
            names(&display_order(&fields)),
            vec!["id", "name", "title", "label"]
        );
    }

    /// With no `name` field declared, `label` is promoted to second
    /// instead - `client_fields()`'s own real case (`id`, `kind`,
    /// `label`, `sessions`, `last_active`).
    #[test]
    fn display_order_promotes_label_to_second_with_no_name_field() {
        let fields = vec![
            field("id", ValueKind::Text),
            field("kind", ValueKind::Text),
            field("label", ValueKind::Text),
            field("sessions", ValueKind::Text),
            field("last_active", ValueKind::Text),
        ];
        assert_eq!(
            names(&display_order(&fields)),
            vec!["id", "label", "kind", "sessions", "last_active"]
        );
    }

    /// A field declared `ValueKind::Path` moves to the very end, after
    /// everything else, including a field promoted to second -
    /// `pane_fields()`'s own real case (`id`, `label`, `title`, `kind`,
    /// `cwd`, `program`, `exit_code`, `program_status`, `status`,
    /// `size`).
    #[test]
    fn display_order_moves_a_path_field_to_the_very_end() {
        let fields = vec![
            field("id", ValueKind::Text),
            field("label", ValueKind::Text),
            field("title", ValueKind::Text),
            field("kind", ValueKind::Choice(vec!["terminal".into()])),
            field("cwd", ValueKind::Path),
            field("program", ValueKind::Text),
            field("exit_code", ValueKind::Integer),
            field("program_status", ValueKind::Text),
            field("status", ValueKind::Text),
            field("size", ValueKind::Text),
        ];
        assert_eq!(
            names(&display_order(&fields)),
            vec![
                "id",
                "label",
                "title",
                "kind",
                "program",
                "exit_code",
                "program_status",
                "status",
                "size",
                "cwd",
            ]
        );
    }

    /// A field with no declared fields at all (not reachable through any
    /// method described today) reorders to nothing, not a panic.
    #[test]
    fn display_order_with_no_fields_is_empty() {
        let fields: Vec<Field> = Vec::new();
        assert!(display_order(&fields).is_empty());
    }

    // Negative control, performed by hand and reverted before
    // committing (not left as a second `#[test]`): with the `"label"`
    // search in `display_order` removed (promotion only ever looks for
    // `"name"`), `display_order_promotes_label_to_second_with_no_name_
    // field` fails - `label` stays in its own declared position
    // (third) instead of moving to second.

    // --- table_cell_text (R3) -------------------------------------------------

    #[test]
    fn table_cell_text_prints_a_dash_for_null_or_an_absent_field() {
        assert_eq!(table_cell_text(&Value::Null), "-");
    }

    #[test]
    fn table_cell_text_prints_yes_or_no_for_a_boolean() {
        assert_eq!(table_cell_text(&json!(true)), "yes");
        assert_eq!(table_cell_text(&json!(false)), "no");
    }

    /// `pane_fields.size`'s own real shape: exactly the two integer keys
    /// `columns` and `rows`.
    #[test]
    fn table_cell_text_prints_columns_by_rows_for_the_size_shape() {
        assert_eq!(
            table_cell_text(&json!({"columns": 115, "rows": 30})),
            "115x30"
        );
    }

    /// A near miss of the size shape - an extra key, or a non-integer
    /// value - falls back to compact JSON, the same as any other object,
    /// never a panic or a silently wrong `WxH`.
    #[test]
    fn table_cell_text_does_not_mistake_a_near_miss_for_the_size_shape() {
        assert_eq!(
            table_cell_text(&json!({"columns": 115, "rows": 30, "extra": 1})),
            "{\"columns\":115,\"rows\":30,\"extra\":1}"
        );
        assert_eq!(
            table_cell_text(&json!({"columns": 115.5, "rows": 30})),
            "{\"columns\":115.5,\"rows\":30}"
        );
    }

    /// Everything else - a string with a literal tab, newline or carriage
    /// return - falls back to `scalar_text`'s own sanitisation.
    #[test]
    fn table_cell_text_sanitises_control_characters_like_scalar_text() {
        assert_eq!(table_cell_text(&json!("a\tb\nc\rd")), "a b c d");
    }

    #[test]
    fn table_cell_text_prints_a_number_or_plain_string_unaltered() {
        assert_eq!(table_cell_text(&json!(42)), "42");
        assert_eq!(table_cell_text(&json!("plain")), "plain");
    }

    // Negative control, performed by hand and reverted before
    // committing (not left as a second `#[test]`): with
    // `table_cell_text`'s `Value::Null` arm changed to `String::new()`
    // (the old, empty-column behaviour), `table_cell_text_prints_a_
    // dash_for_null_or_an_absent_field` fails - the cell is empty, not
    // `"-"`.

    // --- render_table (R1) -----------------------------------------------------

    #[test]
    fn render_table_header_is_upper_case_and_columns_are_padded_to_their_widest_value() {
        let fields = id_label_fields();
        let s1 = json!({"id": "s1", "label": "work"});
        let s2 = json!({"id": "s2", "label": "play-longer"});
        let objects = [s1.as_object().unwrap(), s2.as_object().unwrap()];
        let bytes = render_table(&fields, &objects);
        assert_eq!(
            as_text(bytes),
            "ID  LABEL\ns1  work\ns2  play-longer\n",
            "id's own column is padded to its widest value (2), label (the last column) \
             carries no trailing padding"
        );
    }

    #[test]
    fn render_table_prints_nothing_for_zero_records() {
        let fields = id_label_fields();
        let objects: [&Map<String, Value>; 0] = [];
        assert!(render_table(&fields, &objects).is_empty());
    }

    #[test]
    fn render_table_prints_nothing_for_zero_declared_fields() {
        let fields: Vec<Field> = Vec::new();
        let one = json!({"anything": "at all"});
        let objects = [one.as_object().unwrap()];
        assert!(render_table(&fields, &objects).is_empty());
    }

    /// A cell wider than its own header still sets the column's width -
    /// not fixed to the header's own length.
    #[test]
    fn render_table_widens_a_column_past_its_header_when_a_value_is_wider() {
        let fields = vec![field("id", ValueKind::Text), field("name", ValueKind::Text)];
        let one = json!({"id": "a-rather-long-identifier", "name": "x"});
        let objects = [one.as_object().unwrap()];
        let bytes = render_table(&fields, &objects);
        assert_eq!(
            as_text(bytes),
            "ID                        NAME\na-rather-long-identifier  x\n"
        );
    }

    // Negative control, performed by hand and reverted before
    // committing (not left as a second `#[test]`): with `render_table`'s
    // own `if fields.is_empty() || objects.is_empty()` guard changed to
    // `if fields.is_empty()` alone (zero records no longer short-
    // circuited), `render_table_prints_nothing_for_zero_records` fails -
    // a bare, empty header line (`"ID  LABEL\n"`) is printed instead of
    // nothing at all.
}
