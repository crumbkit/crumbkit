//! The contract check passes a reader that keeps absent, null and zero
//! apart, and fails each reader that the flightdeck reviews found turning an
//! absent or null field into zero or empty.

use std::path::{Path, PathBuf};

use crumbkit_client::reported::{self, Nullable, Reported};
use crumbkit_client::{Data, IgnoredSummary, Listing, SchemaId};
use serde::{Deserialize, Deserializer, Serialize};

use super::{Exempt, Pinned, check, check_vectors};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/contracts")
}

fn pinned() -> Pinned {
    Pinned::open(dir().join("pinned"))
}

fn problems<D>(fixture: &str) -> Vec<String>
where
    D: Data + Serialize,
    D::Extras: Serialize,
{
    check::<D>(&pinned(), &dir().join(fixture), &[], None)
}

/// Declares a reader of `deck/projects-list/v1` whose row is `$row`.
macro_rules! reader {
    ($name:ident, $row:ty) => {
        #[derive(Debug, PartialEq, Deserialize, Serialize)]
        #[serde(transparent)]
        struct $name(Vec<$row>);
        impl Data for $name {
            const SCHEMA: SchemaId = SchemaId::new("deck", "projects-list", 1);
            type Extras = Listing<IgnoredSummary>;
        }
    };
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum State {
    Open,
    Closed,
    #[serde(other)]
    Other,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct Faithful {
    name: String,
    #[serde(
        default,
        deserialize_with = "reported::optional",
        skip_serializing_if = "Reported::is_absent"
    )]
    tasks_open: Reported<u32>,
    #[serde(
        default,
        deserialize_with = "reported::optional_non_null",
        skip_serializing_if = "Reported::is_absent"
    )]
    tasks_done: Reported<u32>,
    #[serde(deserialize_with = "reported::required_nullable")]
    owner: Nullable<String>,
    state: State,
}
reader!(FaithfulProjects, Faithful);

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct DefaultsCount {
    name: String,
    #[serde(
        default,
        deserialize_with = "reported::optional",
        skip_serializing_if = "Reported::is_absent"
    )]
    tasks_open: Reported<u32>,
    #[serde(default)]
    tasks_done: u32,
    #[serde(deserialize_with = "reported::required_nullable")]
    owner: Nullable<String>,
    state: State,
}
reader!(DefaultingProjects, DefaultsCount);

/// Reads a count that is null or absent as 0, and writes 0 back only when
/// the input held a number, as a reader that hides the defaulting would.
fn null_as_zero<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u32>, D::Error> {
    Ok(Some(Option::<u32>::deserialize(deserializer)?.unwrap_or(0)))
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct NullAsZero {
    name: String,
    #[serde(
        default,
        deserialize_with = "null_as_zero",
        skip_serializing_if = "Option::is_none"
    )]
    tasks_open: Option<u32>,
    #[serde(
        default,
        deserialize_with = "reported::optional_non_null",
        skip_serializing_if = "Reported::is_absent"
    )]
    tasks_done: Reported<u32>,
    #[serde(deserialize_with = "reported::required_nullable")]
    owner: Nullable<String>,
    state: State,
}
reader!(NullAsZeroProjects, NullAsZero);

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct OptionOwner {
    name: String,
    #[serde(
        default,
        deserialize_with = "reported::optional",
        skip_serializing_if = "Reported::is_absent"
    )]
    tasks_open: Reported<u32>,
    #[serde(
        default,
        deserialize_with = "reported::optional_non_null",
        skip_serializing_if = "Reported::is_absent"
    )]
    tasks_done: Reported<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owner: Option<String>,
    state: State,
}
reader!(OptionOwnerProjects, OptionOwner);

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum ClosedState {
    Open,
    Closed,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct ClosedKinds {
    name: String,
    #[serde(
        default,
        deserialize_with = "reported::optional",
        skip_serializing_if = "Reported::is_absent"
    )]
    tasks_open: Reported<u32>,
    #[serde(
        default,
        deserialize_with = "reported::optional_non_null",
        skip_serializing_if = "Reported::is_absent"
    )]
    tasks_done: Reported<u32>,
    #[serde(deserialize_with = "reported::required_nullable")]
    owner: Nullable<String>,
    state: ClosedState,
}
reader!(ClosedProjects, ClosedKinds);

#[test]
fn a_reader_that_keeps_absent_null_and_zero_apart_passes() {
    assert_eq!(
        problems::<FaithfulProjects>("projects.json"),
        Vec::<String>::new()
    );
}

#[test]
fn a_reader_that_defaults_a_missing_count_to_0_fails() {
    // A1: `#[serde(default)] tasks_done: u32` writes 0 where the minimal
    // copy has no key.
    let found = problems::<DefaultingProjects>("projects.json");
    assert!(
        found
            .iter()
            .any(|problem| problem.starts_with("step 5") && problem.contains("tasks_done")),
        "{found:#?}"
    );
}

#[test]
fn a_reader_that_reads_a_null_count_as_0_fails() {
    let found = problems::<NullAsZeroProjects>("projects.json");
    assert!(
        found
            .iter()
            .any(|problem| problem.starts_with("step 7") && problem.contains("tasks_open")),
        "{found:#?}"
    );
}

#[test]
fn a_reader_that_defaults_a_required_nullable_owner_fails() {
    // A4: the reader reads a null owner as absent and drops the required
    // key when it writes the reading back.
    let found = problems::<OptionOwnerProjects>("projects.json");
    assert!(
        found.iter().any(|problem| problem.contains("\"owner\"")),
        "{found:#?}"
    );
}

#[test]
fn a_reader_that_refuses_a_new_kind_fails() {
    let found = problems::<ClosedProjects>("projects.json");
    assert!(
        found
            .iter()
            .any(|problem| problem.starts_with("step 9") && problem.contains("state/kind")),
        "{found:#?}"
    );
    let exempt = [Exempt {
        pointer: "/data/*/state/kind",
        reason: "deck promises no new project state in v1",
    }];
    let exempted = check::<ClosedProjects>(&pinned(), &dir().join("projects.json"), &exempt, None);
    assert_eq!(exempted, Vec::<String>::new());
}

#[test]
fn the_failure_document_of_the_tool_reads_through_the_same_reader() {
    assert_eq!(
        problems::<FaithfulProjects>("failure.json"),
        Vec::<String>::new()
    );
}

#[test]
fn a_fixture_that_the_schema_refuses_fails_step_2() {
    let found = problems::<FaithfulProjects>("invalid.json");
    assert!(found[0].starts_with("step 2"), "{found:#?}");
}

#[test]
fn a_missing_pin_or_schema_fails_step_1() {
    let empty = Pinned::open(dir().join("no-such-directory"));
    let found = check::<FaithfulProjects>(&empty, &dir().join("projects.json"), &[], None);
    assert!(
        found[0].starts_with("step 1") && found[0].contains("PIN"),
        "{found:#?}"
    );
    assert!(empty.producer().is_none());
    assert_eq!(pinned().producer(), Some(("deck", "0.3.1", "0123abc")));
}

#[test]
fn a_producer_whose_version_differs_from_the_pin_refreshes_nothing() {
    let found = check::<FaithfulProjects>(
        &pinned(),
        &dir().join("projects.json"),
        &[],
        Some("/usr/bin/true".to_owned()),
    );
    assert!(found[0].starts_with("step 1"), "{found:#?}");
}

#[test]
fn the_failure_vectors_of_crumbkit_client_read_as_they_say() {
    check_vectors::<crumbkit_client::failure::Failure>(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../crumbkit-client/vectors/failure"),
    );
}

#[test]
#[should_panic(expected = "holds no vector")]
fn an_empty_vector_directory_fails() {
    check_vectors::<crumbkit_client::failure::Failure>(dir().join("no-such-directory"));
}
