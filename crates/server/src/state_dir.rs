//! The folder the server keeps what it saves in, and the only way its files
//! are read and written: folder mode 0700 and file mode 0600 from the moment
//! they exist. A link, anything that is not the folder or regular file it
//! should be, another owner, and write access for group or others are each
//! refused, for reading and for writing alike.

use std::fs::{self, DirBuilder, File, OpenOptions, Permissions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use nix::errno::Errno;
use nix::fcntl::OFlag;
use nix::unistd::geteuid;

const FOLDER_MODE: u32 = 0o700;
const FILE_MODE: u32 = 0o600;

/// Why a folder or a file is neither read nor written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    Link,
    WrongKind,
    NotOurs,
    WritableByOthers,
}

/// What can go wrong with the folder or a file in it.
#[derive(Debug)]
pub(crate) enum Error {
    Refused(Refusal),
    Io(io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(Refusal::Link) => write!(f, "it is a symbolic link"),
            Self::Refused(Refusal::WrongKind) => write!(f, "it is not what should be there"),
            Self::Refused(Refusal::NotOurs) => write!(f, "it belongs to a different user"),
            Self::Refused(Refusal::WritableByOthers) => {
                write!(f, "it can be written to by more than its owner")
            }
            Self::Io(err) => err.fmt(f),
        }
    }
}

impl From<io::Error> for Error {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

/// The steps of a write, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Create,
    Write,
    Flush,
    Rename,
    FlushFolder,
}

/// What a path is expected to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Folder,
    File,
}

/// The trust check, on values already read, so that another owner - which a
/// test cannot make for real - is still covered. `mode` is a whole
/// `st_mode`, type bits included.
fn check(wanted: Kind, mode: u32, uid: u32, our_uid: u32) -> Result<(), Refusal> {
    let found = mode & u32::from(nix::libc::S_IFMT);
    let kind = u32::from(match wanted {
        Kind::Folder => nix::libc::S_IFDIR,
        Kind::File => nix::libc::S_IFREG,
    });
    if found == u32::from(nix::libc::S_IFLNK) {
        Err(Refusal::Link)
    } else if found != kind {
        Err(Refusal::WrongKind)
    } else if uid != our_uid {
        Err(Refusal::NotOurs)
    } else if mode & 0o022 != 0 {
        Err(Refusal::WritableByOthers)
    } else {
        Ok(())
    }
}

fn trust(wanted: Kind, metadata: &fs::Metadata) -> Result<(), Error> {
    check(wanted, metadata.mode(), metadata.uid(), geteuid().as_raw()).map_err(Error::Refused)
}

/// The state folder, made and checked.
#[derive(Debug, Clone)]
pub(crate) struct StateDir {
    path: PathBuf,
}

impl StateDir {
    /// Makes the folder if it is not there, and checks it either way.
    pub(crate) fn open(path: &Path) -> Result<Self, Error> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let made = match DirBuilder::new().mode(FOLDER_MODE).create(path) {
            Ok(()) => true,
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => false,
            Err(err) => return Err(err.into()),
        };
        let dir = Self {
            path: path.to_path_buf(),
        };
        dir.check_folder()?;
        // Ours and not a link, so safe to change. A umask may have taken an
        // owner's bit at creation. A folder already there may be open to
        // others' reading, which is closed, but an owner who has made it
        // read-only is not undone: what is written there then fails.
        let mode = fs::symlink_metadata(path)?.mode() & 0o7777;
        if made {
            fs::set_permissions(path, Permissions::from_mode(FOLDER_MODE))?;
        } else if mode & 0o077 != 0 {
            fs::set_permissions(path, Permissions::from_mode(mode & FOLDER_MODE))?;
        }
        Ok(dir)
    }

    /// Checked before every read and write, not only when first opened.
    fn check_folder(&self) -> Result<(), Error> {
        trust(Kind::Folder, &fs::symlink_metadata(&self.path)?)
    }

    /// The whole of the file `name`, or `None` when there is none.
    pub(crate) fn read(&self, name: &str) -> Result<Option<Vec<u8>>, Error> {
        self.check_folder()?;
        let opened = OpenOptions::new()
            .read(true)
            // `O_NONBLOCK`, so that a pipe left at this path is refused
            // below instead of waited on for a writer.
            .custom_flags((OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK).bits())
            .open(self.path.join(name));
        let mut file = match opened {
            Ok(file) => file,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(err) if err.raw_os_error() == Some(Errno::ELOOP as i32) => {
                return Err(Error::Refused(Refusal::Link));
            }
            Err(err) => return Err(err.into()),
        };
        trust(Kind::File, &file.metadata()?)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok(Some(bytes))
    }

    /// The length of the file `name`, nothing when there is none.
    pub(crate) fn size(&self, name: &str) -> Result<u64, Error> {
        self.check_folder()?;
        Ok(self.check_file(name)?.map_or(0, |metadata| metadata.len()))
    }

    /// The file `name` as it is, checked, or `None` when there is none.
    fn check_file(&self, name: &str) -> Result<Option<fs::Metadata>, Error> {
        match fs::symlink_metadata(self.path.join(name)) {
            Ok(metadata) => {
                trust(Kind::File, &metadata)?;
                Ok(Some(metadata))
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    /// Adds `bytes` to the end of the file `name`, making it if need be.
    pub(crate) fn append(&self, name: &str, bytes: &[u8]) -> Result<(), Error> {
        self.check_folder()?;
        let opened = OpenOptions::new()
            .append(true)
            .create(true)
            .mode(FILE_MODE)
            // `O_NONBLOCK`, so that a pipe left at this path fails instead
            // of being waited on for a reader.
            .custom_flags((OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK).bits())
            .open(self.path.join(name));
        let mut file = match opened {
            Ok(file) => file,
            Err(err) if err.raw_os_error() == Some(Errno::ELOOP as i32) => {
                return Err(Error::Refused(Refusal::Link));
            }
            Err(err) => return Err(err.into()),
        };
        trust(Kind::File, &file.metadata()?)?;
        // Ours, so safe to change: as `open` does for the folder.
        file.set_permissions(Permissions::from_mode(FILE_MODE))?;
        Ok(file.write_all(bytes)?)
    }

    /// Moves the file `from` over `to`. Both are checked first.
    pub(crate) fn rename(&self, from: &str, to: &str) -> Result<(), Error> {
        self.check_folder()?;
        self.check_file(from)?;
        self.check_file(to)?;
        Ok(fs::rename(self.path.join(from), self.path.join(to))?)
    }

    /// Replaces the file `name` with `bytes`, so that a reader, or the next
    /// server after a crash, finds the old file or the new one and never a
    /// part of either.
    pub(crate) fn write(&self, name: &str, bytes: &[u8]) -> Result<(), Error> {
        self.write_in_stages(name, bytes, |_| Ok(()))
    }

    /// [`StateDir::write`], with `before` run ahead of each stage, so that a
    /// test can fail any one of them.
    fn write_in_stages(
        &self,
        name: &str,
        bytes: &[u8],
        before: impl Fn(Stage) -> io::Result<()>,
    ) -> Result<(), Error> {
        static WRITES: AtomicU64 = AtomicU64::new(0);

        self.check_folder()?;
        let target = self.path.join(name);
        self.check_file(name)?;

        let temporary = self.path.join(format!(
            ".{name}.{}.{}.tmp",
            std::process::id(),
            WRITES.fetch_add(1, Ordering::Relaxed)
        ));
        let written = write_new(&temporary, bytes, &before).and_then(|()| {
            before(Stage::Rename)?;
            fs::rename(&temporary, &target)?;
            before(Stage::FlushFolder)?;
            File::open(&self.path)?.sync_all()
        });
        if written.is_err() {
            // Gone already when it was the folder's flush that failed.
            let _ = fs::remove_file(&temporary);
        }
        Ok(written?)
    }
}

/// Makes `path`, which must not exist, with `bytes` in it and on the disk.
fn write_new(
    path: &Path,
    bytes: &[u8],
    before: impl Fn(Stage) -> io::Result<()>,
) -> io::Result<()> {
    before(Stage::Create)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(FILE_MODE)
        .custom_flags(OFlag::O_NOFOLLOW.bits())
        .open(path)?;
    // A umask can only have taken bits away; give the owner's back.
    file.set_permissions(Permissions::from_mode(FILE_MODE))?;
    before(Stage::Write)?;
    file.write_all(bytes)?;
    before(Stage::Flush)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
    use std::path::Path;

    use super::{Error, Kind, Refusal, Stage, StateDir, check};
    use crate::test_support::ScopedTempDir;

    fn mode(path: &Path) -> u32 {
        fs::symlink_metadata(path).unwrap().mode() & 0o7777
    }

    fn set_mode(path: &Path, mode: u32) {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    fn refusal<T: std::fmt::Debug>(result: Result<T, Error>) -> Refusal {
        match result {
            Err(Error::Refused(refusal)) => refusal,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn another_owner_is_refused() {
        let file = u32::from(nix::libc::S_IFREG) | 0o600;
        let folder = u32::from(nix::libc::S_IFDIR) | 0o700;
        assert_eq!(check(Kind::File, file, 502, 501), Err(Refusal::NotOurs));
        assert_eq!(check(Kind::Folder, folder, 0, 501), Err(Refusal::NotOurs));
        assert_eq!(check(Kind::File, file, 501, 501), Ok(()));
        assert_eq!(check(Kind::Folder, folder, 501, 501), Ok(()));
    }

    #[test]
    fn the_folder_is_made_0700_and_a_file_0600() {
        let temp = ScopedTempDir::new("state-modes");
        let path = temp.path().join("state/steg");

        let dir = StateDir::open(&path).unwrap();
        dir.write("ids", b"one").unwrap();
        dir.write("ids", b"two").unwrap();

        assert_eq!(mode(&path), 0o700);
        assert_eq!(mode(&path.join("ids")), 0o600);
        assert_eq!(dir.read("ids").unwrap().as_deref(), Some(&b"two"[..]));
        assert_eq!(
            fs::read_dir(&path).unwrap().count(),
            1,
            "no temporary file is left behind"
        );
    }

    /// Writes `new` over `old`, failing at `stage`, and gives what the file
    /// then holds. No temporary file may be left.
    fn after_a_failure_at(stage: Stage) -> Vec<u8> {
        let temp = ScopedTempDir::new("state-failed-write");
        let path = temp.path().join("steg");
        let dir = StateDir::open(&path).unwrap();
        dir.write("layout", b"old").unwrap();

        let written = dir.write_in_stages("layout", b"new", |at| {
            if at == stage {
                Err(std::io::Error::other("injected"))
            } else {
                Ok(())
            }
        });

        assert!(matches!(written, Err(Error::Io(_))), "{written:?}");
        assert_eq!(fs::read_dir(&path).unwrap().count(), 1);
        dir.read("layout").unwrap().unwrap()
    }

    #[test]
    fn a_write_that_fails_before_the_rename_leaves_the_old_file() {
        for stage in [Stage::Create, Stage::Write, Stage::Flush, Stage::Rename] {
            assert_eq!(after_a_failure_at(stage), b"old", "{stage:?}");
        }
    }

    #[test]
    fn a_write_that_fails_flushing_the_folder_leaves_the_whole_new_file() {
        // The rename is done by then: there is no old file left to keep.
        assert_eq!(after_a_failure_at(Stage::FlushFolder), b"new");
    }

    #[test]
    fn an_appended_file_is_made_0600_and_only_grows() {
        let temp = ScopedTempDir::new("state-append");
        let path = temp.path().join("steg");
        let dir = StateDir::open(&path).unwrap();
        assert_eq!(dir.size("log").unwrap(), 0);

        dir.append("log", b"one").unwrap();
        dir.append("log", b"two").unwrap();

        assert_eq!(mode(&path.join("log")), 0o600);
        assert_eq!(dir.size("log").unwrap(), 6);
        assert_eq!(dir.read("log").unwrap().as_deref(), Some(&b"onetwo"[..]));
    }

    #[test]
    fn a_missing_file_reads_as_none() {
        let temp = ScopedTempDir::new("state-missing");
        let dir = StateDir::open(&temp.path().join("steg")).unwrap();
        assert_eq!(dir.read("ids").unwrap(), None);
    }

    #[test]
    fn a_folder_others_can_only_read_is_closed_to_them() {
        let temp = ScopedTempDir::new("state-tighten");
        let path = temp.path().join("steg");
        fs::create_dir(&path).unwrap();
        set_mode(&path, 0o755);

        StateDir::open(&path).unwrap();

        assert_eq!(mode(&path), 0o700);
    }

    #[test]
    fn a_folder_its_owner_made_read_only_stays_so() {
        let temp = ScopedTempDir::new("state-read-only");
        let path = temp.path().join("steg");
        StateDir::open(&path)
            .unwrap()
            .write("ids", b"kept")
            .unwrap();
        set_mode(&path, 0o500);

        let written = StateDir::open(&path).unwrap().write("ids", b"new");

        assert!(matches!(written, Err(Error::Io(_))), "{written:?}");
        assert_eq!(mode(&path), 0o500);
        assert_eq!(fs::read(path.join("ids")).unwrap(), b"kept");
        set_mode(&path, 0o700);
    }

    #[test]
    fn a_linked_file_is_not_read_or_written_and_its_target_is_unchanged() {
        let temp = ScopedTempDir::new("state-file-link");
        let path = temp.path().join("steg");
        let dir = StateDir::open(&path).unwrap();
        let target = temp.path().join("target");
        fs::write(&target, "theirs").unwrap();
        symlink(&target, path.join("ids")).unwrap();

        assert_eq!(refusal(dir.read("ids")), Refusal::Link);
        assert_eq!(refusal(dir.write("ids", b"ours")), Refusal::Link);
        assert_eq!(refusal(dir.append("ids", b"ours")), Refusal::Link);
        assert_eq!(fs::read_to_string(&target).unwrap(), "theirs");
    }

    #[test]
    fn a_linked_folder_is_refused_and_its_target_is_unchanged() {
        let temp = ScopedTempDir::new("state-folder-link");
        let target = temp.path().join("target");
        fs::create_dir(&target).unwrap();
        set_mode(&target, 0o755);
        let path = temp.path().join("steg");
        symlink(&target, &path).unwrap();

        assert_eq!(refusal(StateDir::open(&path)), Refusal::Link);
        assert_eq!(mode(&target), 0o755);
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
    }

    #[test]
    fn a_folder_others_can_write_is_not_read_or_written() {
        let temp = ScopedTempDir::new("state-folder-open");
        let path = temp.path().join("steg");
        let dir = StateDir::open(&path).unwrap();
        dir.write("ids", b"kept").unwrap();
        set_mode(&path, 0o770);

        assert_eq!(refusal(dir.read("ids")), Refusal::WritableByOthers);
        assert_eq!(refusal(dir.write("ids", b"new")), Refusal::WritableByOthers);
        assert_eq!(refusal(StateDir::open(&path)), Refusal::WritableByOthers);
        assert_eq!(mode(&path), 0o770);
        assert_eq!(fs::read(path.join("ids")).unwrap(), b"kept");
    }

    #[test]
    fn a_file_others_can_write_is_not_read_or_written() {
        let temp = ScopedTempDir::new("state-file-open");
        let path = temp.path().join("steg");
        let dir = StateDir::open(&path).unwrap();
        dir.write("ids", b"kept").unwrap();
        set_mode(&path.join("ids"), 0o602);

        assert_eq!(refusal(dir.read("ids")), Refusal::WritableByOthers);
        assert_eq!(refusal(dir.write("ids", b"new")), Refusal::WritableByOthers);
        assert_eq!(
            refusal(dir.append("ids", b"new")),
            Refusal::WritableByOthers
        );
        assert_eq!(fs::read(path.join("ids")).unwrap(), b"kept");
    }

    #[test]
    fn something_that_is_not_a_regular_file_is_refused_without_waiting() {
        let temp = ScopedTempDir::new("state-pipe");
        let path = temp.path().join("steg");
        let dir = StateDir::open(&path).unwrap();
        let made = std::process::Command::new("mkfifo")
            .arg(path.join("ids"))
            .status()
            .unwrap();
        assert!(made.success());

        assert_eq!(refusal(dir.read("ids")), Refusal::WrongKind);
        assert_eq!(refusal(dir.write("ids", b"new")), Refusal::WrongKind);
        // With no reader the open itself fails, at once.
        assert!(dir.append("ids", b"new").is_err());
    }
}
