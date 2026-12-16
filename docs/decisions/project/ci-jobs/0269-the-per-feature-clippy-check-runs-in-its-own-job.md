# ADR-0269. The per-feature clippy check runs in its own job

- Date: 2026-12-16
- Status: accepted
- Supersedes: ADR-0261 and ADR-0011, which it amends

## Context

ADR-0261 moved the per-feature clippy check, the `features` step, from
`lane` to `crumbkit`. It left open whether the move was enough for CI-3,
whose limit is 240 seconds. The median of the last 20 successful
pull-request runs was 251 seconds before the move and 273 seconds on
2026-12-16, and the nightly `cargo xtask ci-time` step failed.

The slowest job sets a run's wall time. In the 40 successful pull-request
runs up to run 49788730409, `crumbkit` took a median of 263 seconds and
`lane` 146 seconds, and `crumbkit` finished last in 37 of the 38 runs that
were not reruns. The `features` step took a median of 116 seconds and the
rest of `crumbkit` 141 seconds. The check runs clippy once for each feature
of each package, so it costs about as much as the rest of either job
wherever it runs.

## Decision

These bullets amend ADR-0261's bullet on `crumbkit` and ADR-0011's bullet
that gives each feature build a step in an existing job.

- A `features` job runs
  `cargo hack clippy --workspace --each-feature --all-targets` in parallel
  with `lane` and `crumbkit`, on the same runner type and with the same pins.
- `gate` needs `features`, so the check still blocks a merge.
- `features` is a case of the suite `gates` in `standards.toml`, so the
  compliance report still shows a failure of the check on `main`.
- `crumbkit` keeps its other steps.

ADR-0011 put such checks in an existing job because a new job repeats the
setup. The setup takes about 25 seconds and the check takes more than four
times as long, so a job of its own shortens the run.

## Consequences

A pull request uses one more runner, and repeats the checkout, the toolchain
installation and the cache restore once more. Runs on `main` save one more
rust-cache. A pull request that runs before `main` has saved that cache
compiles the dependencies of every feature build.

In the first two pull-request runs after the change (runs 49798134943 and
49800069784), which restored no cache for `features`, `crumbkit` took 106 and
133 seconds, `lane` 150 and 126, and `features` 161 and 154. The runs took 173
and 165 seconds. The median passes CI-3's limit once enough such runs replace
the older ones.

Considered: raising CI-3's limit, moving the check to the nightly workflow, checking only the packages that a pull request changes, and splitting the check over several jobs with cargo-hack's `--partition`.
