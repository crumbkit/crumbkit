//! Tests of a capture that keeps a secret.

use super::run_sh;
use crate::{Capture, Outcome, RunOptions, StopReason};

#[test]
fn a_secret_capture_over_its_limit_keeps_limit_bytes_and_stops_the_child() {
    let options = RunOptions::new().stdout(Capture::secret(4));

    let finished = run_sh("printf abcdefgh; sleep 30", &options);

    assert_eq!(finished.outcome(), Outcome::Stopped(StopReason::OverLimit));
    assert_eq!(finished.stdout().bytes(), b"abcd");
    assert!(finished.stdout().over_limit());
}

#[test]
fn into_secret_stdout_returns_the_secret_capture_s_bytes() {
    let options = RunOptions::new()
        .stdout(Capture::secret(64))
        .stderr(Capture::secret(64));

    let finished = run_sh("printf token; printf oops >&2", &options);

    assert_eq!(*finished.clone().into_secret_stdout(), b"token");
    assert_eq!(*finished.into_secret_stderr(), b"oops");
}

#[test]
fn a_finished_run_s_debug_output_hides_a_secret_capture_s_bytes() {
    let options = RunOptions::new().stdout(Capture::secret(64));

    let finished = run_sh("printf token", &options);

    let debug = format!("{finished:?}");
    assert!(!debug.contains("116, 111, 107"), "{debug}");
    assert!(debug.contains("5 bytes"), "{debug}");
}
