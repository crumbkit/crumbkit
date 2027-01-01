//! RFC 3339 millisecond timestamps for usage log records.

use std::time::{SystemTime, UNIX_EPOCH};

use jiff::Timestamp;

fn clamped(time: SystemTime) -> Timestamp {
    Timestamp::try_from(time.max(UNIX_EPOCH)).unwrap_or(Timestamp::MAX)
}

/// Returns `time` in RFC 3339 with milliseconds, such as
/// `2026-10-07T12:01:07.120Z`.
pub(crate) fn millis(time: SystemTime) -> String {
    format!("{:.3}", clamped(time))
}
