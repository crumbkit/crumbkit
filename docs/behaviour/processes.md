# Processes

This page covers the crumbkit-process crate, which runs another program
whose output a tool reads: how it starts the child, what it keeps of the
child's output, how it stops the child, and how it reaps it on Unix and
Windows. The rustdoc of
[`run`](../../crates/crumbkit-process/src/run.rs),
[`line_queue`](../../crates/crumbkit-process/src/lines.rs) and
[`forward`](../../crates/crumbkit-process/src/forward.rs) describes each
item.

## The crumbkit-process crate

The published crumbkit-process crate depends on neither crumbkit nor
crumbkit-child, because it prints nothing and parses no command line. It
takes a `std::process::Command` that the tool built, so the tool still
chooses the program, its arguments and its environment. On Unix it depends
on rustix, which crumbkit already uses, and on Windows on process-wrap
([dependencies](../project/dependencies/README.md)).

`run` is the one-shot run. The type that holds a started child and its
group is internal to the crate.

Why: ADR-0171, ADR-0172, ADR-0003.

## Scope

By default the child leads a new process group on Unix, and runs in a new
job object on Windows. Every signal goes to the group, and a stop ends the
job. On Unix a child that moved to another process group gets each signal
too, and the SIGCONT that follows it, even when its old group refuses the
signal. A descendant that left the group, such as one that called
`setsid`, is not stopped.

On Windows the job object replaces the command's creation flags with its
own, which start the child suspended, so flags that the tool set with
`creation_flags` are lost.

`Scope::Child` keeps the child in the caller's process group, and each
signal goes to the child alone, so a process that the child starts is never
stopped by the crate. A tool that runs inside another tool's group uses it,
so the outer tool's signals still reach its child.

[A session child's signals](process-runs/README.md#a-session-childs-signals)
describes `Scope::Session`.

Why: ADR-0171, ADR-0172, ADR-0173, ADR-0278.

## Around the start

`RunOptions::around_spawn` gives a run a hook that the run calls in place of
starting the child. The hook calls `Spawn::start` itself, so it can hold a lock
for exactly the length of the start, or make a descriptor inheritable and close
it on exec again afterwards. The start returns a `Spawned`, the only value the
hook can return for success, so a hook that returns `Ok` has started the child.

A hook that fails ends the run with `RunError::Start`. A child that had already
started is killed and reaped, with its scope, when its `Spawned` drops. The
time the hook takes counts towards the deadline and is outside the time bound
of a run. The time the hook spends after the start counts towards
`ChildFinished::first_stdout`, because the run reads the child's output only
once the hook returns.

Why: ADR-0187.

## Input and output

The child's standard input is the null device, bytes that a thread writes
and then closes, the tool's own input, or a duplicate of a file or a pipe's
read end that the tool holds. The writer stops early, with no
failure, when the child closes its input.

`Input::Bytes` clears its buffer when it drops, so a secret given to a child
does not stay in the tool's memory. It clears that buffer alone, and the
`Debug` output of the settings prints only its length.

Each output stream has a `Capture`, which one constructor for each kind
returns. The default is `Capture::discard()`.

- `Capture::discard()` sends the stream to the null device.
- `Capture::inherit()` sends the stream to the tool's own. With
  `Scope::Child` and `Input::Inherit`, a child that the person answers stays
  in the tool's foreground group, and the tool carries on when it ends.
- `Capture::whole(limit)` keeps the stream's first `limit` bytes. A longer
  stream is over its limit, and `.over(..)` takes an `OverLimit` that decides
  what happens then: `Stop`, the default, stops the child, and `Sink` reads
  the rest of the stream and drops it, so the child runs to its end.
- `Capture::secret(limit)` keeps a secret, as
  [process runs](process-runs/README.md#a-secret-capture) describes.
- `Capture::tail(limit)` reads the whole stream and keeps its last `limit`
  bytes.
- `Capture::lines(queue, total)` splits the stream into lines and pushes
  each line, without its end, to a queue from `line_queue` while the child
  runs. A last line with no end is pushed when the stream ends. The first
  time the stream passes `total` bytes, it is over its limit, `.over(..)`
  decides what happens as for `whole`, and no line is pushed after that.
  `.end(..)` sets the byte that ends a line, such as a NUL, and the default
  is a newline. `.line(..)` sets the most bytes of one line, and without it
  only `total` applies. A line that passes it does the same as the stream
  with `LongLine::Over`, the default of `.long(..)`. With `LongLine::Skip` the
  run drops that line up to its end and delivers the next one, and
  `Captured::long_line` says that it dropped one.

`RunOptions::stdout_copy` and `stderr_copy` give a function each chunk of the
stream as the run reads it, whatever the capture keeps, so a tool can show the
output and keep a bounded copy. A function that blocks holds the reader and so
the child and the run. A function that panics gets no more chunks, the child
runs on, and the run ends with `RunError::Run`.

`Captured::over_limit` tells whether the kept bytes, or the lines
delivered, passed a limit, and `Captured::long_line`
tells whether one line passed its limit. `ChildFinished::first_stdout` gives the time from the
start to the first byte of standard output.

The caller takes each line with `Lines::recv` or `Lines::recv_timeout`,
which return `None` once the run has ended and the queue is empty. The run
ends the queue on every return path, including a start failure and a
cancel before the start. A full queue makes the run's reader wait, and the
child then waits on its full pipe. Once the run begins to stop the child,
a full queue drops each line at once. Once the child has exited by itself,
a full queue waits for the caller until half of `DRAIN_GRACE` has passed
since the reap, and then drops each line while the reader goes on reading
the pipe until `DRAIN_GRACE` after the reap. `Lines::lost` gives the last
dropped line after the run ends. It is the stream's last line when the
reader reached the end of the pipe. Three cases leave it as another line.
A process outside the child's group that holds the pipe open and goes on
writing, or a reader too slow to reach the end within the second half of
the grace, leaves it as the last line read when the reads ended, which can
be part of a line. A stream over its limit stops pushing lines while the
reader goes on, so `lost` is the last line dropped before the limit, and
`Captured::over_limit` shows that case. A later queued line clears `lost`,
so `None` does not show that no line was dropped. A caller that
drops its `Lines` lets the run read the rest of the stream and drop it, so
the child runs to its end. Each queue serves one run, so a `RunOptions`
value with a `Lines` capture serves one run too.

On Unix each read waits on its pipe with `poll`, so every thread that the
run starts is joined, even while a descendant outside the group holds a pipe
open. On Windows a reader blocks until its pipe closes, and ending the job
closes every pipe that the job's processes held.

Why: ADR-0171, ADR-0176, ADR-0188.

## Ending a run

A run ends when the child exits, when its deadline passes, when its
`Cancel` is cancelled, or when a `Whole` or `Lines` stream with
`OverLimit::Stop` passes its limit. `Outcome` tells these apart: `Ended` with
`Status::Code` or `Status::Signal` for the child's own end, `TimedOut`, and
`Stopped` with `StopReason::Cancelled` or `StopReason::OverLimit`.
A deadline that passes after the child exited gives the child's own exit.
`RunOptions::overdue` calls a report once when a time passes while the child
still runs, and the run then goes on waiting without signalling the child
([process runs](process-runs/README.md)).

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
second, more. On Unix each reader then takes what its pipe already holds,
without waiting, up to 1 MiB, so a copy function that blocked past the
drain grace still sees the end of the output. On Windows the reader stops
at the drain deadline.
A descendant outside the group that holds a pipe therefore holds the run
for at most one second after the reap, and keeps running. One that never
stops writing adds at most 1 MiB to what the run reads.

`RunOptions::report_survivors` makes the run check, before that kill, whether
any other process in the group still runs, and `ChildFinished::survivors` gives
the answer. It answers for a child that ended by itself, and a run that stopped
its child gives false. The check is off by default because on Linux it reads
every process in `/proc`. It reports on Linux and macOS alone, and never for
`Scope::Child`.

On Unix, for a child that the tool may signal, a run takes at most the
time to its deadline, plus the graces of its escalation, plus the reap
grace, plus the drain grace, plus the time that a hook around the start takes, plus the time that a copy
function blocks. A child that refuses the tool's signals, such as a setuid program,
holds the run until it exits. On Windows a reader blocks until its pipe
closes, so a process outside the job that holds a pipe, as a grandchild of
a child in `Scope::Child` can, holds the run until it exits.

Why: ADR-0171, ADR-0172, ADR-0174, ADR-0176, ADR-0178, ADR-0183, ADR-0184,
ADR-0187, ADR-0188, ADR-0189.

## Reaping

On Unix the child's process id is also its group's id, and another process
can take that id once the child is reaped. The crate therefore waits for
the child with `waitid` and `WNOWAIT`, which leaves it unreaped, kills what
is left of the group, and only then reaps it. macOS refuses a signal to a
group whose only process has exited, and the crate counts that refusal as
sent. On macOS a kill of a group can miss a process that is being forked,
so the crate kills the group again for as long as signal 0 finds a live
process in it.

After the reap the crate checks the group with signal 0, which delivers
nothing, until the kernel finds no process in it, so the processes that the
kill ended are gone too, including one that waited for its new parent to
reap it. It never sends another signal after the reap. Both waits end
`REAP_GRACE` after the child's exit, and a process that outlasts it, such
as one under an init process that reaps nothing, is left in the group.
After a wait that finds the child already reaped elsewhere (`ECHILD`), the
crate sends no further signal to its group, because the id may name
another group by then.

macOS also gives a wait for an exit a report that the child stopped, for
as long as it stays stopped, because `WNOWAIT` leaves that report in place.
The wait treats every report other than an exit alike, whether it says
stopped or continued: it consumes the report with a second wait for stops
and continues, which leaves an exit in place, and then waits again. It
therefore wakes once for each stop, and never polls while a stopped child
stays stopped. When it finds no report to consume, it checks again after
10 ms. Another wait in the tool for the child's stops or continues misses
each report that the crate consumed.

A run that panics or returns early still kills every process in its scope
and reaps the child, so a normal return and a panic that unwinds leave
nothing running. On Windows it ends the job. A tool that is killed
outright or crashes skips this: on Unix the group keeps running, and on
Windows the job's processes keep running, because process-wrap's std job
object does not ask Windows to end them when the job's last handle closes.

Why: ADR-0171, ADR-0173, ADR-0189.

## Forwarding the tool's signals

The off-by-default `forward` feature exists on Unix only. `forward::install`
starts one thread for the life of the process, and `forward::clean_up`
registers a function to run before the tool ends. A run lists its child
when its scope is `Scope::Group` or `Scope::Session`, and unlists it before
the reap,
both under one lock, so the forwarder never signals a reaped id.

When the tool receives SIGINT, SIGTERM or SIGHUP, the thread takes the
lock and holds it until the tool ends, so no child starts after the
signal. It sends the received signal, and then SIGCONT, to the scope of
every listed child as a run does, waits up to `FORWARD_GRACE`, one second,
for every listed child to exit, sends SIGKILL to the same processes, runs each clean-up, and then takes the signal's
default action. A clean-up that panics does not stop the others.

The forwarder leaves alone a signal that the tool ignores when
`forward::install` first runs, as a tool started with nohup ignores SIGHUP,
so the tool and its children keep running when that signal arrives. When
the tool ignores all three signals, `install` starts no thread.

A clean-up must not start a run in `Scope::Group` or `Scope::Session`, or
wait for a thread
that runs one, because that run waits forever for the lock that the
forwarder holds. A run in `Scope::Child` takes no lock.

`forward::handed_over` tells the forwarder that a child is about to take
the terminal. From then until the tool ends, the forwarder drops SIGINT,
so Ctrl-C reaches only that child, as ADR-0042 decides for a hand-over. It
still forwards SIGTERM and SIGHUP to the listed groups. The child that holds
the terminal is not on the forwarder's list, so `kill <tool>` during a
hand-over ends the tool and leaves the child on the terminal. A second signal has no effect while the
forwarder is handling the first, and the first signal decides how the tool
ends.

The forwarder and crumbkit's `interrupt` owner each end the tool on SIGINT, so a tool uses one of them ([interrupts](interrupts/README.md)).

The forwarder must be the only handler that ends the tool on SIGINT,
SIGTERM or SIGHUP. A tool that keeps crumbkit-usage's log beside the
forwarder starts it with `start_under(forward::clean_up)`. The log then
starts no signal thread, its line is a clean-up that runs in registration
order, and the line's duration includes the grace. A tool that calls plain `start`
beside `forward::install` has two handlers that each end it. The tool can
then end before its groups have stopped or with no line, and neither crate
can detect that.

Why: ADR-0171, ADR-0172, ADR-0179, ADR-0273.
