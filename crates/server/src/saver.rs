//! The thread that writes the layout (`restore-layout-after-restart` R6, R24).
//!
//! Whoever changes the layout hands the new arrangement over and goes on: no
//! write is waited for. Only the newest one waiting is kept, so a slow disk
//! never builds up a queue, and one thread does every write, so an older
//! arrangement never lands over a newer one.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use steg_kernel::Arrangement;

/// What the thread has been given and not yet taken.
#[derive(Default)]
struct Next {
    arrangement: Option<Arrangement>,
    finished: bool,
}

#[derive(Default)]
struct Shared {
    next: Mutex<Next>,
    given: Condvar,
    /// Why the last write failed. `None` when it worked.
    failure: Mutex<Option<String>>,
}

impl Shared {
    fn next(&self) -> MutexGuard<'_, Next> {
        self.next.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn failure(&self) -> MutexGuard<'_, Option<String>> {
        self.failure.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Writes the newest arrangement it has been sent.
pub(crate) struct Saver {
    shared: Arc<Shared>,
    thread: JoinHandle<()>,
    /// The last one sent, so that only a change is written. A write that
    /// failed is so tried again at the next change.
    sent: Arrangement,
}

impl Saver {
    /// Starts the thread, which writes with `write`. Nothing is written until
    /// an arrangement differs from an empty one.
    ///
    /// # Panics
    ///
    /// When the OS refuses a new thread, as for the runtime's own.
    pub(crate) fn start<W>(write: W) -> Self
    where
        W: Fn(&Arrangement) -> Result<(), String> + Send + 'static,
    {
        let shared = Arc::new(Shared::default());
        let for_thread = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("steg-saver".to_string())
            .spawn(move || write_each(&for_thread, write))
            .expect("spawning the one saver thread");
        Self {
            shared,
            thread,
            sent: Arrangement::default(),
        }
    }

    /// Has `arrangement` written, if it is not the one last sent. Never waits
    /// for a write.
    pub(crate) fn send(&mut self, arrangement: Arrangement) {
        if arrangement == self.sent {
            return;
        }
        self.sent = arrangement.clone();
        self.shared.next().arrangement = Some(arrangement);
        self.shared.given.notify_one();
    }

    /// Why the last write failed, if it did.
    pub(crate) fn failure(&self) -> Option<String> {
        self.shared.failure().clone()
    }

    /// Writes `last`, changed or not, and ends the thread, waiting for no
    /// longer than `bound`. A write that never returns is left behind: the old
    /// file is whole until a rename.
    pub(crate) fn finish(self, last: Arrangement, bound: Duration) {
        {
            let mut next = self.shared.next();
            next.arrangement = Some(last);
            next.finished = true;
        }
        self.shared.given.notify_one();
        let _ = crate::pane::join_with_bound(self.thread, bound);
    }
}

fn write_each(shared: &Shared, write: impl Fn(&Arrangement) -> Result<(), String>) {
    loop {
        let arrangement = {
            let mut next = shared
                .given
                .wait_while(shared.next(), |next| {
                    next.arrangement.is_none() && !next.finished
                })
                .unwrap_or_else(PoisonError::into_inner);
            next.arrangement.take()
        };
        // Nothing left to write, and no more is coming.
        let Some(arrangement) = arrangement else {
            return;
        };
        let written = write(&arrangement);
        *shared.failure() = written.err();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::mpsc;
    use std::time::Duration;

    use serde_json::{Value, json};
    use steg_sdk::{Request, Response};

    use crate::pty::RealLauncher;
    use crate::random::RealRandom;
    use crate::runtime::{LoginShell, Runtime};
    use crate::test_support::run_bounded;

    const BOUND: Duration = Duration::from_secs(20);

    fn call(runtime: &Runtime, method: &str, params: Value) -> Value {
        let request = Request {
            method: method.to_string(),
            params: params.as_object().unwrap().clone(),
        };
        let context = crate::dispatch::Context::none();
        match runtime.handle(&steg_sdk::description(), &context, &request) {
            Response::Ok(value) => value,
            Response::Error(error) => panic!("{method}: {error:?}"),
        }
    }

    #[test]
    fn a_write_that_never_returns_holds_nothing_up() {
        let mut runtime = Runtime::new(
            Arc::new(RealLauncher::default()),
            LoginShell {
                argv0: "/bin/sh".to_string(),
                home: "/tmp".to_string(),
                user: None,
                base_env: vec![("PATH".into(), "/usr/bin:/bin".into())],
            },
            Duration::from_millis(200),
            Duration::from_millis(1),
            Arc::new(RealRandom::default()),
        );
        let (begun, has_begun) = mpsc::channel();
        // Held to the end of the test, so that the write stays stuck.
        let (release, stuck) = mpsc::channel::<()>();
        let stuck = std::sync::Mutex::new(stuck);
        runtime.save_layout_with(move |_| {
            let _ = begun.send(());
            let _ = stuck.lock().map(|stuck| stuck.recv());
            Ok(())
        });

        let runtime = run_bounded("requests and a stop", BOUND, move || {
            call(
                &runtime,
                "session.new",
                json!({"program": ["sh", "-c", "cat"]}),
            );
            has_begun.recv_timeout(BOUND).expect("a write began");
            let sessions = call(&runtime, "session.list", json!({}));
            let session = sessions[0]["id"].as_str().expect("an id").to_owned();
            let tabs = call(&runtime, "tab.list", json!({"target": session}));
            let pane = format!("@{}", tabs[0]["current_pane"].as_str().expect("an id"));

            call(
                &runtime,
                "pane.send",
                json!({"target": pane, "text": "echoed-back"}),
            );
            loop {
                let captured = call(&runtime, "pane.capture", json!({"target": pane}));
                if captured.to_string().contains("echoed-back") {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            runtime.stop();
            runtime
        });

        drop(runtime);
        drop(release);
    }
}
