# Ending a run

This page is part of [Processes](../processes.md).

A run ends when the child exits, when its deadline passes, when its
`Cancel` is cancelled, or when a `Whole` or `Lines` stream with
`OverLimit::Stop` passes its limit. `Outcome` tells these apart: `Ended` with
`Status::Code` or `Status::Signal` for the child's own end, `TimedOut`, and
`Stopped` with `StopReason::Cancelled` or `StopReason::OverLimit`.
A deadline that passes after the child exited gives the child's own exit.
`RunOptions::overdue` calls a report once when a time passes while the child
still runs, and the run then goes on waiting without signalling the child
([process runs](../process-runs/README.md)).

Any thread may call `Cancel::cancel` at any time. A cancel that arrives once the
run has seen the child's exit changes nothing, so the run gives the child's own
end, as does a cancel that the run sees together with the exit. A cancel just
after the exit, before the run has seen it, gives
`Stopped(Cancelled)` with the child's own status. The run does not poll a flag
of the tool's, so a tool whose stop request is a flag polls it on a thread of
its own and calls `Cancel::cancel` from there. A signal handler must not call
it, because it takes a lock.

`ChildFinished::status` gives the child's own status as the run reaped it,
which a timed-out or stopped run has too: `Status::Code` with the exit
code, or `Status::Signal` with the signal's number on Unix. It is the
status that the stop caused, so a cancelled child that SIGINT ended gives
`Signal(2)`, and one that handles SIGINT and exits 7 gives `Code(7)`. On
Windows a stopped child gives `Code(1)`. `Status::shell_code` gives the
code that a POSIX shell gives, 128 plus the signal's number for a signal,
so the first gives 130. A run whose cancel was cancelled before it started
a child has no status.

A stop follows the run's `Escalation`. Each step sends a signal to the
group and waits its grace for the child to exit, and a kill follows the
last step. The default escalation has no steps, so it kills at once. The
signals are interrupt, terminate, hangup and kill. On Unix each signal
other than kill is followed by SIGCONT, so a child that job control
stopped, as SIGTTIN stops one that reads the terminal, handles the signal
at its step. On Windows a stop skips the steps and ends the job at once,
because a graceful step would send Ctrl-Break, which needs unsafe code.

A grace too long for the clock waits for the child's exit without a limit.

Once the child has exited, the run kills what is left of its group, reaps
the child, waits until the group is empty for at most `REAP_GRACE`, one
second, after the exit, and reads the pipes for at most `DRAIN_GRACE`, one
second, more, then on Unix up to 1 MiB without waiting.
A descendant outside the group holding a pipe therefore holds the run
for at most one second more, and keeps running.

`RunOptions::report_survivors` makes the run check, before that kill, whether
any other process in the group still runs, and `ChildFinished::survivors` gives
the answer. It answers for a child that ended by itself, and a run that stopped
its child gives false. The check is off by default because on Linux it reads
every process in `/proc`. It reports on Linux and macOS alone, and never for
`Scope::Child`.

On Unix, for a child that the tool may signal, a run takes at most the
time to its deadline, plus the graces of its escalation, plus the reap
grace, plus the drain grace, plus the time a start hook runs or a copy
function blocks. A child that refuses the tool's signals, such as a setuid program,
holds the run until it exits. On Windows a reader blocks until its pipe
closes, so a process outside the job that holds a pipe, as a grandchild of
a child in `Scope::Child` can, holds the run until it exits.

Why: ADR-0171, ADR-0172, ADR-0174, ADR-0176, ADR-0178, ADR-0183, ADR-0184,
ADR-0187, ADR-0188, ADR-0189.
