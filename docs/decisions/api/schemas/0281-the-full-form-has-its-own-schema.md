# ADR-0281. The full form has its own schema

- Date: 2026-12-23
- Status: accepted
- Supersedes: ADR-0110, which it amends

## Context

ADR-0110 cut each row's `required` list to `Row::COLUMNS`, so one schema
matches the documents of `--json`, `--json --long` and `--json --full`. The
schema therefore calls a field that `--json --full` always prints optional.
A program that runs a command with `--json --full` and generates its types
from the schema must handle a missing field that is never missing, or keep
a hand-written list of the fields it relies on.

ADR-0110 rejected two schemas per document for two reasons: `schemas list`
would list each document twice, and one id would have two shapes.

## Decision

- The document that `--json --full` prints has its own schema. It is the
  document's schema before the cut to the row's columns: it requires every
  field that the row type always serialises, and a skipped column stays
  optional and gains no null.
- `schemas::full_document_schema` returns it, beside
  `schemas::document_schema`, which does not change.
- `schemas show` prints it as the row field `full_schema`, which `--full`
  or `--fields full_schema` selects. The field is null when `schema` already
  describes the full form.
- The full schema has the same `title` and `schema` constant as the
  document's schema, because the printed document carries that id with and
  without `--full`. `schemas list` keeps one row for each document.
- `check_schema_goldens` keeps the full schemas in a `full` folder inside
  its directory, under the same file names.
- One id covers both schemas. A new field that is always printed and is no
  column is optional in the document's schema and required in the full one,
  and keeps the id. A check that compares a schema with a released one must
  accept that change in the full schema.

## Consequences

Every document of `--json --full` still matches the document's schema, so a
program that validates with it does not change. A compact document does not
match the full schema. A tool with such a row fails its schema golden test
until it adds the new files. `schemas show --json --full` prints about twice
the bytes.

Considered: a second id for the full form, which the printed document does
not carry; a new flag on `schemas show`, when `--full` already asks for
every field; an annotation inside the one schema, which no JSON Schema
reader or type generator understands.
