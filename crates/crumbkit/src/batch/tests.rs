//! Tests for batches.

use std::fmt;

use schemars::JsonSchema;
use serde::Serialize;

use super::Batch;
use crate::Rows;
use crate::row::Sealed;
use crate::{Call, Code, Failure, Listing, Recovery, Row, Shape};

const NOT_FOUND: Code<'static> = Code::from_spelling("solar::planets::not_found");

#[derive(Serialize, JsonSchema)]
struct Planet {
    name: &'static str,
}

impl Row for Planet {
    const COLUMNS: &'static [&'static str] = &["name"];
}

fn saturn() -> Planet {
    Planet { name: "Saturn" }
}

fn planet(name: &'static str) -> Planet {
    Planet { name }
}

#[derive(Debug)]
struct Missing(&'static str);

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the solar system has no planet {}", self.0)
    }
}

impl std::error::Error for Missing {}

impl Failure for Missing {
    fn code(&self) -> Code<'_> {
        NOT_FOUND
    }

    fn recovery(&self) -> Recovery {
        Recovery::Run(Call::new(&["list"]))
    }
}

#[test]
fn only_a_batch_returns_failures_from_rows() {
    let vec = vec![saturn()];
    let listing = Listing::new(vec![saturn()], 1);
    let mut batch = Batch::new(&["Saturn", "Vulcan"]);
    batch.extend([Ok(saturn()), Err(Missing("Vulcan"))]);
    let mut empty: Batch<Planet, Missing> = Batch::new(&["Saturn"]);
    empty.push(Ok(saturn()));

    assert!(saturn().failures().is_none());
    assert!(vec.failures().is_none());
    assert!(listing.failures().is_none());
    let failures = Rows::failures(&batch).unwrap();
    assert_eq!(failures.len(), 1);
    assert_eq!(
        failures[0].to_string(),
        "the solar system has no planet Vulcan"
    );
    assert_eq!(Rows::failures(&empty).map(|list| list.len()), Some(0));
}

#[test]
fn a_batch_counts_its_pushed_results_as_its_rows_plus_its_failures() {
    let mut batch = Batch::new(&["Mars", "Vulcan", "Venus", "Pluto"]);
    assert_eq!(batch.pushed(), 0);

    batch.push(Ok(planet("Mars")));
    batch.push(Err(Missing("Vulcan")));
    batch.push(Ok(planet("Venus")));

    assert_eq!(batch.pushed(), batch.rows().len() + batch.failures().len());
}

#[test]
fn a_batch_names_its_shape() {
    assert_eq!(<Batch<Planet, Missing> as Sealed>::SHAPE, Shape::Batch);
}

#[test]
fn a_batch_holds_its_rows_and_failures_in_the_order_of_their_keys() {
    let mut batch = Batch::new(&["Mars", "Vulcan", "Venus"]);
    batch.push(Ok(planet("Mars")));
    batch.push(Err(Missing("Vulcan")));
    batch.push(Ok(planet("Venus")));

    let names: Vec<_> = batch.rows().iter().map(|row| row.name).collect();
    assert_eq!(names, ["Mars", "Venus"]);
    assert_eq!(Rows::failures(&batch).map(|list| list.len()), Some(1));
}

#[test]
fn a_batch_keeps_the_index_and_key_of_each_failure() {
    let mut batch = Batch::new(&["Vulcan", "Mars", "Vulcan"]);
    batch.push(Err(Missing("Vulcan")));
    batch.push(Ok(planet("Mars")));
    batch.push(Err(Missing("Vulcan")));

    assert_eq!(batch.failure_indexes(), [0, 2]);
    assert_eq!(
        (batch.key(0), batch.key(2)),
        (Some("Vulcan"), Some("Vulcan"))
    );
}

#[test]
fn a_failure_pushed_after_the_last_key_keeps_its_index_and_has_no_key() {
    let mut batch: Batch<Planet, Missing> = Batch::new(&["Mars"]);
    batch.extend([Ok(planet("Mars")), Err(Missing("Vulcan"))]);

    assert_eq!(batch.failure_indexes(), [1]);
    assert_eq!(batch.key(1), None);
}
