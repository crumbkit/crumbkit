//! Tests for the help of a leaf whose row type names its text columns
//! (ADR-0313).

use schemars::JsonSchema;
use serde::Serialize;

use super::{help, leaves};
use crate::help::Leaf;
use crate::{Document, Row, Tool};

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

const PLANETS: Document<Vec<Planet>> = Document::new("tool", "planets", 1, "The test rows.");
const TOOL: Tool = leaves(&[Leaf::new(&["planets", "list"]).document(PLANETS)]);

#[test]
fn long_help_lists_the_text_columns_then_what_json_and_long_add() {
    let page = help(&TOOL, &["tool", "planets", "list", "--help"]);

    assert!(
        page.ends_with(
            "\
Columns of the text table:
  name      The planet's name.
  distance  How far the planet is from its star.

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
