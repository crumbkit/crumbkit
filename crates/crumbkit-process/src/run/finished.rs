//! What a run gives back: how its child ended and what the run kept.

use std::fmt;
use std::io;
use std::time::Duration;

use zeroize::Zeroizing;

use super::Captured;
use crate::{Outcome, Status};

/// How a run's child ended and what the run kept of its output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildFinished {
    pub(super) outcome: Outcome,
    pub(super) status: Option<Status>,
    pub(super) stdout: Captured,
    pub(super) stderr: Captured,
    pub(super) first_stdout: Option<Duration>,
    pub(super) survivors: bool,
    pub(super) overdue: bool,
}

impl ChildFinished {
    /// Returns how the child ended.
    #[must_use]
    pub const fn outcome(&self) -> Outcome {
        self.outcome
    }

    /// Returns the child's own status as the run reaped it, or `None` when
    /// the run started no child because its cancel was already cancelled.
    ///
    /// The status tells how the child ended even when the run stopped it.
    /// A run whose cancel stopped a child that SIGINT ended gives
    /// `Outcome::Stopped(StopReason::Cancelled)` and the status `Status::Signal(2)`,
    /// whose [`Status::shell_code`] is 130. A child that handles the signal
    /// and exits with a code of its own gives that code.
    #[must_use]
    pub const fn status(&self) -> Option<Status> {
        self.status
    }

    /// Returns true when [`RunOptions::report_survivors`](crate::RunOptions::report_survivors) asked, the child
    /// ended by itself, and another process in its group still ran then.
    /// A run that stopped the child gives false.
    ///
    /// A process that left the group, such as one that called `setsid`, is
    /// not in it, so it does not count.
    #[must_use]
    pub const fn survivors(&self) -> bool {
        self.survivors
    }

    /// Returns true when the report of [`RunOptions::overdue`](crate::RunOptions::overdue)
    /// ran, so the child was still running at the overdue time. The
    /// [`outcome`](Self::outcome) tells how the child ended after that.
    #[must_use]
    pub const fn was_overdue(&self) -> bool {
        self.overdue
    }

    /// Returns what the run kept of standard output.
    #[must_use]
    pub const fn stdout(&self) -> &Captured {
        &self.stdout
    }

    /// Returns what the run kept of standard error.
    #[must_use]
    pub const fn stderr(&self) -> &Captured {
        &self.stderr
    }

    /// Returns what the run kept of standard output and standard error.
    #[must_use]
    pub fn into_output(self) -> (Captured, Captured) {
        (self.stdout, self.stderr)
    }

    /// Returns the kept bytes of standard output in the buffer that holds
    /// them, without copying them. The buffer is cleared when it drops.
    /// Keep standard output with [`Capture::secret`](crate::Capture::secret)
    /// when it holds a secret, because that capture never moves its bytes
    /// while it keeps them.
    #[must_use]
    pub fn into_secret_stdout(self) -> Zeroizing<Vec<u8>> {
        self.stdout.into_zeroizing()
    }

    /// Returns the kept bytes of standard error in the buffer that holds
    /// them, without copying them, as
    /// [`into_secret_stdout`](Self::into_secret_stdout) does for standard
    /// output.
    #[must_use]
    pub fn into_secret_stderr(self) -> Zeroizing<Vec<u8>> {
        self.stderr.into_zeroizing()
    }

    /// Returns the time from the child's start to the first byte of its
    /// standard output, or `None` when it printed none, when the run inherited
    /// standard output, or when the run discarded it and had no copy function.
    #[must_use]
    pub const fn first_stdout(&self) -> Option<Duration> {
        self.first_stdout
    }
}

/// A run that could not start its child or follow it to its end.
#[derive(Debug)]
#[non_exhaustive]
pub enum RunError {
    /// The program does not exist or cannot be started, or the hook of
    /// [`RunOptions::around_spawn`](crate::RunOptions::around_spawn) returned
    /// this error, or an [`Input::File`](crate::Input::File) could not be
    /// duplicated. No child is left running.
    Start(io::Error),
    /// Waiting for the child, reaping it, reading its output or starting a
    /// thread failed after it started, a copy function panicked, or the
    /// report of [`RunOptions::overdue`](crate::RunOptions::overdue)
    /// panicked. The child was stopped and reaped, or after a copy
    /// function's panic it ran to its end and was reaped.
    Run(io::Error),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Start(_) => "cannot start the program",
            Self::Run(_) => "cannot follow the program to its end",
        })
    }
}

impl std::error::Error for RunError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Start(error) | Self::Run(error) => Some(error),
        }
    }
}
