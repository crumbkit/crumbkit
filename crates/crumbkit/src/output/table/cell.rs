//! The text of one cell of the text table.

use std::borrow::Cow;

use serde_json::Value;

use crate::printable::{escaped, escaped_json};

#[cfg(test)]
mod tests;

/// Reports whether `value`, a row's field, holds something. A missing
/// field, `null`, an empty string, an empty array and an empty object hold
/// nothing, so a column that holds only such values tells the reader
/// nothing (ADR-0119, ADR-0314).
pub(super) fn is_filled(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(fields)) => !fields.is_empty(),
        Some(Value::Bool(_) | Value::Number(_)) => true,
    }
}

/// Returns the text of one cell. `empty` is the word that the row type gives
/// the column's empty cells with [`Row::empty_cell`](crate::Row::empty_cell).
///
/// `null` or a missing field shows as `-`, whatever `empty` says, because
/// the tool then gave no value. An empty string, array or object shows as
/// `empty`. Without that word, an empty string shows nothing, and an empty
/// array or object shows as `-` (ADR-0317, ADR-0318).
///
/// A string shows as it is, except that each control character, each Unicode
/// format character and the line and paragraph separators, U+2028 and U+2029,
/// show as their escapes, such as `\n` or `\u{202e}`, so every row stays on
/// one line in the order it was written. A number or a boolean shows in its
/// JSON form. An array shows as [`plain`] writes it. An array that `plain`
/// does not write, and an object, show as compact JSON, with each of those
/// characters as JSON's `\u` escape.
pub(crate) fn cell<'v>(value: Option<&'v Value>, empty: Option<&'static str>) -> Cow<'v, str> {
    match value {
        None | Some(Value::Null) => Cow::Borrowed("-"),
        Some(value) if !is_filled(Some(value)) => match empty {
            Some(word) => escaped(word),
            None if value.is_string() => Cow::Borrowed(""),
            None => Cow::Borrowed("-"),
        },
        Some(Value::String(text)) => escaped(text),
        Some(Value::Array(items)) => {
            Cow::Owned(plain(items).unwrap_or_else(|| json(&Value::Array(items.clone()))))
        }
        Some(other) => Cow::Owned(json(other)),
    }
}

/// Returns `items` with a comma and a space between them, such as
/// `gothic, epistolary`, or `None` when an item is not a number, a boolean
/// or a string with text. Such a list shows as JSON, because `null`, an
/// empty string or a nested value has no form of its own between commas
/// (ADR-0317).
fn plain(items: &[Value]) -> Option<String> {
    let texts = items
        .iter()
        .map(|item| match item {
            Value::String(text) if !text.is_empty() => Some(escaped(text)),
            Value::Number(_) | Value::Bool(_) => Some(Cow::Owned(item.to_string())),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(texts.join(", "))
}

/// Returns `value` as one line of compact JSON, which `Value`'s `Display`
/// writes.
fn json(value: &Value) -> String {
    escaped_json(value.to_string())
}
