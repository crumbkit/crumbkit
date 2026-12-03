//! The keys that each envelope shape holds beside `schema`, `dry_run` and
//! `data`, as crumbkit's envelope schema gives them.

use serde::de::value::{Error as ValueError, UnitDeserializer};
use serde::de::{DeserializeOwned, IntoDeserializer};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::sealed::Sealed;
use super::{Extras, Slots};
use crate::failure::Failure;

/// The shape of one row or of bytes, which has no keys beside `data`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Single;

/// The shape of a `Vec` of rows, which holds `cut` when the output budget
/// cut the rows short.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct List {
    /// Present when the output budget cut the result short.
    pub cut: Option<Cut>,
}

/// The shape of a listing: one page of rows, with `total` when the tool
/// counted the rows, `truncated`, the `summary` of a listing type that has
/// one, the `next` steps, and `cut`.
///
/// `S` reads `summary`. [`NoSummary`], the default, refuses a `summary`
/// key, and [`IgnoredSummary`] reads any summary or none. Any
/// other `S` is the summary's type, and a listing without `summary` is then
/// refused.
#[derive(Clone, Debug, PartialEq)]
pub struct Listing<S = NoSummary> {
    /// The number of rows that matched, or `Uncounted` when the tool did not
    /// count them.
    pub total: Total,
    /// Whether the document leaves out rows that matched.
    pub truncated: bool,
    /// The listing's summary.
    pub summary: S,
    /// The next steps, in the order the text prints them; empty when the
    /// document names none.
    pub next: Vec<Next>,
    /// Present when the output budget cut the result short.
    pub cut: Option<Cut>,
}

/// The shape of a batch, whose `failures` lists the keys that did not work.
#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    /// The failures of the keys that did not work, in order; empty when
    /// every key worked.
    pub failures: Vec<Failure>,
}

/// The shape of a prose result, whose `failures` lists what the answer
/// leaves out.
#[derive(Clone, Debug, PartialEq)]
pub struct Prose {
    /// The failures that the answer leaves out; empty when nothing failed.
    pub failures: Vec<Failure>,
}

/// The summary of a listing whose type has none. Reading a listing with a
/// `summary` key into it is an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct NoSummary;

/// A listing's summary that a reader does not use. It reads any summary, or
/// none, and offers the reader nothing to look at. It keeps the summary it
/// read only so that writing the listing back writes the same summary. A
/// reader that uses it names `/summary` as an `Exempt` of crumbkit-test's
/// contract check when the listing's schema has a summary, because the
/// check's probes otherwise find the summary unread.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct IgnoredSummary(serde_json::Value);

/// A listing's `total`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Total {
    /// The document has no `total`, because the tool did not count the rows.
    Uncounted,
    /// The number of rows that matched.
    Counted(u64),
}

/// The output budget's cut of a result. A key that crumbkit's envelope
/// schema does not give `cut` is refused, as the schema forbids it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cut {
    /// The over-budget code.
    pub code: String,
    /// The most bytes that the run printed on standard output.
    pub budget: u64,
}

/// A next step of a listing. A key that crumbkit's envelope schema does not
/// give a step is refused, as the schema forbids it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Next {
    /// The sentence or phrase that the text prints for the step.
    pub text: String,
    /// The commands that carry out the step, in order.
    pub commands: Vec<NextCommand>,
}

/// One command of a next step: `{"call": ...}` for a command of the tool or
/// `{"run": ...}` for a command of another program.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NextCommand {
    /// A command line of the tool.
    Call(String),
    /// A command line of another program.
    Run(String),
}

impl<'de> Deserialize<'de> for NoSummary {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // A missing summary reaches this as a unit, and a summary the
        // document gives is an object or another value, which it refuses.
        <()>::deserialize(deserializer).map(|()| Self)
    }
}

impl Serialize for NoSummary {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_unit()
    }
}

impl<'de> Deserialize<'de> for IgnoredSummary {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // A missing summary reaches this as a unit, which reads as `null`.
        serde_json::Value::deserialize(deserializer).map(Self)
    }
}

impl Serialize for IgnoredSummary {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl Extras for Single {}
impl Sealed for Single {
    const NAME: &'static str = "single";
    fn read(_: &mut Slots) -> Result<Self, String> {
        Ok(Self)
    }
    fn failures(&self) -> Option<&[Failure]> {
        None
    }
}

impl Extras for List {}
impl Sealed for List {
    const NAME: &'static str = "list";
    fn read(slots: &mut Slots) -> Result<Self, String> {
        Ok(Self {
            cut: slots.take_as("cut")?,
        })
    }
    fn failures(&self) -> Option<&[Failure]> {
        None
    }
}

impl<S: DeserializeOwned + Clone + std::fmt::Debug + PartialEq> Extras for Listing<S> {}
impl<S: DeserializeOwned> Sealed for Listing<S> {
    const NAME: &'static str = "listing";
    fn read(slots: &mut Slots) -> Result<Self, String> {
        let total = slots
            .take_as("total")?
            .map_or(Total::Uncounted, Total::Counted);
        let truncated = slots.require("truncated")?;
        // A listing type without a summary prints no `summary` key, and
        // `NoSummary` and `IgnoredSummary` read the missing key from a unit.
        // Any other summary type is required.
        let summary = if let Some(summary) = slots.take_as::<S>("summary")? {
            summary
        } else {
            let missing: UnitDeserializer<ValueError> = ().into_deserializer();
            S::deserialize(missing).map_err(|_| "missing field `summary`".to_owned())?
        };
        Ok(Self {
            total,
            truncated,
            summary,
            next: slots.take_as("next")?.unwrap_or_default(),
            cut: slots.take_as("cut")?,
        })
    }
    fn failures(&self) -> Option<&[Failure]> {
        None
    }
}

impl Extras for Batch {}
impl Sealed for Batch {
    const NAME: &'static str = "batch";
    fn read(slots: &mut Slots) -> Result<Self, String> {
        Ok(Self {
            failures: slots.require("failures")?,
        })
    }
    fn failures(&self) -> Option<&[Failure]> {
        Some(&self.failures)
    }
}

impl Extras for Prose {}
impl Sealed for Prose {
    const NAME: &'static str = "prose";
    fn read(slots: &mut Slots) -> Result<Self, String> {
        Ok(Self {
            failures: slots.require("failures")?,
        })
    }
    fn failures(&self) -> Option<&[Failure]> {
        Some(&self.failures)
    }
}

/// Writes nothing.
impl Serialize for Single {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_map(Some(0))?.end()
    }
}

/// Writes `cut` when it is present.
impl Serialize for List {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        if let Some(cut) = &self.cut {
            map.serialize_entry("cut", cut)?;
        }
        map.end()
    }
}

/// Writes `total` when the rows were counted, `truncated`, `summary` unless
/// it writes as `null`, `next` when it has steps, and `cut` when present.
impl<Sm: Serialize> Serialize for Listing<Sm> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        if let Total::Counted(total) = self.total {
            map.serialize_entry("total", &total)?;
        }
        map.serialize_entry("truncated", &self.truncated)?;
        let summary = serde_json::to_value(&self.summary).map_err(serde::ser::Error::custom)?;
        if !summary.is_null() {
            map.serialize_entry("summary", &summary)?;
        }
        if !self.next.is_empty() {
            map.serialize_entry("next", &self.next)?;
        }
        if let Some(cut) = &self.cut {
            map.serialize_entry("cut", cut)?;
        }
        map.end()
    }
}

/// Writes `failures`.
impl Serialize for Batch {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry("failures", &self.failures)?;
        map.end()
    }
}

/// Writes `failures`.
impl Serialize for Prose {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry("failures", &self.failures)?;
        map.end()
    }
}
