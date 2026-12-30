//! Tests for the columns that only the text table shows, which
//! `Row::TEXT_COLUMNS` names (ADR-0313).

use std::process::ExitCode;

use schemars::JsonSchema;
use serde::Serialize;

use super::finish_with;
use crate::{Document, Row};

/// A process whose text shows its name, state and address, and whose JSON
/// holds its name, state and process id.
#[derive(Clone, Copy, Serialize, JsonSchema)]
struct Process {
    /// The process's name.
    name: &'static str,
    /// The process's state.
    state: &'static str,
    /// The process id.
    pid: u32,
    /// The address that the process listens on.
    address: &'static str,
    /// The command that started the process.
    command: &'static str,
}

impl Row for Process {
    const COLUMNS: &'static [&'static str] = &["name", "state", "pid"];
    const LONG_COLUMNS: &'static [&'static str] = &["command"];
    const TEXT_COLUMNS: &'static [&'static str] = &["name", "address", "state"];
}

/// The same process in a row type that names no text columns.
#[derive(Serialize, JsonSchema)]
struct Plain {
    #[serde(flatten)]
    process: Process,
}

impl Row for Plain {
    const COLUMNS: &'static [&'static str] = Process::COLUMNS;
    const LONG_COLUMNS: &'static [&'static str] = Process::LONG_COLUMNS;
}

/// A row type with text columns and no long columns.
#[derive(Serialize, JsonSchema)]
struct Entry {
    /// The entry's subject.
    subject: &'static str,
    /// The entry's hash.
    hash: &'static str,
}

impl Row for Entry {
    const COLUMNS: &'static [&'static str] = &["subject", "hash"];
    const TEXT_COLUMNS: &'static [&'static str] = &["subject"];
}

const PROCESSES: Document<Vec<Process>> = Document::new("tool", "processes", 1, "The test rows.");
const PLAIN: Document<Vec<Plain>> = Document::new("tool", "processes", 1, "The test rows.");
const ENTRIES: Document<Vec<Entry>> = Document::new("tool", "entries", 1, "The test rows.");

const API: Process = Process {
    name: "api",
    state: "running",
    pid: 41,
    address: "127.0.0.1:4000",
    command: "cargo run",
};

#[test]
fn the_default_text_prints_the_text_columns_in_their_order_and_no_other_column() {
    let finished = finish_with(&[], PROCESSES, vec![API]);

    assert_eq!(finished.code, ExitCode::SUCCESS);
    assert_eq!(
        finished.out,
        "NAME  ADDRESS         STATE\napi   127.0.0.1:4000  running\n"
    );
}

#[test]
fn long_text_prints_the_text_columns_then_the_other_columns_then_the_long_ones() {
    let finished = finish_with(&["--long"], PROCESSES, vec![API]);

    assert_eq!(
        finished.out,
        "NAME  ADDRESS         STATE    PID  COMMAND\n\
         api   127.0.0.1:4000  running  41   cargo run\n"
    );
}

#[test]
fn every_json_view_prints_the_same_bytes_with_and_without_text_columns() {
    let views: [&[&str]; 4] = [
        &["--json"],
        &["--json", "--long"],
        &["--json", "--full"],
        &["--json", "--fields", "address,pid"],
    ];
    for flags in views {
        let with = finish_with(flags, PROCESSES, vec![API]);
        let without = finish_with(flags, PLAIN, vec![Plain { process: API }]);
        assert!(with.out.contains("41"), "{flags:?}: {}", with.out);
        assert_eq!(with.out, without.out, "{flags:?}");
        assert_eq!(with.err, without.err, "{flags:?}");
    }
}

#[test]
fn json_without_full_holds_no_field_that_only_the_text_columns_name() {
    let finished = finish_with(&["--json", "--long"], PROCESSES, vec![API]);

    assert!(!finished.out.contains("address"), "{}", finished.out);
}

#[test]
fn the_schema_of_the_document_is_the_same_with_and_without_text_columns() {
    let with = crate::schemas::document_schema(PROCESSES).to_value();
    let without = crate::schemas::document_schema(PLAIN).to_value();

    assert_eq!(required(&with), required(&without));
    assert_eq!(required(&with).len(), 3);
}

/// Returns the names that the schema `document` requires of each row.
fn required(document: &serde_json::Value) -> Vec<&str> {
    let row = document
        .pointer("/properties/data/items")
        .unwrap_or_else(|| panic!("{document}"));
    let target = row
        .get("$ref")
        .and_then(serde_json::Value::as_str)
        .and_then(|reference| document.pointer(reference.trim_start_matches('#')))
        .unwrap_or(row);
    target["required"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect()
}

#[test]
fn fields_prints_the_named_fields_whatever_the_text_columns_are() {
    let finished = finish_with(&["--fields", "pid,name"], PROCESSES, vec![API]);

    assert_eq!(finished.out, "PID  NAME\n41   api\n");
}

#[test]
fn a_row_type_with_text_columns_and_no_long_columns_accepts_long_and_prints_the_others() {
    let entry = || {
        vec![Entry {
            subject: "Add a shelf",
            hash: "cae9cdde",
        }]
    };

    let short = finish_with(&[], ENTRIES, entry());
    let long = finish_with(&["--long"], ENTRIES, entry());

    assert_eq!(short.out, "SUBJECT\nAdd a shelf\n");
    assert_eq!(long.code, ExitCode::SUCCESS, "{}", long.err);
    assert_eq!(long.out, "SUBJECT      HASH\nAdd a shelf  cae9cdde\n");
}
