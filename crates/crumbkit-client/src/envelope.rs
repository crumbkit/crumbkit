//! Reading a document in crumbkit's envelope, and telling it apart from the
//! tool's failure document.

use std::fmt;

use serde::de::{self, DeserializeOwned, Deserializer, MapAccess, Visitor};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::value::RawValue;
use serde_json::{Map, Value};

use crate::SchemaId;
use crate::failure::Failure;
use crate::read::Unreadable;

mod shapes;
#[cfg(test)]
mod tests;

pub use self::shapes::{
    Batch, Cut, IgnoredSummary, List, Listing, Next, NextCommand, NoSummary, Prose, Single, Total,
};

/// The keys of crumbkit's envelope. A key outside this list is one a later
/// crumbkit may add, and a reader keeps its name in
/// [`Envelope::unknown_keys`].
const ENVELOPE_KEYS: [&str; 9] = [
    "schema",
    "dry_run",
    "data",
    "total",
    "truncated",
    "summary",
    "next",
    "cut",
    "failures",
];

/// The `data` of one document, which names the document's id and its
/// envelope shape.
///
/// ```
/// use crumbkit_client::{Data, Listing, SchemaId};
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// #[serde(transparent)]
/// struct Books(Vec<Book>);
///
/// #[derive(Deserialize)]
/// struct Book { id: u32 }
///
/// impl Data for Books {
///     const SCHEMA: SchemaId = SchemaId::new("shelf", "books-list", 1);
///     type Extras = Listing;
/// }
/// ```
pub trait Data: DeserializeOwned {
    /// The id of the document whose `data` this type reads.
    const SCHEMA: SchemaId;
    /// The envelope's shape: [`Single`] for one row or bytes, [`List`] for
    /// a `Vec` of rows, [`Listing`] for a listing, [`Batch`] for a batch and
    /// [`Prose`] for a prose result.
    type Extras: Extras;
}

/// The keys an envelope of one shape holds beside `schema`, `dry_run` and
/// `data`. The trait is sealed: this crate implements it once for each
/// shape that crumbkit prints.
pub trait Extras: sealed::Sealed + Clone + fmt::Debug + PartialEq {}

pub(crate) mod sealed {
    use super::Slots;
    use crate::failure::Failure;

    /// What an envelope shape reads.
    pub trait Sealed: Sized {
        /// The shape's name, which an error names.
        const NAME: &'static str;
        /// Takes the shape's keys out of `slots` and reads them.
        fn read(slots: &mut Slots) -> Result<Self, String>;
        /// Returns the failures the document lists, for a shape that has
        /// them.
        fn failures(&self) -> Option<&[Failure]>;
    }
}

/// A document in crumbkit's envelope whose `data` is a `D`.
///
/// Reading one checks `schema` before it parses `data`, whatever the key
/// order, and refuses a missing, `null` or different `schema`, a missing
/// `data`, a duplicate key, a `dry_run` other than `true`, a `null` envelope
/// key, and an envelope key that belongs to another shape than
/// `D::Extras`. A key outside crumbkit's envelope is kept by name in
/// [`Envelope::unknown_keys`]. The reader works through `serde_json`,
/// from text or from a `serde_json::Value`, because it keeps each top-level
/// value as raw JSON until `schema` is checked; another deserialiser gets an
/// error that says so.
///
/// The type is `crumbkit_client::Envelope`; `crumbkit::Envelope` is another
/// type, which chooses how a tool prints a document.
#[derive(Clone, Debug, PartialEq)]
pub struct Envelope<D: Data> {
    /// The document's data.
    pub data: D,
    /// Whether the run was a dry run that changed nothing.
    pub dry_run: bool,
    /// The keys of the envelope's shape.
    pub extras: D::Extras,
    /// The keys outside crumbkit's envelope, in the order the document had
    /// them.
    unknown_keys: Vec<String>,
}

impl<D: Data> Envelope<D> {
    /// Returns an envelope of `data` and `extras`, which is not a dry run
    /// and has no unknown keys, such as a test's fake tool prints.
    pub fn new(data: D, extras: D::Extras) -> Self {
        Self {
            data,
            dry_run: false,
            extras,
            unknown_keys: Vec::new(),
        }
    }

    /// Returns the keys outside crumbkit's envelope that the document had,
    /// such as a key a later crumbkit adds.
    #[must_use]
    pub fn unknown_keys(&self) -> &[String] {
        &self.unknown_keys
    }

    /// Reads the envelope from `slots`, whose `schema` the caller checked.
    fn from_slots(mut slots: Slots) -> Result<Self, String> {
        if let Some(key) = slots.duplicate.take() {
            return Err(format!("the document has the key `{key}` twice"));
        }
        let data = slots
            .take("data")
            .ok_or_else(|| "missing field `data`".to_owned())?;
        let data = serde_json::from_str(data.get())
            .map_err(|error| format!("the document's `data` does not read: {error}"))?;
        let dry_run = match slots.take("dry_run") {
            None => false,
            Some(raw) if raw.get().trim() == "true" => true,
            Some(raw) => {
                return Err(format!(
                    "the document's `dry_run` is {}, and only true is allowed",
                    raw.get()
                ));
            }
        };
        let extras = <D::Extras as sealed::Sealed>::read(&mut slots)?;
        let mut unknown_keys = Vec::new();
        for (key, _) in slots.entries {
            if key == "schema" {
                continue;
            }
            if ENVELOPE_KEYS.contains(&key.as_str()) {
                return Err(format!(
                    "the document has `{key}`, which a {} document does not have, so the reader declares the wrong shape",
                    <D::Extras as sealed::Sealed>::NAME
                ));
            }
            unknown_keys.push(key);
        }
        Ok(Self {
            data,
            dry_run,
            extras,
            unknown_keys,
        })
    }
}

impl<'de, D: Data> Deserialize<'de> for Envelope<D> {
    fn deserialize<De: Deserializer<'de>>(deserializer: De) -> Result<Self, De::Error> {
        let slots = Slots::deserialize(deserializer)?;
        match slots.schema() {
            Some(schema) if D::SCHEMA.is(schema) => {}
            Some(schema) => {
                return Err(de::Error::custom(format!(
                    "the document's schema is {schema}, not {}",
                    D::SCHEMA
                )));
            }
            None => return Err(de::Error::custom(Unreadable::NoSchema)),
        }
        Self::from_slots(slots).map_err(de::Error::custom)
    }
}

/// Writes `schema`, `dry_run` only when it is true, `data` and the shape's
/// keys. The unknown keys are not written.
impl<D> Serialize for Envelope<D>
where
    D: Data + Serialize,
    D::Extras: Serialize,
{
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = Map::new();
        map.insert("schema".to_owned(), Value::from(D::SCHEMA.to_string()));
        if self.dry_run {
            map.insert("dry_run".to_owned(), Value::Bool(true));
        }
        map.insert(
            "data".to_owned(),
            serde_json::to_value(&self.data).map_err(serde::ser::Error::custom)?,
        );
        if let Value::Object(extras) =
            serde_json::to_value(&self.extras).map_err(serde::ser::Error::custom)?
        {
            map.extend(extras);
        }
        map.serialize(serializer)
    }
}

/// What a tool printed for a command whose document is `D`'s: that
/// document, or the tool's failure document.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer<D: Data> {
    /// The command's document.
    Document(Envelope<D>),
    /// The tool's `<tool>/failure/v1` document.
    Failure(Box<Failure>),
}

impl<D: Data> Answer<D> {
    /// Reads `bytes` as `D`'s document or as the failure document of `D`'s
    /// tool, told apart by `schema`.
    ///
    /// # Errors
    ///
    /// Returns [`Unreadable`] when `bytes` are empty, are not JSON, have no
    /// string `schema`, name another document, or do not read as the
    /// document they name.
    pub fn from_slice(bytes: &[u8]) -> Result<Self, Unreadable> {
        let slots = Slots::from_slice(bytes)?;
        let Some(schema) = slots.schema().map(str::to_owned) else {
            return Err(Unreadable::NoSchema);
        };
        let failure_id = D::SCHEMA.tool().failure_id();
        if schema == failure_id {
            return read_failure_slots(&schema, &slots).map(Answer::Failure);
        }
        if !D::SCHEMA.is(&schema) {
            return Err(Unreadable::WrongSchema {
                found: schema,
                expected: D::SCHEMA,
            });
        }
        Envelope::from_slots(slots)
            .map(Answer::Document)
            .map_err(|error| Unreadable::Malformed { id: schema, error })
    }
}

/// Writes the document, or the failure document with its `schema` first.
impl<D> Serialize for Answer<D>
where
    D: Data + Serialize,
    D::Extras: Serialize,
{
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Document(envelope) => envelope.serialize(serializer),
            Self::Failure(failure) => {
                let mut map = Map::new();
                map.insert(
                    "schema".to_owned(),
                    Value::from(D::SCHEMA.tool().failure_id()),
                );
                if let Value::Object(fields) =
                    serde_json::to_value(failure).map_err(serde::ser::Error::custom)?
                {
                    map.extend(fields);
                }
                map.serialize(serializer)
            }
        }
    }
}

/// Reads the failure document in `slots`, whose `schema` is `id`. A failure
/// document has no envelope keys, so every key but `schema` is the
/// failure's.
pub(crate) fn read_failure_slots(id: &str, slots: &Slots) -> Result<Box<Failure>, Unreadable> {
    let malformed = |error: String| Unreadable::Malformed {
        id: id.to_owned(),
        error,
    };
    if let Some(key) = &slots.duplicate {
        return Err(malformed(format!("the document has the key `{key}` twice")));
    }
    let mut map = Map::new();
    for (key, raw) in &slots.entries {
        if key != "schema" {
            let value =
                serde_json::from_str(raw.get()).map_err(|error| malformed(error.to_string()))?;
            map.insert(key.clone(), value);
        }
    }
    serde_json::from_value(Value::Object(map))
        .map(Box::new)
        .map_err(|error| malformed(error.to_string()))
}

/// The top-level keys of a document, each with its value as raw JSON, so the
/// reader checks `schema` before it parses anything else.
#[derive(Debug)]
pub struct Slots {
    /// The keys and their values, in the document's order.
    pub(crate) entries: Vec<(String, Box<RawValue>)>,
    /// The first key the document had twice.
    pub(crate) duplicate: Option<String>,
}

impl Slots {
    /// Reads the top level of `bytes`.
    pub(crate) fn from_slice(bytes: &[u8]) -> Result<Self, Unreadable> {
        if bytes.trim_ascii().is_empty() {
            return Err(Unreadable::Empty);
        }
        serde_json::from_slice::<Self>(bytes).map_err(|_| {
            if serde_json::from_slice::<de::IgnoredAny>(bytes).is_ok() {
                // Valid JSON that is not an object has no `schema`.
                Unreadable::NoSchema
            } else {
                Unreadable::NotJson
            }
        })
    }

    /// Returns `schema` when it is a string.
    pub(crate) fn schema(&self) -> Option<&str> {
        let raw = self.get("schema")?;
        serde_json::from_str::<&str>(raw.get()).ok()
    }

    /// Returns the raw value of `key`.
    fn get(&self, key: &str) -> Option<&RawValue> {
        self.entries
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, raw)| &**raw)
    }

    /// Takes `key` out, returning its raw value.
    pub(crate) fn take(&mut self, key: &str) -> Option<Box<RawValue>> {
        let index = self.entries.iter().position(|(name, _)| name == key)?;
        Some(self.entries.remove(index).1)
    }

    /// Takes `key` out and reads it as a `T`. `None` when the key is
    /// missing; an error when it is `null` or not a `T`.
    pub(crate) fn take_as<T: DeserializeOwned>(&mut self, key: &str) -> Result<Option<T>, String> {
        let Some(raw) = self.take(key) else {
            return Ok(None);
        };
        if raw.get().trim() == "null" {
            return Err(format!("the document's `{key}` is null"));
        }
        serde_json::from_str(raw.get())
            .map(Some)
            .map_err(|error| format!("the document's `{key}` does not read: {error}"))
    }

    /// Takes `key` out and reads it as a `T`, which the shape requires.
    pub(crate) fn require<T: DeserializeOwned>(&mut self, key: &str) -> Result<T, String> {
        self.take_as(key)?
            .ok_or_else(|| format!("missing field `{key}`"))
    }
}

impl<'de> Deserialize<'de> for Slots {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(SlotsVisitor)
    }
}

/// Reads a document's top level into [`Slots`].
struct SlotsVisitor;

impl<'de> Visitor<'de> for SlotsVisitor {
    type Value = Slots;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Slots, A::Error> {
        let mut slots = Slots {
            entries: Vec::new(),
            duplicate: None,
        };
        while let Some(key) = map.next_key::<String>()? {
            let value = map.next_value::<Box<RawValue>>().map_err(|error| {
                de::Error::custom(format!(
                    "crumbkit_client reads a document only through serde_json: {error}"
                ))
            })?;
            if slots.duplicate.is_none() && slots.entries.iter().any(|(name, _)| *name == key) {
                slots.duplicate = Some(key.clone());
            }
            slots.entries.push((key, value));
        }
        Ok(slots)
    }
}
