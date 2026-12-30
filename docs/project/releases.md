# Releases

The sixteen published crates of the [repository layout](README.md#repository-layout)
share one version, one `CHANGELOG.md` and, for each release, one tag,
`v` and the version. They release together, because crumbkit re-exports
crumbkit-codes' items and crumbkit-derive's macro, and seven others depend
on crumbkit. crumbkit-codes depends only on crumbkit-derive, under its
`derive` feature.
crumbkit-signal, crumbkit-durable, crumbkit-clock and crumbkit-value depend
on no other crumbkit crate, crumbkit-process only on crumbkit-signal, and
crumbkit-client only on crumbkit-process; they share the version so the
changelog and tag cover every crate.
`release-plz.toml` gives the changelog and tag to crumbkit alone.

Why: ADR-0012, ADR-0284.

## The release pull request

release-plz opens a release pull request on each push to `main` and
publishes the versions it sets when that pull request merges, so a release
is one reviewed pull request. The release pull request moves the
hand-written changelog entries under the new version's heading, because
each entry links to its item, which an entry generated from a commit
message would not.

A GitHub App's token opens the release pull request, because GitHub runs no
workflow on a pull request that a job's own token opens, and the ruleset
requires the `gate` check. The token can write only this repository's
contents and pull requests. The App's client ID is the organisation
variable `RELEASE_APP_CLIENT_ID`, because it is public. Its private key is
the organisation secret `RELEASE_APP_PRIVATE_KEY`, which `secrets.toml`
records. The owner replaces the key with `scripts/rotate-release-key`, which
reruns the release pull-request job of crumbkit and of starmap with the new
key before it asks for the old key to be deleted.

Why: ADR-0012, ADR-0011, ADR-0013.

## The release trial

Every release pull request runs the `trial` workflow, which builds
crumbkit/trew against the last published crumbkit and against the pull
request's checkout, runs its default commands with both builds and writes
the outputs and their differences to the run's summary. It runs on a branch
that starts with `release-plz-` or `trial-`, so a release pull request
opened by hand uses a `trial-` branch.

Whoever merges the release pull request reads the trial summary first. A
changed screen that the candidate's changelog section does not describe is
fixed on `main` first, by a changelog entry or by a code change, and so is
a failed build in a release that is not breaking. A failed build in a
breaking release is expected. A trial that says it is void, because trew
does not build at the last release, does not hold the release.

Why: ADR-0317.

## How often apps move

An app in the crumbkit organisation takes at most one new crumbkit version
per UTC day. The day is the day the first pull request that carries the new
version merges, and Dependabot's merges count. The app's other pull requests
for that version, such as its lock file, its CI's cargo-crumbkit pin and its
adoption map, may follow the same day. A later release waits until the next
UTC day, and the app then moves straight to the newest release. A release
whose changelog section lists a fix under `### Security` may move at once,
and so may a move that the owner orders for that day by naming the version.

Why: ADR-0317.

## Frozen schemas

Before the release pull request merges, a person runs
`RELEASED_SHAPES=freeze cargo test --workspace released` and merges the files
it changes to `main`. The freeze writes the schemas that the release
publishes into each package's `tests/released/`, which
[`check_released_shapes`](../behaviour/schemas/commands.md#released-shapes)
compares later schemas with. The `shapes` job of `release.yml` repeats the
freeze when the workspace's version has no tag, and stops the release when
that changes a file. Merging the freeze then lets the next push to `main`
publish the release.

Why: ADR-0283.

## Publishing

release-plz publishes through crates.io trusted publishing. crates.io
trusts the `release.yml` workflow of `crumbkit/crumbkit` in the `crates-io`
environment, and no crates.io token is stored. Trusted publishing cannot
publish a crate's first version, so the owner publishes 0.1.0 by hand. Both
jobs of `release.yml` run only while the repository variable
`RELEASE_ENABLED` is `true`, which the owner sets after that first publish,
so a merge before then publishes nothing and fails no job.

Why: ADR-0012.

## API promises

[API promises](../behaviour/adoption/README.md#api-promises) states what a
version promises to adopters.

Why: ADR-0002.
