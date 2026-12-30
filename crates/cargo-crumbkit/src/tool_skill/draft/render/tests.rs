//! Tests for writing the generated sections of a skill file.

use super::{description, jobs, lists, most_used, skeleton};
use crate::tool_skill::draft::usage::Ranked;
use crate::tool_skill::tree::Tree;
use crate::tool_skill::tree::tests::whole;

/// A `shelf/commands-list/v1` document of shelf's root with goal headings,
/// `books`, `books list` and `books show`.
const DOCUMENT: &str = r#"{"schema":"shelf/commands-list/v1","data":[
{"path":"shelf","about":"Browse a catalogue: books | more","goals":[
{"heading":"Browse the catalogue","commands":["books"]}],"arguments":[
{"name":"--json","short":null,"value_names":[],"many":false,"possible_values":[],"global":true}]},
{"path":"shelf books","about":"Work with the books","arguments":[]},
{"path":"shelf books list","about":"List the books","arguments":[
{"name":"--limit","short":null,"value_names":["n"],"many":false,"possible_values":[],"global":false}]},
{"path":"shelf books show","about":null,"arguments":[]}
]}"#;

/// Returns the tree of [`DOCUMENT`].
fn tree() -> Tree {
    Tree::read(&whole(DOCUMENT)).unwrap()
}

#[test]
fn the_description_is_the_root_s_about_text_as_a_quoted_yaml_value() {
    assert_eq!(
        description(&tree()),
        "description: \"Browse a catalogue: books | more\"\n"
    );
}

#[test]
fn the_job_table_lists_each_goal_heading_with_its_commands_and_their_about_text() {
    assert_eq!(
        jobs(&tree()),
        "## Jobs\n\
         \n\
         | Job | Command | What it does |\n\
         | --- | --- | --- |\n\
         | Browse the catalogue | `shelf books` | Work with the books |\n"
    );
}

#[test]
fn the_most_used_section_names_each_command_with_its_common_flags_and_about_text() {
    let ranked = [
        Ranked {
            command: "books list".to_owned(),
            runs: 3,
            wasted: 1,
            flags: vec!["--limit".to_owned(), "--json".to_owned()],
        },
        Ranked {
            command: "books show".to_owned(),
            runs: 1,
            wasted: 0,
            flags: Vec::new(),
        },
    ];

    let text = most_used(&tree(), &ranked);

    assert!(
        text.ends_with(
            "- `shelf books list [--limit N] [--json]`: List the books\n\
             - `shelf books show`\n"
        ),
        "{text}"
    );
}

#[test]
fn a_skeleton_holds_frontmatter_a_hand_written_area_and_every_section() {
    let text = skeleton(&tree(), "description: x\n", "jobs\n", "usage\n");

    assert!(text.starts_with(
        "---\nname: shelf\n# crumbkit:generated description\ndescription: x\n# /crumbkit:generated description\n---\n"
    ));
    assert!(
        text.contains(
            "<!-- crumbkit:generated jobs -->\njobs\n<!-- /crumbkit:generated jobs -->\n"
        )
    );
    assert!(text.ends_with(
        "<!-- crumbkit:generated usage -->\nusage\n<!-- /crumbkit:generated usage -->\n"
    ));
}

/// Returns the tree of a tool whose root path is `root`, with crumbkit's
/// `commands list` and, when `schemas` holds the default of its `--limit`,
/// `schemas list` and `schemas show`, all below `below`, the path of the
/// tool's help root under the root, such as `books` or nothing.
fn listing_tree(root: &str, below: &str, schemas: Option<&str>) -> Tree {
    let at = if below.is_empty() {
        root.to_owned()
    } else {
        format!("{root} {below}")
    };
    let mut rows = vec![format!(
        r#"{{"path":"{root}","about":"A tool","arguments":[]}}"#
    )];
    if !below.is_empty() {
        rows.push(format!(
            r#"{{"path":"{at}","about":"Its commands","arguments":[]}}"#
        ));
    }
    rows.push(format!(r#"{{"path":"{at} commands","arguments":[]}}"#));
    rows.push(format!(
        r#"{{"path":"{at} commands list","arguments":[{{"name":"--limit","defaults":["25"]}},{{"name":"--all"}}]}}"#
    ));
    if let Some(limit) = schemas {
        rows.push(format!(r#"{{"path":"{at} schemas","arguments":[]}}"#));
        rows.push(format!(
            r#"{{"path":"{at} schemas list","arguments":[{{"name":"--limit","defaults":["{limit}"]}},{{"name":"--all"}}]}}"#
        ));
        rows.push(format!(
            r#"{{"path":"{at} schemas show","arguments":[{{"name":"ids"}}]}}"#
        ));
    }
    let tool = root.split(' ').next().unwrap();
    let document = format!(
        r#"{{"schema":"{tool}/commands-list/v1","data":[{}]}}"#,
        rows.join(",")
    );
    Tree::read(&whole(&document)).unwrap()
}

#[test]
fn the_lists_paragraph_describes_commands_list_and_schemas_list_with_the_row_limit() {
    let text = lists(&listing_tree("trew", "", Some("25"))).unwrap();

    assert_eq!(
        text,
        "`trew commands list` prints the first 20 top-level groups with the number of \
         commands in each, and `trew commands list --all` prints one row for each command. \
         `trew commands list --all --json --full` adds each command's arguments, examples \
         and columns. `trew schemas list` prints the first 20 document ids, one on each \
         line, and `trew schemas list --all` prints every one. `trew schemas show <ID>...` \
         prints the JSON Schema of each.\n"
    );
}

#[test]
fn the_lists_paragraph_leaves_out_schemas_for_a_tool_without_them() {
    let text = lists(&listing_tree("shelf", "", None)).unwrap();

    assert!(text.ends_with("examples and columns.\n"), "{text}");
    assert!(!text.contains("schemas"), "{text}");
}

#[test]
fn the_lists_paragraph_names_the_commands_below_the_help_root() {
    let text = lists(&listing_tree("shelf", "books", Some("25"))).unwrap();

    assert!(
        text.starts_with("`shelf books commands list` prints"),
        "{text}"
    );
    assert!(
        text.contains("`shelf books schemas show <ID>...`"),
        "{text}"
    );
}

#[test]
fn the_lists_paragraph_names_a_cargo_subcommand_by_its_whole_command_line() {
    let text = lists(&listing_tree("cargo shelf", "", Some("25"))).unwrap();

    assert!(
        text.starts_with("`cargo shelf commands list` prints"),
        "{text}"
    );
    assert!(text.contains("`cargo shelf schemas list --all`"), "{text}");
}

#[test]
fn the_schemas_row_count_is_the_smaller_of_the_page_size_and_the_text_rows() {
    let text = lists(&listing_tree("shelf", "", Some("10"))).unwrap();

    assert!(text.contains("prints the first 10 document ids"), "{text}");
}

#[test]
fn a_tool_without_commands_list_has_no_lists_paragraph() {
    let document =
        r#"{"schema":"shelf/commands-list/v1","data":[{"path":"shelf","arguments":[]}]}"#;

    assert_eq!(lists(&Tree::read(&whole(document)).unwrap()), None);
}
