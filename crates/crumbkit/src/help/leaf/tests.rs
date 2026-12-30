//! Tests for leaves: the examples and columns that `parse_to` adds to the
//! help of a leaf, and the examples that `extend` adds.

use crate::parse::tests::parse_tree_to;
use std::borrow::Cow;
use std::cell::Cell;
use std::process::ExitCode;

use clap::{Arg, ArgAction, Command};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Serialize;

use super::{Example, Leaf};
use crate::help::{Help, extend};
use crate::{Document, Prose, Row, Sink, Tool};

mod document;
mod notes;
mod text_columns;

/// Returns a tool record whose help declares `leaves`.
const fn leaves(leaves: &'static [Leaf]) -> Tool {
    Tool::new().help(Help::new().leaves(leaves))
}

/// A tool with a global flag and one group of two leaves.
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
                .subcommand(
                    Command::new("list").about("List the planets").arg(
                        Arg::new("all")
                            .long("all")
                            .action(ArgAction::SetTrue)
                            .help("List every planet"),
                    ),
                )
                .subcommand(
                    Command::new("show")
                        .about("Show planets by name")
                        .arg(Arg::new("names").value_name("NAME").num_args(1..)),
                ),
        )
}

/// A row whose every column has a one-paragraph description.
#[derive(Serialize, JsonSchema)]
struct Planet {
    /// The planet's name.
    name: String,
    /// The planet's mass in Earth masses.
    mass: f64,
    /// The number of the planet's known moons.
    moons: u32,
}

impl Row for Planet {
    const COLUMNS: &'static [&'static str] = &["name", "mass"];
    const LONG_COLUMNS: &'static [&'static str] = &["moons"];
}

/// The document of `tool planets list`.
const PLANETS: Document<Vec<Planet>> = Document::new("tool", "planets", 1, "The test rows.");

/// The examples of `tool planets list`.
const EXAMPLES: &[Example] = &[
    Example::new(&[], "List the first planets"),
    Example::new(&["--all"], "List every planet"),
];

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

#[test]
fn short_help_lists_the_examples_after_the_options_then_the_global_flags_and_the_next_line() {
    const TOOL: Tool = leaves(&[Leaf::new(&["planets", "list"])
        .examples(EXAMPLES)
        .document(PLANETS)]);

    let expected = "\
List the planets

Usage: tool planets list [OPTIONS]

Options:
      --all   List every planet
  -h, --help  Print help (see more with '--help')

Examples:
  tool planets list
  tool planets list --all

Global flags: --json. `tool planets list --help` describes them.
Next: tool planets list --help explains each column.
";
    assert_eq!(help(&TOOL, &["tool", "planets", "list", "-h"]), expected);
}

#[test]
fn long_help_lists_each_example_with_its_description_and_then_the_columns() {
    const TOOL: Tool = leaves(&[Leaf::new(&["planets", "list"])
        .examples(EXAMPLES)
        .document(PLANETS)]);

    let expected = "\
List the planets

Usage: tool planets list [OPTIONS]

Options:
      --all
          List every planet

      --json
          Print JSON

  -h, --help
          Print help (see a summary with '-h')

Examples:
  tool planets list
          List the first planets

  tool planets list --all
          List every planet

Columns:
  name  The planet's name.
  mass  The planet's mass in Earth masses.

Columns that --long adds:
  moons  The number of the planet's known moons.
";
    assert_eq!(
        help(&TOOL, &["tool", "planets", "list", "--help"]),
        expected
    );
}

#[test]
fn a_leaf_without_a_document_shows_its_examples_without_a_next_line_or_columns() {
    const TOOL: Tool = leaves(&[Leaf::new(&["planets", "list"]).examples(EXAMPLES)]);

    let short = help(&TOOL, &["tool", "planets", "list", "-h"]);
    let long = help(&TOOL, &["tool", "planets", "list", "--help"]);

    assert!(
        short.ends_with(
            "\
Examples:
  tool planets list
  tool planets list --all

Global flags: --json. `tool planets list --help` describes them.
"
        ),
        "{short}"
    );
    assert!(
        long.ends_with(
            "\
  tool planets list --all
          List every planet
"
        ),
        "{long}"
    );
}

#[test]
fn a_leaf_without_examples_has_no_examples_section() {
    const TOOL: Tool = leaves(&[Leaf::new(&["planets", "list"]).document(PLANETS)]);

    let short = help(&TOOL, &["tool", "planets", "list", "-h"]);
    let long = help(&TOOL, &["tool", "planets", "list", "--help"]);

    assert!(!short.contains("Examples:"), "{short}");
    assert!(
        short.ends_with("Next: tool planets list --help explains each column.\n"),
        "{short}"
    );
    assert!(!long.contains("Examples:"), "{long}");
    assert!(
        long.contains("Print help (see a summary with '-h')\n\nColumns:\n"),
        "{long}"
    );
}

#[test]
fn a_leaf_whose_document_is_prose_has_no_column_line_and_no_columns_section() {
    const COUNT: Document<Prose<String>> = Document::new("tool", "count", 1, "The count.");
    const TOOL: Tool = leaves(&[Leaf::new(&["planets", "list"]).document(COUNT)]);

    let short = help(&TOOL, &["tool", "planets", "list", "-h"]);
    let long = help(&TOOL, &["tool", "planets", "list", "--help"]);

    assert!(!short.contains("explains each column"), "{short}");
    assert!(!long.contains("Columns:"), "{long}");
}

#[test]
fn an_example_without_a_description_prints_its_command_line_alone_in_long_help() {
    const TOOL: Tool =
        leaves(&[Leaf::new(&["planets", "show"])
            .examples(&[Example::new(&["Mars", "Ceres's moon"], "")])]);

    let long = help(&TOOL, &["tool", "planets", "show", "--help"]);

    assert!(
        long.ends_with("Examples:\n  tool planets show Mars 'Ceres'\\''s moon'\n"),
        "{long}"
    );
}

#[test]
fn an_example_holds_the_preconditions_that_it_needs_and_help_does_not_show_them() {
    const EXAMPLE: Example = Example::new(&["--all"], "Restart every container").needs(&["docker"]);
    const TOOL: Tool = Tool::new()
        .help(Help::new().leaves(&[Leaf::new(&["planets", "show"]).examples(&[EXAMPLE])]));

    let long = help(&TOOL, &["tool", "planets", "show", "--help"]);

    assert_eq!(EXAMPLE.get_needs(), ["docker"]);
    assert!(
        long.ends_with("Examples:\n  tool planets show --all\n          Restart every container\n"),
        "{long}"
    );
}

#[test]
fn an_example_needs_no_precondition_until_it_names_one() {
    assert_eq!(Example::new(&[], "").get_needs(), [""; 0]);
}

/// A row with a column without a description and a column whose
/// description has two paragraphs.
#[derive(Serialize, JsonSchema)]
struct Moon {
    /// The moon's name.
    ///
    /// A moon without a name prints its provisional designation.
    name: String,
    planet: String,
}

impl Row for Moon {
    const COLUMNS: &'static [&'static str] = &["name", "planet"];
}

/// A tool record whose `tool planets show` prints moons.
const MOONS: Tool =
    leaves(&[
        Leaf::new(&["planets", "show"]).document(Document::<Vec<Moon>>::new(
            "tool",
            "moons",
            1,
            "The test rows.",
        )),
    ]);

#[test]
fn a_column_without_a_description_prints_its_name_alone() {
    let long = help(&MOONS, &["tool", "planets", "show", "--help"]);

    assert!(long.ends_with("\n  planet\n"), "{long}");
}

#[test]
fn a_column_description_with_several_paragraphs_prints_its_first() {
    let long = help(&MOONS, &["tool", "planets", "show", "--help"]);

    assert!(long.contains("\n  name    The moon's name.\n"), "{long}");
}

thread_local! {
    /// How many times this thread built the JSON Schema of `Counted`.
    static SCHEMAS: Cell<usize> = const { Cell::new(0) };
}

/// A row type that counts how many times its JSON Schema is built.
#[derive(Serialize)]
struct Counted {
    id: u32,
}

impl JsonSchema for Counted {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Counted")
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        SCHEMAS.set(SCHEMAS.get() + 1);
        json_schema!({ "type": "object", "properties": { "id": { "type": "integer" } } })
    }
}

impl Row for Counted {
    const COLUMNS: &'static [&'static str] = &["id"];
}

#[test]
fn the_schema_is_built_only_when_the_words_ask_for_long_help() {
    const TOOL: Tool =
        leaves(&[
            Leaf::new(&["planets", "show"]).document(Document::<Vec<Counted>>::new(
                "tool",
                "counted",
                1,
                "The test rows.",
            )),
        ]);
    let run = |args: &[&str]| {
        let _ = parse_tree_to::<()>(&mut Sink::new(Vec::new(), Vec::new()), tree(), &TOOL, args);
        SCHEMAS.get()
    };

    assert_eq!(run(&["tool", "planets", "show", "Mars"]), 0);
    assert_eq!(run(&["tool", "planets", "show", "-h"]), 0);
    assert_eq!(run(&["tool", "planets", "show", "Mars", "--", "--help"]), 0);
    let after_long_help = run(&["tool", "planets", "show", "--help"]);
    assert!(after_long_help > 0);
    assert!(run(&["tool", "help", "planets", "show"]) > after_long_help);
}

#[test]
fn a_leaf_off_the_typed_path_keeps_its_help() {
    const TOOL: Tool = leaves(&[Leaf::new(&["planets", "list"])
        .examples(EXAMPLES)
        .document(PLANETS)]);

    let result = parse_tree_to::<()>(
        &mut Sink::new(Vec::new(), Vec::new()),
        tree(),
        &TOOL,
        ["tool", "planets", "show", "Mars"],
    );

    let Ok(((), mut command)) = result else {
        panic!("the command line did not parse");
    };
    let list = command
        .command()
        .find_subcommand("planets")
        .and_then(|planets| planets.find_subcommand("list"))
        .unwrap();
    assert_eq!(list.get_after_help(), None);
    assert_eq!(list.get_after_long_help(), None);
}

#[test]
fn extend_gives_each_leaf_its_examples_and_no_columns() {
    const TOOL: Tool = leaves(&[Leaf::new(&["planets", "list"])
        .examples(EXAMPLES)
        .document(PLANETS)]);

    let mut tree = extend(tree(), &TOOL);
    let list = tree
        .find_subcommand_mut("planets")
        .and_then(|planets| planets.find_subcommand_mut("list"))
        .unwrap();

    let short = list.render_help().to_string();
    let long = list.render_long_help().to_string();
    assert!(
        short.ends_with("\n\nExamples:\n  tool planets list\n  tool planets list --all\n"),
        "{short}"
    );
    assert!(
        long.ends_with("\n\n  tool planets list --all\n          List every planet\n"),
        "{long}"
    );
}

#[test]
fn help_extend_applies_the_examples_of_a_lazy_group_s_leaves() {
    const TOOL: Tool = leaves(&[Leaf::new(&["planets", "list"]).examples(EXAMPLES)]);

    let lazy = Command::new("tool").subcommand(
        Command::new("planets")
            .subcommand_value_name("COMMAND")
            .defer(|group| group.subcommand(Command::new("list").about("List the planets"))),
    );
    let mut tree = extend(lazy, &TOOL);
    let list = tree
        .find_subcommand_mut("planets")
        .and_then(|planets| planets.find_subcommand_mut("list"))
        .unwrap();

    let short = list.render_help().to_string();
    assert!(
        short.ends_with("\n\nExamples:\n  tool planets list\n  tool planets list --all\n"),
        "{short}"
    );
}

#[test]
fn a_leaf_that_extend_already_gave_its_examples_prints_them_once_through_parse() {
    const TOOL: Tool = leaves(&[Leaf::new(&["planets", "list"])
        .examples(EXAMPLES)
        .document(PLANETS)]);

    for flag in ["-h", "--help"] {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let result = parse_tree_to::<()>(
            &mut Sink::new(&mut out, &mut err),
            extend(tree(), &TOOL),
            &TOOL,
            ["tool", "planets", "list", flag],
        );

        assert_eq!(result.err().map(ExitCode::from), Some(ExitCode::SUCCESS));
        let page = String::from_utf8(out).unwrap();
        assert_eq!(
            page,
            help(&TOOL, &["tool", "planets", "list", flag]),
            "{flag}"
        );
    }
}

#[test]
fn extend_applies_only_the_first_of_two_leaves_with_one_path() {
    const TOOL: Tool = leaves(&[
        Leaf::new(&["planets", "show"]).examples(&[Example::new(&["Mars"], "")]),
        Leaf::new(&["planets", "show"]).examples(&[Example::new(&["Venus"], "")]),
    ]);

    let mut tree = extend(tree(), &TOOL);
    let show = tree
        .find_subcommand_mut("planets")
        .and_then(|planets| planets.find_subcommand_mut("show"))
        .unwrap();

    let short = show.render_help().to_string();
    assert!(short.ends_with("\n  tool planets show Mars\n"), "{short}");
}

#[test]
fn column_descriptions_lists_the_columns_and_then_the_long_columns_in_declared_order() {
    let columns = Leaf::new(&["planets", "list"])
        .document(PLANETS)
        .get_document()
        .unwrap()
        .column_descriptions();

    let read: Vec<(&str, bool, bool, Option<&str>)> = columns
        .iter()
        .map(|column| {
            (
                column.name(),
                column.is_long(),
                column.is_property(),
                column.description(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            ("name", false, true, Some("The planet's name.")),
            (
                "mass",
                false,
                true,
                Some("The planet's mass in Earth masses.")
            ),
            (
                "moons",
                true,
                true,
                Some("The number of the planet's known moons.")
            ),
        ]
    );
}

/// A row with a column whose name is not a field.
#[derive(Serialize, JsonSchema)]
struct Comet {
    /// The comet's name.
    name: String,
}

impl Row for Comet {
    const COLUMNS: &'static [&'static str] = &["name", "period"];
}

#[test]
fn column_descriptions_reports_a_column_that_is_not_a_property_and_one_without_a_description() {
    let comets = Leaf::new(&["planets", "show"])
        .document(Document::<Vec<Comet>>::new(
            "tool",
            "comets",
            1,
            "The test rows.",
        ))
        .get_document()
        .unwrap()
        .column_descriptions();
    let moons = Leaf::new(&["planets", "show"])
        .document(Document::<Vec<Moon>>::new(
            "tool",
            "moons",
            1,
            "The test rows.",
        ))
        .get_document()
        .unwrap()
        .column_descriptions();

    assert_eq!(comets[1].name(), "period");
    assert!(!comets[1].is_property());
    assert_eq!(comets[1].description(), None);
    assert_eq!(moons[1].name(), "planet");
    assert!(moons[1].is_property());
    assert_eq!(moons[1].description(), None);
}

/// A row type whose schema lists its variants under `oneOf`, one inline and
/// one through a `$ref`, and has no top-level `properties`.
#[derive(Serialize, JsonSchema)]
#[serde(tag = "kind")]
#[expect(
    dead_code,
    reason = "the test reads only the schema of the type, so it builds no value"
)]
enum Body {
    Star(Star),
    Moon {
        /// The moon's name.
        name: String,
    },
}

/// A star, which `Body`'s schema reaches through a `$ref`.
#[derive(Serialize, JsonSchema)]
struct Star {
    /// The star's surface temperature in kelvin.
    kelvin: u32,
}

impl Row for Body {
    const COLUMNS: &'static [&'static str] = &["kind", "name", "kelvin"];
}

#[test]
fn column_descriptions_read_the_fields_of_each_variant_of_a_row_type() {
    let columns = Leaf::new(&["planets", "show"])
        .document(Document::<Vec<Body>>::new(
            "tool",
            "bodies",
            1,
            "The test rows.",
        ))
        .get_document()
        .unwrap()
        .column_descriptions();

    let read: Vec<(&str, bool, Option<&str>)> = columns
        .iter()
        .map(|column| (column.name(), column.is_property(), column.description()))
        .collect();
    assert_eq!(
        read,
        [
            ("kind", true, None),
            ("name", true, Some("The moon's name.")),
            (
                "kelvin",
                true,
                Some("The star's surface temperature in kelvin.")
            ),
        ]
    );
}

/// A row whose `problem` field marks a problem and whose `wear` field marks
/// a warning.
#[derive(Serialize, JsonSchema)]
struct Book {
    /// The book's title.
    title: String,
    /// What is wrong with the book, or nothing.
    problem: String,
    /// How worn the book is, or nothing.
    wear: String,
}

impl Row for Book {
    const COLUMNS: &'static [&'static str] = &["title", "problem", "wear"];
    const PROBLEM: Option<crate::Problem<Self>> = Some(crate::Problem::field("problem"));
    const WARNING: Option<crate::Warning<Self>> = Some(crate::Warning::field("wear"));
}

/// A row whose warning column shows a state that a function decides.
#[derive(Serialize, JsonSchema)]
struct Loan {
    /// The loan's id.
    id: String,
    /// Whether the loan is late.
    late: bool,
}

impl Row for Loan {
    const COLUMNS: &'static [&'static str] = &["id", "late"];
    const WARNING: Option<crate::Warning<Self>> =
        Some(crate::Warning::by("late", |loan| loan.late));
}

#[test]
fn the_help_of_a_leaf_with_a_warning_field_prints_a_warnings_line_after_the_problems_line() {
    const TOOL: Tool =
        leaves(
            &[Leaf::new(&["planets", "list"]).examples(EXAMPLES).document(
                Document::<Vec<Book>>::new("tool", "books", 1, "The test rows."),
            )],
        );

    let page = help(&TOOL, &["tool", "planets", "list", "-h"]);

    let problems = "Problems: a value in the problem column marks a row with a problem, and the command then exits with 1.\n";
    let warnings = "Warnings: a value in the wear column marks a row with a warning, and the exit code does not change.\n";
    assert!(page.contains(&format!("{problems}{warnings}")), "{page}");
}

#[test]
fn the_help_of_a_leaf_with_a_warning_by_a_function_prints_no_warnings_line() {
    const TOOL: Tool =
        leaves(
            &[Leaf::new(&["planets", "list"]).examples(EXAMPLES).document(
                Document::<Vec<Loan>>::new("tool", "loans", 1, "The test rows."),
            )],
        );

    let page = help(&TOOL, &["tool", "planets", "list", "-h"]);

    assert!(!page.contains("Warnings:"), "{page}");
}
