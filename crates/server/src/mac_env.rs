//! The person's language, SSH agent and temporary folder, asked of macOS itself (doc-8 R99).
//!
//! Only a login shell's own files, or the app that starts it, normally put these in an
//! environment, and a server takes nothing from what started it. So each is asked of the
//! program macOS ships for the question, run with an empty environment: the answer is the same
//! whoever started the server. Nothing here logs or reports a value.

use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// How long each question may take. They take tens of milliseconds; one that hangs costs its
/// variable, never the pane.
const TIMEOUT: Duration = Duration::from_secs(2);

/// Where macOS keeps the locales a program can ask for by name.
const LOCALES: &str = "/usr/share/locale";

/// Asks macOS all three questions at once. A variable it has no answer for is left out.
pub fn mac_environment() -> Vec<(OsString, OsString)> {
    let questions: [(&str, JoinHandle<Option<OsString>>); 3] = [
        (
            "LANG",
            thread::spawn(|| {
                let region = answer("/usr/bin/defaults", &["read", "-g", "AppleLocale"], TIMEOUT)?;
                language(region.to_str()?, Path::new(LOCALES))
            }),
        ),
        (
            "SSH_AUTH_SOCK",
            thread::spawn(|| answer("/bin/launchctl", &["getenv", "SSH_AUTH_SOCK"], TIMEOUT)),
        ),
        (
            "TMPDIR",
            thread::spawn(|| answer("/usr/bin/getconf", &["DARWIN_USER_TEMP_DIR"], TIMEOUT)),
        ),
    ];
    questions
        .into_iter()
        .filter_map(|(name, asked)| Some((OsString::from(name), asked.join().ok()??)))
        .collect()
}

/// Adds to `env` each of `mac`'s variables that it does not already set, so a login shell's own
/// choice always wins.
pub fn add_missing(env: &mut Vec<(OsString, OsString)>, mac: Vec<(OsString, OsString)>) {
    for (name, value) in mac {
        if !env.iter().any(|(set, _)| *set == name) {
            env.push((name, value));
        }
    }
}

/// `LANG` for a Mac's region setting: `en_CA.UTF-8` for `en_CA`. `None` when `locales` has no
/// such locale, since programs complain about a `LANG` that does not exist.
fn language(region: &str, locales: &Path) -> Option<OsString> {
    // `en_CA@calendar=...` carries settings a locale's name does not.
    let region = region.split('@').next()?;
    let (language, country) = region.rsplit_once('_')?;
    // `zh-Hans_CN` and `zh_Hans_CN` name a script too.
    let language = language.split(['-', '_']).next()?;
    let name = format!("{language}_{country}.UTF-8");
    locales.join(&name).is_dir().then(|| name.into())
}

/// The one line `program` prints, run with an empty environment. `None` when it cannot be run,
/// fails, prints nothing, or takes longer than `timeout`.
fn answer(program: &str, args: &[&str], timeout: Duration) -> Option<OsString> {
    let mut child = Command::new(program)
        .args(args)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut printed = Vec::new();
        let read = stdout.read_to_end(&mut printed).map(|_| printed);
        // Nobody is listening once the time is up.
        let _ = tx.send(read);
    });
    let printed = rx.recv_timeout(timeout);
    if printed.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().ok()?;
    let printed = printed.ok()?.ok()?;
    let line = OsStr::from_bytes(printed.strip_suffix(b"\n").unwrap_or(&printed));
    (status.success() && !line.is_empty()).then(|| OsString::from_vec(line.as_bytes().to_vec()))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::Path;
    use std::time::{Duration, Instant};

    use super::{LOCALES, add_missing, answer, language};

    const LONG: Duration = Duration::from_secs(20);

    fn var(name: &str, value: &str) -> (OsString, OsString) {
        (name.into(), value.into())
    }

    #[test]
    fn what_the_login_shell_sets_is_kept_and_only_the_rest_is_added() {
        let mut env = vec![var("LANG", "fr_CA.UTF-8"), var("SSH_AUTH_SOCK", "")];
        add_missing(
            &mut env,
            vec![
                var("LANG", "en_CA.UTF-8"),
                var("SSH_AUTH_SOCK", "/agent"),
                var("TMPDIR", "/tmp/"),
            ],
        );
        assert_eq!(
            env,
            [
                var("LANG", "fr_CA.UTF-8"),
                var("SSH_AUTH_SOCK", ""),
                var("TMPDIR", "/tmp/"),
            ]
        );
    }

    #[test]
    fn a_region_becomes_the_utf_8_locale_of_that_name() {
        let named = |region| language(region, Path::new(LOCALES));
        assert_eq!(named("en_CA"), Some("en_CA.UTF-8".into()));
        assert_eq!(named("en_CA@calendar=iso8601"), Some("en_CA.UTF-8".into()));
        assert_eq!(named("zh-Hans_CN"), Some("zh_CN.UTF-8".into()));
        assert_eq!(named("zh_Hans_CN"), Some("zh_CN.UTF-8".into()));
    }

    #[test]
    fn a_region_with_no_locale_gives_no_language() {
        let named = |region| language(region, Path::new(LOCALES));
        assert_eq!(named("en_ZZ"), None);
        assert_eq!(named("en"), None);
        assert_eq!(named(""), None);
    }

    #[test]
    fn an_answer_is_the_line_printed_and_a_failure_or_silence_is_none() {
        let sh = |script| answer("/bin/sh", &["-c", script], LONG);
        assert_eq!(sh("echo 'two words'"), Some("two words".into()));
        assert_eq!(sh("echo no; exit 1"), None);
        assert_eq!(sh("echo"), None);
        assert_eq!(answer("/no/such/program", &[], LONG), None);
    }

    #[test]
    fn a_program_that_hangs_is_given_up_on() {
        let started = Instant::now();
        let got = answer("/bin/sleep", &["60"], Duration::from_millis(50));
        assert_eq!(got, None);
        assert!(started.elapsed() < LONG);
    }
}
