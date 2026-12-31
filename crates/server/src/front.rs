//! What a pane's caption is about: the program in front in its terminal, and the folder it is
//! in (doc-9 R16). The pane's own thread owns one [`Front`] and acts on what it returns.
//!
//! A shell with no setup reports neither: stock zsh sends OSC 7 only under Apple's own
//! terminal, and no title at all. So both come from the operating system - the terminal's
//! foreground process group, as doc-15 R127 already uses, and the pane's own process's working
//! directory - and an OSC title or folder wins while whoever sent it is still the one to ask.
//!
//! Neither is polled. A command echoes its own line before it starts and a prompt is printed
//! after it ends, so output is what says it is time to look: once [`SETTLE`] after it, and once
//! more [`SETTLE_AGAIN`] later for a program that was slower to start. A quiet pane costs
//! nothing.
//!
//! A program can be slower than that, a second and more on a busy machine, and one that prints
//! nothing would never be seen. So while a shell has said that a command started, and is itself
//! still in front, the looks go on, each after twice the wait of the one before.

use std::time::{Duration, Instant};

use steg_kernel::Terminal;

/// How long after output to look, which is long enough for a shell to have started what was
/// typed.
const SETTLE: Duration = Duration::from_millis(100);

/// How long after a look to look again if there has been output since the look was asked for.
const SETTLE_AGAIN: Duration = Duration::from_millis(250);

/// The process groups that matter in a pane's terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Groups {
    /// The pane's own program's.
    pub(crate) own: i32,
    /// The one in the foreground: the same, unless a shell is running something.
    pub(crate) front: i32,
}

/// What an escape sequence last said, and the group that was in front when it did.
#[derive(Debug, Default)]
struct LastReport {
    value: Option<String>,
    by: Option<i32>,
}

impl LastReport {
    fn new(value: Option<&str>, groups: Option<Groups>) -> Self {
        Self {
            value: value.map(str::to_owned),
            by: groups.map(|groups| groups.front),
        }
    }

    fn by_one_of(&self, groups: &[i32]) -> Option<&str> {
        let by = self.by.filter(|by| groups.contains(by));
        by.and(self.value.as_deref())
    }
}

/// What changed since the last look. The title is `None` when the pane's own program is in
/// front and has set none.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Changes {
    pub(crate) title: Option<Option<String>>,
    pub(crate) folder: Option<String>,
}

#[derive(Debug)]
pub(crate) struct Front {
    title: Option<String>,
    folder: String,
    /// The folder the program started in, as it was given and with its links resolved, so that
    /// `/tmp` is not reported to have become `/private/tmp`.
    started_in: (String, Option<String>),
    reported_title: LastReport,
    reported_folder: LastReport,
    /// Where the pane's own process was at the last look that could tell, with links
    /// resolved, and whether that has been taken since it changed.
    process_folder: Option<String>,
    process_folder_is_new: bool,
    look_at: Option<Instant>,
    look_again: bool,
    /// The shell has said that a command started, and not yet that it ended.
    command_started: bool,
    /// How long to wait for a command's program the next time a look does not find it.
    next_wait: Duration,
}

impl Front {
    pub(crate) fn new(folder: String) -> Self {
        let resolved = std::fs::canonicalize(&folder)
            .ok()
            .and_then(|path| path.to_str().map(str::to_owned));
        Self {
            title: None,
            folder: folder.clone(),
            process_folder: resolved.clone(),
            process_folder_is_new: false,
            started_in: (folder, resolved),
            reported_title: LastReport::default(),
            reported_folder: LastReport::default(),
            look_at: None,
            look_again: false,
            command_started: false,
            next_wait: SETTLE_AGAIN,
        }
    }

    /// The shell has said that a command started or ended.
    pub(crate) fn command(&mut self, started: bool) {
        self.command_started = started;
    }

    /// Something in the pane printed what `terminal` has just been given.
    pub(crate) fn output(
        &mut self,
        now: Instant,
        terminal: &mut Terminal,
        groups: impl Fn() -> Option<Groups>,
    ) {
        // Whether, not what: the same value from another program is a new report.
        let reported = terminal.take_reported();
        if reported.title {
            let title = Some(terminal.title()).filter(|title| !title.is_empty());
            self.reported_title = LastReport::new(title, groups());
        }
        if reported.cwd {
            self.reported_folder = LastReport::new(terminal.cwd(), groups());
        }
        self.look_again = true;
        self.next_wait = SETTLE_AGAIN;
        // Never later than the second look would be, however long the wait had become.
        self.look_at = Some(match self.look_at {
            Some(at) => at.min(now + SETTLE_AGAIN),
            None => now + SETTLE,
        });
    }

    /// When to look next, if at all.
    pub(crate) fn look_at(&self) -> Option<Instant> {
        self.look_at
    }

    /// The program has ended: what it was last seen as stays.
    pub(crate) fn ended(&mut self) {
        self.look_at = None;
        self.command_started = false;
    }

    /// The folder the pane's own process is in, if a look has found it moved since this
    /// was last asked. No report changes it.
    pub(crate) fn take_process_folder(&mut self) -> Option<String> {
        std::mem::take(&mut self.process_folder_is_new)
            .then(|| self.process_folder.clone())
            .flatten()
    }

    pub(crate) fn look(
        &mut self,
        now: Instant,
        groups: Option<Groups>,
        name: impl FnOnce(i32) -> Option<String>,
        folder: impl FnOnce(i32) -> Option<String>,
    ) -> Changes {
        let still_to_come =
            self.command_started && groups.is_some_and(|groups| groups.front == groups.own);
        self.look_at = if still_to_come {
            let wait = self.next_wait;
            self.next_wait = wait.saturating_mul(2);
            Some(now + wait)
        } else {
            self.look_again.then(|| now + SETTLE_AGAIN)
        };
        self.look_again = false;
        let Some(Groups { own, front }) = groups else {
            return Changes::default();
        };

        let title = match self.reported_title.by_one_of(&[front]) {
            Some(title) => Some(title.to_owned()),
            None if front == own => None,
            None => name(front),
        };
        // Read whatever was reported: it alone is what is saved.
        let process = folder(own);
        if process.is_some() && process != self.process_folder {
            self.process_folder.clone_from(&process);
            self.process_folder_is_new = true;
        }
        let folder = match self.reported_folder.by_one_of(&[own, front]) {
            Some(folder) => Some(folder.to_owned()),
            None => process.map(|folder| {
                let (given, resolved) = &self.started_in;
                if resolved.as_ref() == Some(&folder) {
                    given.clone()
                } else {
                    folder
                }
            }),
        };

        let mut changes = Changes::default();
        if title != self.title {
            self.title.clone_from(&title);
            changes.title = Some(title);
        }
        if let Some(folder) = folder.filter(|folder| *folder != self.folder) {
            self.folder.clone_from(&folder);
            changes.folder = Some(folder);
        }
        changes
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use steg_kernel::Terminal;

    use super::{Changes, Front, Groups, SETTLE, SETTLE_AGAIN};

    const SHELL: Groups = Groups { own: 1, front: 1 };
    const JOB: Groups = Groups { own: 1, front: 2 };

    /// A look that finds these groups, any job named "job", and the shell in `folder`.
    fn look(front: &mut Front, groups: Groups, folder: &str) -> Changes {
        front.look(
            Instant::now(),
            Some(groups),
            |_| Some("job".to_owned()),
            |_| Some(folder.to_owned()),
        )
    }

    fn terminal() -> Terminal {
        Terminal::new(20, 5, 100).unwrap()
    }

    /// These bytes reach the terminal while these groups are the ones there.
    fn print(front: &mut Front, terminal: &mut Terminal, bytes: &str, groups: Groups) {
        terminal.write(bytes.as_bytes());
        front.output(Instant::now(), terminal, || Some(groups));
    }

    fn title(title: Option<&str>) -> Changes {
        Changes {
            title: Some(title.map(str::to_owned)),
            folder: None,
        }
    }

    fn moved(folder: &str) -> Changes {
        Changes {
            title: None,
            folder: Some(folder.to_owned()),
        }
    }

    #[test]
    fn a_job_is_named_while_it_is_in_front_and_not_after() {
        let mut front = Front::new("/a".to_owned());
        assert_eq!(look(&mut front, SHELL, "/a"), Changes::default());
        assert_eq!(look(&mut front, JOB, "/a"), title(Some("job")));
        assert_eq!(look(&mut front, JOB, "/a"), Changes::default());
        assert_eq!(look(&mut front, SHELL, "/a"), title(None));
    }

    #[test]
    fn a_title_counts_only_while_the_program_that_set_it_is_in_front() {
        let mut front = Front::new("/a".to_owned());
        let mut terminal = terminal();
        print(&mut front, &mut terminal, "\x1b]2;prompt\x07", SHELL);
        assert_eq!(look(&mut front, SHELL, "/a"), title(Some("prompt")));
        assert_eq!(look(&mut front, JOB, "/a"), title(Some("job")));
        print(&mut front, &mut terminal, "\x1b]2;editing\x07", JOB);
        assert_eq!(look(&mut front, JOB, "/a"), title(Some("editing")));
        assert_eq!(look(&mut front, SHELL, "/a"), title(None));
    }

    #[test]
    fn a_folder_the_shell_reports_wins_over_the_one_it_is_in() {
        let mut front = Front::new("/a".to_owned());
        print(
            &mut front,
            &mut terminal(),
            "\x1b]7;file:///link\x07",
            SHELL,
        );
        assert_eq!(look(&mut front, SHELL, "/target"), moved("/link"));
    }

    #[test]
    fn the_processs_own_folder_is_told_apart_from_a_reported_one() {
        let mut front = Front::new("/tmp".to_owned());
        look(&mut front, SHELL, "/private/tmp");
        assert_eq!(front.take_process_folder(), None);
        print(&mut front, &mut terminal(), "\x1b]7;file:///far\x07", SHELL);
        assert_eq!(look(&mut front, SHELL, "/usr"), moved("/far"));
        assert_eq!(front.take_process_folder().as_deref(), Some("/usr"));
        look(&mut front, SHELL, "/usr");
        assert_eq!(front.take_process_folder(), None);
    }

    #[test]
    fn a_folder_a_job_reported_goes_when_the_job_does() {
        let mut front = Front::new("/a".to_owned());
        print(&mut front, &mut terminal(), "\x1b]7;file:///far\x07", JOB);
        assert_eq!(look(&mut front, JOB, "/a").folder.as_deref(), Some("/far"));
        assert_eq!(look(&mut front, SHELL, "/a").folder.as_deref(), Some("/a"));
    }

    /// `ssh` to a host, out, and `ssh` to it again: the second says just what the first did.
    #[test]
    fn a_second_job_that_reports_what_the_first_did_is_believed_too() {
        const REPORT: &str = "\x1b]2;sam@far\x07\x1b]7;file://far/srv\x07";
        const AGAIN: Groups = Groups { own: 1, front: 3 };
        let there = Changes {
            title: Some(Some("sam@far".to_owned())),
            folder: Some("/srv".to_owned()),
        };
        let back = Changes {
            title: Some(None),
            folder: Some("/a".to_owned()),
        };
        let mut front = Front::new("/a".to_owned());
        let mut terminal = terminal();
        for job in [JOB, AGAIN] {
            print(&mut front, &mut terminal, REPORT, job);
            assert_eq!(look(&mut front, job, "/a"), there, "{job:?}");
            print(&mut front, &mut terminal, "> ", SHELL);
            assert_eq!(look(&mut front, SHELL, "/a"), back, "{job:?}");
        }
    }

    #[test]
    fn the_folder_it_started_in_keeps_the_name_it_was_given() {
        let mut front = Front::new("/tmp".to_owned());
        assert_eq!(look(&mut front, SHELL, "/private/tmp"), Changes::default());
        assert_eq!(look(&mut front, SHELL, "/usr"), moved("/usr"));
        assert_eq!(look(&mut front, SHELL, "/private/tmp"), moved("/tmp"));
    }

    #[test]
    fn a_process_that_cannot_be_read_changes_nothing() {
        let mut front = Front::new("/a".to_owned());
        look(&mut front, JOB, "/b");
        let now = Instant::now();
        assert_eq!(
            front.look(now, None, |_| None, |_| None),
            Changes::default()
        );
    }

    /// Output starts two looks and no more, and steady output does not put the first one off.
    #[test]
    fn it_looks_twice_after_output_and_then_not_at_all() {
        let mut front = Front::new("/a".to_owned());
        assert_eq!(front.look_at(), None);
        let start = Instant::now();
        let mut terminal = terminal();
        front.output(start, &mut terminal, || Some(SHELL));
        let later = start + Duration::from_millis(60);
        front.output(later, &mut terminal, || Some(SHELL));
        assert_eq!(front.look_at(), Some(start + SETTLE));
        let first = start + SETTLE;
        front.look(first, Some(SHELL), |_| None, |_| None);
        assert_eq!(front.look_at(), Some(first + SETTLE_AGAIN));
        front.look(first + SETTLE_AGAIN, Some(SHELL), |_| None, |_| None);
        assert_eq!(front.look_at(), None);
    }

    /// What the looks after a typed command do, given as whether each finds the shell in front.
    fn waits(front: &mut Front, start: Instant, shell_in_front: &[bool]) -> Vec<Option<Duration>> {
        let mut now = start;
        let mut waits = Vec::new();
        for shell in shell_in_front {
            let groups = if *shell { SHELL } else { JOB };
            front.look(now, Some(groups), |_| None, |_| None);
            waits.push(front.look_at().map(|at| at - now));
            now = front.look_at().unwrap_or(now);
        }
        waits
    }

    #[test]
    fn a_command_whose_program_is_slow_to_start_is_looked_for_until_it_is_in_front() {
        let mut front = Front::new("/a".to_owned());
        let start = Instant::now();
        front.command(true);
        front.output(start, &mut terminal(), || Some(SHELL));
        let after = |times: u32| Some(SETTLE_AGAIN * times);
        assert_eq!(
            waits(&mut front, start + SETTLE, &[true, true, true, true, false]),
            [after(1), after(2), after(4), after(8), None]
        );
    }

    #[test]
    fn output_ends_a_long_wait_and_a_command_that_ended_is_not_waited_for() {
        let mut front = Front::new("/a".to_owned());
        let mut terminal = terminal();
        let start = Instant::now();
        front.command(true);
        front.output(start, &mut terminal, || Some(SHELL));
        waits(&mut front, start, &[true; 6]);
        front.command(false);
        front.output(start, &mut terminal, || Some(SHELL));
        assert_eq!(front.look_at(), Some(start + SETTLE_AGAIN));
        assert_eq!(
            waits(&mut front, start, &[true, true]),
            [Some(SETTLE_AGAIN), None]
        );
    }
}
