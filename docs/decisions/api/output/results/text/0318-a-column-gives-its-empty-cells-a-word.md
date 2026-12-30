# ADR-0318. A column gives its empty cells a word

- Date: 2026-12-30
- Status: accepted
- Supersedes: ADR-0314, which it amends
- Missed: ADR-0314 leaves out every column that is empty in all shown rows, although in some documents the empty cell is the answer, such as the people whom a command changed when it changed nobody.

## Context

ADR-0314 leaves out a column that is empty in every shown row. In some
documents the empty cell is the answer. flare's `revoke` that changes nobody
printed no column of changed people, and mxv's `needs` said nothing about a
checkout that needs nothing. Each tool wrote a type of its own that prints
`none` in text and keeps `[]` in JSON.

A word such as `none` is false when the tool could not read the value. A tool
gives `null` for such a value.

## Decision

- `Row::empty_cell(column)` returns the word for the empty cells of a column,
  or `None`, which is the default. `#[row(column, empty = "none")]` writes it.
- The text shows the word for a field that is `""`, `[]` or `{}`.
- A field that is `null` or missing still shows `-`, also in a column with a
  word. `none` then says that the tool read the value and found nothing, and
  `-` says that it has no value to show.
- The table always prints a column with a word, so a column of only `-` also
  prints.
- The derive refuses a word that is blank or `-`. A row that flattens a type
  takes the words of that type.
- JSON and the document's schema do not change.

The two repositories of API-1 are crumbkit/multiverse and crumbkit/flare.

## Consequences

Without a word, an empty list and an unread one both show `-` (ADR-0317), so
a tool that must tell them apart gives the column a word. A tool that gives
`null` for "nothing" keeps its own text type, or gives an empty value.

Considered: showing the word for `null` too, which would print `none` for a
value that nobody read; and a second key for the word of `null`, which no two
tools need.
