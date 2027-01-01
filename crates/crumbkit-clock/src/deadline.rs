//! The deadline by which a piece of work must end.

use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// An instant on the monotonic clock by which a piece of work, such as a
/// request or one call that it makes, must end. A deadline never panics:
/// the time left is zero once it has passed, and a wait too long for an
/// [`Instant`] gives a deadline a century ahead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Deadline(Instant);

impl Deadline {
    /// Returns the deadline `wait` from now.
    #[must_use]
    pub fn after(wait: Duration) -> Self {
        Self(crate::add_deadline(Instant::now(), wait))
    }

    /// Returns the deadline at `instant`.
    #[must_use]
    pub const fn at(instant: Instant) -> Self {
        Self(instant)
    }

    /// Returns the time left before the deadline, or zero once it has
    /// passed.
    #[must_use]
    pub fn left(self) -> Duration {
        self.0.saturating_duration_since(Instant::now())
    }

    /// Returns whether the deadline has passed. A deadline at the present
    /// instant has passed, because it leaves no time.
    #[must_use]
    pub fn passed(self) -> bool {
        self.left().is_zero()
    }

    /// Returns whichever of the two deadlines comes first, such as a call's
    /// own limit and the deadline of the request that makes it.
    #[must_use]
    pub fn earlier(self, other: Self) -> Self {
        self.min(other)
    }

    /// Returns the deadline's instant on the monotonic clock.
    #[must_use]
    pub const fn instant(self) -> Instant {
        self.0
    }
}
