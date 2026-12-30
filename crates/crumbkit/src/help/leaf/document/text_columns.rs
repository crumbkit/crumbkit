//! The columns that a leaf's text shows, which `Row::TEXT_COLUMNS` names
//! (ADR-0313).

use super::{Column, LeafDocument};
#[cfg(doc)]
use crate::Row;
use crate::row;

impl LeafDocument {
    /// Returns the names in the row type's [`Row::TEXT_COLUMNS`], which are
    /// the columns that the default text shows, or an empty list when the
    /// text shows [`Row::COLUMNS`].
    // crumbkit-test's `check_help` reads this.
    #[doc(hidden)]
    #[must_use]
    pub const fn text_columns(&self) -> &'static [&'static str] {
        self.text
    }

    /// Returns each name of [`Row::TEXT_COLUMNS`] in declared order, with
    /// its description, as [`LeafDocument::column_descriptions`] reads it
    /// from the row type's JSON Schema. It builds the schema on each call,
    /// except when the row type names no text columns. The leaf's `--help`
    /// and crumbkit-test's `check_help` read it.
    #[doc(hidden)]
    #[must_use]
    pub fn text_column_descriptions(&self) -> Vec<Column> {
        if self.text.is_empty() {
            return Vec::new();
        }
        let schema = (self.schema)();
        let properties = row::properties(&schema);
        self.text
            .iter()
            .map(|&name| Column::read(&properties, name, false))
            .collect()
    }

    /// Reports whether the leaf prints a text table of the row type's
    /// [`Row::TEXT_COLUMNS`]. A row type with a [`Row::LINE`] prints it only
    /// with `--long`. A headed document's text prints each row's bytes, so
    /// it has no such table.
    pub(crate) const fn prints_text_columns(&self) -> bool {
        !self.text.is_empty() && !self.document.is_headed()
    }

    /// Returns the names of [`Row::TEXT_COLUMNS`] that are in neither
    /// [`Row::COLUMNS`] nor [`Row::LONG_COLUMNS`], in declared order.
    pub(crate) fn text_only_columns(&self) -> Vec<&'static str> {
        let in_json = |name: &&str| self.compact.contains(name) || self.long.contains(name);
        self.text
            .iter()
            .copied()
            .filter(|name| !in_json(name))
            .collect()
    }
}
