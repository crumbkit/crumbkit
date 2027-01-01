use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::{Clock, SystemClock};

#[test]
fn the_system_clock_reads_the_monotonic_clock() {
    let before = Instant::now();
    let read = SystemClock.now();
    let after = Instant::now();
    assert!(read >= before);
    assert!(read <= after);
}

#[test]
fn the_system_clock_reads_the_wall_clock() {
    let before = std::time::SystemTime::now();
    let read = SystemClock.wall();
    let after = std::time::SystemTime::now();
    assert!(read >= before);
    assert!(read <= after);
}

/// How long ago `earlier` was by `clock`, as a library that takes a clock
/// computes an age.
fn age(clock: &dyn Clock, earlier: Instant) -> Duration {
    clock.now().saturating_duration_since(earlier)
}

#[test]
fn a_library_reads_the_time_through_a_shared_clock() {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let earlier = clock.now().checked_sub(Duration::from_secs(1)).unwrap();
    assert!(age(clock.as_ref(), earlier) >= Duration::from_secs(1));
}
