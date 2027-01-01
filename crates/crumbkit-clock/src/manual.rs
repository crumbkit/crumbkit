//! The clock that a test moves by hand.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

use crate::Clock;

#[cfg(test)]
mod tests;

/// A clock that starts at the system time and stands still until a test
/// calls [`ManualClock::advance`]. Clones share one time, so a test keeps a
/// clone and moves the clock that the code under test holds.
///
/// `now` and `wall` each read the shared time on their own, so a reading of
/// both can straddle an advance that another thread makes between them.
///
/// It needs the `testing` feature, which a crate turns on for its tests
/// alone:
///
/// ```toml
/// [dev-dependencies]
/// crumbkit-clock = { version = "0.9", features = ["testing"] }
/// ```
#[derive(Debug, Clone)]
pub struct ManualClock {
    start: Instant,
    start_wall: SystemTime,
    /// The nanoseconds that tests have moved the clock forward, shared by
    /// every clone. An atomic keeps a read free of locks.
    passed: Arc<AtomicU64>,
}

impl ManualClock {
    /// Returns a clock set to the system time now.
    #[must_use]
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            start_wall: SystemTime::now(),
            passed: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Moves the monotonic time and the wall time forward by `by`, for this
    /// clock and every clone of it.
    ///
    /// The clock counts up to about 584 years in nanoseconds. An advance
    /// that would take it past that, or past what an [`Instant`] or a
    /// [`SystemTime`] can hold, leaves the clock where it was.
    pub fn advance(&self, by: Duration) {
        let Ok(by) = u64::try_from(by.as_nanos()) else {
            return;
        };
        // A compare-and-swap loop stands in for `AtomicU64::fetch_update`,
        // which the toolchain deprecates and whose replacement is newer than
        // the crate's minimum Rust version.
        let mut passed = self.passed.load(Ordering::SeqCst);
        loop {
            let Some(next) = passed
                .checked_add(by)
                .filter(|next| self.at(Duration::from_nanos(*next)).is_some())
            else {
                return;
            };
            match self.passed.compare_exchange_weak(
                passed,
                next,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => return,
                Err(current) => passed = current,
            }
        }
    }

    /// The two readings `passed` after the start, or `None` when either
    /// clock cannot hold them.
    fn at(&self, passed: Duration) -> Option<(Instant, SystemTime)> {
        Some((
            self.start.checked_add(passed)?,
            self.start_wall.checked_add(passed)?,
        ))
    }

    /// The two readings now. `advance` stores only a time that both clocks
    /// can hold, so the start is a fallback that no read reaches.
    fn read(&self) -> (Instant, SystemTime) {
        let passed = Duration::from_nanos(self.passed.load(Ordering::SeqCst));
        self.at(passed).unwrap_or((self.start, self.start_wall))
    }
}

impl Default for ManualClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Instant {
        self.read().0
    }

    fn wall(&self) -> SystemTime {
        self.read().1
    }
}
