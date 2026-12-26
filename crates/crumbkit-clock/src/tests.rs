use std::time::{Duration, UNIX_EPOCH};

use crate::{FURTHEST, deadline_in, left, now, pause, since, wall};

#[test]
fn the_clock_never_runs_backwards() {
    let first = now();
    let second = now();
    assert!(second >= first);
}

#[test]
fn the_wall_clock_reads_a_time_after_2020() {
    let since_epoch = wall().duration_since(UNIX_EPOCH).unwrap();
    assert!(since_epoch > Duration::from_secs(1_577_836_800));
}

#[test]
fn a_wait_too_long_for_an_instant_gives_a_deadline_a_century_ahead() {
    assert_eq!(FURTHEST, Duration::from_secs(100 * 365 * 86_400));
    let before = now();
    let deadline = deadline_in(Duration::MAX);
    let after = now();
    assert!(deadline >= before + FURTHEST);
    assert!(deadline <= after + FURTHEST);
}

#[test]
fn a_wait_that_fits_gives_a_deadline_that_far_ahead() {
    let wait = Duration::from_secs(5);
    let before = now();
    let deadline = deadline_in(wait);
    let after = now();
    assert!(deadline >= before + wait);
    assert!(deadline <= after + wait);
}

#[test]
fn since_counts_the_time_from_an_earlier_instant() {
    let earlier = now().checked_sub(Duration::from_secs(2)).unwrap();
    assert!(since(earlier) >= Duration::from_secs(2));
}

#[test]
fn since_is_zero_for_an_instant_that_has_not_come() {
    let later = now() + Duration::from_secs(60);
    assert_eq!(since(later), Duration::ZERO);
}

#[test]
fn left_counts_the_time_to_a_deadline_ahead() {
    let deadline = now() + Duration::from_secs(60);
    let remaining = left(deadline);
    assert!(remaining > Duration::from_secs(59));
    assert!(remaining <= Duration::from_secs(60));
}

#[test]
fn left_is_zero_once_the_deadline_has_passed() {
    let deadline = now().checked_sub(Duration::from_secs(1)).unwrap();
    assert_eq!(left(deadline), Duration::ZERO);
}

#[test]
fn a_pause_lasts_at_least_its_interval() {
    let start = now();
    pause(Duration::from_millis(5));
    assert!(since(start) >= Duration::from_millis(5));
}

#[cfg(feature = "jiff")]
#[test]
fn the_timestamp_reads_the_wall_clock() {
    let before = jiff::Timestamp::try_from(wall()).unwrap();
    let stamp = crate::timestamp();
    let after = jiff::Timestamp::try_from(wall()).unwrap();
    assert!(stamp >= before);
    assert!(stamp <= after);
}
