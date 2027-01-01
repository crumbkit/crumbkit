//! Tests for `ask_for_help`, which turns the word `help` into `--help`.

use std::ffi::OsString;
use std::process::ExitCode;

use clap::{Arg, Command};

use super::ask_for_help;
use crate::parse::tests::parse_tree_to;
use crate::{Sink, Tool};

fn tree() -> Command {
    Command::new("tool")
        .subcommand_required(true)
        .arg(
            Arg::new("units")
                .long("units")
                .short('u')
                .value_name("UNIT")
                .global(true),
        )
        .subcommand(Command::new("planets").subcommand(Command::new("show")))
}

fn page(line: &[&str]) -> String {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let result = parse_tree_to::<()>(
        &mut Sink::new(&mut out, &mut err),
        tree(),
        &Tool::new(),
        line,
    );

    assert_eq!(result.err().map(ExitCode::from), Some(ExitCode::SUCCESS));
    assert_eq!(String::from_utf8(err).unwrap(), "");
    String::from_utf8(out).unwrap()
}

fn asked(command: &Command, line: &[&str], position: usize) -> Vec<OsString> {
    let mut args = words(line);
    ask_for_help(command, &mut args, position);
    args
}

fn words(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

#[test]
fn help_goes_after_the_last_command_word_and_before_the_flags() {
    assert_eq!(
        asked(
            &Command::new("tool"),
            &["tool", "help", "planets", "show", "--json"],
            1
        ),
        words(&["tool", "planets", "show", "--help", "--json"])
    );
}

#[test]
fn help_goes_where_the_help_word_was_when_only_flags_follow_it() {
    assert_eq!(
        asked(
            &Command::new("tool"),
            &["tool", "planets", "help", "--json", "--long"],
            2
        ),
        words(&["tool", "planets", "--help", "--json", "--long"])
    );
}

#[test]
fn help_goes_at_the_end_when_the_line_ends_with_a_command_word() {
    assert_eq!(
        asked(
            &Command::new("tool"),
            &["tool", "planets", "help", "show"],
            2
        ),
        words(&["tool", "planets", "show", "--help"])
    );
}

#[test]
fn help_goes_before_a_double_dash_and_leaves_the_words_after_it_untouched() {
    assert_eq!(
        asked(
            &Command::new("tool"),
            &["tool", "help", "planets", "--json", "--", "show", "-x"],
            1
        ),
        words(&["tool", "planets", "--help", "--json", "--", "show", "-x"])
    );
    assert_eq!(
        asked(&Command::new("tool"), &["tool", "help", "--", "planets"], 1),
        words(&["tool", "--help", "--", "planets"])
    );
}

#[test]
fn the_words_before_the_help_word_stay_where_they_are() {
    assert_eq!(
        asked(
            &Command::new("tool"),
            &["tool", "--json", "planets", "help"],
            3
        ),
        words(&["tool", "--json", "planets", "--help"])
    );
}

#[test]
fn help_goes_before_the_separate_value_of_an_option_after_the_command_words() {
    assert_eq!(
        asked(
            &tree(),
            &["tool", "help", "planets", "--units", "metric"],
            1
        ),
        words(&["tool", "planets", "--help", "--units", "metric"])
    );
    assert_eq!(
        asked(
            &tree(),
            &["tool", "planets", "-u", "metric", "help", "show"],
            4
        ),
        words(&["tool", "planets", "-u", "metric", "show", "--help"])
    );
}

#[test]
fn help_followed_only_by_an_option_and_its_value_prints_the_root_s_help() {
    assert_eq!(
        page(&["tool", "help", "--units", "metric"]),
        page(&["tool", "--help"])
    );
}

#[test]
fn a_word_after_a_double_dash_stays_as_typed() {
    assert_eq!(
        asked(&tree(), &["tool", "help", "--", "orbits"], 1),
        words(&["tool", "--help", "--", "orbits"])
    );
}
