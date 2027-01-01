# crumbkit

Conventions for Rust command-line tools that people and agents can drill into:
one command grammar, compact output, a help tree that reveals one level at a
time, failures with stable codes and a next step, and a local usage log that
shows where callers waste effort.

crumbkit gives you a few types and traits that work with your own clap types and
your own `main`, and you adopt only the parts you want.

## Crates

The nine crates share one version, and their API reference is on
[docs.rs](https://docs.rs/crumbkit). The crumbkit crate README's
[Adding it](crates/crumbkit/README.md#adding-it) section shows the
dependencies that a tool needs.

- [crumbkit](crates/crumbkit/README.md) holds the command grammar, output,
  help tree, failures, and (behind the `child` feature) terminal hand-over.
- [crumbkit-codes](crates/crumbkit-codes/README.md) holds failures, codes,
  recoveries, calls, and `text_type!` without clap, for library crates.
  crumbkit re-exports them.
- [crumbkit-derive](crates/crumbkit-derive/README.md) derives `Failure`
  and `Row`, behind crumbkit's `derive` feature.
- [crumbkit-test](crates/crumbkit-test/README.md) checks a tool's CLI,
  mounts, document IDs, names, listings, and `SKILL.md` examples from a
  `#[test]`.
- [crumbkit-usage](crates/crumbkit-usage/README.md) records a lean local
  JSONL usage log per invocation.
- [crumbkit-skills](crates/crumbkit-skills/README.md) installs a tool's
  agent skill into the skills directories that coding agents read.
- [crumbkit-process](crates/crumbkit-process/README.md) runs another
  program and reads its output within limits and a deadline, plus signal
  disposition checks.
- [crumbkit-durable](crates/crumbkit-durable/README.md) replaces a file
  atomically, so a crash never leaves part of it written, and locks a lock
  file.
- [crumbkit-clock](crates/crumbkit-clock/README.md) provides an injectable
  `Clock` trait (`SystemClock`, `ManualClock`, `Deadline`) for code that
  needs deterministic time in tests.

The crates follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html)
and share one version. Before 1.0, a minor release, such as 0.12, may change
the API, and the [changelog](CHANGELOG.md) names each breaking change. A
patch release, such as 0.11.1, makes no breaking change.

## Rules for adopters

[Adopting crumbkit's standard](docs/standards/adoption.md) lists the rules
that each crate brings and how a repository adopts them.

## Licence

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this project by you, as defined in the Apache-2.0 license,
shall be dual licensed as above, without any additional terms or conditions.
