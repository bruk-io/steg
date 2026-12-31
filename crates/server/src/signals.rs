//! `SIGTERM`, `SIGINT` and `SIGHUP` stop the server as `server.stop` does, so that the
//! layout is written first (`restore-layout-after-restart` R6).
//!
//! They are blocked rather than handled, and one thread waits for them. A thread inherits
//! the mask of the one that starts it, so they are blocked before there is any other. Only
//! the `server start` command asks for this: [`crate::run`] does not, so a test that runs a
//! server keeps its own signals.

use std::io;
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::thread;

use nix::sys::signal::{SigHandler, SigSet, Signal, signal};

use crate::listen::Stopper;

const STOPPING: [Signal; 3] = [Signal::SIGTERM, Signal::SIGINT, Signal::SIGHUP];

fn stopping() -> SigSet {
    STOPPING.into_iter().collect()
}

/// The stop signals, blocked and so held until something waits for them.
#[derive(Debug)]
pub struct StopSignals(SigSet);

impl StopSignals {
    /// Blocks the stop signals in this thread and in every one it starts from now on. Call
    /// it before any thread is started: a thread without the block would be ended by one.
    ///
    /// With `keep_ignored`, one that was inherited as ignored stays ignored and stops
    /// nothing: `nohup` and a shell's background job ask that of a server a person starts.
    /// A server started on demand takes no such request from the client that happened to
    /// start it, and stops on all three.
    ///
    /// # Errors
    ///
    /// What the operating system says when it refuses.
    pub fn block(keep_ignored: bool) -> io::Result<Self> {
        let set = stopping();
        set.thread_block()?;
        for stop in STOPPING {
            // An ignored one is thrown away instead of held, so the default is set.
            // Setting it is also the way to read what was inherited.
            // SAFETY: the default disposition runs no code of this process's.
            let inherited = unsafe { signal(stop, SigHandler::SigDfl) }?;
            if keep_ignored && inherited == SigHandler::SigIgn {
                // SAFETY: ignoring a signal runs no code of this process's.
                unsafe { signal(stop, SigHandler::SigIgn) }?;
            }
        }
        Ok(Self(set))
    }

    /// Waits on a thread of its own for the first of them, then stops `stopper`. One that
    /// arrived since [`StopSignals::block`] counts.
    ///
    /// # Errors
    ///
    /// When the thread cannot be started.
    pub fn stop(self, stopper: Stopper) -> io::Result<()> {
        thread::Builder::new()
            .name("steg-signals".to_string())
            .spawn(move || {
                if self.0.wait().is_ok() {
                    stopper.stop();
                }
            })
            .map(drop)
    }
}

/// Has `command`'s program start with the stop signals open. `std` hands a child the mask of
/// the thread that starts it, and what a login profile leaves running must not inherit the
/// block. A pane's program needs none of this: `portable-pty` clears its mask.
pub(crate) fn unblocked(command: &mut Command) -> &mut Command {
    let set = stopping();
    // SAFETY: between the fork and the exec this only changes the child's own signal mask,
    // which is safe to do there, and allocates nothing.
    unsafe { command.pre_exec(move || set.thread_unblock().map_err(io::Error::from)) }
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;
    use std::process::Command;

    use nix::libc;

    use super::{stopping, unblocked};

    #[test]
    fn a_child_started_unblocked_is_ended_by_a_stop_signal_its_parent_blocks() {
        // This test's own thread only.
        stopping().thread_block().unwrap();
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "kill -TERM $$; exit 0"]);

        let status = unblocked(&mut command).status().unwrap();

        stopping().thread_unblock().unwrap();
        assert_eq!(status.signal(), Some(libc::SIGTERM));
    }
}
