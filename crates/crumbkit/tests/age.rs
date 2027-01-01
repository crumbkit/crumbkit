//! A tool outside crumbkit whose rows hold an `Age` column, which prints a
//! compact age in the text table and in a stream's text lines, and an RFC
//! 3339 time in every JSON form.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use clap::{Parser, Subcommand};
use crumbkit::{Age, Document, Error, Row, Run, Sink, Tool, ViewFlags};
use schemars::JsonSchema;
use serde::Serialize;

/// A tool with a `list` command.
#[derive(Parser)]
#[command(name = "files")]
struct Cli {
    #[command(subcommand)]
    command: Command,
    #[command(flatten)]
    view: ViewFlags,
}

#[derive(Subcommand)]
enum Command {
    /// Lists the files.
    List,
}

/// A file and when it last changed.
#[derive(Serialize, JsonSchema)]
struct File {
    /// The file's name.
    name: &'static str,
    /// When the file last changed.
    changed: Age,
    /// When the file was last read, if it was.
    read: Option<Age>,
    /// The file's size in bytes.
    size: u64,
}

impl Row for File {
    const COLUMNS: &'static [&'static str] = &["name", "changed", "read"];
}

const FILES: Document<Vec<File>> = Document::new("files", "files", 1, "The files.");

/// The time the file changed, 2026-10-07T12:01:07.120Z.
fn changed() -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(1_791_374_467_120)
}

/// The current time that the tool passes, 3 hours and 25 minutes after the
/// file changed.
fn now() -> SystemTime {
    changed() + Duration::from_secs(3 * 3_600 + 25 * 60)
}

/// One file that changed 3 hours ago and was never read.
fn file() -> File {
    File {
        name: "notes.txt",
        changed: Age::since(changed(), now()),
        read: None,
        size: 12,
    }
}

/// Parses `files` followed by `args`, and returns the output, or `None`
/// when the line does not parse.
fn parse(args: &[&str]) -> Option<Run> {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let words = ["files"].iter().chain(args);
    let parsed = crumbkit::parse_to::<Cli>(&mut Sink::new(&mut out, &mut err), &Tool::new(), words);
    parsed.ok().map(|(_tool, output)| output)
}

/// Runs `files list` with `flags` and returns what it printed on standard
/// output, or `None` when the line does not parse or the output is not
/// UTF-8.
fn list(flags: &[&str]) -> Option<String> {
    let output = parse(&[&["list"], flags].concat())?;
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = crumbkit::finish_to(
        &mut Sink::new(&mut out, &mut err),
        output,
        FILES,
        Ok::<_, Error>(vec![file()]),
    );
    assert_eq!(code, 0, "{}", String::from_utf8_lossy(&err));
    String::from_utf8(out).ok()
}

#[test]
fn the_text_table_shows_an_age_column_as_a_compact_age() {
    // The file was never read, so `read` is null in the only row and the
    // table leaves its column out.
    let expected = "\
NAME       CHANGED
notes.txt  3h
";
    assert_eq!(list(&[]).unwrap(), expected);
}

#[test]
fn json_holds_an_age_column_as_an_rfc_3339_time() {
    let json = list(&["--json"]).unwrap();

    assert!(
        json.contains(r#""changed":"2026-10-07T12:01:07.120Z","read":null"#),
        "{json}"
    );
    assert!(!json.contains("3h"), "{json}");
}

#[test]
fn json_with_fields_holds_an_age_column_as_an_rfc_3339_time() {
    let json = list(&["--json", "--fields", "changed"]).unwrap();

    assert!(
        json.contains(r#""data":[{"changed":"2026-10-07T12:01:07.120Z"}]"#),
        "{json}"
    );
}

#[test]
fn json_with_full_holds_an_age_field_as_an_rfc_3339_time() {
    let json = list(&["--json", "--full"]).unwrap();

    assert!(
        json.contains(r#""changed":"2026-10-07T12:01:07.120Z","read":null,"size":12"#),
        "{json}"
    );
}

#[test]
fn the_fields_flag_names_an_age_column_in_text() {
    let expected = "\
CHANGED
3h
";
    assert_eq!(list(&["--fields", "changed"]).unwrap(), expected);
}

#[test]
fn a_tool_that_serializes_a_row_itself_gets_the_rfc_3339_time() {
    let json = serde_json::to_string(&file()).unwrap();

    assert!(
        json.contains(r#""changed":"2026-10-07T12:01:07.120Z""#),
        "{json}"
    );
}
