//! The clock the cursor dissolve's phase is read from (doc-16 R8, this intent's own spec):
//! a seam in the app's own code, not test-only code. In the shipped app it is
//! [`SystemClock`], which always returns the real [`Instant::now()`]; under a scenario, a
//! scenario-only implementation (never defined here - this module names only the trait and
//! the shipped app's own default) holds or advances it instead, so a scripted run reaches
//! the dissolve's phase deterministically rather than drifting with real time.

use std::time::Instant;

/// A source of the current instant. The one thing `CursorFadeState` reads time from,
/// instead of calling `Instant::now()` directly, so what it reads can be swapped for
/// something other than the wall clock.
pub trait Clock {
    /// The current instant, as this clock sees it.
    fn now(&self) -> Instant;
}

/// The wall clock: the shipped app's own default. Its one `Clock` impl calls
/// `Instant::now()` and nothing else, so the dissolve looks and behaves exactly as it does
/// today.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}
