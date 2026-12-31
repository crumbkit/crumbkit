# Project

These pages describe how the crumbkit repository is laid out, built,
checked, tested and released. [Behaviour](../behaviour/README.md) describes
what crumbkit does for a tool. Each section ends with the records that give
its reasons.

- [Dependencies and platforms](dependencies/README.md): what each dependency and
  feature adds, the MSRV, and the supported platforms.
- [Checks](checks.md): lints, the xtask checks and the supply-chain checks.
- [Testing](testing.md): golden files, end-to-end tests, property tests and
  performance budgets.
- [CI](ci.md): the pull-request lane, the scheduled lane and the ruleset.
- [Releases](releases.md): versions, the changelog, release pull requests
  and publishing.
- [Documentation](documentation.md): where each kind of fact lives.

## Repository layout

crumbkit is a virtual workspace.

| Path | Holds |
| --- | --- |
| `crates/crumbkit-derive` | The published procedural macro crate of `#[derive(Failure)]`, which crumbkit re-exports behind its `derive` feature. |
| `crates/crumbkit` | The published runtime crate, which also holds the document and row types that need no clap. |
| `crates/crumbkit-test` | The published crate of convention checks. |
| `crates/cargo-crumbkit` | The published crate of the `cargo crumbkit` subcommand, which measures a tool's help and writes its command reference. |
| `crates/crumbkit-aliases` | The published crate that expands a person's aliases. |
| `crates/crumbkit-child` | The published crate that hands the terminal to a child program. |
| `crates/crumbkit-process` | The published crate that runs a child program and reads its output. |
| `crates/crumbkit-usage` | The published crate of the usage log and the `self usage` and `self figures list` commands that read it. |
| `crates/crumbkit-skills` | The published crate that installs a tool's agent skill. |
| `crates/crumbkit-markdown` | The published crate that writes a tool's command reference. |
| `crates/crumbkit-durable` | The published crate that replaces a file atomically and locks a lock file. |
| `crates/crumbkit-codes` | The published crate that holds the failure model, the codes and the calls without clap, which crumbkit re-exports. |
| `crates/crumbkit-signal` | The published crate that tells whether the process ignores a signal, which holds crumbkit's only unsafe code. |
| `crates/crumbkit-client` | The published crate that reads another crumbkit tool's JSON documents and failure document. |
| `crates/crumbkit-clock` | The published crate that reads the monotonic clock and the wall clock and sleeps. |
| `crates/crumbkit-value` | The published crate whose `text_type!` macro writes the conversions of a checked text type. |
| `crates/crumbkit-query` | The published search parser. |
| `examples/shelf` | An unpublished example package with a `shelf` binary. |
| `examples/reading` | An unpublished example package with a `reading` binary that adds a command for each reading list at run time. |
| `examples/tutorial` | An unpublished package with one `pantry` binary for each step of the [tutorial](../tutorial.md). |
| `examples/units` | An unpublished library whose only dependency is crumbkit, which checks that `crumbkit::shown!` needs no serde or schemars in the calling crate. |
| `benches` | The unpublished benchmark package. |
| `xtask` | The unpublished crate of repository checks. |
| `scripts` | Scripts that the owner runs, such as `rotate-release-key`, which replaces the release App's private key. |

`Cargo.lock` is committed, and each published crate lists its files in
`include`. Modules and unit tests follow the file layout of RUST-6 and
RUST-7, so each file name says which module it holds, and code and tests
read separately.

Why: ADR-0014, ADR-0284, ADR-0001.
