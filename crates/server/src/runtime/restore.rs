//! What a starting server does with the layout file it finds
//! (`restore-layout-after-restart` R1, R7 to R10, R20, R23): it keeps what
//! saving must not lose, then makes the sessions the file holds and starts a
//! shell in each pane. Nothing in the file is run.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use nix::unistd::{AccessFlags, access};
use steg_kernel::Arrangement;
use steg_sdk::{PaneId, ServerRecord};

use super::tree::session_owning_tab;
use super::{Runtime, State, pane_in, save_if_changed};
use crate::pane::{self, DEFAULT_PANE_SIZE};
use crate::saved::{LayoutFile, LoadError, Loaded};

/// What became of the layout file found at start, as `server show` tells it.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Found {
    /// The file could not be used: why, and where it is now.
    unused: Option<(String, PathBuf)>,
    /// Why nothing is saved over the file for as long as this server runs.
    blocked: Option<String>,
    /// How many sessions were restored from it, and how many panes they hold.
    restored: (usize, usize),
}

impl Found {
    /// Puts what became of the file into `record`.
    pub(super) fn report(&self, record: &mut ServerRecord) {
        if let Some((why, file)) = &self.unused {
            record.not_restored.clone_from(why);
            record.not_restored_file = file.display().to_string();
        }
        if let Some(why) = &self.blocked {
            record.save_error.clone_from(why);
        }
        (record.restored_sessions, record.restored_panes) = self.restored;
    }
}

impl Runtime {
    /// Reads the layout in `file`, keeps a copy of what it must not lose, and
    /// from then on saves to `file`, unless saving would lose it. Gives the
    /// layout to restore, if there is one.
    pub(crate) fn load_layout(&mut self, file: LayoutFile) -> Option<Arrangement> {
        let (found, saved) = keep(&file);
        if found.blocked.is_none() {
            self.save_layout_to(file);
        }
        self.lock().found = found;
        saved
    }

    /// Makes the sessions of `saved` and starts a shell in each pane, at
    /// [`DEFAULT_PANE_SIZE`] until a client declares one. Called before any
    /// client is accepted, and after the first identifier is set.
    pub(crate) fn restore_layout(&self, saved: &Arrangement) {
        let mut guard = self.lock();
        let state: &mut State = &mut guard;
        let home = &self.login.home;
        let panes = state.tree.restore(saved, |folder| {
            folder
                .filter(|folder| can_be_entered(folder))
                .unwrap_or(home)
                .to_owned()
        });
        state.found.restored = (state.tree.sessions().len(), panes.len());
        for pane in panes {
            self.start_restored(state, pane);
        }
        save_if_changed(state);
        drop(guard);
        self.keep_id_mark_ahead();
    }

    /// Starts the shell of one restored pane. One that cannot be started
    /// leaves the pane there, ended, saying why.
    fn start_restored(&self, state: &mut State, id: PaneId) {
        let tab = state
            .tree
            .tab_of_pane(id)
            .expect("just restored, and the lock is held");
        let pane = pane_in(&state.tree, id).expect("just restored, and the lock is held");
        let scrollback_limit = pane.scrollback_limit();
        let program = pane
            .program()
            .expect("a restored pane has a program")
            .clone();
        let spec = self.launch_spec(
            &program,
            DEFAULT_PANE_SIZE,
            &state.server_address.clone().unwrap_or_default(),
            session_owning_tab(&state.tree, tab),
            tab,
            id,
        );
        let events = self
            .events
            .clone()
            .expect("restoring after this Runtime has been stopped");
        let launcher = Arc::clone(&self.launcher);
        let started = pane::start(
            spec.clone(),
            id,
            Arc::clone(&launcher),
            events.clone(),
            self.attach_tick,
            scrollback_limit,
        )
        .or_else(|error| {
            state
                .tree
                .hold_pane_open(id)
                .expect("just restored, and the lock is held");
            let why = error.to_string();
            pane::start_unstartable(
                spec,
                &why,
                id,
                launcher,
                events,
                self.attach_tick,
                scrollback_limit,
            )
        });
        // Only the pane's own thread can fail a second time. The pane is then
        // still in the layout, with nothing to show.
        if let Ok(handle) = started {
            state.panes.insert(id, handle);
        }
    }
}

/// Whether a shell can be started in `folder`, as saved. A relative path
/// would be read from the server's own folder, so is never used.
fn can_be_entered(folder: &str) -> bool {
    let path = Path::new(folder);
    path.is_absolute() && path.is_dir() && access(path, AccessFlags::X_OK).is_ok()
}

/// Puts what `file` holds where saving cannot reach it, and gives what it
/// holds to restore.
fn keep(file: &LayoutFile) -> (Found, Option<Arrangement>) {
    let found = match file.load() {
        Ok(Some(Loaded { bytes, arrangement })) if !arrangement.sessions.is_empty() => {
            let blocked = file.keep_restored(&bytes).err().map(|error| {
                format!("the saved layout is left as it is, since no copy of it could be written: {error}")
            });
            let found = Found {
                blocked,
                ..Found::default()
            };
            return (found, Some(arrangement));
        }
        // No file, or one with nothing to lose: an earlier copy stays.
        Ok(_) => Found::default(),
        Err(LoadError::Unreadable(error)) => left_in_place(file, error.to_string()),
        Err(LoadError::Damaged) => set_aside(file, "it is damaged or cut short"),
        Err(LoadError::UnknownFormat) => {
            set_aside(file, "it is in a format this build does not know")
        }
    };
    (found, None)
}

/// A file that is not to be touched, so is never written over either.
fn left_in_place(file: &LayoutFile, why: String) -> Found {
    Found {
        blocked: Some(format!("the saved layout is left as it is: {why}")),
        unused: Some((why, file.path())),
        restored: (0, 0),
    }
}

/// Renames a file that cannot be decoded, or leaves it where it cannot be.
fn set_aside(file: &LayoutFile, why: &str) -> Found {
    match file.set_aside() {
        Ok(copy) => Found {
            unused: Some((why.to_owned(), copy)),
            blocked: None,
            restored: (0, 0),
        },
        Err(error) => left_in_place(file, format!("{why}, and it could not be renamed: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{Found, keep};
    use crate::saved::LayoutFile;
    use crate::test_support::ScopedTempDir;

    const HOLDS_SESSIONS: &[u8] = include_bytes!("../../tests/fixtures/layout-format-1.json");
    const HOLDS_NONE: &[u8] = br#"{"format":1,"sessions":[]}"#;

    fn layout_in(folder: &Path) -> LayoutFile {
        let socket = Path::new("/tmp/steg.sock");
        LayoutFile::new(folder, socket, socket)
    }

    #[test]
    fn a_file_with_no_session_leaves_the_earlier_copy() {
        let temp = ScopedTempDir::new("restore-empty");
        let folder = temp.path().join("steg");
        let file = layout_in(&folder);
        assert_eq!(keep(&file).0, Found::default());
        fs::write(folder.join("layout.json"), HOLDS_SESSIONS).unwrap();
        keep(&file);
        fs::write(folder.join("layout.json"), HOLDS_NONE).unwrap();

        assert_eq!(keep(&file).0, Found::default());

        let copy = fs::read(folder.join("layout.json.restored")).unwrap();
        assert_eq!(copy, HOLDS_SESSIONS);
    }

    #[test]
    fn a_copy_that_cannot_be_written_blocks_saving() {
        let temp = ScopedTempDir::new("restore-no-copy");
        let folder = temp.path().join("steg");
        let file = layout_in(&folder);
        keep(&file);
        fs::write(folder.join("layout.json"), HOLDS_SESSIONS).unwrap();
        // Where the copy goes is something that cannot be written over.
        fs::create_dir(folder.join("layout.json.restored")).unwrap();

        let found = keep(&file).0;

        assert!(found.blocked.is_some(), "{found:?}");
        assert_eq!(found.unused, None);
    }

    #[test]
    fn a_damaged_file_that_cannot_be_renamed_is_left_and_blocks_saving() {
        let temp = ScopedTempDir::new("restore-no-rename");
        let folder = temp.path().join("steg");
        let file = layout_in(&folder);
        keep(&file);
        fs::write(folder.join("layout.json"), "{").unwrap();
        fs::create_dir(folder.join("layout.json.unreadable")).unwrap();

        let found = keep(&file).0;

        assert!(found.blocked.is_some(), "{found:?}");
        assert_eq!(fs::read(folder.join("layout.json")).unwrap(), b"{");
    }
}
