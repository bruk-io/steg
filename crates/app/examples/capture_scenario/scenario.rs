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
    /// A focus change (task 09's own addition, the "focus change" R4 already names):
    /// `true` regains focus (activates the real window again), `false` loses it (activates
    /// the harness's own never-shown decoy window in its place, the only way
    /// `TestPlatform`'s one active-window slot ever moves off the real window again - there
    /// is no public "deactivate" call on `Window` or `HeadlessAppContext` at all). Carries no
    /// pane output to wait for and never touches the wait connection
    /// (`sampler::run`'s own doc on this step's arm).
    Focus(bool),
    /// A wheel/trackpad scroll of this many whole lines - positive further back into
    /// history, negative toward the live screen, the same sign `AppWindow::on_scroll`'s
    /// own doc already gives (`crates/app/src/window.rs`, confirmed against the pinned
    /// gpui commit there). Dispatched through `Window::dispatch_event(PlatformInput::
    /// Scroll(ScrollEvent { .. }), cx)` - gpui's own public, always-available method for
    /// simulating any mouse/keyboard/touch event in process (the same shape [`Step::Key`]'s
    /// own `dispatch_keystroke` is, never OS-level input injection, R1), at a position
    /// inside the terminal element so the real `on_scroll` handler is what receives it,
    /// never a back door straight into `Scrollback`. Carries no pane output of its own to
    /// wait for (R3's own guarantee: a scroll never sends anything to the program) - what
    /// it *can* trigger is a `pane.page` request, confirmed answered and applied through
    /// `AppWindow::scrollback_request_in_flight` instead (`sampler::run`'s own doc on this
    /// step's arm), never the wait connection.
    Scroll(i32),
    /// Sends this text straight to the pane through the harness's own *second* connection
    /// (`wait::send_pane_input`), never through the real window's own input path - this
    /// task's own addition, confirmed necessary while building `scrollback.toml`, not
    /// assumed: a `Step::Key`/`Step::Type` would also reset `Scrollback`'s own anchor
    /// (`send_bytes`'s own doc), the one thing a "new output arrives while scrolled back,
    /// unmoved" step must not do, and there is no way for a pane's own program to produce
    /// new output entirely on its own that this harness could wait on deterministically
    /// otherwise (a real sleep inside the pane's own program, raced against this
    /// scenario's scripted steps, was tried first and found non-deterministic between two
    /// runs - this task's own pull request has the measured difference). Confirmed through
    /// the same `wait::wait_for_pane_output`/`sampler::wait_for_model_seq` pair a
    /// `Step::Key` already is (`sampler::run`'s own doc on this step's arm).
    PaneInput(String),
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
/// `wait_ms = ...`, `text = "..."`, `focus = true`/`focus = false`, `scroll = N`, or
/// `pane_input = "..."` - exactly one of the six, never more than one and never none -
/// `untagged` picks the matching shape by which field is present, so a scenario author's
/// mistake (two, or neither) is a parse error naming the step, not a silently wrong one.
///
/// `deny_unknown_fields` on the enum itself (task 09's own addition, confirmed directly
/// against this crate's own `toml`/`serde` versions before relying on it, not assumed from
/// `untagged`'s own name): without it, a step naming two of the fields at once (e.g.
/// `key = "left"` alongside `wait_ms = 100`) silently parses as whichever variant `untagged`
/// tries first that happens to need none of the extra ones - `Key`, here - with the other
/// field ignored, never refused; `deny_unknown_fields` at the container level applies to
/// every variant alike, so a step naming exactly one variant's own field(s) (e.g. `key`
/// together with its own optional `confirm`) still parses, while one naming a field that
/// does not belong to the variant `untagged` is trying no longer does - re-confirmed below
/// for `scroll` specifically, not only inherited by extension from `key`/`wait_ms`.
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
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
    Focus {
        focus: bool,
    },
    Scroll {
        scroll: i32,
    },
    PaneInput {
        pane_input: String,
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

/// Converts one parsed `[[step]]` into its [`Step`] value - a pure, infallible mapping with
/// no file or path involved, pulled out of [`Scenario::load`] so it has its own unit tests
/// independent of reading a scenario file at all (`load`'s own path-carrying checks, such as
/// an empty `text` step, stay in `load` itself, over the converted [`Step`]s, so their panic
/// messages can still name the scenario's own path).
fn step_from_raw(raw: RawStep) -> Step {
    match raw {
        RawStep::Key { key, confirm } => Step::Key {
            key,
            confirm: match confirm {
                RawConfirm::SeqAdvances => Confirm::SeqAdvances,
                RawConfirm::NoOutput => Confirm::NoOutput,
            },
        },
        RawStep::Wait { wait_ms } => Step::Wait(Duration::from_millis(wait_ms)),
        RawStep::Type { text } => Step::Type(text),
        RawStep::Focus { focus } => Step::Focus(focus),
        RawStep::Scroll { scroll } => Step::Scroll(scroll),
        RawStep::PaneInput { pane_input } => Step::PaneInput(pane_input),
    }
}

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
        let steps: Vec<Step> = raw.step.into_iter().map(step_from_raw).collect();
        for (index, step) in steps.iter().enumerate() {
            if let Step::Type(text) = step {
                assert!(
                    !text.is_empty(),
                    "scenario {path:?}: step {index} names an empty `text` step"
                );
            }
            if let Step::PaneInput(text) = step {
                assert!(
                    !text.is_empty(),
                    "scenario {path:?}: step {index} names an empty `pane_input` step"
                );
            }
        }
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

#[cfg(test)]
mod tests {
    use super::{RawStep, Step, step_from_raw};

    /// `focus = true` parses, through [`RawStep`] and [`step_from_raw`], to the right
    /// [`Step::Focus`] value - no file involved (task 09's own "Done when").
    #[test]
    fn focus_true_parses_to_the_right_step() {
        let raw: RawStep = toml::from_str("focus = true").expect("a bare `focus = true` step");
        assert!(matches!(step_from_raw(raw), Step::Focus(true)));
    }

    /// The other direction of the same pair (R6's own "a branch... has its own test",
    /// carried over by `.claude/rules/testing.md`): `focus = false` parses to the opposite
    /// value, not merely to *some* [`Step::Focus`].
    #[test]
    fn focus_false_parses_to_the_right_step() {
        let raw: RawStep = toml::from_str("focus = false").expect("a bare `focus = false` step");
        assert!(matches!(step_from_raw(raw), Step::Focus(false)));
    }

    /// A step naming one variant's own field *and* its own optional field (`key` together
    /// with `confirm`, both of `RawStep::Key`'s own fields) still parses - the boundary case
    /// `deny_unknown_fields`'s own doc comment names: this must keep working, not merely the
    /// malformed cases below being refused, or a fix for those could silently break every
    /// existing scenario's own `confirm = "no-output"` steps instead.
    #[test]
    fn a_variants_own_two_fields_together_still_parse() {
        let raw: RawStep = toml::from_str("key = \"left\"\nconfirm = \"no-output\"\n")
            .expect("key with its own optional confirm field should still parse");
        assert!(matches!(raw, RawStep::Key { .. }));
    }

    /// A `[[step]]` naming two of the four variants' own fields at once (`key`, which
    /// belongs to `RawStep::Key`, and `wait_ms`, which belongs to `RawStep::Wait`) is
    /// refused - confirmed here, directly, rather than assumed from `untagged`'s own name:
    /// without `deny_unknown_fields`, this silently parsed as `RawStep::Key` with `wait_ms`
    /// simply ignored (task 09's own pull request names this finding).
    #[test]
    fn step_naming_two_of_the_four_fields_is_refused() {
        let result: Result<RawStep, _> = toml::from_str("key = \"left\"\nwait_ms = 100\n");
        assert!(
            result.is_err(),
            "a step naming two of the four fields should be refused, not silently parsed as \
             one of them with the other field ignored"
        );
    }

    /// A `[[step]]` naming none of the four fields is refused - the case `untagged` already
    /// handled correctly before this task (confirmed directly, not merely carried forward).
    #[test]
    fn step_naming_none_of_the_four_fields_is_refused() {
        let result: Result<RawStep, _> = toml::from_str("confirm = \"no-output\"\n");
        assert!(
            result.is_err(),
            "a step naming none of the four fields should be refused"
        );
    }

    /// `scroll = 5` (positive, further back into history) parses to the right [`Step::
    /// Scroll`] value - this task's own addition, the same shape the `focus` pair above
    /// already proves for their own variant.
    #[test]
    fn scroll_positive_parses_to_the_right_step() {
        let raw: RawStep = toml::from_str("scroll = 5").expect("a bare `scroll = 5` step");
        assert!(matches!(step_from_raw(raw), Step::Scroll(5)));
    }

    /// The other direction of the same pair (R6's own "a branch... has its own test"):
    /// `scroll = -3` parses to the opposite sign, not merely to *some* [`Step::Scroll`].
    #[test]
    fn scroll_negative_parses_to_the_right_step() {
        let raw: RawStep = toml::from_str("scroll = -3").expect("a bare `scroll = -3` step");
        assert!(matches!(step_from_raw(raw), Step::Scroll(-3)));
    }

    /// A `[[step]]` naming `scroll` alongside another variant's own field is refused -
    /// confirmed directly for this specific new variant, not only inherited by extension
    /// from the `key`/`wait_ms` case above (`RawStep`'s own doc comment).
    #[test]
    fn step_naming_scroll_and_another_field_is_refused() {
        let result: Result<RawStep, _> = toml::from_str("scroll = 5\nwait_ms = 100\n");
        assert!(
            result.is_err(),
            "a step naming scroll alongside another variant's own field should be refused, \
             not silently parsed as one of them with the other field ignored"
        );
    }

    /// `pane_input = "..."` parses to the right [`Step::PaneInput`] value - this task's own
    /// second addition, the same shape every other variant above already proves for its own.
    #[test]
    fn pane_input_parses_to_the_right_step() {
        let raw: RawStep =
            toml::from_str("pane_input = \"hi\"\n").expect("a bare `pane_input` step");
        assert!(matches!(step_from_raw(raw), Step::PaneInput(text) if text == "hi"));
    }

    /// A `[[step]]` naming `pane_input` alongside another variant's own field is refused -
    /// confirmed directly for this specific new variant, the same as `scroll`'s own
    /// malformed case above.
    #[test]
    fn step_naming_pane_input_and_another_field_is_refused() {
        let result: Result<RawStep, _> = toml::from_str("pane_input = \"hi\"\nfocus = true\n");
        assert!(
            result.is_err(),
            "a step naming pane_input alongside another variant's own field should be \
             refused, not silently parsed as one of them with the other field ignored"
        );
    }
}
