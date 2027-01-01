//! Tests for rows that print their children as indented lines under them
//! (ADR-0120).

use std::process::ExitCode;

use schemars::JsonSchema;
use serde::Serialize;

use super::finish_with;
use crate::{Children, Document, Line, Row};

/// A service and its components, each of which prints under the service.
#[derive(Serialize, JsonSchema)]
struct Service {
    /// The service's name.
    name: String,
    /// Whether the service answers.
    state: &'static str,
    /// Where the service runs.
    region: &'static str,
    /// The parts that the service runs on.
    components: Vec<Component>,
}

/// One part of a service.
#[derive(Serialize, JsonSchema)]
struct Component {
    /// The part's name.
    name: String,
    /// Whether the part answers.
    up: bool,
}

impl Row for Service {
    const COLUMNS: &'static [&'static str] = &["name", "state"];
    const LONG_COLUMNS: &'static [&'static str] = &["region"];
    const CHILDREN: Option<Children<Self>> =
        Some(Children::field("components").lines(|service: &Self| {
            service
                .components
                .iter()
                .map(|component| {
                    let mark = if component.up { '+' } else { '-' };
                    format!("{mark} {}", component.name)
                })
                .collect()
        }));
}

const SERVICES: Document<Vec<Service>> = Document::new("ops", "services", 1, "The test services.");

fn service(name: &str, components: &[(&str, bool)]) -> Service {
    Service {
        name: name.to_owned(),
        state: "up",
        region: "eu",
        components: components
            .iter()
            .map(|&(name, up)| Component {
                name: name.to_owned(),
                up,
            })
            .collect(),
    }
}

fn api_and_web() -> Vec<Service> {
    vec![
        service("api", &[("database", true), ("cache", false)]),
        service("web", &[("assets", true)]),
    ]
}

#[test]
fn each_row_s_child_lines_print_indented_by_two_spaces_under_its_table_row() {
    let finished = finish_with(&[], SERVICES, api_and_web());

    assert_eq!(finished.code, ExitCode::SUCCESS, "{}", finished.err);
    assert_eq!(
        finished.out,
        "NAME  STATE\napi   up\n  + database\n  - cache\nweb   up\n  + assets\n"
    );
}

#[test]
fn a_child_line_wider_than_the_table_leaves_the_column_widths_unchanged() {
    let rows = vec![service("api", &[("a-very-long-component-name", true)])];
    let finished = finish_with(&[], SERVICES, rows);

    assert_eq!(
        finished.out,
        "NAME  STATE\napi   up\n  + a-very-long-component-name\n"
    );
}

#[test]
fn a_row_without_child_lines_prints_nothing_under_its_table_row() {
    let rows = vec![service("api", &[]), service("web", &[("assets", true)])];
    let finished = finish_with(&[], SERVICES, rows);

    assert_eq!(
        finished.out,
        "NAME  STATE\napi   up\nweb   up\n  + assets\n"
    );
}

#[test]
fn a_child_line_prints_its_control_and_format_characters_escaped() {
    let rows = vec![service("api", &[("data\nbase\u{202e}", true)])];
    let finished = finish_with(&[], SERVICES, rows);

    assert_eq!(
        finished.out,
        "NAME  STATE\napi   up\n  + data\\nbase\\u{202e}\n"
    );
}

#[test]
fn a_child_line_prints_a_line_or_paragraph_separator_escaped() {
    let rows = vec![service("api", &[("data\u{2028}base\u{2029}", true)])];
    let finished = finish_with(&[], SERVICES, rows);

    assert_eq!(
        finished.out,
        "NAME  STATE\napi   up\n  + data\\u{2028}base\\u{2029}\n"
    );
}

#[test]
fn long_prints_the_long_columns_and_still_prints_the_child_lines() {
    let finished = finish_with(&["--long"], SERVICES, api_and_web());

    assert_eq!(
        finished.out,
        "NAME  STATE  REGION\napi   up     eu\n  + database\n  - cache\nweb   up     eu\n  + assets\n"
    );
}

#[test]
fn compact_json_holds_the_children_field_after_the_columns() {
    let finished = finish_with(
        &["--json"],
        SERVICES,
        vec![service("web", &[("assets", true)])],
    );

    assert_eq!(
        finished.out,
        "{\"schema\":\"ops/services/v1\",\"data\":[{\"name\":\"web\",\"state\":\"up\",\"components\":[{\"name\":\"assets\",\"up\":true}]}]}\n"
    );
}

#[test]
fn long_json_holds_the_children_field_after_the_long_columns() {
    let rows = vec![service("web", &[("assets", true)])];
    let finished = finish_with(&["--json", "--long"], SERVICES, rows);

    assert!(
        finished.out.contains(
            "{\"name\":\"web\",\"state\":\"up\",\"region\":\"eu\",\"components\":[{\"name\":\"assets\",\"up\":true}]}"
        ),
        "{}",
        finished.out
    );
}

#[test]
fn fields_without_the_children_field_prints_no_child_lines() {
    let finished = finish_with(&["--fields", "name"], SERVICES, api_and_web());

    assert_eq!(finished.out, "NAME\napi\nweb\n");
}

#[test]
fn fields_with_the_children_field_prints_it_as_a_cell_of_compact_json_and_no_child_lines() {
    let rows = vec![service("web", &[("assets", true)])];
    let finished = finish_with(&["--fields", "name,components"], SERVICES, rows);

    assert_eq!(
        finished.out,
        "NAME  COMPONENTS\nweb   [{\"name\":\"assets\",\"up\":true}]\n"
    );
}

#[test]
fn json_fields_without_the_children_field_leaves_it_out() {
    let rows = vec![service("web", &[("assets", true)])];
    let finished = finish_with(&["--json", "--fields", "name"], SERVICES, rows);

    assert_eq!(
        finished.out,
        "{\"schema\":\"ops/services/v1\",\"data\":[{\"name\":\"web\"}]}\n"
    );
}

/// A service whose text prints as its own line, with its components under
/// that line.
#[derive(Serialize, JsonSchema)]
struct Lined {
    /// The service's name.
    name: String,
    /// The parts that the service runs on.
    components: Vec<String>,
}

impl Row for Lined {
    const COLUMNS: &'static [&'static str] = &["name"];
    const LINE: Option<Line<Self>> = Some(Line::new("service <NAME>", |service| {
        Some(format!("service {}", service.name))
    }));
    const CHILDREN: Option<Children<Self>> =
        Some(Children::field("components").lines(|lined: &Self| lined.components.clone()));
}

const LINED: Document<Vec<Lined>> = Document::new("ops", "lined", 1, "The test services.");

fn lined(name: &str, components: &[&str]) -> Lined {
    Lined {
        name: name.to_owned(),
        components: components.iter().map(|&name| name.to_owned()).collect(),
    }
}

#[test]
fn child_lines_print_under_a_row_s_own_text_line() {
    let rows = vec![lined("api", &["database", "cache"]), lined("web", &[])];
    let finished = finish_with(&[], LINED, rows);

    assert_eq!(
        finished.out,
        "service api\n  database\n  cache\nservice web\n"
    );
}

#[test]
fn a_row_type_without_children_has_no_child_lines_by_default() {
    assert!(<super::Planet as Row>::CHILDREN.is_none());
}

/// A record whose reference, an identifier that a reader copies whole,
/// prints as its one child line at column 1 (ADR-0135).
#[derive(Serialize, JsonSchema)]
struct Record {
    /// The record's name.
    name: &'static str,
    /// The record's kind.
    kind: &'static str,
    /// The identifier that another command takes.
    reference: &'static str,
}

impl Row for Record {
    const COLUMNS: &'static [&'static str] = &["name"];
    const LONG_COLUMNS: &'static [&'static str] = &["kind"];
    const CHILDREN: Option<Children<Self>> = Some(
        Children::field("reference")
            .indent(0)
            .lines(|record: &Self| vec![record.reference.to_owned()]),
    );
}

/// A record whose reference prints indented by four spaces.
#[derive(Serialize, JsonSchema)]
#[serde(transparent)]
struct Deep(Record);

impl Row for Deep {
    const COLUMNS: &'static [&'static str] = Record::COLUMNS;
    const LONG_COLUMNS: &'static [&'static str] = Record::LONG_COLUMNS;
    const CHILDREN: Option<Children<Self>> = Some(
        Children::field("reference")
            .indent(4)
            .lines(|deep: &Self| vec![deep.0.reference.to_owned()]),
    );
}

/// A record whose text prints as its own line, with its reference at
/// column 1 under that line.
#[derive(Serialize, JsonSchema)]
#[serde(transparent)]
struct FlushLined(Record);

impl Row for FlushLined {
    const COLUMNS: &'static [&'static str] = Record::COLUMNS;
    const LINE: Option<Line<Self>> = Some(Line::new("record <NAME>", |record| {
        Some(format!("record {}", record.0.name))
    }));
    const CHILDREN: Option<Children<Self>> = Some(
        Children::field("reference")
            .indent(0)
            .lines(|lined: &Self| vec![lined.0.reference.to_owned()]),
    );
}

const RECORDS: Document<Vec<Record>> = Document::new("ops", "records", 1, "The test records.");

fn records() -> Vec<Record> {
    vec![
        Record {
            name: "api",
            kind: "service",
            reference: "ref:api/1",
        },
        Record {
            name: "web",
            kind: "site",
            reference: "ref:web/2",
        },
    ]
}

#[test]
fn a_row_type_with_a_child_indent_of_zero_prints_its_child_lines_at_column_1_in_a_table() {
    let finished = finish_with(&[], RECORDS, records());

    assert_eq!(finished.code, ExitCode::SUCCESS, "{}", finished.err);
    assert_eq!(finished.out, "NAME\napi\nref:api/1\nweb\nref:web/2\n");
}

#[test]
fn a_row_type_with_a_child_indent_of_zero_prints_its_child_lines_at_column_1_with_long() {
    let finished = finish_with(&["--long"], RECORDS, records());

    assert_eq!(
        finished.out,
        "NAME  KIND\napi   service\nref:api/1\nweb   site\nref:web/2\n"
    );
}

#[test]
fn a_row_type_with_a_child_indent_of_zero_prints_its_child_lines_at_column_1_under_its_own_text_line()
 {
    const LINED_RECORDS: Document<Vec<FlushLined>> =
        Document::new("ops", "lined-records", 1, "The test records.");
    let rows = records().into_iter().map(FlushLined).collect();
    let finished = finish_with(&[], LINED_RECORDS, rows);

    assert_eq!(
        finished.out,
        "record api\nref:api/1\nrecord web\nref:web/2\n"
    );
}

#[test]
fn a_row_type_with_a_child_indent_of_four_prints_four_spaces_before_each_child_line() {
    const DEEP: Document<Vec<Deep>> = Document::new("ops", "deep", 1, "The test records.");
    let rows = records().into_iter().map(Deep).collect();
    let finished = finish_with(&[], DEEP, rows);

    assert_eq!(
        finished.out,
        "NAME\napi\n    ref:api/1\nweb\n    ref:web/2\n"
    );
}

#[test]
fn a_row_type_that_sets_no_child_indent_indents_its_child_lines_by_two_spaces() {
    assert_eq!(Children::<()>::field("components").get_indent(), 2);
}
