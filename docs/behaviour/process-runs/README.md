# A run's lifecycle

A `crumbkit_process::run` follows one child from its start to its reap.
`RunOptions::overdue(at, report)` adds one state, overdue, in which the run
has reported a child that outlived a time and goes on waiting.
[Git runs](git.md) describes the `git` feature's runner, which runs git
through `run`.

States:

- **not started**
- **running**: the child runs, unreaped.
- **overdue**: `report` returned, and the child still runs, unreaped.
- **stopping**: the escalation is under way.
- **exited**: the child exited, and on Unix it stays unreaped through `WNOWAIT`.
- **reaped**
- **returned**

| From | Event | To | Effect |
| --- | --- | --- | --- |
| not started | cancel already cancelled | returned | `Stopped(Cancelled)`, no status |
| not started | spawn | running | |
| running | `at` passes, child alive | overdue | `report(Overdue)` runs once on the run's thread; no signal is sent |
| running, overdue | child exits | exited | |
| running, overdue | deadline passes | stopping | outcome `TimedOut` |
| running, overdue | cancel or over limit | stopping | outcome `Stopped(..)` |
| stopping | child exits | exited | |
| exited | group killed, child reaped | reaped | the group empties within `REAP_GRACE` |
| reaped | pipes drained | returned | within `DRAIN_GRACE`; `was_overdue` says whether `report` ran |

Crash points:

- `report` panics: the run catches the panic, kills the group, reaps, and
  returns `RunError::Run`.
- `report` blocks: the run acts on cancel, over-limit and the deadline only
  after `report` returns. The waiter still records the exit, and the reap
  follows.
- The child exits as `at` passes: the run checks the exit first. If the child
  exits between that check and the call, `report` receives the id of an
  exited, unreaped child, and the id stays reserved until the reap.
- The tool is killed while the run is overdue: on Unix the processes of the
  group keep running, and on Windows the processes of the job keep running, as
  they do for a run with no overdue time.

Invariants:

1. The run never signals the child because the overdue time passed.
2. `report` runs at most once, and only before the reap, so its id names the
   run's own child.
3. The run reaps the child on every path.
4. `Outcome` keeps its meaning, and only `ChildFinished::was_overdue` records
   the report.
5. An overdue time at or after the deadline never calls `report`.

Why: ADR-0237.

## An exit past the limit

A stream kept whole or as lines with `OverLimit::Stop` stops the child when
it passes its limit, and the run ends as `Stopped(OverLimit)`. The child can
exit before the run notices, and a process that the child started and that
holds the pipe can print past the limit while the run drains it after the
reap. `ChildFinished::outcome` then gives the exit, and the kept output is
cut short. `ChildFinished::ended` gives `Stopped(OverLimit)` in that case,
so a caller that needs all of the output it asked to keep reads one value.
A timeout and a cancel stay as they are, and a stream with `OverLimit::Sink`
never counts.

`Status::exit_status` gives the child's status as the standard library's
`ExitStatus`, whose text, such as `exit status: 3`, a message can show. On
Unix a code keeps its low eight bits, as a wait status holds them, and a
signal keeps its number. On Windows a code keeps all of its bits, and a
signal, which Windows does not have, reads as code 1.

Why: ADR-0303.

## A group whose child was reaped elsewhere

A `Group` is unreaped, reaped or gone. It is gone when a wait fails with
`ECHILD`, because another waiter reaped the child or the host ignores
`SIGCHLD`, so the child's id may name another group now.

| From | Event | To | Effect |
| --- | --- | --- | --- |
| unreaped | `reap` succeeds | reaped | the group was killed and emptied |
| unreaped | `reap` fails with `ECHILD` | gone | the child leaves the forwarder's list; nothing more is sent |
| unreaped | `reap` fails otherwise | unreaped | error returned; drop still kills and reaps |
| reaped, gone | `signal` | unchanged | refused; nothing is sent |
| gone | `reap` | gone | returns `NotFound`; nothing is waited for |
| unreaped | drop | dropped | SIGKILL to the group, then `reap` |
| reaped, gone | drop | dropped | nothing |

Crash point: another waiter reaps the child before the crate's first wait.
A signal sent in that window can reach a reused id, because the crate learns
that the child is gone only when its own wait fails.

Invariants:

1. No signal follows a `Group::reap` that reported the child gone or reaped.
2. The drop sends SIGKILL only to an unreaped group.
3. The run still reaps the child on every path where the child is still its
   own, so a wait that fails with another error leaves the drop to kill and
   reap.

## A secret capture

Each reader reads its pipe through a chunk buffer of 8 KiB. It clears the
bytes of each read after the capture and the copy function have seen them,
and clears the whole buffer again when it ends, returns an error or unwinds
from a panic. Every capture gets this.

`Capture::secret(limit)` keeps a stream's first `limit` bytes as
`Capture::whole` does, and `.over(..)` applies as it does there.

States of a secret capture's buffer:

- **reserved**: the keeper holds an empty `Zeroizing<Vec<u8>>` of capacity
  `limit`, before the first read.
- **filling**: the buffer holds up to `limit` bytes and never reallocates.
- **taken**: `ChildFinished::into_secret_stdout` or `into_secret_stderr`
  moved the buffer to the caller without copying it.
- **cleared**: the buffer dropped and zeroize wrote zeros over its whole
  capacity.

| From | Event | To | Effect |
| --- | --- | --- | --- |
| reserved | the run starts its reader | reserved | the keeper allocates `limit` bytes up front |
| reserved, filling | a read returns bytes | filling | the keeper copies up to the room left; the chunk's bytes are cleared |
| filling | the stream passes `limit` | filling | `over_limit` is set and `OverLimit::Stop` stops the child |
| filling | the caller calls `into_secret_stdout` | taken | the caller owns a `Zeroizing<Vec<u8>>` |
| filling | the caller calls `Captured::into_bytes` | taken | the caller owns a plain `Vec<u8>` that is not cleared |
| filling, taken | the buffer drops | cleared | |

Crash points:

- The reader panics or a read fails: the chunk buffer is cleared as the
  reader unwinds or returns, and the run returns `RunError::Run`. The
  secret buffer drops with the keeper and is cleared.
- `limit` cannot be reserved: `Vec::with_capacity` panics or aborts on the
  run's thread before the child starts.

Invariants:

1. A secret capture's buffer never reallocates, so no earlier copy of its
   bytes stays in freed memory.
2. The `Debug` output of a secret `Captured`, and of a `ChildFinished` that
   holds one, prints its byte count and none of its bytes.
3. Every `Captured` clears its bytes when it drops. Whole, tail and lines
   captures can leave earlier copies when they grow or move their bytes.

The crate cannot clear the operating system's pipe buffer, the child's
memory, copies that the compiler leaves in registers or on the stack, swap,
core dumps, or copies that the caller makes.

Why: ADR-0276.

## A session child's signals

`Scope::Session` is for a child that starts its own session with `setsid`,
such as a sandbox launcher that must leave the caller's terminal. On Unix
the child starts in the caller's process group, because `setsid` refuses a
process that leads a group, and it may call `setsid` at any moment. Each
signal that the run or the `forward` feature sends, and the SIGCONT that
follows a graceful one, goes where the child's group says. A signal reaches
neither a process that the child started before its `setsid`, which stays
in the caller's group, nor a descendant that calls `setsid` or `setpgid`
itself. The reap and the report of survivors treat the child's group as
`Scope::Group` does. On Windows the session scope behaves as
`Scope::Group`.

| Child's group when read | Effect |
| --- | --- |
| the child leads it | the group gets the signal |
| the caller's group, at both reads | the child alone gets the signal |
| the caller's group, then the child's own | the child gets it, then the group gets it too |

| From | Event | To | Effect |
| --- | --- | --- | --- |
| exited, no `setsid` | group killed, child reaped | reaped | no group has the child's id, so the reap returns at once |
| exited, after `setsid` | group killed, child reaped | reaped | the group empties within `REAP_GRACE` |

Crash point: the child calls `setsid` between the two reads of its group.
The child then gets the signal twice, and its new group gets it once.

Invariants:

1. The run never signals the caller's group.
2. The child gets every signal while it is unreaped.
3. A process that the child started before its `setsid` gets no signal.

Why: ADR-0278.
