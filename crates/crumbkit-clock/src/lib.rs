//! [`Clock`]: crate::Clock
//! [`SystemClock`]: crate::SystemClock
//! [`Deadline`]: crate::Deadline
//! [`Moment`]: crate::Moment
#![cfg_attr(docsrs, feature(doc_cfg))]
#![doc = include_str!("../README.md")]

use std::time::{Duration, Instant};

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

/// The furthest deadline a wait can produce: a century from now.
pub(crate) const FURTHEST: Duration = Duration::from_secs(100 * 365 * 24 * 60 * 60);

/// Returns the deadline `wait` from `start`, capping overflow at a century.
pub(crate) fn add_deadline(start: Instant, wait: Duration) -> Instant {
    start
        .checked_add(wait)
        .or_else(|| start.checked_add(FURTHEST))
        .unwrap_or(start)
}
