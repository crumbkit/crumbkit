//! Running a crumbkit tool and reading what it printed.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crumbkit_process::{
    Cancel, Capture, Escalation, Input, Outcome, OverLimit, RunError, RunOptions, Signal, Status,
    StopReason,
};

use crate::envelope::Data;
use crate::read::{Answered, Exit, ToolError, read};

#[cfg(test)]
mod tests;

/// The most bytes of standard output that a run keeps: 16 MiB. A tool that
/// prints more is stopped, and the run gives [`ToolError::OverLimit`].
pub const STDOUT_LIMIT: usize = 16 * 1024 * 1024;

/// The bytes at the end of standard error that a run keeps for a person to
/// read: 64 KiB.
pub const STDERR_TAIL: usize = 64 * 1024;

/// Runs `program` with `args` and reads its standard output as `D`'s
/// document, as [`read`](crate::read()) does.
///
/// The run reads nothing on standard input, keeps up to [`STDOUT_LIMIT`]
/// bytes of standard output and the last [`STDERR_TAIL`] bytes of standard
/// error, and stops the tool at `deadline` with SIGTERM and then SIGKILL
/// one second later. It blocks the calling thread, so an async caller runs
/// it on a blocking thread. [`ToolCall`] changes these settings.
///
/// # Errors
///
/// Returns a [`ToolError`] when the tool cannot start, the run loses it,
/// the deadline passes, standard output passes its limit, a signal ends the
/// tool, the tool prints its failure document, or the output does not read
/// as `D`'s document.
pub fn run_tool<D: Data>(
    program: &Path,
    args: impl IntoIterator<Item = impl AsRef<OsStr>>,
    deadline: Instant,
) -> Result<Answered<D>, ToolError> {
    ToolCall::new(program).args(args).run(deadline)
}

/// The settings of one run of a tool, for a caller that needs more than
/// [`run_tool`] sets.
#[derive(Clone, Debug)]
pub struct ToolCall {
    /// The program.
    program: PathBuf,
    /// Its arguments.
    args: Vec<OsString>,
    /// Whether the child starts with an empty environment.
    env_clear: bool,
    /// The variables the child gets.
    envs: Vec<(OsString, OsString)>,
    /// The child's working directory, or the caller's when `None`.
    cwd: Option<PathBuf>,
    /// What the child reads.
    stdin: Input,
    /// The most bytes of standard output the run keeps.
    stdout_limit: usize,
    /// The bytes at the end of standard error the run keeps.
    stderr_tail: usize,
    /// How the run stops the child.
    escalation: Escalation,
    /// The cancel that stops the child early.
    cancel: Option<Cancel>,
}

impl ToolCall {
    /// Returns the settings of [`run_tool`] for `program`, with no
    /// arguments.
    #[must_use]
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            env_clear: false,
            envs: Vec::new(),
            cwd: None,
            stdin: Input::Null,
            stdout_limit: STDOUT_LIMIT,
            stderr_tail: STDERR_TAIL,
            escalation: Escalation::default().step(Signal::Terminate, Duration::from_secs(1)),
            cancel: None,
        }
    }

    /// Adds `args` to the arguments.
    #[must_use]
    pub fn args(mut self, args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Self {
        self.args
            .extend(args.into_iter().map(|arg| arg.as_ref().to_owned()));
        self
    }

    /// Starts the child with an empty environment, before the variables of
    /// [`ToolCall::env`].
    #[must_use]
    pub const fn env_clear(mut self) -> Self {
        self.env_clear = true;
        self
    }

    /// Gives the child the variable `key` with `value`.
    #[must_use]
    pub fn env(mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> Self {
        self.envs
            .push((key.as_ref().to_owned(), value.as_ref().to_owned()));
        self
    }

    /// Starts the child in `dir`.
    #[must_use]
    pub fn current_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.cwd = Some(dir.into());
        self
    }

    /// Sets what the child reads on standard input.
    #[must_use]
    pub fn stdin(mut self, input: Input) -> Self {
        self.stdin = input;
        self
    }

    /// Sets the most bytes of standard output the run keeps before it stops
    /// the child.
    #[must_use]
    pub const fn stdout_limit(mut self, limit: usize) -> Self {
        self.stdout_limit = limit;
        self
    }

    /// Sets how many bytes at the end of standard error the run keeps.
    #[must_use]
    pub const fn stderr_tail(mut self, tail: usize) -> Self {
        self.stderr_tail = tail;
        self
    }

    /// Sets how the run stops the child.
    #[must_use]
    pub fn escalation(mut self, escalation: Escalation) -> Self {
        self.escalation = escalation;
        self
    }

    /// Stops the child when `cancel` is cancelled.
    #[must_use]
    pub fn cancel(mut self, cancel: &Cancel) -> Self {
        self.cancel = Some(cancel.clone());
        self
    }

    /// Runs the tool and reads its standard output as `D`'s document.
    ///
    /// # Errors
    ///
    /// Returns a [`ToolError`], as [`run_tool`] says.
    pub fn run<D: Data>(&self, deadline: Instant) -> Result<Answered<D>, ToolError> {
        #[expect(
            clippy::disallowed_methods,
            reason = "crumbkit-client's run module builds the command that crumbkit-process runs"
        )]
        let mut command = Command::new(&self.program);
        command.args(&self.args);
        if self.env_clear {
            command.env_clear();
        }
        command.envs(self.envs.iter().map(|(key, value)| (key, value)));
        if let Some(dir) = &self.cwd {
            command.current_dir(dir);
        }
        let mut options = RunOptions::new()
            .stdin(self.stdin.clone())
            .stdout(Capture::whole(self.stdout_limit).over(OverLimit::Stop))
            .stderr(Capture::tail(self.stderr_tail))
            .deadline(deadline)
            .escalation(self.escalation.clone());
        if let Some(cancel) = &self.cancel {
            options = options.cancel(cancel);
        }
        let finished = crumbkit_process::run(command, &options).map_err(|error| match error {
            RunError::Start(error) => ToolError::Start(error),
            RunError::Run(error) => ToolError::Lost(error),
            other => ToolError::Lost(io::Error::other(other.to_string())),
        })?;
        let stderr = finished.stderr().bytes();
        match finished.outcome() {
            Outcome::Ended(Status::Code(code)) => {
                read(Exit::Code(code), finished.stdout().bytes(), stderr)
            }
            Outcome::Ended(Status::Signal(signal)) => Err(ToolError::Signalled {
                signal,
                stderr_tail: stderr.to_vec(),
            }),
            Outcome::TimedOut => Err(ToolError::TimedOut),
            Outcome::Stopped(StopReason::Cancelled) => Err(ToolError::Cancelled),
            Outcome::Stopped(StopReason::OverLimit) => Err(ToolError::OverLimit {
                limit: self.stdout_limit,
            }),
            // crumbkit-process may add an outcome; this crate cannot read
            // the output of one it does not know.
            other => Err(ToolError::Lost(io::Error::other(format!(
                "the run ended in an outcome this crate does not know: {other:?}"
            )))),
        }
    }
}
