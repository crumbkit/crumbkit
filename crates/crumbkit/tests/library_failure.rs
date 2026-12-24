//! A library's failure, derived through crumbkit-codes with no crumbkit
//! dependency, forwarded by a tool's failure and printed by `finish_to`
//! (ADR-0284).

use std::fmt;

use clap::{Parser, Subcommand};
use crumbkit::{Document, Failure as _, Row, Sink, Tool, ViewFlags};
use schemars::JsonSchema;
use serde::Serialize;

/// A stand-in for a library crate that depends on crumbkit-codes alone.
mod store {
    use std::fmt;

    use crumbkit_codes::{Call, Code, Failure};

    /// The code of [`StoreError::NotFound`].
    pub(crate) const NOT_FOUND: Code<'static> = Code::from_spelling("tool::store::not_found");

    /// The library's failure, whose derive names crumbkit-codes.
    #[derive(Debug, Failure)]
    #[failure(crate = ::crumbkit_codes)]
    pub(crate) enum StoreError {
        #[failure(
            code = NOT_FOUND,
            recovery = crumbkit_codes::Recovery::Run(Call::new(&["books", "list"])),
            field(book = *id),
        )]
        NotFound { id: u32 },
    }

    impl fmt::Display for StoreError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("the store has no such book")
        }
    }

    impl std::error::Error for StoreError {}
}

/// The tool's failure, which forwards to the library's.
#[derive(Debug, crumbkit_derive::Failure)]
enum ToolError {
    #[failure(forward)]
    Store(store::StoreError),
}

impl fmt::Display for ToolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(error) => fmt::Display::fmt(error, f),
        }
    }
}

impl std::error::Error for ToolError {}

/// The tool's command line.
#[derive(Parser)]
#[command(name = "tool")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    #[command(flatten)]
    view: ViewFlags,
}

/// The commands of [`Cli`].
#[derive(Subcommand)]
enum Commands {
    /// The books.
    Books {
        #[command(subcommand)]
        command: BooksCommands,
    },
}

/// The commands under `books`.
#[derive(Subcommand)]
enum BooksCommands {
    /// Lists the books.
    List,
    /// Shows a book.
    Show {
        /// The id of the book.
        id: u32,
    },
}

/// A row of the book that `books show` prints.
#[derive(Serialize, JsonSchema)]
struct Book {
    /// The book's id.
    id: u32,
}

impl Row for Book {
    const COLUMNS: &'static [&'static str] = &["id"];
}

/// The document of `books show`.
const BOOK: Document<Vec<Book>> = Document::new("tool", "book", 1, "The book.");

/// Returns what `tool books show 7` with `flags` prints on standard output
/// and standard error when the library has no book 7, or `None` when the
/// line does not parse or the output is not UTF-8.
fn failed(flags: &[&str]) -> Option<(String, String)> {
    let args = ["tool", "books", "show", "7"].iter().chain(flags);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let mut sink = Sink::new(&mut out, &mut err);
    let (_, run) = crumbkit::parse_to::<Cli>(&mut sink, &Tool::new(), args).ok()?;
    let error = ToolError::Store(store::StoreError::NotFound { id: 7 });
    crumbkit::finish_to(&mut sink, run, BOOK, Err::<Vec<Book>, _>(error));
    Some((String::from_utf8(out).ok()?, String::from_utf8(err).ok()?))
}

#[test]
fn a_tool_prints_the_code_and_the_rendered_call_of_a_library_failure_it_forwards() {
    let (_, err) = failed(&[]).unwrap();

    assert!(err.contains("the store has no such book"), "{err}");
    assert!(err.contains("run `tool books list`"), "{err}");
    assert!(err.contains("tool::store::not_found"), "{err}");
}

#[test]
fn a_library_failure_keeps_its_fields_in_the_tools_json() {
    let (out, _) = failed(&["--json"]).unwrap();

    assert!(out.contains(r#""book":7"#), "{out}");
    assert!(out.contains(r#""code":"tool::store::not_found""#), "{out}");
}

#[test]
fn the_tools_codes_leave_out_the_library_codes_that_the_librarys_own_list_holds() {
    assert_eq!(ToolError::CODES, &[] as &[crumbkit::Code<'static>]);
    assert_eq!(store::StoreError::CODES, &[store::NOT_FOUND]);
    let error = ToolError::Store(store::StoreError::NotFound { id: 7 });
    assert_eq!(error.code(), store::NOT_FOUND);
}
