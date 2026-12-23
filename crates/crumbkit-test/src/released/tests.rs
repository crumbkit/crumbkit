//! Tests for the released shape check.

use std::fs;
use std::path::Path;

use clap::Command;
use crumbkit::help::{FileFormat, Help, Leaf};
use crumbkit::schemas::SCHEMAS_LIST;
use crumbkit::{Document, Listing, Row, Tool};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Value, json};
use snapbox::Assert;
use snapbox::assert::Action;

use super::{Files, check};
use crate::temp::TempDir;
use crate::testing::panic_message;

mod shape;

/// A row whose full form has a field that is no column.
#[derive(Serialize, JsonSchema)]
struct Book {
    /// The book's id.
    id: u32,
    /// The number of pages.
    pages: u32,
}

impl Row for Book {
    const COLUMNS: &'static [&'static str] = &["id"];
}

/// The tool's configuration file, which refuses an unknown key.
#[derive(Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
struct Config {
    /// The number of days that a loan lasts.
    days: u32,
}

const BOOKS_LIST: Document<Listing<Book>> =
    Document::new("shelf", "books-list", 1, "One page of the books.");

const CONFIG: Document<Config> = Document::new("shelf", "config", 1, "The configuration file.");

/// The files that a frozen `TOOL` has.
const COPIES: [&str; 2] = ["shelf-books-list-v1.json", "shelf-config-v1.json"];

/// A tool record with a listing, a file format and one of crumbkit's
/// documents.
const TOOL: Tool = Tool::new().help(
    Help::new()
        .leaves(&[
            Leaf::new(&["books", "list"]).document(BOOKS_LIST),
            Leaf::new(&["schemas", "list"]).document(SCHEMAS_LIST),
        ])
        .file_formats(&[FileFormat::new(CONFIG)]),
);

/// Returns the command tree of [`TOOL`].
fn shelf() -> Command {
    Command::new("shelf")
        .subcommand(Command::new("books").subcommand(Command::new("list")))
        .subcommand(Command::new("schemas").subcommand(Command::new("list")))
}

/// A package of the tool, with its frozen copies in `released` and its ignore
/// file.
struct Package(TempDir);

impl Package {
    /// Returns a package that lists every document as unreleased.
    fn new(label: &str) -> Self {
        let package = Self(TempDir::new(label).unwrap());
        package.agree(&json!({ "unreleased": ["shelf/books-list/v1", "shelf/config/v1"] }));
        package
    }

    /// Returns a package whose frozen copies hold the current shapes.
    fn frozen(label: &str) -> Self {
        let package = Self::new(label);
        assert_eq!(package.run(true), None);
        package
    }

    /// Runs the check and returns its message, or `None` when it passes.
    fn run(&self, freeze: bool) -> Option<String> {
        let (dir, breaks) = (self.path("released"), self.path("breaks.json"));
        let files = Files {
            dir: &dir,
            breaks: &breaks,
        };
        panic_message(|| check(&shelf(), &TOOL, files, freeze))
    }

    fn path(&self, name: &str) -> std::path::PathBuf {
        self.0.path().join(name)
    }

    /// Writes the ignore file.
    fn agree(&self, agreed: &Value) {
        self.0.write("breaks.json", &agreed.to_string());
    }

    /// Returns the schema in the file `name` of the frozen copies.
    fn copy(&self, name: &str) -> Value {
        serde_json::from_slice(&fs::read(self.path("released").join(name)).unwrap()).unwrap()
    }

    /// Edits the schema in the file `name` of the frozen copies.
    fn edit(&self, name: &str, edit: impl FnOnce(&mut Value)) {
        let mut schema = self.copy(name);
        edit(&mut schema);
        self.0
            .write(&format!("released/{name}"), &schema.to_string());
    }

    /// Returns the name and bytes of each file of the package.
    fn files(&self) -> Vec<(String, Vec<u8>)> {
        let mut files = Vec::new();
        for dir in ["", "released", "released/full"] {
            for entry in fs::read_dir(self.path(dir)).unwrap() {
                let entry = entry.unwrap();
                if entry.path().is_file() {
                    let name = format!("{dir}/{}", entry.file_name().to_str().unwrap());
                    files.push((name, fs::read(entry.path()).unwrap()));
                }
            }
        }
        files.sort();
        files
    }
}

/// The pointer of the pages of a book.
const PAGES: &str = "/$defs/Book/properties/pages";

/// Gives the pages of a book a limit that the current schema lacks.
fn limit(schema: &mut Value) {
    schema.pointer_mut(PAGES).unwrap()["maximum"] = 900.into();
}

/// Returns an ignore file with one entry that has `changes` and
/// `full_changes` for the listing.
fn agreed(changes: &Value, full_changes: &Value) -> Value {
    json!({
        "breaks": [{
            "date": "2026-12-23",
            "documents": ["shelf/books-list/v1"],
            "reason": "No reader used the limit.",
            "changes": changes,
            "full_changes": full_changes,
        }],
    })
}

/// Returns the edits that remove the limit of [`limit`].
fn without_limit() -> Value {
    json!([{ "op": "remove", "path": format!("{PAGES}/maximum") }])
}

#[test]
fn a_freeze_writes_the_schema_of_each_unreleased_document_and_empties_the_ignore_file() {
    let package = Package::new("released-freeze");
    assert_eq!(package.run(false), None);

    assert_eq!(package.run(true), None);

    let files: Vec<String> = package.files().into_iter().map(|(name, _)| name).collect();
    assert_eq!(
        files,
        [
            "/breaks.json".to_owned(),
            format!("released/full/{}", COPIES[0]),
            format!("released/{}", COPIES[0]),
            format!("released/{}", COPIES[1]),
        ]
    );
    let goldens = package.0.create_dir("golden").unwrap();
    crate::schemas::check(
        &shelf(),
        &TOOL,
        &goldens,
        &Assert::new().action(Action::Overwrite),
    );
    for name in [
        COPIES[0].to_owned(),
        COPIES[1].to_owned(),
        format!("full/{}", COPIES[0]),
    ] {
        assert_eq!(
            fs::read(package.path("released").join(&name)).unwrap(),
            fs::read(goldens.join(&name)).unwrap(),
            "{name}"
        );
    }
    assert_eq!(
        fs::read_to_string(package.path("breaks.json")).unwrap(),
        "{\n  \"unreleased\": [],\n  \"breaks\": []\n}\n"
    );
}

#[test]
fn a_second_freeze_changes_no_file() {
    let package = Package::frozen("released-twice");
    let before = package.files();

    assert_eq!(package.run(false), None);
    assert_eq!(package.run(true), None);

    assert_eq!(package.files(), before);
}

#[test]
fn a_document_without_a_frozen_copy_fails_until_the_ignore_file_lists_it() {
    let package = Package::new("released-missing");
    package.agree(&json!({ "unreleased": ["shelf/config/v1"] }));

    let message = package.run(false).unwrap();

    assert!(
        message.starts_with(
            "the command tree breaks crumbkit's released shape rules:\n\
             shelf/books-list/v1: the document has no frozen copy at `"
        ),
        "{message}"
    );
    assert!(
        message.contains("add \"shelf/books-list/v1\" to `unreleased` in `"),
        "{message}"
    );
    // crumbkit's own documents need no copy.
    assert!(!message.contains("schemas-list"), "{message}");
    assert!(package.run(true).is_some());
    assert!(!package.path("released").exists());
}

#[test]
fn a_document_of_crumbkit_is_compared_where_a_frozen_copy_exists() {
    let package = Package::new("released-crumbkit");
    package.agree(&json!({
        "unreleased": ["shelf/books-list/v1", "shelf/config/v1", "shelf/failure/v1"],
    }));
    assert_eq!(package.run(true), None);

    package.edit("shelf-failure-v1.json", |schema| {
        schema["properties"]["gone"] = json!({ "type": "string" });
    });

    let message = package.run(false).unwrap();
    assert!(
        message.contains("shelf/failure/v1: the document breaks the shape"),
        "{message}"
    );
    assert!(
        message.contains("`/properties/gone` is removed"),
        "{message}"
    );
}

#[test]
fn a_break_fails_and_the_entry_that_it_prints_admits_it() {
    let package = Package::frozen("released-break");
    package.edit(COPIES[0], limit);
    package.edit(&format!("full/{}", COPIES[0]), limit);

    let message = package.run(false).unwrap();

    assert!(
        message.contains(
            "`/$defs/Book/properties/pages/maximum` is removed\n  \
             `/$defs/Book/properties/pages/maximum` is removed in the full form\n"
        ),
        "{message}"
    );
    assert!(
        message.contains("publish the new one as `shelf/books-list/v2`"),
        "{message}"
    );
    let entry = &message[message.find("\n{").unwrap()..];
    let mut entry: Value = serde_json::from_str(entry).unwrap();
    assert_eq!(entry["changes"], without_limit());
    assert_eq!(entry["full_changes"], without_limit());

    package.agree(&json!({ "breaks": [entry] }));
    let message = package.run(false).unwrap();
    assert!(
        message.contains("has no date such as 2026-12-23"),
        "{message}"
    );
    assert!(message.contains("has no reason in one line"), "{message}");

    entry["date"] = "2026-12-23".into();
    entry["reason"] = "No reader used the limit.".into();
    package.agree(&json!({ "breaks": [entry] }));
    assert_eq!(package.run(false), None);
}

#[test]
fn a_freeze_with_an_agreed_break_writes_the_new_shape_and_deletes_the_entry() {
    let package = Package::frozen("released-freeze-break");
    let current = package.files();
    package.edit(COPIES[0], limit);
    package.agree(&agreed(&without_limit(), &json!([])));

    assert_eq!(package.run(true), None);

    assert_eq!(package.files(), current);
}

#[test]
fn a_freeze_writes_nothing_while_a_break_is_not_listed() {
    let package = Package::frozen("released-refused");
    package.edit(COPIES[0], limit);
    let before = package.files();

    assert!(package.run(true).is_some());

    assert_eq!(package.files(), before);
}

#[test]
fn an_overwrite_of_the_golden_files_leaves_the_frozen_copies_alone() {
    let package = Package::frozen("released-overwrite");
    package.edit(COPIES[0], limit);
    let before = package.files();
    let goldens = package.0.create_dir("golden").unwrap();

    crate::schemas::check(
        &shelf(),
        &TOOL,
        &goldens,
        &Assert::new().action(Action::Overwrite),
    );

    assert_eq!(package.files(), before);
    assert!(package.run(false).is_some());
}

#[test]
fn an_edit_that_does_not_apply_and_one_that_nothing_needs_each_fail() {
    let package = Package::frozen("released-stale");
    let path = format!("{PAGES}/format");
    package.agree(&agreed(
        &json!([
            { "op": "remove", "path": "/$defs/Gone" },
            { "op": "add", "path": "/$defs/Unused", "value": { "type": "string" } },
        ]),
        &json!([{ "op": "replace", "path": path, "value": "uint32" }]),
    ));

    let message = package.run(false).unwrap();

    for problem in [
        "has an edit, `remove /$defs/Gone`, that does not apply to the frozen copy of the document",
        "has an edit, `add /$defs/Unused`, that the document passes without, so remove it",
        "has an edit, `replace /$defs/Book/properties/pages/format`, that the full form of the document passes without",
    ] {
        assert!(message.contains(problem), "{message}");
    }
    assert!(!message.contains("breaks the shape"), "{message}");
}

#[test]
fn an_edit_that_nothing_needs_fails_beside_a_break_that_is_not_listed() {
    let package = Package::frozen("released-stale-beside");
    package.edit(COPIES[0], limit);
    package.agree(&agreed(
        &json!([{ "op": "add", "path": "/$defs/Unused", "value": {} }]),
        &json!([]),
    ));

    let message = package.run(false).unwrap();

    assert!(message.contains("passes without"), "{message}");
    assert!(message.contains("breaks the shape"), "{message}");
}

#[test]
fn an_entry_admits_its_edits_and_no_other_difference() {
    let package = Package::frozen("released-other");
    package.edit(COPIES[0], |schema| {
        limit(schema);
        schema["$defs"]["Book"]["properties"]["id"]["maximum"] = 7.into();
    });
    package.agree(&agreed(&without_limit(), &json!([])));

    let message = package.run(false).unwrap();

    assert!(
        message.contains("`/$defs/Book/properties/id/maximum` is removed"),
        "{message}"
    );
    assert!(
        !message.contains("`/$defs/Book/properties/pages/maximum`"),
        "{message}"
    );
}

#[test]
fn an_entry_names_released_documents_and_changes_something() {
    let package = Package::frozen("released-entry");
    package.agree(&json!({
        "unreleased": ["shelf/config/v1", "shelf/gone/v1"],
        "breaks": [
            { "date": "2026-12-23", "documents": ["shelf/gone/v1"], "reason": "A reason.",
              "changes": [{ "op": "remove", "path": "/type" }] },
            { "date": "23-12-2026", "documents": [], "reason": " " },
        ],
    }));

    let message = package.run(false).unwrap();

    for problem in [
        "lists shelf/config/v1, which has a frozen copy, so remove it",
        "lists shelf/gone/v1, which the tool does not print, so remove it",
        "names shelf/gone/v1, which is not a released document that the tool prints",
        "has no date such as 2026-12-23",
        "has no reason in one line",
        "names no document",
        "changes nothing",
    ] {
        assert!(message.contains(problem), "{message}");
    }
}

#[test]
fn an_ignore_file_with_an_unknown_key_fails() {
    for agreed in [
        json!({ "unreleased": [], "note": "" }),
        json!({ "breaks": [{ "date": "", "documents": [], "reason": "", "ticket": 1 }] }),
        json!({ "breaks": [{ "date": "", "documents": [], "reason": "",
            "changes": [{ "op": "move", "path": "/a", "from": "/b" }] }] }),
        json!({ "breaks": [{ "date": "", "documents": [], "reason": "",
            "changes": [{ "op": "remove", "path": "/a", "value": 1 }] }] }),
    ] {
        let package = Package::frozen("released-unknown");
        package.agree(&agreed);
        let message = package.run(false).unwrap();
        assert!(message.contains("breaks.json` cannot be read"), "{message}");
    }
}

#[test]
fn a_file_format_that_refuses_unknown_keys_fails_with_a_new_key() {
    let package = Package::frozen("released-closed");
    assert_eq!(
        package.copy(COPIES[1])["$defs"]["Config"]["additionalProperties"],
        Value::Bool(false)
    );
    package.edit(COPIES[1], |schema| {
        let config = schema["$defs"]["Config"].as_object_mut().unwrap();
        config["properties"].as_object_mut().unwrap().remove("days");
        config.remove("required");
    });

    let message = package.run(false).unwrap();

    assert!(
        message.contains("shelf/config/v1: the document breaks the shape"),
        "{message}"
    );
    assert!(
        message.contains("`/$defs/Config/properties/days` is added"),
        "{message}"
    );
}

#[test]
fn a_new_field_that_only_the_full_form_requires_passes() {
    let package = Package::frozen("released-full-field");
    for name in [COPIES[0].to_owned(), format!("full/{}", COPIES[0])] {
        package.edit(&name, |schema| {
            let book = &mut schema["$defs"]["Book"];
            book["properties"].as_object_mut().unwrap().remove("pages");
            book["required"] = json!(["id"]);
        });
    }

    assert_eq!(package.run(false), None);
}

#[test]
fn a_document_without_a_full_form_now_is_compared_with_the_frozen_full_copy() {
    // The configuration file has one form, which requires `days`.
    let package = Package::frozen("released-lost-full");
    let copy = package.copy(COPIES[1]);
    let full = format!("released/full/{}", COPIES[1]);
    package.0.write(&full, &copy.to_string());
    assert_eq!(package.run(false), None);

    package.edit(&format!("full/{}", COPIES[1]), |schema| {
        let config = &mut schema["$defs"]["Config"];
        config["properties"]["gone"] = json!({ "type": "string" });
    });
    let message = package.run(false).unwrap();
    assert!(
        message.contains("`/$defs/Config/properties/gone` is removed in the full form"),
        "{message}"
    );

    package.0.write(&full, &copy.to_string());
    assert_eq!(package.run(true), None);
    assert!(!package.path(&full).exists());
}

#[test]
fn a_full_form_without_a_frozen_copy_is_not_compared_and_takes_no_edit() {
    let package = Package::frozen("released-new-full");
    let full = package.path("released").join("full");
    remove(&full.join(COPIES[0]));
    assert_eq!(package.run(false), None);

    package.agree(&agreed(&json!([]), &without_limit()));
    let message = package.run(false).unwrap();
    assert!(
        message.contains("does not apply to the frozen copy of the full form of the document"),
        "{message}"
    );
}

#[test]
fn a_frozen_copy_that_is_no_json_fails_and_names_the_file() {
    let package = Package::frozen("released-broken");
    package.0.write(&format!("released/{}", COPIES[0]), "{");

    let message = package.run(false).unwrap();

    assert!(
        message.contains("shelf-books-list-v1.json` cannot be read"),
        "{message}"
    );
}

#[test]
fn the_frozen_copy_of_a_removed_document_stays() {
    let package = Package::frozen("released-removed");
    package.0.write("released/shelf-gone-v1.json", "{}\n");
    let before = package.files();

    assert_eq!(package.run(false), None);
    assert_eq!(package.run(true), None);

    assert_eq!(package.files(), before);
}

/// Deletes `file`.
#[expect(
    clippy::disallowed_methods,
    reason = "the test deletes a frozen copy in its own temporary directory"
)]
fn remove(file: &Path) {
    fs::remove_file(file).unwrap();
}
