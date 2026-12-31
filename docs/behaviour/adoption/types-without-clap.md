# The types that need no clap

This page is part of [Adoption](README.md).

[crumbkit-codes](../../../crates/crumbkit-codes/README.md) holds the
failure model without clap: `Code`, `CodeBuf` and `Spelling`, `Failure`,
`Recovery`, `Then`, `Error` and `AsFailure`, `Call`, `CallArg`,
`CallTarget` and `CallError`, `Program`, `Field` and `FieldValue`, `Shown`,
`ToolName`, `quote` and `escaped`. A library crate depends on it to return
typed failures without building clap, and crumbkit re-exports each item at
its own path, so a tool imports them from crumbkit.

crumbkit holds the other types that compile without clap beside the
parsing, help and output that read a `clap::Command`: `Document`, `Row`,
`Rows`, `Shape` and `NoRow`, `Listing`, `Batch`, `Prose`, `Bytes`, `Age`,
`Elapsed` and `Stream`. A crate that uses them builds clap through
crumbkit, until a crate that needs them without clap exists.

- `hex(bytes)` writes two lowercase digits for each byte. `line_of(text,
  offset)` returns the line, counted from 1, that a byte offset falls on;
  an offset inside a character or past the end counts the newlines before
  it.
- `parse_duration(text)` reads a length of time, such as `500ms`, `30s`,
  `5m`, `1h 30m`, `2 hours`, `7d` or `2w`, through jiff's friendly format,
  with days and weeks of 24 hours each, a bare `0` as no time, and months,
  years and negative lengths refused. `Size` parses a number and a unit,
  `B`, `KiB` to `TiB` or `K` to `T` in 1024s, or `KB` to `TB` in 1000s,
  with up to 9 decimals that round down to whole bytes. It prints below
  1024 as `<n> B` and above in the largest binary unit up to `EiB` with
  one decimal, such as `5.3 GiB`, and its JSON form is the number of
  bytes. A refusal of either is one message with examples, which never
  repeats the text.
- The `toml` feature adds `toml_problem(text, error)`, which returns a
  toml parse error as a `TomlProblem`: toml's message with each run of
  whitespace as one space, and the line and the column, in characters,
  where the error starts. Its `Display` is one line, `<message> at line
  <line> column <column>`. The message can quote part of the text, so a
  tool that parses a file that may hold a secret does not show it.

- A result's `Shape` names its kind, which crumbkit reads through the
  sealed supertrait of `Rows`, so `schemas::document_schema` builds
  the fields of a document from its result type, and `Document::untyped`
  returns the same id as a `Document<()>`, so a `Leaf` keeps a document
  without its type.
- `Call` holds its data in crumbkit-codes, and crumbkit's sealed
  `RenderCall` trait gives it the `render` method that reads a
  `clap::Command`. `Call::help` and `Call::target` are public and
  documented, and the getters that crumbkit reads across the crate boundary
  are public and hidden from the docs.
- `FieldValue::from_json` reads a failure field back from a
  `serde_json::Value`, so a test or a tool that reads failure fields from
  JSON does not copy the conversion. It puts serde_json's major version into
  crumbkit's API.
- The `derive` feature re-exports
  [`#[derive(Failure)]`](../failures/derive.md) through crumbkit-codes and
  `#[derive(Row)]` from crumbkit-derive beside the traits of the same names.
  crumbkit-codes holds
  [`Error::unclassified`](../failures/README.md#unclassified-errors).
- The `miette` feature adds `Failure::diagnostic` and the conversion of a
  `miette::Report` into `Error`, and turns on crumbkit-codes' feature of
  the same name, which holds both.

Why: ADR-0284, ADR-0002, ADR-0001, ADR-0160, ADR-0300, ADR-0301.
