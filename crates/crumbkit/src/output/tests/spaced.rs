//! Tests for a row type that sets `Children::spaced`, whose text prints a blank
//! line after a row that printed child lines when another row follows
//! (ADR-0151).

use std::process::ExitCode;

use schemars::JsonSchema;
use serde::Serialize;

use super::finish_with;
use crate::{Children, Document, Line, Row};

/// A service and the processes it runs, each of which prints under the
/// service, with a blank line between services.
#[derive(Serialize, JsonSchema)]
struct Service {
    /// The service's name.
    name: String,
    /// Whether the service answers.
    state: &'static str,
    /// Where the service runs.
    region: &'static str,
    /// The processes that the service runs.
    processes: Vec<String>,
}

impl Row for Service {
    const COLUMNS: &'static [&'static str] = &["name", "state"];
    const LONG_COLUMNS: &'static [&'static str] = &["region"];
    const CHILDREN: Option<Children<Self>> = Some(Children::field("processes").spaced());
}

const SERVICES: Document<Vec<Service>> =
    Document::new("ops", "spaced-services", 1, "The test services.");

fn service(name: &str, processes: &[&str]) -> Service {
    Service {
        name: name.to_owned(),
        state: "up",
        region: "eu",
        processes: processes.iter().map(|&name| name.to_owned()).collect(),
    }
}

fn api_and_web() -> Vec<Service> {
    vec![
        service("api", &["server", "worker"]),
        service("web", &["assets"]),
    ]
}

#[test]
fn a_spaced_row_type_prints_a_blank_line_between_a_row_with_child_lines_and_the_next_row() {
    let finished = finish_with(&[], SERVICES, api_and_web());

    assert_eq!(finished.code, ExitCode::SUCCESS, "{}", finished.err);
    assert_eq!(
        finished.out,
        "NAME  STATE\napi   up\n  server\n  worker\n\nweb   up\n  assets\n"
    );
}

#[test]
fn a_spaced_row_type_prints_no_blank_line_after_a_row_without_child_lines() {
    let rows = vec![
        service("api", &[]),
        service("web", &["assets"]),
        service("db", &[]),
    ];
    let finished = finish_with(&[], SERVICES, rows);

    assert_eq!(
        finished.out,
        "NAME  STATE\napi   up\nweb   up\n  assets\n\ndb    up\n"
    );
}

#[test]
fn a_spaced_row_type_prints_no_blank_line_after_its_last_row() {
    let finished = finish_with(&[], SERVICES, vec![service("api", &["server"])]);

    assert_eq!(finished.out, "NAME  STATE\napi   up\n  server\n");
}

#[test]
fn a_spaced_row_type_prints_the_blank_line_with_long() {
    let finished = finish_with(&["--long"], SERVICES, api_and_web());

    assert_eq!(
        finished.out,
        "NAME  STATE  REGION\napi   up     eu\n  server\n  worker\n\nweb   up     eu\n  assets\n"
    );
}

#[test]
fn a_spaced_row_type_prints_no_blank_line_with_fields() {
    let finished = finish_with(&["--fields", "name"], SERVICES, api_and_web());

    assert_eq!(finished.out, "NAME\napi\nweb\n");
}

#[test]
fn a_spaced_row_type_prints_the_json_that_an_unspaced_row_type_prints() {
    let finished = finish_with(&["--json"], SERVICES, api_and_web());

    assert_eq!(
        finished.out,
        "{\"schema\":\"ops/spaced-services/v1\",\"data\":[\
         {\"name\":\"api\",\"state\":\"up\",\"processes\":[\"server\",\"worker\"]},\
         {\"name\":\"web\",\"state\":\"up\",\"processes\":[\"assets\"]}]}\n"
    );
}

/// A service whose text is its own line, with its processes under that
/// line and a blank line between services.
#[derive(Serialize, JsonSchema)]
struct Lined {
    /// The service's name.
    name: String,
    /// The processes that the service runs.
    processes: Vec<String>,
}

impl Row for Lined {
    const COLUMNS: &'static [&'static str] = &["name"];
    const LINE: Option<Line<Self>> = Some(Line::new("service <NAME>", |service| {
        Some(format!("service {}", service.name))
    }));
    const CHILDREN: Option<Children<Self>> = Some(Children::field("processes").spaced());
}

const LINED: Document<Vec<Lined>> = Document::new("ops", "spaced-lined", 1, "The test services.");

fn lined(name: &str, processes: &[&str]) -> Lined {
    Lined {
        name: name.to_owned(),
        processes: processes.iter().map(|&name| name.to_owned()).collect(),
    }
}

#[test]
fn a_spaced_row_type_with_its_own_text_line_prints_a_blank_line_after_a_row_with_child_lines() {
    let rows = vec![
        lined("api", &["server"]),
        lined("web", &[]),
        lined("db", &["primary"]),
    ];
    let finished = finish_with(&[], LINED, rows);

    assert_eq!(
        finished.out,
        "service api\n  server\n\nservice web\nservice db\n  primary\n"
    );
}

/// A service whose processes print under it only with `--long`, with a
/// blank line between services.
#[derive(Serialize, JsonSchema)]
struct Detailed {
    /// The service's name.
    name: String,
    /// Where the service runs.
    region: &'static str,
    /// The processes that the service runs.
    processes: Vec<String>,
}

impl Row for Detailed {
    const COLUMNS: &'static [&'static str] = &["name"];
    const LONG_COLUMNS: &'static [&'static str] = &["region"];
    const CHILDREN: Option<Children<Self>> = Some(
        Children::field("processes")
            .spaced()
            .lines(|_| Vec::new())
            .long_lines(|detailed: &Self| detailed.processes.clone()),
    );
}

const DETAILED: Document<Vec<Detailed>> =
    Document::new("ops", "spaced-detailed", 1, "The test services.");

fn detailed() -> Vec<Detailed> {
    ["api", "web"]
        .into_iter()
        .map(|name| Detailed {
            name: name.to_owned(),
            region: "eu",
            processes: vec![format!("{name}-server")],
        })
        .collect()
}

#[test]
fn a_spaced_row_type_whose_child_lines_print_only_with_long_spaces_its_rows_only_with_long() {
    let compact = finish_with(&[], DETAILED, detailed());
    let long = finish_with(&["--long"], DETAILED, detailed());

    assert_eq!(compact.out, "NAME\napi\nweb\n");
    assert_eq!(
        long.out,
        "NAME  REGION\napi   eu\n  api-server\n\nweb   eu\n  web-server\n"
    );
}
