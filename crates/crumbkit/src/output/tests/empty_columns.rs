//! Tests for the columns that the text table leaves out because they are
//! empty in every shown row.

use std::collections::BTreeMap;
use std::process::ExitCode;

use clap::CommandFactory as _;
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

use super::{Cli, built_with, finish_output, finish_with};
use crate::tool::Output;
use crate::{Document, Listing, Problem, Row, Tool};

/// A row with a state that only some books have, a long `series` column
/// that the row leaves out when it has none, and a problem field.
#[derive(Serialize, JsonSchema)]
struct Book {
    /// The book's title.
    title: String,
    /// Who holds the book, or nothing when it is on the shelf.
    state: Option<&'static str>,
    /// The series that the book belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    series: Option<&'static str>,
    /// What is wrong with the book, or nothing.
    problem: Option<&'static str>,
}

impl Row for Book {
    const COLUMNS: &'static [&'static str] = &["title", "state", "problem"];
    const LONG_COLUMNS: &'static [&'static str] = &["series"];
    const PROBLEM: Option<Problem<Self>> = Some(Problem::field("problem"));
}

const BOOKS: Document<Vec<Book>> = Document::new("shelf", "books", 1, "The test rows.");
const BOOK_LISTING: Document<Listing<Book>> =
    Document::new("shelf", "book-listing", 1, "The test rows.");

/// Returns a book on the shelf titled `title`, with no series and no
/// problem.
fn book(title: &str) -> Book {
    Book {
        title: title.to_owned(),
        state: None,
        series: None,
        problem: None,
    }
}

#[test]
fn text_leaves_out_a_column_that_is_null_in_every_row_and_the_problem_column_when_no_row_reports_one()
 {
    let finished = finish_with(&[], BOOKS, vec![book("Emma"), book("Persuasion")]);

    assert_eq!(finished.code, ExitCode::SUCCESS);
    assert_eq!(finished.out, "TITLE\nEmma\nPersuasion\n");
}

#[test]
fn text_keeps_a_column_that_one_row_fills_and_prints_a_dash_in_the_others() {
    let lent = Book {
        state: Some("lent"),
        ..book("Persuasion")
    };

    let finished = finish_with(&[], BOOKS, vec![book("Emma"), lent]);

    assert_eq!(
        finished.out,
        "TITLE       STATE\nEmma        -\nPersuasion  lent\n"
    );
}

#[test]
fn text_keeps_the_problem_column_when_a_row_reports_a_problem() {
    let torn = Book {
        problem: Some("torn"),
        ..book("Emma")
    };

    let finished = finish_with(&[], BOOKS, vec![torn, book("Persuasion")]);

    assert_eq!(finished.code, ExitCode::FAILURE);
    assert_eq!(
        finished.out,
        "TITLE       PROBLEM\nEmma        torn\nPersuasion  -\n"
    );
}

#[test]
fn long_leaves_out_a_long_column_that_every_row_is_missing() {
    let finished = finish_with(&["--long"], BOOKS, vec![book("Emma")]);

    assert_eq!(finished.out, "TITLE\nEmma\n");
}

#[test]
fn long_keeps_a_long_column_that_one_row_fills() {
    let sequel = Book {
        series: Some("Barsetshire"),
        ..book("Barchester Towers")
    };

    let finished = finish_with(&["--long"], BOOKS, vec![book("Emma"), sequel]);

    assert_eq!(
        finished.out,
        "TITLE              SERIES\nEmma               -\nBarchester Towers  Barsetshire\n"
    );
}

#[test]
fn fields_prints_a_named_column_that_is_null_in_every_row() {
    let finished = finish_with(&["--fields", "title,state"], BOOKS, vec![book("Emma")]);

    assert_eq!(finished.out, "TITLE  STATE\nEmma   -\n");
}

#[test]
fn json_keeps_a_column_that_is_null_in_every_row() {
    let finished = finish_with(&["--json"], BOOKS, vec![book("Emma")]);

    let document: Value = serde_json::from_str(&finished.out).unwrap();
    assert_eq!(document["data"][0]["state"], Value::Null);
    assert_eq!(document["data"][0]["problem"], Value::Null);
}

#[test]
fn a_listing_cut_by_the_budget_leaves_out_a_column_that_only_a_row_left_unshown_fills() {
    let mut rows: Vec<Book> = (0..40).map(|n| book(&"a".repeat(n + 60))).collect();
    rows.push(Book {
        state: Some("lent"),
        ..book("last")
    });
    let args = ["tool", "list"];
    let tool = Tool::new().output(Output::new().budget(1024, "the tests print little"));
    let output = built_with(Cli::command(), &tool, &args);

    let finished = finish_output(output, BOOK_LISTING, Listing::new(rows, 41));

    assert!(finished.out.starts_with("TITLE\na"), "{}", finished.out);
    assert!(!finished.out.contains("lent"), "{}", finished.out);
    assert!(finished.out.len() <= 1024, "{}", finished.out.len());
    assert!(finished.err.starts_with("Showing "), "{}", finished.err);
}

/// A workspace whose fields can each hold nothing in their own way.
#[derive(Clone, Default, Serialize, JsonSchema)]
struct Workspace {
    /// The workspace's name.
    name: &'static str,
    /// The branch, or an empty text when it has the workspace's name.
    branch: &'static str,
    /// The repositories that were cloned.
    cloned: Vec<&'static str>,
    /// The port of each unit.
    ports: BTreeMap<&'static str, u16>,
    /// Whether the workspace is archived.
    archived: bool,
    /// How many units run.
    running: u32,
}

impl Row for Workspace {
    const COLUMNS: &'static [&'static str] =
        &["name", "branch", "cloned", "ports", "archived", "running"];
}

const WORKSPACES: Document<Vec<Workspace>> =
    Document::new("tool", "workspaces", 1, "The test rows.");

/// Returns the workspace `name` with every other field empty.
fn workspace(name: &'static str) -> Workspace {
    Workspace {
        name,
        ..Workspace::default()
    }
}

#[test]
fn text_leaves_out_a_column_of_empty_texts_lists_or_maps_and_keeps_false_and_0() {
    let finished = finish_with(&[], WORKSPACES, vec![workspace("api"), workspace("web")]);

    assert_eq!(
        finished.out,
        "NAME  ARCHIVED  RUNNING\napi   false     0\nweb   false     0\n"
    );
}

#[test]
fn text_keeps_a_column_that_holds_one_text_list_or_map_and_prints_a_blank_or_a_dash_for_the_empty_ones()
 {
    let filled = Workspace {
        branch: "fix",
        cloned: vec!["app"],
        ports: BTreeMap::from([("http", 4000)]),
        ..workspace("web")
    };

    let finished = finish_with(&[], WORKSPACES, vec![workspace("api"), filled]);

    assert_eq!(
        finished.out,
        "NAME  BRANCH  CLONED  PORTS          ARCHIVED  RUNNING\n\
         api           -       -              false     0\n\
         web   fix     app     {\"http\":4000}  false     0\n"
    );
}

#[test]
fn fields_prints_a_named_column_that_is_empty_in_every_row_and_json_holds_it() {
    let named = finish_with(
        &["--fields", "name,cloned"],
        WORKSPACES,
        vec![workspace("api")],
    );
    let json = finish_with(&["--json"], WORKSPACES, vec![workspace("api")]);

    assert_eq!(named.out, "NAME  CLONED\napi   -\n");
    let document: Value = serde_json::from_str(&json.out).unwrap();
    assert_eq!(document["data"][0]["branch"], "");
    assert_eq!(document["data"][0]["cloned"], serde_json::json!([]));
    assert_eq!(document["data"][0]["ports"], serde_json::json!({}));
}
