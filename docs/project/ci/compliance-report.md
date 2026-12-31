# The compliance report

This page is part of [CI](../ci.md).

On each run on `main` that is not a pull request, `ci.yml` uploads trew's
report of `standards.toml` as the artifact `compliance`, which the crumbkit
compliance page reads. A daily scheduled run at 06:43 UTC runs the whole
workflow, so the newest report on `main` is never older than a day.

- `unmet` uploads the committed `standards/unmet-results.json` as the
  artifact `unmet-results`. The file fails KIT-8, KIT-USE-1 and KIT-USE-2
  whatever the jobs' results, because cargo-crumbkit does not meet them yet
  and the map records an exception for each. No job checks them, so no
  job's result can judge them. A rule leaves the file in the change that
  deletes its exception and binds it to a check that a job runs.
- `compliance` needs `lane`, `crumbkit`, `features`, `profiles`, `macos` and
  `unmet`, and runs even when one of them failed. It calls trew's
  `compliance.yml` at the commit of its tag v0.9.0 with GitHub's `needs`
  document and the artifact `unmet-results`, and uploads the report. When
  `unmet` failed, the artifact is missing and `compliance` fails without a
  report. `trew results from-jobs` reads the `[[job]]` entries of
  `standards.toml` and gives the result of each job that tests crumbkit to
  the case of the suite `gates` of the same name: `success` passes the case,
  `failure` fails it, and `cancelled`, `skipped` or `abandoned` leaves it
  not run. GitHub documents only the first four results, but it has reported
  a job that was cancelled while it ran as `abandoned`. The `lane` job's
  entry also gives its result to KIT-1, KIT-2, KIT-3, KIT-4, KIT-5, KIT-6,
  KIT-7, KIT-9, KIT-DUR-1, KIT-DUR-2, KIT-PROC-1 and KIT-SKILL-1, because
  the lane's clippy and workspace tests run every check that
  `crumbkit-standards.toml` binds to them. KIT-3's binding also names a
  review of each new code's area. That review happens in the pull request
  that adds the area to `AREAS` in cargo-crumbkit's `src/tests.rs`, whose
  test fails while a code's area has no entry there. cargo-crumbkit's
  `tests/standards.rs` checks the entries, the file and both jobs.

The `lane / lane`, `crumbkit`, `features` and `macos` jobs use rust-cache,
and only a run on `main` saves a cache. A pull request restores the cache that
`main` saved, so pull requests skip the time of saving and leave the cache
storage to `main`.

Why: ADR-0011, ADR-0260, ADR-0261, ADR-0269.
