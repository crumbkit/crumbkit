//! Tests of a run whose child starts a session of its own.
//!
//! perl calls `setsid` in these tests, because macOS has no `setsid`
//! program. perl's `setsid` returns -1, a true value, when the system
//! refuses it, so the script compares the id. It exits with 9 on a refusal.

use std::process::Command;
use std::time::{Duration, Instant};

use super::{after, kept};
use crate::testing::{gone, kill, pid_in, sh};
use crate::{
    Cancel, ChildFinished, Escalation, Outcome, REAP_GRACE, RunOptions, Scope, Signal, Status,
    StopReason, run,
};

/// Returns a command whose child calls `setsid` and then runs `script` with
/// `sh` in its place.
fn in_session(script: &str) -> Command {
    #[expect(
        clippy::disallowed_methods,
        reason = "the tests build the commands that the crate runs"
    )]
    let mut perl = Command::new("perl");
    perl.args([
        "-MPOSIX",
        "-e",
        "my $id = POSIX::setsid(); exit 9 unless ($id // -1) > 0; exec(@ARGV) or exit 8",
        "sh",
        "-c",
        script,
    ]);
    perl
}

/// Returns the settings that keep both streams whole in the session scope.
fn session() -> RunOptions {
    kept().scope(Scope::Session)
}

/// Runs `command` with `options`.
fn run_with(command: Command, options: &RunOptions) -> ChildFinished {
    run(command, options).unwrap()
}

/// Returns a cancel that is cancelled `delay` from now, and the thread that
/// cancels it.
fn cancel_after(delay: Duration) -> (Cancel, std::thread::JoinHandle<()>) {
    let cancel = Cancel::new();
    let canceller = std::thread::spawn({
        let cancel = cancel.clone();
        move || {
            std::thread::sleep(delay);
            cancel.cancel();
        }
    });
    (cancel, canceller)
}

#[test]
fn a_child_that_calls_setsid_under_the_session_scope_starts_its_session() {
    let finished = run_with(in_session("exit 0"), &session());

    assert_eq!(finished.outcome(), Outcome::Ended(Status::Code(0)));
}

#[test]
fn a_cancel_under_the_session_scope_ends_a_setsid_child_and_its_grandchild() {
    let (cancel, canceller) = cancel_after(Duration::from_secs(1));
    let started = Instant::now();

    let finished = run_with(
        in_session("sleep 30 & echo $!; wait"),
        &session().cancel(&cancel),
    );

    canceller.join().unwrap();
    assert_eq!(finished.outcome(), Outcome::Stopped(StopReason::Cancelled));
    assert!(started.elapsed() < Duration::from_secs(5));
    let sleeper = pid_in(finished.stdout().bytes());
    assert!(gone(sleeper), "the sleep {sleeper} outlived the run");
}

#[test]
fn a_deadline_under_the_session_scope_ends_the_sessions_group() {
    let started = Instant::now();

    let finished = run_with(
        in_session("sleep 30 & echo $!; wait"),
        &session().deadline(after(1.0)),
    );

    assert_eq!(finished.outcome(), Outcome::TimedOut);
    assert!(started.elapsed() < Duration::from_secs(5));
    let sleeper = pid_in(finished.stdout().bytes());
    assert!(gone(sleeper), "the sleep {sleeper} outlived the run");
}

#[test]
fn a_grandchild_a_session_child_leaves_running_is_killed_and_reported_as_a_survivor() {
    let finished = run_with(
        in_session("sleep 30 & echo $!"),
        &session().report_survivors(),
    );

    assert_eq!(finished.outcome(), Outcome::Ended(Status::Code(0)));
    assert!(finished.survivors());
    let sleeper = pid_in(finished.stdout().bytes());
    assert!(gone(sleeper), "the sleep {sleeper} outlived the run");
}

#[test]
fn a_signal_sent_before_the_child_calls_setsid_reaches_the_child() {
    // The shell would call setsid only after the wait, which the signal
    // ends first. Its sleep stays in the test's own group, which the run
    // must never signal, so the test stops it.
    let (cancel, canceller) = cancel_after(Duration::from_millis(500));
    let escalation = Escalation::default().step(Signal::Terminate, Duration::from_secs(10));

    let finished = run_with(
        sh("trap 'exit 7' TERM; sleep 30 & echo $!; wait; exec perl -MPOSIX -e 'POSIX::setsid()'"),
        &session().cancel(&cancel).escalation(escalation),
    );

    canceller.join().unwrap();
    kill(pid_in(finished.stdout().bytes()));
    assert_eq!(finished.outcome(), Outcome::Stopped(StopReason::Cancelled));
    assert_eq!(finished.status(), Some(Status::Code(7)));
}

#[test]
fn a_session_child_that_never_calls_setsid_is_stopped_and_its_run_returns_at_once() {
    let deadline = Duration::from_millis(200);
    let started = Instant::now();

    let finished = run_with(
        sh("exec sleep 30"),
        &session().deadline(Instant::now() + deadline),
    );

    let took = started.elapsed();
    assert_eq!(finished.outcome(), Outcome::TimedOut);
    assert!(took < deadline + REAP_GRACE / 2, "the run took {took:?}");
}
