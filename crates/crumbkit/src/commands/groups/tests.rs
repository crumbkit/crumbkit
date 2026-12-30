use clap::Command;

use super::table;
use crate::TEXT_ROWS;

/// Returns a tool with `groups` groups of two commands each, the last of
/// which holds one, so the tree holds `1 + groups + 2 * groups - 1`
/// commands with the root.
fn shelf(groups: usize) -> Command {
    (0..groups).fold(Command::new("shelf"), |root, index| {
        let mut group =
            Command::new(format!("group{index:02}")).about(format!("Work with group {index}"));
        let leaves = if index + 1 == groups { 1 } else { 2 };
        for leaf in 0..leaves {
            group = group.subcommand(Command::new(format!("leaf{leaf}")));
        }
        root.subcommand(group)
    })
}

#[test]
fn a_tool_with_more_than_20_groups_prints_the_first_20_and_counts_the_rest() {
    let root = shelf(30);

    let place = table(&root, 90, "shelf commands list --all");

    let lines: Vec<&str> = place.text.lines().collect();
    // cargo crumbkit tool-skill draft states this cap from TEXT_ROWS.
    assert_eq!(lines.len(), TEXT_ROWS + 1);
    assert_eq!(TEXT_ROWS, 20);
    assert_eq!(lines[0], "GROUP    COMMANDS  ABOUT");
    assert_eq!(lines[1], "group00         2  Work with group 0");
    assert_eq!(
        place.end.as_deref(),
        Some("20 of 30 groups; `shelf commands list --all` prints all 90 commands")
    );
}

#[test]
fn a_tool_with_20_groups_or_fewer_prints_every_group_and_no_closing_line() {
    let root = shelf(3);

    let place = table(&root, 9, "shelf commands list --all");

    assert_eq!(place.text.lines().count(), 4);
    assert_eq!(place.end, None);
}

#[test]
fn a_top_level_command_without_a_group_counts_as_1() {
    let root = Command::new("shelf").subcommand(Command::new("version").about("Print the version"));

    let place = table(&root, 2, "shelf commands list --all");

    assert_eq!(
        place.text,
        "GROUP    COMMANDS  ABOUT\nversion         1  Print the version\n"
    );
}

#[test]
fn a_hidden_command_and_everything_below_it_are_left_out() {
    let root = Command::new("shelf")
        .subcommand(Command::new("books").subcommand(Command::new("list")))
        .subcommand(
            Command::new("secret")
                .hide(true)
                .subcommand(Command::new("list")),
        );

    let place = table(&root, 3, "shelf commands list --all");

    assert_eq!(place.text, "GROUP  COMMANDS  ABOUT\nbooks         1\n");
}

#[test]
fn a_long_about_text_is_cut_to_fit_80_columns() {
    let about = "Add, find, lend and retire the books on the shelf, with their owners and the dates they are due";
    let root = Command::new("shelf").subcommand(Command::new("books").about(about));

    let place = table(&root, 2, "shelf commands list --all");

    let row = place.text.lines().nth(1).unwrap();
    assert_eq!(row.chars().count(), 80);
    assert!(row.ends_with('…'), "{row}");
}

#[test]
fn the_groups_of_a_tool_with_a_help_root_are_the_commands_below_that_root() {
    const TOOL: crate::Tool = crate::Tool::new().help(crate::help::Help::new().root(&["crumbkit"]));
    let root = Command::new("cargo").subcommand(
        Command::new("crumbkit")
            .subcommand(Command::new("commands").subcommand(Command::new("list")))
            .subcommand(Command::new("weigh").about("Weigh a tool")),
    );

    let place = table(
        super::base(&root, &TOOL),
        3,
        "cargo crumbkit commands list --all",
    );

    assert_eq!(
        place.text,
        "GROUP     COMMANDS  ABOUT\ncommands         1\nweigh            1  Weigh a tool\n"
    );
}
