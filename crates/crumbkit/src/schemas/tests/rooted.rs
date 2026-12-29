//! Tests that the `Next:` step of `schemas list` and the recovery of a
//! `schemas show` batch over the output budget run below the tool's help
//! root, and that a tool without one, or whose help root hides `schemas`,
//! keeps the calls from the clap root.

use std::ffi::OsString;
use std::process::ExitCode;

use clap::{Arg, ArgAction, Command};
use serde_json::{Value, json};

use super::{ROOTED, ROOTED_HELP, TOOL, args, rooted_tree, tree};
use crate::help::Help;
use crate::schemas::{SCHEMAS_LIST, SCHEMAS_SHOW, SchemasList, SchemasShow, documents, list, show};
use crate::view::{Selection, Table, View};
use crate::{Run, Sink, Tool, finish_to};

/// A budget that no schema of the test tools fits in, so `schemas show`
/// leaves out every id after the first.
const BUDGET: usize = 64;

/// A tool record with the help of [`ROOTED_HELP`] and a small budget.
const ROOTED_SMALL: Tool = Tool::new()
    .help(ROOTED_HELP)
    .output(crate::tool::Output::new().budget(BUDGET, "the tests print little"));

/// A tool record with the leaves of [`TOOL`], no help root and a small
/// budget.
const UNROOTED_SMALL: Tool = Tool::new()
    .help(Help::new().leaves(TOOL.get_help().get_leaves()))
    .output(crate::tool::Output::new().budget(BUDGET, "the tests print little"));

/// Returns `command` with a global `--json` flag, so the caller's words
/// that the recovery reruns can hold a word besides the ids.
fn with_json(command: Command) -> Command {
    command.arg(
        Arg::new("json")
            .long("json")
            .global(true)
            .action(ArgAction::SetTrue),
    )
}

/// Reports whether `err` holds the `Next:` step whose call is `call`, on
/// the line after the step's description.
fn names_next(err: &str, call: &str) -> bool {
    err.contains(&format!(
        "Next: Print the JSON Schema of each document.\n  {call}\n"
    ))
}

/// What `finish_to` returned and wrote.
struct Finished {
    code: ExitCode,
    out: String,
    err: String,
}

/// Returns the handle of a run of `tool` that parsed `words`, the words
/// after the program name, against `command`, in `view`.
fn run(tool: &Tool, command: Command, words: &[&str], view: View) -> Run {
    let words = words.iter().map(OsString::from).collect();
    Run::parsed(view, command, words, false, false, tool)
}

/// Runs `schemas list` of `tool` in its long text, which prints the
/// `Next:` step, and returns what it wrote.
fn list_text(tool: &Tool, command: Command, words: &[&str]) -> Finished {
    let mut output = run(tool, command, words, View::Text(Table::Long));
    let result = list(&mut output, tool, &args::<SchemasList>("list", &[]));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = finish_to(
        &mut Sink::new(&mut out, &mut err),
        output,
        SCHEMAS_LIST,
        result,
    );
    Finished {
        code: ExitCode::from(code),
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

/// Runs `schemas show` of `ids` with `tool` in JSON, as the caller's
/// `words` parsed against `command`, and returns the exit code and the
/// document it printed.
fn show_json(tool: &Tool, command: Command, words: &[&str], ids: &[&str]) -> (ExitCode, Value) {
    let mut output = run(tool, command, words, View::Json(Selection::Columns));
    let result = show(&mut output, tool, &args::<SchemasShow>("show", ids));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = finish_to(
        &mut Sink::new(&mut out, &mut err),
        output,
        SCHEMAS_SHOW,
        result,
    );
    let err = String::from_utf8(err).unwrap();
    assert!(!err.contains("left out a recovery"), "{err}");
    (ExitCode::from(code), serde_json::from_slice(&out).unwrap())
}

/// Returns the ids of every document that `tool` serves in `command`.
fn ids(tool: &Tool, command: &Command) -> Vec<String> {
    documents(command, tool)
        .iter()
        .map(|document| document.id().clone())
        .collect()
}

/// Returns the recovery of the last failure of `document`, which is the
/// over-budget failure of a cut batch.
fn last_recovery(document: &Value) -> &Value {
    let failures = document["failures"].as_array().unwrap();
    &failures.last().unwrap()["recovery"]
}

#[test]
fn schemas_list_in_a_tool_with_a_help_root_names_schemas_show_below_the_root() {
    let finished = list_text(&ROOTED, rooted_tree(), &["books", "schemas", "list"]);

    assert_eq!(finished.code, ExitCode::SUCCESS, "{}", finished.err);
    assert!(
        names_next(&finished.err, "shelf books schemas show <ID>..."),
        "{}{}",
        finished.out,
        finished.err
    );
}

#[test]
fn schemas_list_in_a_tool_without_a_help_root_names_schemas_show_from_the_clap_root() {
    let finished = list_text(&TOOL, tree(), &["schemas", "list"]);

    assert_eq!(finished.code, ExitCode::SUCCESS, "{}", finished.err);
    assert!(
        names_next(&finished.err, "shelf schemas show <ID>..."),
        "{}{}",
        finished.out,
        finished.err
    );
}

#[test]
fn schemas_list_names_schemas_show_from_the_clap_root_when_the_help_root_hides_it() {
    let hidden = rooted_tree().mut_subcommand("books", |books| {
        books.mut_subcommand("schemas", |schemas| schemas.hide(true))
    });

    let finished = list_text(&ROOTED, hidden, &["books", "schemas", "list"]);

    assert!(
        names_next(&finished.err, "shelf schemas show <ID>..."),
        "{}{}",
        finished.out,
        finished.err
    );
}

#[test]
fn a_cut_schemas_show_in_a_tool_with_a_help_root_reruns_the_caller_s_words_below_the_root() {
    let ids = ids(&ROOTED_SMALL, &rooted_tree());
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let words = [&["books", "schemas", "show", "--json"], ids.as_slice()].concat();

    let (code, document) = show_json(&ROOTED_SMALL, with_json(rooted_tree()), &words, &ids);

    assert_eq!(code, ExitCode::FAILURE);
    assert_eq!(
        last_recovery(&document),
        &json!({"kind": "run", "call": "shelf books schemas show --json <ID>...", "all": "left_out"})
    );
}

#[test]
fn a_cut_schemas_show_in_a_tool_with_a_help_root_fetches_below_the_root_without_the_caller_s_words()
{
    let ids = ids(&ROOTED_SMALL, &rooted_tree());
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();

    let (code, document) = show_json(&ROOTED_SMALL, rooted_tree(), &[], &ids);

    assert_eq!(code, ExitCode::FAILURE);
    assert_eq!(
        last_recovery(&document),
        &json!({"kind": "run", "call": "shelf books schemas show <ID>...", "all": "left_out"})
    );
}

/// The failure twin of
/// `a_cut_schemas_show_in_a_tool_with_a_help_root_fetches_below_the_root_without_the_caller_s_words`,
/// which runs the same call with `books schemas` visible.
///
/// Hiding `books schemas` hides both leaves of [`ROOTED_HELP`], so the
/// hidden tree serves one id, and the test asks for it twice so that the
/// budget cuts the batch.
#[test]
fn a_cut_schemas_show_fetches_from_the_clap_root_when_the_help_root_hides_schemas() {
    let hidden = rooted_tree().mut_subcommand("books", |books| {
        books.mut_subcommand("schemas", |schemas| schemas.hide(true))
    });
    let served = ids(&ROOTED_SMALL, &hidden);
    let ids = [served[0].as_str(), served[0].as_str()];

    let (code, document) = show_json(&ROOTED_SMALL, hidden, &[], &ids);

    assert_eq!(code, ExitCode::FAILURE);
    assert_eq!(
        last_recovery(&document),
        &json!({"kind": "run", "call": "shelf schemas show <ID>...", "all": "left_out"})
    );
}

#[test]
fn a_cut_schemas_show_in_a_tool_without_a_help_root_reruns_the_caller_s_words_from_the_clap_root() {
    let ids = ids(&UNROOTED_SMALL, &tree());
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let words = [&["schemas", "show", "--json"], ids.as_slice()].concat();

    let (code, document) = show_json(&UNROOTED_SMALL, with_json(tree()), &words, &ids);

    assert_eq!(code, ExitCode::FAILURE);
    assert_eq!(
        last_recovery(&document),
        &json!({"kind": "run", "call": "shelf schemas show --json <ID>...", "all": "left_out"})
    );
}

#[test]
fn a_cut_schemas_show_in_a_tool_without_a_help_root_fetches_from_the_clap_root_without_the_caller_s_words()
 {
    let ids = ids(&UNROOTED_SMALL, &tree());
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();

    let (code, document) = show_json(&UNROOTED_SMALL, tree(), &[], &ids);

    assert_eq!(code, ExitCode::FAILURE);
    assert_eq!(
        last_recovery(&document),
        &json!({"kind": "run", "call": "shelf schemas show <ID>...", "all": "left_out"})
    );
}
