//! The rows that `schemas list` and `schemas show` print.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Serialize;
use serde::ser::{SerializeStruct, Serializer};
use serde_json::Value;

use super::Served;
use crate::{Line, Row};

/// One document that the tool serves, as `schemas list` prints it.
///
/// The default text prints each id on a line of its own. `--long` prints the
/// table of the id, the kind, the form, the description and the command
/// lines that print the document, and `--json` holds the same columns as
/// before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemaRow {
    // The `JsonSchema` impl below describes each field.
    id: String,
    kind: &'static str,
    form: &'static str,
    description: &'static str,
    commands: Vec<String>,
}

impl SchemaRow {
    /// Returns the row of `served`.
    pub(super) fn new(served: &Served) -> Self {
        Self {
            id: served.id(),
            kind: served.kind(),
            form: served.form(),
            description: served.description(),
            commands: served.commands().to_vec(),
        }
    }
}

impl Row for SchemaRow {
    const COLUMNS: &'static [&'static str] = &["id", "kind", "form", "description"];
    const LONG_COLUMNS: &'static [&'static str] = &["commands"];
    const LINE: Option<Line<Self>> = Some(Line::new("<ID>", |row| Some(row.id.clone())));
}

/// Serializes the row as an object with every field.
///
/// The `Serialize` impls of this module are written by hand so crumbkit
/// needs no `serde_derive`.
impl Serialize for SchemaRow {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut row = serializer.serialize_struct("SchemaRow", 5)?;
        row.serialize_field("id", &self.id)?;
        row.serialize_field("kind", self.kind)?;
        row.serialize_field("form", self.form)?;
        row.serialize_field("description", self.description)?;
        row.serialize_field("commands", &self.commands)?;
        row.end()
    }
}

/// The `JsonSchema` impls of this module are written by hand so crumbkit
/// needs no schemars `derive` feature.
impl JsonSchema for SchemaRow {
    fn schema_name() -> Cow<'static, str> {
        "SchemaRow".into()
    }

    fn schema_id() -> Cow<'static, str> {
        "crumbkit::schemas::SchemaRow".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "One JSON document that the tool prints, or a file format that users write.",
            "type": "object",
            "properties": {
                "id": {
                    "description": "The document's id, such as `shelf/books-list/v1`, which `schemas show` takes.",
                    "type": "string",
                },
                "kind": {
                    "description": "output when a command prints the document with its schema id, unwrapped when a command prints it without the envelope that holds its schema id, and file when it is a file format that users write and no command prints.",
                    "enum": ["output", "unwrapped", "file"],
                },
                "form": {
                    "description": "stream when a command prints the document as a stream, one document on each line as each row arrives, and document when a command prints it once or it is a file format.",
                    "enum": ["document", "stream"],
                },
                "description": {
                    "description": "What the document holds, in one line.",
                    "type": "string",
                },
                "commands": {
                    "description": "The command lines that print the document. It is empty for the failure document, which every command prints when it fails with --json, and for a file format.",
                    "type": "array",
                    "items": { "type": "string" },
                },
            },
            "required": ["id", "kind", "form", "description", "commands"],
        })
    }
}

/// The JSON Schema of one document, as `schemas show` prints it.
///
/// The text table prints the schema as one line of compact JSON, which a
/// table at a terminal never cuts, and `--json` prints it as an object, which `jq '.data[0].schema'` extracts.
/// `--json --full` adds `full_schema`, the schema of the document that
/// `--json --full` of the document's own command prints (ADR-0281).
#[derive(Clone, Debug, PartialEq)]
pub struct SchemaShowRow {
    // The `JsonSchema` impl below describes each field.
    id: String,
    schema: Value,
    full_schema: Option<Value>,
}

impl SchemaShowRow {
    /// Returns the row of `served`, whose schemas it builds.
    pub(super) fn new(served: &Served) -> Self {
        Self {
            id: served.id(),
            schema: served.schema().to_value(),
            full_schema: served.full_schema().map(Schema::to_value),
        }
    }
}

impl Row for SchemaShowRow {
    const COLUMNS: &'static [&'static str] = &["id", "schema"];
    // A schema cut short is not JSON, so a table at a narrow terminal
    // never cuts it and prints unfitted (ADR-0121).
    const UNCUT_COLUMNS: &'static [&'static str] = &["schema"];
}

impl Serialize for SchemaShowRow {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut row = serializer.serialize_struct("SchemaShowRow", 3)?;
        row.serialize_field("id", &self.id)?;
        row.serialize_field("schema", &self.schema)?;
        row.serialize_field("full_schema", &self.full_schema)?;
        row.end()
    }
}

impl JsonSchema for SchemaShowRow {
    fn schema_name() -> Cow<'static, str> {
        "SchemaShowRow".into()
    }

    fn schema_id() -> Cow<'static, str> {
        "crumbkit::schemas::SchemaShowRow".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "The JSON Schema of one document that the tool prints.",
            "type": "object",
            "properties": {
                "id": {
                    "description": "The document's id, such as `shelf/books-list/v1`.",
                    "type": "string",
                },
                "schema": {
                    "description": "The document's 2020-12 JSON Schema.",
                    "type": ["object", "boolean"],
                },
                "full_schema": {
                    "description": "The 2020-12 JSON Schema of the document that --json --full prints, which requires every field that the document always holds. It is null when schema already describes that document.",
                    "type": ["object", "boolean", "null"],
                },
            },
            "required": ["id", "schema", "full_schema"],
        })
    }
}
