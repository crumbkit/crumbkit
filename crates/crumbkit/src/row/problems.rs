//! Rows that report a problem or a warning, as `Row::PROBLEM` and
//! `Row::WARNING` decide (ADR-0050, ADR-0096, ADR-0212, ADR-0245). `finish`
//! and a stream read these counts to choose the exit code and word the
//! notes.

use crate::{Row, RowReports};

/// The numbers of rows that report a problem and a warning. A row that
/// reports both counts as a problem only. It is `pub` inside the crate-private
/// module `row::problems`, because the sealed `Rows` supertrait names it, and
/// no path outside crumbkit reaches it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    /// The rows that report a problem, which decide the exit code.
    pub(crate) problems: usize,
    /// The rows that report a warning and no problem.
    pub(crate) warnings: usize,
    /// Whether the counts cover only the rows that the tool fetched from a
    /// source that holds more rows, so the notes say that they count the
    /// rows fetched.
    pub(crate) page_only: bool,
}

impl Marks {
    /// Counts `row` in the marks.
    pub(crate) fn add<R: Row + ?Sized>(&mut self, row: &R) {
        if row.reports_problem() {
            self.problems += 1;
        } else if row.reports_warning() {
            self.warnings += 1;
        }
    }

    /// Reports whether no row is marked.
    pub(crate) const fn is_empty(self) -> bool {
        self.problems == 0 && self.warnings == 0
    }
}

/// Returns the marks of `rows`, as [`Row::PROBLEM`] and [`Row::WARNING`]
/// decide. A row type that names neither reports none, and its rows are not
/// serialized.
#[must_use]
pub(crate) fn count<R: Row>(rows: &[R]) -> Marks {
    let mut marks = Marks::default();
    for row in rows {
        marks.add(row);
    }
    marks
}

/// Returns the marks of a listing: `stored`, which `Listing::from_all`
/// counted among every row before its limit cut them, or else the marks of
/// `rows`. The counts cover only the rows that the tool fetched when the
/// source holds rows that crumbkit cannot read: rows after `rows` (`more`)
/// for the marks of `rows`, or rows past the tool's own cap (`capped`) for
/// `stored`.
#[must_use]
pub(crate) fn of_listing<R: Row>(
    stored: Option<Marks>,
    rows: &[R],
    more: bool,
    capped: bool,
) -> Marks {
    match stored {
        Some(marks) => Marks {
            page_only: capped,
            ..marks
        },
        None => Marks {
            page_only: more,
            ..count(rows)
        },
    }
}
