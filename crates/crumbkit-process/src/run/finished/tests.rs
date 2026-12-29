use super::ChildFinished;
use crate::run::Captured;
use crate::{Outcome, Status, StopReason};

/// Returns a finished run with `outcome` whose stopping stream passed its
/// limit when `over_limit` is true.
fn finished(outcome: Outcome, over_limit: bool) -> ChildFinished {
    ChildFinished {
        outcome,
        status: Some(Status::Code(0)),
        stdout: Captured::default(),
        stderr: Captured::default(),
        first_stdout: None,
        survivors: false,
        overdue: false,
        over_limit,
    }
}

#[test]
fn an_exit_after_a_stopping_stream_passed_its_limit_ends_over_the_limit() {
    let run = finished(Outcome::Ended(Status::Code(0)), true);

    assert_eq!(run.ended(), Outcome::Stopped(StopReason::OverLimit));
    assert_eq!(run.outcome(), Outcome::Ended(Status::Code(0)));
}

#[test]
fn an_exit_with_every_stream_within_its_limit_ends_as_it_exited() {
    let run = finished(Outcome::Ended(Status::Code(3)), false);

    assert_eq!(run.ended(), Outcome::Ended(Status::Code(3)));
}

#[test]
fn a_timeout_stays_a_timeout_when_a_stream_also_passed_its_limit() {
    let run = finished(Outcome::TimedOut, true);

    assert_eq!(run.ended(), Outcome::TimedOut);
}

#[test]
fn a_cancel_stays_a_cancel_when_a_stream_also_passed_its_limit() {
    let run = finished(Outcome::Stopped(StopReason::Cancelled), true);

    assert_eq!(run.ended(), Outcome::Stopped(StopReason::Cancelled));
}

#[test]
fn a_run_cancelled_before_it_started_ends_cancelled_with_nothing_kept() {
    let run = ChildFinished::cancelled();

    assert_eq!(run.ended(), Outcome::Stopped(StopReason::Cancelled));
    assert_eq!(run.status(), None);
    assert_eq!(run.stdout().bytes(), b"");
}
