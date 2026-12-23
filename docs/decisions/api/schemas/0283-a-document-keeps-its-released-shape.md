# ADR-0283. A document keeps its released shape

- Date: 2026-12-23
- Status: accepted

## Context

KIT-4 asked for a golden file of each document's schema and a new version
when a field is removed, renamed or retyped. `SNAPSHOTS=overwrite` rewrites
the golden files, so only a reviewer noticed a change that breaks a reader of
a released document, and tools released such changes under one id.

A program that validates with a released schema, or generates its types from
one, relies on more than the fields' names: a required field that becomes
optional, a new enum value and a removed limit each break it. A document
whose readers refuse unknown fields breaks even on a new optional field.

## Decision

- KIT-4 says that under one released version a document may gain an optional
  field, that its shape changes in no other way, and that a document whose
  readers refuse unknown fields does not change at all.
- `check_released_shapes` holds a tool to it, and `conventions!` runs it. It
  compares each document with a frozen copy of the schema that the last
  release published, in both forms of ADR-0281.
- The frozen copies are files of their own. `SNAPSHOTS` never writes them.
  `RELEASED_SHAPES=freeze` does, and only when the check passes.
- The schema itself marks a document whose readers refuse unknown fields: its
  root object has `additionalProperties: false`, which serde's
  `deny_unknown_fields` writes.
- An intended break is an entry with a date, a reason and the edits of a JSON
  Patch. The check compares the edited copy, so an entry admits its edits
  and no other difference, and an entry that is no longer needed fails.
- The comparison is crumbkit-test's own and adds no dependency. It treats a
  keyword that it does not know as opaque, so it can report a change that
  breaks nobody and does not pass a break.
- crumbkit's own documents are compared only where a copy exists, because a
  tool cannot repair them. cargo-crumbkit keeps copies of the ones it serves.
- The release workflow repeats the freeze before it publishes and stops when
  a file changes.

## Consequences

The check fails in every tool that runs `conventions!` until the tool adds
its frozen copies, so it is a breaking change of crumbkit-test. A release has
one more commit when a document gained a field. A settings file whose type
refuses unknown keys needs an entry or a new id for each new key.

Considered: the json-schema-diff crate, which passed many breaks and crashed
on some schemas; comparing with the last tag through Git, which a package
without its history or tags cannot do; an ignore list of places without
their new values, which would admit a later change at the same place; a list
of the documents whose readers refuse unknown fields, which repeats what
their schemas say.
