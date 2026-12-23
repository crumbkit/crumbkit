//! The JSON Schema of a whole document: the object that
//! [`finish`](crate::finish) prints with `--json`, around the rows.

use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde_json::{Value, json};

use crate::output::failure;
use crate::{Bytes, Document, Row, Rows, Shape};

/// Returns the 2020-12 JSON Schema of the document that
/// [`finish`](crate::finish) prints for `document` with `--json`.
///
/// The schema's `title` is the document's id and its `description` is the
/// document's description. Its properties follow the [`Shape`] of `T`:
///
/// - `schema` holds the id.
/// - `dry_run` is `true` on a dry run, and absent otherwise.
/// - `data` holds the row for [`Shape::Row`], the value for
///   [`Shape::Prose`], the text or base64 object of [`Bytes`] for
///   [`Shape::Bytes`], and an array of rows for every other shape.
/// - `total` holds the number of rows that matched, for [`Shape::Listing`],
///   and is absent when the tool did not count the rows.
/// - `truncated` is true when the document leaves out rows that matched,
///   for [`Shape::Listing`].
/// - `summary` holds the summary, for a listing that has one. A listing
///   without one has [`NoSummary`](crate::NoSummary), whose schema `false`
///   leaves the property out.
/// - `next` holds the next steps that the text prints, for a
///   [`Shape::Listing`] that names at least one, and is absent otherwise.
/// - `failures` holds the failures of the ids that did not work, for
///   [`Shape::Batch`], and the failures that a prose result leaves out, for
///   [`Shape::Prose`]. Each entry has the fields of `<tool>/failure/v1`
///   without `schema`.
///
/// A document without the envelope has the schema of its `data` at the
/// top.
///
/// The schemas of the row type, the summary type and a prose result's value
/// sit under `$defs`.
///
/// The schema describes what serde serialises: a field that the type skips
/// when it is empty is optional, and every other field is required. When
/// `--json` prints the row's columns, the row requires only the fields in
/// [`Row::COLUMNS`], so the documents of `--json`, `--json --long` and
/// `--json --full` all match. A row type that sets [`Row::WHOLE`], a headed
/// batch and a document without the envelope print every field, and their
/// rows require every field that the type always serialises (ADR-0110).
/// `schemas show` serves this schema, and crumbkit's checked-in schema
/// files hold it, so the two cannot differ (ADR-0007).
///
/// ```
/// # #[derive(serde::Serialize, schemars::JsonSchema)]
/// # struct Book { id: u32 }
/// # impl crumbkit::Row for Book { const COLUMNS: &'static [&'static str] = &["id"]; }
/// use crumbkit::{Document, Listing};
///
/// const BOOKS_LIST: Document<Listing<Book>> =
///     Document::new("shelf", "books-list", 1, "One page of the books.");
///
/// let schema = crumbkit::schemas::document_schema(BOOKS_LIST);
/// assert_eq!(schema.get("title").unwrap(), "shelf/books-list/v1");
/// ```
#[must_use]
pub fn document_schema<T: Rows>(document: Document<T>) -> Schema {
    envelope::<T>(document.untyped())
}

/// Returns the 2020-12 JSON Schema of the document that
/// [`finish`](crate::finish) prints for `document` with `--json --full`.
///
/// It is the schema of [`document_schema`] with the row as its type
/// declares it (ADR-0281). The row requires every field that the type
/// always serialises, also a field outside [`Row::COLUMNS`]. A column that
/// the type skips when it is empty is optional and gains no null, and a
/// variant of an enum row gains no property for a column that it lacks.
/// The `title` and the `schema` constant hold the same id, because the
/// printed document carries that id with and without `--full`. The compact
/// document of `--json` need not match this schema.
///
/// It equals [`document_schema`] when `--json` prints every field, and
/// when every field of the row type is a column that it always serialises.
///
/// ```
/// # #[derive(serde::Serialize, schemars::JsonSchema)]
/// # struct Book { id: u32, isbn: String }
/// # impl crumbkit::Row for Book { const COLUMNS: &'static [&'static str] = &["id"]; }
/// use crumbkit::{Document, Listing};
///
/// const BOOKS_LIST: Document<Listing<Book>> =
///     Document::new("shelf", "books-list", 1, "One page of the books.");
///
/// let full = crumbkit::schemas::full_document_schema(BOOKS_LIST);
/// let required = &full.get("$defs").unwrap()["Book"]["required"];
/// assert_eq!(required, &serde_json::json!(["id", "isbn"]));
/// ```
#[must_use]
pub fn full_document_schema<T: Rows>(document: Document<T>) -> Schema {
    uncut::<T>(document.untyped())
}

/// Returns the 2020-12 JSON Schema of one line of the stream that
/// [`stream`](crate::stream) prints for `document` with `--json`.
///
/// Each line is a whole document, so the schema is the one that
/// [`document_schema`] returns for a document of one row of type `R`:
/// `schema` holds the id, `dry_run` is `true` on a dry run, and `data` holds
/// one item. A document without crumbkit's envelope has the schema of one
/// item at the top (ADR-0041). `schemas show` serves it through the leaf,
/// which holds the document without its row type, so only the tests call
/// this function.
#[cfg(test)]
#[must_use]
pub(crate) fn stream_schema<R: Row>(document: Document<crate::Stream<R>>) -> Schema {
    envelope::<R>(document.untyped())
}

/// Returns the schema that [`document_schema`] describes for the document
/// `document` of the result type `T`: the schema of [`uncut`] with its row
/// cut to the columns. A help leaf keeps a pointer to it, because the leaf
/// holds its document without the result type.
pub(crate) fn envelope<T: Rows>(document: Document<()>) -> Schema {
    let mut schema = uncut::<T>(document);
    // Without `--full`, the JSON of a document with the envelope holds only
    // the row's columns and its children field, unless it is a headed
    // batch, a prose result or bytes, or its row type prints whole
    // (ADR-0110, ADR-0120).
    let by_columns = document.get_envelope().wraps()
        && !document.is_headed()
        && !T::Row::WHOLE
        && !matches!(T::SHAPE, Shape::Prose | Shape::Bytes);
    if by_columns {
        let mut columns = T::Row::COLUMNS.to_vec();
        columns.extend(T::Row::CHILDREN.map(crate::Children::get_field));
        super::columns::require_columns(&mut schema, T::SHAPE != Shape::Row, &columns);
    }
    schema
}

/// Returns the schema that [`full_document_schema`] describes for the
/// document `document` of the result type `T`, with the row as its type
/// declares it. A help leaf keeps a pointer to it beside [`envelope`].
///
/// A document without crumbkit's envelope has the schema of its `data` at
/// the top, with the document's `title` and `description`, because
/// `finish` prints the result alone (ADR-0007).
pub(crate) fn uncut<T: Rows>(document: Document<()>) -> Schema {
    let settings = super::settings();
    let meta_schema = settings.meta_schema.clone();
    let mut generator = settings.into_generator();
    let data = match T::prose_schema(&mut generator) {
        Some(value) => value,
        None if T::SHAPE == Shape::Row => generator.subschema_for::<T::Row>(),
        None if T::SHAPE == Shape::Bytes => generator.subschema_for::<Bytes>(),
        None => json_schema!({
            "description": data_description(T::SHAPE),
            "type": "array",
            "items": generator.subschema_for::<T::Row>(),
        }),
    };
    if !document.get_envelope().wraps() {
        return top(document, data, meta_schema.as_deref(), &mut generator);
    }
    let mut properties = serde_json::Map::new();
    let mut required = vec!["schema", "data"];
    properties.insert(
        "schema".to_owned(),
        json!({
            "description": "The id of this document.",
            "const": document.to_string(),
        }),
    );
    properties.insert(
        "dry_run".to_owned(),
        json_schema!({
            "description": "Present, and true, when the run was a dry run that changed nothing.",
            "const": true,
        })
        .to_value(),
    );
    properties.insert("data".to_owned(), data.to_value());
    if T::SHAPE == Shape::Listing {
        properties.insert(
            "total".to_owned(),
            json!({
                "description": "The number of rows that matched, of which data holds one page. It is absent when the tool did not count the rows.",
                "type": "integer",
                "minimum": 0,
            }),
        );
    }
    if T::SHAPE == Shape::Listing {
        properties.insert(
            "truncated".to_owned(),
            json!({
                "description": "True when the document leaves out rows that matched, because of the limit or the output budget, and false when data holds every row.",
                "type": "boolean",
            }),
        );
        required.push("truncated");
        let summary = generator.subschema_for::<T::Summary>();
        // A listing without a summary has no summary property.
        if summary.as_bool() != Some(false) {
            properties.insert("summary".to_owned(), summary.to_value());
            required.push("summary");
        }
        properties.insert("next".to_owned(), next_schema());
    }
    if T::SHAPE == Shape::Listing || T::SHAPE == Shape::List {
        properties.insert("cut".to_owned(), cut_schema());
    }
    if T::SHAPE == Shape::Batch || T::SHAPE == Shape::Prose {
        properties.insert(
            "failures".to_owned(),
            json!({
                "description": failures_description(T::SHAPE),
                "type": "array",
                "items": failure::entry_schema(),
            }),
        );
        required.push("failures");
    }
    let body = json_schema!({
        "type": "object",
        "properties": properties,
        "required": required,
    });
    top(document, body, meta_schema.as_deref(), &mut generator)
}

/// Returns the schema of `cut`, which a listing's or a list's document holds
/// when the output budget cut it short (ADR-0046).
fn cut_schema() -> Value {
    json!({
        "description": "Present when the output budget cut the result short, so data holds only its first rows.",
        "type": "object",
        "properties": {
            "code": {
                "description": "The over-budget code.",
                "type": "string",
            },
            "budget": {
                "description": "The most bytes that the run printed on standard output.",
                "type": "integer",
                "minimum": 0,
            },
        },
        "required": ["code", "budget"],
        "additionalProperties": false,
    })
}

/// Returns the schema of `next`, which a listing's document holds when it
/// names at least one next step (ADR-0167).
fn next_schema() -> Value {
    let command = |name: &str, description: &str| {
        json!({
            "type": "object",
            "properties": {
                name: {
                    "description": description,
                    "type": "string",
                },
            },
            "required": [name],
            "additionalProperties": false,
        })
    };
    json!({
        "description": "The next steps, in the order the text prints them. It is absent when there are none.",
        "type": "array",
        "items": {
            "type": "object",
            "properties": {
                "text": {
                    "description": "The sentence or phrase that the text prints for the step.",
                    "type": "string",
                },
                "commands": {
                    "description": "The commands that carry out the step, in order.",
                    "type": "array",
                    "items": {
                        "oneOf": [
                            command("call", "A command line of this tool."),
                            command("run", "A command line of another program."),
                        ],
                    },
                },
            },
            "required": ["text", "commands"],
            "additionalProperties": false,
        },
    })
}

/// Returns the JSON Schema of the file format `document` whose files hold a
/// `T`: the schema of `T` with the format's `title` and `description`, as
/// [`FileFormat`](crate::help::FileFormat) describes.
///
/// The schema describes what deserialises into `T`, because users write
/// the file and the tool reads it. A field with a serde default is
/// therefore optional, since the tool accepts a file without it.
pub(crate) fn file_format<T: JsonSchema>(document: Document<()>) -> Schema {
    let settings = SchemaSettings::draft2020_12();
    let meta_schema = settings.meta_schema.clone();
    let mut generator = settings.into_generator();
    let body = generator.subschema_for::<T>();
    top(document, body, meta_schema.as_deref(), &mut generator)
}

/// Returns the top of a document's schema: the document's id as `title`
/// and its description, then the other keywords of `body`, `$schema` when `meta_schema` is set, and the definitions
/// that `generator` collected under `$defs`.
fn top(
    document: Document<()>,
    body: Schema,
    meta_schema: Option<&str>,
    generator: &mut SchemaGenerator,
) -> Schema {
    let mut schema = json_schema!({
        "title": document.to_string(),
        "description": document.description(),
    });
    match body.as_object() {
        Some(keywords) => {
            for (keyword, value) in keywords {
                if keyword != "title" && keyword != "description" {
                    schema.insert(keyword.clone(), value.clone());
                }
            }
        }
        // A boolean schema has no keywords, so the top holds it under
        // `allOf`. No result type of crumbkit's has one at the top.
        None => {
            schema.insert("allOf".to_owned(), json!([body.to_value()]));
        }
    }
    if let Some(meta_schema) = meta_schema {
        schema.insert("$schema".to_owned(), Value::from(meta_schema));
    }
    let definitions = generator.take_definitions(true);
    if !definitions.is_empty() {
        schema.insert("$defs".to_owned(), Value::Object(definitions));
    }
    schema
}

/// Returns the description of the `failures` array of a document of
/// `shape`, which is a batch or a prose result.
fn failures_description(shape: Shape) -> &'static str {
    match shape {
        Shape::Prose => "The failures that the answer leaves out. It is empty when nothing failed.",
        _ => "The failures of the ids that did not work. It is empty when every id worked.",
    }
}

/// Returns the description of the `data` array of a document of `shape`.
fn data_description(shape: Shape) -> &'static str {
    match shape {
        Shape::Listing => "The rows of the page, up to the limit.",
        Shape::Batch => "The rows for the ids that worked, in the order the caller gave the ids.",
        _ => "The rows, in order.",
    }
}
