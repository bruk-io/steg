//! The theme files in steg's themes folder, listed and read, never written.
//!
//! A file in it may come from anyone (`intent/choose-terminal-colour-themes`
//! C1), so only a regular file of at most 64 KiB is read, no link is followed,
//! the open never blocks, and what is said of a bad one quotes none of it.
//! The folder itself may be a link.
//!
//! The colours of a chosen theme are kept here too ([`KeptThemes`]), so that a
//! later edit of its file changes nothing until it is chosen again.

use std::collections::HashMap;
use std::fs::{self, DirEntry, File, Metadata, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use nix::errno::Errno;
use nix::fcntl::OFlag;
use steg_kernel::{Settings, parse_theme};
use steg_sdk::{PaletteColours, ThemeRecord, ThemeSource};

const MAX_BYTES: u64 = 64 * 1024;

const LINK: &str = "it is a symbolic link";
const NOT_A_FILE: &str = "it is not a regular file";
const TOO_LARGE: &str = "it is over 64 KiB";
const UNREADABLE: &str = "it cannot be read";

/// The settings that name a theme.
pub(crate) const THEME_SETTINGS: [&str; 2] = ["terminal-theme-light", "terminal-theme-dark"];

/// The colours of the file themes the settings name, one copy for a name,
/// whichever setting chose it. A built-in theme needs none.
#[derive(Debug, Default)]
pub(crate) struct KeptThemes(HashMap<String, PaletteColours>);

impl KeptThemes {
    /// Keeps `colours` as `name`'s, in place of any read before.
    pub(crate) fn keep(&mut self, name: String, colours: PaletteColours) {
        self.0.insert(name, colours);
    }

    /// Drops every theme that no setting names now.
    pub(crate) fn drop_unnamed(&mut self, settings: &Settings) {
        let named = THEME_SETTINGS.map(|setting| settings.value_of(setting).ok());
        self.0
            .retain(|name, _| named.iter().flatten().any(|chosen| chosen == name));
    }

    /// `name`'s theme as it was when last chosen, if its colours are kept.
    pub(crate) fn record(&self, name: &str) -> Option<ThemeRecord> {
        self.0.get(name).map(|colours| ThemeRecord {
            name: name.to_owned(),
            source: ThemeSource::File,
            usable: true,
            reason: None,
            colours: Some(colours.clone()),
        })
    }
}

/// Every file's theme, by name, with no colours, leaving out those named as
/// one of `shadowing`. A folder that is missing or cannot be listed has none.
pub(crate) fn list(folder: &Path, shadowing: &[&str]) -> Vec<ThemeRecord> {
    let mut themes: Vec<ThemeRecord> = entries(folder)
        .filter(|entry| !shadowing.iter().any(|name| entry.file_name() == *name))
        .map(|entry| ThemeRecord {
            colours: None,
            ..record(&entry)
        })
        .collect();
    themes.sort_by(|a, b| a.name.cmp(&b.name));
    themes
}

/// The theme of the file named exactly `name`. The name is only compared with
/// the folder's own entries, never made part of a path.
pub(crate) fn find(folder: &Path, name: &str) -> Option<ThemeRecord> {
    entries(folder)
        .find(|entry| entry.file_name().to_string_lossy() == name)
        .map(|entry| record(&entry))
}

fn entries(folder: &Path) -> impl Iterator<Item = DirEntry> {
    fs::read_dir(folder).into_iter().flatten().flatten()
}

fn record(entry: &DirEntry) -> ThemeRecord {
    let name = entry.file_name();
    let colours = match name.to_str() {
        Some(_) => colours(&entry.path()),
        None => Err("its name is not text".to_owned()),
    };
    let (colours, reason) = match colours {
        Ok(colours) => (Some(colours), None),
        Err(reason) => (None, Some(reason)),
    };
    ThemeRecord {
        name: name.to_string_lossy().into_owned(),
        source: ThemeSource::File,
        usable: colours.is_some(),
        reason,
        colours,
    }
}

fn colours(path: &Path) -> Result<PaletteColours, String> {
    // Before the open, so that nothing but a regular file is ever opened: to
    // open a device can act on it.
    check(&fs::symlink_metadata(path).map_err(|_| UNREADABLE)?)?;
    let bytes = read(open(path)?)?;
    parse_theme(&bytes).map_err(|fault| fault.to_string())
}

fn check(metadata: &Metadata) -> Result<(), &'static str> {
    if metadata.file_type().is_symlink() {
        Err(LINK)
    } else if !metadata.is_file() {
        Err(NOT_A_FILE)
    } else if metadata.len() > MAX_BYTES {
        Err(TOO_LARGE)
    } else {
        Ok(())
    }
}

/// Opens `path` following no link and waiting for nothing, and checks what
/// was opened, since the entry can have changed since it was looked at.
fn open(path: &Path) -> Result<File, &'static str> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags((OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK).bits())
        .open(path)
        .map_err(|error: io::Error| match error.raw_os_error() {
            Some(code) if code == Errno::ELOOP as i32 => LINK,
            _ => UNREADABLE,
        })?;
    check(&file.metadata().map_err(|_| UNREADABLE)?)?;
    Ok(file)
}

/// The whole file, reading no more than one byte past the limit.
fn read(file: impl Read) -> Result<Vec<u8>, &'static str> {
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| UNREADABLE)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(TOO_LARGE);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::{LINK, MAX_BYTES, NOT_A_FILE, TOO_LARGE, open, read};
    use crate::test_support::{ScopedTempDir, run_bounded};
    use std::time::Duration;

    /// The checks made on the open file, for an entry swapped after it was
    /// looked at.
    #[test]
    fn the_open_follows_no_link_and_does_not_wait_for_a_pipe() {
        let temp = ScopedTempDir::new("theme-open");
        let pipe = temp.path().join("pipe");
        nix::unistd::mkfifo(&pipe, nix::sys::stat::Mode::S_IRWXU).unwrap();
        let link = temp.path().join("link");
        std::os::unix::fs::symlink("/etc/hosts", &link).unwrap();
        let (on_pipe, on_link) = run_bounded("the opens", Duration::from_secs(5), move || {
            (open(&pipe).map(drop), open(&link).map(drop))
        });
        assert_eq!(on_pipe, Err(NOT_A_FILE));
        assert_eq!(on_link, Err(LINK));
    }

    #[test]
    fn a_file_that_grows_past_the_limit_is_not_read_whole() {
        let limit = usize::try_from(MAX_BYTES).unwrap();
        assert_eq!(read(&vec![b'x'; limit][..]).map(|b| b.len()), Ok(limit));
        assert_eq!(read(std::io::repeat(b'x')), Err(TOO_LARGE));
    }
}
