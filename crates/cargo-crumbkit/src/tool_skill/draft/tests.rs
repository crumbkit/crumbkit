//! Tests for drafting the generated sections of a skill file.

use crate::tool_skill::tree::tests::whole;
use crumbkit::RowReports as _;

use super::usage::{Run, Usage};
use super::version::{described, release};
use super::{Drafted, LISTS_OLDEST, Section, Status, Summary, TOOL_SKILL_DRAFT, drafted};
use crate::error::SkillError;
use crate::tool_skill::tree::Tree;

/// A `shelf/commands-list/v1` document of shelf's root with one goal
/// heading, `books` and `books list`.
const DOCUMENT: &str = r#"{"schema":"shelf/commands-list/v1","data":[
{"path":"shelf","about":"Browse books","goals":[
{"heading":"Browse the catalogue","commands":["books"]}],"arguments":[]},
{"path":"shelf books","about":"Work with the books","arguments":[]},
{"path":"shelf books list","about":"List the books","arguments":[]}
]}"#;

/// Returns the tree of [`DOCUMENT`].
fn tree() -> Tree {
    Tree::read(&whole(DOCUMENT)).unwrap()
}

/// Returns a run of `tool`'s `command` with span id `id`.
fn run(id: &str, tool: &str, command: &str) -> Run {
    Run {
        id: Some(id.to_owned()),
        tool: tool.to_owned(),
        session: "a".to_owned(),
        at: format!("2026-11-01T09:00:{id}.000Z"),
        command: Some(command.to_owned()),
        flags: Vec::new(),
        failed: false,
        help: false,
    }
}

/// Returns the section and status of each row.
fn statuses(rows: &[Drafted]) -> Vec<(Section, Status)> {
    rows.iter().map(|row| (row.section, row.status)).collect()
}

#[test]
fn a_missing_file_becomes_a_skeleton_whose_usage_section_is_empty_without_usage() {
    let draft = drafted(None, &tree(), None, 10, false).unwrap();

    assert_eq!(
        statuses(&draft.rows),
        [
            (Section::Description, Status::Written),
            (Section::Jobs, Status::Written),
            (Section::Usage, Status::Kept),
            (Section::Lists, Status::Unmarked),
        ]
    );
    assert!(draft.text.contains("description: \"Browse books\"\n"));
    assert!(
        draft
            .text
            .contains("| Browse the catalogue | `shelf books` | Work with the books |\n")
    );
    assert!(
        draft
            .text
            .contains("<!-- crumbkit:generated usage -->\n<!-- /crumbkit:generated usage -->\n")
    );
}

#[test]
fn a_redraft_of_a_drafted_file_changes_nothing() {
    let first = drafted(None, &tree(), None, 10, false).unwrap();

    let second = drafted(Some(&first.text), &tree(), None, 10, true).unwrap();

    assert_eq!(second.text, first.text);
    assert_eq!(
        statuses(&second.rows),
        [
            (Section::Description, Status::Unchanged),
            (Section::Jobs, Status::Unchanged),
            (Section::Usage, Status::Kept),
            (Section::Lists, Status::Kept),
        ]
    );
}

#[test]
fn a_check_puts_the_sections_that_would_change_first() {
    let text =
        "# shelf\n\n<!-- crumbkit:generated jobs -->\nold\n<!-- /crumbkit:generated jobs -->\n";

    let draft = drafted(Some(text), &tree(), None, 10, true).unwrap();

    assert_eq!(
        statuses(&draft.rows),
        [
            (Section::Jobs, Status::WouldChange),
            (Section::Description, Status::Unmarked),
            (Section::Usage, Status::Kept),
            (Section::Lists, Status::Kept),
        ]
    );
    assert!(draft.rows[0].reports_problem());
    assert!(!draft.rows[1].reports_problem());
}

#[test]
fn usage_ranks_only_the_tool_s_leaf_commands_and_counts_the_runs_it_ignores() {
    let usage = Usage {
        runs: vec![
            run("01", "shelf", "books list"),
            run("02", "shelf", "books lend"),
            run("03", "shelf", "books"),
            run("04", "other", "books list"),
            Run {
                help: true,
                ..run("05", "other", "books list")
            },
        ],
        unreadable: 0,
    };
    let text = "<!-- crumbkit:generated usage -->\n<!-- /crumbkit:generated usage -->\n";

    let draft = drafted(Some(text), &tree(), Some(&usage), 10, false).unwrap();

    assert_eq!(draft.runs, 3);
    // The run of another tool and the run of `books lend`, which shelf no
    // longer has. The run of the group `books` and the other tool's help
    // page are not ranked and not ignored.
    assert_eq!(draft.ignored, 2);
    assert!(
        draft
            .text
            .contains("- `shelf books list`: List the books\n"),
        "{}",
        draft.text
    );
    assert!(!draft.text.contains("`shelf books`:"));
}

#[test]
fn top_caps_the_commands_in_the_usage_section() {
    let document = DOCUMENT.replace(
        r#"{"path":"shelf books list","about":"List the books","arguments":[]}"#,
        r#"{"path":"shelf books list","about":"List","arguments":[]},
{"path":"shelf books show","about":"Show","arguments":[]}"#,
    );
    let tree = Tree::read(&whole(&document)).unwrap();
    let usage = Usage {
        runs: vec![
            run("01", "shelf", "books list"),
            run("02", "shelf", "books list"),
            run("03", "shelf", "books show"),
        ],
        unreadable: 0,
    };

    let draft = drafted(None, &tree, Some(&usage), 1, false).unwrap();

    assert!(draft.text.contains("`shelf books list`"));
    assert!(!draft.text.contains("`shelf books show`"));
}

#[test]
fn an_unclosed_marker_names_its_section_and_line() {
    let text = "a\n<!-- crumbkit:generated jobs -->\n";

    let error = drafted(Some(text), &tree(), None, 10, false).err().unwrap();

    assert_eq!(error.0, Section::Jobs);
    assert_eq!(error.1.line, 2);
}

#[test]
fn the_summary_says_whether_usage_was_read_and_what_it_ignored() {
    let counted = |usage: Option<&str>, runs, ignored, unreadable| Summary {
        file: "skill/SKILL.md".to_owned(),
        tool: "shelf".to_owned(),
        check: usage.is_none(),
        usage: usage.map(str::to_owned),
        runs,
        ignored,
        unreadable,
    };
    let summary = |usage, runs, unreadable| counted(usage, runs, 1, unreadable);

    assert_eq!(
        summary(None, 0, 0).to_string(),
        "Checked skill/SKILL.md for shelf without usage, so its usage section keeps its text."
    );
    assert_eq!(
        summary(Some("usage"), 0, 0).to_string(),
        "Drafted skill/SKILL.md for shelf, and usage holds no runs of shelf, so its usage section keeps its text."
    );
    assert_eq!(
        summary(Some("usage"), 12, 2).to_string(),
        "Drafted skill/SKILL.md for shelf from 12 runs, and ignored 1 that name a command shelf no longer has or another tool. 2 lines of the usage files are not exported usage records."
    );
    assert_eq!(
        counted(Some("usage"), 12, 0, 0).to_string(),
        "Drafted skill/SKILL.md for shelf from 12 runs."
    );
}

#[test]
fn the_checked_in_schema_matches_the_skill_draft_document_schema() {
    let generated =
        serde_json::to_string_pretty(&crumbkit::schemas::document_schema(TOOL_SKILL_DRAFT))
            .unwrap()
            + "\n";
    let checked_in = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/tool-skill-draft-v1.json"
    ));

    assert_eq!(
        checked_in, generated,
        "schemas/tool-skill-draft-v1.json differs from the generated schema; replace the file with the generated schema"
    );
}

#[test]
fn the_skill_draft_document_with_every_field_has_the_schema_of_the_compact_document() {
    assert_eq!(
        crumbkit::schemas::full_document_schema(TOOL_SKILL_DRAFT),
        crumbkit::schemas::document_schema(TOOL_SKILL_DRAFT)
    );
}

/// A `trew/commands-list/v1` document of a tool with crumbkit's `commands
/// list`, `schemas list` and `schemas show`, as trew has them.
const LISTING: &str = r#"{"schema":"trew/commands-list/v1","data":[
{"path":"trew","about":"Lint standards","arguments":[]},
{"path":"trew commands","arguments":[]},
{"path":"trew commands list","arguments":[{"name":"--limit","defaults":["25"]},{"name":"--all"}]},
{"path":"trew schemas","arguments":[]},
{"path":"trew schemas list","arguments":[{"name":"--limit","defaults":["25"]},{"name":"--all"}]},
{"path":"trew schemas show","arguments":[{"name":"ids"}]}
]}"#;

/// The wording of the lists section for [`LISTING`], with the oldest
/// crumbkit release that prints what it says.
///
/// When this test fails because the wording or `crumbkit::TEXT_ROWS`
/// changed, find the first crumbkit release whose `commands list` and
/// `schemas list` print what the new wording says, set `LISTS_OLDEST` to
/// it, and update both values here in the same change.
const WORDING: (&str, &str) = (
    "0.10.0",
    "`trew commands list` prints the first 20 top-level groups with the number of commands in each, \
     and `trew commands list --all` prints one row for each command. \
     `trew commands list --all --json --full` adds each command's arguments, examples and columns. \
     `trew schemas list` prints the first 20 document ids, one on each line, \
     and `trew schemas list --all` prints every one. \
     `trew schemas show <ID>...` prints the JSON Schema of each.\n",
);

#[test]
fn the_lists_wording_belongs_to_its_oldest_release() {
    let tree = Tree::read(&whole(LISTING)).unwrap();

    let text = super::render::lists(&tree).unwrap();

    assert_eq!((LISTS_OLDEST, text.as_str()), WORDING);
}

#[test]
fn a_file_that_marks_the_lists_section_gets_the_paragraph_and_a_redraft_keeps_it() {
    let tree = Tree::read(&whole(LISTING)).unwrap();
    let text = "# trew\n\nHand-written.\n\n<!-- crumbkit:generated lists -->\nold\n<!-- /crumbkit:generated lists -->\n\nMore.\n";

    let first = drafted(Some(text), &tree, None, 10, false).unwrap();
    let second = drafted(Some(&first.text), &tree, None, 10, true).unwrap();

    assert_eq!(
        first.text,
        format!(
            "# trew\n\nHand-written.\n\n<!-- crumbkit:generated lists -->\n{}<!-- /crumbkit:generated lists -->\n\nMore.\n",
            WORDING.1
        )
    );
    assert!(statuses(&first.rows).contains(&(Section::Lists, Status::Written)));
    assert!(statuses(&second.rows).contains(&(Section::Lists, Status::Unchanged)));
}

#[test]
fn a_stale_lists_paragraph_would_change_under_check() {
    let tree = Tree::read(&whole(LISTING)).unwrap();
    let text = "<!-- crumbkit:generated lists -->\n`trew commands list` prints one row for each top-level group.\n<!-- /crumbkit:generated lists -->\n";

    let draft = drafted(Some(text), &tree, None, 10, true).unwrap();

    assert_eq!(draft.rows[0].section, Section::Lists);
    assert_eq!(draft.rows[0].status, Status::WouldChange);
    assert!(draft.rows[0].reports_problem());
}

#[test]
fn the_lists_section_describes_releases_from_the_oldest_to_cargo_crumbkit_s_own() {
    assert!(described("0.10.0", "0.10.0", "0.10.1").is_ok());
    assert!(described("0.10.1", "0.10.0", "0.10.1").is_ok());
    for found in ["0.9.5", "0.10.2", "0.11.0", "1.0.0", "not a version"] {
        let error = described(found, "0.10.0", "0.10.1").unwrap_err();
        assert!(
            matches!(&error, SkillError::VersionSkew { found: named, oldest: "0.10.0", newest: "0.10.1" } if named == found),
            "{error}"
        );
    }
}

#[test]
fn a_release_number_is_three_numbers_and_ignores_a_pre_release_suffix() {
    assert_eq!(release("0.10.0"), Some((0, 10, 0)));
    assert_eq!(release("0.11.0-rc.1"), Some((0, 11, 0)));
    assert_eq!(release("1.2.3+build"), Some((1, 2, 3)));
    assert_eq!(release("0.10"), None);
    assert_eq!(release("0.10.0.1"), None);
    assert_eq!(release("x.y.z"), None);
}
