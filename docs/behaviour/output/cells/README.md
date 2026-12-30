# Cells

This page covers the text that one cell of a table shows for each kind of
value. It holds for the table of `finish`, `--fields` text, a
[stream's](../streams.md) text and the labels that
[pickers](../../effects/pickers.md) make from rows, at a terminal and through a
pipe. `--json` and the schemas do not follow it.

## What a cell shows

| The field in JSON | The cell |
| --- | --- |
| `"gothic"` | `gothic` |
| `22157`, `true` | `22157`, `true` |
| `["PORT=22158", "port.http=22157"]` | `PORT=22158, port.http=22157` |
| `[{"name": "db"}]`, `["a", null]`, `["a", ""]` | compact JSON |
| `{"PORT": 22157}` | compact JSON |
| `""` | nothing |
| `[]`, `{}` | `-` |
| `null`, or no such field | `-` |

A list prints with a comma between its items when each is a number, a boolean
or a string with text. An item that holds a comma looks like two items, so a
program reads the list from `--json`.

A cell prints a control character, a format character, U+2028 and U+2029 as
its escape, such as `\n` or `\u{202e}`, and compact JSON holds JSON's own, such
as `\u202e`. A field of a [value type](../values/README.md), such as `Age` or
`Elapsed`, shows its text form, such as `3h`.

Why: ADR-0016, ADR-0114, ADR-0268, ADR-0317.

## A word for an empty cell

The table leaves out a column that is
[empty in every shown row](../README.md#the-text-table). When the empty cell is
the answer, such as the people whom a command changed when it changed nobody,
the row type gives the column a word with `#[row(column, empty = "none")]`, or
with [`Row::empty_cell`](../../../../crates/crumbkit/src/row.rs) in a
hand-written impl. The table then always prints the column:

| The field in JSON | The cell with `empty = "none"` |
| --- | --- |
| `["ana", "ben"]` | `ana, ben` |
| `[]`, `{}`, `""` | `none` |
| `null`, or no such field | `-` |

A field that is `null` keeps its `-`, because `none` would be false for a value
that the tool could not read. A tool whose read can fail makes the field an
`Option` and gives `None` then. Without a word, `[]` and `null` both show `-`.

The derive refuses a word that is blank or `-`, and a word on a field that is
no column.

Why: ADR-0314, ADR-0318.
