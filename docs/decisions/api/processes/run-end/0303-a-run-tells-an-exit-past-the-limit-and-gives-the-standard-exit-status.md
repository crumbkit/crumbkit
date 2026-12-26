# ADR-0303. A run tells an exit past the limit and gives the standard exit status

- Date: 2026-12-26
- Status: accepted

## Context

A run stops its child when a stream that stops it passes its limit, and
ends as `Stopped(OverLimit)`. The child can exit before the run notices,
or a process that holds the pipe can print past the limit while the run
drains it after the reap, so the outcome is then an exit while the kept
output is cut short. Callers that run git
each checked `Captured::over_limit` beside the outcome to catch that
case. Several callers also turned a `Status` back into the standard
library's `ExitStatus`, for its text in a message, each with the same
wait-status arithmetic.

## Decision

- The run records whether a stream whose `OverLimit` is `Stop` passed
  its limit, before or after the child exited, from the same flag that
  stops the child. `ChildFinished::ended()` returns the outcome with an
  exit replaced by `Stopped(OverLimit)` when that flag is set.
- `outcome()` does not change, so a caller that reads it sees what it
  saw before.
- A timeout and a cancel keep their outcome, because they say why the
  run ended first. A stream with `OverLimit::Sink` passed its limit by
  the caller's choice, so it never counts, and `Captured::over_limit`
  still tells it.
- `Status::exit_status()` returns an `ExitStatus`: on Unix a code keeps
  its low eight bits and a signal its number, as a wait status holds
  them, and on Windows a code keeps its bits and a signal reads as code 1.
- A run cancelled before it started a child is built in one place.

## Consequences

A caller that needs all of the output it asked to keep matches on
`ended()` alone. A caller that matched `outcome()` keeps working.

Considered: changing `outcome()` itself, which would change what every
caller sees and hide that the child exited by itself; and returning an
`ExitStatus` from `ChildFinished`, which would drop the run's own `Status`
type from the one place that gives it.
