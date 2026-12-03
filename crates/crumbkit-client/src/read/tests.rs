//! What a tool printed reads by its schema and its exit code.

use serde::Deserialize;

use super::{Exit, ToolError, Unreadable, read, read_bare, read_failure};
use crate::{Batch, Data, List, SchemaId, Single, ToolId};

#[derive(Debug, PartialEq, Deserialize)]
struct Shown {
    id: u32,
}
impl Data for Shown {
    const SCHEMA: SchemaId = SchemaId::new("shelf", "books-show", 1);
    type Extras = Single;
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(transparent)]
struct Rows(Vec<Shown>);
impl Data for Rows {
    const SCHEMA: SchemaId = SchemaId::new("shelf", "books-rows", 1);
    type Extras = List;
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(transparent)]
struct Got(Vec<Shown>);
impl Data for Got {
    const SCHEMA: SchemaId = SchemaId::new("shelf", "books-get", 1);
    type Extras = Batch;
}

const SHELF: ToolId = ToolId::new("shelf");
const SHOWN: &str = r#"{"schema":"shelf/books-show/v1","data":{"id":7}}"#;
const FAILURE: &str = r#"{"schema":"shelf/failure/v1","code":"shelf::books::not_found","message":"no book 9","recovery":{"kind":"hint","text":"list the books"}}"#;

fn why(error: ToolError) -> Unreadable {
    match error {
        ToolError::Unreadable { why, .. } => why,
        other => panic!("not unreadable: {other:?}"),
    }
}

#[test]
fn a_document_reads_with_exit_0_or_1_and_keeps_the_exit() {
    for code in [0, 1] {
        let answered = read::<Shown>(Exit::Code(code), SHOWN.as_bytes(), b"").unwrap();
        assert_eq!(answered.envelope.data, Shown { id: 7 });
        assert_eq!(answered.exit, code);
    }
}

#[test]
fn a_document_with_another_exit_and_no_failures_disagrees_with_the_status() {
    let refused = read::<Shown>(Exit::Code(3), SHOWN.as_bytes(), b"").unwrap_err();
    assert_eq!(
        why(refused),
        Unreadable::StatusDisagrees {
            id: "shelf/books-show/v1".to_owned(),
            status: 3
        }
    );
}

#[test]
fn a_batch_with_failures_reads_with_a_tool_specific_exit() {
    let failed = r#"{"schema":"shelf/books-get/v1","data":[],"failures":[{"code":"c","message":"m","recovery":{"kind":"retry"}}]}"#;
    let answered = read::<Got>(Exit::Code(4), failed.as_bytes(), b"").unwrap();
    assert_eq!(answered.exit, 4);
    let none = r#"{"schema":"shelf/books-get/v1","data":[],"failures":[]}"#;
    assert!(read::<Got>(Exit::Code(4), none.as_bytes(), b"").is_err());
}

#[test]
fn the_tools_failure_document_with_a_non_zero_exit_is_a_typed_failure() {
    let refused = read::<Shown>(Exit::Code(2), FAILURE.as_bytes(), b"stderr text").unwrap_err();
    let ToolError::Failed {
        status,
        failure,
        stderr_tail,
    } = refused
    else {
        panic!("a failure document is Failed: {refused:?}")
    };
    assert_eq!(status, 2);
    assert_eq!(failure.code, "shelf::books::not_found");
    assert_eq!(stderr_tail, b"stderr text");
}

#[test]
fn the_failure_document_with_exit_0_disagrees_with_the_status() {
    let refused = read::<Shown>(Exit::Code(0), FAILURE.as_bytes(), b"").unwrap_err();
    assert!(matches!(
        why(refused),
        Unreadable::StatusDisagrees { status: 0, .. }
    ));
}

#[test]
fn another_tools_failure_document_is_the_wrong_schema() {
    let board = FAILURE.replace("shelf/failure/v1", "board/failure/v1");
    let refused = read::<Shown>(Exit::Code(1), board.as_bytes(), b"").unwrap_err();
    assert!(matches!(why(refused), Unreadable::WrongSchema { .. }));
}

#[test]
fn a_signal_is_signalled_and_standard_error_is_never_parsed() {
    let refused = read::<Shown>(Exit::Signal(9), SHOWN.as_bytes(), FAILURE.as_bytes()).unwrap_err();
    assert!(matches!(refused, ToolError::Signalled { signal: 9, .. }));
    let refused = read::<Shown>(Exit::Code(1), b"", FAILURE.as_bytes()).unwrap_err();
    assert_eq!(why(refused), Unreadable::Empty);
}

#[test]
fn a_list_document_reads_with_exit_1_for_problem_rows() {
    let rows = r#"{"schema":"shelf/books-rows/v1","data":[{"id":1}]}"#;
    assert!(read::<Rows>(Exit::Code(1), rows.as_bytes(), b"").is_ok());
}

#[test]
fn read_failure_reads_the_failure_without_a_data_type() {
    // A11: a caller with no `Data` type still reads the failure.
    let failure = read_failure(SHELF, Exit::Code(2), FAILURE.as_bytes(), b"")
        .unwrap()
        .unwrap();
    assert_eq!(failure.message, "no book 9");
    assert_eq!(
        read_failure(SHELF, Exit::Code(0), SHOWN.as_bytes(), b"").unwrap(),
        None
    );
}

#[test]
fn read_failure_refuses_a_failure_with_no_code_or_with_exit_0() {
    let no_code = r#"{"schema":"shelf/failure/v1","message":"m","recovery":{"kind":"retry"}}"#;
    let refused = read_failure(SHELF, Exit::Code(2), no_code.as_bytes(), b"").unwrap_err();
    assert!(matches!(why(refused), Unreadable::Malformed { .. }));
    let refused = read_failure(SHELF, Exit::Code(0), FAILURE.as_bytes(), b"").unwrap_err();
    assert!(matches!(why(refused), Unreadable::StatusDisagrees { .. }));
    let refused = read_failure(SHELF, Exit::Code(0), b"not json", b"").unwrap_err();
    assert_eq!(why(refused), Unreadable::NotJson);
}

#[test]
fn read_bare_reads_a_document_without_an_envelope() {
    // A14.
    let shown: Shown = read_bare(SHELF, Exit::Code(0), br#"{"id":3}"#, b"").unwrap();
    assert_eq!(shown, Shown { id: 3 });
    let listed: Vec<Shown> = read_bare(SHELF, Exit::Code(1), br#"[{"id":3}]"#, b"").unwrap();
    assert_eq!(listed.len(), 1);
}

#[test]
fn read_bare_maps_the_failure_document_and_refuses_a_batch_failing_on_standard_error() {
    let refused = read_bare::<Shown>(SHELF, Exit::Code(2), FAILURE.as_bytes(), b"").unwrap_err();
    assert!(matches!(refused, ToolError::Failed { status: 2, .. }));
    let refused =
        read_bare::<Vec<Shown>>(SHELF, Exit::Code(2), b"[]", b"code: shelf::x").unwrap_err();
    let ToolError::Unreadable {
        why: reason,
        stderr_tail,
        ..
    } = refused
    else {
        panic!("a bare batch with exit 2 is unreadable: {refused:?}")
    };
    assert!(matches!(
        reason,
        Unreadable::StatusDisagrees { status: 2, .. }
    ));
    assert_eq!(stderr_tail, b"code: shelf::x");
    let refused = read_bare::<Shown>(SHELF, Exit::Code(0), br#"{"name":"x"}"#, b"").unwrap_err();
    assert!(matches!(why(refused), Unreadable::Malformed { .. }));
}

#[test]
fn tool_errors_say_what_happened() {
    let refused = read::<Shown>(Exit::Code(2), FAILURE.as_bytes(), b"").unwrap_err();
    assert_eq!(
        refused.to_string(),
        "the tool failed with exit 2: no book 9 (shelf::books::not_found)"
    );
    let refused = read::<Shown>(Exit::Code(0), b"{}", b"").unwrap_err();
    assert_eq!(
        refused.to_string(),
        "the tool's output does not read: the document has no string `schema`"
    );
}
