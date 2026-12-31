// The crate docs are the README, so its example runs as a doctest. The
// definitions below come first, so rustdoc uses them for the README's labels
// (ADR-0013).
//! [`now`]: crate::now
//! [`wall`]: crate::wall
//! [`since`]: crate::since
//! [`left`]: crate::left
//! [`deadline_in`]: crate::deadline_in
//! [`pause`]: crate::pause
//! [`Clock`]: crate::Clock
//! [`SystemClock`]: crate::SystemClock
//! [`Deadline`]: crate::Deadline
//! [`Moment`]: crate::Moment
//! [ADR-0295]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/clock/0295-the-clock-crate.md
//! [ADR-0296]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/clock/0296-a-clock-trait-and-a-manual-clock.md
//! [ADR-0322]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/clock/0322-deadline-moment-and-a-request-deadline.md
// docs.rs builds the docs on nightly with `--cfg docsrs`, and rustdoc's
// `doc_cfg` then marks the items that a feature adds.
#![cfg_attr(docsrs, feature(doc_cfg))]
#![doc = include_str!("../README.md")]

use std::thread;
use std::time::{Duration, Instant, SystemTime};

mod clock;
mod deadline;
#[cfg(feature = "testing")]
mod manual;
mod moment;
#[cfg(feature = "task")]
#[cfg_attr(docsrs, doc(cfg(feature = "task")))]
pub mod task;

pub use crate::clock::{Clock, SystemClock};
pub use crate::deadline::Deadline;
#[cfg(feature = "testing")]
#[cfg_attr(docsrs, doc(cfg(feature = "testing")))]
pub use crate::manual::ManualClock;
pub use crate::moment::Moment;

#[cfg(test)]
mod tests;

/// The furthest deadline that [`deadline_in`] gives: a century from now.
const FURTHEST: Duration = Duration::from_secs(100 * 365 * 24 * 60 * 60);

/// Returns the monotonic clock's reading now, against which a wait checks
/// its deadline and an operation measures how long it took.
#[must_use]
pub fn now() -> Instant {
    Instant::now()
}

/// Returns the wall clock's reading now, which a record stamps as the time
/// something happened.
#[must_use]
pub fn wall() -> SystemTime {
    SystemTime::now()
}

/// Returns the time that has passed since `earlier` on the monotonic clock,
/// or zero when `earlier` has not come yet.
#[must_use]
pub fn since(earlier: Instant) -> Duration {
    now().saturating_duration_since(earlier)
}

/// Returns the time left before `deadline` on the monotonic clock, or zero
/// once it has passed.
#[must_use]
pub fn left(deadline: Instant) -> Duration {
    deadline.saturating_duration_since(now())
}

/// Returns the deadline `wait` from now. A wait that an [`Instant`] cannot
/// hold, such as [`Duration::MAX`], gives a deadline a century ahead, so a
/// caller can pass an unbounded wait without a panic.
#[must_use]
pub fn deadline_in(wait: Duration) -> Instant {
    let start = now();
    start
        .checked_add(wait)
        .or_else(|| start.checked_add(FURTHEST))
        .unwrap_or(start)
}

/// Pauses the calling thread for at least `interval`, such as between two
/// polls of a source that gives no event to wait on.
pub fn pause(interval: Duration) {
    thread::sleep(interval);
}

/// Returns the wall clock's reading now as a [`jiff::Timestamp`], for a
/// tool that writes RFC 3339 times.
#[cfg(feature = "jiff")]
#[must_use]
pub fn timestamp() -> jiff::Timestamp {
    jiff::Timestamp::now()
}
