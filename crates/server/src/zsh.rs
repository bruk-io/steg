//! steg's part of a stock zsh, so that a typed command shows a status with nothing set up
//! (`intent/a-window-to-work-in/spec.md` R24, R25).
//!
//! zsh reads `.zshenv` from `ZDOTDIR` first. A zsh shell pane starts with `ZDOTDIR` at a folder
//! of steg's holding only `zsh/zshenv`, which puts the person's own value back before it does
//! anything else. **Were that folder without its file, zsh would skip the person's whole
//! configuration and say nothing**, so whenever anything is in doubt this adds no variables and
//! the shell starts as it would without steg: the status is lost, never the configuration.

use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use nix::unistd::geteuid;

const ZSHENV: &str = include_str!("zsh/zshenv");

/// The only file zsh reads before `$ZDOTDIR/.zshenv`.
const ETC_ZSHENV: &str = "/etc/zshenv";

type Variables = Vec<(OsString, OsString)>;

/// The variables a shell pane needs on top of `base_env` for its typed commands to show a
/// status, with the file they point at in place. Empty when the shell must start without them.
pub fn variables(shell: &str, server_address: &str, base_env: &Variables) -> Variables {
    let socket = Path::new(server_address);
    // No address at all is a `Runtime` nothing bound. A relative one would be looked up from
    // the pane's own directory, where the file is not.
    if !socket.is_absolute() || !may_add(shell, &fs::read(ETC_ZSHENV)) {
        return Vec::new();
    }
    let folder = folder_beside(socket);
    match put_in_place(&folder) {
        Ok(()) => pointing_at(&folder, base_env),
        Err(_) => Vec::new(),
    }
}

/// Whether steg's part is safe to add: the shell is zsh, and `/etc/zshenv`, as read, has
/// nothing to do with `ZDOTDIR`. That file runs before steg's, so a conditional default in it
/// would find steg's value, keep it, and be lost when steg takes its value away again.
fn may_add(shell: &str, etc_zshenv: &io::Result<Vec<u8>>) -> bool {
    let is_zsh = Path::new(shell).file_name() == Some(OsStr::new("zsh"));
    let etc_leaves_it_alone = match etc_zshenv {
        Ok(text) => !text.windows(7).any(|word| word == b"ZDOTDIR"),
        Err(error) => error.kind() == ErrorKind::NotFound,
    };
    is_zsh && etc_leaves_it_alone
}

/// `ZDOTDIR` at `folder`, and the login environment's own value, if it had one, where the file
/// in `folder` finds it again. An empty value is still a value: zsh reads it as `/`.
fn pointing_at(folder: &Path, base_env: &Variables) -> Variables {
    let mut variables = vec![("ZDOTDIR".into(), folder.into())];
    // The last one, since that is the one that wins (`runtime/start.rs::launch_spec`).
    if let Some((_, own)) = base_env.iter().rev().find(|(key, _)| key == "ZDOTDIR") {
        variables.push(("STEG_ZDOTDIR".into(), own.clone()));
    }
    variables
}

/// Beside the socket and its lock file, in a directory the arbiter has already found to be
/// this user's alone (`crate::paths::directory_is_safe`).
fn folder_beside(socket: &Path) -> PathBuf {
    let mut folder = socket.as_os_str().to_owned();
    folder.push(".zsh");
    PathBuf::from(folder)
}

/// Makes sure `folder` holds exactly [`ZSHENV`], before every shell: macOS clears old temporary
/// files. Neither the folder nor the file may be a link, whatever is behind it.
fn put_in_place(folder: &Path) -> io::Result<()> {
    match DirBuilder::new().mode(0o700).create(folder) {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => return Err(error),
        _ => {}
    }
    let found = fs::symlink_metadata(folder)?;
    let only_ours = found.uid() == geteuid().as_raw() && found.permissions().mode() & 0o022 == 0;
    if !found.is_dir() || !only_ours {
        return Err(io::Error::other(
            "steg's zsh folder is not this user's alone",
        ));
    }

    let file = folder.join(".zshenv");
    match fs::symlink_metadata(&file) {
        Ok(found) if !found.is_file() => {
            return Err(io::Error::other("steg's .zshenv is not a regular file"));
        }
        Ok(_) if fs::read(&file)? == ZSHENV.as_bytes() => return Ok(()),
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }

    // Renamed into place, so that a shell starting now never reads half of it.
    let unfinished = folder.join(format!(".zshenv.{}", std::process::id()));
    let _ = fs::remove_file(&unfinished);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&unfinished)?
        .write_all(ZSHENV.as_bytes())?;
    fs::rename(&unfinished, &file)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::{self, ErrorKind};
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::{ZSHENV, folder_beside, may_add, pointing_at, put_in_place, variables};

    /// A directory of this test's own, removed at the end.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("{}-z{n}", std::process::id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn socket(&self) -> PathBuf {
            self.0.join("s.sock")
        }

        fn folder(&self) -> PathBuf {
            folder_beside(&self.socket())
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn no_etc_file() -> io::Result<Vec<u8>> {
        Err(ErrorKind::NotFound.into())
    }

    #[test]
    fn a_zsh_by_any_path_gets_it_and_another_shell_does_not() {
        assert!(may_add("/bin/zsh", &no_etc_file()));
        assert!(may_add("/opt/homebrew/bin/zsh", &no_etc_file()));
        for other in [
            "/bin/bash",
            "/bin/sh",
            "/usr/local/bin/fish",
            "/bin/zsh-5.9",
            "",
        ] {
            assert!(!may_add(other, &no_etc_file()), "{other}");
        }
    }

    #[test]
    fn an_etc_zshenv_that_names_zdotdir_or_cannot_be_read_stops_it() {
        assert!(may_add("/bin/zsh", &Ok(b"export LANG=C\n".to_vec())));
        for text in [
            "export ZDOTDIR=/etc/zsh\n",
            ": ${ZDOTDIR:=$HOME/.config/zsh}\n",
            "[[ -z $ZDOTDIR ]] && . /etc/zsh/where\n",
        ] {
            assert!(!may_add("/bin/zsh", &Ok(text.into())), "{text}");
        }
        assert!(!may_add(
            "/bin/zsh",
            &Err(ErrorKind::PermissionDenied.into())
        ));
    }

    #[test]
    fn no_address_or_a_relative_one_adds_nothing() {
        assert_eq!(variables("/bin/zsh", "", &Vec::new()), Vec::new());
        assert_eq!(variables("/bin/zsh", "s.sock", &Vec::new()), Vec::new());
        assert!(!Path::new("s.sock.zsh").exists());
    }

    #[test]
    fn an_inherited_zdotdir_is_carried_empty_or_not_and_none_is_not_invented() {
        let folder = Path::new("/run/s.sock.zsh");
        let ours = ("ZDOTDIR".into(), folder.into());
        assert_eq!(
            pointing_at(folder, &vec![("HOME".into(), "/home".into())]),
            vec![ours.clone()]
        );
        for own in ["/home/.config/zsh", ""] {
            assert_eq!(
                pointing_at(folder, &vec![("ZDOTDIR".into(), own.into())]),
                vec![ours.clone(), ("STEG_ZDOTDIR".into(), own.into())]
            );
        }
    }

    #[test]
    fn the_file_is_written_when_missing_and_again_when_different() {
        let scratch = Scratch::new();
        let file = scratch.folder().join(".zshenv");
        put_in_place(&scratch.folder()).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), ZSHENV);
        let mode = fs::metadata(scratch.folder()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);

        fs::write(&file, "half of i").unwrap();
        put_in_place(&scratch.folder()).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), ZSHENV);

        fs::remove_dir_all(scratch.folder()).unwrap();
        put_in_place(&scratch.folder()).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), ZSHENV);
        assert_eq!(fs::read_dir(scratch.folder()).unwrap().count(), 1);
    }

    #[test]
    fn a_folder_that_is_a_link_is_refused_even_to_a_good_one() {
        let scratch = Scratch::new();
        let elsewhere = scratch.0.join("elsewhere");
        put_in_place(&elsewhere).unwrap();
        symlink(&elsewhere, scratch.folder()).unwrap();
        assert!(put_in_place(&scratch.folder()).is_err());
    }

    #[test]
    fn a_file_that_is_a_link_is_refused_even_to_the_right_text() {
        let scratch = Scratch::new();
        fs::create_dir(scratch.folder()).unwrap();
        let elsewhere = scratch.0.join("elsewhere");
        fs::write(&elsewhere, ZSHENV).unwrap();
        symlink(&elsewhere, scratch.folder().join(".zshenv")).unwrap();
        assert!(put_in_place(&scratch.folder()).is_err());
    }

    #[test]
    fn a_folder_others_can_write_a_plain_file_and_nowhere_to_make_one_are_refused() {
        let scratch = Scratch::new();
        fs::create_dir(scratch.folder()).unwrap();
        fs::set_permissions(scratch.folder(), fs::Permissions::from_mode(0o770)).unwrap();
        assert!(put_in_place(&scratch.folder()).is_err());

        fs::remove_dir(scratch.folder()).unwrap();
        fs::write(scratch.folder(), "").unwrap();
        assert!(put_in_place(&scratch.folder()).is_err());

        assert!(put_in_place(&scratch.0.join("missing/s.sock.zsh")).is_err());
    }
}
