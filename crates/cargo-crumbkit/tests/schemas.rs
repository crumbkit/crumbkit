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
fn run(args: &[&str]) -> Output {
    let home = tempfile::tempdir().unwrap();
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
        .stdin(Stdio::null());
    command.output().unwrap()
}

/// Returns standard output parsed as JSON, and panics with standard error
/// when the run did not exit with `code`.
fn json(args: &[&str], output: &Output, code: i32) -> Value {
    assert_eq!(
        output.status.code(),
        Some(code),
        "cargo-crumbkit crumbkit {}: the run must exit with {code}, and it wrote this to standard error:\n{}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

/// Returns the document ids that a `schemas list --json` document lists.
fn listed_ids(list: &Value) -> Vec<String> {
    list["data"]
        .as_array()
        .unwrap_or_else(|| panic!("schemas list prints no data array: {list}"))
        .iter()
        .map(|row| row["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn schemas_list_names_every_document_and_schemas_show_prints_the_schema_of_each() {
    let list_args = ["schemas", "list", "--json", "--full", "--all", "--no-input"];
    let list = json(&list_args, &run(&list_args), 0);
    let ids = listed_ids(&list);
    assert!(
        ids.iter().any(|id| id == "crumbkit/weigh/v1"),
        "schemas list must name the document that weigh prints, and it names {ids:?}"
    );

    let mut show_args = vec!["schemas", "show", "--json", "--"];
    show_args.extend(ids.iter().map(String::as_str));
    let shown = json(&show_args, &run(&show_args), 0);
    let shown_ids = listed_ids(&shown);
    assert_eq!(
        shown_ids, ids,
        "schemas show must print one schema for each id that schemas list names"
    );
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
    let output = run(&args);
    assert_eq!(
        output.status.code(),
        Some(1),
        "an unknown id must end the run with exit code 1, and stderr was:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        text.contains("schemas::not_found"),
        "the run must name the failure code schemas::not_found, and it printed:\n{text}"
    );
}
