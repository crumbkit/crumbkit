# Text columns

This page covers a row type whose text shows other columns than its JSON.
[`Row::TEXT_COLUMNS`](../../../../crates/crumbkit/src/row.rs) describes the
constant.

## Naming the text columns

`Row::COLUMNS` serves two readers. A program that reads `--json` wants each
field that it may need, and a person or an agent that reads the text wants
the few that say what happened. A row type whose JSON holds more than its
text should show names the text's columns in `Row::TEXT_COLUMNS`, in display
order. With the derive, `#[row(text)]` on a field names it. A row type that
names none prints `COLUMNS` in both forms.

For a row type with the columns `name`, `state` and `pid`, the long column
`command`, and the text columns `name`, `address` and `state`:

| The caller types | Columns |
| --- | --- |
| nothing | `name`, `address`, `state` |
| `--long` | `name`, `address`, `state`, `pid`, `command` |
| `--json` | `name`, `state`, `pid` |
| `--json --long` | `name`, `state`, `pid`, `command` |
| `--json --full` | every field |

`--long` prints the text columns, then each other name of `COLUMNS`, then
each other name of `LONG_COLUMNS`. A command whose row type names text
columns offers `--long` also when the row type has no long columns. A
field that only `TEXT_COLUMNS` names, such as `address` here, is in the JSON
only with `--full` or `--fields`.

The text columns change no JSON. The document's schema, `--fields` and the
columns in `commands list` read `COLUMNS` and `LONG_COLUMNS` alone, so a
tool can name text columns in any release without a new schema version. A
[stream's](../streams.md) text prints the text columns too. A row's own
[text line](../shapes/README.md#rows-with-their-own-text-line) still replaces
the default table.

A row that flattens another type, with `#[row(flatten)]`, shows the text
columns of both. When only one of the two names any, the other gives its
`COLUMNS`.

## What help shows

A leaf's `--help` lists the text columns under `Columns of the text table:`,
the other names of `COLUMNS` under `Columns that --long or --json adds:`, and
the rest of `LONG_COLUMNS` under `Columns that --long adds:`. A line such as
`In the JSON only with --full or --fields: address` follows the text columns
when some are in neither other list. The help of `--fields` and `--long`
describes the text table on such a leaf. When the row type has a `Row::LINE`,
that help says that the default text prints a line for each row.

`commands list` does not hold the text columns, so the
[command reference](../../help/reference.md) that `cargo crumbkit docs` writes
does not name them. It lists the names of `COLUMNS` and `LONG_COLUMNS`, and
its `Text:` line names `--long` only when the row type has long columns.

## Checks

The derive refuses a `problem` or `warning` field that lacks `text` when
another field gives it, because the text would hide the problem.
crumbkit-test's `check_help` fails a hand-written list that names something
other than a field with a doc comment, or that leaves out the column of
`Row::PROBLEM` or `Row::WARNING`.

Why: ADR-0313.
