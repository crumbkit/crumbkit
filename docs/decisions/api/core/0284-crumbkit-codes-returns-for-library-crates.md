# ADR-0284. crumbkit-codes holds the failure model for library crates

- Date: 2026-12-24
- Status: accepted
- Supersedes: ADR-0097

## Context

ADR-0097 merged the clap-free crate of ADR-0032 back into crumbkit, because
no crate used it alone, and said that the split could return when such a
crate exists. Six library crates in three crumbkit tools now exist that
parse no command line and keep a private copy of crumbkit's failure model:
their own refusal or recovery type, their own code table, their own copy of
`quote`, or commands written in free text. They avoid crumbkit because it
builds clap. crumbkit-test's twin and recovery checks never see their codes,
and the tool that calls each library maps its errors by hand.

## Decision

- A published crate, crumbkit-codes, holds the types that compile without
  clap and that these libraries copy: `Code`, `CodeBuf`, `Spelling`,
  `Segment` and `RuntimeCodeError`; `Failure`, `Error`, `AsFailure`,
  `Recovery` and `Then`; `Call`, `CallArg`, `CallTarget` and `CallError`;
  `Program`; `Field` and `FieldValue`; `Shown` and `shown!`; `ToolName`; and
  the text functions `quote` and `escaped`. `Error::unclassified`, the
  conversion of a `miette::Report` and `Failure::diagnostic` move with
  `Error` and `Failure`, because the orphan rule lets only the crate that
  defines a type add inherent methods or a foreign trait's impl to it.
- crumbkit depends on crumbkit-codes and re-exports each item at the path
  it had, so no tool's imports or signatures change. `crumbkit::shown` is
  crumbkit-codes' module, and `crumbkit::help::quote` and
  `crumbkit::codes::REPORT_UNCHECKED` name crumbkit-codes' items.
- `RenderCall`, which reads a `clap::Command`, stays in crumbkit, and so do
  `Step`, `Document` and the row types. `ToolName::document` takes any type
  that implements crumbkit-codes' hidden `Renamed` trait, which crumbkit
  implements for `Document`, so the method keeps its name and is no longer
  `const`. The getters of `Call` and the segment rules that crumbkit reads
  across the crate boundary are public and hidden from the docs.
- crumbkit-codes' `derive` feature re-exports `#[derive(Failure)]`. A
  library writes `#[failure(crate = ::crumbkit_codes)]`, a key that the
  derive already reads, so crumbkit-derive does not change. crumbkit's
  `derive` feature takes the derive through crumbkit-codes' feature, so
  `crumbkit::Failure` names the trait and the macro as before. A tool
  forwards to a library's failure with `#[failure(forward)]`, and its test
  passes the library's `CODES` to the twin and recovery checks beside its
  own, as for any forwarded type.
- crumbkit-codes depends on serde, serde_json and schemars, which crumbkit
  already builds. schemars comes with `Shown`, whose `schema` method a row
  reads. `cargo tree -p crumbkit-codes -e normal` listed 14 crates besides
  crumbkit-codes when this record was written, and no clap. syn is among
  them, because schemars depends on ref-cast, whose derive builds it. `deny.toml` lets only listed crates depend on clap directly, so
  `cargo deny check bans` fails when clap enters crumbkit-codes' tree.
- ADR-0097's rule for a crate boundary stands: a boundary exists when a
  consumer that exists today needs the smaller crate. The document and row
  types stay in crumbkit until a crate needs them without clap.

## Consequences

- The workspace publishes fourteen crates, and a tool's lock file gains
  crumbkit-codes.
- A library adopts crumbkit's failures without clap, and its codes and calls
  reach crumbkit-test's checks through the tool that forwards them.
- A crate boundary costs hidden public getters on `Call`, a hidden trait for
  `ToolName::document`, and one more publish step, which ADR-0097 counted.
- The first version of crumbkit-codes is published by hand, because crates.io
  trusted publishing cannot publish a crate's first version.

Considered: clap behind an optional default feature of crumbkit, which
ADR-0032 rejected for the cfg attributes and the second CI build it needs;
new `Coded`, `CallPath` and `Next` types, which hold nothing that `Failure`,
`Call` and `Recovery` do not; crumbkit-derive finding the crate from the
caller's manifest, which adds a dependency; and the name `crumbkit-failure`.
