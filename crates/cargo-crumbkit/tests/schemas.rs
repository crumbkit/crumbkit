//! The tests that cargo-crumbkit answers the calls that a tool browser such
//! as flightdeck makes when it loads a crumbkit tool: `schemas list` with
//! every page, then `schemas show` of every id that the list names.
//!
//! cargo passes the subcommand's name as the first argument, so each run
//! starts with `crumbkit`, as `cargo-crumbkit crumbkit schemas list` does.

use std::process::{Command, Output, Stdio};

use serde_json::Value;

/// Runs the built binary with `args` after `crumbkit`, with a null standard
/// input, a cleared environment and a fresh home, so the person's
/// configuration cannot change the output.
fn run(args: &[&str]) -> Result<Output, String> {
    run_with(args, &[])
}

/// Runs the built binary as [`run`] does, with the environment variables
/// `vars` set.
fn run_with(args: &[&str], vars: &[(&str, &str)]) -> Result<Output, String> {
    let home = tempfile::tempdir().map_err(|error| format!("no temporary home: {error}"))?;
    #[expect(
        clippy::disallowed_methods,
        reason = "the test runs the built binary as cargo runs a subcommand"
    )]
    let mut command = Command::new(env!("CARGO_BIN_EXE_cargo-crumbkit"));
    command
        .arg("crumbkit")
        .args(args)
        .env_clear()
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join("config"))
        .env("XDG_DATA_HOME", home.path().join("data"))
        .env("XDG_STATE_HOME", home.path().join("state"))
        .env("XDG_CACHE_HOME", home.path().join("cache"))
        .envs(vars.iter().copied())
        .stdin(Stdio::null());
    command.output().map_err(|error| {
        format!(
            "cargo-crumbkit crumbkit {}: the binary cannot start: {error}",
            args.join(" ")
        )
    })
}

/// Returns standard output parsed as JSON, or a problem that holds standard
/// error when the run did not exit with `code`.
fn json(args: &[&str], code: i32) -> Result<Value, String> {
    json_with(args, &[], code)
}

/// Returns standard output parsed as JSON as [`json`] does, for a run with
/// the environment variables `vars` set.
fn json_with(args: &[&str], vars: &[(&str, &str)], code: i32) -> Result<Value, String> {
    let line = format!("cargo-crumbkit crumbkit {}", args.join(" "));
    let output = run_with(args, vars)?;
    if output.status.code() != Some(code) {
        return Err(format!(
            "{line}: the run must exit with {code}, and it ends with {} after writing this to standard error:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("{line}: standard output is not JSON: {error}"))
}

/// Returns the document ids that the `data` rows of a `schemas list` or
/// `schemas show` document hold.
fn listed_ids(document: &Value) -> Result<Vec<String>, String> {
    document["data"]
        .as_array()
        .ok_or_else(|| format!("the document has no data array: {document}"))?
        .iter()
        .map(|row| {
            row["id"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("a row has no id: {row}"))
        })
        .collect()
}

#[test]
fn schemas_list_names_every_document_and_schemas_show_prints_the_schema_of_each() {
    let list_args = ["schemas", "list", "--json", "--full", "--all", "--no-input"];
    let list = json(&list_args, 0).unwrap();
    let ids = listed_ids(&list).unwrap();
    assert!(
        ids.iter().any(|id| id == "crumbkit/weigh/v1"),
        "schemas list must name the document that weigh prints, and it names {ids:?}"
    );

    let mut show_args = vec!["schemas", "show", "--json", "--"];
    show_args.extend(ids.iter().map(String::as_str));
    let shown = json(&show_args, 0).unwrap();
    let shown_ids = listed_ids(&shown).unwrap();
    assert_eq!(
        shown_ids, ids,
        "schemas show must print one row for each id that schemas list names"
    );
    for row in shown["data"].as_array().unwrap() {
        let schema = &row["schema"];
        assert!(
            schema
                .as_object()
                .is_some_and(|fields| fields.contains_key("$schema")),
            "schemas show must print a JSON Schema for {}, and it printed {schema}",
            row["id"]
        );
    }
}

#[test]
fn schemas_show_of_an_id_that_names_no_document_exits_with_1_and_names_the_failure() {
    let args = [
        "schemas",
        "show",
        "--json",
        "--",
        "crumbkit/no-such-document/v1",
    ];
    let shown = json(&args, 1).unwrap();
    assert_eq!(
        shown["data"].as_array().map(Vec::len),
        Some(0),
        "an unknown id must print no schema, and the run printed {shown}"
    );
    let failures = shown["failures"].as_array().unwrap();
    assert_eq!(failures.len(), 1, "one id must give one failure: {shown}");
    assert_eq!(failures[0]["key"], "crumbkit/no-such-document/v1");
    assert_eq!(failures[0]["code"], "crumbkit::schemas::not_found");
    assert_eq!(
        failures[0]["message"],
        "cargo crumbkit has no document crumbkit/no-such-document/v1"
    );
    assert_eq!(
        failures[0]["recovery"],
        serde_json::json!({"kind": "run", "call": "cargo crumbkit schemas list"}),
        "the recovery must run through cargo's subcommand: {shown}"
    );
}

#[test]
fn schemas_show_of_an_unknown_id_prints_no_warning_that_it_left_out_its_recovery() {
    let args = [
        "schemas",
        "show",
        "--json",
        "--",
        "crumbkit/no-such-document/v1",
    ];
    let output = run(&args).unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(!stderr.contains("left out a recovery"), "{stderr}");
}

#[test]
fn schemas_show_of_a_known_id_exits_with_0_and_prints_no_failure() {
    let args = ["schemas", "show", "--json", "--", "crumbkit/weigh/v1"];
    let shown = json(&args, 0).unwrap();

    assert_eq!(listed_ids(&shown).unwrap(), ["crumbkit/weigh/v1"]);
}

#[test]
fn schemas_list_names_schemas_show_through_cargo_s_subcommand_as_its_next_step() {
    let output = run(&["schemas", "list"]).unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(
        stderr.contains(
            "Next: Print the JSON Schema of each document.\n  cargo crumbkit schemas show <ID>...\n"
        ),
        "schemas list must name schemas show through cargo's subcommand, and it wrote:\n{stderr}"
    );
}

/// Returns the arguments of `schemas show --json` of every id that
/// `schemas list` names, with the ids after `--`, or a problem when the list
/// fails or names fewer than two ids.
fn show_every_id() -> Result<Vec<String>, String> {
    let list_args = ["schemas", "list", "--json", "--full", "--all", "--no-input"];
    let ids = listed_ids(&json(&list_args, 0)?)?;
    if ids.len() < 2 {
        return Err(format!("schemas list must name several ids: {ids:?}"));
    }
    Ok(["schemas", "show", "--json", "--"]
        .into_iter()
        .map(str::to_owned)
        .chain(ids)
        .collect())
}

#[test]
fn schemas_show_over_the_output_budget_recovers_through_cargo_s_subcommand() {
    let args = show_every_id().unwrap();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    let shown = json_with(&args, &[("CRUMBKIT_OUTPUT_BUDGET", "2000")], 1).unwrap();

    let failures = shown["failures"].as_array().unwrap();
    let recovery = &failures.last().unwrap()["recovery"];
    assert_eq!(recovery["kind"], "run", "{shown}");
    assert_eq!(recovery["all"], "left_out", "{shown}");
    assert!(
        recovery["call"]
            .as_str()
            .is_some_and(|call| call.starts_with("cargo crumbkit schemas show ")),
        "the recovery must fetch the ids left out through cargo's subcommand: {shown}"
    );
}

#[test]
fn schemas_show_within_the_output_budget_exits_with_0() {
    let args = show_every_id().unwrap();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    let shown = json_with(&args, &[("CRUMBKIT_OUTPUT_BUDGET", "10000000")], 0).unwrap();

    assert_eq!(
        shown["failures"].as_array().map(Vec::len),
        Some(0),
        "{shown}"
    );
}
