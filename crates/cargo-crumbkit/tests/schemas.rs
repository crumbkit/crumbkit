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
    let line = format!("cargo-crumbkit crumbkit {}", args.join(" "));
    let output = run(args)?;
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
    let output = run(&args).unwrap();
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
