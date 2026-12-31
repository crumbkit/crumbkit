# ADR-0322. A deadline, a moment and the deadline of a request

- Date: 2026-12-31
- Status: accepted

## Context

A public crumbverse server keeps three pieces of time code that a store
kit and a sign-in kit in another public repository need as well. It bounds
each store call by what remains of the request that makes it, through a
Tokio task-local deadline. It ages each fetched signing key by a reading
of both clocks, so a wall clock set back cannot make a withdrawn key look
younger than the time the server held it. And it passes deadlines as bare
`Instant` values, which say nothing about which instant is a deadline.

crumbkit's dependency policy rules out an async runtime (ADR-0003), and
cargo-deny bans tokio across every feature.

## Decision

- crumbkit-clock adds `Deadline`, a copyable wrapper of an `Instant` with
  `after`, `at`, `left`, `passed`, `earlier` and `instant`. `after` uses
  `deadline_in`, so it caps a wait too long for an `Instant` at a century
  and never panics.
- crumbkit-clock adds `Moment`, a reading of both clocks, with `now`, `of`
  and `age_at`. `age_at` returns the larger of the monotonic time and the
  forward wall-clock time elapsed. A wall clock set back therefore counts
  as no wall time, and a suspend, which the monotonic clock does not count
  on Linux and macOS, still ages a reading. `Moment` has no constructor
  from raw readings: a test that moves the wall clock alone implements
  `Clock`, as ADR-0296 says.
- A `task` feature adds the module `task` with `serving(deadline, work)`,
  `remaining(limit)` and `Serving`, the future that `serving` returns. It
  sets the deadline in a thread-local cell for the length of each poll,
  and while it drops work that has not ended, and puts the previous value
  back afterwards, even when the work panics. It behaves as
  a Tokio task-local value does, runs on any executor and adds no
  dependency, so ADR-0003 holds. Inside another request the work keeps the
  earlier of the two deadlines, so nested work never extends the request
  that started it.

## Consequences

The server and both kits share one definition of a key's age and of a
request's deadline. A future that `serving` returns boxes its work, which
costs one allocation per request. Work that a request spawns onto another
task does not see the request's deadline, as with a Tokio task-local.

Considered: tokio's `task_local!` behind the feature, which needs an
exception to the ban of ADR-0003; a pinned projection without the box,
which needs unsafe code or a new dependency; `Moment::new` and addition of
a duration, which only tests use; a `ManualClock` method that moves the
wall clock alone, which ADR-0296 already declined.
