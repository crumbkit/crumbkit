//! The recovery and twin checks of a tool whose failure forwards a library's
//! failure, which the library derives through crumbkit-codes alone
//! (ADR-0284).
//!
//! The tool's `CODES` leaves out the codes it forwards, so the tool's test
//! passes the library's `CODES` beside its own. crumbkit renders the
//! library's `Call` against the tool's command tree when the failure prints,
//! and the recovery check runs the rendered call. A library `Call` that names
//! a subcommand the tool lacks prints no step, and the check fails.
//!
//! The checks run a binary, so this test is its own binary: with
//! `LIBRARY_CODES_TOOL` set, it runs as the tool, and without it, it runs
//! the checks against itself. The test target has no harness, because the
//! standard harness reads the tool's words as test filters. Its `main`
//! answers the part of the standard harness's command line that cargo test
//! and cargo nextest use: `--list` prints each test as `<name>: test`, and
//! a name, with or without `--exact`, runs only the tests it selects.

use std::any::Any;
use std::fmt;
use std::panic::{self, AssertUnwindSafe};
use std::process::ExitCode;

use clap::{CommandFactory as _, Parser, Subcommand};
use crumbkit::{Code, Document, Row, Tool, ViewFlags};
use crumbkit_test::{
    Examples, Failing, Recoveries, Twin, Twins, Unprovoked, check_recoveries, check_twins,
};
use schemars::JsonSchema;
use serde::Serialize;

/// A stand-in for a library crate that depends on crumbkit-codes alone.
mod store {
    use std::fmt;

    use crumbkit_codes::{Call, Code, Failure, Recovery};

    /// The code of [`StoreError::NotFound`].
    pub(crate) const NOT_FOUND: Code<'static> = Code::from_spelling("tool::store::not_found");

    /// The code of [`StoreError::Misnamed`].
    pub(crate) const MISNAMED: Code<'static> = Code::from_spelling("tool::store::misnamed");

    /// The library's failure, whose derive names crumbkit-codes.
    #[derive(Debug, Failure)]
    #[failure(crate = ::crumbkit_codes)]
    pub(crate) enum StoreError {
        /// The store has no book with the id, and `tool books list` lists
        /// the ids it has.
        #[failure(code = NOT_FOUND, recovery = Recovery::Run(Call::new(&["books", "list"])))]
        NotFound,
        /// A failure whose recovery names `books lst`, a subcommand that the
        /// tool lacks.
        #[failure(code = MISNAMED, recovery = Recovery::Run(Call::new(&["books", "lst"])))]
        Misnamed,
    }

    impl fmt::Display for StoreError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("the store has no such book")
        }
    }

    impl std::error::Error for StoreError {}
}

/// The tool's failure, which forwards to the library's.
#[derive(Debug, crumbkit::Failure)]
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
    /// Shows a book: book 2 exists, book 7 does not, and book 8 fails with
    /// the misnamed recovery.
    Show {
        /// The id of the book.
        id: u32,
    },
}

/// A book.
#[derive(Serialize, JsonSchema)]
struct Book {
    /// The book's id.
    id: u32,
}

impl Row for Book {
    const COLUMNS: &'static [&'static str] = &["id"];
}

/// The document of `books list` and `books show`.
const BOOKS: Document<Vec<Book>> = Document::new("tool", "books", 1, "The books.");

/// The tool record.
const TOOL: Tool = Tool::new();

/// The variable that makes this binary run as the tool.
const AS_TOOL: &str = "LIBRARY_CODES_TOOL";

/// The library's codes, which the tool's test passes beside the tool's.
const BOTH: &[&[Code<'static>]] = &[ToolError::CODES, store::StoreError::CODES];

/// The start whose failure offers `tool books list`.
const SHOW_7: Failing<'_> = Failing::new(store::NOT_FOUND, &["books", "show", "7"]);

/// The start whose failure offers the misnamed `tool books lst`.
const SHOW_8: Failing<'_> = Failing::new(store::MISNAMED, &["books", "show", "8"]);

/// The twin of [`SHOW_7`], which shows a book that exists.
const TWIN_7: &[Twin<'_>] = &[Twin::new(SHOW_7, &["books", "show", "2"])];

/// The misnamed code, which the tests that start `books show 7` leave
/// unprovoked.
const MISNAMED_UNPROVOKED: &[Unprovoked<'_>] =
    &[Unprovoked::new(store::MISNAMED, "Another test starts it.")];

/// The code that the test that starts `books show 8` leaves unprovoked.
const NOT_FOUND_UNPROVOKED: &[Unprovoked<'_>] =
    &[Unprovoked::new(store::NOT_FOUND, "Another test starts it.")];

/// A test of the checks: its settings, and the directory for a golden file
/// that the test does not keep. It returns the problem it finds.
type Test = fn(Examples<'_>, &str) -> Result<(), String>;

/// The tests, by the names that `--list` prints.
const TESTS: [(&str, Test); 5] = [
    (
        "recoveries_run_a_library_call_that_the_tool_renders",
        recoveries_pass,
    ),
    (
        "recoveries_fail_a_library_call_that_names_a_missing_subcommand",
        recoveries_fail_on_a_misnamed_call,
    ),
    (
        "twins_refuse_a_library_code_with_the_library_list",
        twins_pass,
    ),
    (
        "twins_fail_a_library_code_without_the_library_list",
        twins_fail_without_the_library_list,
    ),
    (
        "recoveries_fail_a_library_start_without_the_library_list",
        recoveries_fail_without_the_library_list,
    ),
];

#[expect(
    clippy::disallowed_methods,
    reason = "this harness owns the variable that makes the binary run as the tool"
)]
#[expect(
    clippy::expect_used,
    clippy::print_stderr,
    clippy::print_stdout,
    reason = "this is a test's harness, which stops and prints as the standard harness does"
)]
fn main() -> ExitCode {
    if std::env::var_os(AS_TOOL).is_some() {
        return tool();
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().any(|arg| arg == name);
    if flag("--list") {
        // The standard harness ignores no test here, so a listing of the
        // ignored tests is empty.
        if !flag("--ignored") {
            for (name, _) in TESTS {
                println!("{name}: test");
            }
        }
        return ExitCode::SUCCESS;
    }
    // Every word that is not a flag is a filter, as in the standard harness.
    // This harness takes no flag with a value, so no filter is a flag's value.
    let filters: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|arg| !arg.starts_with('-'))
        .collect();
    let exact = flag("--exact");
    let selected = |name: &str| {
        filters.is_empty()
            || filters.iter().any(|filter| {
                if exact {
                    name == *filter
                } else {
                    name.contains(filter)
                }
            })
    };
    let binary = std::env::current_exe().expect("the test binary has a path");
    let binary = binary.to_str().expect("the test binary's path is UTF-8");
    let examples = Examples::new(binary, "tests/golden/library_codes").env(&[(AS_TOOL, "1")]);
    let mut failed = 0;
    for (name, test) in TESTS.into_iter().filter(|(name, _)| selected(name)) {
        // Each test has a scratch directory of its own, because nextest runs
        // the tests at once in separate processes.
        let scratch = format!("{}/library_codes/{name}", env!("CARGO_TARGET_TMPDIR"));
        match test(examples, &scratch) {
            Ok(()) => eprintln!("test {name} ... ok"),
            Err(problem) => {
                failed += 1;
                eprintln!("test {name} ... FAILED\n{problem}");
            }
        }
    }
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Runs as the tool: `books list` and `books show 2` print, `books show 7`
/// and `books show 8` fail with the library's failures.
fn tool() -> ExitCode {
    let (cli, run) = match crumbkit::parse::<Cli>(&TOOL) {
        Ok(parsed) => parsed,
        Err(stop) => return stop.exit_code(),
    };
    let Commands::Books { command } = cli.command;
    let result = match command {
        BooksCommands::List | BooksCommands::Show { id: 2 } => Ok(vec![Book { id: 2 }]),
        BooksCommands::Show { id: 8 } => Err(ToolError::Store(store::StoreError::Misnamed)),
        BooksCommands::Show { .. } => Err(ToolError::Store(store::StoreError::NotFound)),
    };
    crumbkit::finish(run, BOOKS, result)
}

/// Runs `check` and returns the message of its panic, or `None` when it
/// passed.
fn panic_of(check: impl FnOnce()) -> Option<String> {
    let hook = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));
    let result = panic::catch_unwind(AssertUnwindSafe(check));
    panic::set_hook(hook);
    result.err().map(|payload| message(&*payload))
}

/// Returns the text of a panic's payload.
fn message(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| {
            payload
                .downcast_ref::<&str>()
                .map(|text| (*text).to_owned())
        })
        .unwrap_or_default()
}

/// Returns an error naming `expected` when `check` passes, or when its panic
/// does not hold `expected`.
fn fails_with(check: impl FnOnce(), expected: &str) -> Result<(), String> {
    match panic_of(check) {
        None => Err(format!(
            "the check passed; expected a problem naming {expected}"
        )),
        Some(text) if text.contains(expected) => Ok(()),
        Some(text) => Err(format!("the problems do not name {expected}:\n{text}")),
    }
}

fn recoveries_pass(examples: Examples<'_>, _scratch: &str) -> Result<(), String> {
    let recoveries = Recoveries::lists(examples, BOTH)
        .starts(&[SHOW_7])
        .unprovoked(MISNAMED_UNPROVOKED);
    let golden = "tests/golden/library_codes";
    panic_of(|| check_recoveries(&Cli::command(), &TOOL, &recoveries, golden)).map_or(Ok(()), Err)
}

fn recoveries_fail_on_a_misnamed_call(examples: Examples<'_>, scratch: &str) -> Result<(), String> {
    let recoveries = Recoveries::lists(examples, BOTH)
        .starts(&[SHOW_8])
        .unprovoked(NOT_FOUND_UNPROVOKED);
    let check = || check_recoveries(&Cli::command(), &TOOL, &recoveries, scratch);
    fails_with(check, "'tool books' has no subcommand 'lst'")
}

fn twins_pass(examples: Examples<'_>, _scratch: &str) -> Result<(), String> {
    let twins = Twins::lists(examples, BOTH)
        .pairs(TWIN_7)
        .unprovoked(MISNAMED_UNPROVOKED);
    panic_of(|| check_twins(&Cli::command(), &TOOL, &twins)).map_or(Ok(()), Err)
}

fn twins_fail_without_the_library_list(
    examples: Examples<'_>,
    _scratch: &str,
) -> Result<(), String> {
    let twins = Twins::new(examples, ToolError::CODES).pairs(TWIN_7);
    let check = || check_twins(&Cli::command(), &TOOL, &twins);
    fails_with(
        check,
        "tool::store::not_found, which is not a declared code",
    )
}

fn recoveries_fail_without_the_library_list(
    examples: Examples<'_>,
    scratch: &str,
) -> Result<(), String> {
    let recoveries = Recoveries::new(examples, ToolError::CODES).starts(&[SHOW_7]);
    let check = || check_recoveries(&Cli::command(), &TOOL, &recoveries, scratch);
    fails_with(check, "tool::store::not_found")
}
