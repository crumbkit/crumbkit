//! The file that lists the agreed breaks of released shapes and the ids that
//! no release holds yet.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What `tests/released-breaks.json` holds.
#[derive(Default, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Agreed {
    /// The ids that no release holds yet, which need no frozen copy.
    #[serde(default)]
    pub(super) unreleased: Vec<String>,
    /// The breaks since the last release, in the order that they apply.
    #[serde(default)]
    pub(super) breaks: Vec<Break>,
}

/// One agreed break of released shapes.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Break {
    /// The day the break was agreed, such as `2026-12-23`.
    pub(super) date: String,
    /// The ids whose shape the break changes.
    pub(super) documents: Vec<String>,
    /// Why the shape may change under its id, in one line.
    pub(super) reason: String,
    /// The edits that turn each frozen copy into the current schema.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) changes: Vec<Change>,
    /// The edits that do the same for each frozen copy of the full form.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) full_changes: Vec<Change>,
}

/// One edit of a frozen copy, which is an operation of a JSON Patch
/// (RFC 6902).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum Change {
    /// Puts `value` at `path`, before the item of a list that is there.
    Add {
        /// The JSON pointer of the new value.
        path: String,
        /// The new value.
        value: Value,
    },
    /// Removes the value at `path`.
    Remove {
        /// The JSON pointer of the value.
        path: String,
    },
    /// Puts `value` in place of the value at `path`.
    Replace {
        /// The JSON pointer of the value.
        path: String,
        /// The new value.
        value: Value,
    },
}

impl Change {
    /// Returns the JSON pointer of the place that the edit changes.
    pub(super) fn path(&self) -> &str {
        match self {
            Self::Add { path, .. } | Self::Remove { path } | Self::Replace { path, .. } => path,
        }
    }

    /// Returns the name of the operation.
    pub(super) const fn op(&self) -> &'static str {
        match self {
            Self::Add { .. } => "add",
            Self::Remove { .. } => "remove",
            Self::Replace { .. } => "replace",
        }
    }

    /// Makes the edit in `schema`, or returns an error and leaves `schema`
    /// alone when `schema` does not hold the place.
    pub(super) fn apply(&self, schema: &mut Value) -> Result<(), NoSuchPlace> {
        if let Self::Replace { path, value } = self {
            *schema.pointer_mut(path).ok_or(NoSuchPlace)? = value.clone();
            return Ok(());
        }
        let (parent, name) = self.path().rsplit_once('/').ok_or(NoSuchPlace)?;
        let name = name.replace("~1", "/").replace("~0", "~");
        let value = match self {
            Self::Add { value, .. } => Some(value.clone()),
            _ => None,
        };
        match (schema.pointer_mut(parent).ok_or(NoSuchPlace)?, value) {
            (Value::Object(words), Some(value)) => {
                words.insert(name, value);
            }
            (Value::Object(words), None) => {
                words.remove(&name).ok_or(NoSuchPlace)?;
            }
            (Value::Array(items), Some(value)) if name == "-" => items.push(value),
            (Value::Array(items), value) => {
                let index: usize = name.parse().map_err(|_| NoSuchPlace)?;
                match value {
                    Some(value) if index <= items.len() => items.insert(index, value),
                    None if index < items.len() => {
                        items.remove(index);
                    }
                    _ => return Err(NoSuchPlace),
                }
            }
            _ => return Err(NoSuchPlace),
        }
        Ok(())
    }
}

/// The error of an edit whose place the schema does not hold.
#[derive(Debug, PartialEq)]
pub(super) struct NoSuchPlace;

impl Agreed {
    /// Reads `file`. A file that does not exist lists nothing.
    pub(super) fn read(file: &Path) -> Result<Self, String> {
        let problem =
            |error: &dyn std::fmt::Display| format!("`{}` cannot be read: {error}", file.display());
        match fs::read(file) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| problem(&error)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(problem(&error)),
        }
    }
}

impl Break {
    /// Returns the words that name the entry in a problem.
    pub(super) fn name(&self) -> String {
        format!(
            "the entry of {:?} for {}",
            self.date,
            self.documents.join(", ")
        )
    }

    /// Returns the edits of the frozen copy of the full form when `full` is
    /// set, and of the document's own frozen copy otherwise.
    pub(super) fn edits(&self, full: bool) -> &[Change] {
        if full {
            &self.full_changes
        } else {
            &self.changes
        }
    }

    /// Returns the list that [`Break::edits`] reads, to change it.
    pub(super) const fn edits_mut(&mut self, full: bool) -> &mut Vec<Change> {
        if full {
            &mut self.full_changes
        } else {
            &mut self.changes
        }
    }

    /// Returns what the entry lacks.
    pub(super) fn gaps(&self) -> Vec<&'static str> {
        [
            (!is_date(&self.date), "has no date such as 2026-12-23"),
            (
                self.reason.trim().is_empty() || self.reason.contains(['\n', '\r']),
                "has no reason in one line",
            ),
            (self.documents.is_empty(), "names no document"),
            (
                self.changes.is_empty() && self.full_changes.is_empty(),
                "changes nothing",
            ),
        ]
        .into_iter()
        .filter_map(|(missing, gap)| missing.then_some(gap))
        .collect()
    }
}

/// Returns whether `text` has the form of a date such as `2026-12-23`.
//
// RUST-10: it checks the form and the ranges of the month and the day, so it
// accepts 2026-02-31. A date crate would be a dependency for one field that a
// person reads.
fn is_date(text: &str) -> bool {
    let mut parts = text.split('-');
    let mut part = |length: usize| {
        parts
            .next()
            .filter(|part| part.len() == length && part.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|part| part.parse::<u16>().ok())
    };
    let (year, month, day) = (part(4), part(2), part(2));
    year.is_some()
        && month.is_some_and(|month| (1..=12).contains(&month))
        && day.is_some_and(|day| (1..=31).contains(&day))
        && parts.next().is_none()
}
