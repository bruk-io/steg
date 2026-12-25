//! Holds one pane's own thread for as long as a test wants, by way of the pseudo-terminal: the
//! launcher here runs real programs, and a resize to [`HOLDING_SIZE`] does not return until it is
//! let go. A pane resizes its pseudo-terminal on its own thread, so that thread is really stopped,
//! with whatever is asked of the pane queued behind it, and nothing in the server is there for
//! the test.
//!
//! The crate's own unit tests include this file too, so whatever includes it brings in the
//! server's types.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use super::{Error, LaunchSpec, ProgramLauncher, RealLauncher, SpawnedProgram};

/// The size, in columns and rows, that holds a pane resized to it. No other test's size.
pub(crate) const HOLDING_SIZE: (u16, u16) = (123, 45);

#[derive(Default)]
pub(crate) struct HoldingLauncher {
    real: RealLauncher,
    hold: Arc<Hold>,
}

#[derive(Default)]
struct Hold {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum State {
    #[default]
    Waiting,
    Held,
    LetGo,
}

impl HoldingLauncher {
    /// Returns once a pane's thread is held.
    ///
    /// # Panics
    /// If none is within ten seconds.
    pub(crate) fn wait_until_held(&self) {
        let state = self.hold.state.lock();
        let (state, _) = self
            .hold
            .changed
            .wait_timeout_while(
                state.unwrap_or_else(PoisonError::into_inner),
                Duration::from_secs(10),
                |state| *state == State::Waiting,
            )
            .unwrap_or_else(PoisonError::into_inner);
        assert!(*state == State::Held, "no pane's thread was held");
    }

    /// Lets the held thread go on. Nothing is held after this.
    pub(crate) fn let_go(&self) {
        *self
            .hold
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = State::LetGo;
        self.hold.changed.notify_all();
    }
}

impl Hold {
    fn wait(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if *state == State::Waiting {
            *state = State::Held;
            self.changed.notify_all();
        }
        drop(
            self.changed
                .wait_while(state, |state| *state != State::LetGo)
                .unwrap_or_else(PoisonError::into_inner),
        );
    }
}

impl ProgramLauncher for HoldingLauncher {
    fn spawn(&self, spec: &LaunchSpec) -> Result<SpawnedProgram, Error> {
        let spawned = self.real.spawn(spec)?;
        let hold = Arc::clone(&self.hold);
        let resize = spawned.resize;
        Ok(SpawnedProgram {
            resize: Box::new(move |cols, rows| {
                if (cols, rows) == HOLDING_SIZE {
                    hold.wait();
                }
                resize(cols, rows)
            }),
            ..spawned
        })
    }
}
