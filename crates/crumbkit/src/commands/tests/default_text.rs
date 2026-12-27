//! Tests that the default text of `commands list`, the table of groups or
//! the rows of a `PATH`, ends at its last row or at its count line, and that
//! the other views keep the exit-codes note after it.

use clap::{Args as _, Command};

use crate::commands::{COMMANDS_LIST, CommandsList, list};
use crate::view::{Selection, View};
use crate::{Run, Sink, Tool, finish_to};

/// The note that `commands list` prints after its rows outside its default
/// text, for a tool without exit codes of its own.
const NOTE: &str =
    "Exit codes: 0, 1 and 2 apply to every command. `shelf help exit-codes` describes them.\n";

/// Returns a tool with `groups` top-level groups: `commands`, which holds
/// `list`, and `groups - 1` groups of one command each, so the tree holds
/// `1 + 2 * groups` commands with the root.
fn shelf(groups: usize) -> Command {
    let root = Command::new("shelf")
        .disable_help_subcommand(true)
        .subcommand(
            Command::new("commands").subcommand(CommandsList::augment_args(Command::new("list"))),
        );
    (1..groups).fold(root, |root, index| {
        root.subcommand(Command::new(format!("group{index:02}")).subcommand(Command::new("show")))
    })
}

/// Runs `shelf commands list` followed by `words` in a tool with `groups`
/// groups, in `view` when one is given, and returns what it printed on
/// standard output and on standard error.
fn run(groups: usize, words: &[&str], view: Option<View>) -> (String, String) {
    let typed = ["shelf", "commands", "list"].iter().chain(words);
    let mut output = Run::new(
        crate::ViewFlags::new(),
        crate::DryRun::default(),
        shelf(groups),
        &Tool::new(),
        typed.clone(),
    )
    .unwrap();
    if let Some(view) = view {
        output.set_view(view);
    }
    let matches = shelf(groups).try_get_matches_from(typed).unwrap();
    let (_, matches) = matches.subcommand().unwrap();
    let (_, matches) = matches.subcommand().unwrap();
    let args = <CommandsList as clap::FromArgMatches>::from_arg_matches(matches).unwrap();
    let result = list(&mut output, &Tool::new(), &args);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = finish_to(
        &mut Sink::new(&mut out, &mut err),
        output,
        COMMANDS_LIST,
        result,
    );
    let err = String::from_utf8(err).unwrap();
    assert_eq!(code, 0, "{err}");
    (String::from_utf8(out).unwrap(), err)
}

#[test]
fn the_default_text_of_a_tool_with_exactly_20_groups_ends_at_its_last_row() {
    let (out, err) = run(20, &[], None);

    assert_eq!(out.lines().count(), 21, "{out}");
    assert!(out.ends_with("\ngroup19          1\n"), "{out}");
    assert_eq!(err, "");
}

#[test]
fn the_default_text_of_a_tool_with_21_groups_ends_at_its_count_line() {
    let (out, err) = run(21, &[], None);

    assert_eq!(out.lines().count(), 21, "{out}");
    assert_eq!(
        err,
        "20 of 21 groups; `shelf commands list --all` prints all 43 commands\n"
    );
}

#[test]
fn all_keeps_the_exit_codes_note_after_the_rows() {
    let (_, err) = run(21, &["--all"], None);

    assert_eq!(err, NOTE);
}

#[test]
fn a_typed_limit_keeps_the_exit_codes_note_after_the_count_line() {
    let (_, err) = run(21, &["--limit", "2"], None);

    assert_eq!(
        err,
        format!("2 of 43 commands; `shelf commands list --all` prints every one\n{NOTE}")
    );
}

#[test]
fn a_path_in_the_default_text_ends_at_the_last_command_without_the_exit_codes_note() {
    let (out, err) = run(21, &["group01"], None);

    assert_eq!(out.lines().count(), 3, "{out}");
    assert_eq!(err, "");
}

#[test]
fn a_path_with_all_keeps_the_exit_codes_note_after_the_rows() {
    let (_, err) = run(21, &["group01", "--all"], None);

    assert_eq!(err, NOTE);
}

#[test]
fn fields_keeps_the_exit_codes_note_after_the_rows() {
    let fields = crate::view::Table::Named(vec!["path".to_owned()]);
    let (_, err) = run(3, &[], Some(View::Text(fields)));

    assert_eq!(err, NOTE);
}

#[test]
fn json_still_lists_every_command_and_prints_nothing_on_standard_error() {
    let (out, err) = run(3, &[], Some(View::Json(Selection::Columns)));

    let document: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(document["data"].as_array().map(Vec::len), Some(7), "{out}");
    assert_eq!(err, "");
}
