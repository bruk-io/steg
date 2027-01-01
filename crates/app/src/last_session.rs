//! The session an app window showed last (R17 of `restore-layout-after-restart`), kept by its
//! lasting key in `last-session.json`. The key is the one thing of a session that a restart of
//! the server keeps. Nothing here fails the app: a record that cannot be read or written is one
//! there is not.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

use serde_json::{Value, json};
use steg_sdk::SessionRecord;

/// Where the person's own record is, or `None` with no home folder. A test or a capture never
/// calls this: it names a folder of its own, or none.
pub(crate) fn path() -> Option<PathBuf> {
    env::var_os("HOME").map(|home| path_in(Path::new(&home)))
}

fn path_in(home: &Path) -> PathBuf {
    home.join("Library/Application Support/steg/last-session.json")
}

/// The key `path` holds, or `None` with no file or one in another form.
pub(crate) fn read(path: &Path) -> Option<u64> {
    key_in(&fs::read(path).ok()?)
}

fn key_in(bytes: &[u8]) -> Option<u64> {
    serde_json::from_slice::<Value>(bytes)
        .ok()?
        .get("key")?
        .as_u64()
}

/// Writes `key` to `path` through a second file and a rename, so the record is never half there.
fn write(path: &Path, key: u64) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let second = path.with_extension("json.new");
    fs::write(&second, json!({ "key": key }).to_string())?;
    fs::rename(&second, path)
}

/// The session of `sessions` that has the remembered `key`. With no key, nothing matches: not
/// even a session of a server that sends none.
pub(crate) fn pick(key: Option<u64>, sessions: &[SessionRecord]) -> Option<&SessionRecord> {
    let key = key?;
    sessions.iter().find(|session| session.key == Some(key))
}

/// What one window has written of the sessions it showed.
#[derive(Default)]
pub(crate) struct LastShown {
    /// None writes nothing.
    path: Option<PathBuf>,
    written: Option<u64>,
}

impl LastShown {
    pub(crate) fn new(path: Option<PathBuf>) -> Self {
        Self {
            path,
            written: None,
        }
    }

    /// Records that `session` is shown, unless it is the one recorded already. A session with no
    /// key leaves the record as it is.
    pub(crate) fn show(&mut self, session: &SessionRecord) {
        let (Some(path), Some(key)) = (&self.path, session.key) else {
            return;
        };
        if self.written == Some(key) {
            return;
        }
        // Marked as written even if it was not, so that a failure is not retried at each event.
        self.written = Some(key);
        if let Err(error) = write(path, key) {
            eprintln!("steg-app: could not record the session shown: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use steg_sdk::{Colour, SessionId, SessionRecord, TabId};

    use super::{LastShown, key_in, path_in, pick};

    fn session(id: u64, key: Option<u64>) -> SessionRecord {
        SessionRecord {
            id: SessionId::from_raw(id),
            label: None,
            position: 1,
            colour: Colour::Violet,
            current_tab: TabId::from_raw(1),
            key,
        }
    }

    fn picked(key: Option<u64>, sessions: &[SessionRecord]) -> Option<SessionId> {
        pick(key, sessions).map(|session| session.id)
    }

    #[test]
    fn the_session_with_the_remembered_key_is_picked_whatever_its_identifier() {
        let sessions = [session(1, Some(10)), session(2, Some(u64::MAX))];
        assert_eq!(
            picked(Some(u64::MAX), &sessions),
            Some(SessionId::from_raw(2))
        );
    }

    #[test]
    fn an_unknown_key_no_record_and_a_server_with_no_key_pick_nothing() {
        assert_eq!(picked(Some(9), &[session(1, Some(10))]), None);
        assert_eq!(picked(None, &[session(1, Some(10))]), None);
        assert_eq!(picked(None, &[session(1, None)]), None);
        assert_eq!(picked(Some(10), &[session(1, None)]), None);
    }

    #[test]
    fn a_record_in_another_form_holds_no_key() {
        assert_eq!(key_in(br#"{"key":7}"#), Some(7));
        for other in [
            r#"{"started":12,"session":"0000000a"}"#,
            r#"{"key":"7"}"#,
            r#"{"key":-1}"#,
            "7",
            "{",
            "",
        ] {
            assert_eq!(key_in(other.as_bytes()), None, "{other}");
        }
    }

    #[test]
    fn the_record_is_in_application_support() {
        assert_eq!(
            path_in(Path::new("/h")),
            PathBuf::from("/h/Library/Application Support/steg/last-session.json")
        );
    }

    #[test]
    fn a_window_given_no_path_records_nothing() {
        let mut shown = LastShown::new(None);
        shown.show(&session(1, Some(1)));
        assert_eq!(shown.written, None);
    }
}
