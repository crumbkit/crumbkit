use std::ffi::OsString;

use clap::Command;

use super::shell::Shell;
use super::{COMPLETION_PRINT, print_in};
use crate::schemas::{document_schema, full_document_schema};

fn shelf() -> Command {
    Command::new("shelf").subcommand(Command::new("books"))
}

#[test]
fn print_prints_the_registration_of_the_shell_that_the_shell_variable_names() {
    let shell_var = OsString::from("/usr/bin/fish");

    let prose = print_in(&shelf(), None, Some(&shell_var), "COMPLETE").unwrap();

    assert_eq!(prose.value().shell, Shell::Fish);
    assert!(
        prose.value().text.starts_with("complete --keep-order"),
        "{}",
        prose.value().text
    );
}

#[test]
fn print_serves_elvish_and_powershell_too() {
    for shell in [Shell::Elvish, Shell::Powershell] {
        let prose = print_in(&shelf(), Some(shell), None, "COMPLETE").unwrap();

        assert!(prose.value().text.contains("COMPLETE"));
    }
}

#[test]
fn print_refuses_an_unset_shell() {
    let refused = print_in(&shelf(), None, None, "COMPLETE").unwrap_err();

    assert_eq!(refused.failure().code(), crate::codes::SHELL_UNSET);
}

#[test]
fn the_checked_in_schema_matches_completion_print() {
    let generated = document_schema(COMPLETION_PRINT);
    let checked_in = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/completion-print-v1.json"
    ));
    let generated = serde_json::to_string_pretty(&generated).unwrap() + "\n";
    assert_eq!(
        checked_in, generated,
        "schemas/completion-print-v1.json differs from the generated schema"
    );
}

#[test]
fn completion_print_has_one_schema_with_and_without_every_field() {
    assert_eq!(
        full_document_schema(COMPLETION_PRINT),
        document_schema(COMPLETION_PRINT)
    );
}
