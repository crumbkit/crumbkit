use std::time::Duration;

use crate::{Deadline, FURTHEST};
use std::time::Instant;

#[test]
fn a_deadline_after_a_wait_lies_that_far_ahead() {
    let wait = Duration::from_secs(5);
    let before = Instant::now();
    let deadline = Deadline::after(wait);
    let after = Instant::now();
    assert!(deadline.instant() >= before + wait);
    assert!(deadline.instant() <= after + wait);
}

#[test]
fn a_wait_too_long_for_an_instant_gives_a_deadline_a_century_ahead() {
    let before = Instant::now();
    let deadline = Deadline::after(Duration::MAX);
    let after = Instant::now();
    assert!(deadline.instant() >= before + FURTHEST);
    assert!(deadline.instant() <= after + FURTHEST);
}

#[test]
fn a_deadline_at_an_instant_keeps_that_instant() {
    let instant = Instant::now() + Duration::from_secs(30);
    assert_eq!(Deadline::at(instant).instant(), instant);
}

#[test]
fn a_deadline_ahead_has_time_left_and_has_not_passed() {
    let deadline = Deadline::after(Duration::from_secs(60));
    let left = deadline.left();
    assert!(left > Duration::from_secs(59), "{left:?}");
    assert!(left <= Duration::from_secs(60), "{left:?}");
    assert!(!deadline.passed());
}

#[test]
fn a_deadline_behind_has_no_time_left_and_has_passed() {
    let deadline = Deadline::at(Instant::now().checked_sub(Duration::from_secs(1)).unwrap());
    assert_eq!(deadline.left(), Duration::ZERO);
    assert!(deadline.passed());
}

#[test]
fn a_deadline_at_now_has_passed() {
    let deadline = Deadline::at(Instant::now());
    assert!(deadline.passed());
}

#[test]
fn the_earlier_of_two_deadlines_is_the_one_that_comes_first_in_either_order() {
    let soon = Deadline::after(Duration::from_secs(5));
    let late = Deadline::after(Duration::from_secs(60));
    assert_eq!(soon.earlier(late), soon);
    assert_eq!(late.earlier(soon), soon);
    assert!(soon < late);
}
