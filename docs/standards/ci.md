# CI standards

These rules are part of [crumbkit's standards](README.md), which say
how each rule gives its reason.

- **CI-1.** Every workflow starts with `permissions: {}`, each job grants only the permissions it needs, and every action is pinned to a full commit SHA with a comment naming its version (ADR-0011). Gate: zizmor, which the shared lane's `workflows` step runs on the whole repository, covering the workflows and `.github/dependabot.yml`, and which fails on a workflow without `permissions: {}`, on broad permissions, and on an action pinned by a tag or branch.
- **CI-2.** Every dependency uses a licence and a source that `deny.toml` allows, and every declared dependency is used (ADR-0012). Gate: `cargo deny check bans licenses sources` and `cargo shear` in the shared lane's `deny` and `shear` steps.
- **CI-3.** The median pull-request run of `ci.yml` takes at most 4 minutes of wall time (ADR-0011, ADR-0220). The median covers the last 20 successful pull-request runs, and a run's wall time is the time from its start to its last update. Gate: `cargo xtask ci-time` in the nightly job of `scheduled.yml`, which fails above 240 seconds and when there are no runs to measure; ADR-0011 says where the failure is reported.
- **CI-4.** The workspace builds without warnings and its tests pass on Windows, crumbkit's tier-2 platform, on the newest commit of `main` (ADR-0003, ADR-0011). Gate: the `windows` job of `scheduled.yml`, which runs clippy, the tests and the doctests on `windows-latest` each night that `main` changed since it last passed; ADR-0011 says where the failure is reported, and no release waits for it.
