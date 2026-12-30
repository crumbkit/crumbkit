//! Tests for the tool record check of the columns that `Row::TEXT_COLUMNS`
//! names (ADR-0313).

use crumbkit::help::Help;
use crumbkit::{Document, Problem, Row, Tool, Warning};
use schemars::JsonSchema;
use serde::Serialize;

use super::{check_help, leaf, panic_message, shelf};

/// Writes a book row type that names `$text` as its text columns.
macro_rules! book {
    ($name:ident, $text:expr) => {
        /// A book.
        #[derive(Serialize, JsonSchema)]
        struct $name {
            /// The book's id.
            id: u32,
            /// The book's title.
            title: String,
            /// What is wrong with the book, or nothing.
            damage: Option<String>,
            /// What needs attention, or nothing.
            wear: Option<String>,
            shelf: String,
        }

        impl Row for $name {
            const COLUMNS: &'static [&'static str] = &["id", "damage", "wear"];
            const TEXT_COLUMNS: &'static [&'static str] = $text;
            const UNCUT_COLUMNS: &'static [&'static str] = &["title"];
            const PROBLEM: Option<Problem<Self>> = Some(Problem::field("damage"));
            const WARNING: Option<Warning<Self>> = Some(Warning::field("wear"));
        }
    };
}

book!(Good, &["title", "damage", "wear"]);
book!(Bad, &["title", "titel", "shelf"]);

/// Returns the tool record whose `books list` prints `document`.
macro_rules! tool {
    ($row:ty) => {
        Tool::new().help(Help::new().leaves(&[
            leaf(&["books", "list"]).document(Document::<Vec<$row>>::new(
                "shelf",
                "books-list",
                1,
                "The test rows.",
            )),
            leaf(&["books", "show"]),
            leaf(&["authors", "list"]),
        ]))
    };
}

#[test]
fn text_columns_that_are_documented_fields_and_hold_the_problem_and_warning_pass() {
    const TOOL: Tool = tool!(Good);

    check_help(&shelf(), &TOOL, &[]);
}

#[test]
fn text_columns_that_name_no_field_or_hide_the_problem_or_the_warning_fail() {
    const TOOL: Tool = tool!(Bad);

    assert_eq!(
        panic_message(|| check_help(&shelf(), &TOOL, &[])).unwrap(),
        "the command tree breaks crumbkit's help rules:\n\
         shelf books list: the row type's TEXT_COLUMNS names `titel`, which is not a field of the row type, so no row has a value for it and the table leaves it out\n\
         shelf books list: the row type's TEXT_COLUMNS names `shelf`, which has no description, because the field `shelf` of the row type has no doc comment\n\
         shelf books list: the problem column `damage` is not one of the row type's TEXT_COLUMNS, so the default text hides the problem that decides the exit\n\
         shelf books list: the warning column `wear` is not one of the row type's TEXT_COLUMNS, so the default text hides the warning that the note counts"
    );
}
