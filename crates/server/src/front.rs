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

use std::time::{Duration, Instant};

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
struct Reported {
    value: Option<String>,
    by: Option<i32>,
}

impl Reported {
    fn note(&mut self, value: Option<&str>, groups: impl FnOnce() -> Option<Groups>) {
        if self.value.as_deref() != value {
            self.value = value.map(str::to_owned);
            self.by = groups().map(|groups| groups.front);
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
    reported_title: Reported,
    reported_folder: Reported,
    look_at: Option<Instant>,
    look_again: bool,
}

impl Front {
    pub(crate) fn new(folder: String) -> Self {
        let resolved = std::fs::canonicalize(&folder)
            .ok()
            .and_then(|path| path.to_str().map(str::to_owned));
        Self {
            title: None,
            folder: folder.clone(),
            started_in: (folder, resolved),
            reported_title: Reported::default(),
            reported_folder: Reported::default(),
            look_at: None,
            look_again: false,
        }
    }

    /// The program printed something, after which the terminal's own title and folder are these.
    pub(crate) fn output(
        &mut self,
        now: Instant,
        title: &str,
        folder: Option<&str>,
        groups: impl Fn() -> Option<Groups>,
    ) {
        let title = Some(title).filter(|title| !title.is_empty());
        self.reported_title.note(title, &groups);
        self.reported_folder.note(folder, &groups);
        self.look_again = true;
        self.look_at.get_or_insert(now + SETTLE);
    }

    /// When to look next, if at all.
    pub(crate) fn look_at(&self) -> Option<Instant> {
        self.look_at
    }

    /// The program has ended: what it was last seen as stays.
    pub(crate) fn ended(&mut self) {
        self.look_at = None;
    }

    pub(crate) fn look(
        &mut self,
        now: Instant,
        groups: Option<Groups>,
        name: impl FnOnce(i32) -> Option<String>,
        folder: impl FnOnce(i32) -> Option<String>,
    ) -> Changes {
        self.look_at = self.look_again.then(|| now + SETTLE_AGAIN);
        self.look_again = false;
        let Some(Groups { own, front }) = groups else {
            return Changes::default();
        };

        let title = match self.reported_title.by_one_of(&[front]) {
            Some(title) => Some(title.to_owned()),
            None if front == own => None,
            None => name(front),
        };
        let folder = match self.reported_folder.by_one_of(&[own, front]) {
            Some(folder) => Some(folder.to_owned()),
            None => folder(own).map(|folder| {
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

    fn output(front: &mut Front, title: &str, folder: Option<&str>, groups: Groups) {
        front.output(Instant::now(), title, folder, || Some(groups));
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
        output(&mut front, "prompt", None, SHELL);
        assert_eq!(look(&mut front, SHELL, "/a"), title(Some("prompt")));
        assert_eq!(look(&mut front, JOB, "/a"), title(Some("job")));
        output(&mut front, "editing", None, JOB);
        assert_eq!(look(&mut front, JOB, "/a"), title(Some("editing")));
        assert_eq!(look(&mut front, SHELL, "/a"), title(None));
    }

    #[test]
    fn a_folder_the_shell_reports_wins_over_the_one_it_is_in() {
        let mut front = Front::new("/a".to_owned());
        output(&mut front, "", Some("/link"), SHELL);
        assert_eq!(look(&mut front, SHELL, "/target"), moved("/link"));
    }

    #[test]
    fn a_folder_a_job_reported_goes_when_the_job_does() {
        let mut front = Front::new("/a".to_owned());
        output(&mut front, "", Some("/far"), JOB);
        assert_eq!(look(&mut front, JOB, "/a").folder.as_deref(), Some("/far"));
        assert_eq!(look(&mut front, SHELL, "/a").folder.as_deref(), Some("/a"));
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
        front.output(start, "", None, || Some(SHELL));
        front.output(start + Duration::from_millis(60), "", None, || Some(SHELL));
        assert_eq!(front.look_at(), Some(start + SETTLE));
        let first = start + SETTLE;
        front.look(first, Some(SHELL), |_| None, |_| None);
        assert_eq!(front.look_at(), Some(first + SETTLE_AGAIN));
        front.look(first + SETTLE_AGAIN, Some(SHELL), |_| None, |_| None);
        assert_eq!(front.look_at(), None);
    }
}
