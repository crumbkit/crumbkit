//! The summary type of a listing without a summary.

use std::fmt;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Serialize, Serializer};

/// The summary type of a listing without a summary. It has no values, so a
/// listing of this type never holds a summary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoSummary {}

impl Serialize for NoSummary {
    fn serialize<S: Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        match *self {}
    }
}

impl fmt::Display for NoSummary {
    fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {}
    }
}

/// Describes `NoSummary` as the schema `false`, which no value matches,
/// because a listing of this type never holds a summary. The schema is
/// inline, so a generator returns `false` itself and adds no definition,
/// and crumbkit's document schema leaves out a `summary` whose schema is
/// `false`.
impl JsonSchema for NoSummary {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "NoSummary".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        Schema::from(false)
    }
}
