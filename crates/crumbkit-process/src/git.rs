//! The `git` feature: runs git so that git's password questions and ssh's
//! askpass questions fail at once, within byte limits and a deadline when
//! the caller sets one.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

use crate::{Capture, Escalation, Outcome, RunError, RunOptions, Status, StopReason};

#[cfg(test)]
mod tests;

/// The variables that every git run gets, after the caller's own, so that
/// git and ssh ask the program `false` in place of the terminal or a
/// person's own askpass helper. Each question then fails at once. git
/// uses `GIT_ASKPASS` in place of a `core.askPass` setting, and when that
/// program fails, `GIT_TERMINAL_PROMPT=0` stops git from falling back to
/// the terminal.
///
/// `SSH_ASKPASS_REQUIRE` needs OpenSSH 8.4 or later. An older ssh asks at
/// the terminal, which stops ssh, because git's group is in the
/// background. An editor, a pinentry program, a hardware key's touch and a
/// credential helper that the person set up are not covered either. Only
/// a [`deadline`](Git::deadline) bounds these, so a run without one can
/// wait on them forever.
pub const QUIET: [(&str, &str); 4] = [
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_ASKPASS", "false"),
    ("SSH_ASKPASS_REQUIRE", "force"),
    ("SSH_ASKPASS", "false"),
];

/// How many bytes of standard output a run keeps by default.
pub const STDOUT_LIMIT: usize = 1 << 20;

/// How many of the last bytes of standard error a run keeps by default.
pub const STDERR_LIMIT: usize = 64 << 10;

/// The settings of a git run: the program, the folder, the variables the
/// caller adds, the limits, the deadline and the steps that stop git.
///
/// Each run reads the null device as its input, keeps standard output whole
/// up to its stdout limit and the end of standard error, and starts git in a
/// process group of its own, as [`run`](crate::run()) does.
///
/// The child inherits the tool's whole environment, so git reads the
/// person's configuration, and a `GIT_DIR`, `GIT_SSH_COMMAND` or other
/// variable outside [`QUIET`] that the tool inherited reaches git too. The
/// runner adds variables and never removes
/// one. `Debug` prints the names of the caller's variables and not their
/// values.
#[derive(Clone)]
pub struct Git {
    program: OsString,
    dir: Option<PathBuf>,
    env: Vec<(OsString, OsString)>,
    c_locale: bool,
    stdout: usize,
    stderr: usize,
    deadline: Option<Instant>,
    escalation: Escalation,
}

impl Default for Git {
    fn default() -> Self {
        Self {
            program: "git".into(),
            dir: None,
            env: Vec::new(),
            c_locale: false,
            stdout: STDOUT_LIMIT,
            stderr: STDERR_LIMIT,
            deadline: None,
            escalation: Escalation::default(),
        }
    }
}

impl fmt::Debug for Git {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&OsStr> = self.env.iter().map(|(name, _)| name.as_os_str()).collect();
        f.debug_struct("Git")
            .field("program", &self.program)
            .field("dir", &self.dir)
            .field("env", &names)
            .field("c_locale", &self.c_locale)
            .field("stdout", &self.stdout)
            .field("stderr", &self.stderr)
            .field("deadline", &self.deadline)
            .field("escalation", &self.escalation)
            .finish()
    }
}

impl Git {
    /// Returns settings that run `git` from the `PATH` with no folder, no
    /// deadline, the default limits, and a kill at once when the run stops
    /// git.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the program to run in place of `git`, such as a path that the
    /// tool resolved itself.
    #[must_use]
    pub fn program(mut self, program: impl Into<OsString>) -> Self {
        self.program = program.into();
        self
    }

    /// Makes git run in `dir`, as `git -C <dir>`.
    #[must_use]
    pub fn dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.dir = Some(dir.into());
        self
    }

    /// Adds the variable `name` with `value`, such as `GIT_SSH_COMMAND`. A
    /// variable of [`QUIET`] keeps its quiet value, so a `GIT_ASKPASS` that
    /// a tool passes here is replaced by the runner's `GIT_ASKPASS=false`.
    #[must_use]
    pub fn env(mut self, name: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.env.push((name.into(), value.into()));
        self
    }

    /// Sets `LC_ALL=C`, after the caller's variables, so git's messages are
    /// in English and a caller can match them.
    #[must_use]
    pub const fn c_locale(mut self) -> Self {
        self.c_locale = true;
        self
    }

    /// Sets how many bytes of standard output a run keeps. Output past
    /// `limit` stops git and fails the run with [`GitError::OverLimit`].
    #[must_use]
    pub const fn stdout_limit(mut self, limit: usize) -> Self {
        self.stdout = limit;
        self
    }

    /// Sets how many of the last bytes of standard error a run keeps.
    #[must_use]
    pub const fn stderr_limit(mut self, limit: usize) -> Self {
        self.stderr = limit;
        self
    }

    /// Sets the time at which a run stops git and fails with
    /// [`GitError::TimedOut`].
    #[must_use]
    pub const fn deadline(mut self, deadline: Instant) -> Self {
        self.deadline = Some(deadline);
        self
    }

    /// Sets the steps that stop git's group at the deadline or the limit.
    #[must_use]
    pub fn escalation(mut self, escalation: Escalation) -> Self {
        self.escalation = escalation;
        self
    }

    /// Returns the command that a run starts: the program, `-C <dir>` when
    /// a folder is set, then `args`, with the caller's variables, then
    /// [`QUIET`], then `LC_ALL=C` when [`c_locale`](Self::c_locale) is set.
    /// A tool that runs git with settings of its own starts here.
    #[must_use]
    pub fn command<I, S>(&self, args: I) -> Command
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        #[expect(
            clippy::disallowed_methods,
            reason = "the git runner builds the one command that it starts"
        )]
        let mut command = Command::new(&self.program);
        if let Some(dir) = &self.dir {
            command.arg("-C").arg(dir);
        }
        command
            .args(args)
            .envs(self.env.iter().map(|(name, value)| (name, value)));
        command.envs(QUIET);
        if self.c_locale {
            command.env("LC_ALL", "C");
        }
        command
    }

    /// Runs git with `args` and returns its status and what it printed.
    /// A status that is not success is not an error, so the caller reads
    /// git's own refusal from [`GitOutput::stderr`].
    ///
    /// # Errors
    ///
    /// Returns [`GitError::Start`] when git cannot start,
    /// [`GitError::TimedOut`] when the deadline passes, [`GitError::OverLimit`]
    /// when standard output passes its limit, even when git exited before
    /// the run stopped it, and [`GitError::Run`] when the run cannot follow
    /// git to its end. Once git has started, the run stops git's group and
    /// reaps git before it returns any of these.
    pub fn run<I, S>(&self, args: I) -> Result<GitOutput, GitError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut options = RunOptions::new()
            .stdout(Capture::whole(self.stdout))
            .stderr(Capture::tail(self.stderr))
            .escalation(self.escalation.clone());
        if let Some(deadline) = self.deadline {
            options = options.deadline(deadline);
        }
        let finished = crate::run(self.command(args), &options).map_err(|error| match error {
            RunError::Start(source) => GitError::Start(source),
            RunError::Run(source) => GitError::Run(source),
        })?;
        let ended = finished.ended();
        let (stdout, stderr) = finished.into_output();
        let stderr = stderr.into_bytes();
        match ended {
            Outcome::Ended(status) => Ok(GitOutput {
                status,
                stdout: stdout.into_bytes(),
                stderr,
            }),
            Outcome::TimedOut => Err(GitError::TimedOut { stderr }),
            Outcome::Stopped(StopReason::OverLimit) => Err(GitError::OverLimit {
                limit: self.stdout,
                stderr,
            }),
            // The run has no cancel, so no other stop happens.
            Outcome::Stopped(_) => Err(GitError::Run(io::Error::other("git was stopped"))),
        }
    }
}

/// How a git run that the runner followed to its end ended, and what git
/// printed. `Debug` prints the lengths of the output and not its bytes.
#[non_exhaustive]
pub struct GitOutput {
    /// git's own status.
    pub status: Status,
    /// Standard output, whole.
    pub stdout: Vec<u8>,
    /// The last bytes of standard error, up to its limit.
    pub stderr: Vec<u8>,
}

impl fmt::Debug for GitOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GitOutput")
            .field("status", &self.status)
            .field("stdout", &Length(&self.stdout))
            .field("stderr", &Length(&self.stderr))
            .finish()
    }
}

/// Prints a byte buffer as its length, so `Debug` never shows git's output.
struct Length<'a>(&'a [u8]);

impl fmt::Debug for Length<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} bytes", self.0.len())
    }
}

impl GitOutput {
    /// Returns true when git exited with status 0.
    #[must_use]
    pub const fn success(&self) -> bool {
        matches!(self.status, Status::Code(0))
    }
}

/// A git run that could not start, could not be followed to its end, passed
/// its deadline, or printed past its stdout limit.
///
/// The message names what happened and never repeats git's arguments or
/// output, and `Debug` prints the length of standard error and not its
/// bytes. The variants with `stderr` hold the last bytes of git's standard
/// error.
#[non_exhaustive]
pub enum GitError {
    /// git could not start, such as when it is not on the `PATH`.
    Start(io::Error),
    /// The run could not follow git to its end.
    Run(io::Error),
    /// The deadline passed, and the run stopped git.
    TimedOut {
        /// The last bytes of standard error.
        stderr: Vec<u8>,
    },
    /// Standard output passed `limit` bytes.
    OverLimit {
        /// The limit of standard output.
        limit: usize,
        /// The last bytes of standard error.
        stderr: Vec<u8>,
    },
}

impl fmt::Debug for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start(source) => f.debug_tuple("Start").field(source).finish(),
            Self::Run(source) => f.debug_tuple("Run").field(source).finish(),
            Self::TimedOut { stderr } => f
                .debug_struct("TimedOut")
                .field("stderr", &Length(stderr))
                .finish(),
            Self::OverLimit { limit, stderr } => f
                .debug_struct("OverLimit")
                .field("limit", limit)
                .field("stderr", &Length(stderr))
                .finish(),
        }
    }
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start(_) => f.write_str("cannot start git"),
            Self::Run(_) => f.write_str("cannot follow git to its end"),
            Self::TimedOut { .. } => f.write_str("git did not finish by its deadline"),
            Self::OverLimit { limit, .. } => {
                write!(f, "git printed more than {limit} bytes on standard output")
            }
        }
    }
}

impl std::error::Error for GitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Start(source) | Self::Run(source) => Some(source),
            Self::TimedOut { .. } | Self::OverLimit { .. } => None,
        }
    }
}
