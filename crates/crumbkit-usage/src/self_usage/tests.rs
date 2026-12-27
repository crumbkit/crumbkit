use std::io::Cursor;
use std::path::PathBuf;

use jiff::{Span, SpanFieldwise};
use std::time::{Duration, SystemTime};

use clap::{CommandFactory, Parser};
use serde_json::json;

use super::{CallerRuns, CodeRuns, FindingRow, Selection, SelfUsage, UsageSummary, report_page};
use crate::testing::{line, marked_log, named_tool, now, selection, tree, without_flightdeck};
use crumbkit::Tool;
use crumbkit::tool::{Exit, Failures};

mod page;

/// Returns every finding in `log` for the runs in `selection`, as
/// `self usage --all` lists them.
fn report_from(
    tool_name: &clap::Command,
    tool: &Tool,
    log: Option<impl std::io::BufRead>,
    selection: &Selection,
) -> crumbkit::Listing<FindingRow, UsageSummary> {
    report_page(tool_name, tool, log, selection, None)
}

/// Returns the summary of `runs` runs by people, in `sessions` sessions,
/// since 30 September 2026, with `skipped` skipped records.
fn summary(runs: u64, sessions: u64, skipped: u64) -> UsageSummary {
    UsageSummary {
        runs,
        sessions,
        callers: vec![CallerRuns {
            caller: "person".to_owned(),
            runs,
        }],
        since: "2026-09-30".to_owned(),
        skipped,
        tolerated: Vec::new(),
    }
}

#[test]
fn the_summary_line_counts_runs_sessions_and_callers_with_thousands_separators() {
    let mut summary = summary(1_284, 23, 0);
    summary.callers = vec![
        CallerRuns {
            caller: "claude-code".to_owned(),
            runs: 1_201,
        },
        CallerRuns {
            caller: "person".to_owned(),
            runs: 83,
        },
    ];

    assert_eq!(
        summary.to_string(),
        "1,284 runs in 23 sessions since 30 Sep: claude-code 1,201, person 83."
    );
}

#[test]
fn the_summary_line_names_one_run_and_one_session_in_the_singular() {
    assert_eq!(
        summary(1, 1, 0).to_string(),
        "1 run in 1 session since 30 Sep: person 1."
    );
}

#[test]
fn the_summary_line_of_a_log_without_runs_names_only_the_day() {
    let mut summary = summary(0, 0, 0);
    summary.callers.clear();

    assert_eq!(summary.to_string(), "0 runs since 30 Sep.");
}

#[test]
fn the_summary_line_says_how_many_records_were_skipped() {
    assert_eq!(
        summary(2, 1, 1_002).to_string(),
        "2 runs in 1 session since 30 Sep: person 2. 1,002 records were skipped because they name a command, flag, code, caller, program or trace id that the tool does not write."
    );
}

#[test]
fn the_summary_line_ends_with_the_codes_tolerated_most_often() {
    let mut summary = summary(2, 1, 0);
    summary.tolerated = vec![
        CodeRuns {
            code: "shelf::catalogue::locked".to_owned(),
            runs: 1_200,
        },
        CodeRuns {
            code: "shelf::network::timed_out".to_owned(),
            runs: 1,
        },
    ];

    assert_eq!(
        summary.to_string(),
        "2 runs in 1 session since 30 Sep: person 2. Tolerated most often: shelf::catalogue::locked 1,200, shelf::network::timed_out 1."
    );
}

#[test]
fn the_summary_lists_the_ten_codes_tolerated_by_the_most_runs() {
    let log: String = (0..12_u64)
        .map(|index| {
            let codes: Vec<String> = (0..=index.min(9))
                .map(|code| format!("shelf::books::c{code}"))
                .chain((index >= 10).then(|| format!("shelf::books::rare{index}")))
                .collect();
            line(index + 1, "books list", &json!({ "tolerated": codes }))
        })
        .collect();
    let listing = report_from(
        &tree(),
        &Tool::new(),
        Some(Cursor::new(log)),
        &selection(Span::new().seconds(60), now()),
    );

    let summary = serde_json::to_value(listing.get_summary()).unwrap();

    let tolerated = summary["tolerated"].as_array().unwrap();
    assert_eq!(tolerated.len(), 10);
    assert_eq!(
        tolerated[0],
        json!({"code": "shelf::books::c0", "runs": 12})
    );
    assert_eq!(tolerated[9], json!({"code": "shelf::books::c9", "runs": 3}));
}

#[test]
fn the_summary_serializes_its_figures_as_fields() {
    assert_eq!(
        serde_json::to_value(summary(2, 1, 3)).unwrap(),
        json!({
            "runs": 2,
            "sessions": 1,
            "callers": [{"caller": "person", "runs": 2}],
            "since": "2026-09-30",
            "skipped": 3,
            "tolerated": [],
        })
    );
}

/// Returns the finding, runs, command and suggestion of each row of the
/// report of `log` over the last 7 days.
fn rows(log: &str) -> Vec<(String, u64, String, String)> {
    let listing = report_from(
        &tree(),
        &Tool::new(),
        Some(Cursor::new(log)),
        &selection(Span::new().days(7), now()),
    );
    listing
        .rows()
        .iter()
        .map(|row: &FindingRow| {
            let value = serde_json::to_value(row).unwrap();
            (
                value["finding"].as_str().unwrap().to_owned(),
                row.runs,
                row.command.clone(),
                row.suggestion.clone(),
            )
        })
        .collect()
}

#[test]
fn each_finding_prints_with_its_command_and_a_suggestion() {
    let one_id = json!({"ids": 1});
    let refused = json!({"exit": 2, "nearest": "--all", "out_bytes": null});
    let failed = json!({"exit": 1, "code": "shelf::books::not_found"});
    let log = [
        line(300, "books show", &one_id),
        line(290, "books show", &one_id),
        line(280, "books show", &one_id),
        line(200, "books list", &refused),
        line(100, "books show", &failed),
        line(90, "books show", &json!({})),
        line(50, "", &json!({"ms": 1_500})),
    ]
    .concat();

    assert_eq!(
        rows(&log),
        [
            (
                "one id at a time".to_owned(),
                3,
                "books show".to_owned(),
                "pass every id to one call".to_owned()
            ),
            (
                "usage error".to_owned(),
                1,
                "books list".to_owned(),
                "1 of the runs typed a flag close to --all".to_owned()
            ),
            (
                "retry after failure".to_owned(),
                1,
                "books show".to_owned(),
                "shelf::books::not_found failed and the command ran again within 60 s".to_owned()
            ),
            (
                "slow command".to_owned(),
                1,
                "shelf".to_owned(),
                "the 95th percentile of its wall time is 1,500 ms".to_owned()
            ),
        ]
    );
}

#[test]
fn a_finding_row_carries_the_figures_of_its_command() {
    let refused = json!({"exit": 2, "out_bytes": null, "flags": ["--full"]});
    let log = [
        line(30, "books list", &refused),
        line(
            20,
            "books list",
            &json!({"flags": ["--all"], "out_bytes": 25_000}),
        ),
        line(10, "books list", &json!({"help": "short"})),
    ]
    .concat();
    let listing = report_from(
        &tree(),
        &Tool::new(),
        Some(Cursor::new(log)),
        &selection(Span::new().seconds(60), now()),
    );

    let row = serde_json::to_value(&listing.rows()[0]).unwrap();

    assert_eq!(row["finding"], "usage error");
    assert_eq!(
        row["figures"],
        json!({
            "runs": 2,
            "help_pages": 1,
            "help_before": 0,
            "refused": 1,
            "failed": 0,
            "p50_ms": 10,
            "p95_ms": 10,
            "p50_out_bytes": 25_000,
            "p95_out_bytes": 25_000,
            "cut_short": 0,
            "typed_full": 1,
            "typed_all": 1,
            "typed_long": 0,
            "exits": [],
        })
    );
}

#[test]
fn a_finding_row_counts_each_exit_from_3_with_the_meaning_that_the_tool_declares_for_it() {
    const TOOL: Tool = Tool::new().failures(Failures::new().exits(&[
        Exit::new(3, "The catalogue was locked."),
        Exit::new(124, "The import ran out of time.").commands(&[&["books", "show"]]),
    ]));
    let log = [
        line(40, "books list", &json!({"exit": 2})),
        line(30, "books list", &json!({"exit": 124})),
        line(20, "books list", &json!({"exit": 3})),
        line(10, "books list", &json!({"exit": 3})),
    ]
    .concat();
    let listing = report_from(
        &tree(),
        &TOOL,
        Some(Cursor::new(log)),
        &selection(Span::new().seconds(60), now()),
    );

    let row = serde_json::to_value(&listing.rows()[0]).unwrap();

    assert_eq!(
        row["figures"]["exits"],
        json!([
            {"exit": 3, "meaning": "The catalogue was locked.", "runs": 2},
            {"exit": 124, "meaning": null, "runs": 1},
        ])
    );
}

#[test]
fn a_finding_row_gives_an_exit_inside_a_declared_range_the_meaning_of_the_range() {
    const TOOL: Tool = Tool::new().failures(Failures::new().exits(&[Exit::range(
        64,
        78,
        "The importer ended with its own code.",
    )]));
    let log = [
        line(30, "books list", &json!({"exit": 2})),
        line(20, "books list", &json!({"exit": 70})),
        line(10, "books list", &json!({"exit": 79})),
    ]
    .concat();
    let listing = report_from(
        &tree(),
        &TOOL,
        Some(Cursor::new(log)),
        &selection(Span::new().seconds(60), now()),
    );

    let row = serde_json::to_value(&listing.rows()[0]).unwrap();

    assert_eq!(
        row["figures"]["exits"],
        json!([
            {"exit": 70, "meaning": "The importer ended with its own code.", "runs": 1},
            {"exit": 79, "meaning": null, "runs": 1},
        ])
    );
}

#[test]
fn the_report_reads_the_runs_since_the_duration_before_now_and_names_that_day() {
    let log = [
        line(3 * 86_400, "books list", &json!({})),
        line(60, "books list", &json!({})),
    ]
    .concat();

    let listing = report_from(
        &tree(),
        &Tool::new(),
        Some(Cursor::new(log)),
        &selection(Span::new().days(1), now()),
    );
    let summary = listing.get_summary().unwrap();

    assert_eq!(summary.runs, 1);
    assert_eq!(summary.since, "2026-10-10");
}

#[test]
fn without_a_log_the_report_has_no_runs_and_no_findings() {
    let listing = report_from(
        &tree(),
        &Tool::new(),
        None::<Cursor<&str>>,
        &selection(Span::new().seconds(60), now()),
    );

    assert_eq!(listing.rows().len(), 0);
    assert_eq!(
        listing.get_summary().unwrap().to_string(),
        "0 runs since 11 Oct."
    );
}

#[test]
fn a_clock_past_the_year_9999_reports_the_last_day_that_jiff_has() {
    let far = SystemTime::UNIX_EPOCH + Duration::from_secs(300_000_000_000);

    let listing = report_from(
        &tree(),
        &Tool::new(),
        None::<Cursor<&str>>,
        &selection(Span::new().seconds(60), far),
    );
    let summary = listing.get_summary().unwrap();

    assert_eq!(summary.since, "9999-12-30");
}

/// A tool whose only arguments are `self usage`'s.
#[derive(Parser)]
struct Cli {
    #[command(flatten)]
    args: SelfUsage,
}

#[test]
fn since_defaults_to_7_days_and_takes_jiff_s_friendly_durations() {
    let accepted = [
        ("12h", Span::new().hours(12)),
        ("7d", Span::new().days(7)),
        ("2w", Span::new().weeks(2)),
        ("1h 30m", Span::new().hours(1).minutes(30)),
        ("1d12h", Span::new().days(1).hours(12)),
        ("32ms", Span::new().milliseconds(32)),
        ("1y", Span::new().years(1)),
        ("3mo", Span::new().months(3)),
        ("1 month", Span::new().months(1)),
    ];
    let default = Cli::try_parse_from(["tool"]).unwrap();

    assert_eq!(default.args.log.since, SpanFieldwise(Span::new().days(7)));
    for (text, span) in accepted {
        let parsed = Cli::try_parse_from(["tool", "--since", text]).unwrap();
        assert_eq!(parsed.args.log.since, SpanFieldwise(span), "{text}");
    }
}

#[test]
fn since_refuses_what_jiff_s_friendly_format_does_not_read() {
    for text in ["1M", "0", "1.5d", "yesterday", "", "-1h", "1h ago"] {
        let refused = Cli::try_parse_from(["tool", "--since", text]);
        assert!(refused.is_err(), "{text:?} parsed");
    }
}

#[test]
fn a_since_of_months_counts_back_calendar_months_from_now() {
    let listing = report_from(
        &tree(),
        &Tool::new(),
        None::<Cursor<&str>>,
        &selection(Span::new().months(1), now()),
    );

    assert_eq!(listing.get_summary().unwrap().since, "2026-09-11");
}

#[test]
fn a_since_of_years_counts_back_calendar_years_from_now() {
    let listing = report_from(
        &tree(),
        &Tool::new(),
        None::<Cursor<&str>>,
        &selection(Span::new().years(1), now()),
    );

    assert_eq!(listing.get_summary().unwrap().since, "2025-10-11");
}

#[test]
fn log_names_a_file_to_read_in_place_of_the_tool_s_own_log() {
    let default = Cli::try_parse_from(["tool"]).unwrap();
    let named = Cli::try_parse_from(["tool", "--log", "copy.jsonl"]).unwrap();

    assert_eq!(default.args.log.log, None);
    assert_eq!(named.args.log.log, Some(PathBuf::from("copy.jsonl")));
}

#[test]
fn the_checked_in_schema_matches_the_usage_report_document_schema() {
    let generated = crumbkit::schemas::document_schema(super::SELF_USAGE);
    let generated = serde_json::to_string_pretty(&generated).unwrap() + "\n";
    let checked_in = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/self-usage-v1.json"
    ));

    assert_eq!(
        checked_in, generated,
        "schemas/self-usage-v1.json differs from the generated schema; replace the file with the generated schema"
    );
}

#[test]
fn a_since_that_reaches_before_1970_reads_the_whole_log_from_1970() {
    let log = line(100, "books list", &json!({}));

    let listing = report_from(
        &tree(),
        &Tool::new(),
        Some(Cursor::new(log)),
        &selection(Span::new().days(36_500), now()),
    );
    let summary = listing.get_summary().unwrap();

    assert_eq!(summary.runs, 1);
    assert_eq!(summary.since, "1970-01-01");
}

#[test]
fn a_subcommand_that_takes_a_usage_report_without_a_doc_comment_has_no_description() {
    use clap::{Args as _, Command};

    let leaves = [
        SelfUsage::augment_args(Command::new("usage")),
        crate::SelfFigures::augment_args(Command::new("figures")),
    ];

    for leaf in &leaves {
        assert_eq!(leaf.get_about(), None, "{}", leaf.get_name());
        assert_eq!(leaf.get_long_about(), None, "{}", leaf.get_name());
    }
}

#[test]
fn a_slow_command_that_mostly_waited_has_a_row_that_names_no_fact_of_the_tool() {
    let facts = json!({
        "ms": 2_000,
        "facts": {
            "counts": {"s3cr3t_count": 4},
            "labels": {"route": ["/s3cr3t/{id}"]},
            "waited_ms": 1_500,
        },
    });
    let log = [line(1, "books show", &facts), line(2, "books show", &facts)].concat();
    let listing = report_from(
        &tree(),
        &Tool::new(),
        Some(Cursor::new(log.clone())),
        &selection(Span::new().seconds(60), now()),
    );

    assert_eq!(
        rows(&log),
        [
            (
                "slow command".to_owned(),
                2,
                "books show".to_owned(),
                "the 95th percentile of its wall time is 2,000 ms".to_owned()
            ),
            (
                "mostly waiting".to_owned(),
                2,
                "books show".to_owned(),
                "slow runs spent half their time or more waiting on another system".to_owned()
            ),
        ]
    );
    let printed = serde_json::to_string(listing.rows()).unwrap();
    assert!(!printed.contains("s3cr3t"), "{printed}");
}

#[test]
fn exclude_program_leaves_out_that_program_s_runs_and_keeps_every_other_run() {
    let summary = |selection| {
        let listing = report_from(
            &tree(),
            &Tool::new(),
            Some(Cursor::new(marked_log())),
            &selection,
        );
        serde_json::to_value(listing.get_summary()).unwrap()
    };

    let excluded = summary(without_flightdeck());
    let kept = summary(selection(Span::new().days(1), now()));

    assert_eq!(excluded["runs"], 2);
    assert_eq!(excluded["skipped"], 0);
    assert_eq!(
        excluded["callers"],
        json!([{"caller": "person", "runs": 2}])
    );
    assert_eq!(kept["runs"], 3);
}

#[test]
fn exclude_program_takes_repeats_and_commas_and_refuses_a_name_that_is_no_program_name() {
    let none = Cli::try_parse_from(["tool"]).unwrap();
    let two = Cli::try_parse_from([
        "tool",
        "--exclude-program",
        "flightdeck",
        "--exclude-program",
        "weigh",
    ])
    .unwrap();
    let commas = Cli::try_parse_from(["tool", "--exclude-program", "flightdeck,weigh"]).unwrap();
    let refused = Cli::try_parse_from(["tool", "--exclude-program", "Flight Deck"]);

    assert_eq!(none.args.log.exclude_program, []);
    assert_eq!(
        two.args
            .log
            .exclude_program
            .iter()
            .map(crate::program::Program::as_str)
            .collect::<Vec<_>>(),
        ["flightdeck", "weigh"]
    );
    assert_eq!(commas.args, two.args);
    assert!(
        refused
            .err()
            .is_some_and(|error| error.to_string().contains("1 to 32 lowercase letters"))
    );
}

#[test]
fn the_usage_report_documents_are_marked_as_crumbkit_s_own() {
    assert!(crate::SELF_USAGE.is_built_in());
    assert!(crate::SELF_FIGURES_LIST.is_built_in());
    assert!(crate::SELF_RUNS_LIST.is_built_in());
    assert!(crate::SELF_RUNS_EXPORT.is_built_in());
}

#[test]
fn a_slow_command_that_mostly_waited_on_locks_says_so() {
    let locked = json!({"ms": 2_000, "lock_ms": 1_500});
    let log = [
        line(1, "books show", &locked),
        line(2, "books show", &locked),
    ]
    .concat();

    assert_eq!(
        rows(&log)[1],
        (
            "mostly waiting".to_owned(),
            2,
            "books show".to_owned(),
            "slow runs spent half their time or more waiting on locks".to_owned()
        )
    );
}

#[test]
fn a_slow_command_whose_waits_split_between_locks_and_other_systems_names_other_systems() {
    let locked = json!({"ms": 2_000, "lock_ms": 1_500});
    let remote = json!({"ms": 2_000, "facts": {"waited_ms": 1_500}});
    let log = [
        line(1, "books show", &locked),
        line(2, "books show", &remote),
    ]
    .concat();

    assert_eq!(
        rows(&log)[1].3,
        "slow runs spent half their time or more waiting on another system"
    );
}

#[test]
fn the_exclude_program_help_that_every_adopting_tool_prints_names_no_tool() {
    let help = Cli::command().render_long_help().to_string();

    assert!(help.contains("--exclude-program"), "{help}");
    assert_eq!(named_tool(&help), None, "{help}");
}

#[test]
fn the_checked_in_full_schema_matches_the_usage_report_document_with_every_field() {
    let generated = crumbkit::schemas::full_document_schema(super::SELF_USAGE);
    let generated = serde_json::to_string_pretty(&generated).unwrap() + "\n";
    let checked_in = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/full/self-usage-v1.json"
    ));

    assert_eq!(
        checked_in, generated,
        "schemas/full/self-usage-v1.json differs from the generated schema; replace the file with the generated schema"
    );
}
