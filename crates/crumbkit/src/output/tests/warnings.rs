//! Tests for the exit code and the note of a result whose rows report a
//! warning, as `Row::WARNING` decides (ADR-0245).

use std::process::ExitCode;

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Value, json};

use super::{Failing, finish_with};
use crate::{Batch, Document, Error, Listing, Problem, Row, Run, Sink, Warning, finish_to};

const CHECKS: Document<Listing<Check>> = Document::new("lint", "checks", 1, "The test rows.");
const ONLY_WARNED: Document<Listing<Check>> =
    Document::new("lint", "checks", 1, "The test rows.").only_problems();

/// A row whose `problem` field marks a problem and whose `warning` field
/// marks a warning when each holds a value.
#[derive(Serialize, JsonSchema)]
struct Check {
    /// The name of the check.
    name: String,
    /// What is wrong, or nothing when the check passes.
    problem: Value,
    /// What deserves attention, or nothing.
    warning: Value,
}

impl Row for Check {
    const COLUMNS: &'static [&'static str] = &["name", "problem", "warning"];
    const PROBLEM: Option<Problem<Self>> = Some(Problem::field("problem"));
    const WARNING: Option<Warning<Self>> = Some(Warning::field("warning"));

    fn in_default_text(&self) -> bool {
        false
    }
}

/// Returns a check with `problem` and `warning`.
fn check(name: &str, problem: Value, warning: Value) -> Check {
    Check {
        name: name.to_owned(),
        problem,
        warning,
    }
}

/// Returns a check that passes.
fn passing(name: &str) -> Check {
    check(name, json!(""), json!(""))
}

/// Returns a check that reports a warning.
fn warned(name: &str) -> Check {
    check(name, json!(""), json!("the lock file is old"))
}

/// Returns a check that reports a problem.
fn broken(name: &str) -> Check {
    check(name, json!("the target is missing"), json!(""))
}

#[test]
fn a_listing_whose_rows_report_only_warnings_exits_with_0_and_notes_their_count() {
    let rows = vec![warned("one"), warned("two"), passing("three")];

    let finished = finish_with(&[], CHECKS, Listing::new(rows, 3).described("checks"));

    assert_eq!(finished.code, ExitCode::SUCCESS);
    assert_eq!(finished.err, "note: 2 of the checks report a warning.\n");
}

#[test]
fn the_note_of_one_warning_row_without_a_description_names_rows() {
    let finished = finish_with(&[], CHECKS, Listing::new(vec![warned("one")], 1));

    assert_eq!(finished.err, "note: 1 of the rows reports a warning.\n");
}

#[test]
fn a_row_that_reports_a_problem_and_a_warning_counts_only_as_a_problem() {
    let both = check("one", json!("missing"), json!("old"));

    let finished = finish_with(&[], CHECKS, Listing::new(vec![both], 1).described("checks"));

    assert_eq!(finished.code, ExitCode::FAILURE);
    assert_eq!(
        finished.err,
        "note: 1 of the checks reports a problem, so the command exits with 1.\n"
    );
}

#[test]
fn the_warning_note_follows_the_problem_note_and_precedes_the_tools_note() {
    let rows = vec![warned("one"), broken("two")];
    let listing = Listing::new(rows, 2)
        .described("checks")
        .note("note: from the tests");

    let finished = finish_with(&[], CHECKS, listing);

    assert_eq!(finished.code, ExitCode::FAILURE);
    assert_eq!(
        finished.err,
        "note: 1 of the checks reports a problem, so the command exits with 1.\n\
         note: 1 of the checks reports a warning.\n\
         note: from the tests\n"
    );
}

#[test]
fn a_run_with_a_failure_prints_no_warning_note() {
    const CHECK_BATCH: Document<Batch<Check, Error>> =
        Document::new("lint", "checks-batch", 1, "The test checks.");
    let mut batch = Batch::new(&["a", "b"]);
    batch.extend([Ok(warned("a")), Err(Error::unclassified("no check b"))]);

    let finished = finish_with(&[], CHECK_BATCH, batch);

    assert!(finished.err.contains("no check b"), "{}", finished.err);
    assert!(!finished.err.contains("warning"), "{}", finished.err);
}

#[test]
fn the_default_text_lists_a_warning_row_that_in_default_text_leaves_out() {
    let rows = vec![passing("quiet"), warned("loud")];

    let finished = finish_with(&[], CHECKS, Listing::new(rows, 2));

    assert!(finished.out.contains("loud"), "{}", finished.out);
    assert!(!finished.out.contains("quiet"), "{}", finished.out);
}

#[test]
fn an_only_problems_listing_lists_its_warning_rows() {
    let rows = vec![broken("bad"), warned("worn"), passing("fine")];

    let finished = finish_with(&[], ONLY_WARNED, Listing::new(rows, 3));

    assert!(finished.out.contains("bad"), "{}", finished.out);
    assert!(finished.out.contains("worn"), "{}", finished.out);
    assert!(!finished.out.contains("fine"), "{}", finished.out);
}

#[test]
fn a_listing_cut_by_its_limit_counts_the_warnings_of_the_rows_it_cut() {
    let rows = vec![passing("one"), warned("two"), warned("three")];
    let listing = Listing::from_all(rows, Some(1)).described("checks");

    let finished = finish_with(&[], CHECKS, listing);

    assert_eq!(finished.code, ExitCode::SUCCESS);
    assert_eq!(
        finished.err,
        "1 of 3 checks; `tool list --all` prints every one\n\
         note: 2 of the checks report a warning.\n"
    );
}

#[test]
fn the_warning_note_of_a_listing_that_holds_one_page_of_more_rows_counts_only_the_rows_fetched() {
    // The tool read one page of a source that holds more rows, so crumbkit
    // cannot read the warnings of the rows after it.
    let listing = Listing::uncounted(vec![warned("one")], true).described("checks");

    let finished = finish_with(&[], CHECKS, listing);

    assert_eq!(finished.code, ExitCode::SUCCESS);
    assert!(
        finished
            .err
            .ends_with("note: 1 of the checks fetched reports a warning.\n"),
        "{}",
        finished.err
    );
}

#[test]
fn a_listing_whose_rows_report_only_warnings_exits_with_0_after_the_reader_closed_the_pipe() {
    let mut err = Vec::new();
    let mut sink = Sink::new(Failing(std::io::ErrorKind::BrokenPipe), &mut err);
    let result: Result<_, Error> = Ok(Listing::new(vec![warned("one")], 1));

    let code = finish_to(
        &mut sink,
        Run::of(clap::Command::new("tool")),
        CHECKS,
        result,
    );

    assert_eq!(code, 0);
}

#[test]
fn warnings_add_no_key_to_the_json_document() {
    let finished = finish_with(&["--json"], CHECKS, Listing::new(vec![warned("one")], 1));

    assert_eq!(finished.code, ExitCode::SUCCESS);
    assert_eq!(
        finished.out,
        concat!(
            r#"{"schema":"lint/checks/v1","data":[{"name":"one","problem":"","warning":"the lock file is old"}],"#,
            r#""total":1,"truncated":false}"#,
            "\n"
        )
    );
    assert_eq!(finished.err, "");
}
