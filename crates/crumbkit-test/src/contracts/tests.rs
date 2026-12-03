//! The contract check passes a reader that keeps absent, null and zero
//! apart, and fails each reader that the flightdeck reviews found turning an
//! absent or null field into zero or empty.

use std::path::{Path, PathBuf};

use crumbkit_client::reported::{self, Nullable, Reported};
use crumbkit_client::{Data, IgnoredSummary, List, Listing, SchemaId};
use serde::{Deserialize, Deserializer, Serialize};

use super::probes::is_empty_when_absent;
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

/// A4: a row whose missing keys take the values of a hand-written
/// `Default`.
#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
struct ContainerDefault {
    name: String,
    #[serde(
        deserialize_with = "reported::optional",
        skip_serializing_if = "Reported::is_absent"
    )]
    tasks_open: Reported<u32>,
    #[serde(
        deserialize_with = "reported::optional_non_null",
        skip_serializing_if = "Reported::is_absent"
    )]
    tasks_done: Reported<u32>,
    #[serde(deserialize_with = "reported::required_nullable")]
    owner: Nullable<String>,
    state: State,
}
reader!(ContainerDefaultProjects, ContainerDefault);

impl Default for ContainerDefault {
    fn default() -> Self {
        Self {
            name: String::new(),
            tasks_open: Reported::Absent,
            tasks_done: Reported::Absent,
            owner: Nullable::Value("nobody".to_owned()),
            state: State::Open,
        }
    }
}

/// Reports whether `count` is 0, so a reader can leave it out.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes the field by reference"
)]
const fn is_zero(count: &u32) -> bool {
    *count == 0
}

/// A reader that defaults a missing count to 0 and writes no 0 back, which
/// the round trip cannot see.
#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct ZeroSkipping {
    name: String,
    #[serde(
        default,
        deserialize_with = "reported::optional",
        skip_serializing_if = "Reported::is_absent"
    )]
    tasks_open: Reported<u32>,
    #[serde(default, skip_serializing_if = "is_zero")]
    tasks_done: u32,
    #[serde(deserialize_with = "reported::required_nullable")]
    owner: Nullable<String>,
    state: State,
}
reader!(ZeroSkippingProjects, ZeroSkipping);

/// Declares a reader of `deck/tasks-list/v1` whose person is `$person` and
/// whose listing summary is `$summary`.
macro_rules! tasks_reader {
    ($name:ident, $task:ident, $person:ty, $summary:ty) => {
        #[derive(Debug, PartialEq, Deserialize, Serialize)]
        struct $task {
            title: String,
            #[serde(deserialize_with = "reported::required_nullable")]
            assignee: Nullable<$person>,
        }
        #[derive(Debug, PartialEq, Deserialize, Serialize)]
        #[serde(transparent)]
        struct $name(Vec<$task>);
        impl Data for $name {
            const SCHEMA: SchemaId = SchemaId::new("deck", "tasks-list", 1);
            type Extras = Listing<$summary>;
        }
    };
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct TaskSummary {
    open: u32,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct Person {
    name: String,
    #[serde(
        default,
        deserialize_with = "reported::optional_non_null",
        skip_serializing_if = "Reported::is_absent"
    )]
    hours: Reported<u32>,
}
tasks_reader!(FaithfulTasks, FaithfulTask, Person, TaskSummary);
tasks_reader!(SkimmingTasks, SkimmingTask, Person, IgnoredSummary);

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "plan", rename_all = "lowercase")]
enum Plan {
    Free,
    Paid { card: String },
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Limits {
    daily: u32,
}

/// Declares a reader of `deck/accounts-list/v1`, whose row is `$row`.
macro_rules! accounts_reader {
    ($name:ident, $row:ty) => {
        #[derive(Debug, PartialEq, Deserialize, Serialize)]
        #[serde(transparent)]
        struct $name(Vec<$row>);
        impl Data for $name {
            const SCHEMA: SchemaId = SchemaId::new("deck", "accounts-list", 1);
            type Extras = List;
        }
    };
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct Account {
    name: String,
    #[serde(
        default,
        deserialize_with = "reported::optional_non_null",
        skip_serializing_if = "Reported::is_absent"
    )]
    seats: Reported<u32>,
    #[serde(
        default,
        deserialize_with = "reported::optional_non_null",
        skip_serializing_if = "Reported::is_absent"
    )]
    limits: Reported<Limits>,
    #[serde(flatten)]
    plan: Plan,
}
accounts_reader!(FaithfulAccounts, Account);

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct SeatDefaultingAccount {
    name: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    seats: u32,
    #[serde(
        default,
        deserialize_with = "reported::optional_non_null",
        skip_serializing_if = "Reported::is_absent"
    )]
    limits: Reported<Limits>,
    #[serde(flatten)]
    plan: Plan,
}
accounts_reader!(SeatDefaultingAccounts, SeatDefaultingAccount);

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
enum Reach {
    Both { email: String, phone: String },
    Email { email: String },
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct Contact {
    name: String,
    reach: Reach,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
struct Contacts(Vec<Contact>);
impl Data for Contacts {
    const SCHEMA: SchemaId = SchemaId::new("deck", "contacts-list", 1);
    type Extras = List;
}

/// A reader whose first variant defaults `phone` to empty, which the copy
/// without `phone` fits as well as the second branch of the schema.
#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
enum DefaultingReach {
    Both {
        email: String,
        #[serde(default)]
        phone: String,
    },
    Email {
        email: String,
    },
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct DefaultingContact {
    name: String,
    reach: DefaultingReach,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
struct DefaultingContacts(Vec<DefaultingContact>);
impl Data for DefaultingContacts {
    const SCHEMA: SchemaId = SchemaId::new("deck", "contacts-list", 1);
    type Extras = List;
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Level {
    A,
    B,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
enum TicketState {
    Graded { id: String, level: Level },
    Plain { id: String },
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct Ticket {
    name: String,
    state: TicketState,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
struct Tickets(Vec<Ticket>);
impl Data for Tickets {
    const SCHEMA: SchemaId = SchemaId::new("deck", "tickets-list", 1);
    type Extras = List;
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct DefaultingPerson {
    name: String,
    #[serde(default)]
    hours: u32,
}
tasks_reader!(
    DefaultingTasks,
    DefaultingTask,
    DefaultingPerson,
    TaskSummary
);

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
    // Every row gives `tasks_open` a number, so the null probe is what
    // finds the reader turning a null into 0.
    let found = problems::<NullAsZeroProjects>("projects-counted.json");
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
fn a_reader_whose_missing_keys_take_a_hand_written_default_fails_step_8() {
    // A4: a container-level `#[serde(default)]` reads a row with no name,
    // owner or state.
    let found = problems::<ContainerDefaultProjects>("projects.json");
    assert!(
        found
            .iter()
            .any(|problem| problem.starts_with("step 8") && problem.contains("/data/0/name")),
        "{found:#?}"
    );
}

#[test]
fn a_reader_that_defaults_a_missing_count_to_0_and_writes_no_0_fails_step_6() {
    let found = problems::<ZeroSkippingProjects>("projects.json");
    assert!(
        found
            .iter()
            .any(|problem| problem.starts_with("step 6") && problem.contains("/data/0/tasks_done")),
        "{found:#?}"
    );
}

#[test]
fn a_listing_with_a_summary_next_steps_and_a_cut_passes() {
    // Step 9 adds no `zz_probe` to `cut`, a `next` step or a command, whose
    // schemas forbid other keys.
    assert_eq!(
        problems::<FaithfulTasks>("tasks.json"),
        Vec::<String>::new()
    );
}

#[test]
fn a_reader_that_ignores_the_summary_passes_once_it_exempts_the_summary() {
    let found = problems::<SkimmingTasks>("tasks.json");
    assert!(
        found.iter().all(|problem| problem.contains("`/summary")),
        "{found:#?}"
    );
    assert_ne!(found, Vec::<String>::new());
    let exempt = [Exempt {
        pointer: "/summary",
        reason: "the reader does not use the summary",
    }];
    let exempted = check::<SkimmingTasks>(&pinned(), &dir().join("tasks.json"), &exempt, None);
    assert_eq!(exempted, Vec::<String>::new());
}

#[test]
fn the_probes_reach_a_field_under_an_any_of_branch() {
    // `assignee` is `anyOf` a person or null; the zero probe walks the
    // person branch and finds `hours` defaulted to 0.
    let found = problems::<DefaultingTasks>("tasks.json");
    assert!(
        found
            .iter()
            .any(|problem| problem.starts_with("step 6")
                && problem.contains("/data/0/assignee/hours")),
        "{found:#?}"
    );
}

#[test]
fn a_row_with_a_flattened_tagged_enum_passes_and_keeps_its_closed_objects_closed() {
    // The row's schema holds its own properties beside the `oneOf` of the
    // plans; step 9 adds no `zz_probe` to the closed `limits`.
    assert_eq!(
        problems::<FaithfulAccounts>("accounts.json"),
        Vec::<String>::new()
    );
}

#[test]
fn the_probes_reach_a_row_s_own_field_beside_its_one_of() {
    let found = problems::<SeatDefaultingAccounts>("accounts.json");
    assert!(
        found
            .iter()
            .any(|problem| problem.starts_with("step 6") && problem.contains("/data/0/seats")),
        "{found:#?}"
    );
}

#[test]
fn an_untagged_reader_whose_variants_overlap_passes() {
    // Without `phone` or with a null `phone`, the contact still fits the
    // second branch, so the schema requires neither and the reader reads
    // the email-only variant.
    assert_eq!(problems::<Contacts>("contacts.json"), Vec::<String>::new());
}

#[test]
fn an_untagged_reader_that_defaults_a_key_another_branch_leaves_out_fails_step_6() {
    // The copy without `phone` validates through the second branch, so the
    // zero probe treats `phone` as optional and finds it read as "".
    let found = problems::<DefaultingContacts>("contacts.json");
    assert!(
        found
            .iter()
            .any(|problem| problem.starts_with("step 6") && problem.contains("/data/0/reach/phone")),
        "{found:#?}"
    );
}

#[test]
fn an_untagged_reader_whose_branch_refuses_the_zero_passes() {
    // Without `level`, and with `level: ""`, the state fits only the second
    // branch, so both copies read as `Plain` and the zero probe leaves
    // `level` alone.
    assert_eq!(problems::<Tickets>("tickets.json"), Vec::<String>::new());
}

#[test]
fn a_reader_that_reads_a_fixture_s_null_as_0_fails_step_5() {
    // A2: every row's `tasks_open` is null, so no probe has a number to
    // compare the null with, and the round trip finds the 0.
    let found = problems::<NullAsZeroProjects>("projects-null.json");
    assert!(
        found
            .iter()
            .any(|problem| problem.starts_with("step 5") && problem.contains("tasks_open")),
        "{found:#?}"
    );
    assert_eq!(
        problems::<FaithfulProjects>("projects-null.json"),
        Vec::<String>::new()
    );
}

#[test]
fn only_a_failure_s_own_keys_count_as_empty_when_absent() {
    for pattern in [
        "/next",
        "/labels",
        "/related",
        "/failures/*/causes",
        "/related/*/labels",
        "/failures/*/related/*/related/*/labels",
    ] {
        assert!(is_empty_when_absent(pattern), "{pattern}");
    }
    for pattern in [
        "/data/*/labels",
        "/data/*/next",
        "/data/related",
        "/labelsx",
    ] {
        assert!(!is_empty_when_absent(pattern), "{pattern}");
    }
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
