//! The contract check walks the `oneOf` and `anyOf` branches of a schema:
//! a row that flattens a tagged enum, and untagged enums whose variants
//! overlap.

use crumbkit_client::reported::{self, Reported};
use crumbkit_client::{Data, List, SchemaId};
use serde::{Deserialize, Serialize};

use super::{is_zero, problems};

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
    Graded {
        id: String,
        level: Level,
        count: u32,
    },
    Plain {
        id: String,
    },
}

/// A reader whose first variant defaults `count` to 0, a zero that the
/// schema's `minimum` refuses.
#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
enum DefaultingTicketState {
    Graded {
        id: String,
        level: Level,
        #[serde(default)]
        count: u32,
    },
    Plain {
        id: String,
    },
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct DefaultingTicket {
    name: String,
    state: DefaultingTicketState,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
struct DefaultingTickets(Vec<DefaultingTicket>);
impl Data for DefaultingTickets {
    const SCHEMA: SchemaId = SchemaId::new("deck", "tickets-list", 1);
    type Extras = List;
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
    // Without `level` or `count`, the state fits only the second branch, so
    // the reader reads `Plain` and writes no key the copy lacks. The zero of
    // each key is one its schema refuses, so the zero probe reads only the
    // copy without the key.
    assert_eq!(problems::<Tickets>("tickets.json"), Vec::<String>::new());
}

#[test]
fn an_untagged_reader_that_defaults_a_key_to_a_zero_its_branch_refuses_fails_step_6() {
    // The copy without `count` fits only the second branch, and the reader
    // reads it as the first variant with a `count` of 0 it wrote itself.
    let found = problems::<DefaultingTickets>("tickets.json");
    assert!(
        found
            .iter()
            .any(|problem| problem.starts_with("step 6") && problem.contains("/data/0/state/count")),
        "{found:#?}"
    );
}
