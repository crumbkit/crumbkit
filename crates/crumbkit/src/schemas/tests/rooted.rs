//! Tests that the `Next:` step of `schemas list` runs below the tool's help
//! root, and that a tool without one, or whose help root hides `schemas`,
//! keeps the call from the clap root.

use std::ffi::OsString;
use std::process::ExitCode;

use clap::Command;

use super::{ROOTED, TOOL, args, rooted_tree, tree};
use crate::schemas::{SCHEMAS_LIST, SchemasList, list};
use crate::view::{Table, View};
use crate::{Run, Sink, Tool, finish_to};

/// Reports whether `err` holds the `Next:` step whose call is `call`, on
/// the line after the step's description.
fn names_next(err: &str, call: &str) -> bool {
    err.contains(&format!(
        "Next: Print the JSON Schema of each document.\n  {call}\n"
    ))
}

struct Finished {
    code: ExitCode,
    out: String,
    err: String,
}

fn list_text(tool: &Tool, command: Command, words: &[&str]) -> Finished {
    let words: Vec<OsString> = words.iter().map(OsString::from).collect();
    let mut output = Run::parsed(View::Text(Table::Long), command, words, false, false, tool);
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
