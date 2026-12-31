//! The trait through which a tool names its filters.

use std::fmt;
use std::hash::Hash;

#[cfg(test)]
mod tests;

/// A tool's filters, such as `type:` and `from:`. The tool implements it
/// on a fieldless enum. [`crate::parse`] reads `name:` as a filter on the
/// field that [`Fields::named`] returns for `name`, and any other `name:` as
/// an unknown filter.
pub trait Fields: Copy + Eq + Hash + fmt::Debug + 'static {
    /// Every filter, in the order an error that lists them names them.
    const ALL: &'static [Self];

    /// The filter's name in lower case, as the canonical text spells it. It
    /// starts with an ASCII letter and holds only ASCII letters, digits and
    /// dashes, because the parser reads no other `name:` as a filter, and a
    /// printed filter with another name parses back as a word.
    fn name(self) -> &'static str;

    /// The filter that `name` spells, in any ASCII case.
    fn named(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|field| field.name().eq_ignore_ascii_case(name))
    }

    /// What a value of the filter is, for the error on an empty value, such
    /// as `a person, such as from:me`, which gives the sentence
    /// `from needs a person, such as from:me.` `None`, the default, gives a
    /// sentence that names only the filter.
    fn needs(self) -> Option<&'static str> {
        None
    }
}
