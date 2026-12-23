//! Tests for the schema of the document that `--json --full` prints
//! (ADR-0281).

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Value, json};

use super::{SCHEMAS_LIST, SCHEMAS_SHOW, Shelved, args, finish_show, output, output_with, tree};
use crate::conforms::conforms;
use crate::help::{FileFormat, Help, Leaf};
use crate::schemas::{SchemasShow, Served, document_schema, documents, full_document_schema, show};
use crate::{
    Batch, Bytes, Document, Envelope, Error, Headed, Listing, Prose, Row, Rows, Sink, Stream, Tool,
    finish_to, stream_to,
};

/// A row with a column that it skips when it is empty and a field that is
/// in neither column list.
#[derive(Clone, Serialize, JsonSchema)]
struct Novel {
    /// The novel's id.
    id: u32,
    /// The novel's subtitle, which the row skips when it is empty.
    #[serde(skip_serializing_if = "String::is_empty")]
    subtitle: String,
    /// The novel's ISBN, which only `--json --full` prints.
    isbn: String,
}

impl Row for Novel {
    const COLUMNS: &'static [&'static str] = &["id", "subtitle"];
}

/// A row that is a book or a film, whose variants refuse a field that they
/// do not declare.
#[derive(Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
#[schemars(deny_unknown_fields)]
enum Item {
    /// A book.
    Book {
        /// The book's title.
        title: String,
        /// The book's ISBN.
        isbn: String,
    },
    /// A film.
    Film {
        /// The film's length in minutes.
        minutes: u32,
    },
}

impl Row for Item {
    const COLUMNS: &'static [&'static str] = &["kind", "title"];
}

/// A row whose every field is a column that it always prints.
#[derive(Serialize, JsonSchema)]
struct Author {
    /// The author's name.
    name: String,
}

impl Row for Author {
    const COLUMNS: &'static [&'static str] = &["name"];
}

/// A row that `--json` prints with every field.
#[derive(Serialize, JsonSchema)]
struct WholeNovel {
    /// The novel's id.
    id: u32,
    /// The novel's ISBN.
    isbn: String,
}

impl Row for WholeNovel {
    const COLUMNS: &'static [&'static str] = &["id"];
    const WHOLE: bool = true;
}

/// A file and its contents, for a headed batch.
#[derive(Serialize, JsonSchema)]
struct File {
    /// The file's path.
    path: String,
    /// The file's size in bytes.
    size: u64,
    #[serde(flatten)]
    content: Bytes,
}

impl Row for File {
    const COLUMNS: &'static [&'static str] = &["path"];
}

impl Headed for File {
    fn bytes(&self) -> Option<&Bytes> {
        Some(&self.content)
    }
}

const NOVELS_LIST: Document<Listing<Novel>> =
    Document::new("shelf", "novels-list", 1, "One page of the novels.");
const NOVELS_PURGE: Document<Vec<Novel>> =
    Document::new("shelf", "novels-purge", 1, "The novels that were removed.");
const NOVELS_SHOW: Document<Batch<Novel, Error>> =
    Document::new("shelf", "novels-show", 1, "The novels for the ids given.");
const NOVEL: Document<Novel> = Document::new("shelf", "novel", 1, "One novel.");
const NOVELS_WATCH: Document<Stream<Novel>> =
    Document::new("shelf", "novels-watch", 1, "Each novel as it is shelved.");
const ITEMS_LIST: Document<Listing<Item>> =
    Document::new("shelf", "items-list", 1, "One page of the items.");

/// Returns a novel with a subtitle and one without.
fn novels() -> Vec<Novel> {
    let novel = |id, subtitle: &str| Novel {
        id,
        subtitle: subtitle.to_owned(),
        isbn: "9780141439587".to_owned(),
    };
    vec![novel(1, "A tale"), novel(2, "")]
}

/// Returns the document that a run with `flags` prints for `value`.
fn printed<T: Rows>(flags: &[&str], document: Document<T>, value: T) -> Value {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut sink = Sink::new(&mut out, &mut err);
    let result: Result<T, Error> = Ok(value);
    finish_to(&mut sink, output_with(flags), document, result);
    serde_json::from_slice(&out).unwrap()
}

/// Returns the first line of the stream that a run with `flags` prints.
fn streamed(flags: &[&str]) -> Value {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut sink = Sink::new(&mut out, &mut err);
    let mut stream = stream_to(&mut sink, output_with(flags), NOVELS_WATCH).unwrap();
    assert!(stream.item(&novels()[0]).is_continue());
    drop(stream);
    serde_json::from_slice(&out).unwrap()
}

/// Returns the schema of one line of `NOVELS_WATCH` with `--json --full`,
/// as its leaf builds it.
fn full_stream_schema() -> Value {
    let leaf = Leaf::new(&["novels", "watch"]).stream(NOVELS_WATCH);
    leaf.get_document()
        .unwrap()
        .full_document_schema()
        .to_value()
}

/// Returns the document that a tool serves when its `books list` prints
/// the document of `leaf`.
fn served(tool: &Tool) -> Served {
    documents(&tree(), tool).remove(1)
}

#[test]
fn the_full_schema_of_each_row_shape_requires_every_field_that_the_row_always_prints() {
    for schema in [
        full_document_schema(NOVELS_LIST).to_value(),
        full_document_schema(NOVELS_PURGE).to_value(),
        full_document_schema(NOVELS_SHOW).to_value(),
        full_document_schema(NOVEL).to_value(),
        full_stream_schema(),
    ] {
        assert_eq!(
            schema["$defs"]["Novel"]["required"],
            json!(["id", "isbn"]),
            "{}",
            schema["title"]
        );
    }
}

#[test]
fn the_full_schema_keeps_a_skipped_column_optional_and_gives_it_no_null() {
    let schema = full_document_schema(NOVELS_LIST).to_value();
    let compact = document_schema(NOVELS_LIST).to_value();
    let subtitle =
        |schema: &Value| schema["$defs"]["Novel"]["properties"]["subtitle"]["type"].clone();

    assert_eq!(subtitle(&schema), "string");
    assert_eq!(subtitle(&compact), json!(["string", "null"]));
}

#[test]
fn the_full_schema_gives_an_enum_variant_no_property_for_a_column_it_lacks() {
    let schema = full_document_schema(ITEMS_LIST).to_value();
    let film = &schema["$defs"]["Item"]["oneOf"][1];

    assert_eq!(film["required"], json!(["kind", "minutes"]));
    assert_eq!(film["properties"].get("title"), None);
}

#[test]
fn the_full_schema_names_the_id_that_the_printed_document_carries_and_no_id_of_its_own() {
    let schema = full_document_schema(NOVELS_LIST).to_value();

    assert_eq!(schema["title"], "shelf/novels-list/v1");
    assert_eq!(
        schema["properties"]["schema"]["const"],
        "shelf/novels-list/v1"
    );
    assert_eq!(schema.get("$id"), None);
}

/// Checks that `full` matches `schema` and that `compact`, which leaves out
/// a field that the row always prints, does not and names `missing`.
fn assert_only_full_matches(schema: &Value, full: &Value, compact: &Value, missing: &str) {
    assert_eq!(conforms(schema, full), Ok(()));
    let refused = conforms(schema, compact).unwrap_err();
    assert!(refused.contains(missing), "{refused}");
}

#[test]
fn full_json_matches_the_full_schema_and_compact_json_without_a_required_field_does_not() {
    let listing = || Listing::new(novels(), 2);
    let batch = || {
        let mut batch: Batch<Novel, Error> = Batch::new(&["books", "show"], "ids", &[1, 2]);
        for novel in novels() {
            batch.push(Ok(novel));
        }
        batch
    };
    let full = ["--json", "--full"];
    let compact = ["--json"];

    assert_only_full_matches(
        full_document_schema(NOVELS_LIST).as_value(),
        &printed(&full, NOVELS_LIST, listing()),
        &printed(&compact, NOVELS_LIST, listing()),
        "isbn",
    );
    assert_only_full_matches(
        full_document_schema(NOVELS_PURGE).as_value(),
        &printed(&full, NOVELS_PURGE, novels()),
        &printed(&compact, NOVELS_PURGE, novels()),
        "isbn",
    );
    assert_only_full_matches(
        full_document_schema(NOVELS_SHOW).as_value(),
        &printed(&full, NOVELS_SHOW, batch()),
        &printed(&compact, NOVELS_SHOW, batch()),
        "isbn",
    );
    assert_only_full_matches(
        full_document_schema(NOVEL).as_value(),
        &printed(&full, NOVEL, novels().remove(0)),
        &printed(&compact, NOVEL, novels().remove(0)),
        "isbn",
    );
    assert_only_full_matches(
        &full_stream_schema(),
        &streamed(&full),
        &streamed(&compact),
        "isbn",
    );
}

#[test]
fn full_json_of_an_enum_row_matches_the_full_schema_and_compact_json_does_not() {
    let items = || {
        let film = Item::Film { minutes: 90 };
        let book = Item::Book {
            title: "Emma".to_owned(),
            isbn: "9780141439587".to_owned(),
        };
        Listing::new(vec![book, film], 2)
    };

    assert_only_full_matches(
        full_document_schema(ITEMS_LIST).as_value(),
        &printed(&["--json", "--full"], ITEMS_LIST, items()),
        &printed(&["--json"], ITEMS_LIST, items()),
        "oneOf",
    );
}

#[test]
fn a_served_document_has_a_full_schema_when_its_row_prints_more_than_the_compact_columns() {
    const LISTED: Tool = Tool::new()
        .help(Help::new().leaves(&[Leaf::new(&["books", "list"]).document(NOVELS_LIST)]));
    const STREAMED: Tool =
        Tool::new().help(Help::new().leaves(&[Leaf::new(&["books", "list"]).stream(NOVELS_WATCH)]));

    assert_eq!(
        served(&LISTED).full_schema(),
        Some(full_document_schema(NOVELS_LIST))
    );
    assert_eq!(
        served(&STREAMED)
            .full_schema()
            .map(schemars::Schema::to_value),
        Some(full_stream_schema())
    );
}

#[test]
fn a_full_schema_names_the_tool_where_crumbkit_s_own_document_names_crumbkit() {
    const TOOL: Tool = Tool::new()
        .help(Help::new().leaves(&[Leaf::new(&["schemas", "list"]).document(SCHEMAS_LIST)]));

    let full = served(&TOOL).full_schema().unwrap().to_value();

    assert_eq!(full["title"], "shelf/schemas-list/v1");
    assert_eq!(
        full["properties"]["schema"]["const"],
        "shelf/schemas-list/v1"
    );
}

#[test]
fn a_document_whose_schema_already_describes_the_full_form_has_no_full_schema() {
    const WHOLE: Document<Listing<WholeNovel>> = Document::new("shelf", "whole", 1, "Whole.");
    const FILES: Document<Batch<File, Error>> =
        Document::new("shelf", "files-show", 1, "The files given.").headed();
    const PROSE: Document<Prose<Shelved>> = Document::new("shelf", "prose", 1, "A summary.");
    const FILE: Document<Bytes> = Document::new("shelf", "file", 1, "The bytes of a file.");
    const AUTHORS: Document<Listing<Author>> =
        Document::new("shelf", "authors-list", 1, "One page of the authors.");
    const LEAF: Leaf = Leaf::new(&["books", "list"]);
    const TOOLS: [Tool; 6] = [
        Tool::new().help(Help::new().leaves(&[LEAF.document(WHOLE)])),
        Tool::new().help(Help::new().leaves(&[LEAF.document(FILES)])),
        Tool::new().help(Help::new().leaves(&[LEAF.document(PROSE)])),
        Tool::new().help(Help::new().leaves(&[LEAF.document(FILE)])),
        Tool::new().help(Help::new().leaves(&[LEAF.document(AUTHORS)])),
        Tool::new()
            .help(Help::new().leaves(&[LEAF.document(NOVELS_LIST.envelope(Envelope::Without))])),
    ];

    for tool in &TOOLS {
        let served = served(tool);
        assert_eq!(served.full_schema(), None, "{}", served.id());
    }
}

#[test]
fn the_failure_document_and_a_file_format_have_no_full_schema() {
    const NOVEL_FILE: Document<Novel> =
        Document::new("shelf", "novel-file", 1, "The file that users write.");
    const FORMATS: Tool =
        Tool::new().help(Help::new().file_formats(&[FileFormat::new(NOVEL_FILE)]));

    let served = documents(&tree(), &FORMATS);

    assert_eq!(served.len(), 2);
    for document in served {
        assert_eq!(document.full_schema(), None, "{}", document.id());
    }
}

/// Returns the rows of `schemas show` with `flags` for the schemas list,
/// which has a full schema, and the failure document, which has none.
fn shown(flags: &[&str]) -> Vec<Value> {
    let ids = ["shelf/schemas-list/v1", "shelf/failure/v1"];
    let finished = finish_show(output_with(flags), &ids);
    let document: Value = serde_json::from_str(&finished.out).unwrap();
    document["data"].as_array().unwrap().clone()
}

#[test]
fn show_leaves_out_the_full_schema_in_compact_json_and_prints_it_with_full() {
    let compact = shown(&["--json"]);
    let full = shown(&["--json", "--full"]);

    for row in &compact {
        assert_eq!(row.get("full_schema"), None);
    }
    let required = &full[0]["full_schema"]["$defs"]["SchemaRow"]["required"];
    assert_eq!(
        required,
        &json!(["id", "kind", "form", "description", "commands"])
    );
    assert_eq!(full[0]["schema"], compact[0]["schema"]);
    assert_eq!(full[1].get("full_schema"), Some(&Value::Null));
}

#[test]
fn show_prints_the_full_schema_alone_when_fields_names_it() {
    let rows = shown(&["--json", "--fields", "full_schema"]);

    assert_eq!(rows[0].as_object().unwrap().len(), 1);
    assert_eq!(rows[0]["full_schema"]["title"], "shelf/schemas-list/v1");
}

#[test]
fn show_returns_the_schema_beside_the_full_schema_for_a_known_id() {
    const TOOL: Tool = Tool::new()
        .help(Help::new().leaves(&[Leaf::new(&["books", "list"]).document(NOVELS_LIST)]));
    let args = args::<SchemasShow>("show", &["shelf/novels-list/v1"]);

    let rows = serde_json::to_value(show(&mut output(), &TOOL, &args).unwrap()).unwrap();

    assert_eq!(rows[0]["schema"], document_schema(NOVELS_LIST).to_value());
    assert_eq!(
        rows[0]["full_schema"],
        full_document_schema(NOVELS_LIST).to_value()
    );
}

#[test]
fn the_checked_in_full_schema_matches_the_schemas_list_document_with_every_field() {
    let generated = full_document_schema(SCHEMAS_LIST);
    let generated = serde_json::to_string_pretty(&generated).unwrap() + "\n";
    let checked_in = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/full/schemas-list-v1.json"
    ));

    assert_eq!(
        checked_in, generated,
        "schemas/full/schemas-list-v1.json differs from the generated schema; replace the file with the generated schema"
    );
}

#[test]
fn the_checked_in_full_schema_matches_the_schemas_show_document_with_every_field() {
    let generated = full_document_schema(SCHEMAS_SHOW);
    let generated = serde_json::to_string_pretty(&generated).unwrap() + "\n";
    let checked_in = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/full/schemas-show-v1.json"
    ));

    assert_eq!(
        checked_in, generated,
        "schemas/full/schemas-show-v1.json differs from the generated schema; replace the file with the generated schema"
    );
}
