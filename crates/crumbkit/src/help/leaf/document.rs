//! [`LeafDocument`], which holds what a leaf knows about the document that
//! its command prints.

use schemars::{JsonSchema, Schema};

use super::Column;
use crate::help::ViewFlag;
use crate::help::view::{self, Kind, Printed};
use crate::{Children, Document, Row, Rows, Shape, row};
#[cfg(doc)]
use crate::{Problem, Warning};
use row_type::{
    line_form, problem_column, problem_field, untyped_children, warning_column, warning_field,
};

mod row_type;
mod text_columns;

/// The form of the document that a leaf's command prints, which `commands list`
/// writes under `form`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    /// A JSON/text document.
    Document,
}

impl Form {
    /// Every form, in the order of the `form` enum in the schema of
    /// `commands list`.
    pub(crate) const ALL: [Self; 1] = [Self::Document];

    /// Returns the word that `commands list` writes for the form.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Document => "document",
        }
    }
}

/// The document that a leaf's command prints and the columns of its row
/// type, as [`Leaf::document`](super::Leaf::document) records them.
#[derive(Clone, Copy, Debug)]
pub struct LeafDocument {
    document: Document<()>,
    compact: &'static [&'static str],
    long: &'static [&'static str],
    text: &'static [&'static str],
    uncut: &'static [&'static str],
    problem: Option<&'static str>,
    problem_column: Option<&'static str>,
    warning: Option<&'static str>,
    warning_column: Option<&'static str>,
    line: Option<&'static str>,
    children: Option<Children<()>>,
    schema: fn() -> Schema,
    pub(crate) envelope: fn(Document<()>) -> Schema,
    pub(crate) full: fn(Document<()>) -> Schema,
    kind: Kind,
    whole: bool,
}

impl LeafDocument {
    /// Returns the record of `document`, as
    /// [`Leaf::document`](super::Leaf::document) sets it.
    pub(crate) const fn of<T: Rows>(document: Document<T>) -> Self {
        Self {
            document: document.untyped(),
            compact: <T::Row as Row>::COLUMNS,
            long: <T::Row as Row>::LONG_COLUMNS,
            text: <T::Row as Row>::TEXT_COLUMNS,
            uncut: <T::Row as Row>::UNCUT_COLUMNS,
            problem: problem_field(<T::Row as Row>::PROBLEM),
            problem_column: problem_column(<T::Row as Row>::PROBLEM),
            warning: warning_field(<T::Row as Row>::WARNING),
            warning_column: warning_column(<T::Row as Row>::WARNING),
            line: line_form(<T::Row as Row>::LINE),
            children: untyped_children(<T::Row as Row>::CHILDREN),
            schema: schema::<T::Row>,
            envelope: crate::schemas::envelope::<T>,
            full: crate::schemas::uncut::<T>,
            kind: Kind::Document(T::SHAPE),
            whole: <T::Row as Row>::WHOLE,
        }
    }

    /// Returns what the leaf's command prints, as far as the view flags
    /// depend on it.
    pub(crate) const fn printed(&self) -> Printed {
        Printed {
            kind: self.kind,
            columns: self.compact,
            long: self.long,
            text: self.text,
            envelope: self.document.get_envelope().wraps(),
            whole: self.whole,
            listing: self.document.listing_text(),
        }
    }

    /// Reports whether `flag`, passed with `--json` when `json` is true,
    /// adds nothing to the JSON of the leaf's command.
    #[doc(hidden)]
    #[must_use]
    pub const fn adds_nothing(&self, flag: ViewFlag, json: bool) -> bool {
        view::adds_nothing(&self.printed(), flag, json)
    }

    /// Returns the JSON Schema of the row type.
    pub(crate) fn row_schema(&self) -> Schema {
        (self.schema)()
    }

    /// Reports whether the row type has columns, which the leaf's `--help`
    /// lists.
    pub(crate) const fn has_columns(&self) -> bool {
        !self.compact.is_empty() || !self.long.is_empty()
    }

    /// Returns the document without its result type.
    #[must_use]
    pub const fn document(&self) -> Document<()> {
        self.document
    }

    /// Reports whether the row type sets [`Row::WHOLE`].
    #[must_use]
    pub const fn rows_whole(&self) -> bool {
        self.whole
    }

    /// Returns the field that marks a row as reporting a problem.
    #[must_use]
    pub const fn problem(&self) -> Option<&'static str> {
        self.problem
    }

    /// Returns the column that shows whether a row reports a problem.
    #[doc(hidden)]
    #[must_use]
    pub const fn problem_column(&self) -> Option<&'static str> {
        self.problem_column
    }

    /// Returns the field that marks a row as reporting a warning.
    #[must_use]
    pub const fn warning(&self) -> Option<&'static str> {
        self.warning
    }

    /// Returns the column that shows whether a row reports a warning.
    #[doc(hidden)]
    #[must_use]
    pub const fn warning_column(&self) -> Option<&'static str> {
        self.warning_column
    }

    /// Returns the form of the text line that each row prints.
    #[must_use]
    pub const fn line(&self) -> Option<&'static str> {
        self.line
    }

    /// Returns the columns whose cells a text table at a terminal never cuts.
    #[must_use]
    pub const fn uncut_columns(&self) -> &'static [&'static str] {
        self.uncut
    }

    /// Returns the [`Shape`] of the result.
    #[must_use]
    pub const fn shape(&self) -> Option<Shape> {
        match self.kind {
            Kind::Document(shape) => Some(shape),
        }
    }

    /// Returns the form of the document.
    pub(crate) const fn form(&self) -> Form {
        let _ = self;
        Form::Document
    }

    /// Returns the JSON Schema of the whole document.
    #[must_use]
    pub fn document_schema(&self) -> Schema {
        (self.envelope)(self.document)
    }

    /// Returns the JSON Schema of the document that `--json --full` prints.
    #[must_use]
    pub fn full_document_schema(&self) -> Schema {
        (self.full)(self.document)
    }

    /// Reports whether the row type has any field.
    #[must_use]
    pub fn row_has_fields(&self) -> bool {
        !row::properties(&(self.schema)()).is_empty()
    }

    /// Returns the columns of the row type as its `--help` describes them.
    #[must_use]
    pub fn column_descriptions(&self) -> Vec<Column> {
        let schema = (self.schema)();
        let properties = row::properties(&schema);
        let compact = self.compact.iter().map(|name| (name, false));
        let long = self.long.iter().map(|name| (name, true));
        compact
            .chain(long)
            .map(|(&name, long)| Column::read(&properties, name, long))
            .collect()
    }

    /// Returns the settings of the row type's child lines.
    #[must_use]
    pub const fn children(&self) -> Option<Children<()>> {
        self.children
    }

    /// Returns the field that [`Children::field`] names as a [`Column`].
    #[must_use]
    pub fn children_column(&self) -> Option<Column> {
        let children = self.children?;
        let schema = (self.schema)();
        Some(Column::read(
            &row::properties(&schema),
            children.get_field(),
            false,
        ))
    }
}

/// Returns the JSON Schema of `R`, as the document's schema describes it.
fn schema<R: JsonSchema>() -> Schema {
    crate::schemas::settings()
        .into_generator()
        .into_root_schema_for::<R>()
}
