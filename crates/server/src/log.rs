//! The server's log: one line to a record, saying when it started and stopped.
//!
//! A record is a closed set, so no caller can put free text - a label, a
//! command, anything read off a pane - into the file. The file is in the state
//! folder, one to a socket, at most [`LIMIT`] bytes, with one earlier file of
//! the same size beside it. A record that cannot be written is dropped: a
//! logging fault ends no session and stops no server.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use steg_sdk::BuildIdentity;

use crate::state_dir::{self, StateDir};

/// The most either file holds.
const LIMIT: u64 = 1024 * 1024;

/// Why a server that was told to stop, or decided to, did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StopReason {
    Asked,
    Idle,
}

/// What can be logged.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Record<'a> {
    Start {
        pid: u32,
        build: &'a BuildIdentity,
        on_demand: bool,
    },
    Stop(StopReason),
}

/// The one line, newline included, that says `record` happened `at`.
fn line(record: Record<'_>, at: SystemTime) -> String {
    let at = utc(at.duration_since(UNIX_EPOCH).unwrap_or_default());
    match record {
        Record::Start {
            pid,
            build,
            on_demand,
        } => {
            let commit = if build.commit.is_empty() {
                "unknown"
            } else {
                &build.commit
            };
            let changed = build.changed;
            let built = utc(Duration::from_millis(build.built));
            format!(
                "{at} start pid={pid} commit={commit} changed={changed} built={built} \
                 on_demand={on_demand}\n"
            )
        }
        Record::Stop(reason) => {
            let reason = match reason {
                StopReason::Asked => "asked",
                StopReason::Idle => "idle",
            };
            format!("{at} stop reason={reason}\n")
        }
    }
}

/// A time since 1970 as `2026-01-31T23:59:59.999Z`.
fn utc(since_epoch: Duration) -> String {
    let seconds = since_epoch.as_secs();
    let millis = since_epoch.subsec_millis();
    let (days, of_day) = (seconds / 86_400, seconds % 86_400);
    let (hour, minute, second) = (of_day / 3_600, of_day / 60 % 60, of_day % 60);
    // The Gregorian calendar repeats every 146,097 days. Years are counted
    // here from 1 March, so that a leap day is a year's last.
    let days = days + 719_468;
    let (era, of_era) = (days / 146_097, days % 146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let from_march = (5 * of_year + 2) / 153;
    let day = of_year - (153 * from_march + 2) / 5 + 1;
    let month = if from_march < 10 {
        from_march + 3
    } else {
        from_march - 9
    };
    let year = era * 400 + year_of_era + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

/// The log file of the server on one socket.
#[derive(Debug, Clone)]
pub(crate) struct Log {
    folder: PathBuf,
    name: String,
}

impl Log {
    /// The log in `folder` of the server on `socket`, so that servers on
    /// different sockets never share one.
    pub(crate) fn new(folder: &Path, socket: &Path, default_socket: &Path) -> Self {
        let stem = steg_sdk::socket_file_stem("server", socket, default_socket);
        Self {
            folder: folder.to_path_buf(),
            name: format!("{stem}.log"),
        }
    }

    /// Adds `record`, or drops it when it cannot be written. Only the process
    /// that is the server may call this: it can rotate the file.
    pub(crate) fn record(&self, record: Record<'_>) {
        let _ = self.append(&line(record, SystemTime::now()));
    }

    fn append(&self, line: &str) -> Result<(), state_dir::Error> {
        let dir = StateDir::open(&self.folder)?;
        if dir.size(&self.name)?.saturating_add(line.len() as u64) > LIMIT {
            dir.rename(&self.name, &format!("{}.1", self.name))?;
        }
        dir.append(&self.name, line.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::Path;
    use std::time::{Duration, UNIX_EPOCH};

    use steg_sdk::BuildIdentity;

    use super::{LIMIT, Log, Record, StopReason, line, utc};
    use crate::test_support::ScopedTempDir;

    #[test]
    fn a_time_is_written_as_utc() {
        for (millis, written) in [
            (0, "1970-01-01T00:00:00.000Z"),
            (951_782_400_000, "2000-02-29T00:00:00.000Z"),
            (1_704_067_199_999, "2023-12-31T23:59:59.999Z"),
            (1_709_251_200_005, "2024-03-01T00:00:00.005Z"),
            (4_107_542_400_000, "2100-03-01T00:00:00.000Z"),
        ] {
            assert_eq!(utc(Duration::from_millis(millis)), written);
        }
    }

    #[test]
    fn a_start_and_a_stop_are_each_one_line() {
        let build = BuildIdentity {
            commit: Cow::Borrowed("abc123"),
            changed: true,
            built: 1_000,
        };
        let at = UNIX_EPOCH + Duration::from_secs(60);
        let start = Record::Start {
            pid: 42,
            build: &build,
            on_demand: false,
        };

        assert_eq!(
            line(start, at),
            "1970-01-01T00:01:00.000Z start pid=42 commit=abc123 changed=true \
             built=1970-01-01T00:00:01.000Z on_demand=false\n"
        );
        assert_eq!(
            line(Record::Stop(StopReason::Idle), at),
            "1970-01-01T00:01:00.000Z stop reason=idle\n"
        );
    }

    #[test]
    fn many_writes_leave_two_files_each_within_the_limit() {
        let temp = ScopedTempDir::new("log-rotation");
        let folder = temp.path().join("steg");
        let socket = Path::new("/tmp/steg.sock");
        let log = Log::new(&folder, socket, socket);
        let written = "x".repeat(64 * 1024 - 1) + "\n";

        for _ in 0..50 {
            log.append(&written).unwrap();
        }

        let mut names: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["server.log", "server.log.1"]);
        assert_eq!(
            fs::metadata(folder.join("server.log.1")).unwrap().len(),
            LIMIT
        );
        assert!(fs::metadata(folder.join("server.log")).unwrap().len() <= LIMIT);
    }

    #[test]
    fn a_link_where_the_earlier_file_goes_stops_the_log_and_leaves_its_target() {
        let temp = ScopedTempDir::new("log-earlier-link");
        let folder = temp.path().join("steg");
        let socket = Path::new("/tmp/steg.sock");
        let log = Log::new(&folder, socket, socket);
        let full = "x".repeat(usize::try_from(LIMIT).unwrap());
        log.append(&full).unwrap();
        let target = temp.path().join("target");
        fs::write(&target, "theirs").unwrap();
        symlink(&target, folder.join("server.log.1")).unwrap();

        assert!(log.append("one more\n").is_err());

        assert_eq!(fs::read_to_string(&target).unwrap(), "theirs");
        assert_eq!(
            fs::metadata(folder.join("server.log")).unwrap().len(),
            LIMIT
        );
    }

    #[test]
    fn only_the_default_socket_has_the_bare_file_name() {
        let folder = Path::new("/state");
        let default = Path::new("/tmp/t/steg.sock");
        // What a pane's `STEG_SERVER` names: the default, given outright.
        let explicit = Path::new("/tmp/t/steg.sock");

        assert_eq!(Log::new(folder, default, default).name, "server.log");
        assert_eq!(Log::new(folder, explicit, default).name, "server.log");
        let other = Log::new(folder, Path::new("/tmp/other.sock"), default).name;
        assert!(
            other.starts_with("server-") && other.ends_with(".log"),
            "{other}"
        );
    }
}
