# ADR-0320. A list or a map in a cell prints as plain text

- Date: 2026-12-30
- Status: accepted

## Context

A text table printed a list or a map as compact JSON. mxv's `status` printed
`["PORT=22158","port.http=22157"]` under `PORTS`, and board's plugin list
printed `["write","show","list"]`. `mxv list` printed
`{"PORT":22157,"port.http":22158}`. The brackets and quotes took width from the
items, so a fitted table cut the list sooner, and an empty list printed `[]`
beside cells that said nothing with `-`.

## Decision

- A cell prints a list with a comma and a space between its items, such as
  `write, show, list`.
- A cell prints an object as `key=value` pairs with a comma and a space
  between them, such as `PORT=22157, port.http=22158`, in the order that the
  compact `--json` has. JSON does not tell a map from a row type's nested
  struct, so both print this way.
- A list or an object that holds `null`, an empty string, an empty key, a list
  or an object prints whole as compact JSON as before, because such a value
  has no form of its own between commas.
- The object that `Bytes` writes for bytes that are not UTF-8 prints as compact
  JSON as before, because its text is an encoding and no value of a map.
  crumbkit knows it by its shape: `base64` is its only key, and the value is a
  string of padded standard base64.
- An empty list and an empty object print `-`, as `null` and a missing field
  do.
- An item, a key or a value that holds `, ` or `=` prints as it is. Each
  escapes the characters that every cell escapes, such as `\n`, so it never
  leaves its line.
- The rule holds for the table of `finish`, `--fields` text, a stream's text
  and the labels of a picker, at a terminal and through a pipe. `--json` and
  the schemas do not change.

Every tool prints the same form, and no option turns it off.

## Consequences

The text through a pipe changes, so a script that read the brackets out of a
table reads `--json`. An item that holds a comma looks like two items in the
text, and a key that holds `=` looks shorter than it is. A map whose only key is
`base64` and whose value is valid base64 by chance prints as JSON. The output budget counts the shorter cells, so a cut table can show more
rows.

Considered: printing the list only at a terminal as plain text, which would
give agents and people two forms; quoting an item that holds a comma,
which brings the quotes back; and joining a nested list with another
separator, which no tool needs yet.
