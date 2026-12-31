//! The parsed form of a search, and its canonical text.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::Fields;

/// The characters a part covers in the text it was parsed from, counted in
/// Unicode scalar values from 0. `end` is exclusive, so a parser in another
/// language counts spans alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Span {
    /// The first character.
    pub start: usize,
    /// The character after the last one.
    pub end: usize,
}

impl Span {
    /// Returns the span from `start` to `end`.
    #[must_use]
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

/// One value of a filter, with its span. A quoted value's span includes its
/// quotes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Value {
    /// The value, without quotes.
    pub text: String,
    /// Where it was typed.
    pub span: Span,
}

/// What one part matches. Its JSON names the kind in a `kind` field, and a
/// filter's field by its name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", bound = "")]
pub enum Term<F: Fields> {
    /// A word.
    Word {
        /// The word.
        text: String,
    },
    /// A quoted phrase, which matches as one string.
    Phrase {
        /// The phrase, without quotes.
        text: String,
    },
    /// A filter, which matches when any of its values does.
    Filter {
        /// The field.
        #[serde(with = "field_name")]
        field: F,
        /// The values, at least one.
        values: Vec<Value>,
    },
}

/// One part of a query: what it matches, whether a leading minus excludes
/// it, and the span it covers, minus included.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(bound = "")]
pub struct Part<F: Fields> {
    /// What the part matches.
    #[serde(flatten)]
    pub term: Term<F>,
    /// Whether a leading minus excludes what the part matches.
    pub negated: bool,
    /// Where it was typed.
    pub span: Span,
}

/// A parsed search: its parts, all of which must match. `Display` prints
/// its canonical text.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Query<F: Fields> {
    parts: Vec<Part<F>>,
}

impl<F: Fields> Query<F> {
    /// Returns the query of `parts`.
    #[must_use]
    pub const fn new(parts: Vec<Part<F>>) -> Self {
        Self { parts }
    }

    /// Returns the parts, in the order they were typed.
    #[must_use]
    pub fn parts(&self) -> &[Part<F>] {
        &self.parts
    }
}

impl<F: Fields> Default for Query<F> {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

/// Whether a value must be quoted to parse back as one: it holds whitespace
/// or a comma, or starts with a quote.
fn needs_quotes(text: &str) -> bool {
    text.starts_with('"') || text.chars().any(|c| c.is_whitespace() || c == ',')
}

/// The canonical text: the parts joined by one space, field names in lower
/// case, and values quoted only when they hold whitespace or a comma or
/// start with a quote.
impl<F: Fields> fmt::Display for Query<F> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, part) in self.parts.iter().enumerate() {
            if index > 0 {
                formatter.write_str(" ")?;
            }
            if part.negated {
                formatter.write_str("-")?;
            }
            match &part.term {
                Term::Word { text } => formatter.write_str(text)?,
                Term::Phrase { text } => write!(formatter, "\"{text}\"")?,
                Term::Filter { field, values } => {
                    write!(formatter, "{}:", field.name())?;
                    for (index, value) in values.iter().enumerate() {
                        if index > 0 {
                            formatter.write_str(",")?;
                        }
                        if needs_quotes(&value.text) {
                            write!(formatter, "\"{}\"", value.text)?;
                        } else {
                            formatter.write_str(&value.text)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

/// A field's JSON: its name, read back with [`Fields::named`].
mod field_name {
    use serde::{Deserialize, Deserializer, Serializer, de};

    use crate::Fields;

    pub(super) fn serialize<F: Fields, S: Serializer>(
        field: &F,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(field.name())
    }

    pub(super) fn deserialize<'de, F: Fields, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<F, D::Error> {
        let name = String::deserialize(deserializer)?;
        F::named(&name).ok_or_else(|| de::Error::custom(format!("no field is called {name}")))
    }
}
