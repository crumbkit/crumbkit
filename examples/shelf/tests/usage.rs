//! End-to-end tests of shelf's usage log. Each test runs the built binary
//! with XDG directories in a temporary directory of its own, which is
//! removed when the test ends, and reads the lines that the runs appended to
//! `shelf/usage.jsonl` there (ADR-0029).

use std::fs;
use std::path::Path;

use clap::CommandFactory as _;
use serde_json::{Value, json};
use shelf::Cli;
use snapbox::cmd::{Command, OutputAssert};

/// Runs the built `shelf` binary with `args`, a cleared environment and XDG
/// directories under `home`, and returns its output for assertions.
fn shelf(home: &Path, args: &[&str]) -> OutputAssert {
    shelf_with(home, args, &[])
}

/// Runs shelf as [`shelf`] does, with the variables `env` added to its
/// environment.
fn shelf_with(home: &Path, args: &[&str], env: &[(&str, &str)]) -> OutputAssert {
    let mut command = Command::new(env!("CARGO_BIN_EXE_shelf"))
        .args(args)
        .env_clear()
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_STATE_HOME", home.join("state"));
    for (name, value) in env {
        command = command.env(name, value);
    }
    command.assert()
}

/// Returns each line of shelf's usage log under `home`, as JSON.
///
/// # Errors
///
/// Returns the error of a log that cannot be read or a line that is not
/// JSON.
fn lines(home: &Path) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let log = fs::read_to_string(home.join("state").join("shelf").join("usage.jsonl"))?;
    log.lines()
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}

/// Returns `line` after checking that the fields that change from run to
/// run have their types, and setting each to `"<checked>"`, so a test
/// compares the rest of the line exactly.
fn stable(mut line: Value) -> Value {
    let hex = |value: &Value, len: usize| {
        value.as_str().is_some_and(|text| {
            text.len() == len
                && text
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        })
    };
    assert!(
        line["at"].as_str().is_some_and(|at| at.ends_with('Z')),
        "{line}"
    );
    assert!(line["ms"].is_u64(), "{line}");
    assert!(hex(&line["session"], 16), "{line}");
    assert!(hex(&line["args"], 16), "{line}");
    assert!(hex(&line["trace"], 32), "{line}");
    assert!(hex(&line["run"], 16), "{line}");
    for field in ["at", "ms", "session", "args", "trace", "run"] {
        line[field] = json!("<checked>");
    }
    line
}

#[test]
fn a_run_appends_one_line_with_its_command_flags_exit_code_and_output_size() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();

    let run = shelf(home, &["books", "list", "--limit", "2", "--json"]).success();

    let out_bytes = run.get_output().stdout.len();
    let lines = lines(home).unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(
        stable(lines[0].clone()),
        json!({
            "schema": "shelf/usage/v1",
            "tool": "shelf",
            "version": Cli::command().get_version(),
            "at": "<checked>",
            "ms": "<checked>",
            "caller": "unknown",
            "session": "<checked>",
            "args": "<checked>",
            "trace": "<checked>",
            "run": "<checked>",
            "command": "books list",
            "flags": ["--json", "--limit"],
            "exit": 0,
            "out_bytes": out_bytes,
            "truncated": true,
        })
    );
}

#[test]
fn a_refused_run_records_how_many_flags_were_unknown_and_the_nearest_real_one() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();

    shelf(home, &["books", "list", "--al"]).code(2);

    let line = stable(lines(home).unwrap().remove(0));
    assert_eq!(line["command"], "books list");
    assert_eq!(line["unknown_flags"], 1);
    assert_eq!(line["nearest"], "--all");
    assert_eq!(line["exit"], 2);
    assert_eq!(line["code"], "shelf::cli::usage");
    assert_eq!(line.get("flags"), None);
}

#[test]
fn a_request_for_help_records_the_command_and_which_page() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();

    shelf(home, &["help", "books", "show"]).success();
    shelf(home, &["books", "-h"]).success();

    let lines = lines(home).unwrap();
    assert_eq!(lines[0]["help"], "long");
    assert_eq!(lines[0]["command"], "books show");
    assert_eq!(lines[1]["help"], "short");
    assert_eq!(lines[1]["command"], "books");
    assert_eq!(lines[1]["exit"], 0);
}

#[test]
fn a_run_of_an_alias_records_the_alias_and_the_command_it_expanded_to() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    #[expect(
        clippy::disallowed_methods,
        reason = "this test owns its file writes, which set up the aliases file"
    )]
    {
        fs::create_dir_all(home.join("config").join("shelf")).unwrap();
        fs::write(
            home.join("config").join("shelf").join("aliases.toml"),
            "firsts = [\"books\", \"list\", \"--long\"]\n",
        )
        .unwrap();
    }

    shelf(home, &["firsts", "--limit", "1"]).success();

    let line = stable(lines(home).unwrap().remove(0));
    assert_eq!(line["alias"], true);
    assert_eq!(line["command"], "books list");
    assert_eq!(line["flags"], json!(["--limit", "--long"]));
}

#[test]
fn a_run_with_a_valid_traceparent_records_the_caller_s_trace_and_names_the_caller_as_parent() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let traceparent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

    shelf_with(home, &["books", "list"], &[("TRACEPARENT", traceparent)]).success();

    let line = lines(home).unwrap().remove(0);
    assert_eq!(line["trace"], "4bf92f3577b34da6a3ce929d0e0e4736");
    assert_eq!(line["parent"], "00f067aa0ba902b7");
    assert_ne!(line["run"], "00f067aa0ba902b7");
}

#[test]
fn runs_without_a_traceparent_each_start_a_new_trace_with_no_parent() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();

    shelf(home, &["books", "list"]).success();
    shelf(home, &["books", "list"]).success();

    let lines = lines(home).unwrap();
    for line in &lines {
        assert_eq!(stable(line.clone()).get("parent"), None);
    }
    assert_ne!(lines[0]["trace"], lines[1]["trace"]);
    assert_ne!(lines[0]["run"], lines[1]["run"]);
}

#[test]
fn no_line_holds_a_value_that_the_caller_typed() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let runs: [&[&str]; 11] = [
        &["books", "list", "--fields", "s3cr3t-fields-PLANTED"],
        &["books", "list", "--fields=s3cr3t-fields-equals-PLANTED"],
        &["books", "list", "--limit", "s3cr3t-limit-PLANTED"],
        &["books", "show", "s3cr3t-ids-PLANTED"],
        &["books", "show", "1", "s3cr3t-second-id-PLANTED"],
        &["commands", "list", "s3cr3t-path-PLANTED"],
        &["books", "list", "--nope", "s3cr3t-unknown-flag-PLANTED"],
        &["books", "list", "--nope=s3cr3t-unknown-flag-equals-PLANTED"],
        &["--s3cr3t-flag-name-PLANTED"],
        &["help", "s3cr3t-topic-PLANTED"],
        &["s3cr3t-command-PLANTED"],
    ];

    // The caller's trace context: a planted TRACEPARENT, which starts a new
    // trace, and a planted TRACESTATE beside both an invalid and a valid
    // TRACEPARENT. Then a program's mark that is no program name.
    let contexts: [&[(&str, &str)]; 4] = [
        &[("TRACEPARENT", "00-s3cr3t-traceparent-PLANTED-01")],
        &[
            ("TRACEPARENT", "s3cr3t-PLANTED"),
            ("TRACESTATE", "vendor=s3cr3t-tracestate-PLANTED"),
        ],
        &[
            (
                "TRACEPARENT",
                "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
            ),
            ("TRACESTATE", "vendor=s3cr3t-tracestate-PLANTED"),
        ],
        &[("SHELF_PROGRAM", "s3cr3t-program-PLANTED")],
    ];

    for args in runs {
        let _ = shelf(home, args);
    }
    for env in contexts {
        let _ = shelf_with(home, &["books", "list"], env);
    }
    // A run that a program marked, with a planted argument value.
    let _ = shelf_with(
        home,
        &["books", "show", "s3cr3t-marked-PLANTED"],
        &[("SHELF_PROGRAM", "flightdeck")],
    );

    let log = fs::read_to_string(home.join("state").join("shelf").join("usage.jsonl")).unwrap();
    assert_eq!(log.lines().count(), runs.len() + contexts.len() + 1);
    for line in log.lines() {
        assert!(!line.contains("PLANTED"), "{line}");
    }
    let programs: Vec<Value> = lines(home)
        .unwrap()
        .into_iter()
        .filter_map(|line| line.get("program").cloned())
        .collect();
    assert_eq!(programs, [json!("flightdeck")]);
}

#[test]
fn a_program_variable_that_is_no_program_name_warns_on_standard_error_and_the_run_still_counts() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();

    let refused = shelf_with(
        home,
        &["books", "list", "--json"],
        &[("SHELF_PROGRAM", "Flight Deck s3cr3t-PLANTED")],
    )
    .success();
    let empty = shelf_with(home, &["books", "list", "--json"], &[("SHELF_PROGRAM", "")]).success();

    let output = refused.get_output();
    let stderr = String::from_utf8(output.stderr.clone()).unwrap();
    assert_eq!(
        stderr,
        "warning: SHELF_PROGRAM was ignored, because a program name is 1 to 32 lowercase letters, digits, `-` and `_`, starting with a letter, such as test-runner; the run is recorded without a program\n"
    );
    let _: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(empty.get_output().stderr, b"");
    let lines = lines(home).unwrap();
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|line| line.get("program").is_none()));
}

#[test]
fn a_run_that_a_program_marked_records_the_program_s_name() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();

    shelf_with(home, &["books", "list"], &[("SHELF_PROGRAM", "flightdeck")]).success();
    shelf(home, &["books", "list"]).success();

    let lines = lines(home).unwrap();
    assert_eq!(lines[0]["program"], "flightdeck");
    assert_eq!(lines[1].get("program"), None);
}

#[test]
fn a_listing_cut_short_by_the_output_budget_records_truncated_with_the_over_budget_code() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();

    let budget = [("SHELF_OUTPUT_BUDGET", "300")];
    let run = shelf_with(home, &["books", "list", "--all"], &budget).success();

    assert!(run.get_output().stdout.len() <= 300);
    let line = stable(lines(home).unwrap().remove(0));
    assert_eq!(line["exit"], 0);
    assert_eq!(line["truncated"], true);
    assert_eq!(line["code"], "shelf::output::over_budget");
}

#[test]
fn a_listing_with_no_rows_records_empty_and_a_listing_with_rows_leaves_it_out() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();

    shelf(home, &["books", "list"]).success();
    shelf(
        home,
        &["books", "remove", "1", "2", "3", "4", "5", "6", "--yes"],
    )
    .success();
    shelf(home, &["books", "list"]).success();

    let lines = lines(home).unwrap();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0].get("empty"), None);
    assert_eq!(lines[2]["command"], "books list");
    assert_eq!(lines[2]["empty"], true);
}

#[test]
fn books_show_records_how_many_books_it_looked_up_and_how_many_were_missing() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();

    shelf(home, &["books", "show", "1", "2", "99"]).code(1);
    shelf(home, &["books", "list"]).success();

    let lines = lines(home).unwrap();
    assert_eq!(
        lines[0]["facts"],
        json!({"counts": {"lookups": 3, "missing": 1}})
    );
    assert_eq!(lines[1].get("facts"), None);
}

/// The variable that turns shelf's usage log off, named after shelf as its
/// other variables are (ADR-0280).
const SWITCH: &str = "SHELF_USAGE_LOG";

#[test]
fn a_run_with_the_log_off_writes_nothing_and_creates_no_state_directory() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();

    shelf_with(home, &["books", "list"], &[(SWITCH, "off")]).success();

    assert!(!home.join("state").exists());
}

#[test]
fn every_off_value_turns_the_log_off() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();

    for value in [
        "0", "off", "false", "no", "OFF", "No", "disabled", " on", "on ", "y", "2",
    ] {
        shelf_with(home, &["books", "list"], &[(SWITCH, value)]).success();
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt as _;
        Command::new(env!("CARGO_BIN_EXE_shelf"))
            .args(["books", "list"])
            .env_clear()
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("XDG_STATE_HOME", home.join("state"))
            .env(SWITCH, std::ffi::OsStr::from_bytes(b"o\xffn"))
            .assert()
            .success();
    }

    assert!(!home.join("state").exists());
}

#[test]
fn an_unrecognised_value_turns_the_log_off_and_prints_nothing_on_stderr() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let on = tempfile::tempdir().unwrap();

    let off = shelf_with(home, &["books", "list", "--json"], &[(SWITCH, "disabled")]).success();
    let logged = shelf(on.path(), &["books", "list", "--json"]).success();

    assert_eq!(off.get_output().stderr, b"");
    assert_eq!(off.get_output().stdout, logged.get_output().stdout);
    assert!(!home.join("state").exists());
}

#[test]
fn a_run_with_the_log_off_prints_no_program_warning() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();

    let run = shelf_with(
        home,
        &["books", "list", "--json"],
        &[(SWITCH, "off"), ("SHELF_PROGRAM", "Flight Deck")],
    )
    .success();

    assert_eq!(run.get_output().stderr, b"");
    assert!(!home.join("state").exists());
}

#[test]
fn a_run_with_the_log_off_after_one_with_it_on_leaves_the_log_files_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let tool = home.join("state").join("shelf");
    let files = ["usage.jsonl", "usage.key", "usage.lock"];
    let read = || {
        files
            .map(|file| fs::read(tool.join(file)).unwrap())
            .to_vec()
    };

    shelf(home, &["books", "list"]).success();
    let before = read();
    shelf_with(home, &["books", "list"], &[(SWITCH, "off")]).success();

    assert_eq!(read(), before);
    assert_eq!(lines(home).unwrap().len(), 1);
}

#[test]
fn each_on_value_keeps_the_log_on() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let values = ["", "1", "on", "true", "yes", "ON", "True", "YES"];

    for value in values {
        shelf_with(home, &["books", "list"], &[(SWITCH, value)]).success();
    }

    assert_eq!(lines(home).unwrap().len(), values.len());
}

#[test]
fn a_run_with_the_log_on_still_writes_its_line() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();

    shelf(home, &["books", "list"]).success();

    assert_eq!(lines(home).unwrap().len(), 1);
}

#[test]
fn crumbkit_s_old_variable_and_another_tool_s_variable_leave_shelf_s_log_on() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();

    shelf_with(home, &["books", "list"], &[("CRUMBKIT_USAGE_LOG", "off")]).success();
    shelf_with(home, &["books", "list"], &[("READING_USAGE_LOG", "off")]).success();

    assert_eq!(lines(home).unwrap().len(), 2);
}
