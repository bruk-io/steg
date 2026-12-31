//! What a starting server does with the layout file it finds
//! (`restore-layout-after-restart` R20, R23), before anything is saved over it.
//! Nothing is restored from it yet.

use std::path::PathBuf;

use steg_sdk::ServerRecord;

use super::Runtime;
use crate::saved::{LayoutFile, LoadError, Loaded};

/// What became of the layout file found at start, as `server show` tells it.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Found {
    /// The file could not be used: why, and where it is now.
    unused: Option<(String, PathBuf)>,
    /// Why nothing is saved over the file for as long as this server runs.
    blocked: Option<String>,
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
    }
}

impl Runtime {
    /// Reads the layout in `file`, keeps a copy of what it must not lose, and
    /// from then on saves to `file`, unless saving would lose it.
    pub(crate) fn load_layout(&mut self, file: LayoutFile) {
        let found = keep(&file);
        if found.blocked.is_none() {
            self.save_layout_to(file);
        }
        self.lock().found = found;
    }
}

/// Puts what `file` holds where saving cannot reach it.
fn keep(file: &LayoutFile) -> Found {
    match file.load() {
        Ok(Some(Loaded { bytes, arrangement })) if !arrangement.sessions.is_empty() => Found {
            unused: None,
            blocked: file.keep_restored(&bytes).err().map(|error| {
                format!("the saved layout is left as it is, since no copy of it could be written: {error}")
            }),
        },
        // No file, or one with nothing to lose: an earlier copy stays.
        Ok(_) => Found::default(),
        Err(LoadError::Unreadable(error)) => left_in_place(file, error.to_string()),
        Err(LoadError::Damaged) => set_aside(file, "it is damaged or cut short"),
        Err(LoadError::UnknownFormat) => {
            set_aside(file, "it is in a format this build does not know")
        }
    }
}

/// A file that is not to be touched, so is never written over either.
fn left_in_place(file: &LayoutFile, why: String) -> Found {
    Found {
        blocked: Some(format!("the saved layout is left as it is: {why}")),
        unused: Some((why, file.path())),
    }
}

/// Renames a file that cannot be decoded, or leaves it where it cannot be.
fn set_aside(file: &LayoutFile, why: &str) -> Found {
    match file.set_aside() {
        Ok(copy) => Found {
            unused: Some((why.to_owned(), copy)),
            blocked: None,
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
        assert_eq!(keep(&file), Found::default());
        fs::write(folder.join("layout.json"), HOLDS_SESSIONS).unwrap();
        keep(&file);
        fs::write(folder.join("layout.json"), HOLDS_NONE).unwrap();

        assert_eq!(keep(&file), Found::default());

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

        let found = keep(&file);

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

        let found = keep(&file);

        assert!(found.blocked.is_some(), "{found:?}");
        assert_eq!(fs::read(folder.join("layout.json")).unwrap(), b"{");
    }
}
