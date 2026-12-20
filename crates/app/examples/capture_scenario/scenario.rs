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

/// How a scenario's own author says a [`Step::Key`]'s effect is to be confirmed before the
/// sampler captures it (this task's own pull request) - named explicitly, by the scenario itself, never
/// guessed by the tool from the key's own name.
pub enum Confirm {
    /// The common case (an echoed arrow, a key that moves the cursor): the sampler waits,
    /// bounded (R6), for the harness's own second connection to see the server send a new
    /// pane-wide sequence number, *and* for `AppWindow`'s own model - fed by its own,
    /// separate connection - to report having applied an update at or past that same
    /// sequence number, before it captures anything. Never a fixed sleep, and never a
    /// capture gated on elapsed time alone (the finding this replaces, named on this task's
    /// own pull request).
    SeqAdvances,
    /// This key's own point is that it produces no pane output at all
    /// (`echoed-keys.toml`'s own first step, a backspace on an empty line, erasing nothing
    /// by design) - there is nothing to wait for on the harness's own connection, so the
    /// sampler captures as soon as gpui's own executor has run once (this key's *own*
    /// immediate, synchronous effect, `AppWindow::on_key_down`'s `show_whole`/`cx.notify()`,
    /// which never touches the pane at all). The claim itself - that nothing arrives - is
    /// checked separately, over the `Step::Wait` [`Scenario::load`] requires to follow a
    /// step confirmed this way: if the model's own sequence number has moved by the end of
    /// that wait, the run fails, naming this step, rather than silently keeping a still that
    /// contradicts the scenario's own data.
    NoOutput,
}

/// One step of a scenario's scripted timeline.
pub enum Step {
    /// A keystroke, in [`gpui::Keystroke::parse_with_os`]'s own syntax (e.g. `"left"`,
    /// `"backspace"`) - dispatched through `Window::dispatch_keystroke`, gpui's own public,
    /// always-available method for simulating a keystroke in process (never OS-level input
    /// injection, R1).
    Key {
        key: String,
        /// How this key's own effect is confirmed before it is captured ([`Confirm`]'s own
        /// doc) - almost always [`Confirm::SeqAdvances`]; a scenario opts a key *out* with
        /// [`Confirm::NoOutput`] explicitly, never the other way round.
        confirm: Confirm,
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

/// One `[[step]]` table: `key = "..."` (optionally with `confirm = "no-output"`),
/// `wait_ms = ...`, or `text = "..."` - exactly one of the three, never more than one and
/// never none - `untagged` picks the matching shape by which field is present, so a scenario
/// author's mistake (two, or neither) is a parse error naming the step, not a silently wrong
/// one.
#[derive(Deserialize)]
#[serde(untagged)]
enum RawStep {
    Key {
        key: String,
        #[serde(default)]
        confirm: RawConfirm,
    },
    Wait {
        wait_ms: u64,
    },
    Type {
        text: String,
    },
}

/// `confirm`'s own two spellings in the TOML ([`Confirm`]'s own doc) - almost every key
/// leaves this out, which is why [`Default`] picks the common case rather than requiring it
/// on every `[[step]]`.
#[derive(Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
enum RawConfirm {
    #[default]
    SeqAdvances,
    NoOutput,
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
        let steps: Vec<Step> = raw
            .step
            .into_iter()
            .map(|step| match step {
                RawStep::Key { key, confirm } => Step::Key {
                    key,
                    confirm: match confirm {
                        RawConfirm::SeqAdvances => Confirm::SeqAdvances,
                        RawConfirm::NoOutput => Confirm::NoOutput,
                    },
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
        // `Confirm::NoOutput`'s own claim ("this key produces no pane output at all") is
        // checked at run time over the `Step::Wait` immediately following it (`Confirm`'s
        // own doc) - enforced here, at load time, so the sampler never has to guess whether
        // one exists or silently skip the check when it doesn't.
        for (index, step) in steps.iter().enumerate() {
            if matches!(
                step,
                Step::Key {
                    confirm: Confirm::NoOutput,
                    ..
                }
            ) {
                assert!(
                    matches!(steps.get(index + 1), Some(Step::Wait(_))),
                    "scenario {path:?}: step {index} is confirmed `no-output`, which needs a \
                     `Step::Wait` immediately after it to check that claim against - add one, \
                     or confirm this step `seq-advances` instead"
                );
            }
        }
        Self {
            program: raw.program,
            interval: Duration::from_millis(interval_ms),
            steps,
        }
    }
}
