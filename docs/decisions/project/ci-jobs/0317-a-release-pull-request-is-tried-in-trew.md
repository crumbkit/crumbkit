# ADR-0317. A release pull request is tried in trew

- Date: 2026-12-30
- Status: accepted

## Context

crumbkit 0.9.3, 0.9.4 and 0.9.5 came out within five hours on 27 December
2026, and crumbkit/trew took all three. A pull request merged between 0.9.4
and 0.9.5 corrected the default text of `commands list` and `schemas list`.
No release step built an app against the candidate before the tag, so the
change to those screens was first seen in the apps, after the release.

## Decision

- A `trial` workflow, in `.github/workflows/trial.yml`, runs on every pull
  request whose branch starts with `release-plz-`, which release-plz gives
  its release pull requests, or with `trial-`. `cargo xtask trial` clones
  crumbkit/trew's main without a token into a folder outside the checkout
  and builds `trew` twice in one target directory, with trew's own
  toolchain: once with every crumbkit requirement
  pinned exactly to the last published version, which the newest release
  tag names, and once pinned to the workspace version with a
  `[patch.crates-io]` table that points every published crate at the
  checkout. It runs `trew`, `trew commands list`, `trew schemas list` and
  `trew report` with both builds and writes the outputs and their
  differences to the run's summary.
- The check is red only when the build against the checkout fails and the
  build against the last release succeeds. A changed screen or a warning
  leaves it green. The summary's first line
  says when a failed build is expected because the release is breaking,
  and when the trial is void because trew does not build at the last
  release.
- The job is in neither `gate` nor `compliance`, so it blocks no merge. It
  lives outside `ci.yml`, so `cargo xtask ci-time` does not count it.
- The job holds a read-only token, keeps no credential in the checkout,
  names no environment, grants no `id-token` permission, reads no secret
  and uses no cache. trew's code therefore cannot reach the `crates-io`
  environment that publishing uses.
- Whoever merges a release pull request reads the trial summary first, as
  [Releases](../../../project/releases.md#the-release-trial) states, and the
  page also states how often an app in the crumbkit organisation takes a
  new crumbkit version.

## Consequences

Each push to a release pull request costs two uncached builds of trew, about
as long as one lane run each; a newer push cancels the older trial. The trial
runs none of trew's tests, so a change that only crumbkit-test's checks would
show does not appear in the summary. A release pull request opened by hand
needs a branch that starts with `trial-` for the trial to run.

trew was chosen because it is public, small, prints the screens that changed
on 27 December and took all three releases.

Considered: batching releases, more trial apps, running trew's tests, making
the check required, and a daily limit enforced in CI.
