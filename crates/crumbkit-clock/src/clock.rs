//! The clock trait, for code whose tests move time by hand.

use std::fmt;
use std::time::{Instant, SystemTime};

#[cfg(test)]
mod tests;

/// A source of the time. A library or a server that keeps ages or deadlines
/// takes a clock, so its tests can pass a `ManualClock`, behind the
/// `testing` feature, and move time without sleeping.
/// [`SystemClock`] reads the system's clocks.
pub trait Clock: Send + Sync + fmt::Debug {
    /// Returns the monotonic clock's reading now, for ages and deadlines
    /// kept in memory.
    fn now(&self) -> Instant;

    /// Returns the wall clock's reading now, for times that are stored or
    /// shown.
    fn wall(&self) -> SystemTime;
}

/// The system's monotonic clock and wall clock, which [`crate::now`] and
/// [`crate::wall`] read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        crate::now()
    }

    fn wall(&self) -> SystemTime {
        crate::wall()
    }
}
