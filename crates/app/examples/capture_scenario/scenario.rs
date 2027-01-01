//! The scenario format (R4): a TOML file under `crates/app/scenarios/` naming an explicit
//! pane program and its fixed arguments, or the `.zshrc` of a real zsh with a throwaway home
//! ([`PaneProgram`]) - never `$SHELL` or the person's own login shell - plus the
//! sampling interval (R5, default 100ms, overridable per scenario) and a scripted timeline
//! of steps, read against the tool's own clock, never the wall clock.
//!
//! Parsing lives here, in the example, never in `crates/app/src`: nothing the shipped app
//! needs reaches for a TOML-parsing crate (R11).

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use serde::Deserialize;
use serde_json::Map;

/// A parsed scenario.
pub struct Scenario {
    /// What the first pane runs.
    pub program: PaneProgram,
    /// Theme files, each name to its text, written to the themes folder of the throwaway home
    /// before the server starts. Only a scenario with a `zshrc` has that home.
    pub themes: BTreeMap<String, String>,
    /// How often the sampler takes a frame, on the scenario's own clock (R5).
    pub interval: Duration,
    /// Calls `main.rs` makes, in order, after the session and its first pane exist but
    /// before the scripted timeline (and the window) ever starts (task
    /// `a-window-to-work-in/27-capture-scenario-setup-calls`) - generalising the driver's
    /// own one-time setup calls (`session.new`/`tab.list`, already hardcoded in `main.rs`)
    /// into something a scenario can add to, with no new wire capability and no new step
    /// kind. Empty for every scenario before that task, which is why none of them needed a
    /// `[[setup]]` table at all. `Step::Call` (`a-window-to-work-in` task 09) is the separate,
    /// mid-scenario counterpart: that one runs after the window and the timeline have
    /// started, over the harness's own second "wait" connection; this one only ever runs
    /// before either exists, over the tool's first, control connection. Both share
    /// [`ApiCall`] as their own parsed shape - one value, one validation, never two.
    pub setup: Vec<ApiCall>,
    /// Whether to write the stills - true unless the file says otherwise. A scenario whose
    /// panes may run the real login shell says `stills = false`, so that nothing of the
    /// person's own is ever written to a picture.
    pub stills: bool,
    /// Whether to write the recording as well - false unless the file says otherwise, since
    /// encoding it takes far longer than the rest of a run. For a change that is motion.
    pub recording: bool,
    /// Whether the window is told that Reduce Motion is on - false unless the file says
    /// otherwise, whatever this machine's own setting is.
    pub reduce_motion: bool,
    /// Whether the window is told that Increase Contrast is on, in the same way.
    pub increase_contrast: bool,
    /// Whether the window is drawn light or dark - light unless the file says otherwise,
    /// whatever this machine's own setting is.
    pub appearance: Appearance,
    /// The scripted timeline, in order.
    pub steps: Vec<Step>,
}

/// A scenario's `appearance`: `"light"` or `"dark"`, and no other word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    Light,
    Dark,
}

/// What a scenario's first pane runs: its `program`, or a zsh reading its `zshrc`.
#[derive(Debug, PartialEq, Eq)]
pub enum PaneProgram {
    /// An explicit program and its fixed arguments (R4) - never empty: an empty one would mean
    /// the login shell to `session.new` (`crates/server/src/program_param.rs`).
    Command(Vec<String>),
    /// The login shell of a server the recipe started with a throwaway home, holding only this
    /// `.zshrc`. `main.rs` checks that home before it lets any shell start.
    Zsh { zshrc: String },
}

impl PaneProgram {
    /// The argv to ask for; empty for a shell, which is asked for by naming no program.
    pub fn argv(&self) -> &[String] {
        match self {
            Self::Command(argv) => argv,
            Self::Zsh { .. } => &[],
        }
    }

    /// What the server's own pane record calls it (`program_text`,
    /// `crates/server/src/dispatch/pane.rs`).
    pub fn reported(&self) -> String {
        match self {
            Self::Command(argv) => argv.join(" "),
            Self::Zsh { .. } => "shell".to_owned(),
        }
    }
}

/// Reads the file's `program` and `zshrc`, exactly one of which it must give.
///
/// # Errors
/// If it gives both, neither, or an empty `program`.
fn pane_program_from_raw(
    program: Option<Vec<String>>,
    zshrc: Option<String>,
) -> Result<PaneProgram, &'static str> {
    match (program, zshrc) {
        (Some(argv), None) if argv.is_empty() => Err(
            "names an empty program - R4 requires an explicit pane program, never the login \
             shell an empty one would mean",
        ),
        (Some(argv), None) => Ok(PaneProgram::Command(argv)),
        (None, Some(zshrc)) => Ok(PaneProgram::Zsh { zshrc }),
        (Some(_), Some(_)) => Err("gives both `program` and `zshrc` - it must give one"),
        (None, None) => Err("gives neither `program` nor `zshrc` - it must give one"),
    }
}

/// # Errors
/// If theme files are given with no throwaway home to hold them, or one is named as more than
/// a file.
fn check_themes(
    program: &PaneProgram,
    themes: &BTreeMap<String, String>,
) -> Result<(), &'static str> {
    let is_file_name = |name: &String| Path::new(name).file_name() == Some(name.as_ref());
    if themes.is_empty() {
        Ok(())
    } else if !matches!(program, PaneProgram::Zsh { .. }) {
        Err("gives `themes` without a `zshrc`, so there is no throwaway home to hold them")
    } else if !themes.keys().all(is_file_name) {
        Err("names a theme that is not a plain file name")
    } else {
        Ok(())
    }
}

/// An API method name and its own parameters - the shape both a `[[setup]]` table (task 27)
/// and a mid-scenario `Step::Call` (`a-window-to-work-in` task 09) parse to, the same shape
/// `main.rs`'s own `call()` helper already takes for `session.new`/`tab.list`: any API method,
/// with no allow-list of its own - the server, not this tool, is the one authority on whether
/// a given method and its parameters are valid.
#[derive(Debug, Clone)]
pub struct ApiCall {
    pub method: String,
    pub params: serde_json::Map<String, serde_json::Value>,
}

/// How a scenario's own author says a [`Step::Key`]'s effect is to be confirmed before the
/// sampler captures it (this task's own pull request) - named explicitly, by the scenario itself, never
/// guessed by the tool from the key's own name.
#[derive(Debug)]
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

/// Where a scroll lands when its step names no point: the middle of the window.
const SCROLL_AT: (f32, f32) = (450.0, 300.0);

/// One step of a scenario's scripted timeline.
#[derive(Debug)]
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
    /// A keystroke that acts on the tab rather than on a program, confirmed by the tab taking
    /// the shape named: first the server's own `tab.show`, then the window's own current pane
    /// agreeing with it. No sequence number can confirm such a key, because a pane it opens
    /// starts at zero, which drags [`steg_app::AppWindow::last_applied_seq`] back with it.
    ///
    /// A key that should change nothing is confirmed at once by the shape it started with, so
    /// follow it with one that does change something: by the time that one has landed, over
    /// the same connection, the earlier one has been answered.
    KeyForTab { key: String, expected: TabShape },
    /// [`Step::KeyForTab`] for a key that moves between tabs, confirmed as
    /// [`Step::ExpectShownTab`] is.
    KeyForShownTab { key: String, expected: ShownTab },
    /// [`Step::MouseForTab`] for a gesture that changes the tab shown, such as a click on the
    /// tab bar, confirmed as [`Step::ExpectShownTab`] is.
    MouseForShownTab {
        action: MouseAction,
        x: f32,
        y: f32,
        button: MouseButton,
        shift: bool,
        expected: ShownTab,
    },
    /// Waits until the session has this many tabs with this one current, and the window's bar,
    /// shown tab and current pane agree with the server, its panes at their asked sizes.
    ExpectShownTab(ShownTab),
    /// [`Step::KeyForShownTab`] for a key that moves between sessions, confirmed as
    /// [`Step::ExpectShownSession`] is.
    KeyForShownSession { key: String, expected: ShownSession },
    /// [`Step::MouseForShownTab`] for a gesture that changes the session shown. With `then_key`,
    /// that key is pressed straight after it, before the window has run at all: with no reply
    /// from the server in between, as a person who types at once would have it.
    MouseForShownSession {
        action: MouseAction,
        x: f32,
        y: f32,
        then_key: Option<String>,
        expected: ShownSession,
    },
    /// Waits until the server has this many sessions and the window shows this one of them, its
    /// bar, shown tab and current pane agreeing with the server as for [`Step::ExpectShownTab`].
    ExpectShownSession(ShownSession),
    /// [`Step::KeyForShownTab`] for a key typed in the command palette, or one that opens or
    /// closes it, confirmed as [`Step::ExpectPalette`] is.
    KeyForPalette {
        key: String,
        expected: Option<ShownPalette>,
    },
    /// [`Step::MouseForShownTab`] for a gesture that opens the palette, or closes it.
    MouseForPalette {
        action: MouseAction,
        x: f32,
        y: f32,
        expected: Option<ShownPalette>,
    },
    /// Waits until the palette is open, has been told of every pane, and says this, or, for
    /// `None`, until it is closed.
    ExpectPalette(Option<ShownPalette>),
    /// [`Step::KeyForShownTab`] for a key typed in the find field, or one that opens or closes it,
    /// confirmed as [`Step::ExpectFind`] is.
    KeyForFind {
        key: String,
        expected: Option<ShownFind>,
    },
    /// Waits until the find field is open, has finished searching, has the rows it went to, and
    /// says this, or, for `None`, until it is closed.
    ExpectFind(Option<ShownFind>),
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
    /// never a back door straight into `Scrollback`.
    ///
    /// `report` is task 10's own addition: task 08's own case (`false`, the default - a
    /// plain scroll over the primary screen with no mouse reporting on) carries no pane
    /// output of its own to wait for (R3's own guarantee), so this never touches
    /// `wait::wait_for_pane_output` - what it *can* trigger is a `pane.page` request,
    /// confirmed answered and applied through `AppWindow::scrollback_request_in_flight`
    /// instead (`sampler::run`'s own doc on this step's arm), never the wait connection.
    /// `true` names task 10's own two other wheel cases instead - a program with mouse
    /// reporting on, or the alternate screen's own plain arrow keys - both of which *do*
    /// send the program bytes, so this step is confirmed the same way a `Step::Key` is
    /// (`sampler::run`'s own doc on that arm): never a fixed sleep, and never silently
    /// skipping the wait for a scenario author who forgot to set it.
    ///
    /// `shift` is task 10's own second addition, defaulting to `false` (every scenario
    /// written before this task says nothing about it): held, the same gesture task 10's
    /// own decision function reads as overriding an active mouse mode back to a plain
    /// scroll (`mouse::decide`'s own doc) - a scenario demonstrating exactly that case
    /// sets this `true` and `report` `false`, since Shift means this wheel tick scrolls
    /// steg's own view, not a report, even over a pane whose program asked for one.
    ///
    /// `at` is the point of the window it lands on, [`SCROLL_AT`] unless the step names one.
    Scroll {
        lines: i32,
        at: (f32, f32),
        report: bool,
        shift: bool,
    },
    /// Sends this text straight to the pane through the harness's own *second* connection
    /// (`wait::send_pane_input`), never through the real window's own input path - this
    /// task's own addition, confirmed necessary while building `scrollback.toml`, not
    /// assumed: a `Step::Key`/`Step::Type` would also reset `Scrollback`'s own anchor
    /// (`send_typed`'s own doc), the one thing a "new output arrives while scrolled back,
    /// unmoved" step must not do, and there is no way for a pane's own program to produce
    /// new output entirely on its own that this harness could wait on deterministically
    /// otherwise (a real sleep inside the pane's own program, raced against this
    /// scenario's scripted steps, was tried first and found non-deterministic between two
    /// runs - this task's own pull request has the measured difference). Confirmed through
    /// the same `wait::wait_for_pane_output`/`sampler::wait_for_model_seq` pair a
    /// `Step::Key` already is (`sampler::run`'s own doc on this step's arm).
    PaneInput(String),
    /// A mouse press, release or drag-step, with `button` held and `shift` the one
    /// modifier task 10's own decision function reads. Dispatched through `Window::
    /// dispatch_event`, the same mechanism every other step above uses, at the real pixel
    /// position `at` resolves to ([`MouseAt`]'s own doc) - never a fixed point for the grid-
    /// cell form, so a scenario naming a cell actually lands there, through the app's own
    /// real `on_mouse_down`/`on_mouse_up`/`on_mouse_move` handlers, never a back door
    /// straight into `mouse::decide`.
    ///
    /// `confirm` is the same choice [`Step::Key`] already gives a scenario author
    /// ([`Confirm`]'s own doc): a gesture task 10's own decision reports sends the pane
    /// program bytes it echoes back (`Confirm::SeqAdvances`, almost always right here); one
    /// that decides "select" instead sends nothing at all yet (task 11's own job, not built
    /// here), the same shape a key with no mapped effect has, so a scenario demonstrating
    /// that case says `Confirm::NoOutput` and is checked the same way. A raw-point press
    /// (`a-window-to-work-in` task 15, R15) is the scenario author's own claim in the same way,
    /// never guessed by this step kind from where the point happens to be; one that acts on the
    /// tab is a [`Step::MouseForTab`] instead.
    Mouse {
        action: MouseAction,
        /// Where this gesture lands - a grid cell or a raw pixel point ([`MouseAt`]'s own
        /// doc). One field, one enum, not two optional pairs: both named or neither would
        /// be representable with four plain fields, which this type refuses to allow
        /// (`.claude/rules/rust.md`'s "illegal states should not be representable").
        at: MouseAt,
        button: MouseButton,
        shift: bool,
        confirm: Confirm,
    },
    /// `a-window-to-work-in` task 09's own addition (R11): an arbitrary API call, issued
    /// against the running server mid-timeline, over the harness's own second "wait"
    /// connection - the one place `scenario::ApiCall`'s own doc names as the mid-scenario
    /// counterpart to a `[[setup]]` table. `target`/`direction`/every other parameter a
    /// method takes is this call's own `params`, substituted (`"$tab"`/`"$last_pane"`) the
    /// same way a setup call's own `target` already is - the same substitution state
    /// (`main.rs`'s own `last_pane_id`) is carried from setup into the scripted timeline for
    /// this reason, rather than reset at the timeline's own start.
    ///
    /// This step's own confirmation is the call's own reply arriving - never
    /// `Confirm::SeqAdvances`/`NoOutput`, neither of which applies: a server mutation such as
    /// `pane.split` writes nothing to the attached pane's own output stream at all, so there
    /// is no pane-wide `seq` for it to advance (R11's own "Checked by" text, read against
    /// `a-window-to-work-in` R10 - not yet built - found, on this task's own pull request, to
    /// assume the window's drawn state already reflects a mid-scenario mutation; it does not,
    /// until R10's own reconciliation lands, so this step's own proof is the server's tree,
    /// through [`Step::ExpectPaneCount`], never the window's pixels). No bounded poll is
    /// needed for the call itself either: the kernel is synchronous (`.claude/rules/
    /// kernel.md`), so the mutation is already applied by the time this call's own reply is
    /// in hand - the same reasoning that makes a bounded `Step::ExpectPaneCount` right after
    /// one still correct rather than racing it.
    Call(ApiCall),
    /// A mouse gesture at a raw pixel point that acts on the tab rather than on a program, such
    /// as a click that focuses another pane. Confirmed as [`Step::KeyForTab`] is, by the tab
    /// taking the shape named and the window's own current pane agreeing, so the next frame is
    /// sampled only once the request the gesture made has been answered. It exists for the point
    /// form alone, where what is under the pointer is what the scenario is asserting about.
    MouseForTab {
        action: MouseAction,
        x: f32,
        y: f32,
        button: MouseButton,
        shift: bool,
        expected: TabShape,
    },
    /// `a-window-to-work-in` task 09's own addition: a declarative, server-side assertion - the
    /// scenario author's own literal expected pane count for the one tab this harness ever
    /// runs, checked by a fresh `pane.list` over the wait connection (never inferred from how
    /// many `[[setup]]`/`Step::Call` entries ran, the harness's own earlier, broken
    /// assumption named on this task's own pull request as departure 4 against pull request
    /// 266's own finding). Bounded (R6, R3), the same shape every other wait in this crate
    /// already is, even though the kernel's own synchronous reply ordering means this should
    /// always resolve on its first pass - a condition genuinely checked, never merely assumed
    /// to already hold.
    ExpectPaneCount(usize),
}

/// Where a [`Step::Mouse`] lands - `a-window-to-work-in` task 15's own addition (R15):
/// a sibling form of the step's own address, kept as a two-case enum rather than a third
/// optional pair of fields on [`Step::Mouse`] itself, so "both named" and "neither named"
/// are both unrepresentable (`.claude/rules/rust.md`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MouseAt {
    /// Task 10's own original form: a grid cell of the window's current pane, resolved to a
    /// real pixel position through `AppWindow::pixel_for_cell` (`sampler::cell_position`'s own
    /// doc).
    Cell { column: u16, row: u16 },
    /// A raw point in the window's own logical pixels, dispatched exactly where named, with no
    /// pane or grid looked up - the only way to address a part of the window no pane's grid
    /// covers: the gap between two panes, the window's own outer margin, a pane's padding, or
    /// (once drawn) a tab, a caption button or the split handle. What is there decides what
    /// happens: a press in the gap or the margin reaches nothing, and one in another pane's
    /// padding focuses that pane (`AppWindow::on_mouse_down`).
    Point { x: f32, y: f32 },
}

/// What a [`Step::KeyForTab`] leaves: how many panes the tab has, and which one is current,
/// counting from one in layout order - an id would differ from run to run. `share` is how much
/// of the tab the first side of its outermost split has, in thousandths, for a step that moves
/// that border; the panes must then have the sizes asked for too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TabShape {
    pub panes: usize,
    pub current: usize,
    pub share: Option<u16>,
}

/// What `expect_shown_tab` names: how many tabs the session has, and which one is shown,
/// counting from one along the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShownTab {
    pub tabs: usize,
    pub shown: usize,
}

/// What `expect_shown_session` names: how many sessions the server has, and which one the window
/// shows, counting from one in the server's order, or 0 when it has none open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShownSession {
    pub sessions: usize,
    pub shown: usize,
}

/// What `expect_palette` names: what is typed in the palette, and how many panes it lists.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShownPalette {
    pub typed: String,
    pub rows: usize,
}

/// What `expect_find` names: what is typed in the find field, and what it says of what it found.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShownFind {
    pub typed: String,
    pub count: String,
}

/// Which gesture a [`Step::Mouse`] names - this example's own small, closed set, never
/// `steg_app::mouse`'s own `Action`/`Button` (private to that crate, R11: no surface only
/// for a tool) and never `gpui::MouseButton` directly in the TOML (R1: the scenario format
/// is this example's own, not a pass-through of gpui's own types).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseAction {
    /// A button going down (`gpui::PlatformInput::MouseDown`).
    Down,
    /// A button coming up (`gpui::PlatformInput::MouseUp`).
    Up,
    /// The pointer moving with `button` held (`gpui::PlatformInput::MouseMove`, its own
    /// `pressed_button` set to `Some(button)`) - a drag, never a plain hover move (nothing
    /// in `AppWindow::on_mouse_move` reports or selects on one, so there is nothing for
    /// this example to usefully simulate either).
    Move,
}

/// Which button a [`Step::Mouse`] names - this example's own small, closed set (`MouseAction`'s
/// own doc on why).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Deserialize)]
struct RawFile {
    #[serde(default)]
    program: Option<Vec<String>>,
    #[serde(default)]
    zshrc: Option<String>,
    #[serde(default)]
    themes: BTreeMap<String, String>,
    #[serde(default)]
    interval_ms: Option<u64>,
    #[serde(default)]
    setup: Vec<RawSetupCall>,
    #[serde(default = "default_stills")]
    stills: bool,
    #[serde(default)]
    recording: bool,
    #[serde(default)]
    reduce_motion: bool,
    #[serde(default)]
    increase_contrast: bool,
    #[serde(default)]
    appearance: Appearance,
    #[serde(default)]
    step: Vec<RawStep>,
}

fn default_stills() -> bool {
    true
}

/// One `[[setup]]` table's own raw shape: `call = "pane.split"` plus that method's own
/// parameters, flattened alongside it - `deny_unknown_fields` is not available here
/// (`RawStep`'s own doc on the same point): serde does not support it together with
/// `#[serde(flatten)]`, and `params` is a flatten field by design, since a call's own
/// parameters are open-ended, not a fixed, named set. A `[[setup]]` table stands alone, never
/// inside `RawStep`'s own `deny_unknown_fields`-guarded enum, so this flat shape is safe here.
/// `RawStep::Call`'s own doc explains why a mid-scenario `Step::Call` could not use the
/// identical flat shape and uses a nested `[step.params]` table instead.
#[derive(Deserialize)]
struct RawSetupCall {
    call: String,
    #[serde(flatten)]
    params: toml::Table,
}

/// One `[[step]]` table: `key = "..."` (optionally with `confirm = "no-output"`), `key = "..."`
/// with `expect_tab = { panes = N, current = N }`, `wait_ms = ...`, `text = "..."`, `focus =
/// true`/`focus = false`, `scroll = N` (optionally with `report = true`), `pane_input = "..."`,
/// `mouse = "down"`/`"up"`/`"move"` with `column`/`row` and optionally
/// `button`/`shift`/`confirm`, the same `mouse` with `x`/`y` instead of `column`/`row` and
/// optionally `confirm` or `expect_tab` (`a-window-to-work-in` task 15, R15), `call = "..."`
/// with an optional `[step.params]` table (`a-window-to-work-in` task 09's own addition), or
/// `expect_pane_count = N` (that same task's own second addition) - exactly one of these,
/// never more than one and never none - `untagged` picks the matching shape by which field is
/// present, so a scenario author's mistake (two, or neither) is a parse error naming the step,
/// not a silently wrong one.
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
/// for `scroll`/`pane_input`/`mouse` specifically, not only inherited by extension from
/// `key`/`wait_ms`, and for `mouse`/`x`/`y` against `mouse`/`column`/`row` specifically
/// (task 15's own addition: the two mouse forms share one TOML key, `mouse`, told apart only
/// by which of `column`/`row` or `x`/`y` the rest of the table names - confirmed directly
/// below, not assumed from the shared-key forms above already working).
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum RawStep {
    Key {
        key: String,
        #[serde(default)]
        confirm: RawConfirm,
    },
    /// [`Step::KeyForTab`]'s own shape, apart from `Key` so that `deny_unknown_fields` refuses
    /// a step naming both `expect_tab` and `confirm`.
    KeyForTab {
        key: String,
        expect_tab: TabShape,
    },
    KeyForShownTab {
        key: String,
        expect_shown_tab: ShownTab,
    },
    KeyForShownSession {
        key: String,
        expect_shown_session: ShownSession,
    },
    KeyForPalette {
        key: String,
        expect_palette: RawPalette,
    },
    KeyForFind {
        key: String,
        expect_find: RawFind,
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
        /// Task 10's own addition ([`Step::Scroll`]'s own doc) - defaults to `false`,
        /// task 08's own unchanged behaviour, so every scenario written before this task
        /// (`scrollback.toml` among them) parses exactly as it always has.
        #[serde(default)]
        report: bool,
        /// Task 10's own second addition ([`Step::Scroll`]'s own doc) - defaults to
        /// `false`, for the same reason.
        #[serde(default)]
        shift: bool,
    },
    /// A plain scroll at a point of the window, to reach a pane other than the one at its
    /// centre.
    ScrollPoint {
        scroll: i32,
        x: f32,
        y: f32,
    },
    PaneInput {
        pane_input: String,
    },
    /// Task 10's own addition ([`Step::Mouse`]'s own doc): the grid-cell form.
    Mouse {
        mouse: RawMouseAction,
        column: u16,
        row: u16,
        #[serde(default)]
        button: RawMouseButton,
        #[serde(default)]
        shift: bool,
        #[serde(default)]
        confirm: RawConfirm,
    },
    /// `a-window-to-work-in` task 15's own addition (R15, [`MouseAt::Point`]'s own doc): the
    /// same gesture's raw-pixel-point form - a sibling `RawStep` variant, never a third
    /// optional pair of fields added to the variant above, so every existing scenario naming
    /// `column`/`row` keeps parsing exactly as it always has, through the variant above,
    /// unchanged (the task's own "keeps the existing grid-cell form's own callers
    /// unchanged"). Both variants share the TOML key `mouse` (naming which of the three
    /// gestures, [`RawMouseAction`]'s own doc) - `untagged` tells them apart by which of
    /// `column`/`row` or `x`/`y` the rest of the table names, the same mechanism that
    /// already tells `Key` and `Wait` apart above; a table naming neither pair, or both,
    /// matches no variant at all and is refused (confirmed directly below, not assumed).
    MousePoint {
        mouse: RawMouseAction,
        x: f32,
        y: f32,
        #[serde(default)]
        button: RawMouseButton,
        #[serde(default)]
        shift: bool,
        #[serde(default)]
        confirm: RawConfirm,
    },
    /// [`Step::MouseForTab`]'s own shape, apart from `MousePoint` so that `deny_unknown_fields`
    /// refuses a step naming both `expect_tab` and `confirm`.
    MousePointForTab {
        mouse: RawMouseAction,
        x: f32,
        y: f32,
        #[serde(default)]
        button: RawMouseButton,
        #[serde(default)]
        shift: bool,
        expect_tab: TabShape,
    },
    /// `a-window-to-work-in` task 09's own addition ([`Step::Call`]'s own doc): `params` is a
    /// named, nested table (`[step.params]`), never flattened alongside `call` the way a
    /// `[[setup]]` table's own `RawSetupCall` is - confirmed directly, not assumed, against
    /// this crate's own `toml`/`serde` versions (this task's own pull request has the probe):
    /// `#[serde(flatten)]` on one variant of an enum carrying `#[serde(untagged,
    /// deny_unknown_fields)]` does not merely lose the `deny_unknown_fields` guard for that
    /// variant, it makes every value naming `call` fail to parse at all ("data did not match
    /// any variant"), since the flattened keys are no longer told apart from genuinely
    /// unknown ones once any variant uses `deny_unknown_fields`. A nested table carries no
    /// such restriction and keeps every other variant's own `deny_unknown_fields` protection
    /// intact.
    Call {
        call: String,
        #[serde(default)]
        params: toml::Table,
    },
    /// `a-window-to-work-in` task 09's own addition ([`Step::ExpectPaneCount`]'s own doc): a
    /// bare integer, the same "almost every step is one field" shape `wait_ms`/`scroll`
    /// already have.
    ExpectPaneCount {
        expect_pane_count: usize,
    },
    MousePointForShownTab {
        mouse: RawMouseAction,
        x: f32,
        y: f32,
        #[serde(default)]
        button: RawMouseButton,
        #[serde(default)]
        shift: bool,
        expect_shown_tab: ShownTab,
    },
    ExpectShownTab {
        expect_shown_tab: ShownTab,
    },
    MousePointForShownSession {
        mouse: RawMouseAction,
        x: f32,
        y: f32,
        then_key: Option<String>,
        expect_shown_session: ShownSession,
    },
    ExpectShownSession {
        expect_shown_session: ShownSession,
    },
    MousePointForPalette {
        mouse: RawMouseAction,
        x: f32,
        y: f32,
        expect_palette: RawPalette,
    },
    ExpectPalette {
        expect_palette: RawPalette,
    },
    ExpectFind {
        expect_find: RawFind,
    },
}

/// `expect_find`: what an open one says, or `false` for a closed one.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum RawFind {
    Open(ShownFind),
    IsOpen(bool),
}

fn find_from_raw(raw: RawFind) -> Result<Option<ShownFind>, String> {
    match raw {
        RawFind::Open(shown) => Ok(Some(shown)),
        RawFind::IsOpen(false) => Ok(None),
        RawFind::IsOpen(true) => {
            Err("expect_find is false, or says what is typed and what the count says".to_owned())
        }
    }
}

/// `expect_palette`: what an open one says, or `false` for a closed one.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum RawPalette {
    Open(ShownPalette),
    IsOpen(bool),
}

fn palette_from_raw(raw: RawPalette) -> Result<Option<ShownPalette>, String> {
    match raw {
        RawPalette::Open(shown) => Ok(Some(shown)),
        RawPalette::IsOpen(false) => Ok(None),
        RawPalette::IsOpen(true) => {
            Err("expect_palette is false, or says what is typed and how many rows".to_owned())
        }
    }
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

/// `mouse`'s own three spellings in the TOML ([`MouseAction`]'s own doc) - no default: a
/// `[[step]]` naming `mouse` at all must say which of the three, never guessed.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum RawMouseAction {
    Down,
    Up,
    Move,
}

/// `button`'s own three spellings in the TOML ([`MouseButton`]'s own doc) - almost every
/// mouse step leaves this out, which is why [`Default`] picks the ordinary left button
/// rather than requiring it on every `[[step]]`.
#[derive(Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
enum RawMouseButton {
    #[default]
    Left,
    Right,
    Middle,
}

/// R5's own stated default.
const DEFAULT_INTERVAL_MS: u64 = 100;

/// `RawConfirm` -> `Confirm`, shared by both [`Step::Key`] and [`Step::Mouse`] (`step_from_
/// raw`'s own two call sites below).
fn confirm_from_raw(raw: RawConfirm) -> Confirm {
    match raw {
        RawConfirm::SeqAdvances => Confirm::SeqAdvances,
        RawConfirm::NoOutput => Confirm::NoOutput,
    }
}

/// `RawMouseAction` -> `MouseAction`, shared by `RawStep::Mouse` and `RawStep::MousePoint`
/// (`a-window-to-work-in` task 15's own addition: the same conversion, by the same code,
/// never a second copy for the point form's own raw shape).
fn mouse_action_from_raw(raw: RawMouseAction) -> MouseAction {
    match raw {
        RawMouseAction::Down => MouseAction::Down,
        RawMouseAction::Up => MouseAction::Up,
        RawMouseAction::Move => MouseAction::Move,
    }
}

/// `RawMouseButton` -> `MouseButton`, shared the same way `mouse_action_from_raw` is.
fn mouse_button_from_raw(raw: RawMouseButton) -> MouseButton {
    match raw {
        RawMouseButton::Left => MouseButton::Left,
        RawMouseButton::Right => MouseButton::Right,
        RawMouseButton::Middle => MouseButton::Middle,
    }
}

/// Converts one parsed `[[step]]` into its [`Step`] value - pulled out of [`Scenario::load`]
/// so it has its own unit tests independent of reading a scenario file at all (`load`'s own
/// path-carrying checks, such as an empty `text` step, stay in `load` itself, over the
/// converted [`Step`]s, so their panic messages can still name the scenario's own path).
///
/// Fallible since `a-window-to-work-in` task 09's own addition of `RawStep::Call`: every other
/// variant still converts infallibly, but this function's own signature is for the one
/// [`Step`] as a whole, not per-variant.
///
/// # Errors
/// Only `RawStep::Call` can fail, and only the way [`api_call_from_raw`] can
/// ([`find_value_this_format_cannot_send`]'s own doc).
fn step_from_raw(raw: RawStep) -> Result<Step, String> {
    Ok(match raw {
        RawStep::Key { key, confirm } => Step::Key {
            key,
            confirm: confirm_from_raw(confirm),
        },
        RawStep::KeyForTab { key, expect_tab } => Step::KeyForTab {
            key,
            expected: expect_tab,
        },
        RawStep::KeyForShownTab {
            key,
            expect_shown_tab,
        } => Step::KeyForShownTab {
            key,
            expected: expect_shown_tab,
        },
        RawStep::MousePointForShownTab {
            mouse,
            x,
            y,
            button,
            shift,
            expect_shown_tab,
        } => Step::MouseForShownTab {
            action: mouse_action_from_raw(mouse),
            x,
            y,
            button: mouse_button_from_raw(button),
            shift,
            expected: expect_shown_tab,
        },
        RawStep::ExpectShownTab { expect_shown_tab } => Step::ExpectShownTab(expect_shown_tab),
        RawStep::KeyForShownSession {
            key,
            expect_shown_session,
        } => Step::KeyForShownSession {
            key,
            expected: expect_shown_session,
        },
        RawStep::MousePointForShownSession {
            mouse,
            x,
            y,
            then_key,
            expect_shown_session,
        } => Step::MouseForShownSession {
            action: mouse_action_from_raw(mouse),
            x,
            y,
            then_key,
            expected: expect_shown_session,
        },
        RawStep::ExpectShownSession {
            expect_shown_session,
        } => Step::ExpectShownSession(expect_shown_session),
        RawStep::KeyForPalette {
            key,
            expect_palette,
        } => Step::KeyForPalette {
            key,
            expected: palette_from_raw(expect_palette)?,
        },
        RawStep::MousePointForPalette {
            mouse,
            x,
            y,
            expect_palette,
        } => Step::MouseForPalette {
            action: mouse_action_from_raw(mouse),
            x,
            y,
            expected: palette_from_raw(expect_palette)?,
        },
        RawStep::ExpectPalette { expect_palette } => {
            Step::ExpectPalette(palette_from_raw(expect_palette)?)
        }
        RawStep::KeyForFind { key, expect_find } => Step::KeyForFind {
            key,
            expected: find_from_raw(expect_find)?,
        },
        RawStep::ExpectFind { expect_find } => Step::ExpectFind(find_from_raw(expect_find)?),
        RawStep::Wait { wait_ms } => Step::Wait(Duration::from_millis(wait_ms)),
        RawStep::Type { text } => Step::Type(text),
        RawStep::Focus { focus } => Step::Focus(focus),
        RawStep::Scroll {
            scroll,
            report,
            shift,
        } => Step::Scroll {
            lines: scroll,
            at: SCROLL_AT,
            report,
            shift,
        },
        RawStep::ScrollPoint { scroll, x, y } => Step::Scroll {
            lines: scroll,
            at: (x, y),
            report: false,
            shift: false,
        },
        RawStep::PaneInput { pane_input } => Step::PaneInput(pane_input),
        RawStep::Mouse {
            mouse,
            column,
            row,
            button,
            shift,
            confirm,
        } => Step::Mouse {
            action: mouse_action_from_raw(mouse),
            at: MouseAt::Cell { column, row },
            button: mouse_button_from_raw(button),
            shift,
            confirm: confirm_from_raw(confirm),
        },
        RawStep::MousePoint {
            mouse,
            x,
            y,
            button,
            shift,
            confirm,
        } => Step::Mouse {
            action: mouse_action_from_raw(mouse),
            at: MouseAt::Point { x, y },
            button: mouse_button_from_raw(button),
            shift,
            confirm: confirm_from_raw(confirm),
        },
        RawStep::Call { call, params } => Step::Call(api_call_from_raw(call, params)?),
        RawStep::MousePointForTab {
            mouse,
            x,
            y,
            button,
            shift,
            expect_tab,
        } => Step::MouseForTab {
            action: mouse_action_from_raw(mouse),
            x,
            y,
            button: mouse_button_from_raw(button),
            shift,
            expected: expect_tab,
        },
        RawStep::ExpectPaneCount { expect_pane_count } => Step::ExpectPaneCount(expect_pane_count),
    })
}

/// Finds a value, anywhere under `value` (including nested inside a table or an array), that
/// this format cannot send to the server unchanged - a non-finite float or a TOML datetime -
/// and names its own path (`a.b[2]`) and kind if found.
///
/// TOML has two kinds of value with no faithful JSON form, and `serde_json::to_value` does
/// not refuse either: it silently substitutes something else instead. Confirmed directly
/// (`a-window-to-work-in` task 27's own pull request has the probe), not assumed:
/// - A non-finite float (`nan`, `inf`, `-inf`) serialises as JSON `null` - `serde_json`'s own
///   number type has no representation for one, and its `Serializer` maps every non-finite
///   `f64` to `Value::Null` rather than returning an error.
/// - A TOML datetime serialises as a JSON object wrapping the `toml` crate's own private
///   marker key (`$__toml_private_datetime`) and the date as a plain string - the wire shape
///   `toml`'s own `Serializer` recognises to round-trip a datetime through *its* format,
///   meaningless to any other one, including the server's.
///
/// Either substitution would send the server something other than what the scenario's own
/// file said, with nothing to tell the difference from a parameter genuinely meant to be
/// `null` or to be that literal object - so this walks every parameter before any of them
/// reach [`serde_json::to_value`], rather than trusting that call's own `Result`.
fn find_value_this_format_cannot_send(value: &toml::Value, path: &str) -> Option<String> {
    match value {
        toml::Value::Float(float) if !float.is_finite() => Some(format!(
            "{path} is a non-finite float ({float}), which this tool's own JSON encoder \
             would silently turn into `null`"
        )),
        toml::Value::Datetime(datetime) => Some(format!(
            "{path} is a TOML datetime ({datetime}), which has no JSON form and which this \
             tool's own JSON encoder would silently turn into an object carrying the `toml` \
             crate's own private marker key"
        )),
        toml::Value::Array(items) => items.iter().enumerate().find_map(|(index, item)| {
            find_value_this_format_cannot_send(item, &format!("{path}[{index}]"))
        }),
        toml::Value::Table(table) => table.iter().find_map(|(key, item)| {
            find_value_this_format_cannot_send(item, &format!("{path}.{key}"))
        }),
        toml::Value::String(_)
        | toml::Value::Integer(_)
        | toml::Value::Float(_)
        | toml::Value::Boolean(_) => None,
    }
}

/// Converts a raw `method` name plus its own raw `params` table into an [`ApiCall`] - the one
/// place this conversion happens, shared by a `[[setup]]` table (`setup_call_from_raw`) and a
/// mid-scenario `Step::Call` (`step_from_raw`, through this same function) - `a-window-to-
/// work-in` task 09's own departure 5: the same refusal of a value this format cannot send
/// faithfully, by the same code, never a second copy for the step's own, differently-shaped
/// raw table.
///
/// # Errors
/// If any of `params`, at any depth, is a non-finite float or a TOML datetime
/// ([`find_value_this_format_cannot_send`]'s own doc) - the path and kind of the offending
/// value, never the scenario's own path or the call's own method (the caller already knows
/// both and adds them).
fn api_call_from_raw(method: String, params: toml::Table) -> Result<ApiCall, String> {
    for (key, value) in &params {
        if let Some(reason) = find_value_this_format_cannot_send(value, key) {
            return Err(reason);
        }
    }
    // Every remaining TOML value (string, integer, finite float, boolean, array, table of
    // any of these) converts to JSON unchanged - `serde_json::to_value` has no error path
    // for any of them - which is why this `.expect()`s rather than matching the `Result` a
    // second time the way `main.rs`'s own `call()` helper would for a real I/O boundary.
    let mut json_params = Map::new();
    for (key, value) in params {
        let json_value = serde_json::to_value(value).expect(
            "every TOML value that is not a non-finite float or a datetime converts to JSON \
             unchanged - just confirmed by find_value_this_format_cannot_send above",
        );
        json_params.insert(key, json_value);
    }
    Ok(ApiCall {
        method,
        params: json_params,
    })
}

/// Converts one parsed `[[setup]]` table into its [`ApiCall`] - a pure mapping with no
/// file or path involved, pulled out of [`Scenario::load`] the same way [`step_from_raw`] is,
/// so it has its own unit tests independent of reading a scenario file at all (`load`'s own
/// path- and method-carrying panic message stays in `load` itself).
///
/// # Errors
/// [`api_call_from_raw`]'s own doc.
fn setup_call_from_raw(raw: RawSetupCall) -> Result<ApiCall, String> {
    api_call_from_raw(raw.call, raw.params)
}

impl Scenario {
    /// Reads and parses `name`'s own `.toml` file under `crates/app/scenarios/`, relative to
    /// the workspace root (`root`, resolved by the caller from `CARGO_MANIFEST_DIR`).
    ///
    /// # Panics
    /// If the file cannot be read, does not parse as a scenario, does not give exactly
    /// one of a non-empty `program` and a `zshrc`,
    /// or names a `[[setup]]` call or a mid-scenario `Step::Call` whose own parameters, at any
    /// depth, hold a non-finite float or a TOML datetime ([`find_value_this_format_cannot_
    /// send`]'s own doc, shared by both through [`api_call_from_raw`]) - this is a capture
    /// tool a worker runs by hand (R3's own "nobody at it" never claims quiet failure), so
    /// failing loudly with the real reason is the honest behaviour, not a `Result` an exit
    /// path has to decide how to print.
    #[must_use]
    pub fn load(root: &Path, name: &str) -> Self {
        let path = root
            .join("crates/app/scenarios")
            .join(format!("{name}.toml"));
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("could not read scenario {path:?}: {error}"));
        let raw: RawFile = toml::from_str(&text)
            .unwrap_or_else(|error| panic!("could not parse scenario {path:?}: {error}"));
        let program = pane_program_from_raw(raw.program, raw.zshrc)
            .unwrap_or_else(|reason| panic!("scenario {path:?} {reason}"));
        check_themes(&program, &raw.themes)
            .unwrap_or_else(|reason| panic!("scenario {path:?} {reason}"));
        let interval_ms = raw.interval_ms.unwrap_or(DEFAULT_INTERVAL_MS);
        assert!(
            interval_ms > 0,
            "scenario {path:?}: interval_ms must be greater than zero"
        );
        assert!(
            !raw.step.is_empty(),
            "scenario {path:?} names no steps at all"
        );
        let setup: Vec<ApiCall> = raw
            .setup
            .into_iter()
            .map(|raw_call| {
                let method = raw_call.call.clone();
                setup_call_from_raw(raw_call).unwrap_or_else(|reason| {
                    panic!(
                        "scenario {path:?}: setup call {method:?} names a parameter this \
                         format cannot send unchanged: {reason}"
                    )
                })
            })
            .collect();
        let steps: Vec<Step> = raw
            .step
            .into_iter()
            .enumerate()
            .map(|(index, raw_step)| {
                step_from_raw(raw_step).unwrap_or_else(|reason| {
                    panic!(
                        "scenario {path:?}: step {index} names a parameter this format cannot \
                         send unchanged: {reason}"
                    )
                })
            })
            .collect();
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
        // `Confirm::NoOutput`'s own claim ("this step produces no pane output at all") is
        // checked at run time over the `Step::Wait` immediately following it (`Confirm`'s
        // own doc) - enforced here, at load time, so the sampler never has to guess whether
        // one exists or silently skip the check when it doesn't. `Step::Mouse` is task 10's
        // own addition to this check, not only `Step::Key`: a mouse gesture `mouse::decide`
        // answers "select" for sends nothing either (task 11's own job, not built yet), the
        // same `Confirm::NoOutput` shape a key with no mapped effect already has.
        for (index, step) in steps.iter().enumerate() {
            let no_output = matches!(
                step,
                Step::Key {
                    confirm: Confirm::NoOutput,
                    ..
                } | Step::Mouse {
                    confirm: Confirm::NoOutput,
                    ..
                }
            );
            if no_output {
                assert!(
                    matches!(steps.get(index + 1), Some(Step::Wait(_))),
                    "scenario {path:?}: step {index} is confirmed `no-output`, which needs a \
                     `Step::Wait` immediately after it to check that claim against - add one, \
                     or confirm this step `seq-advances` instead"
                );
            }
        }
        assert!(
            raw.stills || !raw.recording,
            "scenario {path:?}: `recording = true` writes pictures, which `stills = false` refuses"
        );
        Self {
            program,
            themes: raw.themes,
            interval: Duration::from_millis(interval_ms),
            setup,
            stills: raw.stills,
            recording: raw.recording,
            reduce_motion: raw.reduce_motion,
            increase_contrast: raw.increase_contrast,
            appearance: raw.appearance,
            steps,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        Appearance, Confirm, MouseAction, MouseAt, MouseButton, PaneProgram, RawFile, RawSetupCall,
        RawStep, SCROLL_AT, Step, TabShape, api_call_from_raw, check_themes, pane_program_from_raw,
        setup_call_from_raw, step_from_raw,
    };

    fn pane_program(text: &str) -> Result<PaneProgram, &'static str> {
        let raw: RawFile = toml::from_str(text).expect("a scenario");
        pane_program_from_raw(raw.program, raw.zshrc)
    }

    #[test]
    fn theme_files_need_a_throwaway_home_and_plain_names() {
        let themes = |name: &str| [(name.to_owned(), String::new())].into_iter().collect();
        let shell = PaneProgram::Zsh {
            zshrc: String::new(),
        };
        let command = PaneProgram::Command(vec!["sh".to_owned()]);
        assert!(check_themes(&shell, &themes("night")).is_ok());
        assert!(check_themes(&command, &std::collections::BTreeMap::new()).is_ok());
        assert!(check_themes(&command, &themes("night")).is_err());
        for name in ["../night", "a/night", "/night", "..", ""] {
            assert!(check_themes(&shell, &themes(name)).is_err(), "{name}");
        }
    }

    #[test]
    fn a_program_alone_is_a_command_pane() {
        let program = pane_program("program = [\"sh\", \"-c\"]\n").expect("one of the two");
        assert_eq!(program.argv(), ["sh", "-c"]);
        assert_eq!(program.reported(), "sh -c");
    }

    #[test]
    fn a_zshrc_alone_is_a_shell_pane_asked_for_with_no_program() {
        let program = pane_program("zshrc = \"\"\"\nPS1='> '\n\"\"\"\n").expect("one of the two");
        let zshrc = "PS1='> '\n".to_owned();
        assert_eq!(program, PaneProgram::Zsh { zshrc });
        assert!(program.argv().is_empty());
        assert_eq!(program.reported(), "shell");
    }

    #[test]
    fn a_program_and_a_zshrc_together_are_refused() {
        assert!(pane_program("program = [\"cat\"]\nzshrc = \"\"\n").is_err());
    }

    #[test]
    fn neither_a_program_nor_a_zshrc_is_refused() {
        assert!(pane_program("stills = false\n").is_err());
    }

    #[test]
    fn an_empty_program_is_refused() {
        assert!(pane_program("program = []\n").is_err());
    }

    /// `expect_shown_tab` alone, on a key and on a raw point each parse to their own step,
    /// and it is refused beside another confirmation.
    #[test]
    fn expect_shown_tab_parses_alone_on_a_key_and_on_a_point() {
        let parse = |text: &str| {
            toml::from_str::<RawStep>(text).map(|raw| step_from_raw(raw).expect("sendable"))
        };
        let tabs = "expect_shown_tab = { tabs = 2, shown = 1 }";
        assert!(matches!(parse(tabs), Ok(Step::ExpectShownTab(_))));
        assert!(matches!(
            parse(&format!("key = \"cmd-1\"\n{tabs}")),
            Ok(Step::KeyForShownTab { .. })
        ));
        assert!(matches!(
            parse(&format!("mouse = \"up\"\nx = 1.0\ny = 2.0\n{tabs}")),
            Ok(Step::MouseForShownTab { .. })
        ));
        assert!(parse(&format!("key = \"a\"\nconfirm = \"no-output\"\n{tabs}")).is_err());
    }

    /// The same for `expect_shown_session`, whose click may name the key pressed with it.
    #[test]
    fn expect_shown_session_parses_alone_on_a_key_and_on_a_point() {
        let parse = |text: &str| {
            toml::from_str::<RawStep>(text).map(|raw| step_from_raw(raw).expect("sendable"))
        };
        let sessions = "expect_shown_session = { sessions = 2, shown = 1 }";
        assert!(matches!(parse(sessions), Ok(Step::ExpectShownSession(_))));
        assert!(matches!(
            parse(&format!("key = \"cmd-ctrl-up\"\n{sessions}")),
            Ok(Step::KeyForShownSession { .. })
        ));
        let click = format!("mouse = \"up\"\nx = 1.0\ny = 2.0\n{sessions}");
        assert!(matches!(
            parse(&click),
            Ok(Step::MouseForShownSession { then_key: None, .. })
        ));
        assert!(matches!(
            parse(&format!("then_key = \"a\"\n{click}")),
            Ok(Step::MouseForShownSession { then_key: Some(key), .. }) if key == "a"
        ));
        assert!(parse(&format!("key = \"a\"\nconfirm = \"no-output\"\n{sessions}")).is_err());
    }

    /// The same for `expect_palette`, which is `false` for a closed one.
    #[test]
    fn expect_palette_parses_alone_on_a_key_and_on_a_point() {
        let parse = |text: &str| {
            let raw = toml::from_str::<RawStep>(text).map_err(|error| error.to_string());
            raw.and_then(step_from_raw)
        };
        let open = "expect_palette = { typed = \"a\", rows = 2 }";
        assert!(matches!(
            parse(open),
            Ok(Step::ExpectPalette(Some(shown))) if shown.typed == "a" && shown.rows == 2
        ));
        let closed = "expect_palette = false";
        assert!(matches!(parse(closed), Ok(Step::ExpectPalette(None))));
        assert!(parse("expect_palette = true").is_err());
        assert!(matches!(
            parse(&format!("key = \"escape\"\n{closed}")),
            Ok(Step::KeyForPalette { expected: None, .. })
        ));
        assert!(matches!(
            parse(&format!("mouse = \"up\"\nx = 1.0\ny = 2.0\n{open}")),
            Ok(Step::MouseForPalette {
                expected: Some(_),
                ..
            })
        ));
        assert!(parse(&format!("key = \"a\"\nconfirm = \"no-output\"\n{open}")).is_err());
    }

    #[test]
    fn expect_find_parses_alone_and_on_a_key() {
        let parse = |text: &str| {
            let raw = toml::from_str::<RawStep>(text).map_err(|error| error.to_string());
            raw.and_then(step_from_raw)
        };
        let open = "expect_find = { typed = \"a\", count = \"1 of 2\" }";
        assert!(matches!(
            parse(open),
            Ok(Step::ExpectFind(Some(shown))) if shown.typed == "a" && shown.count == "1 of 2"
        ));
        assert!(matches!(
            parse("key = \"escape\"\nexpect_find = false"),
            Ok(Step::KeyForFind { expected: None, .. })
        ));
        assert!(parse("expect_find = true").is_err());
        assert!(parse(&format!("key = \"a\"\nconfirm = \"no-output\"\n{open}")).is_err());
    }

    /// A `[[setup]]` table naming `call` plus its own flat parameters parses, through
    /// [`RawSetupCall`] and [`setup_call_from_raw`], to the right [`super::ApiCall`] -
    /// `method` from `call`, every other key carried into `params` unchanged, and `call`
    /// itself never leaking into `params` (`#[serde(flatten)]`'s own contract: the field it
    /// decorates excludes the struct's other, named fields).
    #[test]
    fn a_valid_setup_call_parses_to_the_right_setup_call() {
        let raw: RawSetupCall = toml::from_str(
            "call = \"pane.split\"\ntarget = \"$last_pane\"\ndirection = \"right\"\n",
        )
        .expect("a setup call naming `call` plus flat parameters");
        let call = setup_call_from_raw(raw).expect("ordinary string parameters should convert");
        assert_eq!(call.method, "pane.split");
        assert_eq!(call.params.get("target"), Some(&json!("$last_pane")));
        assert_eq!(call.params.get("direction"), Some(&json!("right")));
        assert!(
            !call.params.contains_key("call"),
            "`call` names this table's own method, not one of the method's own parameters, \
             so it must not leak into `params`"
        );
    }

    /// A `[[setup]]` table naming no `call` key at all is refused at parse time, not
    /// silently accepted as a no-op or as a call to an empty method name.
    #[test]
    fn setup_call_naming_no_call_key_is_refused() {
        let result: Result<RawSetupCall, _> = toml::from_str("target = \"$tab\"\n");
        assert!(
            result.is_err(),
            "a [[setup]] table naming no `call` key should be refused at load time, not \
             parsed to some default"
        );
    }

    /// A non-finite float anywhere in a setup call's own parameters is refused, naming the
    /// value's own key and kind - `serde_json::to_value` would otherwise silently turn it
    /// into `null`, never what the scenario's own file said
    /// (`find_value_this_format_cannot_send`'s own doc).
    #[test]
    fn setup_call_param_with_a_non_finite_float_is_refused() {
        let raw: RawSetupCall = toml::from_str("call = \"pane.split\"\nvalue = nan\n")
            .expect("parses - the refusal happens in setup_call_from_raw, not here");
        let error = setup_call_from_raw(raw).expect_err("a non-finite float should be refused");
        assert!(
            error.contains("non-finite float"),
            "expected the refusal to name the value as a non-finite float, got: {error}"
        );
        assert!(
            error.contains("value"),
            "expected the refusal to name the parameter's own key, got: {error}"
        );
    }

    /// The other kind of value this format cannot send unchanged - a TOML datetime - is
    /// refused the same way, naming the value's own key and kind.
    #[test]
    fn setup_call_param_with_a_datetime_is_refused() {
        let raw: RawSetupCall =
            toml::from_str("call = \"pane.split\"\nwhen = 2020-01-01T00:00:00Z\n")
                .expect("parses - the refusal happens in setup_call_from_raw, not here");
        let error = setup_call_from_raw(raw).expect_err("a datetime should be refused");
        assert!(
            error.contains("datetime"),
            "expected the refusal to name the value as a datetime, got: {error}"
        );
        assert!(
            error.contains("when"),
            "expected the refusal to name the parameter's own key, got: {error}"
        );
    }

    /// The walk reaches a non-finite float nested inside an array inside a table, not only
    /// one named directly at a call's own top level - and names its own path, not just
    /// "somewhere".
    #[test]
    fn setup_call_param_with_an_infinity_nested_in_an_array_in_a_table_is_refused() {
        let raw: RawSetupCall =
            toml::from_str("call = \"pane.split\"\n[outer]\nvalues = [1, inf]\n")
                .expect("parses - the refusal happens in setup_call_from_raw, not here");
        let error = setup_call_from_raw(raw).expect_err("a nested infinity should be refused");
        assert!(
            error.contains("outer.values[1]"),
            "expected the refusal to name the value's own path, got: {error}"
        );
    }

    /// Every ordinary TOML value - a string, an integer, a finite float, a boolean, an array
    /// of strings, a nested table - arrives in `params` as the equivalent JSON value,
    /// unchanged, never refused.
    #[test]
    fn setup_call_with_ordinary_params_arrives_at_the_call_helper_unchanged() {
        let raw: RawSetupCall = toml::from_str(
            "call = \"pane.split\"\n\
             name = \"right\"\n\
             count = 2\n\
             ratio = 0.5\n\
             enabled = true\n\
             names = [\"a\", \"b\"]\n\
             [nested]\n\
             x = 1\n",
        )
        .expect("an ordinary setup call");
        let call = setup_call_from_raw(raw).expect("ordinary values should convert");
        assert_eq!(call.params.get("name"), Some(&json!("right")));
        assert_eq!(call.params.get("count"), Some(&json!(2)));
        assert_eq!(call.params.get("ratio"), Some(&json!(0.5)));
        assert_eq!(call.params.get("enabled"), Some(&json!(true)));
        assert_eq!(call.params.get("names"), Some(&json!(["a", "b"])));
        assert_eq!(call.params.get("nested"), Some(&json!({"x": 1})));
    }

    // What a 64-bit TOML integer at its own signed boundary (`i64::MIN`, `i64::MAX`) does is
    // stated in the task's own text and confirmed on this task's own pull request (pull
    // request 246's amendment, point 2), not tested here: `serde_json::to_value` carries any
    // `i64` through as the same integer with no loss, so neither extreme is refused - this
    // has no refusal to prove, so it gets no negative control either.

    /// `focus = true` parses, through [`RawStep`] and [`step_from_raw`], to the right
    /// [`Step::Focus`] value - no file involved (task 09's own "Done when").
    #[test]
    fn focus_true_parses_to_the_right_step() {
        let raw: RawStep = toml::from_str("focus = true").expect("a bare `focus = true` step");
        assert!(matches!(step_from_raw(raw).unwrap(), Step::Focus(true)));
    }

    /// The other direction of the same pair (R6's own "a branch... has its own test",
    /// carried over by `.claude/rules/testing.md`): `focus = false` parses to the opposite
    /// value, not merely to *some* [`Step::Focus`].
    #[test]
    fn focus_false_parses_to_the_right_step() {
        let raw: RawStep = toml::from_str("focus = false").expect("a bare `focus = false` step");
        assert!(matches!(step_from_raw(raw).unwrap(), Step::Focus(false)));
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

    #[test]
    fn a_key_with_expect_tab_parses_to_a_key_confirmed_by_the_tab() {
        let raw: RawStep =
            toml::from_str("key = \"cmd-d\"\nexpect_tab = { panes = 3, current = 2 }\n")
                .expect("a key step naming `expect_tab`");
        let Step::KeyForTab { key, expected } = step_from_raw(raw).unwrap() else {
            panic!("expected Step::KeyForTab, got something else");
        };
        assert_eq!(key, "cmd-d");
        assert_eq!(
            expected,
            TabShape {
                panes: 3,
                current: 2,
                share: None
            }
        );
    }

    /// The two say how the same key is confirmed, so a step naming both means nothing.
    #[test]
    fn a_key_with_both_expect_tab_and_confirm_is_refused() {
        let result: Result<RawStep, _> = toml::from_str(
            "key = \"cmd-d\"\nexpect_tab = { panes = 2, current = 2 }\nconfirm = \"no-output\"\n",
        );
        assert!(result.is_err());
    }

    #[test]
    fn a_key_alone_is_still_confirmed_by_pane_output() {
        let raw: RawStep = toml::from_str("key = \"left\"\n").expect("a bare key step");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::Key {
                confirm: Confirm::SeqAdvances,
                ..
            }
        ));
    }

    #[test]
    fn a_recording_is_written_only_when_the_file_asks() {
        let plain: RawFile = toml::from_str("program = [\"cat\"]\n").expect("a scenario");
        assert!(!plain.recording);
        let asked: RawFile =
            toml::from_str("program = [\"cat\"]\nrecording = true\n").expect("a scenario");
        assert!(asked.recording);
    }

    #[test]
    fn stills_are_written_unless_the_file_says_not() {
        let silent: RawFile = toml::from_str("program = [\"cat\"]\n").expect("a scenario");
        assert!(silent.stills);
        let refused: RawFile =
            toml::from_str("program = [\"cat\"]\nstills = false\n").expect("a scenario");
        assert!(!refused.stills);
    }

    fn appearance(text: &str) -> Result<Appearance, toml::de::Error> {
        toml::from_str(text).map(|raw: RawFile| raw.appearance)
    }

    #[test]
    fn a_scenario_may_ask_for_dark() {
        assert_eq!(appearance("appearance = \"dark\"\n"), Ok(Appearance::Dark));
    }

    #[test]
    fn a_scenario_may_ask_for_light() {
        assert_eq!(
            appearance("appearance = \"light\"\n"),
            Ok(Appearance::Light)
        );
    }

    #[test]
    fn a_scenario_that_names_no_appearance_is_light() {
        assert_eq!(appearance("program = [\"cat\"]\n"), Ok(Appearance::Light));
    }

    #[test]
    fn an_unknown_appearance_is_refused() {
        assert!(appearance("appearance = \"dusk\"\n").is_err());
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
    /// already proves for their own variant. `report` defaults to `false` - task 10's own
    /// property protecting every scenario written before this task (`Step::Scroll`'s own
    /// doc): a bare `scroll = N`, with nothing said about `report`, must keep meaning
    /// exactly what it always has, or `scrollback.toml` would start waiting on pane output
    /// that never arrives until it times out.
    #[test]
    fn scroll_positive_parses_to_the_right_step() {
        let raw: RawStep = toml::from_str("scroll = 5").expect("a bare `scroll = 5` step");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::Scroll {
                lines: 5,
                at: SCROLL_AT,
                report: false,
                shift: false,
            }
        ));
    }

    /// The other direction of the same pair (R6's own "a branch... has its own test"):
    /// `scroll = -3` parses to the opposite sign, not merely to *some* [`Step::Scroll`] -
    /// `report`/`shift` still default to `false`.
    #[test]
    fn scroll_negative_parses_to_the_right_step() {
        let raw: RawStep = toml::from_str("scroll = -3").expect("a bare `scroll = -3` step");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::Scroll {
                lines: -3,
                at: SCROLL_AT,
                report: false,
                shift: false,
            }
        ));
    }

    /// `report = true` alongside `scroll` parses to the opposite of the default above - task
    /// 10's own new case, a wheel tick expected to send the pane program bytes rather than
    /// move steg's own scrollback.
    #[test]
    fn scroll_with_report_true_parses_to_the_right_step() {
        let raw: RawStep =
            toml::from_str("scroll = 2\nreport = true\n").expect("scroll with report = true");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::Scroll {
                lines: 2,
                at: SCROLL_AT,
                report: true,
                shift: false,
            }
        ));
    }

    /// `shift = true` alongside `scroll` parses to its own opposite - task 10's own other
    /// new case, Shift overriding an active mouse mode back to a plain scroll.
    #[test]
    fn scroll_with_shift_true_parses_to_the_right_step() {
        let raw: RawStep =
            toml::from_str("scroll = 2\nshift = true\n").expect("scroll with shift = true");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::Scroll {
                lines: 2,
                at: SCROLL_AT,
                report: false,
                shift: true,
            }
        ));
    }

    #[test]
    fn scroll_at_a_point_parses_to_the_right_step() {
        let raw: RawStep =
            toml::from_str("scroll = 2\nx = 700.0\ny = 150.0\n").expect("scroll at a point");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::Scroll {
                lines: 2,
                at: (700.0, 150.0),
                report: false,
                shift: false,
            }
        ));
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
        assert!(matches!(step_from_raw(raw).unwrap(), Step::PaneInput(text) if text == "hi"));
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

    /// `mouse = "down"` with `column`/`row` parses to the right [`Step::Mouse`] value -
    /// task 10's own addition. `button` defaults to `Left` and `shift` to `false`, neither
    /// named here, the same "almost every step leaves this out" shape `confirm` already
    /// has on [`Step::Key`].
    #[test]
    fn mouse_down_parses_to_the_right_step() {
        let raw: RawStep = toml::from_str("mouse = \"down\"\ncolumn = 5\nrow = 3\n")
            .expect("a bare mouse-down step with column/row");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::Mouse {
                action: MouseAction::Down,
                at: MouseAt::Cell { column: 5, row: 3 },
                button: MouseButton::Left,
                shift: false,
                confirm: Confirm::SeqAdvances,
            }
        ));
    }

    /// `mouse = "up"` parses to the opposite action - R6's own "a branch... has its own
    /// test", the same pair `focus`/`scroll` above already prove for their own variant.
    #[test]
    fn mouse_up_parses_to_the_right_step() {
        let raw: RawStep = toml::from_str("mouse = \"up\"\ncolumn = 1\nrow = 1\n")
            .expect("a bare mouse-up step with column/row");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::Mouse {
                action: MouseAction::Up,
                ..
            }
        ));
    }

    /// `mouse = "move"` parses to the third action - a drag, the one `Step::Mouse`'s own
    /// doc names as the only kind of move this harness simulates.
    #[test]
    fn mouse_move_parses_to_the_right_step() {
        let raw: RawStep = toml::from_str("mouse = \"move\"\ncolumn = 1\nrow = 1\n")
            .expect("a bare mouse-move step with column/row");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::Mouse {
                action: MouseAction::Move,
                ..
            }
        ));
    }

    /// Every optional field named explicitly - `button = "right"`, `shift = true`,
    /// `confirm = "no-output"` - all parse to their own non-default value, not merely to
    /// *some* `Step::Mouse`.
    #[test]
    fn mouse_steps_own_optional_fields_all_parse_to_their_named_value() {
        let raw: RawStep = toml::from_str(
            "mouse = \"down\"\ncolumn = 7\nrow = 2\nbutton = \"right\"\nshift = true\n\
             confirm = \"no-output\"\n",
        )
        .expect("a mouse step naming every optional field");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::Mouse {
                action: MouseAction::Down,
                at: MouseAt::Cell { column: 7, row: 2 },
                button: MouseButton::Right,
                shift: true,
                confirm: Confirm::NoOutput,
            }
        ));
    }

    /// A `[[step]]` naming `mouse` alongside another variant's own field is refused -
    /// confirmed directly for this specific new variant, the same as `scroll`'s and
    /// `pane_input`'s own malformed cases above.
    #[test]
    fn step_naming_mouse_and_another_field_is_refused() {
        let result: Result<RawStep, _> =
            toml::from_str("mouse = \"down\"\ncolumn = 1\nrow = 1\nfocus = true\n");
        assert!(
            result.is_err(),
            "a step naming mouse alongside another variant's own field should be refused, \
             not silently parsed as one of them with the other field ignored"
        );
    }

    // --- `a-window-to-work-in` task 15's own addition (R15): `mouse` with `x`/`y` -----------

    /// `mouse = "down"` with `x`/`y` parses to the right [`Step::Mouse`] value, with
    /// [`MouseAt::Point`] rather than [`MouseAt::Cell`] - the discriminator this whole
    /// addition rests on, confirmed directly rather than assumed from the cell form above
    /// already working (`RawStep`'s own doc on why this needed its own probe).
    #[test]
    fn mouse_point_down_parses_to_the_right_step() {
        let raw: RawStep = toml::from_str("mouse = \"down\"\nx = 450.0\ny = 300.0\n")
            .expect("a bare mouse-point-down step with x/y");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::Mouse {
                action: MouseAction::Down,
                at: MouseAt::Point { x, y },
                button: MouseButton::Left,
                shift: false,
                confirm: Confirm::SeqAdvances,
            } if x == 450.0 && y == 300.0
        ));
    }

    /// The existing grid-cell form keeps parsing to [`MouseAt::Cell`] exactly as it always
    /// has - a regression guard for every scenario written before this task, run beside the
    /// point form's own new test above rather than only trusted from the shared `Mouse`
    /// variant being otherwise untouched.
    #[test]
    fn mouse_cell_down_still_parses_to_the_cell_form() {
        let raw: RawStep = toml::from_str("mouse = \"down\"\ncolumn = 5\nrow = 3\n")
            .expect("a bare mouse-cell-down step with column/row");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::Mouse {
                at: MouseAt::Cell { column: 5, row: 3 },
                ..
            }
        ));
    }

    /// `mouse = "up"` with `x`/`y` parses to the opposite action - R6's own "a branch... has
    /// its own test", the same pair the cell form's own `mouse_up_parses_to_the_right_step`
    /// already proves for its own variant.
    #[test]
    fn mouse_point_up_parses_to_the_right_step() {
        let raw: RawStep = toml::from_str("mouse = \"up\"\nx = 1.0\ny = 1.0\n")
            .expect("a bare mouse-point-up step with x/y");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::Mouse {
                action: MouseAction::Up,
                at: MouseAt::Point { .. },
                ..
            }
        ));
    }

    /// `mouse = "move"` with `x`/`y` parses to the third action - the point form's own drag.
    #[test]
    fn mouse_point_move_parses_to_the_right_step() {
        let raw: RawStep = toml::from_str("mouse = \"move\"\nx = 1.0\ny = 1.0\n")
            .expect("a bare mouse-point-move step with x/y");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::Mouse {
                action: MouseAction::Move,
                at: MouseAt::Point { .. },
                ..
            }
        ));
    }

    /// Every optional field named explicitly on the point form - `button = "right"`,
    /// `shift = true`, `confirm = "no-output"` - all parse to their own non-default value,
    /// the same pair of properties the cell form's own equivalent test already proves.
    #[test]
    fn mouse_point_steps_own_optional_fields_all_parse_to_their_named_value() {
        let raw: RawStep = toml::from_str(
            "mouse = \"down\"\nx = 7.0\ny = 2.0\nbutton = \"right\"\nshift = true\n\
             confirm = \"no-output\"\n",
        )
        .expect("a mouse-point step naming every optional field");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::Mouse {
                action: MouseAction::Down,
                at: MouseAt::Point { x, y },
                button: MouseButton::Right,
                shift: true,
                confirm: Confirm::NoOutput,
            } if x == 7.0 && y == 2.0
        ));
    }

    /// A `[[step]]` naming `mouse` with `x`/`y` alongside another variant's own field (never
    /// `column`/`row` - that pairing is its own, separate refusal below) is refused - the
    /// point form's own version of `step_naming_mouse_and_another_field_is_refused`.
    #[test]
    fn step_naming_mouse_point_and_another_field_is_refused() {
        let result: Result<RawStep, _> =
            toml::from_str("mouse = \"down\"\nx = 1.0\ny = 1.0\nfocus = true\n");
        assert!(
            result.is_err(),
            "a step naming mouse/x/y alongside another variant's own field should be \
             refused, not silently parsed as one of them with the other field ignored"
        );
    }

    /// A point step naming `expect_tab` is confirmed by the tab, not by pane output.
    #[test]
    fn a_mouse_point_with_expect_tab_parses_to_a_gesture_confirmed_by_the_tab() {
        let raw: RawStep = toml::from_str(
            "mouse = \"down\"\nx = 460.0\ny = 300.0\nexpect_tab = { panes = 2, current = 2 }\n",
        )
        .expect("a mouse-point step naming `expect_tab`");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::MouseForTab {
                action: MouseAction::Down,
                button: MouseButton::Left,
                shift: false,
                expected: TabShape {
                    panes: 2,
                    current: 2,
                    share: None
                },
                ..
            }
        ));
    }

    /// The two say how the same gesture is confirmed, and `expect_tab` belongs to the point
    /// form alone.
    #[test]
    fn a_mouse_step_with_a_misplaced_expect_tab_is_refused() {
        for text in [
            "mouse = \"down\"\nx = 1.0\ny = 1.0\nconfirm = \"no-output\"\n\
             expect_tab = { panes = 2, current = 2 }\n",
            "mouse = \"down\"\ncolumn = 1\nrow = 1\nexpect_tab = { panes = 2, current = 2 }\n",
        ] {
            let result: Result<RawStep, _> = toml::from_str(text);
            assert!(result.is_err(), "{text:?} should be refused");
        }
    }

    /// A `[[step]]` naming both address forms at once - `column`/`row` *and* `x`/`y` - is
    /// refused rather than silently resolved to one of them: `deny_unknown_fields` applies
    /// to each variant in turn (`RawStep`'s own doc), so the cell variant sees `x`/`y` as
    /// unknown and the point variant sees `column`/`row` as unknown, and neither accepts
    /// the table - confirmed directly, the exact case the task's own design (`MouseAt` as
    /// one enum, never two optional pairs on one struct) exists to make unrepresentable.
    #[test]
    fn step_naming_both_cell_and_point_fields_is_refused() {
        let result: Result<RawStep, _> =
            toml::from_str("mouse = \"down\"\ncolumn = 1\nrow = 1\nx = 1.0\ny = 1.0\n");
        assert!(
            result.is_err(),
            "a step naming column/row together with x/y should be refused, not silently \
             resolved to one address form with the other ignored"
        );
    }

    /// A `[[step]]` naming `mouse` with neither address form - no `column`/`row` and no
    /// `x`/`y` - is refused: both existing mouse variants require their own pair, so a bare
    /// `mouse = "down"` matches neither.
    #[test]
    fn step_naming_mouse_with_neither_address_form_is_refused() {
        let result: Result<RawStep, _> = toml::from_str("mouse = \"down\"\n");
        assert!(
            result.is_err(),
            "a step naming mouse with neither column/row nor x/y should be refused, not \
             parsed to some default point or cell"
        );
    }

    // --- `a-window-to-work-in` task 09's own addition: `Step::Call`/`Step::ExpectPaneCount` -----

    /// `call = "pane.split"` with a nested `[params]` table parses, through [`RawStep`] and
    /// [`step_from_raw`], to the right [`Step::Call`] - the nested-table shape
    /// [`RawStep`]'s own doc on `Call` explains (never the flat shape a `[[setup]]` table
    /// uses, which this exact enum's own `deny_unknown_fields` cannot carry - this task's own
    /// pull request has the probe that found this empirically, not assumed).
    #[test]
    fn call_with_a_nested_params_table_parses_to_the_right_step() {
        let raw: RawStep = toml::from_str(
            "call = \"pane.split\"\n[params]\ntarget = \"$last_pane\"\ndirection = \"right\"\n",
        )
        .expect("a call step naming `call` plus a nested `[params]` table");
        let step = step_from_raw(raw).expect("ordinary string parameters should convert");
        let Step::Call(call) = step else {
            panic!("expected Step::Call, got something else");
        };
        assert_eq!(call.method, "pane.split");
        assert_eq!(call.params.get("target"), Some(&json!("$last_pane")));
        assert_eq!(call.params.get("direction"), Some(&json!("right")));
    }

    /// `call = "..."` with no `[params]` table at all still parses - a method taking no
    /// parameters (or none a scenario needs to name) is not forced to write an empty table.
    #[test]
    fn call_with_no_params_table_still_parses() {
        let raw: RawStep =
            toml::from_str("call = \"tab.new\"\n").expect("a call step naming no params at all");
        let step = step_from_raw(raw).expect("no params at all should still convert");
        let Step::Call(call) = step else {
            panic!("expected Step::Call, got something else");
        };
        assert_eq!(call.method, "tab.new");
        assert!(call.params.is_empty());
    }

    /// A non-finite float in a mid-scenario call's own `[params]` table is refused the same
    /// way a `[[setup]]` call's own is (`a-window-to-work-in` task 09's own departure 5: the
    /// same refusal, by the same code, never a copy) - confirmed directly against
    /// [`step_from_raw`]'s own error path, not only against [`setup_call_from_raw`]'s.
    #[test]
    fn call_param_with_a_non_finite_float_is_refused() {
        let raw: RawStep = toml::from_str("call = \"pane.split\"\n[params]\nvalue = nan\n")
            .expect("parses - the refusal happens in step_from_raw, not here");
        let error = step_from_raw(raw).expect_err("a non-finite float should be refused");
        assert!(
            error.contains("non-finite float"),
            "expected the refusal to name the value as a non-finite float, got: {error}"
        );
        assert!(
            error.contains("value"),
            "expected the refusal to name the parameter's own key, got: {error}"
        );
    }

    /// The other kind of value this format cannot send unchanged - a TOML datetime - is
    /// refused through `Step::Call`'s own path too, naming the value's own key and kind -
    /// `api_call_from_raw` is the one function both paths share, exercised here directly
    /// rather than only through `step_from_raw`, to show the sharing itself, not only its
    /// effect.
    #[test]
    fn call_param_with_a_datetime_is_refused_through_the_shared_function() {
        let mut params = toml::Table::new();
        params.insert(
            "when".to_string(),
            toml::Value::Datetime("2020-01-01T00:00:00Z".parse().expect("a valid datetime")),
        );
        let error = api_call_from_raw("pane.split".to_string(), params)
            .expect_err("a datetime should be refused");
        assert!(
            error.contains("datetime"),
            "expected the refusal to name the value as a datetime, got: {error}"
        );
        assert!(
            error.contains("when"),
            "expected the refusal to name the parameter's own key, got: {error}"
        );
    }

    /// A `[[step]]` naming `call` alongside another variant's own field is refused -
    /// confirmed directly for this specific new variant, the same as every other one above.
    #[test]
    fn step_naming_call_and_another_field_is_refused() {
        let result: Result<RawStep, _> = toml::from_str("call = \"pane.split\"\nfocus = true\n");
        assert!(
            result.is_err(),
            "a step naming call alongside another variant's own field should be refused, not \
             silently parsed as one of them with the other field ignored"
        );
    }

    /// `expect_pane_count = 2` parses to the right [`Step::ExpectPaneCount`] value - the same
    /// bare-field shape `wait_ms`/`scroll` already have.
    #[test]
    fn expect_pane_count_parses_to_the_right_step() {
        let raw: RawStep =
            toml::from_str("expect_pane_count = 2\n").expect("a bare `expect_pane_count` step");
        assert!(matches!(
            step_from_raw(raw).unwrap(),
            Step::ExpectPaneCount(2)
        ));
    }

    /// A `[[step]]` naming `expect_pane_count` alongside another variant's own field is
    /// refused - confirmed directly for this specific new variant, the same as every other
    /// one above.
    #[test]
    fn step_naming_expect_pane_count_and_another_field_is_refused() {
        let result: Result<RawStep, _> = toml::from_str("expect_pane_count = 2\nfocus = true\n");
        assert!(
            result.is_err(),
            "a step naming expect_pane_count alongside another variant's own field should be \
             refused, not silently parsed as one of them with the other field ignored"
        );
    }
}
