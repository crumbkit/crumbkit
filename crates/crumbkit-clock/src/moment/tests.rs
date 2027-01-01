use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::{Clock, Moment};

const HOUR: Duration = Duration::from_secs(60 * 60);

/// A clock that reads two fixed times, so a test can move the wall clock
/// alone, as a clock set back or a suspended host does. `ManualClock` moves
/// both readings together (ADR-0296).
#[derive(Debug, Clone)]
struct Fixed {
    now: Instant,
    wall: SystemTime,
}

impl Clock for Fixed {
    fn now(&self) -> Instant {
        self.now
    }

    fn wall(&self) -> SystemTime {
        self.wall
    }
}

fn start() -> Fixed {
    Fixed {
        now: Instant::now(),
        wall: UNIX_EPOCH + Duration::from_secs(1_800_000_000),
    }
}

fn moved(start: &Fixed, monotonic: Duration, wall: impl Fn(SystemTime) -> SystemTime) -> Fixed {
    Fixed {
        now: start.now + monotonic,
        wall: wall(start.wall),
    }
}

#[test]
fn an_age_is_the_time_elapsed_when_both_clocks_moved_together() {
    let start = start();
    let earlier = Moment::of(&start);
    let later = Moment::of(&moved(&start, HOUR, |wall| wall + HOUR));
    assert_eq!(earlier.age_at(later), HOUR);
}

#[test]
fn a_wall_clock_set_back_leaves_an_age_at_the_monotonic_time_elapsed() {
    let start = start();
    let earlier = Moment::of(&start);
    let later = Moment::of(&moved(&start, HOUR, |wall| wall - 7 * 24 * HOUR));
    assert_eq!(earlier.age_at(later), HOUR);
}

#[test]
fn a_suspend_makes_an_age_the_wall_time_elapsed() {
    // The monotonic clock does not count a suspend on Linux and macOS.
    let start = start();
    let earlier = Moment::of(&start);
    let later = Moment::of(&moved(&start, Duration::ZERO, |wall| wall + 25 * HOUR));
    assert_eq!(earlier.age_at(later), 25 * HOUR);
}

#[test]
fn a_wall_clock_set_forward_makes_an_age_the_wall_time_elapsed() {
    let start = start();
    let earlier = Moment::of(&start);
    let later = Moment::of(&moved(&start, HOUR, |wall| wall + 25 * HOUR));
    assert_eq!(earlier.age_at(later), 25 * HOUR);
}

#[test]
fn an_age_at_a_moment_before_the_reading_is_zero() {
    let start = start();
    let earlier = Moment::of(&start);
    let later = Moment::of(&moved(&start, HOUR, |wall| wall + HOUR));
    assert_eq!(later.age_at(earlier), Duration::ZERO);
}

#[cfg(feature = "testing")]
#[test]
fn a_moment_of_a_manual_clock_ages_by_each_advance() {
    let clock = crate::ManualClock::new();
    let earlier = Moment::of(&clock);
    assert_eq!(earlier, Moment::of(&clock));
    clock.advance(HOUR);
    assert_eq!(earlier.age_at(Moment::of(&clock)), HOUR);
}

#[test]
fn a_moment_of_a_shared_clock_reads_through_the_trait_object() {
    let fixed = start();
    let shared: std::sync::Arc<dyn Clock> = std::sync::Arc::new(fixed.clone());
    assert_eq!(Moment::of(shared.as_ref()), Moment::of(&fixed));
}

#[test]
fn a_moment_now_reads_the_system_clocks() {
    let earlier = Moment::now();
    std::thread::sleep(Duration::from_millis(5));
    assert!(earlier.age_at(Moment::now()) >= Duration::from_millis(5));
}
