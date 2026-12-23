use std::io::Cursor;

use jiff::{Span, SpanFieldwise};

use clap::Parser;
use serde_json::{Value, json};

use super::{SelfFigures, figures_from};
use crate::self_usage::Selection;
use crate::testing::{line, marked_log, now, selection, tree, without_flightdeck};
use crumbkit::Tool;

/// A log of a help page of the root, two runs of `books list` and one of
/// `books show`, in the last hour.
fn log() -> String {
    [
        line(400, "", &json!({"help": "short"})),
        line(300, "books show", &json!({"out_bytes": 90})),
        line(
            200,
            "books list",
            &json!({"flags": ["--all"], "out_bytes": 500, "truncated": true}),
        ),
        line(
            100,
            "books list",
            &json!({"exit": 1, "code": "shelf::books::gone"}),
        ),
    ]
    .concat()
}

/// Returns the JSON of each row of the figures of `log` over the last day,
/// with at most `limit` rows.
fn rows(log: &str, limit: Option<usize>) -> (Vec<Value>, Option<usize>) {
    let listing = figures_from(
        &tree(),
        &Tool::new(),
        Some(Cursor::new(log)),
        &selection(Span::new().days(1), now()),
        limit,
    );
    let rows = listing
        .rows()
        .iter()
        .map(|row| serde_json::to_value(row).unwrap())
        .collect();
    (rows, listing.total().exact())
}

#[test]
fn each_command_in_the_log_has_a_row_of_its_figures_in_the_order_of_its_path() {
    let (rows, total) = rows(&log(), None);

    assert_eq!(total, Some(3));
    assert_eq!(
        rows,
        [
            json!({"command": "shelf", "runs": 0, "help_pages": 1, "help_before": 0,
                "refused": 0, "failed": 0, "p50_ms": null, "p95_ms": null,
                "p50_out_bytes": null, "p95_out_bytes": null, "cut_short": 0,
                "typed_full": 0, "typed_all": 0, "typed_long": 0, "exits": []}),
            json!({"command": "books list", "runs": 2, "help_pages": 0, "help_before": 0,
                "refused": 0, "failed": 1, "p50_ms": 10, "p95_ms": 10,
                "p50_out_bytes": 100, "p95_out_bytes": 500, "cut_short": 1,
                "typed_full": 0, "typed_all": 1, "typed_long": 0, "exits": []}),
            json!({"command": "books show", "runs": 1, "help_pages": 0, "help_before": 1,
                "refused": 0, "failed": 0, "p50_ms": 10, "p95_ms": 10,
                "p50_out_bytes": 90, "p95_out_bytes": 90, "cut_short": 0,
                "typed_full": 0, "typed_all": 0, "typed_long": 0, "exits": []}),
        ]
    );
}

#[test]
fn a_page_shows_the_first_rows_and_counts_every_command_in_its_total() {
    let (rows, total) = rows(&log(), Some(1));

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["command"], "shelf");
    assert_eq!(total, Some(3));
}

/// A tool whose only arguments are `self figures list`'s.
#[derive(Parser)]
struct Cli {
    #[command(flatten)]
    args: SelfFigures,
}

#[test]
fn self_figures_list_takes_the_flags_of_self_usage_and_a_page() {
    let tool =
        Cli::try_parse_from(["tool", "--since", "1d", "--log", "copy.jsonl", "--all"]).unwrap();

    assert_eq!(tool.args.usage.since, SpanFieldwise(Span::new().days(1)));
    assert_eq!(tool.args.page.limit(), None);
}

#[test]
fn the_checked_in_schema_matches_the_usage_figures_document_schema() {
    let generated = crumbkit::schemas::document_schema(super::SELF_FIGURES_LIST);
    let generated = serde_json::to_string_pretty(&generated).unwrap() + "\n";
    let checked_in = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/self-figures-list-v1.json"
    ));

    assert_eq!(
        checked_in, generated,
        "schemas/self-figures-list-v1.json differs from the generated schema; replace the file with the generated schema"
    );
}

/// Returns each command and its runs in the figures of [`marked_log`] over
/// `selection`.
fn command_runs(selection: &Selection) -> Vec<(String, u64)> {
    let listing = figures_from(
        &tree(),
        &Tool::new(),
        Some(Cursor::new(marked_log())),
        selection,
        None,
    );
    listing
        .rows()
        .iter()
        .map(|row| {
            let row = serde_json::to_value(row).unwrap();
            (
                row["command"].as_str().unwrap().to_owned(),
                row["runs"].as_u64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn the_figures_leave_out_the_runs_of_an_excluded_program_and_keep_those_of_another() {
    assert_eq!(
        command_runs(&without_flightdeck()),
        [("books list".to_owned(), 1), ("books show".to_owned(), 1)]
    );
    assert_eq!(
        command_runs(&selection(Span::new().days(1), now())),
        [("books list".to_owned(), 2), ("books show".to_owned(), 1)]
    );
}

#[test]
fn the_figures_keep_only_the_runs_of_the_named_contexts() {
    let log = [
        line(300, "books list", &json!({"context": "member"})),
        line(200, "books list", &json!({"context": "project"})),
        line(100, "books show", &json!({})),
    ]
    .concat();
    let mut selection = selection(Span::new().days(1), now());
    selection.context = vec!["member".to_owned()];
    let listing = figures_from(
        &tree(),
        &Tool::new(),
        Some(Cursor::new(log)),
        &selection,
        None,
    );

    let rows: Vec<_> = listing
        .rows()
        .iter()
        .map(|row| serde_json::to_value(row).unwrap())
        .collect();

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["command"], "books list");
    assert_eq!(rows[0]["runs"], 1);
}

#[test]
fn the_checked_in_full_schema_matches_the_usage_figures_document_with_every_field() {
    let generated = crumbkit::schemas::full_document_schema(super::SELF_FIGURES_LIST);
    let generated = serde_json::to_string_pretty(&generated).unwrap() + "\n";
    let checked_in = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/full/self-figures-list-v1.json"
    ));

    assert_eq!(
        checked_in, generated,
        "schemas/full/self-figures-list-v1.json differs from the generated schema; replace the file with the generated schema"
    );
}
