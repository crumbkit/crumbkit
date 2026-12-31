# crumbkit

Conventions for Rust command-line tools that people and agents can drill into:
one command grammar, compact output, a help tree that reveals one level at a
time, failures with stable codes and a next step, and a local usage log that
shows where callers waste effort.

crumbkit gives you a few types and traits that work with your own clap types and
your own `main`, and you adopt only the parts you want.

## Crates

The seventeen crates share one version, and their API
reference is on [docs.rs](https://docs.rs/crumbkit). The crumbkit crate README's
[Adding it](crates/crumbkit/README.md#adding-it) section shows the
dependencies that a tool needs.

- [crumbkit](crates/crumbkit/README.md) holds the command grammar, the
  output, the help tree and the failures.
- [crumbkit-codes](crates/crumbkit-codes/README.md) holds the failures,
  codes, recoveries and calls without clap, for a library crate, and
  crumbkit re-exports them.
- [crumbkit-derive](crates/crumbkit-derive/README.md) derives `Failure`
  and `Row`, behind crumbkit's `derive` feature.
- [crumbkit-test](crates/crumbkit-test/README.md) checks a tool against the
  conventions from a `#[test]`.
- [crumbkit-aliases](crates/crumbkit-aliases/README.md) expands a person's
  own command aliases.
- [crumbkit-usage](crates/crumbkit-usage/README.md) keeps the local usage
  log.
- [crumbkit-skills](crates/crumbkit-skills/README.md) installs a tool's
  agent skill into the skills directories that coding agents read.
- [crumbkit-child](crates/crumbkit-child/README.md) hands the terminal to
  another program.
- [crumbkit-process](crates/crumbkit-process/README.md) runs another
  program and reads its output within limits and a deadline.
- [crumbkit-durable](crates/crumbkit-durable/README.md) replaces a file
  atomically, so a crash never leaves part of it written, and locks a lock
  file.
- [crumbkit-signal](crates/crumbkit-signal/README.md) tells whether the
  process ignores a signal, and holds crumbkit's only unsafe code.
- [crumbkit-client](crates/crumbkit-client/README.md) reads another
  crumbkit tool's JSON output and failure document into typed results.
- [crumbkit-clock](crates/crumbkit-clock/README.md) reads the clock, so a
  tool's own code never does.
- [crumbkit-value](crates/crumbkit-value/README.md) writes the conversions
  of a text type that only a check builds.
- [crumbkit-query](crates/crumbkit-query/README.md) parses a search that a
  person types and prints its canonical text.
- [crumbkit-markdown](crates/crumbkit-markdown/README.md) writes a Markdown
  reference of every command.
- [cargo-crumbkit](crates/cargo-crumbkit/README.md) is the
  `cargo crumbkit` subcommand, which weighs a tool's help and writes its
  reference.

The crates follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html)
and share one version. Before 1.0, a minor release, such as 0.2, may change
the API, and the [changelog](CHANGELOG.md) names each breaking change. Each
release pull request runs cargo-semver-checks against the last published
version. A patch release, such as 0.1.1, makes no breaking change.

## Rules for adopters

[Adopting crumbkit's standard](docs/standards/adoption.md) lists the rules
that each crate brings and how a repository adopts them.

## Licence

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this project by you, as defined in the Apache-2.0 license,
shall be dual licensed as above, without any additional terms or conditions.
