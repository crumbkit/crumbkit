//! Tests for `commands list`, which exports one branch of a tool's command tree.

use std::process::ExitCode;

use clap::{Arg, ArgAction, ArgGroup, Args as _, Command};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Value, json};

use super::{COMMANDS_LIST, CommandRow, CommandsList, list};
use crate::help::{Example, Goal, Group, Help, Leaf};
use crate::view::{Selection, View};
use crate::{Document, Error, Listing, Row, Run, Sink, Tool, finish_to};

mod after_double_dash;
mod arguments;
mod built_in;
mod exits;
mod goals;
mod no_result;
mod value_hint;
mod value_optional;

/// A row type for the leaf whose columns the export lists.
#[derive(Serialize, JsonSchema)]
struct Book {
    /// The book's id.
    id: u32,
    /// The book's title.
    title: String,
    /// The year the book was first published.
    ///
    /// The year is the one on the title page.
    year: u16,
}

impl Row for Book {
    const COLUMNS: &'static [&'static str] = &["id", "title"];
    const LONG_COLUMNS: &'static [&'static str] = &["year"];
}

const BOOKS_LIST: Document<Vec<Book>> = Document::new("shelf", "books-list", 1, "The test rows.");

/// A tool record with one leaf, whose example has a word that needs quoting,
/// and a group for `books`, whose goals name its subcommands in an order of
/// their own and name the hidden `purge`, once beside a visible command and
/// once alone.
const TOOL: Tool = Tool::new().help(
    Help::new()
        .groups(&[Group::new(
            &["books"],
            &[
                Goal::new("Read", &["show", "purge", "list"]),
                Goal::new("Clean", &["purge"]),
            ],
        )])
        .leaves(&[Leaf::new(&["books", "list"])
            .examples(&[
                Example::new(&[], "Print the first page of books"),
                Example::new(&["--form", "short stories"], "Print the collections"),
            ])
            .document(BOOKS_LIST)]),
);

/// A tool with a global flag, a visible branch, a hidden branch, a hidden
/// argument and the `commands list` command, as `crumbkit::parse` returns
/// it with clap's generated `help` subcommand turned off.
fn tree() -> Command {
    Command::new("shelf")
        .about("Browse a catalogue")
        .version("1.0.0")
        .disable_help_subcommand(true)
        .arg(
            Arg::new(crate::ViewFlags::JSON_ID)
                .long("json")
                .global(true)
                .action(ArgAction::SetTrue)
                .help("Print JSON"),
        )
        .subcommand(
            Command::new("books")
                .about("Work with the books")
                .subcommand(
                    Command::new("list")
                        .about("List the books")
                        .arg(
                            Arg::new("limit")
                                .long("limit")
                                .short('n')
                                .value_name("N")
                                .default_value("4")
                                .help("Print at most N books")
                                .long_help("Print at most N books.\n\nThe default is 4."),
                        )
                        .arg(
                            Arg::new("form")
                                .long("form")
                                .action(ArgAction::Append)
                                .value_delimiter(',')
                                .value_parser(["novel", "short stories"]),
                        )
                        .arg(
                            Arg::new("trace")
                                .long("trace")
                                .hide(true)
                                .action(ArgAction::SetTrue),
                        ),
                )
                .subcommand(
                    Command::new("show")
                        .about("Show books")
                        .arg(Arg::new("ids").value_name("ID").num_args(1..=100))
                        .arg(Arg::new("from").long("from").value_name("FILE"))
                        .group(ArgGroup::new("source").args(["ids", "from"]).required(true)),
                )
                .subcommand(
                    Command::new("purge")
                        .about("Remove every book")
                        .hide(true)
                        .subcommand(Command::new("all")),
                ),
        )
        .subcommand(
            Command::new("commands")
                .about("Explore the commands")
                .subcommand(CommandsList::augment_args(
                    Command::new("list").about("List a branch of commands"),
                )),
        )
}

/// Returns the handle of a run of the tool with every view flag off.
fn output() -> Run {
    Run::of(tree())
}

/// Returns the handle of a run of `shelf commands list` followed by
/// `words`, as `parse` returns it, so the run knows what the caller typed.
fn typed(words: &[&str]) -> Run {
    let args = ["shelf", "commands", "list"].iter().chain(words);
    Run::new(
        crate::ViewFlags::new(),
        crate::DryRun::default(),
        tree(),
        &TOOL,
        args,
    )
    .unwrap()
}

/// Returns the handle of a run that prints JSON, whose rows the tests read.
fn json() -> Run {
    let mut run = output();
    run.set_view(View::Json(Selection::Columns));
    run
}

/// Parses `words` after `shelf commands list` into the command's arguments.
fn args(words: &[&str]) -> CommandsList {
    let mut command = tree();
    let matches = command
        .try_get_matches_from_mut(["shelf", "commands", "list"].iter().chain(words))
        .unwrap();
    let (_, matches) = matches.subcommand().unwrap();
    let (_, matches) = matches.subcommand().unwrap();
    <CommandsList as clap::FromArgMatches>::from_arg_matches(matches).unwrap()
}

/// Lists the branch that `words` name and returns the listing as JSON.
fn listed(words: &[&str]) -> Value {
    serde_json::to_value(list(&mut json(), &TOOL, &args(words)).unwrap()).unwrap()
}

/// Returns the path of each row of `rows`.
fn paths(rows: &Value) -> Vec<&str> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|row| row["path"].as_str().unwrap())
        .collect()
}

/// Returns the row whose path is `path`.
fn row<'a>(rows: &'a Value, path: &str) -> &'a Value {
    rows.as_array()
        .unwrap()
        .iter()
        .find(|row| row["path"] == path)
        .unwrap()
}

/// Returns the names of the arguments of the row whose path is `path`.
fn argument_names<'a>(rows: &'a Value, path: &str) -> Vec<&'a str> {
    row(rows, path)["arguments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|argument| argument["name"].as_str().unwrap())
        .collect()
}

/// What `finish_to` returned and wrote.
struct Finished {
    code: ExitCode,
    out: String,
    err: String,
}

/// Lists the branch that `words` name with `output`, and finishes the
/// result into memory as a tool's handler does.
fn finish(mut output: Run, words: &[&str]) -> Finished {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let result: Result<Listing<CommandRow>, Error> = list(&mut output, &TOOL, &args(words));
    let code = finish_to(
        &mut Sink::new(&mut out, &mut err),
        output,
        COMMANDS_LIST,
        result,
    );
    Finished {
        code: ExitCode::from(code),
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

#[test]
fn a_path_lists_its_command_and_then_each_visible_command_below_it_depth_first() {
    let rows = listed(&["books"]);

    assert_eq!(
        paths(&rows),
        ["shelf books", "shelf books list", "shelf books show"]
    );
}

#[test]
fn no_path_lists_the_whole_tree_and_leaves_out_a_hidden_command_and_everything_below_it() {
    let rows = listed(&[]);

    assert_eq!(
        paths(&rows),
        [
            "shelf",
            "shelf books",
            "shelf books list",
            "shelf books show",
            "shelf commands",
            "shelf commands list",
        ]
    );
}

#[test]
fn a_path_resolves_an_alias_to_the_command_s_real_name() {
    let mut output = Run::of(tree().mut_subcommand("books", |books| books.alias("book")));
    let listing = list(&mut output, &TOOL, &args(&["book", "show"])).unwrap();
    let rows = serde_json::to_value(listing).unwrap();

    assert_eq!(paths(&rows), ["shelf books show"]);
}

#[test]
fn a_row_leaves_out_hidden_arguments_and_the_help_and_version_flags() {
    let rows = listed(&[]);

    assert_eq!(argument_names(&rows, "shelf"), ["--json"]);
    assert_eq!(
        argument_names(&rows, "shelf books list"),
        ["--limit", "--form"]
    );
}

#[test]
fn a_global_argument_is_listed_once_on_the_command_that_defines_it() {
    let rows = listed(&[]);

    let listed_json: Vec<&str> = rows
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| {
            row["arguments"]
                .as_array()
                .unwrap()
                .iter()
                .any(|argument| argument["name"] == "--json")
        })
        .map(|row| row["path"].as_str().unwrap())
        .collect();
    assert_eq!(listed_json, ["shelf"]);
    assert_eq!(row(&rows, "shelf")["arguments"][0]["global"], true);
}

#[test]
fn a_branch_lists_the_global_arguments_of_the_commands_above_it_once_on_its_first_row() {
    let rows = listed(&["books"]);

    assert_eq!(argument_names(&rows, "shelf books"), ["--json"]);
    assert_eq!(row(&rows, "shelf books")["arguments"][0]["global"], true);
    assert_eq!(
        argument_names(&rows, "shelf books list"),
        ["--limit", "--form"]
    );
    assert_eq!(
        argument_names(&rows, "shelf books show"),
        ["<ID>", "--from"]
    );
}

#[test]
fn one_of_names_visible_required_group_members_and_conflicts_of_required_arguments() {
    let command = Command::new("show")
        .arg(Arg::new("ids").value_name("ID").num_args(1..=100))
        .arg(Arg::new("from").long("from"))
        .arg(Arg::new("stdin").long("stdin").hide(true))
        .arg(Arg::new("quiet").long("quiet").conflicts_with("from"))
        .arg(
            Arg::new("all")
                .long("all")
                .required(true)
                .conflicts_with_all(["quiet", "stdin"]),
        )
        .group(
            ArgGroup::new("source")
                .args(["ids", "from", "stdin"])
                .required(true),
        )
        .group(ArgGroup::new("loose").args(["ids", "quiet"]));
    let row = CommandRow::new("shelf", &["show"], &command, None, &Tool::new(), false);
    let row = serde_json::to_value(row).unwrap();

    let one_of: Value = row["arguments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|argument| argument["one_of"].clone())
        .collect();
    assert_eq!(one_of, json!([["--from"], ["<ID>"], [], ["--quiet"]]));
}

#[test]
fn a_row_holds_its_leaf_s_examples_as_quoted_command_lines_and_its_columns() {
    let rows = listed(&["books", "list"]);

    assert_eq!(
        rows,
        json!([{
            "path": "shelf books list",
            "about": "List the books",
            "long_about": null,
            "arguments": row(&rows, "shelf books list")["arguments"],
            "examples": [
                {
                    "command": "shelf books list",
                    "about": "Print the first page of books",
                },
                {
                    "command": "shelf books list --form 'short stories'",
                    "about": "Print the collections",
                },
            ],
            "columns": [
                { "name": "id", "long": false, "description": "The book's id." },
                { "name": "title", "long": false, "description": "The book's title." },
                {
                    "name": "year",
                    "long": true,
                    "description": "The year the book was first published.",
                },
            ],
            "form": "document",
            "line": null,
            "children": null,
            "children_help": null,
            "exits": [],
            "effects": null,
            "writes": null,
            "built_in": false,
        }])
    );
}

#[test]
fn a_command_without_a_leaf_has_no_examples_and_no_columns() {
    let rows = listed(&["books", "show"]);

    assert_eq!(rows[0]["examples"], json!([]));
    assert_eq!(rows[0]["columns"], json!([]));
}

#[test]
fn the_rows_are_the_same_from_the_command_that_parse_returns_after_it_added_help_lines() {
    let words = ["shelf", "books", "list"];
    let mut sink = Sink::new(Vec::new(), Vec::new());
    let parsed = crate::parse::tests::parse_tree_to::<()>(&mut sink, tree(), &TOOL, words);
    let ((), mut from_parse) = parsed.ok().unwrap();
    from_parse.set_view(View::Json(Selection::Columns));

    let rows = list(&mut from_parse, &TOOL, &args(&[])).unwrap();

    assert_eq!(rows.rows().len(), 6);
    assert_eq!(rows, list(&mut json(), &TOOL, &args(&[])).unwrap());
}

#[test]
fn the_limit_keeps_the_first_rows_and_the_total_counts_the_whole_branch() {
    let finished = finish(typed(&["--limit", "2"]), &["--limit", "2"]);

    let expected = "\
PATH         ABOUT
shelf        Browse a catalogue
shelf books  Work with the books
";
    assert_eq!(finished.code, ExitCode::SUCCESS);
    assert_eq!(finished.out, expected);
    assert_eq!(
        finished.err,
        "2 of 6 commands; `shelf commands list --all` prints every one\n\
         Exit codes: 0, 1 and 2 apply to every command. `shelf help exit-codes` describes them.\n"
    );
}

#[test]
fn a_path_that_names_no_command_fails_and_its_recovery_lists_the_longest_visible_prefix() {
    let finished = finish(output(), &["books", "shw", "all"]);

    let expected = "\
error: a word of PATH names no visible command below `shelf books`
  help:  run `shelf commands list books`
  code:  shelf::commands::not_found
";
    assert_eq!(finished.code, ExitCode::FAILURE);
    assert_eq!(finished.err, expected);
}

#[test]
fn a_path_that_names_a_hidden_command_fails_as_one_that_names_no_command() {
    let finished = finish(output(), &["books", "purge", "all"]);

    let expected = "\
error: a word of PATH names no visible command below `shelf books`
  help:  run `shelf commands list books`
  code:  shelf::commands::not_found
";
    assert_eq!(finished.err, expected);
}

#[test]
fn a_path_whose_first_word_names_no_command_names_the_tool_and_recovers_with_the_whole_tree() {
    let finished = finish(output(), &["comets"]);

    let expected = "\
error: a word of PATH names no visible command below `shelf`
  help:  run `shelf commands list`
  code:  shelf::commands::not_found
";
    assert_eq!(finished.err, expected);
}

#[test]
fn the_failure_never_repeats_the_word_that_names_no_command() {
    let mut json = output();
    json.set_view(View::Json(Selection::Columns));

    for output in [output(), json] {
        let finished = finish(output, &["books", "zqx@example.com"]);
        let printed = finished.out + &finished.err;

        assert!(printed.contains("below `shelf books`"), "{printed}");
        assert!(!printed.contains("zqx@example.com"), "{printed}");
    }
}

#[test]
fn the_failure_names_the_real_name_of_an_alias_before_the_unknown_word() {
    let output = Run::of(tree().mut_subcommand("books", |books| books.alias("book")));

    let finished = finish(output, &["book", "shw"]);

    assert!(
        finished
            .err
            .starts_with("error: a word of PATH names no visible command below `shelf books`\n")
    );
}

#[test]
fn path_returns_the_words_of_path_in_order() {
    assert_eq!(args(&["books", "show"]).path(), ["books", "show"]);
}

#[test]
fn the_recovery_has_no_next_step_when_the_runtime_tree_hides_commands_list() {
    let output = Run::of(tree().mut_subcommand("commands", |commands| commands.hide(true)));

    let finished = finish(output, &["comets"]);

    assert!(
        finished
            .err
            .contains("help:  no next step: the suggested command is not available\n")
    );
}

#[test]
fn the_row_schema_lists_every_field_that_a_row_serializes_and_requires_all_but_goals_prints_no_result_and_value_optional()
 {
    let rows = listed(&["books"]);
    let schema = schemars::schema_for!(CommandRow);
    let schema = schema.as_value();
    let group = row(&rows, "shelf books");
    let leaf = row(&rows, "shelf books list");
    let mut group_keys = keys(group);
    group_keys.push("prints_no_result");
    group_keys.sort_unstable();

    // The tests in `no_result` show a row with `prints_no_result`.
    assert_eq!(group_keys, keys(&schema["properties"]));
    assert_eq!(keys(leaf), required(schema));
    assert_fields_match(&group["goals"][0], &schema["properties"]["goals"]["items"]);
    // The tests in `value_optional` show an argument with `value_optional`.
    let argument = &schema["properties"]["arguments"]["items"];
    let mut argument_keys = keys(&leaf["arguments"][0]);
    assert_eq!(argument_keys, required(argument));
    argument_keys.push("value_optional");
    argument_keys.sort_unstable();
    assert_eq!(argument_keys, keys(&argument["properties"]));
    assert_fields_match(
        &leaf["examples"][0],
        &schema["properties"]["examples"]["items"],
    );
    assert_fields_match(
        &leaf["columns"][0],
        &schema["properties"]["columns"]["items"],
    );
}

/// Returns the keys of the object `value`, sorted.
fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

/// Returns the names that the object schema `schema` requires, sorted.
fn required(schema: &Value) -> Vec<&str> {
    let mut required: Vec<&str> = schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap())
        .collect();
    required.sort_unstable();
    required
}

/// Asserts that the keys of the object `value` are exactly the properties
/// of the object schema `schema`, and that the schema requires each.
fn assert_fields_match(value: &Value, schema: &Value) {
    assert_eq!(keys(value), keys(&schema["properties"]));
    assert_eq!(keys(value), required(schema));
}

#[test]
fn the_checked_in_schema_matches_the_commands_document_schema() {
    let generated = crate::schemas::document_schema(COMMANDS_LIST);
    let generated = serde_json::to_string_pretty(&generated).unwrap() + "\n";

    let checked_in = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/commands-list-v1.json"
    ));
    assert_eq!(
        checked_in, generated,
        "schemas/commands-list-v1.json differs from the generated schema; replace the file with the generated schema"
    );
}

#[test]
fn the_schema_describes_path_with_the_text_of_its_help() {
    let schema = schemars::schema_for!(CommandsList).to_value();
    let command = CommandsList::augment_args(Command::new("list"));
    let path = command
        .get_arguments()
        .find(|arg| arg.get_id() == "path")
        .unwrap();

    assert_eq!(
        schema["properties"]["path"]["description"],
        path.get_help().unwrap().to_string()
    );
}

#[test]
fn the_checked_in_full_schema_matches_the_commands_document_with_every_field() {
    let generated = crate::schemas::full_document_schema(COMMANDS_LIST);
    let generated = serde_json::to_string_pretty(&generated).unwrap() + "\n";
    let checked_in = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/full/commands-list-v1.json"
    ));

    assert_eq!(
        checked_in, generated,
        "schemas/full/commands-list-v1.json differs from the generated schema; replace the file with the generated schema"
    );
}

#[test]
fn the_default_text_prints_one_row_for_each_top_level_group() {
    let finished = finish(typed(&[]), &[]);

    let expected = "\
GROUP     COMMANDS  ABOUT
books            2  Work with the books
commands         1  Explore the commands
";
    assert_eq!(finished.code, ExitCode::SUCCESS);
    assert_eq!(finished.out, expected);
    assert_eq!(
        finished.err,
        "Exit codes: 0, 1 and 2 apply to every command. `shelf help exit-codes` describes them.\n"
    );
}

#[test]
fn all_prints_one_row_for_each_command_in_text() {
    let finished = finish(typed(&["--all"]), &["--all"]);

    assert!(finished.out.starts_with("PATH "), "{}", finished.out);
    assert_eq!(finished.out.lines().count(), 7);
}

#[test]
fn the_default_text_run_still_returns_the_rows_of_the_branch() {
    let listing = list(&mut typed(&[]), &TOOL, &args(&[])).unwrap();

    let rows = serde_json::to_value(listing).unwrap();
    assert_eq!(paths(&rows).len(), 6, "{rows}");
}
