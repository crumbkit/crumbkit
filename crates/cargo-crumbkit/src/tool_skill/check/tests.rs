//! Tests for checking the command lines of a skill file.

use crate::tool_skill::tree::tests::whole;
use std::path::{Path, PathBuf};

use crumbkit::{Row as _, RowReports as _};

use super::{Checked, Rules, ShortForm, TOOL_SKILL_CHECK, Target, claims, expand, listing, read};
use crate::error::SkillError;
use crate::tool_skill::check::verify::SkipGroup;
use crate::tool_skill::tree::Tree;

/// A `shelf/commands-list/v1` document of shelf's `books list` and its
/// parents.
const DOCUMENT: &str = r#"{"schema":"shelf/commands-list/v1","data":[
{"path":"shelf","arguments":[
{"name":"--json","short":null,"value_names":[],"many":false,"possible_values":[],"global":true}]},
{"path":"shelf books","arguments":[]},
{"path":"shelf books list","arguments":[
{"name":"--limit","short":null,"value_names":["N"],"many":false,"possible_values":[],"global":false}]}
]}"#;

/// A skill file with two passing command lines, two failing ones and code
/// that names another program.
const SKILL: &str = "\
# shelf

Run `shelf books list` to see the books, and `cargo test` to test.

```sh
$ shelf books list --limit 5 --json
shelf books lsit
git status
```

Never run `shelf books list --author 'Jane`.
";

/// A second file of the same skill, with one passing command line and one
/// failing one.
const REVIEW: &str = "Run `shelf books list --limit 5`, then `shelf books sumarize`.\n";

/// A skill folder with a `SKILL.md`, a second Markdown file, a text file and
/// a second skill in a subfolder.
const FOLDER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/shelf-skill-folder"
);

/// Returns the tool whose tree is `tree` and whose binary is `bin`, alone.
fn one(tree: Tree, bin: &str) -> Vec<Target> {
    vec![Target::new(tree, bin)]
}

/// Returns the row of `line` in `skill/SKILL.md` with `span` and `reason`.
fn row(line: u64, span: &str, reason: Option<&str>) -> Checked {
    row_in("skill/SKILL.md", line, span, reason)
}

/// Returns the row of `line` in `file` with `span` and `reason`.
fn row_in(file: &str, line: u64, span: &str, reason: Option<&str>) -> Checked {
    Checked {
        file: file.to_owned(),
        line,
        span: span.to_owned(),
        reason: reason.map(ToOwned::to_owned),
    }
}

#[test]
fn every_command_line_of_the_tool_gets_a_row_with_the_failing_ones_first() {
    let tree = Tree::read(&whole(DOCUMENT)).unwrap();

    let file = PathBuf::from("skill/SKILL.md");
    let checked = listing(
        &file,
        &[(file.clone(), SKILL.to_owned())],
        &one(tree, "shelf"),
        &Rules::default(),
    );

    assert_eq!(
        checked.rows(),
        [
            row(
                7,
                "shelf books lsit",
                Some("`lsit` is not a command of `shelf books`")
            ),
            row(
                11,
                "shelf books list --author 'Jane",
                Some("the command line has an unclosed quote")
            ),
            row(3, "shelf books list", None),
            row(6, "shelf books list --limit 5 --json", None),
        ]
    );
    assert_eq!(
        checked.get_summary().unwrap().to_string(),
        "Checked 4 shelf command lines in skill/SKILL.md, and 2 failed."
    );
}

#[test]
fn the_rows_of_two_files_put_the_failing_ones_first_and_keep_each_group_in_path_order() {
    let tree = Tree::read(&whole(DOCUMENT)).unwrap();
    let files = [
        (PathBuf::from("skill/REVIEW.md"), REVIEW.to_owned()),
        (PathBuf::from("skill/SKILL.md"), SKILL.to_owned()),
    ];

    let checked = listing(
        Path::new("skill"),
        &files,
        &one(tree, "shelf"),
        &Rules::default(),
    );

    assert_eq!(
        checked.rows(),
        [
            row_in(
                "skill/REVIEW.md",
                1,
                "shelf books sumarize",
                Some("`sumarize` is not a command of `shelf books`")
            ),
            row(
                7,
                "shelf books lsit",
                Some("`lsit` is not a command of `shelf books`")
            ),
            row(
                11,
                "shelf books list --author 'Jane",
                Some("the command line has an unclosed quote")
            ),
            row_in("skill/REVIEW.md", 1, "shelf books list --limit 5", None),
            row(3, "shelf books list", None),
            row(6, "shelf books list --limit 5 --json", None),
        ]
    );
}

#[test]
fn the_summary_of_a_folder_names_the_folder() {
    let tree = Tree::read(&whole(DOCUMENT)).unwrap();
    let files = [
        (PathBuf::from("skill/REVIEW.md"), REVIEW.to_owned()),
        (PathBuf::from("skill/SKILL.md"), SKILL.to_owned()),
    ];

    let checked = listing(
        Path::new("skill"),
        &files,
        &one(tree, "shelf"),
        &Rules::default(),
    );

    assert_eq!(
        checked.get_summary().unwrap().to_string(),
        "Checked 6 shelf command lines in skill, and 3 failed."
    );
}

#[test]
fn a_folder_gives_the_markdown_files_in_it_and_its_subfolders_in_path_order() {
    let folder = Path::new(FOLDER);

    let files = read(folder).unwrap();

    let paths: Vec<&Path> = files.iter().map(|(path, _)| path.as_path()).collect();
    assert_eq!(
        paths,
        [
            folder.join("REVIEW.md"),
            folder.join("SKILL.md"),
            folder.join("lending").join("SKILL.md"),
        ]
    );
    assert!(files[0].1.starts_with("# Review the catalogue"));
}

#[test]
fn a_file_is_read_alone() {
    let file = Path::new(FOLDER).join("REVIEW.md");

    let files = read(&file).unwrap();

    assert_eq!(files.len(), 1);
    assert_eq!(files[0].0, file);
}

#[test]
fn a_folder_with_no_markdown_file_fails_naming_skill_md_in_it() {
    // The usage export fixture holds only `.jsonl` files.
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/shelf-usage-export");

    let Err(SkillError::Unreadable { path, .. }) = read(&folder) else {
        panic!("a folder with no Markdown file is read");
    };

    assert_eq!(path, folder.join("SKILL.md"));
}

#[test]
fn a_path_that_does_not_exist_fails_naming_the_path() {
    for missing in ["missing", "MISSING.md"] {
        let missing = Path::new(FOLDER).join(missing);

        let Err(SkillError::Unreadable { path, .. }) = read(&missing) else {
            panic!("a path that does not exist is read");
        };

        assert_eq!(path, missing);
    }
}

#[test]
fn a_failing_row_prints_its_file_line_span_and_reason_on_one_line() {
    let failing = row(
        8,
        "shelf books lsit",
        Some("`lsit` is not a command of `shelf books`"),
    );

    assert!(failing.reports_problem());
    assert_eq!(
        Checked::LINE.unwrap().text(&failing).unwrap(),
        "skill/SKILL.md:8: shelf books lsit: `lsit` is not a command of `shelf books`"
    );
    assert!(!row(3, "shelf books list", None).reports_problem());
}

#[test]
fn the_checked_in_schema_matches_the_skill_check_document_schema() {
    let generated =
        serde_json::to_string_pretty(&crumbkit::schemas::document_schema(TOOL_SKILL_CHECK))
            .unwrap()
            + "\n";
    let checked_in = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/tool-skill-check-v1.json"
    ));

    assert_eq!(
        checked_in, generated,
        "schemas/tool-skill-check-v1.json differs from the generated schema; replace the file with the generated schema"
    );
}

#[test]
fn a_tool_that_runs_under_another_program_checks_only_lines_that_name_its_subcommands() {
    // cargo-crumbkit's root is `cargo`, so `cargo test` is cargo's own
    // command and `cargo crumbkit weigh` is the tool's.
    let document = DOCUMENT
        .replace("shelf", "cargo")
        .replace("cargo books", "cargo crumbkit");
    let tree = Tree::read(&whole(&document)).unwrap();
    let text = "Run `cargo test`, then `cargo crumbkit list --limit`.\n";

    let file = PathBuf::from("SKILL.md");
    let checked = listing(
        &file,
        &[(file.clone(), text.to_owned())],
        &one(tree, "cargo-crumbkit"),
        &Rules::default(),
    );

    let spans: Vec<(&str, Option<&str>)> = checked
        .rows()
        .iter()
        .map(|row| (row.span.as_str(), row.reason.as_deref()))
        .collect();
    assert_eq!(
        spans,
        [(
            "cargo crumbkit list --limit",
            Some("`--limit` needs a value")
        )]
    );
}

/// Writes `text` to the file at `path`, for a fixture that the test owns.
fn write(path: impl AsRef<Path>, text: impl AsRef<[u8]>) {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test writes fixtures into its own temporary folder"
    )]
    std::fs::write(path, text).unwrap();
}

/// Creates the folder at `path` and its parents, for a fixture that the
/// test owns.
fn make_dir(path: impl AsRef<Path>) {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test creates fixtures in its own temporary folder"
    )]
    std::fs::create_dir_all(path).unwrap();
}

/// A `till/commands-list/v1` document of a second tool, till.
const TILL: &str = r#"{"schema":"till/commands-list/v1","data":[
{"path":"till","arguments":[]},
{"path":"till sales","arguments":[]},
{"path":"till sales list","arguments":[]}
]}"#;

/// A `shelf/commands-list/v1` document whose `shelf call` runs the
/// capabilities of shelf's plugins, each named `<group>.<name>`, and whose
/// root takes `-C <DIR>`.
const DISPATCHER: &str = r#"{"schema":"shelf/commands-list/v1","data":[
{"path":"shelf","arguments":[
{"name":"-C","short":"-C","value_names":["DIR"],"many":false,"possible_values":[],"global":true},
{"name":"--json","short":null,"value_names":[],"many":false,"possible_values":[],"global":true}]},
{"path":"shelf call","arguments":[
{"name":"<TARGET>","short":null,"value_names":["TARGET"],"many":false,"possible_values":[],"global":false}]},
{"path":"shelf call books.add","arguments":[
{"name":"--title","short":null,"value_names":["TITLE"],"many":false,"possible_values":[],"global":false}]},
{"path":"shelf call lint.run","arguments":[]},
{"path":"shelf ls","arguments":[
{"name":"<PATH>","short":null,"value_names":["PATH"],"many":false,"possible_values":[],"global":false}]}
]}"#;

/// Returns the words of `line`, split at spaces.
fn words(line: &str) -> Vec<String> {
    line.split(' ').map(ToOwned::to_owned).collect()
}

/// Returns `line` with its short form read as [`DISPATCHER`]'s `shelf call`.
fn expanded(line: &str) -> String {
    let tree = Tree::read(&whole(DISPATCHER)).unwrap();
    expand(&tree, words(line), &[ShortForm::new("shelf call")]).join(" ")
}

#[test]
fn the_short_form_reads_a_word_that_is_no_command_of_the_root_as_a_group_of_the_dispatcher() {
    assert_eq!(expanded("shelf books add"), "shelf call books.add");
    assert_eq!(
        expanded("shelf books add --title Emma"),
        "shelf call books.add --title Emma"
    );
    assert_eq!(
        expanded("shelf -C <DIR> --json books add"),
        "shelf -C <DIR> --json call books.add"
    );
}

#[test]
fn the_short_form_leaves_a_command_of_the_root_and_a_line_it_cannot_read_alone() {
    for line in [
        "shelf call books.add",
        "shelf ls /books",
        "shelf books",
        "shelf books --all",
        "shelf --unknown books add",
        "shelf",
        "shelf lsit /books",
        "shelf 2fa add",
        "shelf help ls",
    ] {
        assert_eq!(expanded(line), line, "{line}");
    }
}

#[test]
fn a_short_form_line_is_checked_as_the_dispatched_command() {
    let tree = Tree::read(&whole(DISPATCHER)).unwrap();
    let rules = Rules {
        short_forms: vec![ShortForm::new("shelf call")],
        skipped: Vec::new(),
    };
    let text = "Run `shelf books add --title Emma`, then `shelf books gone`.\n";
    let file = PathBuf::from("SKILL.md");

    let checked = listing(
        &file,
        &[(file.clone(), text.to_owned())],
        &one(tree, "shelf"),
        &rules,
    );

    let spans: Vec<(&str, Option<&str>)> = checked
        .rows()
        .iter()
        .map(|row| (row.span.as_str(), row.reason.as_deref()))
        .collect();
    assert_eq!(
        spans,
        [
            (
                "shelf books gone",
                Some("`books.gone` is not a command of `shelf call`")
            ),
            ("shelf books add --title Emma", None),
        ]
    );
}

#[test]
fn a_short_form_line_that_names_no_capability_is_checked_as_written() {
    let tree = Tree::read(&whole(DISPATCHER)).unwrap();
    let rules = Rules {
        short_forms: vec![ShortForm::new("shelf call")],
        skipped: Vec::new(),
    };
    let text = "Run `shelf lsit /books`, then `shelf help ls`.\n";
    let file = PathBuf::from("SKILL.md");

    let checked = listing(
        &file,
        &[(file.clone(), text.to_owned())],
        &one(tree, "shelf"),
        &rules,
    );

    let spans: Vec<(&str, Option<&str>)> = checked
        .rows()
        .iter()
        .map(|row| (row.span.as_str(), row.reason.as_deref()))
        .collect();
    assert_eq!(
        spans,
        [
            (
                "shelf lsit /books",
                Some("`lsit` is not a command of `shelf`")
            ),
            ("shelf help ls", None),
        ]
    );
}

#[test]
fn a_skipped_group_gets_no_row_and_the_summary_counts_it() {
    let tree = Tree::read(&whole(DISPATCHER)).unwrap();
    let rules = Rules {
        short_forms: Vec::new(),
        skipped: vec![SkipGroup::new("shelf call", "lint")],
    };
    let text = "Run `shelf call lint.run`, `shelf call lint.gone` and `shelf call books.gone`.\n";
    let file = PathBuf::from("SKILL.md");

    let checked = listing(
        &file,
        &[(file.clone(), text.to_owned())],
        &one(tree, "shelf"),
        &rules,
    );

    assert_eq!(checked.rows().len(), 1);
    assert_eq!(
        checked.get_summary().unwrap().to_string(),
        "Checked 1 shelf command lines in SKILL.md, 1 failed and 2 were skipped."
    );
}

#[test]
fn a_span_is_checked_against_the_tool_whose_root_name_starts_it() {
    let shelf = Tree::read(&whole(DOCUMENT)).unwrap();
    let till = Tree::read(&whole(TILL)).unwrap();
    let text = "Run `shelf books list`, `till sales list`, `till sales lsit` and `git status`.\n";
    let file = PathBuf::from("SKILL.md");

    let checked = listing(
        &file,
        &[(file.clone(), text.to_owned())],
        &[Target::new(shelf, "shelf"), Target::new(till, "till")],
        &Rules::default(),
    );

    let spans: Vec<(&str, Option<&str>)> = checked
        .rows()
        .iter()
        .map(|row| (row.span.as_str(), row.reason.as_deref()))
        .collect();
    assert_eq!(
        spans,
        [
            (
                "till sales lsit",
                Some("`lsit` is not a command of `till sales`")
            ),
            ("shelf books list", None),
            ("till sales list", None),
        ]
    );
    assert_eq!(
        checked.get_summary().unwrap().to_string(),
        "Checked 3 shelf and till command lines in SKILL.md, and 1 failed."
    );
}

#[test]
fn two_tools_whose_root_names_match_are_refused() {
    let first = Tree::read(&whole(DOCUMENT)).unwrap();
    let second = Tree::read(&whole(DOCUMENT)).unwrap();
    let till = Tree::read(&whole(TILL)).unwrap();

    let Err(SkillError::SharedRoot {
        root,
        first,
        second,
    }) = claims(&[
        Target::new(first, "shelf"),
        Target::new(till, "till"),
        Target::new(second, "shelf-next"),
    ])
    else {
        panic!("two tools named shelf are accepted");
    };

    assert_eq!(
        (root.as_str(), first.as_str(), second.as_str()),
        ("shelf", "shelf", "shelf-next")
    );
}

#[test]
fn two_cargo_subcommands_share_the_root_cargo_and_are_accepted() {
    let crumbkit = DOCUMENT
        .replace("shelf", "cargo")
        .replace("cargo books", "cargo crumbkit");
    let other = DOCUMENT
        .replace("shelf", "cargo")
        .replace("cargo books", "cargo other");

    let accepted = claims(&[
        Target::new(Tree::read(&whole(&crumbkit)).unwrap(), "cargo-crumbkit"),
        Target::new(Tree::read(&whole(&other)).unwrap(), "cargo-other"),
    ]);

    assert!(accepted.is_ok());
}

#[test]
fn a_bare_capability_span_gives_no_row() {
    let tree = Tree::read(&whole(DISPATCHER)).unwrap();
    let rules = Rules {
        short_forms: vec![ShortForm::new("shelf call")],
        skipped: Vec::new(),
    };
    let text = "The capability `books.add` and the file `review.jsonl` are not command lines.\n";
    let file = PathBuf::from("SKILL.md");

    let checked = listing(
        &file,
        &[(file.clone(), text.to_owned())],
        &one(tree, "shelf"),
        &rules,
    );

    assert_eq!(checked.rows(), []);
}

/// Returns a new temporary folder that holds `skills`, a folder of a skill
/// `pr` with a `SKILL.md`.
#[cfg(unix)]
fn skills_folder() -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    make_dir(temp.path().join("real/pr"));
    write(temp.path().join("real/pr/SKILL.md"), "`shelf books list`\n");
    temp
}

/// Returns the paths that [`read`] gives for `path`.
fn read_paths(path: &Path) -> Vec<PathBuf> {
    read(path)
        .unwrap()
        .into_iter()
        .map(|(path, _)| path)
        .collect()
}

#[cfg(unix)]
#[test]
fn a_link_to_a_folder_is_followed_and_its_rows_name_the_path_through_the_link() {
    let temp = skills_folder();
    let skills = temp.path().join("skills");
    make_dir(&skills);
    std::os::unix::fs::symlink(temp.path().join("real/pr"), skills.join("pr")).unwrap();

    assert_eq!(read_paths(&skills), [skills.join("pr/SKILL.md")]);
}

#[cfg(unix)]
#[test]
fn a_link_given_as_the_skill_path_is_read_as_its_folder() {
    let temp = skills_folder();
    let skills = temp.path().join("skills");
    std::os::unix::fs::symlink(temp.path().join("real"), &skills).unwrap();

    assert_eq!(read_paths(&skills), [skills.join("pr/SKILL.md")]);
}

#[cfg(unix)]
#[test]
fn a_link_that_loops_back_to_a_folder_above_it_is_read_once() {
    let temp = skills_folder();
    let real = temp.path().join("real");
    std::os::unix::fs::symlink(&real, real.join("pr/again")).unwrap();

    assert_eq!(read_paths(&real), [real.join("pr/SKILL.md")]);
}

#[cfg(unix)]
#[test]
fn a_dangling_link_fails_naming_the_link() {
    let temp = skills_folder();
    let real = temp.path().join("real");
    std::os::unix::fs::symlink(temp.path().join("gone"), real.join("old")).unwrap();

    let Err(SkillError::Unreadable { path, .. }) = read(&real) else {
        panic!("a folder with a dangling link is read");
    };

    assert_eq!(path, real.join("old"));
}

#[test]
fn an_entry_whose_name_starts_with_a_dot_is_skipped() {
    let temp = tempfile::tempdir().unwrap();
    let skills = temp.path();
    for file in ["pr/SKILL.md", ".trash/pr/SKILL.md", "pr/.draft.md"] {
        let path = skills.join(file);
        make_dir(path.parent().unwrap());
        write(path, "`shelf books lsit`\n");
    }

    assert_eq!(read_paths(skills), [skills.join("pr/SKILL.md")]);
}

#[test]
fn the_skill_check_document_with_every_field_has_the_schema_of_the_compact_document() {
    assert_eq!(
        crumbkit::schemas::full_document_schema(TOOL_SKILL_CHECK),
        crumbkit::schemas::document_schema(TOOL_SKILL_CHECK)
    );
}

/// A skill file whose fenced blocks hold a double-quoted string over two
/// lines and a single quote that the block never closes.
const QUOTED: &str = "\
```sh
shelf books list --limit \"5
\" --json
shelf books lsit
```

```sh
shelf books list --limit '5
shelf books list
```
";

#[test]
fn a_quoted_string_over_several_lines_of_a_fenced_block_is_read_as_one_command_line() {
    let tree = Tree::read(&whole(DOCUMENT)).unwrap();

    let file = PathBuf::from("skill/SKILL.md");
    let checked = listing(
        &file,
        &[(file.clone(), QUOTED.to_owned())],
        &one(tree, "shelf"),
        &Rules::default(),
    );

    assert_eq!(
        checked.rows(),
        [
            row(
                4,
                "shelf books lsit",
                Some("`lsit` is not a command of `shelf books`")
            ),
            row(
                8,
                "shelf books list --limit '5",
                Some("the command line has an unclosed quote")
            ),
            row(2, "shelf books list --limit \"5", None),
        ]
    );
}

/// A skill file whose fenced block holds a line of prose with an apostrophe
/// between two command lines of the tool.
const APOSTROPHE: &str = "\
```sh
shelf books list --limit 5
It's done.
shelf books lsit
```
";

#[test]
fn a_line_that_is_no_command_line_and_holds_an_apostrophe_joins_no_later_line() {
    let tree = Tree::read(&whole(DOCUMENT)).unwrap();

    let file = PathBuf::from("skill/SKILL.md");
    let checked = listing(
        &file,
        &[(file.clone(), APOSTROPHE.to_owned())],
        &one(tree, "shelf"),
        &Rules::default(),
    );

    assert_eq!(
        checked.rows(),
        [
            row(
                4,
                "shelf books lsit",
                Some("`lsit` is not a command of `shelf books`")
            ),
            row(2, "shelf books list --limit 5", None),
        ]
    );
}

#[test]
fn a_short_form_keeps_the_words_of_its_dispatcher() {
    let form = ShortForm::parse("board \t call").unwrap();

    assert_eq!(form.words(), ["board", "call"]);
    assert!(ShortForm::parse("board").is_err());
}
