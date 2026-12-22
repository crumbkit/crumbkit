# ADR-0278. A session scope signals the child and the session that it starts

- Date: 2026-12-22
- Status: accepted
- Supersedes: ADR-0172 and ADR-0189, which it amends
- Missed: ADR-0172 offered two scopes and did not decide how a tool runs a child that starts its own session with `setsid`, such as a sandbox launcher that must leave the caller's terminal.

## Context

`Scope::Group` starts the child as the leader of a new process group, and
`setsid` refuses a process that leads a group, so a child that calls
`setsid` fails. `Scope::Child` signals only the child's process id, so the
processes that a launcher starts survive a cancel, a deadline or an
escalation. A tool that runs such a launcher therefore kept a runner of its
own.

## Decision

- `Scope::Session` starts the child in the caller's process group on Unix,
  so that the child can call `setsid`.
- Each signal reads the child's process group. When the child leads its
  group, the child has called `setsid`, and the group gets the signal.
  Otherwise the child gets it, the group is read again, and the group gets
  it too when the child became a leader between the two reads. The child
  gets each signal once, or twice when its `setsid` falls between the reads.
  The SIGCONT that follows a graceful signal goes to the same processes.
- The crate never signals the caller's group for a session child. The
  child's id cannot name a group that the child does not lead, because the
  child is unreaped, so no other process can take its id, and the kernel
  gives no group an id that a live process holds.
- The reap and the report of survivors treat a session child as a group
  child, as ADR-0189 decides: kill the group until it is empty, reap the
  child, then check with signal 0 until the group is empty, within
  `REAP_GRACE`. A child that never called `setsid` leads no group, so both
  waits end at once.
- The `forward` feature lists a session child and signals it the same way.
- On Windows the session scope behaves as `Scope::Group`.
- `Scope` stays `#[non_exhaustive]`, so the new variant breaks no caller.
- The change adds no unsafe code (ADR-0273).

## Consequences

A signal reaches the child at every moment of the run, and after the
child's `setsid` every process in the group that the child leads. A signal
does not reach a process that the child started before its `setsid`, which
stays in the caller's group; a descendant that calls `setsid` or `setpgid`
itself; or the other members of a group that the child joins without
leading it. The rustdoc of `Scope::Session` lists each case.

Considered: starting the child in a new session from the crate, which
needs `pre_exec` and therefore unsafe code; signalling the caller's group,
which would stop the tool itself; a single read of the group, which misses
the group when `setsid` falls between the read and the signal.
