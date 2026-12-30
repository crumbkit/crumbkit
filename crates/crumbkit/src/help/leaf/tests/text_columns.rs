//! Tests for the help of a leaf whose row type names its text columns
//! (ADR-0313).

use std::process::ExitCode;

use clap::{Arg, ArgAction, Args as _, Command};
use schemars::JsonSchema;
use serde::Serialize;

use super::{help, leaves};
use crate::help::Leaf;
use crate::parse::tests::parse_tree_to;
use crate::{Document, Line, Row, Sink, Tool, ViewFlags};

/// A planet whose text shows its name and distance.
#[derive(Serialize, JsonSchema)]
struct Planet {
    /// The planet's name.
    name: String,
    /// The planet's mass in Earth masses.
    mass: f64,
    /// The number of the planet's known moons.
    moons: u32,
    /// How far the planet is from its star.
    distance: String,
}

impl Row for Planet {
    const COLUMNS: &'static [&'static str] = &["name", "mass"];
    const LONG_COLUMNS: &'static [&'static str] = &["moons"];
    const TEXT_COLUMNS: &'static [&'static str] = &["name", "distance"];
}

/// A star, whose text shows its compact columns.
#[derive(Serialize, JsonSchema)]
struct Star {
    /// The star's name.
    name: String,
    /// The star's age in years.
    age: u64,
}

impl Row for Star {
    const COLUMNS: &'static [&'static str] = &["name"];
    const LONG_COLUMNS: &'static [&'static str] = &["age"];
}

/// A comet, whose JSON holds every field.
#[derive(Serialize, JsonSchema)]
struct Comet {
    /// The comet's name.
    name: String,
    /// The comet's period in years.
    period: u32,
}

impl Row for Comet {
    const COLUMNS: &'static [&'static str] = &["name"];
    const TEXT_COLUMNS: &'static [&'static str] = &["name", "period"];
    const WHOLE: bool = true;
}

/// A meteor, whose default text is a line of its own.
#[derive(Serialize, JsonSchema)]
struct Meteor {
    /// The meteor's name.
    name: String,
    /// The meteor's speed in kilometres per second.
    speed: u32,
}

impl Row for Meteor {
    const COLUMNS: &'static [&'static str] = &["name", "speed"];
    const TEXT_COLUMNS: &'static [&'static str] = &["name"];
    const LINE: Option<Line<Self>> = Some(Line::new("<NAME> falls", |meteor| {
        Some(format!("{} falls", meteor.name))
    }));
}

const PLANETS: Document<Vec<Planet>> = Document::new("tool", "planets", 1, "The test rows.");
const STARS: Document<Vec<Star>> = Document::new("tool", "stars", 1, "The test rows.");
const COMETS: Document<Vec<Comet>> = Document::new("tool", "comets", 1, "The test rows.");
const METEORS: Document<Vec<Meteor>> = Document::new("tool", "meteors", 1, "The test rows.");
const TOOL: Tool = leaves(&[
    Leaf::new(&["planets", "list"]).document(PLANETS),
    Leaf::new(&["stars"]).document(STARS),
    Leaf::new(&["comets"]).document(COMETS),
    Leaf::new(&["meteors"]).document(METEORS),
]);

/// Returns the long help of the command at `path`, in a tree whose view
/// flags are `flags`, with each run of white space as one space.
fn page(flags: fn(Command) -> Command, path: &[&str]) -> String {
    let planets = Command::new("planets").subcommand(Command::new("list"));
    let tree = flags(Command::new("tool"))
        .subcommand(planets)
        .subcommand(Command::new("stars"))
        .subcommand(Command::new("comets"))
        .subcommand(Command::new("meteors"));
    let args = [&["tool"], path, &["--help"]].concat();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let result = parse_tree_to::<()>(&mut Sink::new(&mut out, &mut err), tree, &TOOL, &args);
    assert_eq!(result.err().map(ExitCode::from), Some(ExitCode::SUCCESS));
    let page = String::from_utf8(out).unwrap();
    page.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn long_help_lists_the_text_columns_then_what_json_and_long_add() {
    let page = help(&TOOL, &["tool", "planets", "list", "--help"]);

    assert!(
        page.ends_with(
            "\
Columns of the text table:
  name      The planet's name.
  distance  How far the planet is from its star.

In the JSON only with --full or --fields: distance

Columns that --long or --json adds:
  mass  The planet's mass in Earth masses.

Columns that --long adds:
  moons  The number of the planet's known moons.
"
        ),
        "{page}"
    );
}

#[test]
fn the_help_of_fields_and_long_describes_the_text_table() {
    let page = page(ViewFlags::augment_args, &["planets", "list"]);

    for expected in [
        "Print only these comma-separated fields, in this order. The default text prints the columns of the text table.",
        "Add the other columns after those of the text table. The default text prints only the columns of the text table.",
    ] {
        assert!(page.contains(expected), "{page}");
    }
    assert!(!page.contains("compact"), "{page}");
}

#[test]
fn the_help_of_a_leaf_with_a_text_line_says_that_the_default_prints_lines() {
    let page = page(ViewFlags::augment_args, &["meteors"]);

    for expected in [
        "Print only these comma-separated fields, in this order. The default text prints a line for each row.",
        "Print the text table, with the other columns after its own. The default text prints a line for each row.",
    ] {
        assert!(page.contains(expected), "{page}");
    }
    assert!(!page.contains("default text prints only"), "{page}");
}

#[test]
fn a_tool_that_writes_its_own_help_for_a_view_flag_keeps_it() {
    let own = |command: Command| {
        command.arg(
            Arg::new(ViewFlags::LONG_ID)
                .long("long")
                .global(true)
                .action(ArgAction::SetTrue)
                .help("Print the wide table"),
        )
    };

    let page = page(own, &["planets", "list"]);

    assert!(page.contains("--long Print the wide table"), "{page}");
}

#[test]
fn a_leaf_without_text_columns_keeps_the_help_of_fields_and_long() {
    let page = page(ViewFlags::augment_args, &["stars"]);

    for expected in [
        "The default prints the compact columns.",
        "The default prints only the compact columns.",
    ] {
        assert!(page.contains(expected), "{page}");
    }
}

#[test]
fn help_names_no_text_only_field_when_the_json_holds_every_field() {
    let page = page(ViewFlags::augment_args, &["comets"]);

    assert!(page.contains("Columns of the text table:"), "{page}");
    assert!(!page.contains("In the JSON only"), "{page}");
}

#[test]
fn the_document_describes_the_same_columns_as_a_row_type_without_text_columns() {
    let leaf = TOOL.get_help().get_leaves().first().unwrap();
    let document = leaf.get_document().unwrap();
    let names: Vec<_> = document
        .column_descriptions()
        .iter()
        .map(|column| (column.name(), column.is_long()))
        .collect();

    assert_eq!(names, [("name", false), ("mass", false), ("moons", true)]);
}
