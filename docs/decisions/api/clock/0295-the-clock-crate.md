# ADR-0295. The clock crate

- Date: 2026-12-26
- Status: accepted

## Context

Eleven crates across the public crumbverse repositories each hold their own
`clock.rs`, the one module that their `clippy.toml` lets read the clock.
The copies differ in small ways. One adds a duration to `Instant::now()`
and panics when the duration is too long for an `Instant`, where another
caps the deadline at a century. Each copy also repeats the same `#[expect]`
reasons.

## Decision

- A new published crate, crumbkit-clock, holds the free functions that
  read the clock: `now`, `wall`, `since`, `left`, `deadline_in` and
  `pause`, and `timestamp` behind a `jiff` feature. Each is a function the
  adopting crates already use.
- `since` and `left` saturate at zero. `deadline_in` gives a deadline a
  century ahead for a wait that an `Instant` cannot hold.
- The crate depends on no other crumbkit crate and, without features, on
  nothing beyond the standard library, so a tool that does not use crumbkit
  can adopt it. It shares the workspace version (ADR-0012).
- No caller moves in this change. Each adopting repository deletes its
  `clock.rs` and points its `clippy.toml` at the crate in a later change.

## Consequences

An adopting tool's `clippy.toml` refuses the clock reads in its own code,
and the reads inside crumbkit-clock are outside its lint, so the tool needs
no `#[expect]` for them. The first version of crumbkit-clock is published
by hand before the change merges, because crates.io trusted publishing
cannot publish a crate's first version. A tool that needs to control time
in its tests still needs a clock it can replace, which the free functions
do not give.

Considered: a `Deadline` type, which only one public crate would use; a
crate that also holds a clock trait from the start, which is a separate
step with its own users; keeping the copies, which keeps their differences.
