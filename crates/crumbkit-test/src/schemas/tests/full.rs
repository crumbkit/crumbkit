//! Tests for the golden files of the full form, which the check keeps in
//! the `full` folder of its directory (ADR-0281).

use std::fs;

use crumbkit::help::{Help, Leaf};
use crumbkit::schemas::{document_schema, full_document_schema};
use crumbkit::{Document, Listing, Row, Tool};
use schemars::JsonSchema;
use serde::Serialize;
use snapbox::assert::Action;

use super::{BOOKS_LIST, run};
use crate::temp::TempDir;
use crate::testing::panic_message;

/// A row with a field that only `--json --full` prints.
#[derive(Serialize, JsonSchema)]
struct Novel {
    /// The novel's id.
    id: u32,
    /// The novel's ISBN.
    isbn: String,
}

impl Row for Novel {
    const COLUMNS: &'static [&'static str] = &["id"];
}

/// A row whose compact schema equals the one of [`Novel`] and whose full
/// form may lack the ISBN.
#[derive(Serialize, JsonSchema)]
#[schemars(
    rename = "Novel",
    description = "A row with a field that only `--json --full` prints."
)]
struct Draft {
    /// The novel's id.
    id: u32,
    /// The novel's ISBN.
    #[serde(skip_serializing_if = "String::is_empty")]
    isbn: String,
}

impl Row for Draft {
    const COLUMNS: &'static [&'static str] = &["id"];
}

const NOVELS_LIST: Document<Listing<Novel>> =
    Document::new("shelf", "novels-list", 1, "One page of the novels.");

/// A tool with one document that has a full form and one that has none.
const TOOL: Tool = Tool::new().help(Help::new().leaves(&[
    Leaf::new(&["books", "list"]).document(BOOKS_LIST),
    Leaf::new(&["schemas", "list"]).document(NOVELS_LIST),
]));

/// The name of the golden file of [`NOVELS_LIST`], in both folders.
const NOVELS_FILE: &str = "shelf-novels-list-v1.json";

#[test]
fn overwrite_writes_the_full_form_under_the_same_name_in_the_full_folder_only_where_it_differs() {
    let dir = TempDir::new("schemas-full-overwrite").unwrap();

    run(&TOOL, &dir, Action::Overwrite);

    assert_eq!(
        dir.names(),
        ["full", "shelf-books-list-v1.json", NOVELS_FILE]
    );
    let full: Vec<_> = fs::read_dir(dir.path().join("full"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(full, [NOVELS_FILE]);
    let read = |name: &str| fs::read_to_string(dir.path().join(name)).unwrap();
    assert_eq!(
        read(NOVELS_FILE),
        serde_json::to_string_pretty(&document_schema(NOVELS_LIST)).unwrap() + "\n"
    );
    assert_eq!(
        read(&format!("full/{NOVELS_FILE}")),
        serde_json::to_string_pretty(&full_document_schema(NOVELS_LIST)).unwrap() + "\n"
    );
    run(&TOOL, &dir, Action::Verify);
}

#[test]
fn a_missing_a_differing_and_a_stale_file_of_the_full_form_each_fail() {
    let file = format!("full/{NOVELS_FILE}");
    let empty = TempDir::new("schemas-full-missing").unwrap();
    empty.create_dir("full").unwrap();
    empty.write("full/shelf-books-gone-v1.json", "{}\n");
    let dir = TempDir::new("schemas-full-differing").unwrap();
    run(&TOOL, &dir, Action::Overwrite);
    dir.write(&file, "{}\n");

    let missing = panic_message(|| run(&TOOL, &empty, Action::Verify)).unwrap();
    let differing = panic_message(|| run(&TOOL, &dir, Action::Verify)).unwrap();

    assert!(
        missing.contains(&format!(
            "shelf/novels-list/v1: the golden file `{}` is missing, and `SNAPSHOTS=overwrite` writes it",
            empty.path().join(&file).display()
        )),
        "{missing}"
    );
    assert!(
        missing.contains("shelf-books-gone-v1.json` belongs to no full schema"),
        "{missing}"
    );
    assert!(
        differing.contains(&format!(
            "shelf/novels-list/v1: the full schema differs from the golden file `{}`",
            dir.path().join(&file).display()
        )),
        "{differing}"
    );
}

#[test]
fn overwrite_deletes_the_full_file_of_a_document_that_no_longer_has_a_full_form() {
    const PLAIN: Tool =
        Tool::new().help(Help::new().leaves(&[Leaf::new(&["books", "list"]).document(BOOKS_LIST)]));
    let dir = TempDir::new("schemas-full-stale").unwrap();
    run(&TOOL, &dir, Action::Overwrite);

    run(&PLAIN, &dir, Action::Overwrite);

    assert_eq!(fs::read_dir(dir.path().join("full")).unwrap().count(), 0);
    run(&PLAIN, &dir, Action::Verify);
}

#[test]
fn two_leaves_that_declare_one_id_and_differ_only_in_the_full_form_fail() {
    const DRAFTS: Document<Listing<Draft>> =
        Document::new("shelf", "novels-list", 1, "One page of the novels.");
    const TWICE: Tool = Tool::new().help(Help::new().leaves(&[
        Leaf::new(&["books", "list"]).document(NOVELS_LIST),
        Leaf::new(&["schemas", "list"]).document(DRAFTS),
    ]));
    let dir = TempDir::new("schemas-full-twice").unwrap();
    assert_eq!(document_schema(NOVELS_LIST), document_schema(DRAFTS));

    let message = panic_message(|| run(&TWICE, &dir, Action::Overwrite)).unwrap();

    assert_eq!(
        message,
        "the command tree breaks crumbkit's golden schema rules:\n\
         shelf/novels-list/v1: `shelf books list` and `shelf schemas list` print the document with different schemas with `--json --full`, so one of them needs a document of its own"
    );
}
