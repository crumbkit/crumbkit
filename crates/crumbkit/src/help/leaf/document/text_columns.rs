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
    #[must_use]
    pub const fn text_columns(&self) -> &'static [&'static str] {
        self.text
    }

    /// Returns each name of [`Row::TEXT_COLUMNS`] in declared order, with
    /// its description, as [`LeafDocument::column_descriptions`] reads it
    /// from the row type's JSON Schema. It builds the schema on each call,
    /// except when the row type names no text columns. The leaf's `--help`
    /// and crumbkit-test's `check_help` read it.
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
}
