//! Tests that the default text of `schemas list` ends at its last row or at
//! its count line, and that the other views keep its `Next:` step.

use std::ffi::OsString;

use super::{TOOL, args, tree};
use crate::schemas::{SCHEMAS_LIST, SchemasList, list};
use crate::view::{Selection, Table, View};
use crate::{Run, Sink, finish_to};

/// The `Next:` step that `schemas list` prints after its rows outside its
/// default text.
const NEXT: &str = "Next: Print the JSON Schema of each document.\n  shelf schemas show <ID>...\n";

/// Runs `shelf schemas list` followed by `words` in `view`, and returns
/// what it printed on standard output and on standard error.
fn run(words: &[&str], view: View) -> (String, String) {
    let typed = ["schemas", "list"].iter().chain(words).map(OsString::from);
    let mut output = Run::parsed(view, tree(), typed.collect(), false, false, &TOOL);
    let result = list(&mut output, &TOOL, &args::<SchemasList>("list", words));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = finish_to(
        &mut Sink::new(&mut out, &mut err),
        output,
        SCHEMAS_LIST,
        result,
    );
    assert_eq!(code, 0);
    (
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn the_default_text_ends_at_its_last_row_without_the_next_step() {
    let (out, err) = run(&[], View::Text(Table::Compact));

    assert_eq!(out.lines().count(), 5, "{out}");
    assert_eq!(err, "");
}

#[test]
fn a_typed_limit_ends_its_rows_at_the_count_line_and_keeps_the_next_step() {
    let (_, err) = run(&["--limit", "1"], View::Text(Table::Compact));

    assert_eq!(
        err,
        format!("1 of 5 schemas; `shelf schemas list --all` prints every one\n{NEXT}")
    );
}

#[test]
fn all_keeps_the_next_step_after_the_rows() {
    let (_, err) = run(&["--all"], View::Text(Table::Compact));

    assert_eq!(err, NEXT);
}

#[test]
fn long_keeps_the_next_step_after_the_rows() {
    let (_, err) = run(&[], View::Text(Table::Long));

    assert_eq!(err, NEXT);
}

#[test]
fn fields_keeps_the_next_step_after_the_rows() {
    let (_, err) = run(&[], View::Text(Table::Named(vec!["id".to_owned()])));

    assert_eq!(err, NEXT);
}

#[test]
fn json_keeps_the_next_step_in_its_document() {
    let (out, _) = run(&[], View::Json(Selection::Columns));

    assert!(
        out.contains(r#""next":[{"text":"Print the JSON Schema of each document.""#),
        "{out}"
    );
}
