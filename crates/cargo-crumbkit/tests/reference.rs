//! The test that keeps cargo-crumbkit's checked-in command reference in
//! step with the help of the built binary.
//!
//! crumbkit-test's `check_command_reference` runs `<binary> commands list`,
//! but cargo passes the subcommand's name as the first argument, so
//! cargo-crumbkit's commands sit under `crumbkit`. This test runs
//! `cargo-crumbkit crumbkit commands list --all --json --full` and renders
//! the output with crumbkit-markdown, as that check does.

use std::env;
use std::fs;
use std::process::Command;

/// The reference that cargo-crumbkit checks in.
const REFERENCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/commands.md");

/// The arguments that ask cargo-crumbkit for the document of every command.
const ARGS: [&str; 6] = ["crumbkit", "commands", "list", "--all", "--json", "--full"];

#[test]
fn the_checked_in_command_reference_matches_the_help_of_the_built_binary() {
    let line = format!("cargo-crumbkit {}", ARGS.join(" "));
    // The run gets a cleared environment and fresh XDG directories, as
    // `check_command_reference` gives it, so the person's configuration
    // cannot change the help.
    let xdg = tempfile::tempdir().unwrap();
    #[expect(
        clippy::disallowed_methods,
        reason = "the test runs the built binary as cargo runs a subcommand"
    )]
    let output = Command::new(env!("CARGO_BIN_EXE_cargo-crumbkit"))
        .args(ARGS)
        .env_clear()
        .env("HOME", xdg.path())
        .env("XDG_CONFIG_HOME", xdg.path().join("config"))
        .env("XDG_DATA_HOME", xdg.path().join("data"))
        .env("XDG_STATE_HOME", xdg.path().join("state"))
        .env("XDG_CACHE_HOME", xdg.path().join("cache"))
        .output()
        .unwrap_or_else(|error| panic!("{line}: the binary cannot start: {error}"));
    assert!(
        output.status.success(),
        "{line}: the run must exit with code 0, and it ends with {} after writing this to standard error:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let reference = crumbkit_markdown::render(&output.stdout)
        .unwrap_or_else(|error| panic!("{line}: the reference cannot be written: {error}"));

    // This compares the whole text and prints both texts when they differ.
    // It does less than snapbox, which crumbkit-test's golden checks use and
    // which prints a diff, because cargo-crumbkit does not depend on snapbox
    // and the reference changes only with the help.
    #[expect(
        clippy::disallowed_methods,
        reason = "the test reads `SNAPSHOTS` as crumbkit-test's golden checks do"
    )]
    let overwrite = env::var("SNAPSHOTS").as_deref() == Ok("overwrite");
    if overwrite {
        #[expect(
            clippy::disallowed_methods,
            reason = "the test owns the checked-in reference and writes it under `SNAPSHOTS=overwrite`"
        )]
        fs::write(REFERENCE, reference.text())
            .unwrap_or_else(|error| panic!("{line}: `{REFERENCE}` cannot be written: {error}"));
        return;
    }
    let checked_in = fs::read_to_string(REFERENCE).unwrap_or_else(|error| {
        panic!(
            "{line}: `{REFERENCE}` cannot be read: {error}, and \
             `SNAPSHOTS=overwrite cargo test -p cargo-crumbkit --test reference` writes it"
        )
    });
    assert!(
        checked_in == reference.text(),
        "{line}: `{REFERENCE}` differs from the reference of the built binary's help, and \
         `SNAPSHOTS=overwrite cargo test -p cargo-crumbkit --test reference` writes it again.\n\
         --- checked in\n{checked_in}\n--- rendered\n{}",
        reference.text()
    );
}
