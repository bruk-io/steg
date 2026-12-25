//! What follows the reply of a method that streams events (`event.watch`):
//! one JSON object per line, until interrupted, `--timeout`, or the end of
//! the connection (doc-2 sections 3, 5 and 6).

use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use steg_sdk::{Connection, Incoming};

use super::console::{Printed, print_to};

/// Why a watch ended by itself. An interruption ends the process instead.
#[derive(Debug)]
pub(super) enum Ended {
    TimedOut,
    /// Whoever was reading the output has gone.
    ReaderGone,
    /// The output could not be written, and standard error says why.
    OutputFailed,
    Failed(std::io::Error),
}

/// Takes `timeout` out of `params`. The time is this client's to keep: the
/// server has no way to end a subscription, and one started before the
/// parameter existed would refuse it.
///
/// # Errors
/// The message for a bad usage: a negative number of seconds.
pub(super) fn take_timeout(params: &mut Map<String, Value>) -> Result<Option<u64>, String> {
    let Some(seconds) = params.remove("timeout") else {
        return Ok(None);
    };
    seconds
        .as_u64()
        .map(Some)
        .ok_or_else(|| "a watch's own --timeout must not be negative".into())
}

/// Prints every event `connection` receives to `out`, those that arrived
/// with the reply first.
pub(super) fn follow(
    stream: &mut UnixStream,
    connection: &mut Connection,
    out: &mut impl Write,
    timeout: Option<u64>,
) -> Ended {
    // A time too far off to be represented is no limit.
    let deadline =
        timeout.and_then(|seconds| Instant::now().checked_add(Duration::from_secs(seconds)));
    let mut buf = [0_u8; 65536];
    loop {
        // Before each event too, so that a steady flow cannot outlast it.
        let remaining = deadline.map(|at| at.saturating_duration_since(Instant::now()));
        if remaining == Some(Duration::ZERO) {
            return Ended::TimedOut;
        }
        match connection.poll() {
            // An event newer than this build is still an event.
            Some(Incoming::Event { name, body } | Incoming::UnknownEvent { name, body }) => {
                let line = format!("{}\n", json!({ "event": name, "data": body }));
                match print_to(out, line.as_bytes()) {
                    Printed::All => continue,
                    Printed::ReaderGone => return Ended::ReaderGone,
                    Printed::Failed => return Ended::OutputFailed,
                }
            }
            Some(Incoming::Malformed(message)) => {
                return Ended::Failed(std::io::Error::other(message));
            }
            Some(_) => continue,
            None => {}
        }
        if let Err(err) = stream.set_read_timeout(remaining) {
            return Ended::Failed(err);
        }
        match stream.read(&mut buf) {
            Ok(0) => {
                return Ended::Failed(std::io::Error::other("the server closed the connection"));
            }
            Ok(n) => connection.receive(&buf[..n]),
            Err(err)
                if matches!(
                    err.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) => {}
            Err(err) => return Ended::Failed(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::os::unix::net::UnixStream;

    use serde_json::json;
    use steg_sdk::{Connection, WireRole, description};

    use super::{Ended, follow};

    /// Output whose reader takes a number of lines and then goes away.
    struct Reader {
        takes: usize,
        read: String,
    }

    impl Write for Reader {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if self.takes == 0 {
                return Err(std::io::ErrorKind::BrokenPipe.into());
            }
            self.takes -= 1;
            self.read.push_str(&String::from_utf8_lossy(bytes));
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// A client that has already received `count` bells, and its socket.
    fn with_events_received(count: usize) -> (Connection, UnixStream, UnixStream) {
        let mut connection = Connection::new(WireRole::Client, description());
        for pane in 0..count {
            connection.receive(&Connection::emit_event(
                "pane.bell",
                json!({ "pane": pane }),
            ));
        }
        let (ours, theirs) = UnixStream::pair().expect("a socket pair");
        (connection, ours, theirs)
    }

    #[test]
    fn events_that_came_with_the_reply_are_printed_without_waiting_for_more() {
        let (mut connection, mut stream, _server) = with_events_received(2);
        let mut out = Reader {
            takes: 1,
            read: String::new(),
        };
        let ended = follow(&mut stream, &mut connection, &mut out, None);
        assert!(matches!(ended, Ended::ReaderGone));
        assert_eq!(
            out.read,
            "{\"event\":\"pane.bell\",\"data\":{\"pane\":0}}\n"
        );
    }

    #[test]
    fn events_still_to_print_do_not_outlast_the_timeout() {
        let (mut connection, mut stream, _server) = with_events_received(2);
        let mut out = Reader {
            takes: 2,
            read: String::new(),
        };
        let ended = follow(&mut stream, &mut connection, &mut out, Some(0));
        assert!(matches!(ended, Ended::TimedOut));
        assert!(out.read.is_empty());
    }
}
