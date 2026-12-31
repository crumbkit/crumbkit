# Performance standards

These rules are part of [crumbkit's standards](README.md), which say
how each rule gives its reason.

- **PERF-1.** Each benchmark in `benches/` stays within its limits on Callgrind's instruction count and DHAT's count of allocated blocks, and each limit is a measured count plus 10 percent, rounded up (ADR-0008). Gate: `cargo bench -p crumbkit-benches` in the `bench` job of `scheduled.yml`, which gungraun fails when a count goes over its limit; ADR-0011 says when the job skips it and where the failure is reported.
- **PERF-2.** The median wall time of a whole run of the release build of shelf, for `books list` and for `commands list --all --json --full`, stays within a budget of 10 ms and fails above 30 ms (ADR-0008). Gate: `cargo xtask run-time` in the `bench` job of `scheduled.yml`, which prints a warning above 10 ms and fails above 30 ms and when there are no runs to measure.
