//! A reading of both clocks, for ages kept in memory.

use std::time::{Duration, Instant, SystemTime};

use crate::Clock;

#[cfg(test)]
mod tests;

/// A reading of the monotonic clock and the wall clock, taken together,
/// for an age kept in memory, such as how long a fetched key has been
/// held.
///
/// [`Moment::age_at`] counts the larger of the two times elapsed. A wall
/// clock set back therefore never makes an age smaller than the time that
/// passed on the monotonic clock. A suspend, which the monotonic clock does
/// not count on Linux and macOS, and a wall clock set forward both make an
/// age larger, so a holder that refuses old values refuses sooner, never
/// later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    instant: Instant,
    wall: SystemTime,
}

impl Moment {
    /// Returns the reading of the system's clocks now.
    #[must_use]
    pub fn now() -> Self {
        Self::of(&crate::SystemClock)
    }

    /// Returns the reading of `clock` now, such as a `ManualClock` in a
    /// test.
    #[must_use]
    pub fn of(clock: &(impl Clock + ?Sized)) -> Self {
        Self {
            instant: clock.now(),
            wall: clock.wall(),
        }
    }

    /// Returns the age of this reading at the `later` one: the larger of
    /// the monotonic time and the wall-clock time from `self` to `later`.
    /// A clock that moved back counts as no time on that clock, so the age
    /// is zero when `later` was read before `self` on both clocks.
    #[must_use]
    pub fn age_at(self, later: Self) -> Duration {
        let monotonic = later.instant.saturating_duration_since(self.instant);
        let wall = later.wall.duration_since(self.wall).unwrap_or_default();
        monotonic.max(wall)
    }
}
