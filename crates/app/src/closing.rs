//! Closing a pane or a tab that has a program running, or ending a session, and what is decided
//! about it without a window: what the question says, and whether the close is then sent with
//! force (R37, R38).
//!
//! The design: `States.dc.html`, "Closing something that is still running", and `App.dc.html`
//! (`app.pal.step === 'close'`, and `'end'` for a session). Which panes are running is the
//! server's knowledge, read after it has refused the close, or for a session while it is already
//! asked about. What it does not say is never claimed: from an older server a pane may be neither
//! known to be running nor known not to be.

use std::collections::{HashMap, HashSet, VecDeque};

use steg_sdk::{
    ApiError, ErrorCode, PaneId, PaneRecord, SessionId, Status, TabId, TabRecord, TreeEvent,
};

use crate::caption::on_one_line;
use crate::client::CallTag;
use crate::palette::Question;

/// What a pane's program is called when it is its login shell (`PaneRecord::program`).
const SHELL: &str = "shell";

/// The titles a login shell has when it is all there is to name: an older server's word, and the
/// names of the usual shells. The server does not say whether a title is the shell's own, so
/// with a shell not listed here the question names it.
const SHELL_TITLES: [&str; 10] = [
    SHELL, "bash", "csh", "dash", "fish", "ksh", "nu", "sh", "tcsh", "zsh",
];

/// `PaneRecord::program_status` of a program that has not ended.
const RUNNING: &str = "running";

/// The most of a title the question says. A program can set one as long as it likes, and the
/// names must not push the answers out of the box.
const LONGEST_NAME: usize = 60;

/// What is to be closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    Session(SessionId),
    Tab {
        session: SessionId,
        tab: TabId,
    },
    Pane {
        session: SessionId,
        tab: TabId,
        pane: PaneId,
    },
}

impl Target {
    /// Whether `event` says that it has gone.
    pub(crate) fn is_closed_by(self, event: &TreeEvent) -> bool {
        let (session, tab, pane) = match self {
            Self::Session(session) => (session, None, None),
            Self::Tab { session, tab } => (session, Some(tab), None),
            Self::Pane { session, tab, pane } => (session, Some(tab), Some(pane)),
        };
        matches!(event, TreeEvent::PaneClosed { id } if Some(*id) == pane)
            || matches!(event, TreeEvent::TabClosed { id } if Some(*id) == tab)
            || matches!(event, TreeEvent::SessionClosed { id } if *id == session)
    }
}

/// A close someone asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Closing {
    pub(crate) target: Target,
    /// What the window called it when it was asked for.
    pub(crate) name: String,
}

impl Closing {
    /// What the question is about: "Close tab: tests".
    pub(crate) fn title(&self) -> String {
        let what = match self.target {
            Target::Session(_) => "End session",
            Target::Tab { .. } => "Close tab",
            Target::Pane { .. } => "Close pane",
        };
        let name = one_line(&self.name);
        if name.is_empty() {
            what.to_owned()
        } else {
            format!("{what}: {name}")
        }
    }

    /// The answer that closes nothing.
    pub(crate) fn keep(&self) -> &'static str {
        match self.target {
            Target::Session(_) => "Keep the session",
            Target::Tab { .. } | Target::Pane { .. } => "Keep it running",
        }
    }

    /// The answer that closes it.
    pub(crate) fn close(&self) -> &'static str {
        match self.target {
            Target::Session(_) => "End it",
            Target::Tab { .. } | Target::Pane { .. } => "Close anyway",
        }
    }

    /// What Return does while [`Self::close`] is selected.
    pub(crate) fn verb(&self) -> &'static str {
        match self.target {
            Target::Session(_) => "end",
            Target::Tab { .. } | Target::Pane { .. } => "close",
        }
    }

    /// What is running in a tab or a pane by `reading`, the answer to `pane.list` for the tab.
    /// `None` when it has gone, and there is nothing left to ask about.
    pub(crate) fn running(&self, reading: &Result<serde_json::Value, ApiError>) -> Option<Running> {
        let panes = match reading {
            Ok(value) => serde_json::from_value::<Vec<PaneRecord>>(value.clone()).ok(),
            Err(error) if error.code == ErrorCode::NoSuchTarget => return None,
            Err(_) => None,
        };
        let Some(mut panes) = panes else {
            return Some(Running::unknown());
        };
        if let Target::Pane { pane, .. } = self.target {
            panes.retain(|record| record.id == pane);
            if panes.is_empty() {
                return None;
            }
        }
        Some(Running::of(&panes))
    }

    /// The question's footer.
    pub(crate) fn words(&self, running: &Running) -> String {
        let Running { names, may_be_more } = running;
        if let Target::Session(_) = self.target {
            return count(names.len(), *may_be_more);
        }
        match (names.as_slice(), may_be_more) {
            ([], false) => "Nothing is running in it now".to_owned(),
            ([], true) if matches!(self.target, Target::Pane { .. }) => {
                "A program is still running".to_owned()
            }
            ([], true) => "At least one program is still running".to_owned(),
            (names, may_be_more) => {
                let verb = if running.is_one() { "is" } else { "are" };
                let more = if *may_be_more {
                    ", and there may be more"
                } else {
                    ""
                };
                let named = names.join(", ");
                // What the window itself says starts the sentence; a program's title is as it is.
                let named = match named.strip_prefix(A_PROGRAM) {
                    Some(rest) if names[0] == A_PROGRAM => format!("A program{rest}"),
                    _ => named,
                };
                format!("{named} {verb} still running{more}")
            }
        }
    }
}

/// The footer for a session, in which `running` programs are known to be running.
fn count(running: usize, may_be_more: bool) -> String {
    let (programs, verb) = if running == 1 {
        ("program", "is")
    } else {
        ("programs", "are")
    };
    match (running, may_be_more) {
        (0, false) => "Nothing is running in it".to_owned(),
        (0, true) => "Programs may be running in it".to_owned(),
        (_, false) => format!("{running} {programs} {verb} still running"),
        (_, true) => format!("At least {running} {programs} {verb} still running"),
    }
}

/// What a running program with no title of its own is called.
const A_PROGRAM: &str = "a program";

/// What is running in something to be closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Running {
    /// The programs known to be running.
    names: Vec<String>,
    /// Whether there is a pane of which it is not known.
    may_be_more: bool,
}

impl Running {
    /// Before anything is read, or when it cannot be.
    fn unknown() -> Self {
        Self {
            names: Vec::new(),
            may_be_more: true,
        }
    }

    fn of(panes: &[PaneRecord]) -> Self {
        let running = |record: &&PaneRecord| is_running(record) == Some(true);
        Self {
            names: panes.iter().filter(running).map(name).collect(),
            may_be_more: panes.iter().any(|record| is_running(record).is_none()),
        }
    }

    fn is_one(&self) -> bool {
        self.names.len() == 1
    }

    /// Whether the close that was confirmed is sent with force: only when the question said that
    /// something is running, or may be.
    pub(crate) fn is_forced(&self) -> bool {
        !self.names.is_empty() || self.may_be_more
    }

    /// What closing it anyway does to what is running. Empty when nothing is.
    fn consequence(&self) -> String {
        if self.may_be_more {
            "ends everything in it".to_owned()
        } else if self.names.is_empty() {
            String::new()
        } else {
            format!("ends {}", self.names.join(", "))
        }
    }
}

/// What is known of something while it is asked about.
pub(crate) enum Found {
    /// A tab or a pane, which was read before the question.
    Read(Running),
    /// A session, which is read behind it.
    Session(Reading),
}

impl Found {
    pub(crate) fn running(&self) -> Running {
        match self {
            Self::Read(running) => running.clone(),
            Self::Session(reading) => reading.running(),
        }
    }

    /// What is beside the answer that closes it.
    pub(crate) fn consequence(&self) -> String {
        match self {
            Self::Read(running) => running.consequence(),
            Self::Session(reading) => match reading.tabs {
                None => String::new(),
                Some(1) => "closes 1 tab".to_owned(),
                Some(tabs) => format!("closes {tabs} tabs"),
            },
        }
    }
}

/// The reading of a session's tabs and of each one's panes. Until all of it is in, and for good
/// once a part has failed, nothing is claimed of what is running.
pub(crate) struct Reading {
    to_ask: VecDeque<Question>,
    asked: HashMap<CallTag, Question>,
    /// How many tabs it has, once read.
    tabs: Option<usize>,
    panes: Vec<PaneRecord>,
    has_failed: bool,
}

impl Reading {
    pub(crate) fn new(session: SessionId) -> Self {
        Self {
            to_ask: VecDeque::from([Question::Tabs(session)]),
            asked: HashMap::new(),
            tabs: None,
            panes: Vec::new(),
            has_failed: false,
        }
    }

    /// How many questions are not answered yet.
    pub(crate) fn unanswered(&self) -> usize {
        self.asked.len()
    }

    pub(crate) fn next_question(&mut self) -> Option<Question> {
        self.to_ask.pop_front()
    }

    pub(crate) fn asked(&mut self, tag: CallTag, question: Question) {
        self.asked.insert(tag, question);
    }

    /// Takes the answer to the call `tag`, if it is one of its own.
    pub(crate) fn answered(
        &mut self,
        tag: CallTag,
        result: &Result<serde_json::Value, ApiError>,
    ) -> bool {
        let Some(question) = self.asked.remove(&tag) else {
            return false;
        };
        let value = result.as_ref().ok().cloned();
        let is_read = match question {
            Question::Tabs(session) => value
                .and_then(|value| serde_json::from_value::<Vec<TabRecord>>(value).ok())
                .map(|tabs| {
                    self.tabs = Some(tabs.len());
                    let panes = tabs.iter().map(|tab| Question::Panes(session, tab.id));
                    self.to_ask.extend(panes);
                }),
            Question::Panes(..) => value
                .and_then(|value| serde_json::from_value::<Vec<PaneRecord>>(value).ok())
                .map(|panes| self.panes.extend(panes)),
        };
        self.has_failed |= is_read.is_none();
        true
    }

    /// Whether nothing more will be read.
    pub(crate) fn is_over(&self) -> bool {
        self.to_ask.is_empty() && self.asked.is_empty()
    }

    fn running(&self) -> Running {
        if !self.is_over() || self.has_failed {
            return Running::unknown();
        }
        // A pane moved to another tab between two answers is in both.
        let mut seen = HashSet::new();
        let panes = self.panes.iter().filter(|record| seen.insert(record.id));
        Running::of(&panes.cloned().collect::<Vec<_>>())
    }
}

/// Whether closing the pane of `record` would end something, or `None` if that is not known. An
/// older server does not say, and then a shell is known to be busy only by its status: with no
/// marks it has none.
fn is_running(record: &PaneRecord) -> Option<bool> {
    if record.blocks_close.is_some() {
        return record.blocks_close;
    }
    if record.exit_code.is_some() {
        return Some(false);
    }
    if record.status == Some(Status::Running) {
        return Some(true);
    }
    (record.program != SHELL).then(|| record.program_status.as_deref() == Some(RUNNING))
}

/// What the program running in the pane of `record` is called.
fn name(record: &PaneRecord) -> String {
    let title = one_line(record.title.as_deref().unwrap_or_default());
    let is_the_shells = record.program == SHELL && SHELL_TITLES.contains(&title.as_str());
    if title.is_empty() || is_the_shells {
        A_PROGRAM.to_owned()
    } else {
        title
    }
}

/// `text`, which a program may have set, on one line and no longer than a name may be.
fn one_line(text: &str) -> String {
    let line = on_one_line(text);
    if line.chars().count() <= LONGEST_NAME {
        return line;
    }
    let kept: String = line.chars().take(LONGEST_NAME - 1).collect();
    format!("{}\u{2026}", kept.trim_end())
}

#[cfg(test)]
mod tests {
    use serde_json::to_value;

    use super::*;
    use crate::caption::tests::record;

    fn closing(pane: Option<u64>) -> Closing {
        let (session, tab) = (SessionId::from_raw(1), TabId::from_raw(1));
        Closing {
            target: match pane.map(PaneId::from_raw) {
                Some(pane) => Target::Pane { session, tab, pane },
                None => Target::Tab { session, tab },
            },
            name: "tests".to_owned(),
        }
    }

    fn ending() -> Closing {
        Closing {
            target: Target::Session(SessionId::from_raw(1)),
            name: "homelab".to_owned(),
        }
    }

    /// Answers the next question of `reading`.
    fn answer(reading: &mut Reading, result: &Result<serde_json::Value, ApiError>) {
        let question = reading.next_question().expect("a question");
        reading.asked(1, question);
        assert!(reading.answered(1, result));
    }

    /// The reading of a session with a tab for each of `tabs`, which has those panes.
    fn read(tabs: &[&[PaneRecord]]) -> Reading {
        let mut reading = Reading::new(SessionId::from_raw(1));
        let records: Vec<_> = (1..).zip(tabs).map(|(id, _)| tab_record(id)).collect();
        answer(&mut reading, &Ok(to_value(records).expect("tabs encode")));
        for panes in tabs {
            answer(&mut reading, &Ok(to_value(panes).expect("records encode")));
        }
        assert!(reading.is_over());
        reading
    }

    fn tab_record(id: u64) -> TabRecord {
        TabRecord {
            id: TabId::from_raw(id),
            label: None,
            title: None,
            position: 1,
            current_pane: PaneId::from_raw(id),
            layout: steg_sdk::Layout::Pane(PaneId::from_raw(id)),
            shown_status: None,
            zoomed: None,
        }
    }

    /// The same three as [`said`], for the end of a session.
    fn said_of(reading: Reading) -> (String, String, bool) {
        let found = Found::Session(reading);
        let running = found.running();
        (
            ending().words(&running),
            found.consequence(),
            running.is_forced(),
        )
    }

    /// A shell with `title` in front of it, or none. As a server says it: a shell with nothing
    /// in front is titled by its own program.
    fn shell(id: u64, title: Option<&str>, blocks_close: Option<bool>) -> PaneRecord {
        PaneRecord {
            title: Some(title.unwrap_or("zsh").to_owned()),
            program_status: Some(RUNNING.to_owned()),
            blocks_close,
            restored: None,
            scrollback_limit: None,
            ..record(id, SHELL)
        }
    }

    fn marked(record: PaneRecord) -> PaneRecord {
        PaneRecord {
            status: Some(Status::Running),
            ..record
        }
    }

    fn command(id: u64, program: &str, exit_code: Option<i32>, blocks: Option<bool>) -> PaneRecord {
        let status = if exit_code.is_none() {
            RUNNING
        } else {
            "ended"
        };
        PaneRecord {
            title: Some(program.to_owned()),
            program_status: Some(status.to_owned()),
            exit_code,
            blocks_close: blocks,
            restored: None,
            scrollback_limit: None,
            ..record(id, program)
        }
    }

    /// The footer, what is beside "Close anyway", and whether the close is then forced.
    fn said(closing: &Closing, panes: &[PaneRecord]) -> (String, String, bool) {
        let reading = Ok(to_value(panes).expect("records encode"));
        let running = closing.running(&reading).expect("it is still there");
        (
            closing.words(&running),
            running.consequence(),
            running.is_forced(),
        )
    }

    fn words(footer: &str, consequence: &str, is_forced: bool) -> (String, String, bool) {
        (footer.to_owned(), consequence.to_owned(), is_forced)
    }

    #[test]
    fn a_pane_says_what_is_running_in_it() {
        let yes = Some(true);
        let cases = [
            // A shell with marks, and one without.
            (marked(shell(1, Some("cargo test"), yes)), "cargo test"),
            (shell(1, Some("cargo test"), yes), "cargo test"),
            (command(1, "sleep 100", None, yes), "sleep 100"),
            (command(1, "zsh", None, yes), "zsh"),
        ];
        for (record, name) in cases {
            let footer = format!("{name} is still running");
            let expected = words(&footer, &format!("ends {name}"), true);
            assert_eq!(said(&closing(Some(1)), &[record]), expected);
        }
        let unnamed = words("A program is still running", "ends a program", true);
        // The last is what an older server calls every shell.
        for title in [None, Some(""), Some(SHELL)] {
            let record = shell(1, title, yes);
            assert_eq!(said(&closing(Some(1)), &[record]), unnamed);
        }
    }

    #[test]
    fn a_tab_names_each_running_program_and_no_idle_shell() {
        let panes = [
            marked(shell(1, Some("cargo test"), Some(true))),
            shell(2, None, Some(false)),
            shell(3, Some("vim"), Some(true)),
        ];
        let both = "cargo test, vim";
        assert_eq!(
            said(&closing(None), &panes),
            words(
                &format!("{both} are still running"),
                &format!("ends {both}"),
                true
            )
        );
        let one = words("cargo test is still running", "ends cargo test", true);
        assert_eq!(said(&closing(None), &panes[..2]), one);
        // A pane of it is asked about alone.
        assert_eq!(said(&closing(Some(1)), &panes), one);
    }

    #[test]
    fn when_all_has_ended_since_it_says_so_and_the_close_is_not_forced() {
        let nothing = words("Nothing is running in it now", "", false);
        let idle = [shell(1, None, Some(false)), shell(2, None, Some(false))];
        assert_eq!(said(&closing(None), &idle), nothing);
        assert_eq!(said(&closing(Some(2)), &idle), nothing);
        // The server's word is taken before the status, which may still say otherwise.
        let stale = marked(shell(1, Some("make"), Some(false)));
        assert_eq!(said(&closing(Some(1)), &[stale]), nothing);
        // An older server says it of a command by its own end.
        let ended = command(1, "make", Some(0), None);
        assert_eq!(said(&closing(Some(1)), &[ended]), nothing);
    }

    #[test]
    fn an_older_servers_silence_is_never_taken_for_nothing_running() {
        let everything = "ends everything in it";
        let marked_shell = marked(shell(1, Some("cargo test"), None));
        let unmarked = shell(2, Some("vim"), None);
        let running = command(3, "sleep 100", None, None);
        let pane =
            |id: u64, record: &PaneRecord| said(&closing(Some(id)), std::slice::from_ref(record));
        assert_eq!(
            pane(1, &marked_shell),
            words("cargo test is still running", "ends cargo test", true)
        );
        assert_eq!(
            pane(3, &running),
            words("sleep 100 is still running", "ends sleep 100", true)
        );
        let unknown = words("A program is still running", everything, true);
        assert_eq!(pane(2, &unmarked), unknown);
        // The last command failed, which does not say that nothing runs now.
        let failed = PaneRecord {
            status: Some(Status::Failed { exit_code: 1 }),
            ..unmarked.clone()
        };
        assert_eq!(pane(2, &failed), unknown);

        let more = "is still running, and there may be more";
        assert_eq!(
            said(&closing(None), &[marked_shell, unmarked.clone()]),
            words(&format!("cargo test {more}"), everything, true)
        );
        let least = "At least one program is still running";
        let idle = shell(4, None, None);
        assert_eq!(
            said(&closing(None), &[unmarked, idle]),
            words(least, everything, true)
        );
    }

    #[test]
    fn a_reading_that_fails_claims_nothing_and_one_of_what_has_gone_asks_nothing() {
        let failed = |code| Err(ApiError::new(code, ""));
        for (pane, footer) in [
            (None, "At least one program is still running"),
            (Some(1), "A program is still running"),
        ] {
            let closing = closing(pane);
            for reading in [failed(ErrorCode::BadRequest), Ok(serde_json::json!("what"))] {
                let running = closing.running(&reading).expect("it may be there");
                assert_eq!(closing.words(&running), footer);
                assert!(running.is_forced());
            }
            assert_eq!(closing.running(&failed(ErrorCode::NoSuchTarget)), None);
        }
        let others = to_value([shell(2, None, Some(true))]).expect("a record encodes");
        assert_eq!(closing(Some(1)).running(&Ok(others)), None);
    }

    #[test]
    fn a_title_is_said_on_one_line_and_not_all_of_a_long_one() {
        let long = "x".repeat(200);
        for (title, expected) in [
            ("make\nNothing", "make Nothing".to_owned()),
            (&*long, format!("{}\u{2026}", "x".repeat(59))),
        ] {
            let record = shell(1, Some(title), Some(true));
            let (footer, ..) = said(&closing(Some(1)), &[record]);
            assert_eq!(footer, format!("{expected} is still running"));
        }
    }

    #[test]
    fn the_title_says_what_is_to_be_closed() {
        assert_eq!(closing(None).title(), "Close tab: tests");
        assert_eq!(closing(Some(1)).title(), "Close pane: tests");
        let unread = Closing {
            name: String::new(),
            ..closing(Some(1))
        };
        assert_eq!(unread.title(), "Close pane");
        assert_eq!(ending().title(), "End session: homelab");
    }

    #[test]
    fn the_end_of_a_session_counts_what_is_running_in_all_its_tabs() {
        let yes = Some(true);
        let vim = shell(1, Some("vim"), yes);
        let make = marked(shell(2, Some("make"), yes));
        let idle = shell(3, None, Some(false));
        let ended = command(4, "make", Some(0), Some(false));
        let one = words("1 program is still running", "closes 1 tab", true);
        // Its only pane is a shell without marks that runs a program.
        let only = std::slice::from_ref(&vim);
        assert_eq!(said_of(read(&[only])), one);
        let two = words("2 programs are still running", "closes 2 tabs", true);
        let tabs = [
            &[vim.clone(), idle.clone()][..],
            std::slice::from_ref(&make),
        ];
        assert_eq!(said_of(read(&tabs)), two);
        // Moved from one tab to the other between the two answers.
        assert_eq!(said_of(read(&[&[make.clone(), vim.clone()], &[make]])), two);
        let nothing = words("Nothing is running in it", "closes 2 tabs", false);
        assert_eq!(said_of(read(&[&[idle], &[ended]])), nothing);
    }

    #[test]
    fn the_end_of_a_session_on_an_older_server_never_claims_that_nothing_is_running() {
        let make = marked(shell(1, Some("make"), None));
        let sleep = command(2, "sleep 100", None, None);
        let unmarked = shell(3, Some("vim"), None);
        let idle = shell(4, None, None);
        let ended = command(5, "make", Some(0), None);
        let said = |panes: &[PaneRecord]| said_of(read(&[panes]));
        let is = |footer| words(footer, "closes 1 tab", true);
        let may_be = is("Programs may be running in it");
        assert_eq!(said(std::slice::from_ref(&unmarked)), may_be);
        assert_eq!(said(&[idle.clone(), idle]), may_be);
        let known = [make, sleep, unmarked];
        let least = is("At least 1 program is still running");
        assert_eq!(said(&[known[0].clone(), known[2].clone()]), least);
        let least = is("At least 2 programs are still running");
        assert_eq!(said(&known), least);
        let both = is("2 programs are still running");
        assert_eq!(said(&known[..2]), both);
        let nothing = words("Nothing is running in it", "closes 1 tab", false);
        assert_eq!(said(&[ended]), nothing);
    }

    #[test]
    fn a_session_not_read_whole_may_have_programs_running() {
        let may_be = "Programs may be running in it";
        let start = || Reading::new(SessionId::from_raw(1));
        let tabs = Ok(to_value([tab_record(1), tab_record(2)]).expect("tabs encode"));
        let idle = Ok(to_value([shell(1, None, Some(false))]).expect("a record encodes"));
        let failures = [
            Err(ApiError::new(ErrorCode::NoSuchTarget, "")),
            Ok(serde_json::json!("what")),
        ];
        assert_eq!(said_of(start()), words(may_be, "", true));
        let mut some = start();
        answer(&mut some, &tabs);
        answer(&mut some, &idle);
        assert_eq!(said_of(some), words(may_be, "closes 2 tabs", true));
        for failure in failures {
            let mut none = start();
            answer(&mut none, &failure);
            assert!(none.is_over());
            assert_eq!(said_of(none), words(may_be, "", true));
            let mut part = start();
            for result in [&tabs, &failure, &idle] {
                answer(&mut part, result);
            }
            assert!(part.is_over());
            assert_eq!(said_of(part), words(may_be, "closes 2 tabs", true));
        }
    }

    #[test]
    fn it_has_gone_when_it_or_what_it_is_in_is_closed() {
        let events = |id| {
            [
                TreeEvent::PaneClosed {
                    id: PaneId::from_raw(id),
                },
                TreeEvent::TabClosed {
                    id: TabId::from_raw(id),
                },
                TreeEvent::SessionClosed {
                    id: SessionId::from_raw(id),
                },
            ]
        };
        let gone = |pane, id| events(id).map(|event| closing(pane).target.is_closed_by(&event));
        assert_eq!(gone(Some(1), 1), [true, true, true]);
        assert_eq!(gone(None, 1), [false, true, true]);
        assert_eq!(gone(Some(1), 2), [false; 3]);
        let ended = |id| events(id).map(|event| ending().target.is_closed_by(&event));
        assert_eq!(ended(1), [false, false, true]);
        assert_eq!(ended(2), [false; 3]);
    }
}
