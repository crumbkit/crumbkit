use super::{SchemaId, ToolId, is_component, is_name};

/// Ids that crumbkit's `Document::new` accepts or refuses, by component and
/// name. The list holds each rule's edge: dots, dashes, underscores, digits,
/// capitals, slashes, spaces and empty parts.
const CASES: &[(&str, &str)] = &[
    ("shelf", "books-list"),
    ("example.dev", "get"),
    ("my_tool", "a-b-c"),
    ("tool-2", "v2"),
    ("a.b.c", "x"),
    ("Shelf", "books-list"),
    ("shelf", "Books"),
    ("shelf", "books_list"),
    (".shelf", "list"),
    ("shelf.", "list"),
    ("she..lf", "list"),
    ("", "list"),
    ("shelf", ""),
    ("shelf/x", "list"),
    ("shelf", "books list"),
    ("shelf", "books/list"),
    ("ünï", "list"),
];

#[test]
fn schema_id_accepts_exactly_the_ids_that_crumbkit_documents_accept() {
    for (component, name) in CASES {
        let ours = is_component(component) && is_name(name);
        // `Document::new` asserts its rules, so a refused id panics.
        let theirs = std::panic::catch_unwind(|| {
            let component: &'static str = Box::leak(component.to_string().into_boxed_str());
            let name: &'static str = Box::leak(name.to_string().into_boxed_str());
            crumbkit::Document::<()>::new(component, name, 1, "A document.")
        })
        .is_ok();
        assert_eq!(ours, theirs, "{component}/{name}");
    }
}

#[test]
fn a_schema_id_prints_as_component_name_and_version() {
    const ID: SchemaId = SchemaId::new("board", "query-report", 2);
    assert_eq!(ID.to_string(), "board/query-report/v2");
}

#[test]
fn a_schema_id_is_only_its_exact_text() {
    const ID: SchemaId = SchemaId::new("board", "query-report", 2);
    assert!(ID.is("board/query-report/v2"));
    assert!(!ID.is("board/query-report/v1"));
    assert!(!ID.is("board/query-report/v20"));
    assert!(!ID.is("board/query-reports/v2"));
    assert!(!ID.is("boards/query-report/v2"));
    assert!(!ID.is("board/query-report/v2/"));
    assert!(!ID.is("board/query-report"));
}

#[test]
fn a_tool_names_its_failure_document_by_its_component() {
    const BOARD: ToolId = ToolId::new("board");
    assert_eq!(BOARD.failure_id(), "board/failure/v1");
    assert_eq!(
        SchemaId::new("example.dev", "get", 1).tool().failure_id(),
        "example.dev/failure/v1"
    );
}

#[test]
#[should_panic(expected = "a document version is at least 1")]
fn a_schema_id_with_version_0_panics_outside_a_constant() {
    let _ = SchemaId::new("shelf", "books-list", std::hint::black_box(0));
}
