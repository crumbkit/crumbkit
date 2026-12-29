# Adoption

This page covers how a tool adopts crumbkit: the parts it can take one at a
time, the wiring of its `main`, the types that need no clap, and the
promises of crumbkit's public API. The other pages in this directory cover
[opt-outs](opt-outs.md), with which a tool departs from a convention for a
stated reason, and [declarations](declarations.md), with which a tool keeps
its own names.

## The tool record

A tool states what it declares to crumbkit once, as a `const`
[`Tool`](../../../crates/crumbkit/src/tool.rs), and passes it to `parse`,
`Run::new` and crumbkit-test's checks. `Tool` composes three records and
holds two settings of its own. A record that a tool leaves out keeps
crumbkit's behaviour.

| Record | Path | What it declares |
| --- | --- | --- |
| `Help` | `crumbkit::help::Help` | Groups, leaves, topics, file formats, the root, root verbs and aliases. |
| `Failures` | `crumbkit::tool::Failures` | Exit codes, the refusal alternatives and the refusal hint. |
| `Output` | `crumbkit::tool::Output` | The output budget, the JSON layout and terminal detection. |

`Tool::picker` sits on `Tool`. `crumbkit::Run` is the handle of one run, and
`crumbkit::tool::Output` is the record that declares what a tool prints.

Why: ADR-0180, ADR-0184.

## Parts a tool takes one at a time

A tool keeps its own clap derive types and its own `main`, and each part of
crumbkit works on its own, so a tool adopts only the parts it wants. The
default build depends on few crates, which `Cargo.toml` lists with a reason
for each ([dependencies](../../project/dependencies/README.md)). It enables clap's
`help` feature, so a tool built with crumbkit always has `-h` and `--help`.

Each part follows an existing convention:

- `Failure` extends `std::error::Error` ([failures](../failures/README.md)).
- `ViewFlags` is added with clap's `#[command(flatten)]`, or built with
  `ViewFlags::new()` by a tool that defines the view flags itself
  ([output](../output/README.md#view-flags)).
- Results derive `Serialize` and `JsonSchema` and implement `Row` to name
  their table columns ([output](../output/README.md)).
- Each crumbkit-test check is a free function that a tool calls from an
  ordinary `#[test]`, as it calls clap's `Command::debug_assert`, or a tool
  runs them all through one
  [`Suite`](../checks/README.md#the-convention-suite).

Each argument type that crumbkit gives a tool to flatten or to take as a
command's arguments, such as `ViewFlags`, `Page` or `CommandsList`, clears the
command's about and long about, because clap otherwise copies the type's
rustdoc into the help of a command that has no doc comment of its own. A
derived command sets its own doc comment after the types it flattens, so it
keeps it, and a command built by hand sets its about after it adds such a
type.

Handlers take an arguments struct deriving `clap::Args`, `Serialize` and
`JsonSchema`, and never see `ArgMatches`. A command sets its own output
defaults on its arguments type, such as the default limit of the `Page` it
flattens.

Why: ADR-0015, ADR-0002.

## Wiring `main`

crumbkit has no `run` one-liner. A hand-wired `main` is a few lines of glue:
`parse`, a `match` on its result that keeps the returned `Run`, and one
`finish` per leaf, which takes the `Run` by value as the last call of the
run ([parsing](../parsing/README.md)). A `run` could not call
crumbkit-aliases or start the usage log, because crumbkit-aliases and
crumbkit-usage both depend on crumbkit.

- A tool that keeps the usage log depends on crumbkit-usage and
  calls `crumbkit_usage::start()` first in `main`, and changes nothing else
  ([usage log](../usage-log/README.md)).
- A command that hands the terminal to another program, such as an editor,
  depends on crumbkit-child and returns `crumbkit_child::hand_over`
  ([child processes](../output/child-processes.md)).
- A tool with shell completion turns on the `complete` feature and calls
  `crumbkit::complete` before `start`
  ([completion](../parsing/completion.md)).
- The trace context and the `tracing` feature need no wiring beyond that and
  a subscriber the tool installs
  ([trace context](../usage-log/trace-context.md)).
- A tool lets a person pick missing values with one `Tool::picker` line, a
  `Leaf::choices` line for each argument whose values come from a source, and
  `NoInput` flattened at its root ([pickers](../effects/pickers.md)).
- A tool with aliases passes its arguments through `Aliases::expand` and
  passes the `Command` that `expand` read to `try_parse_to` ([aliases](../parsing/aliases.md)).

Every function that takes a `clap::Command` works on any node of the tree,
so a crate or a team can apply crumbkit and crumbkit-test to its own subtree.
The first segment of a code names the component that owns the code, so a
crate keeps its codes in whatever binary includes it. In a tool built from
one crate, the component and the tool have the same name.

`show` accepts many ids and returns a `Batch`.
[`fetch_each`](../../../crates/crumbkit/src/fetch.rs) runs a per-id lookup on
a bounded number of scoped threads for a tool whose backend has no batch
lookup. crumbkit has no default worker count, so each tool chooses one. An
async tool uses its own bounded stream, because `fetch_each` blocks the
calling thread, and a tool that needs rate limits or retries writes its own
loop.

Why: ADR-0015.

## The types that need no clap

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

## API promises

Each release pull request runs cargo-semver-checks against the last
published version ([releases](../../project/releases.md)).

- Configuration types have private fields and `const fn` builders. A type
  that holds data read at run time, such as `RuntimeLeaf` or crumbkit-test's
  `RuntimeFailing`, has ordinary builders where a `const fn` cannot add to a
  `Vec` or replace an owned value, and leaks into the `'static` type that the
  `const` builders make. `RuntimeFailing::at` makes a `RuntimePlace`, a
  separate type without a code, from which `RuntimePlace::line` builds each
  command line, so a place passed where a command line belongs is a compile
  error. The two types share one private settings struct. A configuration
  that comes in kinds with several settings of their own, such as
  crumbkit-process's `Capture`, is a struct with one constructor for each
  kind and builder methods for the settings, and an enum names a closed
  choice, such as `OverLimit`.
- Enums that may grow are `#[non_exhaustive]`, and adopter-implemented
  traits, such as `Picker`, gain only methods with defaults. `Answer` is
  `#[non_exhaustive]`.
- Failure codes are never reused.
- The keys of `#[failure(...)]` and the code the derive writes for them are
  public API, as [deriving `Failure`](../failures/derive.md) states.
- The run observer's `Observer` trait gains only methods with defaults, and
  its `RefusalEvent` and `Finished` events have private fields and getters
  ([run observer](../run-observer/README.md)).
- A tool reads a concrete result through its own methods, such as
  `Listing::rows`, `Batch::failures` and `Prose::value`, and generic code
  over `T: Rows` reads `Rows::rows`, `Rows::total` and `Rows::failures`.
  Everything else that `finish` reads sits on the sealed supertrait of
  `Rows`, which a tool cannot name.
- `parse` returns a [`Stop`](../../../crates/crumbkit/src/parse/stop.rs) in
  place of a bare `ExitCode` when it ends the run
  ([parsing](../parsing/README.md#the-stop-of-a-run-that-parse-ended)).
- The `complete` feature's signatures use only clap and the standard
  library, but what it offers and how a shell registers it may change in a
  crumbkit minor release, and the changelog names each such change
  ([completion](../parsing/completion.md#stability-and-tests)).

A run exits with 0 when it succeeds, 1 by default on a failure and 2 on a
refused command line. A tool may give any failure its own code from 3 to 125.
It may also declare a code from 129 to 159 for a run that a signal ended, and
a range of codes that a command passes on from another program
([exit codes](../failures/exit-codes.md)). A shell reports 126 and above for
its own reasons, such as 130 when SIGINT ends the process and 143 when
SIGTERM does, and the usage log's signal handling leaves those codes in
place.

Why: ADR-0002, ADR-0012, ADR-0001, ADR-0057, ADR-0103, ADR-0160.
