# Versions

This page is part of [Schemas](README.md).

Removing, renaming or retyping a field, making it optional, or adding an enum
value needs a new `/vN` id. Readers ignore unknown fields, so a new optional
field keeps the `v1` id. A document whose readers refuse unknown fields, such
as a settings file whose type has `deny_unknown_fields`, does not change at
all under its id. This rule applies to every document from 0.1.0 on,
so a breaking change to a published schema always gets a new id.

Every JSON document type has a 2020-12 `JsonSchema`, and
`schemas::document_schema` builds the schema of a whole document from its id
and its result type. A test compares each of crumbkit's schemas with its
checked-in file in a `schemas` directory, whose `full` folder holds the full
schemas.

A document's schema describes what the tool prints, so a field that is left
out when empty is optional and a field that is always printed is required,
whether or not it has a serde default. A file format's schema describes what
the tool reads, so a field with a serde default is optional there. In a
document with the envelope whose `--json` prints the row's columns, a row
requires only the fields in `Row::COLUMNS`, so the documents of `--json`,
`--json --long` and `--json --full` all match the schema. A column that the
row type skips when it is empty prints `null` in the compact document, so its
property's type admits null. The column stays optional, because
`--json --full` leaves it out. The compact document also prints `null` for
a column or the children field that the row type, or one variant of an enum
row, has no field for. Such a row schema or variant gains the property
`{"type": "null"}` for that name when it has a `properties` map or
`additionalProperties: false`, so a variant that refuses unknown fields
still matches. A name that a schema around the variant declares, such as a
field of a struct that flattens the enum, gains no such property.

The document of `--json --full` also has a schema of its own, the full
schema, which `schemas::full_document_schema` builds. Its rows require every
field that the row type always prints, also a field that is no column. A
column that the row type skips when it is empty is optional there and gains
no null. The full schema holds the same id, because the printed document
carries that id with and without `--full`, and a compact document need not
match it. A document has no separate full schema when the two are equal, as
for prose, bytes, a document without the envelope and a row whose fields are
all columns that it always prints.

The version rule covers both schemas. A new field that is always printed and
is no column is optional in the document's schema and required in the full
schema, and it keeps the id.
[`check_released_shapes`](commands.md#released-shapes) holds a tool to the
version rule.

Why: ADR-0007, ADR-0110, ADR-0113, ADR-0132, ADR-0281, ADR-0283.
