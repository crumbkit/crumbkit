//! The lines that a leaf's `-h` and `--help` print about the rows of its
//! document: `Problems:`, `Rows:` and `Long note:`, and the one under the
//! columns of its text table.

use super::Leaf;
use crate::help::ViewFlag;

impl Leaf {
    /// Returns the `Problems:` line that the leaf's `-h` and `--help` print
    /// after the `Output:` line when its row type names a problem field,
    /// such as `Problems: a value in the problem column marks a row with a
    /// problem, and the command then exits with 1.`, or `None` otherwise.
    pub(crate) fn problems_line(&self) -> Option<String> {
        let field = self.get_document()?.problem()?;
        let exit = crate::exit::problem_rows();
        Some(format!(
            "Problems: a value in the {field} column marks a row with a problem, and the command then exits with {exit}."
        ))
    }

    /// Returns the `Warnings:` line that the leaf's `-h` and `--help` print
    /// after the `Problems:` line when its row type names a warning field,
    /// such as `Warnings: a value in the wear column marks a row with a
    /// warning, and the exit code does not change.`, or `None` otherwise
    /// (ADR-0245).
    pub(crate) fn warnings_line(&self) -> Option<String> {
        let field = self.get_document()?.warning()?;
        Some(format!(
            "Warnings: a value in the {field} column marks a row with a warning, and the exit code does not change."
        ))
    }

    /// Returns the `Rows:` line that the leaf's `-h` and `--help` print
    /// after the `Warnings:` line when its document lists only the rows
    /// that report a problem or a warning, such as `Rows: the default text
    /// lists only the rows that report a problem or a warning, and --long,
    /// --fields or --json lists every row.`, or `None` otherwise (ADR-0138, ADR-0140, ADR-0245). The line
    /// names `--long` and `--fields` only when the command offers them.
    pub(crate) fn rows_line(&self) -> Option<String> {
        if !self.get_document()?.document().lists_only_problems() {
            return None;
        }
        let offered: Vec<&str> = [ViewFlag::Long, ViewFlag::Fields]
            .into_iter()
            .filter(|flag| self.offers(*flag))
            .map(ViewFlag::name)
            .collect();
        let flags = if offered.is_empty() {
            "--json".to_owned()
        } else {
            format!("{} or --json", offered.join(", "))
        };
        Some(format!(
            "Rows: the default text lists only the rows that report a problem or a warning, and {flags} lists every row."
        ))
    }

    /// Returns the `Long note:` line that the leaf's `-h` and `--help`
    /// print after the `Rows:` line when its document declares a long note,
    /// `Long note: --long prints a note on standard error.`, or `None`
    /// otherwise (ADR-0139). A leaf that does not offer `--long` has none.
    pub(crate) fn long_note_line(&self) -> Option<&'static str> {
        (self.get_document()?.document().has_long_note() && self.offers(ViewFlag::Long))
            .then_some("Long note: --long prints a note on standard error.")
    }

    /// Returns the line that the leaf's `--help` prints under the columns of
    /// the text table when the row type names some of them in neither
    /// `COLUMNS` nor `LONG_COLUMNS`, such as `In the JSON only with --full or
    /// --fields: distance`, or `None` otherwise (ADR-0313). A leaf that does
    /// not offer `--full` has none, because its JSON holds every field.
    pub(crate) fn text_only_line(&self) -> Option<String> {
        let document = self.get_document()?;
        if !document.prints_text_columns() || !self.offers(ViewFlag::Full) {
            return None;
        }
        let names = document.text_only_columns();
        (!names.is_empty()).then(|| {
            format!(
                "In the JSON only with --full or --fields: {}",
                names.join(", ")
            )
        })
    }
}
