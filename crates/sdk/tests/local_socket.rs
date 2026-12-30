//! AC #3: "The optional local-socket provider connects to a running
//! server, and with none running starts one by running the steg binary and
//! waits for its socket; it can be told not to start one." Against a
//! plain listener and a fixture binary in a temp path - no real `steg`
//! binary, no network.
//!
//! An integration test, not a unit test inside `local_socket.rs`:
//! `CARGO_BIN_EXE_<name>` (to find the fixture binary's compiled path) is
//! only set for a test under `tests/`, not for the lib crate's own
//! `#[cfg(test)]` unit tests - found while building this.

#![cfg(feature = "local-socket")]
#![expect(
    clippy::disallowed_types,
    clippy::disallowed_methods,
    reason = "R103: this integration test proves the local-socket provider by binding a \
              real listener and timing a real spawn failure, same as the one production \
              module it tests (`crates/sdk/src/local_socket.rs`) is already allowed to do - \
              a test cannot prove socket-finding/starting behaviour without touching a \
              socket, a timer, or (to build a non-executable fixture file) the filesystem. \
              Kept to this test file, which exists only to exercise that one module."
)]

use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use steg_sdk::{ConnectError, ConnectOptions, connect};

fn fixture_binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_fake-server-for-tests"))
}

/// A path that does not exist at all, so a test asserting "nothing was
/// spawned" can tell: if the provider tried to spawn it, that attempt
/// itself would fail distinctly rather than `connect` just happening to
/// succeed another way.
fn binary_path_that_does_not_exist() -> PathBuf {
    PathBuf::from("/nonexistent/should-not-run")
}

/// A real file that exists but is not executable (no execute bit) - the
/// other half of "the binary cannot be executed", distinct from a path
/// that does not exist at all. Removed on drop - including when the test
/// panics, since unwinding still runs destructors - so a failing test
/// leaves nothing behind in the real `TMPDIR` either.
struct NonExecutableFile {
    path: PathBuf,
}

impl NonExecutableFile {
    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for NonExecutableFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn binary_that_exists_but_is_not_executable() -> NonExecutableFile {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let suffix = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "steg-sdk-test-not-executable-{}-{suffix}",
        std::process::id()
    ));
    std::fs::write(&path, b"not a program").expect("writing the fixture file should succeed");
    NonExecutableFile { path }
}

/// A new directory with room for one socket, removed with what is in it when the test ends,
/// passed or failed. A name of the process's id alone would come round again, and a socket
/// left under it by an earlier run would refuse this one's `bind`.
struct SocketDir(PathBuf);

impl SocketDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        loop {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("steg-sdk-{}-{n}", std::process::id()));
            match std::fs::create_dir(&path) {
                Ok(()) => return Self(path),
                // Left by a process that was killed: the next name.
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => panic!("{}: {error}", path.display()),
            }
        }
    }

    fn socket(&self) -> PathBuf {
        self.0.join("s.sock")
    }
}

impl Drop for SocketDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn connects_without_spawning_when_a_listener_is_already_bound() {
    let dir = SocketDir::new();
    let socket_path = dir.socket();
    let _listener = UnixListener::bind(&socket_path).unwrap();

    let options = ConnectOptions {
        binary: binary_path_that_does_not_exist(),
        socket_path: Some(socket_path),
        autostart: true,
        connect_timeout: Duration::from_millis(200),
    };
    assert!(connect(&options).is_ok());
}

#[test]
fn refuses_to_start_one_when_autostart_is_false() {
    let dir = SocketDir::new();
    let options = ConnectOptions {
        binary: binary_path_that_does_not_exist(),
        socket_path: Some(dir.socket()),
        autostart: false,
        connect_timeout: Duration::from_millis(200),
    };
    assert!(matches!(
        connect(&options),
        Err(ConnectError::NoServerRunning)
    ));
}

/// The listener is made and left by a process of its own. One made here and dropped can
/// outlive the drop: the tests beside this one spawn processes, and a child holds a copy of
/// every descriptor until its exec, so for that moment the socket still accepts.
#[test]
fn a_socket_its_server_left_behind_is_no_server() {
    let dir = SocketDir::new();
    let socket_path = dir.socket();
    let left = Command::new(fixture_binary())
        .env("STEG_SERVER", &socket_path)
        .env("STEG_FAKE_SERVER_LEAVES", "1")
        .status()
        .unwrap();
    assert!(left.success(), "{left}");
    // A path with nothing at it is no server too, and is not what this is about.
    assert!(socket_path.exists());
    let options = ConnectOptions {
        binary: binary_path_that_does_not_exist(),
        socket_path: Some(socket_path),
        autostart: false,
        connect_timeout: Duration::from_secs(2),
    };
    assert!(matches!(
        connect(&options),
        Err(ConnectError::NoServerRunning)
    ));
}

#[test]
fn a_server_that_cannot_be_reached_is_not_reported_as_none_running() {
    let dir = SocketDir::new();
    let socket_path = dir.socket();
    let _listener = UnixListener::bind(&socket_path).unwrap();
    std::fs::set_permissions(&socket_path, std::fs::Permissions::from_mode(0o000)).unwrap();
    let options = ConnectOptions {
        binary: binary_path_that_does_not_exist(),
        socket_path: Some(socket_path),
        autostart: false,
        connect_timeout: Duration::from_secs(2),
    };
    let result = connect(&options);
    assert!(
        matches!(&result, Err(ConnectError::Io(err)) if err.kind() == ErrorKind::PermissionDenied),
        "{result:?}"
    );
}

#[test]
fn starts_one_and_waits_when_nothing_is_listening_and_autostart_is_true() {
    let dir = SocketDir::new();
    let options = ConnectOptions {
        binary: fixture_binary(),
        socket_path: Some(dir.socket()),
        autostart: true,
        connect_timeout: Duration::from_secs(5),
    };
    assert!(connect(&options).is_ok());
}

#[test]
fn gives_up_with_a_timeout_when_nothing_ever_binds() {
    let dir = SocketDir::new();
    // A real, spawnable program that ends at once, successfully and without
    // touching the socket: a start that found a server already there exits
    // 0 too, so it is no reason to stop waiting for one.
    let options = ConnectOptions {
        binary: PathBuf::from("/usr/bin/true"),
        socket_path: Some(dir.socket()),
        autostart: true,
        connect_timeout: Duration::from_millis(100),
    };
    assert!(matches!(connect(&options), Err(ConnectError::Timeout)));
}

/// Review finding: `ConnectError::Spawn` was never exercised through
/// `connect()` itself. With `autostart` on and nothing listening, a
/// `binary` path that does not exist at all fails at `spawn()`, which
/// `connect()` is documented to return promptly rather than waiting out
/// `connect_timeout` for - proved here with a generous five-second
/// timeout and an assertion that this returns in well under a second of
/// it.
#[test]
fn spawn_fails_promptly_when_the_binarys_path_does_not_exist() {
    let dir = SocketDir::new();
    let options = ConnectOptions {
        binary: binary_path_that_does_not_exist(),
        socket_path: Some(dir.socket()),
        autostart: true,
        connect_timeout: Duration::from_secs(5),
    };
    let started = Instant::now();
    let result = connect(&options);
    let elapsed = started.elapsed();
    assert!(matches!(result, Err(ConnectError::Spawn(_))));
    assert!(
        elapsed < Duration::from_secs(1),
        "connect() took {elapsed:?} to fail - it should know as soon as spawn() does, not \
         wait out the 5 second connect_timeout"
    );
}

/// The other half of "the binary cannot be executed": a real file that
/// exists but has no execute bit, distinct from a path that is not there
/// at all.
#[test]
fn spawn_fails_when_the_binary_exists_but_is_not_executable() {
    let dir = SocketDir::new();
    let fixture = binary_that_exists_but_is_not_executable();
    let options = ConnectOptions {
        binary: fixture.path().to_path_buf(),
        socket_path: Some(dir.socket()),
        autostart: true,
        connect_timeout: Duration::from_secs(5),
    };
    assert!(matches!(connect(&options), Err(ConnectError::Spawn(_))));
}

/// A spawned server that gives up says why, and its reason arrives at once
/// rather than as a timeout. `/bin/ls` stands in for it: given `server start
/// --on-demand` it fails and says so on standard error.
#[test]
fn a_server_that_gives_up_is_reported_promptly_in_its_own_words() {
    let dir = SocketDir::new();
    let options = ConnectOptions {
        binary: PathBuf::from("/bin/ls"),
        socket_path: Some(dir.socket()),
        autostart: true,
        connect_timeout: Duration::from_secs(60),
    };
    let result = connect(&options);
    assert!(
        matches!(&result, Err(ConnectError::StartFailed(reason)) if reason.contains("server")),
        "{result:?}"
    );
}
