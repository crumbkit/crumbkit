//! Tests for goal headings: the help pages that `parse_to` prints with a
//! tool record, and the tree that `extend` returns.

use crate::parse::tests::parse_tree_to;
use std::process::ExitCode;

use clap::{Arg, ArgAction, Command};

use super::{Goal, Group, extend};
use crate::help::Help;
use crate::{Sink, Tool};

mod compact;
mod root_verbs;

/// A tool with a global flag and three groups. The names have different
/// lengths, `planets` has a hidden command, and `moons` has a command
/// without a description.
fn tree() -> Command {
    Command::new("tool")
        .about("Explore a small solar system")
        .subcommand_required(true)
        .arg(
            Arg::new(crate::ViewFlags::JSON_ID)
                .long("json")
                .global(true)
                .action(ArgAction::SetTrue)
                .help("Print JSON"),
        )
        .subcommand(
            Command::new("planets")
                .about("Work with planets")
                .subcommand_required(true)
                .subcommand(Command::new("list").about("List the planets"))
                .subcommand(Command::new("show").about("Show planets by name"))
                .subcommand(Command::new("rename").about("Rename a planet"))
                .subcommand(Command::new("weigh").about("Weigh a planet").hide(true)),
        )
        .subcommand(
            Command::new("moons")
                .about("Work with moons")
                .subcommand_required(true)
                .subcommand(Command::new("list").about("List the moons"))
                .subcommand(Command::new("forget")),
        )
        .subcommand(
            Command::new("constellations")
                .about("Work with constellations")
                .subcommand_required(true)
                .subcommand(Command::new("list").about("List the constellations")),
        )
}

/// Runs `parse_to` over `tree()` with `tool`, for `args` that ask for help,
/// and returns the help page it printed.
fn help(tool: &Tool, args: &[&str]) -> String {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let result = parse_tree_to::<()>(&mut Sink::new(&mut out, &mut err), tree(), tool, args);
    assert_eq!(result.err().map(ExitCode::from), Some(ExitCode::SUCCESS));
    assert_eq!(err, b"");
    String::from_utf8(out).unwrap()
}

/// Returns the part of a help page after its usage line, up to and including
/// its `Options:` heading.
fn section(page: &str) -> &str {
    let usage = page.find("Usage:").unwrap();
    let start = usage + page[usage..].find("\n\n").unwrap() + 2;
    let end = page.find("Options:\n").unwrap() + "Options:\n".len();
    &page[start..end]
}

#[test]
fn a_headed_group_lists_its_children_under_each_goal_heading_in_declared_order() {
    const TOOL: Tool = Tool::new().help(Help::new().groups(&[Group::new(
        &[],
        &[
            Goal::new("Explore", &["planets", "moons"]),
            Goal::new("Map", &["constellations"]),
        ],
    )]));

    let expected = "\
Explore a small solar system

Usage: tool [OPTIONS] <COMMAND>

Explore
  planets         Work with planets
  moons           Work with moons

Map
  constellations  Work with constellations

Options:
  -h, --help  Print help (see more with '--help')

Global flags: --json. `tool --help` describes them.
Topics: exit-codes. `tool help <TOPIC>` prints one.
Next: tool <COMMAND> -h
";
    assert_eq!(help(&TOOL, &["tool", "-h"]), expected);
}

#[test]
fn a_headed_nested_group_lists_its_children_under_its_own_goals() {
    const TOOL: Tool = Tool::new().help(Help::new().groups(&[Group::new(
        &["planets"],
        &[
            Goal::new("Read", &["list", "show"]),
            Goal::new("Change", &["rename"]),
        ],
    )]));

    let expected = "\
Read
  list    List the planets
  show    Show planets by name

Change
  rename  Rename a planet

Options:
";
    assert_eq!(section(&help(&TOOL, &["tool", "planets", "-h"])), expected);
}

#[test]
fn a_headed_groups_long_help_lists_the_goal_headings_before_the_options() {
    const TOOL: Tool = Tool::new().help(Help::new().groups(&[Group::new(
        &["planets"],
        &[
            Goal::new("Read", &["list", "show"]),
            Goal::new("Change", &["rename"]),
        ],
    )]));

    let expected = "\
Work with planets

Usage: tool planets [OPTIONS] <COMMAND>

Read
  list    List the planets
  show    Show planets by name

Change
  rename  Rename a planet

Options:
      --json
          Print JSON

  -h, --help
          Print help (see a summary with '-h')

Next: tool planets <COMMAND> -h
";
    assert_eq!(help(&TOOL, &["tool", "planets", "--help"]), expected);
}

#[test]
fn a_headed_group_off_the_typed_path_keeps_its_default_help() {
    const TOOL: Tool = Tool::new().help(Help::new().groups(&[Group::new(
        &["planets"],
        &[Goal::new("Read", &["list", "show", "rename"])],
    )]));

    let result = parse_tree_to::<()>(
        &mut Sink::new(Vec::new(), Vec::new()),
        tree(),
        &TOOL,
        ["tool", "moons", "list"],
    );

    let Ok(((), mut command)) = result else {
        panic!("the command line did not parse");
    };
    let mut planets = command
        .command()
        .find_subcommand("planets")
        .unwrap()
        .clone();
    let page = planets.render_help().to_string();
    assert!(page.contains("Commands:\n"), "{page}");
    assert!(!page.contains("Read\n"), "{page}");
}

#[test]
fn a_headed_command_prints_its_own_before_help_above_its_about_and_the_goal_list_below_its_usage() {
    const TOOL: Tool =
        Tool::new().help(Help::new().groups(&[Group::new(&[], &[Goal::new("Read", &["list"])])]));
    let tool = Command::new("tool")
        .about("Explore a small solar system")
        .before_help("The tool's own short text")
        .before_long_help("The tool's own long text")
        .subcommand(Command::new("list").about("List the planets"));

    let page = extend(tool, &TOOL).render_help().to_string();

    let expected = "\
The tool's own short text

Explore a small solar system

Usage: tool [COMMAND]

Read
  list  List the planets

Options:
  -h, --help  Print help (see more with '--help')
";
    assert_eq!(page, expected);
}

#[test]
fn a_headed_command_prints_its_own_before_long_help_in_its_long_help() {
    const TOOL: Tool =
        Tool::new().help(Help::new().groups(&[Group::new(&[], &[Goal::new("Read", &["list"])])]));
    let tool = Command::new("tool")
        .about("Explore a small solar system")
        .before_help("The tool's own short text")
        .before_long_help("The tool's own long text")
        .subcommand(Command::new("list").about("List the planets"));

    let page = extend(tool, &TOOL).render_long_help().to_string();

    assert!(
        page.starts_with("The tool's own long text\n\nExplore a small solar system\n\nUsage: tool [COMMAND]\n\nRead\n  list  List the planets\n\nOptions:\n"),
        "{page}"
    );
}

#[test]
fn a_headed_command_whose_list_holds_a_brace_keeps_the_list_in_before_help() {
    const TOOL: Tool =
        Tool::new().help(Help::new().groups(&[Group::new(&[], &[Goal::new("Read", &["list"])])]));
    let tool = Command::new("tool")
        .before_help("The tool's own short text")
        .subcommand(Command::new("list").about(r#"Print {"a": {"b": 1}} and {version}"#));

    let page = extend(tool, &TOOL).render_help().to_string();

    let expected = r#"Usage: tool [COMMAND]

Read
  list  Print {"a": {"b": 1}} and {version}

Options:
  -h, --help  Print help
"#;
    assert_eq!(page, expected);
}

#[test]
fn a_headed_page_without_long_help_keeps_clap_s_short_help_line() {
    const TOOL: Tool =
        Tool::new().help(Help::new().groups(&[Group::new(&[], &[Goal::new("Read", &["list"])])]));
    let tool = Command::new("tool").subcommand(Command::new("list").about("List the planets"));

    let page = extend(tool, &TOOL).render_help().to_string();

    assert!(
        page.ends_with("Options:\n  -h, --help  Print help\n"),
        "{page}"
    );
}

#[test]
fn a_visible_command_that_no_goal_names_is_listed_under_a_final_commands_heading() {
    const TOOL: Tool = Tool::new()
        .help(Help::new().groups(&[Group::new(&["planets"], &[Goal::new("Read", &["list"])])]));

    let expected = "\
Read
  list    List the planets

Commands
  show    Show planets by name
  rename  Rename a planet

Options:
";
    assert_eq!(section(&help(&TOOL, &["tool", "planets", "-h"])), expected);
}

#[test]
fn a_goal_leaves_out_a_hidden_command() {
    const TOOL: Tool = Tool::new().help(Help::new().groups(&[Group::new(
        &["planets"],
        &[Goal::new("Read", &["list", "show", "weigh", "rename"])],
    )]));

    let expected = "\
Read
  list    List the planets
  show    Show planets by name
  rename  Rename a planet

Options:
";
    assert_eq!(section(&help(&TOOL, &["tool", "planets", "-h"])), expected);
}

#[test]
fn a_goal_leaves_out_a_name_that_is_not_a_child_of_its_group() {
    const TOOL: Tool = Tool::new().help(Help::new().groups(&[Group::new(
        &["planets"],
        &[Goal::new("Read", &["list", "lsit", "show", "rename"])],
    )]));

    let expected = "\
Read
  list    List the planets
  show    Show planets by name
  rename  Rename a planet

Options:
";
    assert_eq!(section(&help(&TOOL, &["tool", "planets", "-h"])), expected);
}

#[test]
fn a_goal_whose_commands_are_all_hidden_prints_no_heading() {
    const TOOL: Tool = Tool::new().help(Help::new().groups(&[Group::new(
        &["planets"],
        &[
            Goal::new("Read", &["list", "show", "rename"]),
            Goal::new("Measure", &["weigh"]),
        ],
    )]));

    let expected = "\
Read
  list    List the planets
  show    Show planets by name
  rename  Rename a planet

Options:
";
    assert_eq!(section(&help(&TOOL, &["tool", "planets", "-h"])), expected);
}

#[test]
fn a_command_without_a_description_ends_its_line_at_its_name() {
    const TOOL: Tool = Tool::new().help(Help::new().groups(&[Group::new(
        &["moons"],
        &[
            Goal::new("Read", &["list"]),
            Goal::new("Change", &["forget"]),
        ],
    )]));

    let expected = "\
Read
  list    List the moons

Change
  forget

Options:
";
    assert_eq!(section(&help(&TOOL, &["tool", "moons", "-h"])), expected);
}

#[test]
fn a_group_the_tool_does_not_name_keeps_clap_s_commands_list() {
    const TOOL: Tool = Tool::new().help(Help::new().groups(&[Group::new(
        &[],
        &[Goal::new(
            "Explore",
            &["planets", "moons", "constellations"],
        )],
    )]));

    let expected = "\
Commands:
  list    List the planets
  show    Show planets by name
  rename  Rename a planet

Options:
";
    assert_eq!(section(&help(&TOOL, &["tool", "planets", "-h"])), expected);
}

#[test]
fn a_tool_path_that_names_no_command_or_a_command_without_subcommands_changes_nothing() {
    const TOOL: Tool = Tool::new().help(Help::new().groups(&[
        Group::new(&["comets"], &[Goal::new("Read", &["list"])]),
        Group::new(&["planets", "list"], &[Goal::new("Read", &["list"])]),
    ]));

    for args in [
        ["tool", "-h"].as_slice(),
        &["tool", "planets", "list", "-h"],
    ] {
        assert_eq!(help(&TOOL, args), help(&Tool::new(), args), "{args:?}");
    }
}

#[test]
fn a_headed_list_prints_each_visible_alias_after_the_description_as_clap_s_list_does() {
    const TOOL: Tool = Tool::new().help(Help::new().groups(&[Group::new(
        &["moons"],
        &[Goal::new("Read", &["list", "forget"])],
    )]));
    let command = tree().mut_subcommand("moons", |moons| {
        moons
            .mut_subcommand("list", |list| {
                list.visible_aliases(["ls", "l"]).alias("hidden")
            })
            .mut_subcommand("forget", |forget| forget.visible_alias("drop"))
    });
    let page = |tool: &Tool| {
        let mut out = Vec::new();
        let _ = parse_tree_to::<()>(
            &mut Sink::new(&mut out, Vec::new()),
            command.clone(),
            tool,
            ["tool", "moons", "-h"],
        );
        String::from_utf8(out).unwrap()
    };

    let expected = "\
Read
  list    List the moons [aliases: ls, l]
  forget  [alias: drop]

Options:
";
    assert_eq!(section(&page(&TOOL)), expected);
    let clap = page(&Tool::new());
    assert!(
        clap.contains("  list    List the moons [aliases: ls, l]\n"),
        "{clap}"
    );
    assert!(clap.contains("  forget  [alias: drop]\n"), "{clap}");
}

/// A picker that picks nothing.
struct Nobody;

impl crate::pick::Picker for Nobody {
    fn pick(
        &self,
        _question: &crate::pick::Question<'_>,
        _input: &mut dyn std::io::BufRead,
        _output: &mut dyn std::io::Write,
    ) -> std::io::Result<crate::pick::Answer> {
        Ok(crate::pick::Answer::Cancelled)
    }
}

static NOBODY: Nobody = Nobody;

#[test]
fn a_tool_has_no_picker_until_its_builder_sets_one() {
    assert!(Tool::new().get_picker().is_none());
    assert!(Tool::new().picker(&NOBODY).get_picker().is_some());
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "a choices source returns a `Result`"
)]
fn planets() -> Result<Vec<crate::pick::Choice>, crate::Error> {
    Ok(Vec::new())
}

#[test]
fn a_leaf_keeps_the_choices_that_its_builder_sets() {
    const CHOICES: &[crate::pick::Choices] = &[crate::pick::Choices::new("name", planets)];
    let leaf = super::Leaf::new(&["planets", "show"]);
    assert!(leaf.get_choices().is_empty());
    assert_eq!(leaf.choices(CHOICES).get_choices()[0].arg(), "name");
}

/// The tree of [`tree`] with a `books` group above `planets`, so a help root
/// of `books` holds `planets list` and the hidden `planets weigh`.
fn rooted_tree() -> Command {
    let planets = tree().find_subcommand("planets").unwrap().clone();
    tree().subcommand(Command::new("books").subcommand(planets))
}

#[test]
fn below_root_is_none_for_a_tool_with_no_help_root() {
    assert_eq!(
        Help::new().below_root(&rooted_tree(), &["planets", "list"]),
        None
    );
}

#[test]
fn below_root_names_the_words_from_the_clap_root_for_a_visible_path() {
    let words = Help::new()
        .root(&["books"])
        .below_root(&rooted_tree(), &["planets", "list"]);

    assert_eq!(
        words,
        Some(vec![
            "books".to_owned(),
            "planets".to_owned(),
            "list".to_owned()
        ])
    );
}

#[test]
fn below_root_is_none_when_a_word_names_a_hidden_command() {
    let help = Help::new().root(&["books"]);

    assert_eq!(help.below_root(&rooted_tree(), &["planets", "weigh"]), None);
}

#[test]
fn below_root_is_none_when_a_word_names_no_command() {
    let help = Help::new().root(&["books"]);

    assert_eq!(help.below_root(&rooted_tree(), &["planets", "orbit"]), None);
}

/// The empty path, which `root_for` returns when a call resolves from the
/// clap root.
const NO_ROOT: &[&str] = &[];

#[test]
fn root_for_is_the_help_root_when_the_path_below_it_is_visible() {
    let help = Help::new().root(&["books"]);

    assert_eq!(
        help.root_for(&rooted_tree(), &["planets", "list"]),
        &["books"]
    );
}

#[test]
fn root_for_is_empty_when_a_word_below_the_root_names_a_hidden_command() {
    let help = Help::new().root(&["books"]);

    assert_eq!(
        help.root_for(&rooted_tree(), &["planets", "weigh"]),
        NO_ROOT
    );
}

#[test]
fn root_for_is_empty_when_a_word_below_the_root_names_no_command() {
    let help = Help::new().root(&["books"]);

    assert_eq!(
        help.root_for(&rooted_tree(), &["planets", "orbit"]),
        NO_ROOT
    );
}

#[test]
fn root_for_is_empty_for_a_tool_with_no_help_root() {
    assert_eq!(
        Help::new().root_for(&rooted_tree(), &["planets", "list"]),
        NO_ROOT
    );
}
