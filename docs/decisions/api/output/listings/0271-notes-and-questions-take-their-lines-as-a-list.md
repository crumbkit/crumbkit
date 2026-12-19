# ADR-0271. Notes and questions take their lines as a list

- Date: 2026-12-16
- Status: accepted
- Supersedes: ADR-0077, ADR-0039 and ADR-0167, which it amends

## Context

A table cell, a child line, a summary line and a failure's text each show a
control character, a format character or a line or paragraph separator as its
escape. Notes, questions, descriptions and next steps printed as the tool
wrote them. A tool with several sentences joined them with line feeds, so
crumbkit could not tell where the tool meant a line to end.

## Decision

- A note, a long note and a question are `Lines`. A string is one line, and
  a line feed in it prints as `\n`. `Lines::new` takes a list and prints each
  item on its own line.
- A note takes every type that converts into a `String`, as before.
  `Run::confirm` keeps its `&str` question, and `Run::confirm_lines` takes
  `Lines`, so a call that compiled against 0.6.10 still compiles.
- Each line, a listing's description and a step's sentence print as a table
  cell prints a string.
- A line of a note or a question that starts with a label that crumbkit
  prints, such as `Next:` or `help:`, prints after `note: `.
- A step whose own command line holds an escaped character is left out of
  the text, and a line says how many steps are only in `--json`. JSON keeps
  the step. A recovery prints that the command is not available, and its
  JSON keeps the call.
- JSON in a table cell or a row's own line writes these characters as
  `\u` escapes, which a JSON reader reads back.
- `crumbkit::escaped` is public. It returns text as a table cell shows it.
- Every message goes to the sink as `Printable`, a type private to crumbkit
  that only the escaping functions make.

## Consequences

A tool that joined lines with line feeds passes `Lines::new` with the list in
their place, and asks a question of several lines with `confirm_lines`.
Prose, summary lines and bytes keep their line feeds, so a tool passes the
values in them through `escaped`.

Considered: an indent before each line after the first, which changes the
same golden files and leaves a raw line feed; a setting that keeps line
feeds in a string, which a tool could set without a reason; `$'...'`
quoting in a command line, which dash and fish do not read as bash does;
`From` for a `Vec` and an array, which cannot sit beside the `From` for every
type that converts into a `String`, so a note would stop taking a `char`;
`Lines` as `confirm`'s question, which stops a `&Cow<str>` and every other
reference that coerces to `&str` from compiling.
