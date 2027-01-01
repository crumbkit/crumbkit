# crumbkit-clock

Injectable clocks and saturating deadlines for testable Rust code.

- [`Clock`] trait with [`SystemClock`] for production and `ManualClock` (behind
  the `testing` feature) for deterministic tests without sleeping.
- [`Deadline`] for non-panicking monotonic deadlines, and [`Moment`] for
  combined monotonic + wall-clock ages.
- `task` feature for request-scoped async deadlines.

Code that does not need injectable time should call `std::time::Instant::now`
or `std::time::SystemTime::now` directly.
