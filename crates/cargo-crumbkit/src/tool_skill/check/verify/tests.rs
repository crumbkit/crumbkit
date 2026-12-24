//! Tests for checking one command line against a command tree.

use serde_json::{Value, json};

use super::{Dispatch, Pass, SkipGroup, verify};
use crate::tool_skill::tree::Tree;
use crate::tool_skill::tree::tests::{argument, document};

/// Returns a flag row called `name` that takes the values `value_names`,
/// with `fields` over its defaults.
fn flag_with(name: &str, value_names: &[&str], fields: &Value) -> Value {
    let mut row = argument(name, &json!({"value_names": value_names}));
    if let (Some(row), Some(fields)) = (row.as_object_mut(), fields.as_object()) {
        row.extend(fields.clone());
    }
    row
}

/// Returns a flag row called `name` that takes the values `value_names`.
fn flag(name: &str, value_names: &[&str]) -> Value {
    flag_with(name, value_names, &json!({}))
}

/// Returns a positional argument row whose value is called `value`.
fn positional(value: &str, many: bool) -> Value {
    argument(
        &format!("<{value}>"),
        &json!({"value_names": [value], "many": many}),
    )
}

/// Returns the command row at `path` with `arguments`.
fn command(path: &str, arguments: Vec<Value>) -> Value {
    let mut row = crate::tool_skill::tree::tests::command(path, &[], &json!({}));
    row["arguments"] = Value::Array(arguments);
    row
}

/// Returns the tree of `root` and the commands `below` it, read from their
/// document.
fn tree_of(root: Value, below: Vec<Value>) -> Tree {
    let rows: Vec<Value> = std::iter::once(root).chain(below).collect();
    Tree::read(&document(&rows)).unwrap()
}

/// A tree like shelf's, with a global flag at the root and below `books`, a
/// flag with possible values and one with a short name.
fn tree() -> Tree {
    let json = flag_with("--json", &[], &json!({"global": true}));
    let fields = flag_with(
        "--fields",
        &["FIELD"],
        &json!({"global": true, "many": true}),
    );
    let quiet = flag_with("--quiet", &[], &json!({"global": true, "short": "-q"}));
    let format = flag_with(
        "--format",
        &["FORMAT"],
        &json!({"possible_values": ["text", "markdown"]}),
    );
    let limit = flag_with("--limit", &["N"], &json!({"short": "-n"}));
    let stalled = flag_with(
        "--stalled",
        &["true|false"],
        &json!({"short": "-s", "possible_values": ["true", "false"], "value_optional": true}),
    );
    tree_of(
        command("shelf", vec![json, fields]),
        vec![
            command("shelf books", vec![quiet]),
            command(
                "shelf books list",
                vec![limit, flag("--all", &[]), format, stalled],
            ),
            command(
                "shelf books show",
                vec![positional("ID", true), flag("--from", &["FILE"])],
            ),
            command(
                "shelf books move",
                vec![positional("ID", false), positional("SHELF", false)],
            ),
        ],
    )
}

/// Returns the reason that `line` fails against [`tree`], or `None` when it
/// passes.
fn reason(line: &str) -> Option<String> {
    reason_in(&tree(), line, &Dispatch::default()).err()
}

/// Returns what checking `line` against `tree` with `dispatch` gives.
fn reason_in(tree: &Tree, line: &str, dispatch: &Dispatch) -> Result<Pass, String> {
    let words: Vec<String> = line.split(' ').map(ToOwned::to_owned).collect();
    verify(tree, &words, dispatch)
}

#[test]
fn a_real_command_with_its_own_and_inherited_flags_passes() {
    for line in [
        "shelf",
        "shelf books",
        "shelf books list",
        "shelf books list --limit 5 --all",
        "shelf books list --limit=5",
        "shelf books list -n 5",
        "shelf books list -n5",
        "shelf books list -qn 5",
        "shelf books list --json --fields title,author -q",
        "shelf --json books list",
        "shelf books show 1 2 3 --from book.json",
        "shelf books move 1 attic",
        "shelf books list -h",
        "shelf books --help",
        "shelf help books list",
    ] {
        assert_eq!(reason(line), None, "{line}");
    }
}

#[test]
fn a_word_that_is_no_subcommand_fails() {
    assert_eq!(
        reason("shelf book list").as_deref(),
        Some("`book` is not a command of `shelf`")
    );
    assert_eq!(
        reason("shelf books lists").as_deref(),
        Some("`lists` is not a command of `shelf books`")
    );
}

#[test]
fn a_flag_that_the_command_does_not_declare_fails() {
    assert_eq!(
        reason("shelf books list --author Austen").as_deref(),
        Some("`shelf books list` has no flag `--author`")
    );
    assert_eq!(
        reason("shelf books list -x").as_deref(),
        Some("`shelf books list` has no flag `-x`")
    );
    // A flag of a lower command is not a flag of the command above it.
    assert_eq!(
        reason("shelf books --all list").as_deref(),
        Some("`shelf books` has no flag `--all`")
    );
    // A global flag applies below the command that defines it, not above.
    assert_eq!(
        reason("shelf -q books").as_deref(),
        Some("`shelf` has no flag `-q`")
    );
}

#[test]
fn a_flag_that_takes_a_value_and_has_none_fails() {
    assert_eq!(
        reason("shelf books list --limit").as_deref(),
        Some("`--limit` needs a value")
    );
    assert_eq!(
        reason("shelf books list --limit --all").as_deref(),
        Some("`--limit` needs a value")
    );
    assert_eq!(
        reason("shelf books list -n").as_deref(),
        Some("`-n` needs a value")
    );
    assert_eq!(
        reason("shelf books list --all=yes").as_deref(),
        Some("`--all` takes no value")
    );
}

#[test]
fn a_value_outside_the_possible_values_fails_and_a_placeholder_passes() {
    assert_eq!(reason("shelf books list --format markdown"), None);
    assert_eq!(reason("shelf books list --format FORMAT"), None);
    assert_eq!(reason("shelf books list --format <format>"), None);
    assert_eq!(reason("shelf books list --format=<FORMAT>"), None);
    assert_eq!(
        reason("shelf books list --format html").as_deref(),
        Some("`--format` takes one of text, markdown, not `html`")
    );
}

#[test]
fn an_extra_argument_fails() {
    assert_eq!(
        reason("shelf books list 5").as_deref(),
        Some("`shelf books list` takes no argument `5`")
    );
    assert_eq!(
        reason("shelf books move 1 attic cellar").as_deref(),
        Some("`shelf books move` takes no argument `cellar`")
    );
}

#[test]
fn placeholders_count_as_values_and_help_notation_is_skipped() {
    for line in [
        "shelf books show ID",
        "shelf books show <id> --from FILE",
        "shelf books show ID...",
        "shelf books show <ID>... --from <file>",
        "shelf books list [OPTIONS]",
        "shelf books list [--limit N]",
        "shelf books list [--all]",
        "shelf books move ID [SHELF]",
        "shelf books move ID ...",
        "shelf COMMAND",
        "shelf books <command> -h",
    ] {
        assert_eq!(reason(line), None, "{line}");
    }
    assert_eq!(
        reason("shelf books list [--author NAME]").as_deref(),
        Some("`shelf books list` has no flag `--author`")
    );
}

#[test]
fn a_negative_number_is_a_value_and_infinity_is_not_a_number() {
    assert_eq!(reason("shelf books move -1.5 attic"), None);
    assert_eq!(
        reason("shelf books move -inf attic").as_deref(),
        Some("`shelf books move` has no flag `-i`")
    );
}

#[test]
fn a_double_dash_ends_the_check() {
    assert_eq!(reason("shelf books show 1 -- --anything goes"), None);
}

/// A tree whose `shelf call` runs the capabilities of shelf's plugins, each
/// named `<group>.<name>`, and takes a target in place of one.
fn dispatcher() -> Tree {
    tree_of(
        command("shelf", vec![flag("--json", &[])]),
        vec![
            command(
                "shelf call",
                vec![positional("TARGET", false), flag("--dry-run", &[])],
            ),
            command("shelf call books.add", vec![flag("--title", &["TITLE"])]),
            command("shelf call books.list", vec![]),
        ],
    )
}

/// A tree whose `shelf call` lists no capability, as a tool run where no
/// plugin is on lists it.
fn bare_dispatcher() -> Tree {
    tree_of(
        command("shelf", vec![]),
        vec![command("shelf call", vec![positional("TARGET", false)])],
    )
}

/// Returns the reason that `line` fails against [`dispatcher`], or `None`
/// when it passes.
fn dispatched(line: &str) -> Option<String> {
    reason_in(&dispatcher(), line, &Dispatch::default()).err()
}

#[test]
fn a_dispatched_command_that_its_dispatcher_lists_passes() {
    for line in [
        "shelf call books.add --title Emma",
        "shelf call books.list",
        "shelf call books.<NAME>",
    ] {
        assert_eq!(dispatched(line), None, "{line}");
    }
}

#[test]
fn a_dispatched_command_missing_from_a_group_that_its_dispatcher_lists_is_not_a_command() {
    assert_eq!(
        dispatched("shelf call books.gone").as_deref(),
        Some("`books.gone` is not a command of `shelf call`")
    );
}

#[test]
fn a_dispatched_command_whose_group_its_dispatcher_does_not_list_names_the_missing_group() {
    let reason = "`shelf call` lists no command in group `lint` where its list was read, so that group is off there or removed";

    assert_eq!(dispatched("shelf call lint.run").as_deref(), Some(reason));
    assert_eq!(
        dispatched("shelf call lint.<NAME>").as_deref(),
        Some(reason)
    );
}

#[test]
fn a_skipped_group_passes_its_lines_unchecked_and_says_so() {
    let dispatch = Dispatch {
        named: Vec::new(),
        skipped: vec![SkipGroup::new("shelf call", "lint")],
    };

    assert_eq!(
        reason_in(&dispatcher(), "shelf call lint.run --anything", &dispatch),
        Ok(Pass::Skipped)
    );
    assert_eq!(
        reason_in(&dispatcher(), "shelf call books.list", &dispatch),
        Ok(Pass::Matched)
    );
    assert_eq!(
        reason_in(&dispatcher(), "shelf call books.gone", &dispatch),
        Err("`books.gone` is not a command of `shelf call`".to_owned())
    );
}

#[test]
fn a_dispatcher_that_lists_no_command_is_one_only_when_the_check_names_it() {
    // Without the name, the dotted word fills the target, as clap reads it.
    assert_eq!(
        reason_in(
            &bare_dispatcher(),
            "shelf call books.add",
            &Dispatch::default()
        ),
        Ok(Pass::Matched)
    );

    let named = Dispatch {
        named: vec![crate::tool_skill::tree::tests::path("shelf call")],
        skipped: Vec::new(),
    };
    assert_eq!(
        reason_in(&bare_dispatcher(), "shelf call books.add", &named),
        Err("`shelf call` lists no command in group `books` where its list was read, so that group is off there or removed".to_owned())
    );
}

#[test]
fn a_word_with_a_dot_that_names_no_capability_fills_the_target() {
    for line in [
        "shelf call ./books.sh",
        "shelf call .hidden",
        "shelf call -",
    ] {
        assert_eq!(dispatched(line), None, "{line}");
    }
}

#[test]
fn a_flag_whose_value_is_optional_passes_without_a_value() {
    for line in [
        "shelf books list --stalled",
        "shelf books list --stalled --all",
        "shelf books list --stalled -n 5",
        "shelf books list --stalled -- extra",
        "shelf books list -s",
        "shelf books list -s --all",
        "shelf books list -qs",
    ] {
        assert_eq!(reason(line), None, "{line}");
    }
}

#[test]
fn a_flag_whose_value_is_optional_still_checks_a_value_it_is_given() {
    for line in [
        "shelf books list --stalled true",
        "shelf books list --stalled=false",
        "shelf books list -s false",
        "shelf books list -sfalse",
        "shelf books list --stalled <BOOL>",
    ] {
        assert_eq!(reason(line), None, "{line}");
    }
    assert_eq!(
        reason("shelf books list --stalled maybe").as_deref(),
        Some("`--stalled` takes one of true, false, not `maybe`")
    );
    assert_eq!(
        reason("shelf books list -s maybe").as_deref(),
        Some("`-s` takes one of true, false, not `maybe`")
    );
}

#[test]
fn a_flag_whose_value_is_required_still_fails_without_one() {
    assert_eq!(
        reason("shelf books list --limit").as_deref(),
        Some("`--limit` needs a value")
    );
    assert_eq!(
        reason("shelf books list --limit --stalled").as_deref(),
        Some("`--limit` needs a value")
    );
}

#[test]
fn a_short_form_keeps_the_words_of_its_dispatcher() {
    assert_eq!(
        crate::tool_skill::check::ShortForm::parse("board \t call")
            .unwrap()
            .words(),
        ["board", "call"]
    );
}
