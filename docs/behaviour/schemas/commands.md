# Schema commands

This page covers `<tool> schemas list`, which lists the JSON documents that a
tool prints, and `<tool> schemas show <ID>...`, which prints the JSON Schema
of each, so an agent learns the shape of a document from the tool it runs. It
also covers crumbkit's fixed command paths and the checks that pin each
schema. [`crumbkit::schemas`](../../../crates/crumbkit/src/schemas.rs)
describes the wiring, and shelf shows it.

## Mounting the commands

The tool adds a `schemas` group whose `list` and `show` subcommands take
`SchemasList` and `SchemasShow`, and its handlers pass `schemas::list` and
`schemas::show` to `finish` with `SCHEMAS_LIST` and `SCHEMAS_SHOW`.

crumbkit's own commands sit at fixed paths below the tool: `commands list`,
`schemas list`, `schemas show`, `self usage`, `self figures list` and
`aliases list`. An agent that knows one crumbkit tool then runs them in every
other by the same words. crumbkit-test's
[`check_mounts`](../../../crates/crumbkit-test/src/documents.rs) fails on a
leaf that declares one of their documents at another path and names the path
it belongs at. A command tree does not record the Rust type of a command's
arguments, so the check knows crumbkit's commands by the document their leaf
declares, and review checks a command that takes crumbkit's arguments type
without such a leaf. The id check skips these documents, so each failure
names one fix.

A program that reads a tool, such as flightdeck, runs these commands with
fixed flags, and
[`crumbkit::queries`](../../../crates/crumbkit/src/queries.rs) holds the one
list of those command lines:

| Query | Flags |
| --- | --- |
| `commands list` | `--json --full --all --no-input` |
| `schemas list` | `--json --full --all --no-input` |
| `schemas show` | `--json --no-input -- <ID>...` |
| `self figures list` | `--json --full --all --no-input` |
| `self usage` | `--json --full --no-input` |
| `self runs list` | `--json --full --all --no-input` |

`check_mounts` parses each query whose command the tool mounts, with clap,
and fails when clap refuses it. The failure names each flag the command does
not take with the type that adds it: `NoInput` for `--no-input`, `ViewFlags`
for `--json` and `--full`, and `Page` for `--all`. A query whose command the
tool does not mount is skipped, and the rule has no opt-out.

Why: ADR-0035, ADR-0015, ADR-0202.

## `schemas list`

The tool's `Tool` is the source of the documents. Each leaf that declares
its document with `Leaf::document` or `Leaf::stream` adds that document, and
crumbkit adds `<tool>/failure/v1` first, because every command prints it
when it fails with `--json`.

- A leaf whose path is hidden in the command tree that the run's `Run`
  holds adds nothing, so the commands list only what help
  shows.
- Two leaves that declare one id give one row that names both command lines.
- A leaf that declares `Leaf::prints_no_result` has no document and adds
  nothing.
- A tool declares the files that users write for it, such as a settings
  file, as `FileFormat`s with `Help::file_formats`. `schemas list` lists them
  after the leaves' documents with no commands.
- Each row's `kind` is `output`, `unwrapped` or `file`, so an agent sees
  which documents a command prints. Each row's compact `form` column is
  `document` or `stream` ([streams](../output/streams.md)).
- The `Next:` step runs `schemas show <ID>...` below the help root when the
  tool has one and `schemas show` is visible there, such as `cargo crumbkit
  schemas show <ID>...`, and from the clap root otherwise.
- The default text prints no `Next:` step, so it ends at its last id or at
  its count line. `--long`, `--fields`, a typed `--limit` and `--all` print
  the step, and the JSON document holds it under `next`.

Why: ADR-0035, ADR-0041, ADR-0081, ADR-0143, ADR-0312.

## `schemas show`

`schemas show` serves the schema that `schemas::document_schema` builds from
a document's id and its result type: the `schema` constant, `data`, and
`total` and `truncated`, `summary` or `failures` by the result's shape. The
`data` of a prose result is the schema of its value. `schemas show` and the
tests of the checked-in schema files call the same function, so the served
schema and the checked-in file cannot drift. A batch's `failures` entries use
the failure document's schema without its `schema` property. For a file
format, `schemas show` serves the schema of the file's type with the id as
its title.

With `--json --full`, each row also holds `full_schema`, the
[full schema](versions.md#versions) of the document that the command prints
with `--json --full`. A program that runs a command with those flags reads
its types from this field. It is null when `schema` already describes that
document, and always for the failure document and a file format.
`--fields full_schema` selects it alone. The output with `--full` is about
twice as long.

`schemas show` takes 1 to 100 ids, as every `show` command does, and returns
a `Batch`. An id that names no document adds a failure with the code
`<tool>::schemas::not_found`. Its message names the tool by the command line
that runs its help root, which
[`Help::root`](../../../crates/crumbkit/src/help.rs) sets for a tool that
another program runs with fixed words, such as `cargo crumbkit has no
document <ID>`. Its recovery runs `schemas list` below the help root when
the tool has one and `schemas list` is visible there, such as `cargo
crumbkit schemas list`, and runs `schemas list` from the clap root
otherwise. Text output prints each schema as compact JSON in one table cell,
so a caller who wants it pretty-printed uses `--json`.

When the output budget leaves out some ids, the over-budget failure's
recovery runs `schemas show` below the help root in the same way, with
`all: left_out`. It reruns the caller's own words when crumbkit can find the
ids among them, such as `cargo crumbkit schemas show --json -- <ID>...`, and
otherwise names `cargo crumbkit schemas show <ID>...`.

crumbkit fixes the code `<tool>::schemas::not_found`, as it fixes the
codes of [`commands list`](../help/commands-list.md).

Why: ADR-0035, ADR-0016, ADR-0007, ADR-0076, ADR-0281.

## Schema golden files

crumbkit-test's
[`check_schema_goldens`](../../../crates/crumbkit-test/src/schemas.rs)
compares the schema of each document that `schemas show` serves with a golden
file named after its id, such as `shelf-books-list-v1.json`, so a change to a
document's shape shows in review, where the [version rule](versions.md#versions)
decides whether it needs a new id. A document with a full schema has a
second golden file of the same name in the `full` folder of that directory.

- It skips the documents of the component `crumbkit`, whose schemas
  crumbkit's own tests pin.
- It fails on two leaves that declare one id with different schemas, because
  `schemas show` serves only the first. Schemas that differ only in the full
  schema count as different.
- It fails on two ids whose golden files have one name, such as
  `shelf/books-list/v1` and `shelf-books/list/v1`, which a component with
  dashes allows, so the tool renames one of the ids.
- It pins file formats too and fails on a file format with the id of another
  document.

`check_opt_outs` lists each document whose name is not its command's path as
a `document-name` declaration, and leaves out crumbkit's documents at fixed
paths, which `check_mounts` checks
([declarations](../adoption/declarations.md#the-declarations-section)).

Why: ADR-0035, ADR-0056.

## Released shapes

`SNAPSHOTS=overwrite` rewrites a schema golden file whatever changed, so the
golden files alone do not stop a change that breaks a reader. crumbkit-test's
[`check_released_shapes`](../../../crates/crumbkit-test/src/released.rs)
compares the schema of each document with a frozen copy of the schema that
the last release published under the same id. `conventions!` runs it with the
copies in `tests/released/` and the ignore file `tests/released-breaks.json`.

- A new optional field passes. Any other change fails, such as a field that
  is removed, renamed, retyped or no longer required, and a changed enum or
  limit.
- A document whose root object refuses unknown fields takes no new field at
  any depth, and a nested object that refuses them takes none itself.
- Titles, descriptions, examples, the names of definitions and the order of
  lists that are sets are no part of the shape.
- In the full schema a new field may be required.
- A document with no frozen copy fails until `unreleased` in the ignore file
  lists its id. crumbkit's own documents, such as `shelf/failure/v1`, are
  compared only where a copy exists.
- The copy of a document that the tool stops printing stays, so a later
  document cannot take its id with another shape.

The failure names each place that changed and offers three repairs: restore
the released shape, publish the new one under the next version, or agree to
the break. It prints the entry that agrees to the break, and a person adds
its date and reason. An entry holds `add`, `remove` and `replace` operations
of a JSON Patch on the frozen copy, so it admits those edits and nothing
else. An entry whose edit does not apply, or that the check passes without,
fails.

`RELEASED_SHAPES=freeze cargo test released` writes the frozen copies in the
last commit before a release. It writes nothing while the check finds a
problem, and it empties `breaks` and `unreleased`.

A tool adopts the check by restoring `tests/golden/schemas/` from its last
release tag into `tests/released/` and listing newer ids under `unreleased`.
A tool with no release lists every id. The comparison treats a keyword that
it does not know as opaque, so a change that admits the same values in other
words also fails, and a person lists it.

Why: ADR-0283, ADR-0281.
