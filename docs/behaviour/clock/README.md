# Clock

This page covers the crumbkit-clock crate, the one place where a tool reads
the monotonic clock and the wall clock and sleeps. The rustdoc of
[the crate](../../../crates/crumbkit-clock/src/lib.rs) describes each item.

## The crumbkit-clock crate

The crate depends on no other crumbkit crate. Without features it depends
only on the standard library, and its `jiff` feature adds jiff for
`timestamp`. Its `task` feature adds no dependency. The crate prints
nothing. Without `task` it keeps no state. With `task` it holds the current
request's deadline in a thread-local cell while a future that
`task::serving` returns is polled.

A tool that adopts it refuses `Instant::now`, `SystemTime::now` and
`thread::sleep` in its `clippy.toml` and calls the crate instead, so no
module of the tool needs an `#[expect]` to read the time.

Why: ADR-0295.

## Reading the time

- `now()` returns the monotonic clock's `Instant`, and `wall()` returns the
  wall clock's `SystemTime`.
- `since(earlier)` returns the time from `earlier` to now, and
  `left(deadline)` the time from now to `deadline`. Each returns zero when
  its instant is on the other side of now, so neither panics.
- `deadline_in(wait)` returns the instant `wait` from now. When an
  `Instant` cannot hold that instant, as for `Duration::MAX`, it returns
  the instant a century from now. A caller can therefore pass an unbounded
  wait without a panic.
- `pause(interval)` sleeps the calling thread for at least `interval`, for
  a loop that polls a source that gives no event.
- `timestamp()`, behind the `jiff` feature, returns the wall clock's reading
  as a `jiff::Timestamp`.

Why: ADR-0295.

## A clock that tests move

- The `Clock` trait has `now()` and `wall()`, which return the same two
  readings as the free functions. It needs `Send`, `Sync` and `Debug`, so a
  server can share an `Arc<dyn Clock>` between threads.
- `SystemClock` implements it with `now()` and `wall()`.
- `ManualClock`, behind the `testing` feature, starts at the system time
  and moves only when a test calls `advance(by)`, which moves both readings
  by `by`. Clones share one time. An advance past what an `Instant` or a
  `SystemTime` can hold, or past about 584 years in all, leaves the clock
  where it was.

Why: ADR-0296.

## Deadlines and ages

- `Deadline` holds the instant by which work must end. `Deadline::after(wait)`
  caps a wait too long for an `Instant` at a century, as `deadline_in`
  does, and `Deadline::at(instant)` takes an instant. `left()` returns the
  time left or zero, `passed()` returns whether no time is left,
  `earlier(other)` returns whichever comes first, and `instant()` returns
  the instant.
- `Moment` is a reading of both clocks, from `Moment::now()` or
  `Moment::of(&clock)`. `earlier.age_at(later)` returns the larger of the
  monotonic time and the wall-clock time from `earlier` to `later`, and a
  clock that moved back counts as no time on that clock. A wall clock set
  back therefore never makes an age smaller than the monotonic time
  elapsed, and a suspend or a wall clock set forward makes it larger.
- `task::serving(deadline, work)`, behind the `task` feature, returns a
  `Serving` future that runs `work` with `deadline` set for the thread
  during each poll and while it drops unfinished work, and puts back the
  previous value afterwards, even on a panic.
  Inside another request it keeps the earlier deadline.
  `task::remaining(limit)` returns the time left of the current deadline,
  at most `limit`, or `limit` outside any request. A client calls it when
  it sends, inside the work, and refuses the call itself when `remaining`
  returns zero.
  Work spawned onto another task does not see the deadline. Any executor
  runs the future.

Why: ADR-0322.
