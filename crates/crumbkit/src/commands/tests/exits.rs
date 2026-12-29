//! Tests for the exit codes that `commands list` shows: each row's codes
//! in JSON, and the note after the text table.

use clap::{Args as _, Command};

use super::{args, output, paths, tree};
use crate::commands::{COMMANDS_LIST, CommandsList, list};
use crate::help::Help;
use crate::tool::{Exit, Failures};
use crate::view::{Table, View};
use crate::{Run, Sink, Tool, finish_to};

/// A tool record with a code that every command returns and a code that only
/// `books list` returns.
const TOOL: Tool = Tool::new().failures(Failures::new().exits(&[
    Exit::new(3, "The catalogue was locked by another run."),
    Exit::new(124, "The download ran out of time.").commands(&[&["books", "list"]]),
]));

/// Returns the exit codes of each row that `words` list with `tool`, in
/// row order.
fn codes(tool: &Tool, words: &[&str]) -> Vec<(String, Vec<u64>)> {
    let rows = serde_json::to_value(list(&mut output(), tool, &args(words)).unwrap()).unwrap();
    paths(&rows)
        .into_iter()
        .zip(rows.as_array().unwrap())
        .map(|(path, row)| {
            let codes = row["exits"]
                .as_array()
                .unwrap()
                .iter()
                .map(|exit| exit["exit"].as_u64().unwrap())
                .collect();
            (path.to_owned(), codes)
        })
        .collect()
}

/// Returns what `finish_to` prints on the error writer for `commands list`
/// with `words` and `tool`, in the text of `--fields path`, which prints the
/// note that the default text leaves out.
fn notes(tool: &Tool, words: &[&str]) -> String {
    let mut output = output();
    output.set_view(View::Text(Table::Named(vec!["path".to_owned()])));
    let result = list(&mut output, tool, &args(words));
    let mut out = Vec::new();
    let mut err = Vec::new();
    let _ = finish_to(
        &mut Sink::new(&mut out, &mut err),
        output,
        COMMANDS_LIST,
        result,
    );
    String::from_utf8(err).unwrap()
}

#[test]
fn each_row_lists_the_tool_s_exit_codes_that_its_command_can_return() {
    assert_eq!(
        codes(&TOOL, &["books"]),
        [
            ("shelf books".to_owned(), vec![3]),
            ("shelf books list".to_owned(), vec![3, 124]),
            ("shelf books show".to_owned(), vec![3]),
        ]
    );
}

#[test]
fn a_row_of_a_tool_without_exit_codes_has_an_empty_list() {
    assert_eq!(
        codes(&Tool::new(), &["books", "list"]),
        [("shelf books list".to_owned(), vec![])]
    );
}

#[test]
fn an_exit_code_holds_its_number_and_its_meaning() {
    let rows = serde_json::to_value(list(&mut output(), &TOOL, &args(&["books", "list"])).unwrap())
        .unwrap();

    assert_eq!(
        rows[0]["exits"][1],
        serde_json::json!({ "exit": 124, "last": 124, "meaning": "The download ran out of time." })
    );
}

#[test]
fn a_range_of_exit_codes_holds_its_first_code_and_its_last_code() {
    const RANGE: Tool = Tool::new().failures(Failures::new().exits(&[Exit::range(
        3,
        125,
        "The test suite ended with its own code.",
    )]));

    let rows =
        serde_json::to_value(list(&mut output(), &RANGE, &args(&["books", "list"])).unwrap())
            .unwrap();

    assert_eq!(
        rows[0]["exits"][0],
        serde_json::json!({ "exit": 3, "last": 125, "meaning": "The test suite ended with its own code." })
    );
}

#[test]
fn the_row_schema_describes_each_field_of_an_exit_code_and_requires_it() {
    let rows = serde_json::to_value(list(&mut output(), &TOOL, &args(&["books", "list"])).unwrap())
        .unwrap();
    let schema = schemars::schema_for!(crate::commands::CommandRow);

    super::assert_fields_match(
        &rows[0]["exits"][0],
        &schema.as_value()["properties"]["exits"]["items"],
    );
    assert!(
        schema.as_value()["properties"]["exits"]["items"]["properties"]["meaning"]["description"]
            .is_string()
    );
}

#[test]
fn the_text_tables_last_note_on_standard_error_names_the_exit_codes_and_the_topic() {
    let printed = notes(&TOOL, &["books", "list"]);

    assert!(
        printed.ends_with(
            "Exit codes: 0, 1 and 2 apply to every command, and shelf adds 3 and 124. `shelf help exit-codes` describes them.\n"
        ),
        "{printed}"
    );
}

/// A tool record whose help root is `books`, as a cargo subcommand sets the
/// word that cargo passes it, with one exit code of its own.
const ROOTED: Tool = Tool::new()
    .help(Help::new().root(&["books"]))
    .failures(Failures::new().exits(&[Exit::new(3, "The catalogue was locked by another run.")]));

/// The test tree with `commands list` below `books` too, so the command
/// runs below the help root of [`ROOTED`].
fn rooted_tree() -> Command {
    tree().mut_subcommand("books", |books| {
        books.subcommand(
            Command::new("commands").subcommand(CommandsList::augment_args(Command::new("list"))),
        )
    })
}

/// Runs `commands list` with `words`, `tool` and the tree `command` in
/// text, and returns the exit code and what it wrote on standard error.
fn run_list(tool: &Tool, command: Command, words: &[&str]) -> (u8, String) {
    let mut output = Run::of(command);
    let result = list(&mut output, tool, &args(words));
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = finish_to(
        &mut Sink::new(&mut out, &mut err),
        output,
        COMMANDS_LIST,
        result,
    );
    (code, String::from_utf8(err).unwrap())
}

#[test]
fn an_unknown_word_in_a_tool_with_a_help_root_recovers_through_the_root_with_the_reached_prefix() {
    let (code, printed) = run_list(&ROOTED, rooted_tree(), &["books", "shw"]);

    assert_eq!(code, 1);
    assert_eq!(
        printed,
        "\
error: a word of PATH names no visible command below `shelf books`
  help:  run `shelf books commands list books`
  code:  shelf::commands::not_found
"
    );
}

#[test]
fn an_unknown_word_in_a_tool_without_a_help_root_keeps_its_recovery_from_the_clap_root() {
    let (_, printed) = run_list(&TOOL, rooted_tree(), &["books", "shw"]);

    assert!(
        printed.contains("  help:  run `shelf commands list books`\n"),
        "{printed}"
    );
}

#[test]
fn an_unknown_word_recovers_from_the_clap_root_when_the_help_root_has_no_commands_list() {
    let (_, printed) = run_list(&ROOTED, tree(), &["comets"]);

    assert!(
        printed.contains("  help:  run `shelf commands list`\n"),
        "{printed}"
    );
}

#[test]
fn a_known_word_in_a_tool_with_a_help_root_is_listed() {
    let (code, printed) = run_list(&ROOTED, rooted_tree(), &["books", "list"]);

    assert_eq!(code, 0, "{printed}");
}

#[test]
fn the_note_names_the_topic_with_the_command_line_of_the_tool_s_root() {
    let printed = notes(&ROOTED, &["books", "list"]);

    assert!(
        printed.ends_with(
            "Exit codes: 0, 1 and 2 apply to every command, and shelf books adds 3. `shelf books help exit-codes` describes them.\n"
        ),
        "{printed}"
    );
}
