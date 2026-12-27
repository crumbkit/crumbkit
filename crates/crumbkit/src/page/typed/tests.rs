use std::ffi::OsString;

use clap::{Arg, ArgAction, Command};

use super::{capped, every_one, every_row, paged};

fn words(text: &[&str]) -> Vec<OsString> {
    text.iter().map(OsString::from).collect()
}

#[test]
fn a_command_line_without_limit_or_all_is_not_paged() {
    assert!(!paged(&words(&["books", "list", "--long"])));
}

#[test]
fn limit_all_and_limit_with_an_equals_sign_each_page_the_command_line() {
    assert!(paged(&words(&["books", "list", "--all"])));
    assert!(paged(&words(&["books", "list", "--limit", "5"])));
    assert!(paged(&words(&["books", "list", "--limit=5"])));
}

#[test]
fn a_limit_after_a_double_dash_does_not_page_the_command_line() {
    assert!(!paged(&words(&["run", "--", "--limit", "5"])));
}

#[test]
fn every_one_adds_all_at_the_end() {
    assert_eq!(
        every_one("shelf", &words(&["books", "list"])),
        "shelf books list --all"
    );
}

#[test]
fn every_one_puts_all_in_place_of_a_limit_and_its_value() {
    assert_eq!(
        every_one(
            "shelf",
            &words(&["books", "list", "--limit", "5", "--long"])
        ),
        "shelf books list --all --long"
    );
    assert_eq!(
        every_one("shelf", &words(&["books", "list", "--limit=5"])),
        "shelf books list --all"
    );
}

#[test]
fn every_one_adds_all_before_a_double_dash() {
    assert_eq!(
        every_one("shelf", &words(&["run", "--", "echo"])),
        "shelf run --all -- echo"
    );
}

#[test]
fn every_one_keeps_a_path_that_a_message_would_quote() {
    assert_eq!(
        every_one(
            "shelf",
            &words(&["books", "list", "--from", "lists/old.txt"])
        ),
        "shelf books list --from lists/old.txt --all"
    );
}

#[test]
fn every_one_withholds_a_value_that_a_message_would_not_quote() {
    assert_eq!(
        every_one(
            "shelf",
            &words(&["books", "list", "--owner", "op://vault/item"])
        ),
        "shelf books list --owner (not quoted) --all"
    );
    assert_eq!(
        every_one(
            "shelf",
            &words(&["books", "list", "--owner=doe@example.org"])
        ),
        "shelf books list (not quoted) --all"
    );
}

/// Returns a tool whose `books list` takes `--limit` and `--all` and whose
/// `books show` takes neither.
fn shelf() -> Command {
    Command::new("shelf").subcommand(
        Command::new("books")
            .subcommand(
                Command::new("list")
                    .arg(Arg::new("limit").long("limit"))
                    .arg(Arg::new("all").long("all").action(ArgAction::SetTrue)),
            )
            .subcommand(Command::new("show")),
    )
}

#[test]
fn the_text_stops_at_20_rows_only_for_a_command_that_takes_limit_and_all() {
    assert!(capped(&shelf(), &words(&["books", "list"])));
    assert!(!capped(&shelf(), &words(&["books", "show"])));
}

#[test]
fn the_text_of_a_command_that_the_caller_paged_does_not_stop_at_20_rows() {
    assert!(!capped(&shelf(), &words(&["books", "list", "--all"])));
    assert!(!capped(
        &shelf(),
        &words(&["books", "list", "--limit", "30"])
    ));
}

#[test]
fn a_command_line_that_holds_all_names_no_command_that_prints_every_row() {
    assert_eq!(
        every_row("shelf", &words(&["books", "list", "--all"])),
        None
    );
    assert_eq!(
        every_row("shelf", &words(&["books", "list"])).as_deref(),
        Some("shelf books list --all")
    );
}
