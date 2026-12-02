# ADR-0261. crumbkit's job runs the library checks

- Date: 2026-12-02
- Status: accepted
- Supersedes: ADR-0260, which it amends

## Context

ADR-0260 called the shared Rust lane with `library: true`, which adds a
`rustdoc` step (LIB-2) and a `features` step that runs
`cargo hack clippy --workspace --each-feature --all-targets` (LIB-5) to the
`lane` job. The `lane` and `crumbkit` jobs run in parallel, so the slower
one sets a pull request's wall time. In the seven successful pull-request
runs after ADR-0260, `lane` took 215 to 267 seconds and `crumbkit` took 90
to 122 seconds, the runs took 225 to 295 seconds, and the median that CI-3
measures rose to 251 seconds, over its limit of 240. The `features` step
took 85 to 108 seconds of each `lane` run and `rustdoc` 3 to 4 seconds.

ADR-0260 also replaced the pull-request run of
`cargo clippy --workspace --all-targets` with the shared lane's runs, so
pull requests stopped checking the workspace's default build, where shelf
turns on crumbkit's `miette` and `tracing` together. Only the nightly
Windows job checked it.

## Decision

These bullets amend ADR-0260's bullets on the `lane` and `crumbkit` jobs
and on the `features` step.

- `lane` calls the shared lane with `library: false`.
- `crumbkit` runs `cargo doc --workspace --no-deps` with warnings denied
  and `cargo hack clippy --workspace --each-feature --all-targets`, with
  cargo-hack at the shared lane's pin.
- `crumbkit` runs `cargo clippy --workspace --all-targets` on each pull
  request again.

## Consequences

`lane` runs about 90 to 110 seconds less, and `crumbkit` runs about that
much more. In the first pull-request run after the move, `lane` took 122
seconds and `crumbkit` 245 seconds, on a cache that held none of the new
steps' default-build artifacts, and the run took 254 seconds. `crumbkit`
is now the slower job and sits close to CI-3's limit, so the median that
the nightly `cargo xtask ci-time` measures decides whether the move is
enough. A later fix to the shared lane's
`rustdoc` or `features` step, or to its cargo-hack pin, reaches crumbkit
only when a pull request copies it into `ci.yml`.

Considered: raising CI-3's limit to 300 seconds and keeping
`library: true`, and leaving the default build to the nightly Windows job.
