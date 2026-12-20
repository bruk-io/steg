//! The scenario format (R4): a TOML file under `crates/app/scenarios/` naming an explicit
//! pane program and its fixed arguments - never `$SHELL` or the login shell - plus the
//! sampling interval (R5, default 100ms, overridable per scenario) and a scripted timeline
//! of steps, read against the tool's own clock, never the wall clock.
//!
//! Parsing lives here, in the example, never in `crates/app/src`: nothing the shipped app
//! needs reaches for a TOML-parsing crate (R11).

use std::path::Path;
use std::time::Duration;

use serde::Deserialize;

/// A parsed scenario.
pub struct Scenario {
    /// The pane's explicit program and its fixed arguments (R4) - never empty, and never
    /// `$SHELL`: an empty `program` would mean the login shell to `session.new`
    /// (`crates/server/src/program_param.rs`), which this tool refuses to draw.
    pub program: Vec<String>,
    /// How often the sampler takes a frame, on the scenario's own clock (R5).
    pub interval: Duration,
    /// The scripted timeline, in order.
    pub steps: Vec<Step>,
}

/// One step of a scenario's scripted timeline.
pub enum Step {
    /// A keystroke, in [`gpui::Keystroke::parse_with_os`]'s own syntax (e.g. `"left"`,
    /// `"backspace"`) - dispatched through `Window::dispatch_keystroke`, gpui's own public,
    /// always-available method for simulating a keystroke in process (never OS-level input
    /// injection, R1).
    Key {
        key: String,
        /// Whether the sampler should expect this key to produce real pane output it can
        /// wait on (R6) - true for almost every key (an echoed arrow, a typed character),
        /// but a scenario can set this `false` for a key whose own point is that it
        /// produces *no* pane output at all (`echoed-keys.toml`'s own first step, a
        /// backspace on an empty line, erasing nothing by design). When `false`, the
        /// sampler never waits for a pane event that was never going to arrive - it takes
        /// exactly one sample, after letting gpui's own executor run once, so this key's
        /// *own* immediate effect (`AppWindow::on_key_down`'s `show_whole`/`cx.notify()`,
        /// which happens synchronously on every key, independent of the pane) still shows.
        expect_pane_output: bool,
    },
    /// A quiet wait: nothing sent, for this long on the scenario's own clock - sampled at
    /// the fixed interval throughout, not only once at the end (R5), to prove the sampler's
    /// own fixed-interval mechanism independently of any key.
    Wait(Duration),
    /// Types a fixed line of plain text, one character at a time: each character is
    /// dispatched and waited on exactly like a [`Step::Key`] whose `expect_pane_output` is
    /// `true` (the tty's own cooked-mode echo prints it), but this step writes only one
    /// step-boundary still - the state after the whole line - while every character's own
    /// tick still feeds the recording, so the line's own appearance is visible in
    /// `recording.gif` without inflating the still count.
    ///
    /// Never sent with a trailing newline: the line stays in the pty's own canonical-mode
    /// edit buffer, unsent to the pane program, which is what lets a later `Step::Key`
    /// sequence move the reported cursor across it with arrow keys without the pane program
    /// itself ever seeing or acting on the line. A [`Step::Key`] backspace placed *before*
    /// this step, on the still-empty line, is the no-op `echoed-keys.toml` proves; one placed
    /// *after* this step would erase the line's own last character - a cell change, not a
    /// cursor-only move, and not what this step exists to show.
    Type(String),
}

#[derive(Deserialize)]
struct RawFile {
    program: Vec<String>,
    #[serde(default)]
    interval_ms: Option<u64>,
    #[serde(default)]
    step: Vec<RawStep>,
}

/// One `[[step]]` table: `key = "..."` (optionally with `expect_pane_output = false`),
/// `wait_ms = ...`, or `text = "..."` - exactly one of the three, never more than one and
/// never none - `untagged` picks the matching shape by which field is present, so a scenario
/// author's mistake (two, or neither) is a parse error naming the step, not a silently wrong
/// one.
#[derive(Deserialize)]
#[serde(untagged)]
enum RawStep {
    Key {
        key: String,
        #[serde(default = "default_expect_pane_output")]
        expect_pane_output: bool,
    },
    Wait {
        wait_ms: u64,
    },
    Type {
        text: String,
    },
}

/// Almost every key does produce real pane output - a scenario opts a key *out* of the
/// wait explicitly, never the other way round, so the common case needs no extra line in
/// the TOML.
fn default_expect_pane_output() -> bool {
    true
}

/// R5's own stated default.
const DEFAULT_INTERVAL_MS: u64 = 100;

impl Scenario {
    /// Reads and parses `name`'s own `.toml` file under `crates/app/scenarios/`, relative to
    /// the workspace root (`root`, resolved by the caller from `CARGO_MANIFEST_DIR`).
    ///
    /// # Panics
    /// If the file cannot be read, does not parse as a scenario, or names an empty
    /// `program` - this is a capture tool a worker runs by hand (R3's own "nobody at it"
    /// never claims quiet failure), so failing loudly with the real reason is the honest
    /// behaviour, not a `Result` an exit path has to decide how to print.
    #[must_use]
    pub fn load(root: &Path, name: &str) -> Self {
        let path = root
            .join("crates/app/scenarios")
            .join(format!("{name}.toml"));
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("could not read scenario {path:?}: {error}"));
        let raw: RawFile = toml::from_str(&text)
            .unwrap_or_else(|error| panic!("could not parse scenario {path:?}: {error}"));
        assert!(
            !raw.program.is_empty(),
            "scenario {path:?} names an empty program - R4 requires an explicit pane \
             program, never the login shell an empty one would mean"
        );
        let interval_ms = raw.interval_ms.unwrap_or(DEFAULT_INTERVAL_MS);
        assert!(
            interval_ms > 0,
            "scenario {path:?}: interval_ms must be greater than zero"
        );
        assert!(
            !raw.step.is_empty(),
            "scenario {path:?} names no steps at all"
        );
        let steps = raw
            .step
            .into_iter()
            .map(|step| match step {
                RawStep::Key {
                    key,
                    expect_pane_output,
                } => Step::Key {
                    key,
                    expect_pane_output,
                },
                RawStep::Wait { wait_ms } => Step::Wait(Duration::from_millis(wait_ms)),
                RawStep::Type { text } => {
                    assert!(
                        !text.is_empty(),
                        "scenario {path:?} names an empty `text` step"
                    );
                    Step::Type(text)
                }
            })
            .collect();
        Self {
            program: raw.program,
            interval: Duration::from_millis(interval_ms),
            steps,
        }
    }
}
