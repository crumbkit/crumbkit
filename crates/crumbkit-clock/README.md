# crumbkit-clock

crumbkit-clock is the one place where a tool reads the clock. A tool that
adopts it refuses `Instant::now`, `SystemTime::now` and `thread::sleep` in
its `clippy.toml` and calls these functions instead, so no module of its own
reads the time ([ADR-0295]).

- [`now`] reads the monotonic clock, and [`wall`] reads the wall clock.
- [`since`] gives the time since an earlier instant, and [`left`] gives the
  time left before a deadline. Both are zero when the instant is on the
  other side of now, and neither panics.
- [`deadline_in`] gives the deadline a wait from now. A wait too long for
  an `Instant`, such as `Duration::MAX`, gives a deadline a century ahead.
- [`pause`] sleeps between two polls of a source that gives no event.
- `timestamp`, behind the `jiff` feature, reads the wall clock as a
  `jiff::Timestamp`.

A [`Deadline`] holds the instant by which work must end, and a [`Moment`]
reads both clocks so that an age is never smaller than the monotonic time
elapsed and still grows across a suspend. The `task` feature adds
`task::serving` and `task::remaining`, which bound each call of a
request's async work by the request's deadline on any executor
([ADR-0322]).

Code whose tests need to move time, such as a library that keeps ages,
takes a [`Clock`] ([ADR-0296]). [`SystemClock`] reads the system's clocks,
and `ManualClock`, behind the `testing` feature, stands still until a test
advances it, so no test sleeps.

The crate depends only on the standard library, and on jiff with the `jiff`
feature. The `task` feature adds no dependency.

## Adding it

```toml
[dependencies]
crumbkit-clock = "0.9"

[dev-dependencies]
crumbkit-clock = { version = "0.9", features = ["testing"] }
```

The `[dev-dependencies]` line is needed only for `ManualClock`.

## Example

```rust
use std::time::Duration;

// `ready` stands for a check of a source that gives no event, such as
// whether a port accepts a connection.
let ready = || true;
let deadline = crumbkit_clock::deadline_in(Duration::from_secs(5));
while !ready() && crumbkit_clock::left(deadline) > Duration::ZERO {
    crumbkit_clock::pause(Duration::from_millis(50));
}
```

[ADR-0295]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/clock/0295-the-clock-crate.md
[ADR-0296]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/clock/0296-a-clock-trait-and-a-manual-clock.md
[ADR-0322]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/clock/0322-deadline-moment-and-a-request-deadline.md
