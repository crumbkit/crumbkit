//! The run of the built binary that cargo-crumbkit's integration tests
//! share.
//!
//! cargo passes the subcommand's name as the first argument, so each run
//! starts with `crumbkit`, as `cargo-crumbkit crumbkit schemas list` does.
//! Each run gets a null standard input, a cleared environment and a fresh
//! home with its own XDG folders, so the person's configuration cannot
//! change the output.

// Each integration test file compiles this module into its own test crate
// and calls only part of it: reference.rs takes the command alone and runs
// it with its own timeout, so `run` and `run_with` are unused there.
#![allow(
    dead_code,
    reason = "each test crate that declares this module uses only part of it"
)]

use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

/// Returns the command that runs the built binary with `args` after
/// `crumbkit`, with a null standard input, a cleared environment and a
/// fresh home, together with that home, which must outlive the run.
pub(crate) fn command(args: &[&str]) -> Result<(Command, TempDir), String> {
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
    Ok((command, home))
}

/// Runs the built binary with `args` after `crumbkit`, as [`command`]
/// starts it, and returns what it wrote and exited with.
pub(crate) fn run(args: &[&str]) -> Result<Output, String> {
    run_with(args, &[])
}

/// Runs the built binary as [`run`] does, with the environment variables
/// `vars` set.
#[expect(
    clippy::disallowed_methods,
    reason = "a test runs the built binary and reads its whole output; the run still has no deadline of its own, so a hung binary holds the test until CI's job ends"
)]
pub(crate) fn run_with(args: &[&str], vars: &[(&str, &str)]) -> Result<Output, String> {
    let (mut command, _home) = command(args)?;
    command
        .envs(vars.iter().copied())
        .output()
        .map_err(|error| {
            format!(
                "cargo-crumbkit crumbkit {}: the binary cannot start: {error}",
                args.join(" ")
            )
        })
}
