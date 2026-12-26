//! How a run ended.

#[cfg(test)]
mod tests;

/// How a run's child ended. The caller can tell an exit, a signal, a
/// timeout and a stop apart. [`ChildFinished::status`](crate::ChildFinished::status)
/// gives the child's own status as the run reaped it, which a timeout or a
/// stop also has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Outcome {
    /// The child ended on its own with this status, and the run did not
    /// stop it.
    Ended(Status),
    /// The run's deadline passed before the child exited, and the run
    /// stopped the child.
    TimedOut,
    /// The run stopped the child for the reason given.
    Stopped(StopReason),
}

/// Why a run stopped its child before its deadline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum StopReason {
    /// The run's [`Cancel`](crate::Cancel) was cancelled.
    Cancelled,
    /// An output stream whose [`OverLimit`](crate::OverLimit) is `Stop`
    /// passed its limit, or one of its limits when it is delivered as
    /// lines.
    OverLimit,
}

/// How the child process itself ended, as the run reaped it. A run that
/// stopped the child gives the status that the stop caused, such as the
/// signal of its first step or the code that the child's handler of that
/// signal exited with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Status {
    /// The child exited with this code. On Windows a child in a job that
    /// the crate ended exits with 1.
    Code(i32),
    /// A signal, by its number, ended the child. Only Unix has this status.
    Signal(i32),
}

impl Status {
    /// Returns the code that a POSIX shell gives for this status: the exit
    /// code, or 128 plus the signal's number, so a child that SIGINT ended
    /// gives 130.
    #[must_use]
    pub const fn shell_code(self) -> i32 {
        match self {
            Self::Code(code) => code,
            Self::Signal(signal) => 128 + signal,
        }
    }

    /// Returns this status as the standard library's exit status, whose
    /// text, such as `exit status: 3`, a message can show.
    ///
    /// On Unix a code keeps its low eight bits, as a wait status holds
    /// them, and a signal keeps its number. On Windows a code keeps all of
    /// its bits, and a signal, which Windows does not have, reads as code
    /// 1.
    #[must_use]
    pub fn exit_status(self) -> std::process::ExitStatus {
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt as _;
            match self {
                // A wait status holds the exit code in its second byte.
                Self::Code(code) => std::process::ExitStatus::from_raw((code & 0xff) << 8),
                Self::Signal(signal) => std::process::ExitStatus::from_raw(signal & 0x7f),
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::ExitStatusExt as _;
            match self {
                Self::Code(code) => std::process::ExitStatus::from_raw(code.cast_unsigned()),
                Self::Signal(_) => std::process::ExitStatus::from_raw(1),
            }
        }
    }
}
