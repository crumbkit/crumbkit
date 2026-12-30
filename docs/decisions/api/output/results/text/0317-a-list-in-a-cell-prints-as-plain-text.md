# ADR-0317. A list in a cell prints as plain text

- Date: 2026-12-30
- Status: accepted

## Context

A text table printed a list as compact JSON. mxv's `status` printed
`["PORT=22158","port.http=22157"]` under `PORTS`, and board's plugin list
printed `["write","show","list"]`. The brackets and quotes took width from the
items, so a fitted table cut the list sooner, and an empty list printed `[]`
beside cells that said nothing with `-`.

## Decision

- A cell prints a list with a comma and a space between its items, such as
  `write, show, list`, when each item is a number, a boolean or a string with
  text.
- A list that holds `null`, an empty string, a list or an object prints as
  compact JSON as before, because such an item has no form of its own between
  commas.
- An empty list and an empty object print `-`, as `null` and a missing field
  do. An object with fields prints as compact JSON as before.
- Each item escapes the characters that every cell escapes, such as `\n`.
- The rule holds for the table of `finish`, `--fields` text, a stream's text
  and the labels of a picker, at a terminal and through a pipe. `--json` and
  the schemas do not change.

Every tool prints the same form, and no option turns it off.

## Consequences

The text through a pipe changes, so a script that read the brackets out of a
table reads `--json`. An item that holds a comma looks like two items in the
text. The output budget counts the shorter cells, so a cut table can show more
rows.

Considered: printing the list only at a terminal as plain text, which would
give agents and people two forms; and quoting an item that holds a comma,
which brings the quotes back.
