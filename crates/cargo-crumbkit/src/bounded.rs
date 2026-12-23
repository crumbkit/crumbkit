//! Runs one child of cargo crumbkit, `cargo build` or the tool under test,
//! through crumbkit-process with a deadline and a limit on its standard
//! output, so a child that hangs or floods its output is stopped and
//! reported instead of stalling cargo crumbkit or filling its memory.
//!
//! The child runs in a process group of its own on Unix, or a job object on
//! Windows, so a stop reaches every process it started. A child in its own
//! group no longer receives the terminal's Ctrl-C, so
//! [`crate::run`] installs crumbkit-process's signal forwarder, which passes
//! SIGINT, SIGTERM and SIGHUP on to every live child group.

use std::process::Command;
use std::time::{Duration, Instant};

use crumbkit_process::{Capture, Outcome, RunError, RunOptions, Status};

/// The deadline and the output limit of one run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Bounds {
    /// The most bytes of standard output that the run keeps. A child that
    /// prints more is stopped, and the run ends as [`Ended::OverLimit`].
    output: usize,
    /// How long the child may run. A child that runs longer is stopped,
    /// and the run ends as [`Ended::TimedOut`].
    deadline: Duration,
}

impl Bounds {
    /// Returns the bounds of `output` bytes of standard output and a
    /// deadline of `deadline` after the start.
    pub(crate) const fn new(output: usize, deadline: Duration) -> Self {
        Self { output, deadline }
    }

    /// Returns the most bytes of standard output that the run keeps.
    pub(crate) const fn output_limit(self) -> usize {
        self.output
    }

    /// Returns how long the child may run.
    pub(crate) const fn deadline(self) -> Duration {
        self.deadline
    }
}

/// How a bounded run ended.
#[derive(Debug)]
pub(crate) enum Ended {
    /// The child exited by itself within its bounds.
    Exited(Exited),
    /// The child ran past its deadline and was stopped.
    TimedOut,
    /// The child printed more than its output limit and was stopped, or
    /// exited before the run read the bytes that passed the limit.
    OverLimit,
}

/// A child that exited by itself within its bounds.
#[derive(Debug)]
pub(crate) struct Exited {
    /// How the child exited.
    status: Status,
    /// Everything that the child printed to standard output.
    pub(crate) stdout: Vec<u8>,
}

impl Exited {
    /// Returns true when the child exited with code 0.
    pub(crate) const fn success(&self) -> bool {
        matches!(self.status, Status::Code(0))
    }

    /// Returns how the child exited in words, such as `exit status: 101`
    /// or `signal: 9`, as std's `ExitStatus` prints it.
    pub(crate) fn status(&self) -> String {
        match self.status {
            Status::Code(code) => format!("exit status: {code}"),
            Status::Signal(signal) => format!("signal: {signal}"),
            // RUST-10: `Status` may gain kinds; the shell's code names any
            // of them.
            other => format!("exit status: {}", other.shell_code()),
        }
    }
}

/// Runs `command` within `bounds`, with no standard input and standard
/// error as `stderr` captures it, and returns how it ended.
///
/// # Errors
///
/// Returns crumbkit-process's [`RunError`] when the program cannot start or
/// the run cannot follow it to its end. The child is stopped and reaped on
/// every path.
pub(crate) fn run(command: Command, stderr: Capture, bounds: Bounds) -> Result<Ended, RunError> {
    let options = RunOptions::new()
        .stdout(Capture::whole(bounds.output))
        .stderr(stderr)
        .deadline(Instant::now() + bounds.deadline);
    let finished = crumbkit_process::run(command, &options)?;
    let over_limit = finished.stdout().over_limit();
    Ok(match finished.outcome() {
        Outcome::TimedOut => Ended::TimedOut,
        // The run sets no cancel, so its only stop is the output limit.
        // RUST-10: `Outcome` and `StopReason` may gain kinds, and any
        // other stop reads as the limit.
        Outcome::Stopped(_) => Ended::OverLimit,
        // A child that exits before the run reads its last bytes is reaped
        // first and then passes the limit while its pipe drains, so the
        // stream's own flag decides.
        _ if over_limit => Ended::OverLimit,
        Outcome::Ended(status) => {
            let (stdout, _) = finished.into_output();
            Ended::Exited(Exited {
                status,
                stdout: stdout.into_bytes(),
            })
        }
        _ => Ended::TimedOut,
    })
}

/// Returns `duration` as seconds in words, such as `60` or `0.2`, for a
/// failure that names a deadline.
pub(crate) fn seconds(duration: Duration) -> String {
    let millis = duration.as_millis();
    if millis.is_multiple_of(1000) {
        format!("{}", millis / 1000)
    } else {
        format!("{}", duration.as_secs_f64())
    }
}

/// Returns the operating system's error inside `error`, which a failure
/// that a child cannot start or be followed keeps as its cause.
pub(crate) fn io_error(error: RunError) -> std::io::Error {
    match error {
        RunError::Start(error) | RunError::Run(error) => error,
        // RUST-10: `RunError` may gain kinds; its own words describe them.
        other => std::io::Error::other(other.to_string()),
    }
}
