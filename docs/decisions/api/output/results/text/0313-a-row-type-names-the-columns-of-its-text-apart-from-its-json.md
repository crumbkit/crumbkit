# ADR-0313. A row type names the columns of its text apart from its JSON

- Date: 2026-12-30
- Status: accepted
- Supersedes: ADR-0016, which it amends

## Context

`Row::COLUMNS` decided both the text table and the JSON without `--full`.
Taking a column out of the text took the field out of `--json`, which breaks
the document's schema, so a tool that added a field for programs also made
its table wider. mxv's `status` printed a process id, an exit code and a
readiness flag beside each name and state. board declared a `Row::LINE` for
its log only to keep a blob hash out of the text, and lost the header, the
alignment and the fit to the terminal's width.

## Decision

- `Row::TEXT_COLUMNS` names the columns of the default text, in display
  order. It is empty by default, and the text then prints `COLUMNS`.
- `--long` prints the text columns, then the other names of `COLUMNS`, then
  those of `LONG_COLUMNS`. A command offers `--long` when its row type names
  text columns, also without long columns.
- `--json`, `--fields`, the document's schema and `commands list` read
  `COLUMNS` and `LONG_COLUMNS` as before. A text column may be in neither
  list, and its field is then in the JSON only with `--full` or `--fields`.
- `#[row(text)]` on a field writes the constant. The derive refuses a row
  whose text would hide the field that decides its problem or its warning,
  and `check_help` fails a hand-written list that does so.
- When a row or a type that it flattens names text columns, each of the two
  gives the row's text its text columns, or its `COLUMNS` when it names none.
- `--help` lists the text columns first, and `--fields` and `--long` then
  describe the text table in place of the compact columns.

The two repositories of API-1 are crumbkit/multiverse and crumbkit/board.

## Consequences

A tool can change what its text shows without a new schema version. No tool
that leaves the constant out prints anything else than before. A field that
only the text shows needs a doc comment, because help lists it.

Considered: a list of the columns that the text leaves out, which would put
each new JSON field into the text until somebody hides it; moving the
columns to `LONG_COLUMNS`, which takes them out of `--json`; `Row::LINE`,
which gives up the table; and a second row type for the text, which every
handler would have to build.
