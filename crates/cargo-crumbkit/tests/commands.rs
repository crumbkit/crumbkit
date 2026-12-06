//! The tests that cargo-crumbkit's built-in `commands list` names its
//! recovery through cargo's subcommand, because cargo-crumbkit's help root
//! is `crumbkit`.
//!
//! cargo passes the subcommand's name as the first argument, so each run
//! starts with `crumbkit`, as `cargo-crumbkit crumbkit commands list` does.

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

#[test]
fn commands_list_of_a_word_that_names_no_command_recovers_through_cargo_s_subcommand() {
    let output = run(&["commands", "list", "--json", "nope"]).unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(1), "{stderr}");
    let failure: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("standard output is not JSON: {error}\n{stderr}"));
    assert_eq!(failure["code"], "crumbkit::commands::not_found");
    assert_eq!(
        failure["recovery"],
        serde_json::json!({"kind": "run", "call": "cargo crumbkit commands list"}),
        "the recovery must run through cargo's subcommand: {failure}"
    );
}

/// `commands list` reads PATH from the clap root, `cargo`, so the admitted
/// path starts with the help root's word `crumbkit`.
#[test]
fn commands_list_of_a_path_that_names_a_command_exits_with_0() {
    let output = run(&["commands", "list", "--json", "crumbkit", "schemas"]).unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(0), "{stderr}");
    let listed: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("standard output is not JSON: {error}\n{stderr}"));
    assert!(
        listed["data"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()),
        "commands list crumbkit schemas must list the commands below schemas: {listed}"
    );
}
