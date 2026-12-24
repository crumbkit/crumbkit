# Reading another tool's documents

crumbkit-client reads what another crumbkit tool prints with `--json`. A
tool that runs another tool, such as an orchestrator that runs Board,
reads the output into typed results through it. The crate's rustdoc holds
the contract of each item; this page says how the pieces fit together.

## The document and its failure

A reader declares the `data` of the document it expects with
`crumbkit_client::Data`, which names the document's id as a `SchemaId`
and its envelope shape: `Single` for one row or bytes, `List` for a `Vec`
of rows, `Listing` for a listing, `Batch` for a batch and `Prose` for a
prose result. `Answer<D>` reads either that document or the tool's
`<tool>/failure/v1` document, told apart by `schema`.

The reader checks `schema` before it parses `data`, whatever the key order,
so a document of a later version fails with both ids named instead of an
error from deep inside `data`. The check is exact: `v2` is refused where
`v1` is expected. A reader of two versions chooses the type from the
checked id, and does not try one type and then the other, because the
first type's missing-field errors would be hidden.

The envelope's keys follow crumbkit's envelope schema. A listing's
`total` is `Total::Uncounted` when the tool did not count the rows, so a
reader cannot read the absence as 0. A key of another shape than the
reader declared, such as `failures` on a single row, is an error, because
it means the reader declared the wrong shape. A key outside crumbkit's
envelope, which a later crumbkit may add, is kept by name in
`Envelope::unknown_keys`.

Why: ADR-0264.

## Absent and null fields

`Reported<T>` is `Absent`, `Null` or `Value`, and `Nullable<T>` is `Null`
or `Value`. A field reads them only through the functions of
`crumbkit_client::reported`, whose attribute states what a missing key
means:

| Producer's schema | Field |
| --- | --- |
| optional, may be null | `Reported<T>` with `default` and `optional` |
| optional, never null | `Reported<T>` with `default` and `optional_non_null`, or `Option<T>` with `default` and `non_null` when absent means none |
| required, may be null | `Nullable<T>` with `required_nullable` |
| required, never null | `T` |

Neither type converts to `Option` or has a defaulting method, and
`#[serde(default)]` on a `Nullable<T>` field does not compile. A field
that a server passes on to a page keeps `Absent` apart from `Null` with
`skip_serializing_if = "Reported::is_absent"`, and the page reads it as
optional and nullable.

Why: ADR-0264.

## The failure types

`crumbkit_client::failure` holds `Failure`, `Recovery`, `Label` and the
types they hold, which Board's board-types re-exports. Their readers
refuse what the failure schema forbids, and a recovery of a kind the
reader does not know reads as `Recovery::Other` with every field kept. A
key added to a known recovery kind is dropped on read. The crate's
`vectors/failure` directory holds failure documents, each with the reading
it gives or a note that it is refused, so a reader in another language can
check that it reads them the same way.

Why: ADR-0264.

## Running the tool

`run_tool` runs a tool through crumbkit-process and reads its output.
`read` does the same reading for a caller that runs the tool itself, and
`read_failure` reads only the failure document, for a caller with no `Data`
type for the command. `read_bare` reads a single result that a tool prints
without its envelope.

The exit code decides what a document means:

| Standard output | Exit | Result |
| --- | --- | --- |
| `D`'s document | 0, or 1 for problem rows | the reading, with its exit |
| `D`'s batch or prose document with failures | any | the reading, with its exit |
| `D`'s document without failures | other | `Unreadable::StatusDisagrees` |
| the tool's failure document | not 0 | `ToolError::Failed` |
| the tool's failure document | 0 | `Unreadable::StatusDisagrees` |
| any other id | any | `Unreadable::WrongSchema` |

Standard error is never parsed; its tail goes into the error for a person
to read.

Why: ADR-0264.

## Contract checks

crumbkit-test's `contracts` feature checks a reader against the producer
it reads. A directory holds a `PIN` file, which names the producer, its
version and its commit, and a copy of each schema the reader needs, which
`<tool> schemas show <id> --json` prints. `check_reader_fixture` validates
a fixture against the pinned schema, reads it, and then probes the reader
with copies of the fixture: the minimal copy that the schema allows, each
optional key deleted and set to its zero, each key set to `null`, each
required key deleted, an unknown field in every object whose schema allows
more keys, and an unknown `kind`. A reader that defaults an absent count
to 0, or reads a `null` as 0, fails the probes. With
`SNAPSHOTS=overwrite` and `CRUMBKIT_PRODUCER` naming the producer's
binary, the check copies the schemas again, once the binary's version
matches the pin.

Why: ADR-0264.

## crumbkit's own commands-list reader

crumbkit-client cannot read the `<tool>/commands-list/v1` document, because
its component is the name of whichever tool printed it. crumbkit's own
tools read it through `crumbkit_markdown::commands::CommandsList`: the
command reference's `render`, and cargo crumbkit's `weigh`,
`tool-skill check` and `tool-skill draft`. The reader holds each command's
path as its words (`CommandPath`) and decides once whether each argument is
a flag, whose name starts with `-`, or a positional argument
(`ArgumentKind`). It refuses a document whose component is not the tool's:
the first word of the paths, or the second word of a path for a tool that
runs below another program, such as `crumbkit` in `cargo crumbkit`, spelled
as a document component (ADR-0079). When the reader refuses what
`commands list` prints, cargo crumbkit fails with
`crumbkit::tool::commands_list_refused`, which names the reason the reader
gave.

Why: ADR-0079, ADR-0264.
