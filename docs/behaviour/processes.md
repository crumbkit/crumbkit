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

crumbkit-process depends on neither crumbkit nor crumbkit-child,
because it prints nothing and parses no command line. It
takes a `std::process::Command` that the tool built, so the tool still
chooses the program, its arguments and its environment. On Unix it depends
on rustix, and on Windows on process-wrap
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

[Input and output](processes/input-and-output.md) has its own page.

## Ending a run

[Ending a run](processes/ending-a-run.md) has its own page.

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
crate and its forwarder send no further signal to the group, whose id
may name another group.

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
