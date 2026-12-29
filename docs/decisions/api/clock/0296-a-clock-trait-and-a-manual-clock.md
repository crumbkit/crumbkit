# ADR-0296. A clock trait and a manual clock

- Date: 2026-12-26
- Status: accepted

## Context

The free functions of crumbkit-clock (ADR-0295) read the real clock, so a
test of code that calls them cannot move time without sleeping. Two public
crumbverse repositories each define their own clock trait, a system clock
and a test clock with an `advance` method, for code whose tests check
ages, expiries and idle limits.

## Decision

- crumbkit-clock adds a `Clock` trait with `now()`, which returns an
  `Instant`, and `wall()`, which returns a `SystemTime`, and `SystemClock`,
  which implements it with the free functions.
- The trait requires `Send`, `Sync` and `Debug`, so a server can keep an
  `Arc<dyn Clock>` in a type that derives `Debug` and share it between
  threads.
- A `testing` feature adds `ManualClock`. It starts at the system time,
  stands still until a test calls `advance(by)`, and moves both readings
  together. Clones share one time through an atomic count of nanoseconds,
  so a read takes no lock. An advance too far for an `Instant`, a
  `SystemTime` or the count leaves the clock where it was, so no call
  panics.
- A test clock that moves the wall time alone, as when the system clock is
  set back or the host is suspended, stays in each crate that needs it and
  implements the trait.

## Consequences

A crate's release build has no `ManualClock` unless the crate turns on
`testing` outside `[dev-dependencies]`. A library that takes a clock adds a
parameter or a field for it, which the free functions do not need.

Considered: a `ManualClock` method that moves the wall time alone, which
two test clocks need, where one of them also moves the wall time back, so
each keeps its own clock; a clock that returns one combined reading of both
clocks, which one tool uses; a lock in place of the atomic count, which a
test that reads the clock from many threads would contend on.
