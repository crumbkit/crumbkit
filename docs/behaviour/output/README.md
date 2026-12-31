# Output

This page covers how a tool prints a command's result: the two formats, the
text table, the view flags and which stream each line goes to. The
other pages in this directory cover the [result shapes](shapes/README.md)
that [`finish`](../../../crates/crumbkit/src/output.rs) prints,
[listings](listings/README.md),
[streams](streams.md), the [output budget](budget/README.md),
[child processes](child-processes.md), [terminal detection](terminal.md) and
the [JSON layout](json-layout.md).

## Formats

Results come in two formats: compact text for people and agents, and JSON for
programs. The text table has a header row, one record per line and no
repeated keys. No command prints Markdown. `cargo crumbkit docs` writes a
Markdown reference of a tool's commands to a file, and `commands list`
exports a branch of the command tree in the two formats
([commands list](../help/commands-list.md), [reference](../help/reference.md)).

Why: ADR-0016.

## The text table

A type that prints as a table row implements
[`Row`](../../../crates/crumbkit/src/row.rs), which names its compact
columns, the columns that `--long` adds and, optionally, the field that marks
a problem ([rows that report a problem](listing-rows/README.md#rows-that-report-a-problem)).
A field in neither list of columns appears only with `--json --full`. A row
type can name [other columns for its text](text-columns/README.md).

The compact columns name at least one field, because the table and the
JSON without `--full` print only the columns. `finish` fails to compile for
a single row, a `Vec` or a `Listing` whose row type has an empty
`Row::COLUMNS`, and `stream` fails to compile for such a row type, so the
rows of such a result cannot vanish while `total` still counts them. A
batch compiles, because a [headed batch](shapes/README.md#headed-bytes) prints each row's
bytes in text and every field in JSON and may name no column.
crumbkit-test's `check_help` fails a leaf whose batch is not headed and
whose row type has no compact column. A row type that sets `Row::WHOLE` and
declares `Row::LINE` may also name no column, as [rows printed whole](shapes/README.md#rows-printed-whole) describes.

The table pads columns by characters and escapes control characters, format
characters, U+2028 and U+2029, so each
row stays on one line and no line ends in padding. A format character is one
of Unicode category Cf, such as a zero-width space. Each
prints as its escape, such as `\u{202e}`. Cell widths count characters, so a
wide character misaligns a column. [Cells](cells/README.md) describes how a
list, a missing value and an empty one print.

The table that `finish` prints leaves out a column, header included, when no
row that the table shows fills it: each field is `null`, missing, `""`, `[]` or
`{}`. The output budget can cut the shown rows short. `false`, `0` and a string
cell that holds `-` keep their column. Rows that fill no column print them all.
The problem field that `Row::PROBLEM` names is a column like any other, so the
table leaves it out when no shown row reports a problem and the field is empty
in each. The rule applies to the text columns, the compact columns and those of
`--long`. With `--fields`, every named column prints, because the caller named
it, and `--json` holds every selected field in every view. A table that shows
no rows keeps every column in its header, and a column with a
[word for its empty cells](cells/README.md#a-word-for-an-empty-cell) always
prints. A
[stream](streams.md#text-and-json-lines) prints every column, because its
header prints before any row arrives.

A row type may print children, such as a service's components, as
indented, escaped lines under each row, through `Row::CHILDREN`
([rows with children](shapes/README.md#rows-with-children)). Child
lines do not change the column widths.

A table wider than its sink's width narrows its widest columns to fit and
ends each cut cell with `…`, except in the columns that
`Row::UNCUT_COLUMNS` names ([the table's width](terminal.md#the-tables-width)).

Why: ADR-0016, ADR-0063, ADR-0065, ADR-0108, ADR-0114, ADR-0119, ADR-0120, ADR-0121, ADR-0134, ADR-0135, ADR-0141, ADR-0268, ADR-0313, ADR-0314.

## View flags

[View flags](view-flags/README.md) has its own page.

## Following the caller's format

A tool that prints more than one result through `finish`, such as a child
process's output, reads `Run::is_json` to follow the caller's format. The
answer exists on every path, because `parse` returns a `Stop` whose `Run`
holds the `--json` that the walk found.

A tool draws progress with a library of its choice, and only when
`Run::progress_allowed` is true: `--json` is off, the tool keeps
[terminal detection](terminal.md) on and standard error is a terminal. A
program, an agent, a pipe, a file and crumbkit-test's `check_examples`
therefore never receive progress lines. crumbkit takes no progress library
as a dependency.

Why: ADR-0016, ADR-0049.

## Standard output and standard error

In text, the lines that describe a result print on standard error, and
standard output holds the result alone. These lines are a listing's count line,
its empty note, the note of the rows that report a problem, the tool's note
of a listing, a batch or a prose result, a listing's long note under
`--long`, the lines of each next step and the count of [steps that only the
JSON holds](listings/README.md#next-steps), the output budget's [cut
line](budget/README.md#listings-and-lists), the [dry-run
line](../effects/README.md) and a [stream's notes](streams.md#notes). A pipe
such as `| grep` therefore sees only data. A listing's summary lines stay on
standard output above the table, because they are part of the result.

crumbkit flushes standard output before it writes the notes, and it writes
all of a result's notes to standard error in one write
([`write_result`](../../../crates/crumbkit/src/output/result.rs)). A reader
that merges the two streams, such as a terminal or `2>&1`, therefore sees the
notes after the rows, in one piece. The failures of a batch or a prose result
print after that write, and the dry-run line prints last.

With `--json`, the document holds what the notes say, so no note prints. The
exceptions are the lines that a document without the envelope has no field
for, such as the cut line and the dry-run line, which print on standard
error.

A failure prints as text on standard error with nothing on standard output,
or with `--json` as one failure document on standard output. In text, each
alternative repair prints on its own `help:` line after the recovery's. Each
failure prints in one write.

Every message prints its characters as the table does. `crumbkit::escaped`
does the same for the names in a tool's prose, which keeps its line feeds.

`finish` writes through a [`Sink`](../../../crates/crumbkit/src/sink.rs), and
`finish_to` writes into a given sink, so tests run in memory. crumbkit names
each piece of output as the result or as a kind of message, and the sink
alone maps that role to a stream: the result to standard output and every
message to standard error. `finish_to`
returns the exit code as a `u8`, which a test can compare and a tool can
record, and `finish` returns the same code as an `ExitCode`. A pipe that the
reader closed early keeps the exit code of the result.

`finish`, `finish_to`, `stream` and `stream_to` take the `Run` by value,
because a run prints one result and nothing reads the `Run` after. A
handler that reads the `Run` with `&mut`, such as `commands::list` or a
command that confirms, runs before `finish`. A second `finish` with the same
`Run` does not compile.

Why: ADR-0050, ADR-0016, ADR-0077, ADR-0094, ADR-0128, ADR-0271.

## Result shapes

The [result shapes](shapes/README.md) page covers batches, prose, bytes,
headed bytes, rows printed whole, rows with their own text line and
documents without the envelope. The listings page covers
[a listing without a total](listings/README.md#a-listing-without-a-total)
and [a listing from a capped source](listings/README.md#a-listing-from-a-capped-source).
