//! The clock trait, for code whose tests move time by hand.

use std::fmt;
use std::time::{Duration, Instant, SystemTime};

#[cfg(test)]
mod tests;

/// A source of the time. A library or server that keeps ages or deadlines
/// takes a clock so its tests can pass a `ManualClock` (behind the `testing`
/// feature) and advance time without sleeping.
pub trait Clock: Send + Sync + fmt::Debug {
    /// Returns the monotonic clock's reading now, for ages and deadlines
    /// kept in memory.
    fn now(&self) -> Instant;

    /// Returns the wall clock's reading now, for times that are stored or
    /// shown.
    fn wall(&self) -> SystemTime;

    /// Returns the time that has passed since `earlier`, or zero when
    /// `earlier` is ahead of `now`.
    fn since(&self, earlier: Instant) -> Duration {
        self.now().saturating_duration_since(earlier)
    }

    /// Returns the time left before `deadline`, or zero once it has passed.
    fn left(&self, deadline: Instant) -> Duration {
        deadline.saturating_duration_since(self.now())
    }

    /// Returns the instant `wait` from now, capping overflow at a century.
    fn deadline_in(&self, wait: Duration) -> Instant {
        crate::add_deadline(self.now(), wait)
    }
}

/// The system's monotonic clock and wall clock.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn wall(&self) -> SystemTime {
        SystemTime::now()
    }
}
