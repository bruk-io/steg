//! Where the local socket lives (doc-13 R60), as a pure computation - no
//! environment access here, no I/O. Shared by the `local-socket` feature's
//! provider and, later, the server (TASK-1.44): both call this with the
//! environment they each read themselves, so a client and a server
//! converge on one path with no message ever naming it.

use std::path::{Path, PathBuf};

/// Where the local socket is: `explicit` wins outright when given, and is
/// not empty (an override a caller reads from `STEG_SERVER`, same category
/// as the other `STEG_*` variables doc-2 section 4 already lists - used by
/// tests, and later by a person's own debugging). Otherwise, preference
/// order: `$XDG_RUNTIME_DIR/steg.sock` (doc-13 R60's own name), else
/// `$TMPDIR/steg.sock` (macOS's de facto per-user, mode-700, runtime-only
/// equivalent - `XDG_RUNTIME_DIR` is rarely set on macOS), else
/// `/tmp/steg-<user>.sock` as a last resort shared-tmp fallback.
///
/// **An explicit value that is present but empty is treated the same as
/// absent, not as "use this path" (TASK-1.147's own finding):**
/// `std::env::var_os` returns `Some("")`, never `None`, for a variable
/// that is set to the empty string, and every caller of this function
/// reads `explicit` from exactly that - `STEG_SERVER` is also one of
/// `pane_environment`'s five variables, set on every real pane (doc-2
/// section 4) and still an empty placeholder today (TASK-1.146 gives it
/// a real value). Without this check, a `steg` command run inside a pane
/// would read that placeholder as an override, fail to connect to an
/// empty path, and either give up or autostart a second server that
/// itself fails to bind the same empty path - worse off than today,
/// when the pane carries no such variable at all and falls through to
/// `XDG_RUNTIME_DIR`/`TMPDIR` correctly.
///
/// Flat, no subdirectory: `sockaddr_un.sun_path` is 104 bytes on macOS, and
/// a realistic `$TMPDIR` such as
/// `/var/folders/zz/zyxvpxvq6csfxvn_n0000000000000/T/` plus `steg.sock` is
/// already close to half that budget, so no extra directory component is
/// spent on it (tested below against exactly that example).
#[must_use]
pub fn socket_path(
    explicit: Option<&Path>,
    xdg_runtime_dir: Option<&Path>,
    tmp_dir: Option<&Path>,
    user: Option<&str>,
) -> PathBuf {
    if let Some(path) = explicit.filter(|path| !path.as_os_str().is_empty()) {
        return path.to_path_buf();
    }
    if let Some(dir) = xdg_runtime_dir {
        return dir.join("steg.sock");
    }
    if let Some(dir) = tmp_dir {
        return dir.join("steg.sock");
    }
    PathBuf::from(format!("/tmp/steg-{}.sock", user.unwrap_or("unknown")))
}

/// The folder steg keeps what it saves in: `$XDG_STATE_HOME/steg`, or
/// `~/.local/state/steg` when that is unset or not an absolute path. `None`
/// when it is needed and `home` is unset or not absolute either.
#[must_use]
pub fn state_dir(xdg_state_home: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = xdg_state_home.filter(|dir| dir.is_absolute()) {
        return Some(dir.join("steg"));
    }
    home.filter(|home| home.is_absolute())
        .map(|home| home.join(".local/state/steg"))
}

/// The name, less any extension, of a file kept for the server on
/// `socket`: `stem` alone for `default_socket` - what [`socket_path`] gives
/// with no explicit value - and `stem` with a hash of the path for any
/// other, so that two sockets never share a file.
#[must_use]
pub fn socket_file_stem(stem: &str, socket: &Path, default_socket: &Path) -> String {
    if socket == default_socket {
        stem.to_string()
    } else {
        format!(
            "{stem}-{:016x}",
            fnv1a(socket.as_os_str().as_encoded_bytes())
        )
    }
}

/// 64-bit FNV-1a, written out because the hashes in std may change between
/// releases, and a file named by one must still be found after an upgrade.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{fnv1a, socket_file_stem, socket_path, state_dir};

    #[test]
    fn the_state_folder_is_under_xdg_state_home_when_that_is_absolute() {
        let dir = state_dir(Some(Path::new("/x/state")), Some(Path::new("/home/b")));
        assert_eq!(dir.as_deref(), Some(Path::new("/x/state/steg")));
    }

    #[test]
    fn an_unset_or_relative_xdg_state_home_gives_the_folder_under_home() {
        for xdg in [None, Some(Path::new("state")), Some(Path::new(""))] {
            let dir = state_dir(xdg, Some(Path::new("/home/b")));
            assert_eq!(dir.as_deref(), Some(Path::new("/home/b/.local/state/steg")));
        }
    }

    #[test]
    fn there_is_no_state_folder_without_either() {
        assert_eq!(state_dir(None, None), None);
        assert_eq!(state_dir(None, Some(Path::new(""))), None);
    }

    #[test]
    fn the_default_socket_has_the_bare_stem_and_any_other_a_hash() {
        let default = Path::new("/tmp/t/steg.sock");
        assert_eq!(socket_file_stem("ids", default, default), "ids");

        let one = socket_file_stem("ids", Path::new("/tmp/one.sock"), default);
        let two = socket_file_stem("ids", Path::new("/tmp/two.sock"), default);
        assert!(one.starts_with("ids-"), "{one}");
        assert_ne!(one, two);
    }

    /// The published FNV-1a test values: a change to the hash would lose
    /// every file named by it.
    #[test]
    fn the_hash_is_fnv_1a() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn an_explicit_override_wins_over_everything_else() {
        let path = socket_path(
            Some(Path::new("/tmp/explicit.sock")),
            Some(Path::new("/run/user/501")),
            Some(Path::new("/tmp/t")),
            Some("bruk"),
        );
        assert_eq!(path, Path::new("/tmp/explicit.sock"));
    }

    /// `STEG_SERVER` is also one of `pane_environment`'s five variables,
    /// set to an empty placeholder on every pane today
    /// (`crates/server/src/runtime/start.rs`, pending TASK-1.146) - this
    /// must fall through exactly like `None`, never like a real override
    /// of the empty path itself.
    #[test]
    fn an_empty_explicit_override_is_treated_as_absent() {
        let path = socket_path(
            Some(Path::new("")),
            Some(Path::new("/run/user/501")),
            Some(Path::new("/tmp/t")),
            Some("bruk"),
        );
        assert_eq!(path, Path::new("/run/user/501/steg.sock"));
    }

    #[test]
    fn xdg_runtime_dir_wins_over_tmp_dir_and_the_user_fallback() {
        let path = socket_path(
            None,
            Some(Path::new("/run/user/501")),
            Some(Path::new("/tmp/t")),
            Some("bruk"),
        );
        assert_eq!(path, Path::new("/run/user/501/steg.sock"));
    }

    #[test]
    fn tmp_dir_is_used_when_xdg_runtime_dir_is_not_set() {
        let path = socket_path(None, None, Some(Path::new("/tmp/t")), Some("bruk"));
        assert_eq!(path, Path::new("/tmp/t/steg.sock"));
    }

    #[test]
    fn the_user_fallback_is_used_when_nothing_else_is_set() {
        assert_eq!(
            socket_path(None, None, None, Some("bruk")),
            Path::new("/tmp/steg-bruk.sock")
        );
        assert_eq!(
            socket_path(None, None, None, None),
            Path::new("/tmp/steg-unknown.sock")
        );
    }

    /// `sockaddr_un.sun_path` is 104 bytes on macOS. A real `$TMPDIR` is
    /// usually the longest of the three inputs, so it is the one tested
    /// against the actual limit, with a margin - not a formality.
    #[test]
    fn a_realistic_macos_tmp_dir_stays_well_under_the_104_byte_sockaddr_un_limit() {
        let tmp_dir = Path::new("/var/folders/zz/zyxvpxvq6csfxvn_n0000000000000/T");
        let path = socket_path(None, None, Some(tmp_dir), Some("bruk"));
        let encoded_len = path.to_str().unwrap().len() + 1; // + the NUL terminator
        assert!(
            encoded_len < 104,
            "{} bytes is too close to the 104 byte sockaddr_un.sun_path limit",
            encoded_len
        );
    }
}
