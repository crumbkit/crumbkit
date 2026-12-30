//! The checks of the columns that a row type names beside `Row::COLUMNS`
//! and `Row::LONG_COLUMNS`: the text columns and the uncut columns.

use crumbkit::help::Leaf;

/// What a column of a row type marks: a row that decides the exit, or a row
/// that deserves attention and leaves the exit alone.
#[derive(Clone, Copy)]
pub(super) enum Mark {
    /// `Row::PROBLEM`.
    Problem,
    /// `Row::WARNING`.
    Warning,
}

impl Mark {
    /// Returns the word that names the mark in a message.
    pub(super) const fn word(self) -> &'static str {
        match self {
            Self::Problem => "problem",
            Self::Warning => "warning",
        }
    }

    /// Returns what the compact table hides when it leaves the column out.
    pub(super) const fn hides(self) -> &'static str {
        match self {
            Self::Problem => "the problem that decides the exit",
            Self::Warning => "the warning that the note counts",
        }
    }
}

/// Adds a problem to `problems` for each name in the row type's
/// `Row::TEXT_COLUMNS` of the leaf at `text` that is not a field with a doc
/// comment, and one when the list leaves out the column that `Row::PROBLEM`
/// or `Row::WARNING` names, because the default text shows only the names in
/// the list (ADR-0313).
pub(super) fn check_text(text: &str, leaf: &Leaf, problems: &mut Vec<String>) {
    let Some(document) = leaf.get_document() else {
        return;
    };
    let columns = document.text_column_descriptions();
    if columns.is_empty() {
        return;
    }
    for column in &columns {
        let name = column.name();
        if !column.is_property() {
            problems.push(format!(
                "{text}: the row type's TEXT_COLUMNS names `{name}`, which is not a field of the row type, so no row has a value for it and the table leaves it out"
            ));
        } else if column.description().is_none() {
            problems.push(format!(
                "{text}: the row type's TEXT_COLUMNS names `{name}`, which has no description, because the field `{name}` of the row type has no doc comment"
            ));
        }
    }
    for (mark, name) in [
        (Mark::Problem, document.problem_column()),
        (Mark::Warning, document.warning_column()),
    ] {
        if let Some(name) = name.filter(|name| !document.text_columns().contains(name)) {
            problems.push(format!(
                "{text}: the {} column `{name}` is not one of the row type's TEXT_COLUMNS, so the default text hides {}",
                mark.word(),
                mark.hides()
            ));
        }
    }
}

/// Adds a problem to `problems` for each name in the row type's
/// `Row::UNCUT_COLUMNS` of the leaf at `text` that is in none of
/// `Row::COLUMNS`, `Row::LONG_COLUMNS` and `Row::TEXT_COLUMNS`, because such
/// a name keeps no column of the table whole (ADR-0121).
pub(super) fn check_uncut(text: &str, leaf: &Leaf, problems: &mut Vec<String>) {
    let Some(document) = leaf.get_document() else {
        return;
    };
    let columns = document.column_descriptions();
    for name in document.uncut_columns() {
        if !columns.iter().any(|column| column.name() == *name)
            && !document.text_columns().contains(name)
        {
            problems.push(format!(
                "{text}: the row type's UNCUT_COLUMNS names `{name}`, which is in none of COLUMNS, LONG_COLUMNS and TEXT_COLUMNS, so the name keeps no column of the table whole; name a column from one of the three, or remove the name"
            ));
        }
    }
}
