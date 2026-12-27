//! The notes of the rows that report a problem, as `Row::PROBLEM`
//! decides, which make a run without a failure exit with
//! [`exit::problem_rows`](crate::exit::problem_rows) (ADR-0050), and the
//! rows that the default text of a listing prints, which `Row::in_default_text`
//! and `Document::only_problems` choose (ADR-0138, ADR-0157), and the note
//! of the rows that report a warning, as `Row::WARNING` decides, which
//! leaves the exit code alone (ADR-0245). The `row::problems` module counts
//! which rows report either.

use crate::page::TEXT_ROWS;
use crate::row::problems::Marks;
use crate::view::{Table, View};
use crate::{Document, Row, RowReports, Rows, Shape, exit};

/// The rule that picks the rows that the text of a listing lists
/// (ADR-0138, ADR-0157, ADR-0245): in the default text, each row that
/// reports a problem or a warning, and each other row whose
/// `Row::in_default_text` is true unless the document lists only the rows
/// that report a problem or a warning; and, when the caller typed neither
/// `--limit` nor `--all`, at most [`TEXT_ROWS`] of them in any text view.
#[derive(Clone, Copy)]
pub(super) struct DefaultText {
    /// Whether the view is the default text, which filters the rows.
    filter: bool,
    /// Whether the document is marked with [`Document::only_problems`].
    only_problems: bool,
    /// The most rows that the text lists.
    cap: usize,
}

impl DefaultText {
    /// Returns the rule of `document` in `view` for a run whose text stops
    /// at [`TEXT_ROWS`] when `capped`, or `None` when the text lists every
    /// row: the result is not a listing, or the run prints JSON, or the
    /// view is not the default text and the text is not `capped`.
    pub(super) fn of<T: Rows>(document: &Document<T>, view: &View, capped: bool) -> Option<Self> {
        let filter = *view == View::Text(Table::Compact);
        let cap = if capped { TEXT_ROWS } else { usize::MAX };
        (T::SHAPE == Shape::Listing && !view.is_json() && (filter || cap < usize::MAX)).then(|| {
            Self {
                filter,
                only_problems: filter && document.lists_only_problems(),
                cap,
            }
        })
    }

    /// Returns how many of `held` rows the count line counts as shown: every
    /// row of the page up to the cap, whichever rows the filter lists.
    pub(super) fn counted(rule: Option<Self>, held: usize) -> usize {
        rule.map_or(held, |rule| held.min(rule.cap))
    }

    /// Reports whether the text lists `row`. `Row::in_default_text` is
    /// asked first, because its default answers without the work that
    /// `Row::PROBLEM` and `Row::WARNING` can do, such as serializing the
    /// problem field.
    fn lists<R: Row>(self, row: &R) -> bool {
        if !self.filter {
            true
        } else if self.only_problems {
            row.reports_problem() || row.reports_warning()
        } else {
            row.in_default_text() || row.reports_problem() || row.reports_warning()
        }
    }
}

/// Returns the rows of `rows` that the text prints: of the rows up to the
/// cap of `rule`, those that it lists, or every row when there is no rule.
/// The cap comes first, so the count line counts exactly the rows that the
/// text read; the rows that report a problem sort first (OUTPUT-3), so the
/// cap keeps them.
pub(super) fn shown<R: Row>(rows: &[R], rule: Option<DefaultText>) -> impl Iterator<Item = &R> {
    rows.iter()
        .take(rule.map_or(usize::MAX, |rule| rule.cap))
        .filter(move |row| rule.is_none_or(|rule| rule.lists(*row)))
}

/// Reports whether a text that prints `shown` of the `held` rows of a
/// result under `rule` leaves rows out, so that a summary line or nothing
/// stands in place of the header when it prints none (ADR-0153). A document
/// that lists only the rows that report a problem counts as leaving rows
/// out even when it holds none, as ADR-0138 decided.
pub(super) fn leaves_out(rule: Option<DefaultText>, shown: usize, held: usize) -> bool {
    rule.is_some_and(|rule| rule.only_problems || shown < held)
}

/// Returns the note that says how many rows report a problem and the exit
/// code that follows, such as `note: 2 of the aliases report a problem, so
/// the command exits with 1.`, with `rows` when there is no description.
/// The text prints it on standard error when `problems` is more than 0 and
/// the run has no failure.
fn note(problems: usize, rows: &str) -> String {
    let verb = if problems == 1 { "reports" } else { "report" };
    let exit = exit::problem_rows();
    format!("note: {problems} of the {rows} {verb} a problem, so the command exits with {exit}.")
}

/// Returns the note that says how many rows report a warning, such as
/// `note: 2 of the aliases report a warning.`, with `rows` when there is no
/// description. The text prints it on standard error when `warnings` is
/// more than 0 and the run has no failure.
fn warning_note(warnings: usize, rows: &str) -> String {
    let verb = if warnings == 1 { "reports" } else { "report" };
    format!("note: {warnings} of the {rows} {verb} a warning.")
}

/// Returns the notes that name `marks`, in order: the problem note, then the
/// warning note, each only when its count is more than 0. When the marks
/// cover only the rows that the tool fetched from a source that holds more
/// rows, each note names the rows as fetched, such as `note: 1 of the rules
/// fetched reports a problem, so the command exits with 1.`, because
/// crumbkit cannot count the rows that the tool did not fetch.
pub(super) fn notes(marks: Marks, description: Option<&str>) -> Vec<String> {
    let description = description.unwrap_or("rows");
    let rows = if marks.page_only {
        format!("{description} fetched")
    } else {
        description.to_owned()
    };
    let problems = (marks.problems > 0).then(|| note(marks.problems, &rows));
    let warnings = (marks.warnings > 0).then(|| warning_note(marks.warnings, &rows));
    problems.into_iter().chain(warnings).collect()
}
