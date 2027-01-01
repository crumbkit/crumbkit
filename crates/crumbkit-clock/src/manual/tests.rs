use std::time::Duration;

use crate::{Clock, ManualClock};

#[test]
fn a_manual_clock_starts_at_the_system_time() {
    let before = (std::time::Instant::now(), std::time::SystemTime::now());
    let clock = ManualClock::new();
    let after = (std::time::Instant::now(), std::time::SystemTime::now());
    assert!(clock.now() >= before.0 && clock.now() <= after.0);
    assert!(clock.wall() >= before.1 && clock.wall() <= after.1);
}

#[test]
fn a_manual_clock_stands_still_until_a_test_advances_it() {
    let clock = ManualClock::new();
    let first = (clock.now(), clock.wall());
    std::thread::sleep(Duration::from_millis(5));
    assert_eq!((clock.now(), clock.wall()), first);
}

#[test]
fn advancing_moves_the_monotonic_time_and_the_wall_time_together() {
    let clock = ManualClock::new();
    let start = (clock.now(), clock.wall());
    clock.advance(Duration::from_secs(90));
    clock.advance(Duration::from_millis(250));
    let moved = Duration::from_millis(90_250);
    assert_eq!(clock.now(), start.0 + moved);
    assert_eq!(clock.wall(), start.1 + moved);
}

#[test]
fn clones_of_a_manual_clock_share_one_time() {
    let clock = ManualClock::new();
    let clone = clock.clone();
    clone.advance(Duration::from_secs(30));
    assert_eq!(clock.now(), clone.now());
    assert_eq!(clock.wall(), clone.wall());
    clock.advance(Duration::from_secs(5));
    assert_eq!(clone.now(), clock.now());
}

#[test]
fn an_advance_too_far_for_the_clock_leaves_it_where_it_was() {
    let clock = ManualClock::new();
    clock.advance(Duration::from_secs(1));
    let before = (clock.now(), clock.wall());
    clock.advance(Duration::MAX);
    assert_eq!((clock.now(), clock.wall()), before);
    clock.advance(Duration::from_secs(1));
    assert_eq!(clock.now(), before.0 + Duration::from_secs(1));
}

#[test]
fn an_advance_past_the_count_of_nanoseconds_leaves_the_clock_where_it_was() {
    let clock = ManualClock::new();
    clock.advance(Duration::from_secs(1));
    let before = (clock.now(), clock.wall());
    clock.advance(Duration::from_nanos(u64::MAX - 1));
    assert_eq!((clock.now(), clock.wall()), before);
}
