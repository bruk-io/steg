//! Closing a pane or a tab that has a program running, and what is decided about it without a
//! window: what the question says, and whether the close is then sent with force (R37).
//!
//! The design: `States.dc.html`, "Closing something that is still running", and `App.dc.html`
//! (`app.pal.step === 'close'`). Which panes are running is the server's knowledge, read after it
//! has refused the close. What it does not say is never claimed: from an older server a pane may
//! be neither known to be running nor known not to be.

use steg_sdk::{ApiError, ErrorCode, PaneId, PaneRecord, SessionId, Status, TabId, TreeEvent};

/// What a pane's program is called when it is its login shell (`PaneRecord::program`).
const SHELL: &str = "shell";

/// `PaneRecord::program_status` of a program that has not ended.
const RUNNING: &str = "running";

/// The most of a title the question says. A program can set one as long as it likes, and the
/// names must not push the answers out of the box.
const LONGEST_NAME: usize = 60;

/// What is to be closed: a tab, or one pane of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) session: SessionId,
    pub(crate) tab: TabId,
    pub(crate) pane: Option<PaneId>,
}

impl Target {
    /// Whether `event` says that it has gone.
    pub(crate) fn is_closed_by(self, event: &TreeEvent) -> bool {
        matches!(event, TreeEvent::PaneClosed { id } if Some(*id) == self.pane)
            || matches!(event, TreeEvent::TabClosed { id } if *id == self.tab)
            || matches!(event, TreeEvent::SessionClosed { id } if *id == self.session)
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
        let what = match self.target.pane {
            Some(_) => "Close pane",
            None => "Close tab",
        };
        let name = one_line(&self.name);
        if name.is_empty() {
            what.to_owned()
        } else {
            format!("{what}: {name}")
        }
    }

    /// What is running in it by `reading`, the answer to `pane.list` for its tab. `None` when it
    /// has gone, and there is nothing left to ask about.
    pub(crate) fn running(&self, reading: &Result<serde_json::Value, ApiError>) -> Option<Running> {
        let panes = match reading {
            Ok(value) => serde_json::from_value::<Vec<PaneRecord>>(value.clone()).ok(),
            Err(error) if error.code == ErrorCode::NoSuchTarget => return None,
            Err(_) => None,
        };
        let Some(mut panes) = panes else {
            return Some(Running {
                names: Vec::new(),
                may_be_more: true,
            });
        };
        if let Some(pane) = self.target.pane {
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
        match (names.as_slice(), may_be_more) {
            ([], false) => "Nothing is running in it now".to_owned(),
            ([], true) if self.target.pane.is_some() => "A program is still running".to_owned(),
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
    pub(crate) fn consequence(&self) -> String {
        if self.may_be_more {
            "ends everything in it".to_owned()
        } else if self.names.is_empty() {
            String::new()
        } else {
            format!("ends {}", self.names.join(", "))
        }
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
    let is_the_shells = record.program == SHELL && title == SHELL;
    if title.is_empty() || is_the_shells {
        A_PROGRAM.to_owned()
    } else {
        title
    }
}

/// `text`, which a program may have set, on one line and no longer than a name may be.
fn one_line(text: &str) -> String {
    let spaced: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let line = spaced.trim();
    if line.chars().count() <= LONGEST_NAME {
        return line.to_owned();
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
        Closing {
            target: Target {
                session: SessionId::from_raw(1),
                tab: TabId::from_raw(1),
                pane: pane.map(PaneId::from_raw),
            },
            name: "tests".to_owned(),
        }
    }

    /// A shell with `title` in front of it, or none. As a server says it: a shell with nothing
    /// in front is titled by its own program.
    fn shell(id: u64, title: Option<&str>, blocks_close: Option<bool>) -> PaneRecord {
        PaneRecord {
            title: Some(title.unwrap_or(SHELL).to_owned()),
            program_status: Some(RUNNING.to_owned()),
            blocks_close,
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
        ];
        for (record, name) in cases {
            let footer = format!("{name} is still running");
            let expected = words(&footer, &format!("ends {name}"), true);
            assert_eq!(said(&closing(Some(1)), &[record]), expected);
        }
        let unnamed = words("A program is still running", "ends a program", true);
        for title in [None, Some("")] {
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
    }
}
